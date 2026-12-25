//! Sections that Stopify adds to the home page. They stand among those of Spotify, so the
//! listener can move and hide them the same way.
use super::*;

const OWN: &str = "stopify:section:";
/// How often the new releases are asked for while the app stays open.
const RELEASES_EVERY: Duration = Duration::from_secs(3 * 3600);

fn section(id: &str, title: &str, cards: Vec<Card>) -> HomeSection {
    HomeSection { uri: format!("{OWN}{id}"), title: title.into(), subtitle: String::new(), cards }
}

#[derive(Default)]
pub struct OwnSections {
    asked: Option<Instant>,
    /// Releases that were not there the last time.
    fresh: HashSet<String>,
    /// The listener has not been shown them.
    unseen: bool,
}

impl OwnSections {
    pub fn is_fresh(&self, uri: &str) -> bool {
        self.fresh.contains(uri)
    }
    /// `seen` is `None` the first time, when everything would count as new.
    fn compare(&mut self, seen: Option<&[String]>, releases: &[Card]) {
        let Some(seen) = seen else {
            self.unseen = true;
            return;
        };
        let new = releases.iter().map(|c| &c.uri).filter(|uri| !seen.contains(uri));
        for uri in new {
            self.unseen |= self.fresh.insert(uri.clone());
        }
    }
}

impl Desk {
    fn releases(&self) -> &[Card] {
        match self.pages.get(&Route::Releases).map(AsRef::as_ref) {
            Some(Page::Cards(p)) => &p.cards,
            _ => &[],
        }
    }

    /// Called when a page has arrived that the sections are made of or stand on.
    pub(crate) fn own_sections(&mut self, arrived: &Route) {
        match arrived {
            Route::Home(f) if f.is_empty() => {
                if self.v.own.asked.is_none_or(|at| at.elapsed() > RELEASES_EVERY) && !self.loading.contains_key(&Route::Releases) {
                    self.v.own.asked = Some(Instant::now());
                    self.reload(Route::Releases);
                }
            }
            Route::Releases => {
                let mut own = std::mem::take(&mut self.v.own);
                own.compare(self.extra.seen_releases.as_deref(), self.releases());
                self.v.own = own;
            }
            _ => return,
        }
        let sections = [section("new-releases", "New releases", self.releases().to_vec())];
        let Some(page) = self.pages.get_mut(&Route::home()) else { return };
        if let Page::Home(h) = Arc::make_mut(page) {
            place(h, sections);
        }
    }

    /// The home page is on the screen, and with it the new releases.
    pub(crate) fn releases_seen(&mut self) {
        if std::mem::take(&mut self.v.own.unseen) {
            self.extra.seen_releases = Some(self.releases().iter().map(|c| c.uri.clone()).collect());
            self.save();
        }
    }
}

/// Behind the shortcuts, which are always the first of Spotify.
fn place(h: &mut HomeData, own: impl IntoIterator<Item = HomeSection>) {
    h.sections.retain(|s| !s.uri.starts_with(OWN));
    if h.sections.is_empty() {
        return;
    }
    let own = own.into_iter().filter(|s| !s.cards.is_empty());
    h.sections.splice(1..1, own);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(uri: &str) -> Card {
        as_card(&Track { uri: uri.into(), ..Default::default() })
    }

    #[test]
    fn own_sections_replace_themselves_behind_the_shortcuts() {
        let spotify = |id: &str| HomeSection { uri: format!("spotify:section:{id}"), title: id.into(), subtitle: String::new(), cards: vec![] };
        let mut h = HomeData { sections: vec![spotify("grid"), spotify("a")], ..Default::default() };
        for _ in 0..2 {
            place(&mut h, [section("x", "X", vec![card("1")]), section("empty", "E", vec![])]);
            assert_eq!(h.sections.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), ["grid", "X", "a"]);
        }
        let mut nothing = HomeData::default();
        place(&mut nothing, [section("x", "X", vec![card("1")])]);
        assert!(nothing.sections.is_empty(), "without shortcuts the first one would be drawn as a grid");
    }

    #[test]
    fn only_what_came_since_the_last_time_is_new() {
        let mut own = OwnSections::default();
        own.compare(None, &[card("a")]);
        assert!(own.unseen && !own.is_fresh("a"), "nothing is marked on the first day");
        own.unseen = false;
        own.compare(Some(&["a".into()]), &[card("a")]);
        assert!(!own.unseen);
        own.compare(Some(&["a".into()]), &[card("b"), card("a")]);
        assert!(own.unseen && own.is_fresh("b") && !own.is_fresh("a"));
    }
}
