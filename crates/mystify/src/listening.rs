//! Local, account-scoped listening history. Only sample the device's own player.
//! The UI keeps recent plays in memory. A single writer orders saves and clears.
use super::*;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

mod journal;
mod page;
pub mod picture;
#[cfg(test)]
mod tests;

const KEEP: usize = 100_000;

pub(crate) fn account_key(user: &str) -> String {
    use ring::digest::{digest, SHA256};
    digest(&SHA256, user.trim().as_bytes()).as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// Save the day and time as the listener saw them, even if they later change zones.
fn local_time() -> (i64, u16) {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::SYSTEMTIME;
        #[link(name = "kernel32")]
        extern "system" {
            fn GetLocalTime(time: *mut SYSTEMTIME);
        }
        let mut t = SYSTEMTIME::default();
        // SAFETY: GetLocalTime initializes a single caller-owned SYSTEMTIME.
        unsafe { GetLocalTime(&mut t) };
        (days_from_civil(t.wYear.into(), t.wMonth.into(), t.wDay.into()), t.wHour * 60 + t.wMinute)
    }
    #[cfg(not(windows))]
    {
        let seconds = (session::now_ms() / 1000) as libc::time_t;
        let mut t = std::mem::MaybeUninit::uninit();
        // SAFETY: Both pointers refer to valid storage. Only read on success.
        if unsafe { libc::localtime_r(&seconds, t.as_mut_ptr()) }.is_null() {
            return ((seconds / 86_400) as i64, (seconds / 60 % 1440) as u16);
        }
        let t = unsafe { t.assume_init() };
        (
            days_from_civil(1900 + i64::from(t.tm_year), 1 + i64::from(t.tm_mon), t.tm_mday.into()),
            (t.tm_hour * 60 + t.tm_min) as u16,
        )
    }
}

pub(crate) fn today() -> i64 {
    local_time().0
}

pub(crate) fn local_hour() -> u8 {
    (local_time().1 / 60) as u8
}

#[derive(Clone, Serialize, Deserialize)]
struct Play {
    started_ms: u64,
    day: i64,
    minute: u16,
    uri: String,
    title: String,
    artists: Vec<ArtistRef>,
    duration_ms: u64,
    explicit: bool,
    source: String,
    playlist: Option<String>,
    heard_ms: u64,
    skipped: bool,
}

impl Play {
    fn new(t: &Track, state: &PlayerState) -> Self {
        let (day, minute) = local_time();
        let mut artists = t.artists.clone();
        if artists.is_empty() && !t.artist_names.is_empty() {
            artists.push(ArtistRef { name: t.artist_names.clone(), uri: String::new() });
        }
        let source = if !state.from_context {
            tr("Queue or autoplay")
        } else if state.context_label.is_empty() {
            tr("Playback")
        } else {
            &state.context_label
        };
        let playlist = (state.from_context && state.context_uri.starts_with("spotify:playlist:"))
            .then(|| state.context_uri.clone());
        Self {
            started_ms: session::now_ms(),
            day,
            minute,
            uri: t.uri.clone(),
            title: t.title.clone(),
            artists,
            duration_ms: t.duration_ms,
            explicit: t.explicit,
            source: source.into(),
            playlist,
            heard_ms: 0,
            skipped: false,
        }
    }

    fn artist_names(&self) -> String {
        self.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ")
    }

    fn track(&self) -> Track {
        Track {
            uri: self.uri.clone(),
            title: self.title.clone(),
            artists: self.artists.clone(),
            artist_names: self.artist_names(),
            duration_ms: self.duration_ms,
            explicit: self.explicit,
            playable: true,
            ..Track::default()
        }
    }
}

struct Active {
    generation: u64,
    sample: Option<(Instant, u64)>,
    saved_ms: u64,
}

/// The decoded position advances in steps. Keep the anchor until it moves, then
/// accept at most the time that actually elapsed. A seek never adds its distance.
impl Active {
    fn progress(&mut self, now: Instant, pos: u64) -> u64 {
        if let Some((then, old)) = self.sample {
            if pos == old {
                return 0;
            }
            self.sample = Some((now, pos));
            let elapsed = now.saturating_duration_since(then).as_millis() as u64;
            let delta = pos.saturating_sub(old);
            if delta > elapsed + 1000 {
                return 0;
            }
            return delta.min(elapsed + 50);
        }
        self.sample = Some((now, pos));
        0
    }
}

#[derive(Default)]
pub struct Listening {
    plays: VecDeque<Play>,
    active: Option<Active>,
    last_skip: u64,
    cleared_generation: Option<u64>,
    journal: Option<journal::Journal>,
    loading: bool,
    error: Option<&'static str>,
    confirm_clear: bool,
    page: page::Page,
}

impl Listening {
    fn send(&mut self, change: journal::Change) {
        if let Some(j) = &self.journal {
            if j.send(change).is_err() {
                self.error = Some("Could not update listening history on disk.");
            }
        }
    }

    fn checkpoint(&mut self) {
        if let (Some(a), Some(p)) = (&mut self.active, self.plays.back()) {
            a.saved_ms = p.heard_ms;
            self.send(journal::Change::Progress(p.started_ms, p.heard_ms, p.skipped));
        }
    }

    fn finish(&mut self) {
        if self.active.is_some() {
            self.checkpoint();
            self.active = None;
        }
    }

    fn clear(&mut self, generation: u64) {
        self.active = None;
        self.cleared_generation = Some(generation);
        self.plays.clear();
        self.page = page::Page::default();
        self.loading = false; // Ignore a load that was queued before Clear.
        self.confirm_clear = false;
        self.send(journal::Change::Clear);
    }

    fn observe(&mut self, state: &PlayerState, enabled: bool, now: Instant) {
        if !enabled {
            if let Some(a) = &mut self.active {
                if a.sample.take().is_some() {
                    self.checkpoint();
                }
            }
            self.last_skip = state.skip_serial;
            return;
        }
        if self.last_skip != state.skip_serial {
            self.last_skip = state.skip_serial;
            if self.active.as_ref().is_some_and(|a| a.generation == state.skipped_generation) {
                if let Some(p) = self.plays.back_mut() {
                    p.skipped = true;
                }
                self.page.invalidate_stats();
                self.checkpoint();
            }
        }
        if self.active.as_ref().is_some_and(|a| a.generation != state.playback_generation) {
            self.finish();
        }
        if !state.is_playing() || state.audio_loading || state.mix_preview.is_some() || state.clip {
            if let Some(a) = &mut self.active {
                a.sample = None;
            }
            return;
        }
        if self.cleared_generation == Some(state.playback_generation) {
            return;
        }
        let Some(track) = &state.now_playing else {
            return;
        };
        if track.narration.is_some()
            || !(track.uri.starts_with("spotify:track:") || local_files::is_local_uri(&track.uri))
        {
            return;
        }
        if self.active.is_none() {
            let p = Play::new(track, state);
            self.send(journal::Change::Start(Box::new(p.clone())));
            let evicted = self.plays.len() >= KEEP;
            if evicted {
                self.plays.pop_front();
            }
            self.plays.push_back(p);
            self.page.appended(&self.plays, evicted);
            self.active = Some(Active { generation: state.playback_generation, sample: None, saved_ms: 0 });
        }
        if let (Some(a), Some(p)) = (&mut self.active, self.plays.back_mut()) {
            let delta = a.progress(now, state.position_ms);
            if delta != 0 {
                p.heard_ms += delta;
                self.page.progress(p.day, delta);
                if p.heard_ms - a.saved_ms >= 60_000 {
                    self.checkpoint();
                }
            }
        }
    }

    fn poll(&mut self, user: &str, player: &Player, enabled: bool) {
        if self.journal.is_none() && self.error.is_none() {
            let path = user_data::data_dir().join("listening").join(format!("{}.jsonl", account_key(user)));
            match journal::Journal::open(path) {
                Ok(j) => {
                    self.journal = Some(j);
                    self.loading = true;
                }
                Err(_) => self.error = Some("Could not start the local listening history writer."),
            }
        }
        while let Some(msg) = self.journal.as_ref().and_then(|j| j.events.try_recv().ok()) {
            match msg {
                journal::Event::Loaded(mut log) if self.loading => {
                    self.loading = false;
                    log.append(&mut self.plays);
                    log.drain(..log.len().saturating_sub(KEEP));
                    self.plays = log;
                    self.page.invalidate();
                    if enabled {
                        player.send(PlayerCommand::SetRecentTracks(self.recent()));
                    }
                }
                journal::Event::Loaded(_) => {}
                journal::Event::Error(message) => {
                    self.error = Some(message);
                    self.loading = false;
                }
                journal::Event::Cleared => self.error = None,
            }
        }
    }

    #[cfg(all(test, feature = "lab"))]
    pub(crate) fn count(&self) -> usize {
        self.plays.len()
    }

    /// Songs heard on `day` or later. Skipped ones do not count.
    pub(crate) fn played_since(&self, day: i64) -> HashSet<&str> {
        self.plays.iter().rev().take_while(|p| p.day >= day).filter(|p| !p.skipped).map(|p| p.uri.as_str()).collect()
    }

    fn recent(&self) -> Vec<String> {
        self.plays.iter().rev().take(500).map(|p| p.uri.clone()).collect()
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.finish();
    }
}

impl Desk {
    pub fn tick_listening(&mut self) {
        if self.jobs.user.trim().is_empty() {
            return;
        }
        let enabled = !self.extra.no_local_history;
        let local = self.remote_target().is_none();
        let log = &mut self.v.listening;
        let was_loading = log.loading;
        if !cfg!(any(test, feature = "lab")) {
            log.poll(&self.jobs.user, &self.player, enabled);
        }
        log.observe(&self.local, enabled && local, Instant::now());
        if was_loading && !log.loading {
            self.place_own_sections();
        }
    }

    pub fn listening_settings(&mut self, ui: &mut Ui) {
        self.settings_card(ui, "local-history", tr("Listening history"),
            tr("Stored on this device for this account"), |this, ui| {
                if this.setting_switch(ui, tr("Remember local listening"), !this.extra.no_local_history) {
                    this.extra.no_local_history = !this.extra.no_local_history;
                    if !cfg!(any(test, feature = "lab")) {
                        // Configuring session persistence resets the player's recent tracks.
                        this.extra.everyday.configure_sessions(&this.player, &this.jobs.user, this.extra.no_local_history);
                    }
                    let log = &mut this.v.listening;
                    let recent = if this.extra.no_local_history { log.checkpoint(); Vec::new() } else { log.recent() };
                    this.player.send(PlayerCommand::SetRecentTracks(recent));
                    this.save();
                }
                settings::setting_hint(ui, tr("Keep up to 100,000 plays for your timeline, statistics and shuffle. Turning this off stops new entries and keeps existing ones."));
                if action(ui, tr("Open listening history"), Icon::Clock, false) { this.go(Route::Listening); }
                if this.v.listening.confirm_clear {
                    para(ui, tr("Permanently delete this account’s local listening history, statistics and saved sessions?"));
                    if action(ui, tr("Delete history and sessions"), Icon::Trash, true) {
                        this.v.listening.clear(this.local.playback_generation);
                        this.extra.played.clear();
                        this.v.played_last = this.local.now_playing.as_ref().map(|t| t.uri.clone()).unwrap_or_default();
                        this.clear_saved_sessions();
                        this.save();
                    }
                    if action(ui, tr("Cancel"), Icon::Close, false) { this.v.listening.confirm_clear = false; }
                } else if action(ui, tr("Clear history and sessions"), Icon::Trash, false) {
                    this.v.listening.confirm_clear = true;
                }
                if let Some(error) = this.v.listening.error { para(ui, tr(error)); }
            });
    }

    fn clear_saved_sessions(&self) {
        // When recording is off, the session writer is detached. Briefly attach it
        // so the same ordered player commands erase the stored sessions as well.
        let attach =
            self.extra.no_local_history && !self.jobs.user.trim().is_empty() && !cfg!(any(test, feature = "lab"));
        if attach {
            self.extra.everyday.configure_sessions(&self.player, &self.jobs.user, false);
        }
        self.player.send(PlayerCommand::SetRecentTracks(Vec::new()));
        self.player.send(PlayerCommand::ClearSessions);
        if attach {
            self.extra.everyday.configure_sessions(&self.player, &self.jobs.user, true);
        }
    }
}
