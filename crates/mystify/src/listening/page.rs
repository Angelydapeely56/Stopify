use super::{picture::Picture, *};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap},
};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Period {
    Today,
    #[default]
    Week,
    Month,
    Year(i64),
}

impl Period {
    fn days(self, today: i64) -> std::ops::Range<i64> {
        let (year, month, _) = civil_from_days(today);
        match self {
            Self::Today => today..today + 1,
            Self::Week => today - weekday(today)..today + 1,
            Self::Month => days_from_civil(year, month, 1)..today + 1,
            Self::Year(y) => days_from_civil(y, 1, 1)..days_from_civil(y + 1, 1, 1),
        }
    }
}

// Monday = 0. The Unix epoch was a Thursday.
fn weekday(day: i64) -> i64 {
    (day + 3).rem_euclid(7)
}

fn date(day: i64) -> String {
    let (y, m, d) = civil_from_days(day);
    i18n::numeric_date(Some(y), m as u32, d as u32)
}

fn duration(ms: u64) -> String {
    if ms < 60_000 {
        format_ms(ms)
    } else {
        format_duration_long(ms)
    }
}

#[derive(Default)]
struct Stats {
    heard: u64,
    plays: u64,
    skips: u64,
    days: BTreeMap<i64, u64>,
    songs: Vec<(String, u64)>,
    artists: Vec<(String, u64)>,
    playlists: Vec<(String, u64)>,
    skipped: Vec<(String, u64)>,
}

fn rank<K, S: Ord + Into<String>>(items: HashMap<K, (S, u64)>) -> Vec<(String, u64)> {
    // The worst of the five retained results is at the top of the heap. Counts
    // descend, with alphabetical labels breaking ties even at the cutoff.
    let mut top = BinaryHeap::with_capacity(5);
    for (label, count) in items.into_values() {
        let entry = (Reverse(count), label);
        if top.len() < 5 {
            top.push(entry);
        } else if let Some(mut last) = top.peek_mut() {
            if entry < *last {
                *last = entry;
            }
        }
    }
    top.into_sorted_vec().into_iter().map(|(Reverse(n), label)| (label.into(), n)).collect()
}

impl Stats {
    fn build(log: &VecDeque<Play>, period: Period, today: i64) -> Self {
        let range = period.days(today);
        let mut stats = Self::default();
        let mut songs = HashMap::new();
        let mut artists = HashMap::new();
        let mut playlists = HashMap::new();
        let mut skipped = HashMap::new();
        for p in log.iter().rev() {
            *stats.days.entry(p.day).or_default() += p.heard_ms;
            if !range.contains(&p.day) {
                continue;
            }
            stats.heard += p.heard_ms;
            let song = || (format!("{} · {}", p.title, p.artist_names()), 0);
            if p.skipped {
                stats.skips += 1;
                skipped.entry(&p.uri).or_insert_with(song).1 += 1;
            } else {
                stats.plays += 1;
                songs.entry(&p.uri).or_insert_with(song).1 += 1;
                for artist in &p.artists {
                    let key = if artist.uri.is_empty() { &artist.name } else { &artist.uri };
                    artists.entry(key).or_insert((artist.name.as_str(), 0)).1 += 1;
                }
                if let Some(uri) = &p.playlist {
                    playlists.entry(uri).or_insert((p.source.as_str(), 0)).1 += 1;
                }
            }
        }
        stats.songs = rank(songs);
        stats.artists = rank(artists);
        stats.playlists = rank(playlists);
        stats.skipped = rank(skipped);
        stats
    }

    fn picture(&self, period: Period, today: i64) -> Picture {
        let days = period.days(today);
        let (first, last) = (days.start, (days.end - 1).min(today));
        let (title, dates) = match period {
            Period::Today => (tr("Today").into(), date(today)),
            Period::Week => (tr("This week").into(), format!("{} – {}", date(first), date(last))),
            Period::Month => (tr("This month").into(), format!("{} – {}", date(first), date(last))),
            Period::Year(y) => (y.to_string(), tr("Year recap").into()),
        };
        Picture {
            title,
            dates,
            numbers: [(tr("Listening time").into(), duration(self.heard)), (tr("Plays").into(), format_count(self.plays))],
            artists: self.artists.iter().map(|(name, _)| name.clone()).collect(),
            songs: self.songs.iter().map(|(song, _)| song.rsplit_once(" · ").map_or((song.clone(), String::new()), |(title, artists)| (title.into(), artists.into()))).collect(),
            accent: accent_color(),
        }
    }
}

/// No index is needed in the default newest-first view. For an active filter,
/// keep stable row numbers so evicting the oldest play never renumbers the rest.
struct Matches {
    needle: String,
    day: Option<i64>,
    first: usize,
    rows: VecDeque<usize>,
}

impl Matches {
    fn accepts(p: &Play, day: Option<i64>, needle: &str, scratch: &mut String) -> bool {
        if day.is_some_and(|d| d != p.day) {
            return false;
        }
        let mut contains = |s: &str| {
            if !s.is_ascii() {
                return s.to_lowercase().contains(needle);
            }
            // Reuse one buffer across the scan. Unicode keeps the original case
            // conversion, including lowercase mappings that expand a character.
            scratch.clear();
            scratch.push_str(s);
            scratch.make_ascii_lowercase();
            scratch.contains(needle)
        };
        needle.is_empty() || contains(&p.title) || contains(&p.source) || p.artists.iter().any(|a| contains(&a.name))
    }

    fn index(&self, newest_first: usize) -> usize {
        self.rows[self.rows.len() - 1 - newest_first] - self.first
    }
}

#[derive(Default)]
pub(super) struct Page {
    stats_tab: bool,
    period: Period,
    calendar: Option<i64>,
    stats: Option<(i64, Period, Stats)>,
    search: String,
    day: Option<i64>,
    matches: Option<Matches>,
}

impl Page {
    pub(super) fn progress(&mut self, day: i64, delta: u64) {
        if let Some((today, period, stats)) = &mut self.stats {
            *stats.days.entry(day).or_default() += delta;
            if period.days(*today).contains(&day) {
                stats.heard += delta;
            }
        }
    }

    pub(super) fn invalidate(&mut self) {
        self.matches = None;
        self.stats = None;
    }

    pub(super) fn invalidate_stats(&mut self) {
        self.stats = None;
    }

    pub(super) fn appended(&mut self, log: &VecDeque<Play>, evicted: bool) {
        self.invalidate_stats();
        let Some(hits) = &mut self.matches else {
            return;
        };
        if evicted {
            if hits.rows.front() == Some(&hits.first) {
                hits.rows.pop_front();
            }
            hits.first += 1;
        }
        if let Some(p) = log.back() {
            if Matches::accepts(p, hits.day, &hits.needle, &mut String::new()) {
                hits.rows.push_back(hits.first + log.len() - 1);
            }
        }
    }

    fn filter(&mut self, log: &VecDeque<Play>) {
        let needle = self.search.trim().to_lowercase();
        if needle.is_empty() && self.day.is_none() {
            self.matches = None;
            return;
        }
        let day = self.day;
        let mut scratch = String::new();
        let mut accepts = |p: &Play| Matches::accepts(p, day, &needle, &mut scratch);
        if let Some(hits) = &mut self.matches {
            if hits.day == day && needle.contains(&hits.needle) {
                // Extending a query cannot bring back any previous non-matches.
                if hits.needle != needle {
                    hits.rows.retain(|&i| accepts(&log[i - hits.first]));
                    hits.needle = needle;
                }
                return;
            }
        }
        let rows = log.iter().enumerate().filter_map(|(i, p)| accepts(p).then_some(i)).collect();
        self.matches = Some(Matches { needle, day, first: 0, rows });
    }

    fn timeline(&mut self, ui: &mut Ui, log: &VecDeque<Play>, editing: &mut bool) -> Option<Track> {
        let w = ui.available_width();
        let hint = tr("Find a song, artist or source");
        let r = ui.add(TextEdit::new(&mut self.search).search().hint(hint).width(w));
        *editing |= r.focused;
        ui.ctx.access_label(r.id, hint);
        let mut changed = r.changed();
        if let Some(day) = self.day {
            if action(ui, &date(day), Icon::Close, false) {
                self.day = None;
                changed = true;
            }
        }
        if changed || (self.matches.is_none() && (self.day.is_some() || !self.search.trim().is_empty())) {
            self.filter(log);
        }
        let count = self.matches.as_ref().map_or(log.len(), |hits| hits.rows.len());
        if count == 0 {
            para(ui, tr("No matching plays. Try another song, artist or source."));
        }
        for (n, a) in cells(ui, count, 1, vec2(0., 4.), 60.) {
            let index = self.matches.as_ref().map_or(count - 1 - n, |hits| hits.index(n));
            let p = &log[index];
            let time = format!("{:02}:{:02}", p.minute / 60, p.minute % 60);
            let day = date(p.day);
            let detail = format!("{} · {}", p.artist_names(), p.source);
            let label = format!("{} · {} · {detail} · {day} {time}", tr("Play once"), p.title);
            let (r, h) = hit(ui, ("history-song", p.started_ms, n), a, &label);
            if r.hovered {
                tooltip(ui.ctx, r.id, a, &label);
            }
            if r.clicked() {
                return Some(p.track());
            }
            ui.painter().fill(a, 10., Color::white(0.025 + 0.07 * h));
            let w = a.width();
            let x = if w >= 370. { 105. } else { 8. };
            if x > 8. {
                text(ui, sub(a, 12., 8., 87., 22.), &time, 14., Weight::Semibold, WHITE);
                text(ui, sub(a, 12., 30., 87., 20.), &day, 12., Weight::Regular, MUTED);
            }
            let room = (w - x - 84.).max(1.);
            text(ui, sub(a, x, 8., room, 22.), &p.title, 15., Weight::Semibold, WHITE);
            let detail = if x > 8. { detail } else { format!("{day} {time} · {detail}") };
            text(ui, sub(a, x, 30., room, 20.), &detail, 13., Weight::Regular, MUTED);
            right(ui, sub(a, w - 80., 8., 68., 22.), &format_ms(p.heard_ms), 13., Weight::Medium, WHITE);
            if p.skipped {
                right(ui, sub(a, w - 80., 30., 68., 20.), tr("Skipped"), 12., Weight::Medium, MUTED);
            } else {
                ui.painter().icon(vec2(a.right() - 20., a.top() + 40.), 14., Icon::Play, accent_color());
            }
        }
        None
    }

    /// Returns the picture to share, and whether to copy it instead of saving it.
    fn recap(&mut self, ui: &mut Ui, log: &VecDeque<Play>) -> Option<(Picture, bool)> {
        let today = local_time().0;
        let (y, _, _) = civil_from_days(today);
        let selected = match self.period {
            Period::Year(_) => Period::Year(y),
            p => p,
        };
        let periods = [Period::Today, Period::Week, Period::Month, Period::Year(y)];
        let choices = [tr("Today"), tr("This week"), tr("This month"), tr("Year recap")];
        let cols = if ui.available_width() >= 420. { 4 } else { 2 };
        for (i, a) in cells(ui, 4, cols, vec2(6., 6.), 32.) {
            if chip(ui, ("history-range", i), a, choices[i], 13., selected == periods[i]) {
                self.period = periods[i];
                self.calendar = None;
            }
        }
        if let Period::Year(year) = self.period {
            let first = log.front().map_or(y, |p| civil_from_days(p.day).0);
            let change = arrows(ui, "recap-year", &format!("{year}"), year > first, year < y);
            if change != 0 {
                self.period = Period::Year(year + change);
                self.calendar = Some(days_from_civil(year + change, 1, 1));
            }
        }
        if self.stats.as_ref().is_none_or(|(d, period, _)| *d != today || *period != self.period) {
            self.stats = Some((today, self.period, Stats::build(log, self.period, today)));
        }
        let (_, _, stats) = self.stats.as_ref()?;
        let mut shared = None;
        let cards = [
            (tr("Listening time"), duration(stats.heard)),
            (tr("Plays"), format_count(stats.plays)),
            (tr("Skips"), format_count(stats.skips)),
        ];
        let cols = if ui.available_width() >= 365. { 3 } else { 1 };
        for (i, a) in cells(ui, 3, cols, vec2(8., 5.), 72.) {
            surface(ui, a, 12., 0.);
            center(ui, sub(a, 2., 8., a.width() - 4., 20.), cards[i].0, 13., Weight::Medium, MUTED);
            center(ui, sub(a, 2., 30., a.width() - 4., 32.), &cards[i].1, 19., Weight::Bold, WHITE);
        }
        if stats.plays > 0 {
            ui.space(4.);
            ui.horizontal(|ui| {
                for (label, i, copy) in [(tr("Save as picture"), Icon::Photo, false), (tr("Copy picture"), Icon::Copy, true)] {
                    if action(ui, label, i, false) {
                        shared = Some((stats.picture(self.period, today), copy));
                    }
                    ui.space(8.);
                }
            });
        }
        para(ui, tr("Listening time includes skipped songs. Only plays without a skip count toward favorites."));
        if let Some(day) = calendar(ui, stats, &mut self.calendar, today) {
            self.stats_tab = false;
            self.day = Some(day);
            self.search.clear();
            self.matches = None;
        }
        for (title, entries) in [
            (tr("Top songs"), &stats.songs),
            (tr("Top artists"), &stats.artists),
            (tr("Favorite playlists"), &stats.playlists),
            (tr("Most skipped"), &stats.skipped),
        ] {
            if entries.is_empty() {
                continue;
            }
            section_title(ui, title);
            for (i, (name, count)) in entries.iter().enumerate() {
                let a = row(ui, 26.);
                text(ui, sub(a, 6., 0., 24., 26.), &(i + 1).to_string(), 14., Weight::Bold, accent_color());
                text(ui, sub(a, 35., 0., a.width() - 95., 26.), name, 14., Weight::Medium, WHITE);
                right(ui, sub(a, a.width() - 58., 0., 50., 26.), &format_count(*count), 14., Weight::Medium, MUTED);
            }
        }
        shared
    }
}

fn arrows(ui: &mut Ui, id: &str, label: &str, prev: bool, next: bool) -> i64 {
    let a = row(ui, 34.);
    center(ui, a, label, 17., Weight::Bold, WHITE);
    if prev && icon(ui, (id, -1), sub(a, 0., 0., 34., 34.), Icon::ChevronLeft, tr("Previous"), false) {
        return -1;
    }
    if next && icon(ui, (id, 1), sub(a, a.width() - 34., 0., 34., 34.), Icon::ChevronRight, tr("Next"), false) {
        return 1;
    }
    0
}

fn calendar(ui: &mut Ui, stats: &Stats, month: &mut Option<i64>, today: i64) -> Option<i64> {
    section_title(ui, tr("Listening calendar"));
    let (y, m, _) = civil_from_days(month.unwrap_or(today));
    let first = days_from_civil(y, m, 1);
    let end = if m == 12 { days_from_civil(y + 1, 1, 1) } else { days_from_civil(y, m + 1, 1) };
    let prev = stats.days.first_key_value().is_some_and(|(&day, _)| day < first);
    match arrows(ui, "history-month", &format!("{y}-{m:02}"), prev, end <= today) {
        -1 => *month = Some(first - 1),
        1 => *month = Some(end),
        _ => {}
    }
    let peak = stats.days.range(first..end).map(|(_, &ms)| ms).max().unwrap_or(1).max(1) as f32;
    let offset = weekday(first);
    let names = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    for (i, a) in cells(ui, 7, 7, vec2(4., 4.), 20.) {
        center(ui, a, tr(names[i]), 12., Weight::Regular, MUTED);
    }
    for (i, a) in cells(ui, (end - first + offset) as usize, 7, vec2(4., 4.), 30.) {
        let day = first + i as i64 - offset;
        if day < first {
            continue;
        }
        let value = stats.days.get(&day);
        let shade = value.map_or(0., |&ms| 0.14 + (ms as f32 / peak).sqrt() * 0.45);
        ui.painter().fill(a, 7., Color::white(0.045).lerp(accent_color(), shade));
        if day == today {
            ui.painter().stroke(a, 7., 1., accent_color());
        }
        center(ui, a, &(day - first + 1).to_string(), 13., Weight::Medium, if value.is_some() { WHITE } else { MUTED });
        if let Some(&ms) = value {
            let label = format!("{} · {} · {}", date(day), duration(ms), tr("Show plays"));
            let (r, _) = hit(ui, ("history-day", day), a, &label);
            if r.hovered {
                tooltip(ui.ctx, r.id, a, &label);
            }
            if r.clicked() {
                return Some(day);
            }
        }
    }
    None
}

impl Desk {
    pub fn listening_page(&mut self, ui: &mut Ui) {
        page_title(ui, tr("Listening history"));
        let log = &mut self.v.listening;
        if let Some(error) = log.error {
            para(ui, tr(error));
        }
        if self.extra.no_local_history {
            para(ui, tr("Recording is off. Turn it on in General settings to remember new plays on this device."));
        }
        if log.loading {
            para(ui, tr("Loading listening history…"));
            return;
        }
        if log.plays.is_empty() {
            state(ui, Icon::Clock, tr("Nothing played yet"), tr("Songs played on this device appear here."), None);
            return;
        }
        for (i, a) in cells(ui, 2, 2, vec2(8., 0.), 34.) {
            let title = [tr("Timeline"), tr("Listening stats")][i];
            if chip(ui, ("history-tab", i), a, title, 14., log.page.stats_tab == (i == 1)) {
                log.page.stats_tab = i == 1;
            }
        }
        if log.page.stats_tab {
            if let Some((picture, copy)) = log.page.recap(ui, &log.plays) {
                self.jobs.share_picture(picture, copy);
            }
        } else if let Some(t) = log.page.timeline(ui, &log.plays, &mut self.v.editing) {
            self.play_once(ui.ctx, &t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(title: &str, day: i64) -> Play {
        let mut p = Play::new(&Track { title: title.into(), ..Track::default() }, &PlayerState::default());
        p.day = day;
        p.source = "Library".into();
        p
    }

    fn results(page: &mut Page, log: &VecDeque<Play>, needle: &str) -> Vec<usize> {
        page.search = needle.into();
        page.filter(log);
        let hits = page.matches.as_ref().unwrap();
        (0..hits.rows.len()).map(|i| hits.index(i)).collect()
    }

    #[test]
    fn incremental_matches_survive_edits_dates_additions_and_eviction() {
        let mut log = VecDeque::from([song("Étude", 1), song("Sky", 2), song("STUDY", 2)]);
        let mut page = Page::default();
        page.filter(&log);
        assert!(page.matches.is_none());
        assert_eq!(results(&mut page, &log, "tu"), [2, 0]);
        log.push_back(song("Study 2", 2));
        page.appended(&log, false);
        assert_eq!(results(&mut page, &log, "TUD"), [3, 2, 0]);
        for (title, expected) in [("Sky", vec![2, 1]), ("Étude", vec![3, 1, 0])] {
            log.pop_front();
            log.push_back(song(title, 3));
            page.appended(&log, true);
            assert_eq!(results(&mut page, &log, "tud"), expected);
        }
        assert_eq!(results(&mut page, &log, "study"), [1, 0]);
        assert_eq!(results(&mut page, &log, "T"), [3, 1, 0]);
        assert_eq!(results(&mut page, &log, " ÉT "), [3]);
        assert!(results(&mut page, &log, "études").is_empty());
        page.day = Some(2);
        assert_eq!(results(&mut page, &log, "library"), [1, 0]);
        assert_eq!(results(&mut page, &log, ""), [1, 0]);
        page.day = None;
        page.filter(&log);
        assert!(page.matches.is_none());
    }

    #[test]
    fn ranking_matches_full_sort_including_ties_at_fifth_place() {
        for size in [0, 3, 5, 6, 10_000] {
            let items: HashMap<_, _> = (0..size).map(|i| (i, (format!("Artist {i}"), (i * 7) % 11))).collect();
            let mut expected: Vec<_> = items.values().cloned().collect();
            expected.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            expected.truncate(5);
            assert_eq!(rank(items), expected);
        }
    }

    #[test]
    fn calendar_boundaries_search_and_favorites_ignore_skips() {
        let today = days_from_civil(2024, 1, 1);
        assert_eq!(weekday(today), 0);
        assert_eq!(Period::Week.days(today + 6), today..today + 7);
        assert_eq!(Period::Year(2024).days(today).count(), 366);
        let mut song = Play::new(
            &Track {
                title: "Étude".into(),
                artist_names: "Player".into(),
                uri: "spotify:track:a".into(),
                ..Track::default()
            },
            &PlayerState {
                from_context: true,
                context_uri: "spotify:playlist:example".into(),
                context_label: "Morning walk".into(),
                ..PlayerState::default()
            },
        );
        song.day = today;
        song.heard_ms = 20_000;
        let mut skipped = song.clone();
        skipped.skipped = true;
        let mut older = song.clone();
        older.day -= 1;
        let log = VecDeque::from([older, song, skipped]);
        let stats = Stats::build(&log, Period::Month, today);
        assert_eq!((stats.heard, stats.plays, stats.skips), (40_000, 1, 1));
        assert_eq!(stats.days.len(), 2);
        assert_eq!(stats.songs[0].1, 1);
        assert_eq!(stats.artists[0], ("Player".into(), 1));
        assert_eq!(stats.playlists[0], ("Morning walk".into(), 1));
        let picture = stats.picture(Period::Year(2024), today);
        assert_eq!((picture.title.as_str(), &picture.songs[0]), ("2024", &("Étude".into(), "Player".into())));
        for query in ["ÉTud", "play", "WALK"] {
            let mut page = Page { day: Some(today), search: query.into(), ..Page::default() };
            page.filter(&log);
            let hits = page.matches.as_ref().unwrap();
            assert_eq!([hits.index(0), hits.index(1)], [2, 1]);
        }
    }
}
