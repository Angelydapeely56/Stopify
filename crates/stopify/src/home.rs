//! Which sections the home page shows, and in what order.
use super::*;

/// The shortcuts at the top have no title of their own.
fn title(s: &HomeSection, grid: bool) -> &str {
    if grid { tr("Quick access") } else { &s.title }
}
fn key(s: &HomeSection) -> &str {
    if s.uri.is_empty() { &s.title } else { &s.uri }
}
/// What the listener chose comes first in its order. A section they have not seen yet stays behind
/// the one Spotify put it behind.
fn arrange<'a>(sections: &'a [HomeSection], order: &[String]) -> Vec<(&'a HomeSection, bool)> {
    let place = |s: &HomeSection| order.iter().position(|k| k == key(s));
    let mut out: Vec<usize> = (0..sections.len()).filter(|n| place(&sections[*n]).is_some()).collect();
    out.sort_by_key(|n| place(&sections[*n]));
    for n in (0..sections.len()).filter(|n| place(&sections[*n]).is_none()) {
        let at = n.checked_sub(1).and_then(|before| out.iter().position(|m| *m == before)).map_or(0, |at| at + 1);
        out.insert(at, n);
    }
    out.into_iter().map(|n| (&sections[n], n == 0)).collect()
}

impl Extras {
    /// The sections to show. `true` marks the grid of shortcuts.
    pub fn home_sections<'a>(&self, h: &'a HomeData) -> Vec<(&'a HomeSection, bool)> {
        let mut all = arrange(&h.sections, &self.home_order);
        all.retain(|(s, _)| !self.home_hides(key(s)));
        all
    }
    fn home_hides(&self, key: &str) -> bool {
        self.home_hidden.iter().any(|(k, _)| k == key)
    }
}

impl Desk {
    pub fn home_settings(&mut self, ui: &mut Ui) {
        self.settings_group(ui, tr("Home page"));
        if !self.fold(ui, "home", tr("Sections on the home page"), "") {
            return;
        }
        let route = Route::home();
        self.ensure(&route);
        let Some(page) = self.pages.get(&route).cloned() else {
            spinner_row(ui);
            return;
        };
        let Page::Home(h) = page.as_ref() else { return };
        para(ui, tr("Move sections with the arrows and turn off the ones you don’t want."));
        // One hidden long ago may not be there today, and has to come back all the same.
        let mut rows: Vec<(String, String)> = arrange(&h.sections, &self.extra.home_order).into_iter().map(|(s, grid)| (key(s).into(), title(s, grid).into())).collect();
        for gone in &self.extra.home_hidden {
            if !rows.iter().any(|r| r.0 == gone.0) {
                rows.push(gone.clone())
            }
        }
        let mut to = None;
        for (n, (key, name)) in rows.iter().enumerate() {
            let shown = !self.extra.home_hides(key);
            let b = self.setting_with(ui, name, 136.);
            for (up, x, i, label) in [(true, 0., Icon::ArrowUp, tr("Move up")), (false, 38., Icon::ArrowDown, tr("Move down"))] {
                let other = if up { n.checked_sub(1) } else { Some(n + 1).filter(|m| *m < rows.len()) };
                let pressed = ui.add_enabled(other.is_some(), |ui| icon(ui, ("home-move", key, up), sub(b, x, 0., 34., 34.), i, &format!("{label}: {name}"), false));
                if let Some(other) = other.filter(|_| pressed) {
                    to = Some((n, other))
                }
            }
            let mut on = shown;
            let r = ui.in_rect(("home-shown", key), sub(b, 84., 3., 52., 32.), |ui| ui.add(Toggle::new(&mut on).scale(0.86).tint(accent_color())));
            ui.ctx.access_label(r.id, name);
            if r.changed() {
                if on {
                    self.extra.home_hidden.retain(|(k, _)| k != key)
                } else {
                    self.extra.home_hidden.push((key.clone(), name.clone()))
                }
                self.save()
            }
        }
        if let Some((a, b)) = to {
            rows.swap(a, b);
            self.extra.home_order = rows.into_iter().map(|r| r.0).collect();
            self.save()
        }
        if !(self.extra.home_order.is_empty() && self.extra.home_hidden.is_empty()) && action(ui, tr("Reset"), Icon::Repeat, false) {
            self.extra.home_order.clear();
            self.extra.home_hidden.clear();
            self.save()
        }
    }
}
fn spinner_row(ui: &mut Ui) {
    let a = row(ui, 48.);
    spinner(ui, a.center(), 0.7)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(names: &[&str]) -> HomeData {
        let section = |n: &&str| HomeSection { uri: format!("spotify:section:{n}"), title: n.to_string(), subtitle: String::new(), cards: vec![] };
        HomeData { sections: names.iter().map(section).collect(), ..Default::default() }
    }
    fn names<'a>(e: &Extras, h: &'a HomeData) -> Vec<&'a str> {
        e.home_sections(h).into_iter().map(|(s, _)| s.title.as_str()).collect()
    }

    #[test]
    fn sections_follow_the_listener_and_new_ones_find_their_place() {
        let mut e = Extras::default();
        let today = home(&["grid", "a", "b", "c"]);
        assert_eq!(names(&e, &today), ["grid", "a", "b", "c"]);
        let keys = |names: &[&str]| names.iter().map(|n| format!("spotify:section:{n}")).collect::<Vec<_>>();
        e.home_order = keys(&["c", "grid", "b", "a"]);
        assert_eq!(names(&e, &today), ["c", "grid", "b", "a"]);
        assert_eq!(e.home_sections(&today).iter().map(|s| s.1).collect::<Vec<_>>(), [false, true, false, false], "the grid stays one wherever it is");
        // Tomorrow b is gone, and two are new.
        assert_eq!(names(&e, &home(&["grid", "x", "a", "c", "y"])), ["c", "y", "grid", "x", "a"]);
        e.home_hidden = vec![("spotify:section:a".into(), "a".into()), ("spotify:section:gone".into(), "gone".into())];
        assert_eq!(names(&e, &today), ["c", "grid", "b"]);
        let saved: Extras = serde_json::from_slice(&serde_json::to_vec(&e).unwrap()).unwrap();
        assert_eq!(names(&saved, &today), ["c", "grid", "b"]);
    }
}
