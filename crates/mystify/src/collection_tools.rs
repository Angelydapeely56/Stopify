//! Local shortcuts and transient state shared by the library, menus and player.
use super::*;
use changes::Change;

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Preferences {
    by_user: HashMap<String, Shortcuts>,
}

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Shortcuts {
    artists: Vec<Card>,
    recent: Vec<LibraryItem>,
}

impl Shortcuts {
    fn remember(&mut self, uri: &str, name: &str) {
        self.recent.retain(|p| p.uri != uri);
        self.recent.insert(
            0,
            LibraryItem {
                uri: uri.into(),
                name: name.into(),
                kind: LibraryKind::Playlist,
                ..Default::default()
            },
        );
        self.recent.truncate(3);
    }
}

#[derive(Default)]
pub struct View {
    pub last_removal: Option<(Change, Instant)>,
    pub jump: Option<Jump>,
    pub target_y: Option<f32>,
    pub highlight: Option<(String, usize, f64)>,
    pub lyrics: LyricSearch,
    stats: Option<(std::sync::Weak<Page>, String)>,
}

#[derive(Default)]
pub struct LyricSearch {
    pub song: String,
    pub query: String,
    pub open: bool,
    pub focus: bool,
}

pub struct Jump {
    pub route: Route,
    pub song: String,
    pub index: usize,
}

impl Jump {
    /// Prefer the playing occurrence, but tolerate edits and re-sorting during playback.
    pub fn row(&self, tracks: &[Track], order: Option<&[usize]>, len: usize) -> Option<usize> {
        let matches = |i: usize| {
            let src = order.map_or(Some(i), |o| o.get(i).copied());
            src.and_then(|j| tracks.get(j))
                .is_some_and(|t| t.uri == self.song)
        };
        if self.index < len && matches(self.index) {
            Some(self.index)
        } else {
            (0..len).find(|&i| matches(i))
        }
    }
}

impl Desk {
    fn shortcuts(&self) -> Option<&Shortcuts> {
        self.extra.collection_tools.by_user.get(&self.jobs.user)
    }

    fn shortcuts_mut(&mut self) -> &mut Shortcuts {
        self.extra
            .collection_tools
            .by_user
            .entry(self.jobs.user.clone())
            .or_default()
    }

    pub fn recent_playlists(&self) -> &[LibraryItem] {
        self.shortcuts().map_or(&[], |s| &s.recent)
    }

    pub fn remember_playlist(&mut self, uri: &str, name: &str) {
        self.shortcuts_mut().remember(uri, name);
        self.save();
    }

    pub fn forget_playlist(&mut self, uri: &str) {
        if self.recent_playlists().iter().any(|p| p.uri == uri) {
            self.shortcuts_mut().recent.retain(|p| p.uri != uri);
            self.save();
        }
    }

    pub fn favorite_artists(&self) -> &[Card] {
        self.shortcuts().map_or(&[], |s| &s.artists)
    }

    pub fn toggle_favorite_artist(&mut self, ctx: &mut Context, uri: String, name: String) {
        if self.favorite_artists().iter().any(|c| c.uri == uri) {
            self.shortcuts_mut().artists.retain(|c| c.uri != uri);
            ctx.toast(Some(Icon::Check), tr("Removed from favorite artists"));
        } else {
            let art = match self.pages.get(&Route::item(&uri)).map(AsRef::as_ref) {
                Some(Page::Artist(a)) => Some(&a.art),
                _ => self.library().iter().find(|a| a.uri == uri).map(|a| &a.art),
            }
            .or_else(|| {
                self.pages.values().find_map(|page| {
                    let card = match page.as_ref() {
                        Page::Home(h) => h.sections.iter().flat_map(|s| &s.cards).find(|c| c.uri == uri),
                        Page::Search(s) => s.artists.iter().find(|c| c.uri == uri),
                        Page::Cards(s) => s.cards.iter().find(|c| c.uri == uri),
                        _ => None,
                    };
                    card.map(|c| &c.art)
                })
            })
            .cloned()
            .unwrap_or_default();
            self.shortcuts_mut().artists.insert(
                0,
                Card {
                    uri,
                    title: name,
                    art,
                    kind: EntityKind::Artist,
                    round: true,
                    subtitle: "Artist".into(),
                    color: None,
                    track: None,
                },
            );
            ctx.toast(Some(Icon::Heart), tr("Added to favorite artists on Home"));
        }
        self.save();
        ctx.request_repaint();
    }

    pub fn jump_to_playing(&mut self, ctx: &mut Context) {
        let Some(t) = &self.audio.now_playing else {
            ctx.toast(Some(Icon::Info), tr("Nothing is playing"));
            return;
        };
        let source = &self.audio.context_uri;
        let route = if source == LOCAL || local_files::is_local_uri(&t.uri) {
            Some(Route::Files)
        } else {
            Route::link(source)
                .filter(|r| {
                    let u = r.uri();
                    (u == LIKED
                        || u.starts_with("spotify:playlist:")
                        || u.starts_with("spotify:album:")
                        || u.starts_with("spotify:artist:")
                        || u.starts_with("spotify:show:"))
                        && !mystify_core::dj::is_uri(u)
                })
                .or_else(|| t.album.as_ref().and_then(|album| Route::link(&album.uri)))
                .or_else(|| Route::link(&t.uri))
        };
        let Some(route) = route else {
            ctx.toast(Some(Icon::Info), tr("No source for this song"));
            return;
        };
        let jump = Jump {
            route: route.clone(),
            song: t.uri.clone(),
            index: self.audio.context_index,
        };
        if route.uri().starts_with("spotify:artist:") {
            self.v.opened.insert(format!("{route:?}"));
        }
        self.v.fullscreen = false;
        self.v.local_filter.clear();
        self.close_playlist_find(ctx);
        self.go(route);
        self.v.collection_tools.jump = Some(jump);
        self.v.collection_tools.highlight = None;
        ctx.request_repaint();
    }

    /// Resolve the scroll position before the list skips offscreen rows.
    pub fn locate_song(
        &mut self,
        ui: &mut Ui,
        tracks: &[Track],
        order: Option<&[usize]>,
        n: usize,
        top: f32,
        step: f32,
    ) {
        if self.v.rendering_old {
            return;
        }
        let Some(jump) = self.v.collection_tools.jump.take() else {
            return;
        };
        if jump.route != self.route {
            return;
        }
        if let Some(i) = jump.row(tracks, order, n) {
            self.v.collection_tools.target_y = Some(top + (i as f32 + 0.5) * step);
            self.v.collection_tools.highlight = Some((jump.song, i, ui.ctx.time + 2.));
            ui.ctx.request_repaint_after(Duration::from_secs(2));
        } else {
            ui.ctx
                .toast(Some(Icon::Info), tr("Playing song isn’t in this list"));
        }
    }

    pub fn highlight_song(&self, ui: &mut Ui, t: &Track, i: usize, b: Rect) {
        if self
            .v
            .collection_tools
            .highlight
            .as_ref()
            .is_some_and(|(song, row, until)| {
                ui.ctx.time < *until && *row == i && t.uri == *song && !self.v.rendering_old
            })
        {
            ui.painter().stroke(b.shrink(1.), 6., 1.6, accent_color());
        }
    }

    pub fn middle_queue(&mut self, ui: &mut Ui, b: Rect, t: &Track) {
        if ui.enabled
            && ui.ctx.input.middle_clicked
            && !self.v.rendering_old
            && self.over(ui, b)
            && self.v.credits.is_none()
            && self.v.artist_modal.is_none()
            && !self.updater.visible()
            && self.v.enlarged_art.is_none()
            && t.narration.is_none()
        {
            ui.ctx.input.middle_clicked = false;
            if !t.is_playable() {
                ui.ctx.toast(Some(Icon::Info), tr("This song is not available."));
            } else if self.track_blocked(t) {
                ui.ctx.toast(Some(Icon::Warning), tr("This artist is blocked."));
            } else {
                self.queue_track_active(t, false);
                ui.ctx.toast(Some(Icon::Queue), tr("Added to queue"));
            }
        }
    }

    pub fn playlist_summary(&mut self, ui: &mut Ui, l: &PlaylistPage) {
        let undo = self.can_restore_song(&l.uri);
        if l.tracks.is_empty() && !undo {
            return;
        }
        let key = format!("stats-{}", l.uri);
        let mut open = self.v.opened.contains(&key);
        let bar = row(ui, 28.);
        let half = if undo { bar.width() * 0.5 } else { bar.width() };
        let label = if open {
            tr("Hide playlist stats")
        } else {
            tr("Playlist stats")
        };
        if !l.tracks.is_empty()
            && link_text_ex(
                ui,
                "playlist-stats",
                sub(bar, 0., 0., half, 28.),
                label,
                13.,
                Weight::Semibold,
                MUTED,
            )
            .0
        {
            open = !open;
            if open {
                self.v.opened.insert(key);
            } else {
                self.v.opened.remove(&key);
            }
        }
        if undo
            && link_text_ex(
                ui,
                "undo-remove",
                sub(bar, half, 0., half, 28.),
                tr("Undo removal"),
                13.,
                Weight::Semibold,
                accent_color(),
            )
            .0
        {
            self.undo_song_removal(ui.ctx);
        }
        if open && !l.tracks.is_empty() {
            if let Some(page) = self.pages.get(&self.route).filter(|_| !self.v.rendering_old) {
                let source = Arc::downgrade(page);
                let stats = &mut self.v.collection_tools.stats;
                if stats.as_ref().is_none_or(|(old, _)| !old.ptr_eq(&source)) {
                    *stats = Some((source, playlist_stats(&l.tracks)));
                }
                if let Some((_, line)) = stats {
                    settings::setting_hint(ui, line);
                }
            }
        }
        ui.space(6.);
    }
}

fn playlist_stats(tracks: &[Track]) -> String {
    let mut artists: HashMap<&str, (&str, usize)> = HashMap::new();
    let mut songs = HashSet::new();
    let mut duplicates = 0;
    let mut total = 0;
    for t in tracks {
        total += t.duration_ms;
        if !t.uri.is_empty() && !songs.insert(&t.uri) {
            duplicates += 1;
        }
        for artist in &t.artists {
            if artist.name.trim().is_empty() {
                continue;
            }
            let key = if artist.uri.is_empty() {
                &artist.name
            } else {
                &artist.uri
            };
            artists.entry(key).or_insert((&artist.name, 0)).1 += 1;
        }
        if t.artists.is_empty() && !t.artist_names.trim().is_empty() {
            artists.entry(&t.artist_names).or_insert((&t.artist_names, 0)).1 += 1;
        }
    }
    let mut facts = vec![
        tf(
            if artists.len() == 1 {
                "{count} artist"
            } else {
                "{count} artists"
            },
            &[("count", &format_count(artists.len() as u64))],
        ),
        tf(
            if duplicates == 1 {
                "{count} duplicate"
            } else {
                "{count} duplicates"
            },
            &[("count", &format_count(duplicates))],
        ),
        tf(
            "Average length {time}",
            &[("time", &format_ms(total / tracks.len().max(1) as u64))],
        ),
    ];
    if let Some(&(name, count)) = artists
        .values()
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(a.0)))
    {
        facts.push(tf(
            "Top artist {name} ({count})",
            &[("name", name), ("count", &count.to_string())],
        ));
    }
    facts.join("   ·   ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_destinations_are_distinct_and_per_account() {
        let mut p = Preferences::default();
        for uri in ["one", "two", "three", "four", "two"] {
            p.by_user.entry("alice".into()).or_default().remember(uri, uri);
        }
        let restored: Preferences = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        let items = &restored.by_user["alice"].recent;
        assert_eq!(
            items.iter().map(|p| p.uri.as_str()).collect::<Vec<_>>(),
            ["two", "four", "three"]
        );
        assert!(!restored.by_user.contains_key("bob"));
    }

    #[test]
    fn playlist_stats_count_repeated_copies_and_average_all_rows() {
        let song = |uri: &str, name: &str, duration_ms| Track {
            uri: uri.into(),
            artist_names: name.into(),
            duration_ms,
            ..Default::default()
        };
        let result = playlist_stats(&[
            song("track:a", "River", 120_000),
            song("track:a", "River", 120_000),
            song("track:b", "Sky", 210_000),
        ]);
        assert!(result.contains("River"));
        assert!(result.contains("2:30"));
        assert!(result.contains(&tf("{count} duplicate", &[("count", &format_count(1))])));
    }

    #[test]
    fn jump_preserves_duplicate_occurrences_and_finds_resorted_songs() {
        let songs = ["a", "b", "a"].map(|uri| Track {
            uri: uri.into(),
            ..Default::default()
        });
        let jump = Jump {
            song: "a".into(),
            index: 2,
            route: Route::Files,
        };
        assert_eq!(jump.row(&songs, None, 3), Some(2));
        assert_eq!(jump.row(&songs, Some(&[2, 0, 1]), 3), Some(0));
        assert_eq!(jump.row(&songs, Some(&[1]), 1), None);
    }
}
