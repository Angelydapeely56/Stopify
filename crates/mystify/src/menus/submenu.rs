//! The second menu beside an entry, among them the playlist picker.
use super::*;

impl Desk {
    pub(super) fn pick_items(&self, pick: &PickState) -> Vec<LibraryItem> {
        let source: Vec<LibraryItem> = if pick.folder.is_some() {
            pick.items.clone().unwrap_or_default()
        } else {
            let recent = self.recent_playlists();
            let mut items: Vec<_> = recent.iter().map(|p| {
                self.library().iter().find(|item| item.uri == p.uri).unwrap_or(p).clone()
            }).collect();
            items.extend(self.library().iter().filter(|i| {
                matches!(i.kind, LibraryKind::LikedSongs | LibraryKind::Playlist | LibraryKind::Folder)
                    && !recent.iter().any(|p| p.uri == i.uri)
            }).cloned());
            items
        };
        let q = pick.query.trim().to_lowercase();
        source
            .into_iter()
            .filter(|i| q.is_empty() || i.name.to_lowercase().contains(&q))
            .collect()
    }

    pub(super) fn submenu_size(&self, ctx: &Context, sub: &Submenu) -> Vec2 {
        match sub {
            Submenu::Snooze => vec2(190., ROW_H * 3. + MENU_PAD * 2. + 2.),
            Submenu::Sleep => {
                let rows = 7 + if self.v.sleep.is_some() { 1 } else { 0 };
                let extra = if self.v.sleep.is_some() {
                    DIVIDER_H
                } else {
                    0.
                };
                vec2(226., ROW_H * rows as f32 + extra + MENU_PAD * 2. + 2.)
            }
            Submenu::Artists(artists) => {
                let rows = artists.len().max(1);
                vec2(236., ROW_H * rows as f32 + MENU_PAD * 2. + 2.)
            }
            Submenu::Pick(pick) => {
                let items = self.pick_items(pick);
                let rows = if pick.loading || items.is_empty() {
                    1
                } else {
                    items.len()
                };
                let list_h = (rows as f32 * ROW_H).min(ROW_H * 9.);
                let back = if pick.folder.is_some() { 34. } else { 0. };
                let h = MENU_PAD * 2. + 42. + back + ROW_H + 10. + list_h + 4.;
                vec2(PICK_W, h.clamp(220., (ctx.screen.height() - 24.).max(220.)))
            }
        }
    }

    pub(super) fn submenu_area(&self, ctx: &Context, sub: &Submenu) -> Rect {
        Rect::from_min_size(self.v.submenu_pos, self.submenu_size(ctx, sub)).clamp_inside(ctx.screen.shrink(8.))
    }

    pub(super) fn submenu_pos(ctx: &Context, anchor: Rect, size: Vec2) -> Vec2 {
        let screen = ctx.screen.shrink(10.);
        let x = if anchor.right() + 8. + size.x <= screen.right() {
            anchor.right() + 8.
        } else {
            (anchor.left() - 8. - size.x).max(screen.left())
        };
        let y = anchor.top().min(screen.bottom() - size.y).max(screen.top());
        vec2(x, y)
    }

    pub(super) fn same_submenu(sub: &Submenu, kind: &SubKind) -> bool {
        match (sub, kind) {
            (Submenu::Sleep, SubKind::Sleep) => true,
            (Submenu::Snooze, SubKind::Snooze) => true,
            (Submenu::Artists(a), SubKind::Artists(b)) => {
                a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x.uri == y.uri)
            }
            (Submenu::Pick(p), SubKind::Pick(t)) => p.track.uri == t.uri,
            _ => false,
        }
    }

    pub(super) fn draw_submenu(&self, ui: &mut Ui, menu_sub: &mut Submenu) -> Option<SubAction> {
        ui.spacing = 0.;
        match menu_sub {
            Submenu::Snooze => {
                for (label, days) in [(tr("1 day"), 1), (tr("7 days"), 7), (tr("30 days"), 30)] {
                    if submenu_row(ui, label, None, false).clicked {
                        return Some(SubAction::Do(Do::Snooze(days)));
                    }
                }
                None
            }
            Submenu::Sleep => {
                for (label, choice) in [
                    (tr("5 minutes"), SleepChoice::Minutes(5)),
                    (tr("10 minutes"), SleepChoice::Minutes(10)),
                    (tr("15 minutes"), SleepChoice::Minutes(15)),
                    (tr("30 minutes"), SleepChoice::Minutes(30)),
                    (tr("45 minutes"), SleepChoice::Minutes(45)),
                    (tr("1 hour"), SleepChoice::Minutes(60)),
                    (tr("End of track"), SleepChoice::EndOfTrack),
                ] {
                    let item = submenu_row(ui, label, None, false);
                    if item.clicked {
                        return Some(SubAction::Do(Do::Sleep(choice)));
                    }
                }
                if self.v.sleep.is_some() && submenu_divider(ui, tr("Turn off timer"), false) {
                    return Some(SubAction::Do(Do::Sleep(SleepChoice::Cancel)));
                }
                None
            }
            Submenu::Artists(artists) => {
                if artists.is_empty() {
                    submenu_label_row(ui, tr("No artists listed"));
                    return None;
                }
                for ar in artists.iter() {
                    let item = submenu_row(ui, &ar.name, Some(Icon::User), false);
                    if item.clicked {
                        return Some(SubAction::Do(Do::Open(Route::item(&ar.uri))));
                    }
                }
                None
            }
            Submenu::Pick(pick) => {
                let sr = row(ui, 42.);
                let hint = if pick.folder.is_some() {
                    tr("Search this folder")
                } else {
                    tr("Search playlists")
                };
                let r = ui.in_rect("pick-search", sr, |ui| {
                    ui.add(
                        TextEdit::new(&mut pick.query)
                            .search()
                            .hint(hint)
                            .width(sr.width()),
                    )
                });
                if pick.focus {
                    ui.ctx.set_focus(Some(r.id));
                    pick.focus = false;
                }
                if let Some(folder) = pick.folder.clone() {
                    let b = row(ui, 34.);
                    let (r, h) = hit(ui, "pick-back", b, tr("Back"));
                    ui.painter().fill(b, 11., Color::white(0.06 * h));
                    ui.painter().icon(
                        vec2(b.left() + 14., b.center().y),
                        16.,
                        Icon::ChevronLeft,
                        MUTED.lerp(WHITE, h),
                    );
                    text(
                        ui,
                        sub(b, 32., 0., b.width() - 40., 34.),
                        &tf("Back to playlists  ·  {name}", &[("name", &folder.name)]),
                        13.5,
                        Weight::Medium,
                        MUTED.lerp(WHITE, h),
                    );
                    if r.clicked() {
                        return Some(SubAction::Pick(PickAction::Back));
                    }
                }
                let track = pick.track.clone();
                let create = submenu_row(ui, tr("Create playlist"), Some(Icon::Plus), false);
                if create.clicked {
                    return Some(SubAction::Pick(PickAction::Create(track)));
                }
                let line = row(ui, 10.);
                ui.painter().fill(
                    rect(line.left() + 8., line.center().y, line.width() - 16., 1.),
                    0.,
                    Color::white(0.10),
                );
                let list_h = ui.available_height().max(60.);
                if let Some(err) = pick.error {
                    let mut retry = false;
                    ScrollArea::new()
                        .id("pick-list")
                        .height(list_h)
                        .show(ui, |ui| {
                            let a = row(ui, 68.);
                            center(ui, a, tr(err), 13.5, Weight::Regular, MUTED);
                            let b = row(ui, 34.);
                            let w = 132.;
                            if pill(
                                ui,
                                "pick-retry",
                                rect(b.center().x - w * 0.5, b.top(), w, 34.),
                                tr("Try again"),
                                Some(Icon::Repeat),
                                false,
                            ) {
                                retry = true;
                            }
                        });
                    if retry {
                        if let Some(folder) = pick.folder.clone() {
                            return Some(SubAction::Pick(PickAction::OpenFolder(folder)));
                        }
                    }
                    return None;
                }
                if pick.loading {
                    ScrollArea::new()
                        .id("pick-list")
                        .height(list_h)
                        .show(ui, |ui| {
                            let a = row(ui, 76.);
                            spinner(ui, a.center(), 1.);
                        });
                    return None;
                }
                let items = self.pick_items(pick);
                if items.is_empty() {
                    ScrollArea::new()
                        .id("pick-list")
                        .height(list_h)
                        .show(ui, |ui| {
                            let a = row(ui, 54.);
                            center(
                                ui,
                                a,
                                if pick.query.trim().is_empty() {
                                    tr("No playlists yet")
                                } else {
                                    tr("No matching playlists")
                                },
                                13.5,
                                Weight::Regular,
                                MUTED,
                            );
                        });
                    return None;
                }
                let mut action = None;
                ScrollArea::new()
                    .id("pick-list")
                    .height(list_h)
                    .fade(6., 14.)
                    .show(ui, |ui| {
                        ui.spacing = 0.;
                        for (n, item) in items.iter().enumerate() {
                            if action.is_some() {
                                break;
                            }
                            let b = row(ui, ROW_H);
                            if !ui.clip.intersects(&b) {
                                continue;
                            }
                            let (r, h) = hit(
                                ui,
                                ("pick-item", n, &item.uri),
                                b,
                                item_title(&item.uri, &item.name),
                            );
                            ui.painter().fill(b, 11., Color::white(0.085 * h));
                            let is_folder = item.kind == LibraryKind::Folder;
                            let is_liked = item.kind == LibraryKind::LikedSongs;
                            let icon = if is_folder {
                                Icon::Folder
                            } else if is_liked {
                                Icon::Heart
                            } else if pick.folder.is_none() && self.recent_playlists().iter().any(|p| p.uri == item.uri) {
                                Icon::Clock
                            } else {
                                Icon::Music
                            };
                            let ic = if is_liked { PINK } else { MUTED.lerp(WHITE, h) };
                            ui.painter()
                                .icon(vec2(b.left() + 19., b.center().y), 17., icon, ic);
                            let c = MUTED.lerp(WHITE, h);
                            text(
                                ui,
                                sub(b, 40., 0., b.width() - 72., ROW_H),
                                item_title(&item.uri, &item.name),
                                14.5,
                                Weight::Medium,
                                c,
                            );
                            if is_folder {
                                ui.painter().icon(
                                    vec2(b.right() - 18., b.center().y),
                                    15.,
                                    Icon::ChevronRight,
                                    MUTED,
                                );
                            }
                            if r.clicked() {
                                if is_folder {
                                    action = Some(PickAction::OpenFolder(item.clone()));
                                } else {
                                    action = Some(PickAction::Add(item.clone(), track.clone()));
                                }
                            }
                        }
                    });
                action.map(SubAction::Pick)
            }
        }
    }
}

fn submenu_row(ui: &mut Ui, label: &str, icon: Option<Icon>, danger: bool) -> SubRow {
    let b = row(ui, ROW_H);
    if !ui.clip.intersects(&b) {
        return SubRow { clicked: false };
    }
    let (r, h) = hit(ui, ("submenu-row", label), b, label);
    let down = press(ui, &r);
    let item = b.shrink(down * 1.5);
    let color = if danger { PINK } else { MUTED.lerp(WHITE, h) };
    let mut p = ui.painter();
    p.fill(item, 12., Color::white(0.105 * h));
    p.stroke(item, 12., 1., Color::white(0.075 * h));
    if let Some(icon) = icon {
        p.icon(vec2(item.left() + 20., item.center().y), 18., icon, color);
    }
    drop(p);
    text(
        ui,
        sub(
            item,
            if icon.is_some() { 42. } else { 14. },
            0.,
            item.width() - if icon.is_some() { 48. } else { 20. },
            ROW_H,
        ),
        label,
        14.5,
        Weight::Medium,
        if danger { PINK } else { WHITE },
    );
    SubRow {
        clicked: r.clicked(),
    }
}

fn submenu_label_row(ui: &mut Ui, label: &str) {
    let a = row(ui, 54.);
    center(ui, a, label, 13.5, Weight::Regular, MUTED);
}

fn submenu_divider(ui: &mut Ui, label: &str, danger: bool) -> bool {
    let sp = row(ui, DIVIDER_H);
    ui.painter().fill(
        rect(sp.left() + 10., sp.center().y, sp.width() - 20., 1.),
        0.,
        Color::white(0.09),
    );
    submenu_row(ui, label, None, danger).clicked
}
