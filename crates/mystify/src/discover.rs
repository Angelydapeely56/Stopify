//! Quick discover: the middle of one similar song after another, to keep or to pass on.
use super::*;
use changes::Change;
use session::now_ms;

/// How much of a song is played.
const CLIP_MS: u64 = 20_000;
/// Songs in a round.
const SONGS: usize = 20;
/// Fewer than these are not worth a round.
const FEWEST: usize = 3;
/// A song that has not begun by then is passed over.
const PATIENCE: Duration = Duration::from_secs(20);
/// This many in a row that do not play end the round.
const MISSES: u8 = 3;
/// Songs that are fetched ahead, so that the next clip begins at once.
const AHEAD: usize = 2;

/// What the songs are to be similar to.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Seed {
    pub name: String,
    pub context: String,
    /// A song of `context`. Empty when none is known.
    pub track: String,
}

impl Seed {
    pub fn song(t: &Track) -> Self {
        Self { name: t.title.clone(), context: t.uri.clone(), track: t.uri.clone() }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Loading,
    Playing,
    Over,
}

struct Round {
    seed: Seed,
    request: u64,
    phase: Phase,
    songs: Vec<Track>,
    at: usize,
    asked: Instant,
    /// The player has begun the clip.
    live: bool,
    misses: u8,
    liked: Vec<Track>,
    error: Option<&'static str>,
}

#[derive(Default)]
pub struct Discover {
    round: Option<Round>,
    requests: u64,
    /// Songs that came up in any round, by URI.
    heard: HashSet<String>,
    /// Likes on their way to Spotify, which takes one change at a time.
    likes: std::collections::VecDeque<Track>,
    /// Next was pressed in the player.
    pub skip: bool,
}

#[derive(Debug, PartialEq)]
enum Turn {
    Stay,
    Next,
    /// The song would not play.
    Miss,
    /// The listener played something else, or the song ended.
    Gone,
}

impl Round {
    fn song(&self) -> &Track {
        &self.songs[self.at]
    }

    fn turn(&mut self, s: &PlayerState) -> Turn {
        let ours = s.clip && s.now_playing.as_ref().is_some_and(|t| t.uri == self.song().uri);
        if ours && s.error.is_some() || !self.live && self.asked.elapsed() > PATIENCE {
            return Turn::Miss;
        }
        if !ours {
            return if self.live { Turn::Gone } else { Turn::Stay };
        }
        self.live = true;
        if s.audio_loading {
            return Turn::Stay;
        }
        self.misses = 0;
        if s.position_ms >= clip_start(self.song()) + CLIP_MS { Turn::Next } else { Turn::Stay }
    }
}

fn clip_start(t: &Track) -> u64 {
    t.duration_ms.saturating_sub(CLIP_MS) / 2
}

impl Desk {
    /// Something to begin with from the home page: what plays, or else one of the liked songs.
    pub fn discover_seed(&self) -> Option<Seed> {
        let song = |t: &&Track| t.uri.starts_with("spotify:track:");
        if let Some(t) = self.audio.now_playing.as_ref().filter(song) {
            return Some(Seed::song(t));
        }
        let Some(Page::List(liked)) = self.pages.get(&Route::item(LIKED)).map(AsRef::as_ref) else { return None };
        let n = now_ms() as usize % liked.tracks.len().max(1);
        liked.tracks.iter().cycle().skip(n).take(liked.tracks.len()).find(song).map(Seed::song)
    }

    pub fn start_discover(&mut self, ctx: &mut Context, seed: Seed) {
        if !self.plays_here(ctx) {
            return;
        }
        let d = &mut self.v.discover;
        d.requests += 1;
        self.jobs.discover(seed.clone(), d.requests);
        d.round = Some(Round {
            seed,
            request: d.requests,
            phase: Phase::Loading,
            songs: Vec::new(),
            at: 0,
            asked: Instant::now(),
            live: false,
            misses: 0,
            liked: Vec::new(),
            error: None,
        });
        self.go(Route::Discover);
    }

    pub(crate) fn discover_loaded(&mut self, ctx: &mut Context, request: u64, result: Result<Vec<Track>, &'static str>) {
        ctx.request_repaint();
        let mut d = std::mem::take(&mut self.v.discover);
        if let Some(r) = d.round.as_mut().filter(|r| r.request == request && r.phase == Phase::Loading) {
            r.phase = Phase::Over;
            match result {
                Ok(tracks) => {
                    let mut known = HashSet::from([r.seed.track.clone()]);
                    r.songs = tracks
                        .into_iter()
                        .filter(|t| t.playable && t.uri.starts_with("spotify:track:"))
                        .filter(|t| !self.saved(&t.uri) && !d.heard.contains(&t.uri) && !self.track_blocked(t) && !self.snoozed(t))
                        .filter(|t| known.insert(t.uri.clone()))
                        .take(SONGS)
                        .collect();
                    if r.songs.len() < FEWEST {
                        r.songs.clear();
                        // Another try may bring back what came up before.
                        d.heard.clear();
                        r.error = Some(tr("No new songs like this one. Try another song, artist or playlist."));
                    }
                }
                Err(message) => r.error = Some(message),
            }
        }
        self.v.discover = d;
        if self.discovering().is_some_and(|r| !r.songs.is_empty()) && self.route == Route::Discover {
            self.play_clip(ctx, 0);
        }
    }

    fn discovering(&self) -> Option<&Round> {
        self.v.discover.round.as_ref()
    }

    /// The clips are playing and take the keys.
    pub(crate) fn clip_plays(&self) -> bool {
        self.discovering().is_some_and(|r| r.phase == Phase::Playing)
    }

    fn play_clip(&mut self, ctx: &mut Context, at: usize) {
        let Some(track) = self.discovering().and_then(|r| r.songs.get(at)).cloned() else {
            return self.end_discover();
        };
        if !self.plays_here(ctx) {
            return self.end_discover();
        }
        let d = &mut self.v.discover;
        d.heard.insert(track.uri.clone());
        if let Some(r) = &mut d.round {
            (r.phase, r.at, r.asked, r.live) = (Phase::Playing, at, Instant::now(), false);
            for next in r.songs.iter().skip(at + 1).take(AHEAD) {
                self.player.send(PlayerCommand::Prefetch(next.uri.clone()));
            }
        }
        let start_ms = clip_start(&track);
        self.local_action(ctx, PlayerCommand::PlayClip { track, start_ms });
    }

    /// Whatever played before the round goes on.
    fn end_discover(&mut self) {
        if let Some(r) = self.v.discover.round.as_mut().filter(|r| r.phase != Phase::Over) {
            r.phase = Phase::Over;
            self.player.send(PlayerCommand::EndClips);
        }
    }

    pub(crate) fn next_clip(&mut self, ctx: &mut Context, like: bool) {
        let Some(r) = self.v.discover.round.as_mut().filter(|r| r.phase == Phase::Playing) else { return };
        let next = r.at + 1;
        if like {
            let song = r.song().clone();
            r.liked.push(song.clone());
            self.v.discover.likes.push_back(song);
        }
        self.play_clip(ctx, next);
    }

    fn play_clip_in_full(&mut self, ctx: &mut Context) {
        let Some(r) = self.v.discover.round.as_mut().filter(|r| r.phase == Phase::Playing) else { return };
        r.phase = Phase::Over;
        let song = r.song().clone();
        // The player still knows what the round interrupted, and returns to it after the song.
        self.play_once(ctx, &song);
    }

    pub(crate) fn discover_keys(&mut self, ctx: &mut Context) {
        if self.route != Route::Discover || !self.clip_plays() || self.v.editing || self.v.expanded || self.v.menu.is_some() || self.dj.open {
            return;
        }
        let mut pressed = |k: Key| {
            let count = ctx.input.keys.len();
            ctx.input.keys.retain(|(key, m)| *key != k || m.command || m.alt || m.shift);
            ctx.input.keys.len() != count
        };
        let (skip, like, full, end) = (pressed(Key::Left), pressed(Key::Right), pressed(Key::Up), pressed(Key::Escape));
        if end {
            self.end_discover()
        } else if full {
            self.play_clip_in_full(ctx)
        } else if skip || like {
            self.next_clip(ctx, like)
        }
    }

    pub(crate) fn discover_tick(&mut self, ctx: &mut Context) {
        if self.pending.is_none() {
            while let Some(song) = self.v.discover.likes.pop_front() {
                if !self.saved(&song.uri) {
                    self.change(ctx, Change::Like(song, true));
                    break;
                }
            }
        }
        if self.route != Route::Discover {
            return self.end_discover();
        }
        let Some(r) = self.v.discover.round.as_mut().filter(|r| r.phase == Phase::Playing) else { return };
        let next = r.at + 1;
        if std::mem::take(&mut self.v.discover.skip) {
            return self.play_clip(ctx, next);
        }
        match r.turn(&self.local) {
            Turn::Stay => (),
            Turn::Next => self.play_clip(ctx, next),
            Turn::Gone => r.phase = Phase::Over,
            Turn::Miss => {
                r.misses += 1;
                if r.misses < MISSES {
                    return self.play_clip(ctx, next);
                }
                r.error = Some(tr("These songs don’t play right now. Try again later."));
                self.end_discover()
            }
        }
    }

    fn another_round(&mut self, ctx: &mut Context) {
        let Some(r) = self.discovering() else { return };
        let seed = r.liked.last().map_or_else(|| r.seed.clone(), Seed::song);
        self.start_discover(ctx, seed)
    }

    pub(crate) fn discover_page(&mut self, ui: &mut Ui) {
        let Some(r) = self.v.discover.round.take() else {
            let seed = self.discover_seed();
            let action = seed.is_some().then_some((tr("Start"), Icon::Play));
            let detail = tr("Hear short clips of similar songs and keep the ones you like. Start from the menu of a song, artist or playlist.");
            if state(ui, Icon::Wave, tr("Quick discover"), detail, action) {
                self.start_discover(ui.ctx, seed.unwrap_or_default())
            }
            return;
        };
        // Nothing below replaces the round before it is back in its place.
        let mut act = None;
        match r.phase {
            Phase::Loading => {
                let a = row(ui, 260.);
                spinner(ui, a.center(), 1.);
                center(ui, sub(a, 0., 170., a.width(), 24.), &tf("Finding songs like {name}…", &[("name", &r.seed.name)]), 14., Weight::Regular, MUTED);
                ui.ctx.request_repaint();
            }
            Phase::Playing => act = self.clip_view(ui, &r),
            Phase::Over => act = self.round_view(ui, &r),
        }
        self.v.discover.round = Some(r);
        if let Some(act) = act {
            act(self, ui.ctx)
        }
    }

    fn clip_view(&mut self, ui: &mut Ui, r: &Round) -> Option<Act> {
        let song = r.song();
        let whole = row(ui, 26.);
        text(ui, whole, &tf("Songs like {name}", &[("name", &r.seed.name)]), 14., Weight::Semibold, MUTED);
        right(ui, whole, &format!("{} / {}", r.at + 1, r.songs.len()), 14., Weight::Regular, MUTED);
        ui.space(14.);
        let w = ui.available_width();
        let size = (ui.ctx.screen.height() - 530.).clamp(140., 420.).min(w);
        let a = row(ui, size);
        let art = Rect::from_center_size(a.center(), vec2(size, size));
        self.cover(ui, art, &song.art, false, Icon::Music);
        ui.space(18.);
        let line = row(ui, 32.);
        center(ui, line, &song.title, 24., Weight::Bold, WHITE);
        let line = row(ui, 24.);
        center(ui, line, &song.artist_names, 15., Weight::Regular, MUTED);
        ui.space(12.);
        let line = row(ui, 4.);
        let bar = Rect::from_center_size(line.center(), vec2(size.max(200.).min(w), 4.));
        let done = if r.live { self.local.position_ms.saturating_sub(clip_start(song)) as f32 / CLIP_MS as f32 } else { 0. };
        ui.painter().fill(bar, Corner::Capsule, Color::white(0.16));
        let filled = bar.width() * done.clamp(0., 1.);
        if filled > 0. {
            ui.painter().fill(sub(bar, 0., 0., filled.max(4.), 4.), Corner::Capsule, accent_color());
        }
        ui.space(20.);
        let buttons: [(&str, Icon, bool, Act); 3] = [
            (tr("Skip"), Icon::Close, false, |d, ctx| d.next_clip(ctx, false)),
            (tr("Play in full"), Icon::Play, false, Desk::play_clip_in_full),
            (tr("Like"), Icon::Heart, true, |d, ctx| d.next_clip(ctx, true)),
        ];
        let widths = buttons.map(|(label, ..)| ui.ctx.measure(label, 14., Weight::Semibold).x + 58.);
        let line = row(ui, 40.);
        let mut x = (w - widths.iter().sum::<f32>() - 20.) / 2.;
        let mut act = None;
        for ((label, i, primary, does), wide) in buttons.into_iter().zip(widths) {
            if pill(ui, ("clip", label), sub(line, x, 0., wide, 40.), label, Some(i), primary) {
                act = Some(does)
            }
            x += wide + 10.;
        }
        ui.space(12.);
        let line = row(ui, 22.);
        center(ui, line, tr("← Skip   ↑ Play in full   → Like   Esc Stop"), 12.5, Weight::Regular, MUTED);
        act
    }

    fn round_view(&mut self, ui: &mut Ui, r: &Round) -> Option<Act> {
        let left = r.at + 1 < r.songs.len() && r.error.is_none();
        let more: (&str, Icon, Act) = if left {
            (tr("Continue"), Icon::Play, |d, ctx| {
                if let Some(at) = d.discovering().map(|r| r.at + 1) {
                    d.play_clip(ctx, at)
                }
            })
        } else {
            (tr("Another round"), Icon::Wave, Desk::another_round)
        };
        if r.liked.is_empty() {
            let detail = r.error.unwrap_or(tr("The songs you like in a round are listed here."));
            let title = if r.error.is_some() { tr("Quick discover") } else { tr("Nothing liked yet") };
            return state(ui, Icon::Wave, title, detail, Some((more.0, more.1))).then_some(more.2);
        }
        page_title(ui, tr("Quick discover"));
        let line = row(ui, 24.);
        text(ui, line, &tf("Liked in this round: {count}", &[("count", &r.liked.len().to_string())]), 14., Weight::Regular, MUTED);
        if let Some(message) = r.error {
            note(ui, message, MUTED);
        }
        ui.space(12.);
        let mut act = None;
        ui.horizontal(|ui| {
            if action(ui, tr("Save as playlist"), Icon::Plus, true) {
                act = Some(Desk::save_round as Act)
            }
            ui.space(8.);
            if action(ui, more.0, more.1, false) {
                act = Some(more.2)
            }
        });
        ui.space(16.);
        let art = ui.available_width() >= pages::TIGHT;
        self.rows(ui, library::Rows { name: tr("Quick discover"), uri: "", tracks: &r.liked, order: None, own: None, limit: usize::MAX, art });
        act
    }

    fn save_round(&mut self, ctx: &mut Context) {
        let Some(r) = self.discovering() else { return };
        let name = tf("Songs like {name}", &[("name", &r.seed.name)]);
        let uris = r.liked.iter().map(|t| t.uri.clone()).collect();
        self.change(ctx, Change::Collect(name, uris));
    }
}

type Act = fn(&mut Desk, &mut Context);

#[cfg(test)]
mod tests {
    use super::*;

    fn song(id: &str) -> Track {
        Track { uri: format!("spotify:track:{id}"), duration_ms: 200_000, playable: true, ..Default::default() }
    }

    fn round() -> Round {
        Round {
            seed: Seed::default(),
            request: 1,
            phase: Phase::Playing,
            songs: vec![song("a"), song("b")],
            at: 0,
            asked: Instant::now(),
            live: false,
            misses: 0,
            liked: Vec::new(),
            error: None,
        }
    }

    fn playing(id: &str, clip: bool, position_ms: u64) -> PlayerState {
        PlayerState { now_playing: Some(song(id)), clip, position_ms, playing: true, ..Default::default() }
    }

    #[test]
    fn a_clip_is_the_middle_of_its_song() {
        assert_eq!(clip_start(&song("a")), 90_000);
        assert_eq!(clip_start(&Track { duration_ms: 15_000, ..song("short") }), 0);
    }

    #[test]
    fn a_clip_ends_after_its_time_or_when_something_else_plays() {
        let mut r = round();
        assert_eq!(r.turn(&playing("before", false, 5)), Turn::Stay, "the player has not got to it yet");
        assert_eq!(r.turn(&PlayerState { audio_loading: true, ..playing("a", true, 90_000) }), Turn::Stay);
        assert_eq!(r.turn(&playing("a", true, 109_999)), Turn::Stay);
        assert_eq!(r.turn(&playing("a", true, 110_000)), Turn::Next);
        assert_eq!(r.turn(&playing("before", false, 5)), Turn::Gone);
        assert_eq!(r.turn(&playing("a", false, 0)), Turn::Gone, "the same song, but played on its own");
    }

    #[test]
    fn a_song_that_fails_or_never_starts_is_passed_over() {
        let mut r = round();
        assert_eq!(r.turn(&PlayerState { error: Some("no".into()), ..playing("a", true, 0) }), Turn::Miss);
        let mut r = Round { asked: Instant::now() - PATIENCE - Duration::from_secs(1), ..round() };
        assert_eq!(r.turn(&playing("before", false, 0)), Turn::Miss);
    }
}
