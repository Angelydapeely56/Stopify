//! The page of one extension.
use super::fields::Act;
use super::*;

impl Desk {
    pub(super) fn extension_detail(&mut self, ui: &mut Ui, file: &str) {
        let Some(found_ext) = self.extensions.list.iter().find(|f| f.file == file) else {
            ui.spacing = 10.;
            if state(
                ui,
                Icon::Layers,
                tr("Extension not found"),
                tr("This extension may have been removed or renamed."),
                Some((tr("Back to Extensions"), Icon::ChevronLeft)),
            ) {
                self.v.next_transition = Some(Transition::SlideX(-1.0));
                self.go(Route::extensions());
            }
            return;
        };
        let item = self.snapshot_extension(found_ext, true);

        let w = ui.available_width().min(1040.);
        let mut go_back = false;
        let mut enlarge: Option<(ImageSet, Rect)> = None;
        let mut acts = Vec::new();

        ui.vertical(w, |ui| {
            ui.spacing = 12.;

            // Top back navigation row.
            let nav = row(ui, 36.);
            let back_w = button_width(ui, tr("Extensions"), 13.5, 38., 116.);
            if pill(
                ui,
                "ext-detail-back",
                sub(nav, 0., 0., back_w, 34.),
                tr("Extensions"),
                Some(Icon::ChevronLeft),
                false,
            ) {
                go_back = true;
            }
            right(
                ui,
                sub(nav, back_w + 12., 0., (nav.width() - back_w - 12.).max(60.), 34.),
                if item.bundled { tr("Built-in extension") } else { &item.file },
                12.5,
                Weight::Medium,
                faint_color(),
            );

            self.detail_hero(ui, &item, &mut enlarge, &mut acts);
            detail_about(ui, &item);
            self.detail_images(ui, &item, &mut enlarge);
            detail_usage(ui, &item);
            self.detail_settings(ui, &item, &mut acts);
            self.detail_source(ui, &item);
            ui.space(20.);
        });

        for act in acts {
            go_back |= self.carry_out(ui.ctx, &item.file, &item.meta.name, act);
        }
        if let Some((art, source)) = enlarge {
            self.v.enlarged_art = Some(ArtworkPreview {
                art,
                source,
                round: false,
                gallery: true,
                opened: ui.ctx.time,
                closing: None,
            });
        }
        if go_back {
            self.v.next_transition = Some(Transition::SlideX(-1.0));
            self.go(Route::extensions());
        }
    }

    fn detail_hero(&mut self, ui: &mut Ui, item: &ExtSnapshot, enlarge: &mut Option<(ImageSet, Rect)>, acts: &mut Vec<Act>) {
        detail_card(ui, ("ext-hero", &item.file), |ui| {
            let top = row(ui, 82.);
            let icon_rect = sub(top, 0., 3., 76., 76.);
            if let Some(art) = item
                .meta
                .images
                .first()
                .and_then(|raw| extension_image_set(raw))
            {
                self.cover(ui, icon_rect, &art, false, item.meta.display_icon());
                let (ir, _) = hit(ui, ("ext-hero-img", &item.file), icon_rect, tr("View image"));
                if ir.clicked() {
                    *enlarge = Some((art, icon_rect));
                }
            } else {
                let (back, front) = if item.error.is_some() {
                    (PINK.fade(0.2), PINK)
                } else if item.enabled {
                    (accent_color().fade(0.22), accent_color().lerp(WHITE, 0.3))
                } else {
                    (Color::white(0.08), WHITE)
                };
                let mut p = ui.painter();
                p.fill(icon_rect, 18., back);
                p.icon(icon_rect.center(), 34., item.meta.display_icon(), front);
            }

            // Right-side enable switch.
            let switch_w = 54.;
            let title_w = (top.width() - 94. - switch_w - 16.).max(100.);
            text(
                ui,
                sub(top, 92., 2., title_w, 34.),
                &item.meta.name,
                24.,
                Weight::Bold,
                WHITE,
            );

            // Status badge + version + author line.
            let status_end = draw_status_badge(
                ui,
                vec2(top.left() + 92., top.top() + 40.),
                item,
                false,
            );
            let mut facts: Vec<String> = Vec::new();
            if !item.meta.version.is_empty() {
                facts.push(format!("v{}", item.meta.version));
            }
            if !item.meta.author.is_empty() {
                facts.push(format!("by {}", item.meta.author));
            }
            if !item.bundled {
                facts.push(item.file.clone());
            } else {
                facts.push(tr("Comes with Stopify").to_owned());
            }
            let facts_x = status_end + 10.;
            let facts_w = (top.left() + 92. + title_w - facts_x).max(0.);
            if facts_w > 40. {
                text(
                    ui,
                    rect(facts_x, top.top() + 39., facts_w, 22.),
                    &facts.join(" • "),
                    13.,
                    Weight::Medium,
                    MUTED,
                );
            }

            // Category tags row if present.
            if !item.meta.tags.is_empty() {
                let mut tx = top.left() + 92.;
                let max_x = top.right() - switch_w - 16.;
                for tag in &item.meta.tags {
                    let tw = ui.ctx.measure(tag, 11.5, Weight::Semibold).x + 16.;
                    if tx + tw > max_x {
                        break;
                    }
                    let tr_rect = rect(tx, top.top() + 62., tw, 20.);
                    ui.painter().fill(tr_rect, Corner::Capsule, Color::white(0.075));
                    center(ui, tr_rect, tag, 11.5, Weight::Semibold, muted_color());
                    tx += tw + 6.;
                }
            }

            let mut on = item.enabled;
            let sw_rect = sub(top, top.width() - switch_w, 22., switch_w, 34.);
            let sw = ui.in_rect(("ext-detail-toggle", &item.file), sw_rect, |ui| {
                ui.add(Toggle::new(&mut on).scale(0.95).tint(accent_color()))
            });
            ui.ctx.access_label(sw.id, &item.meta.name);
            if sw.changed() {
                acts.push(Act::Enable(!item.enabled));
            }

            ui.space(4.);
            // Action toolbar.
            ui.horizontal(|ui| {
                if item.enabled && action(ui, tr("Reload"), Icon::Repeat, false) {
                    acts.push(Act::Reload);
                }
                if action(ui, tr("View log"), Icon::Info, false) {
                    acts.push(Act::ShowLog);
                }
                if action(ui, tr("Clear data"), Icon::Trash, false) {
                    acts.push(Act::ClearData);
                }
                if !item.bundled && action(ui, tr("Remove"), Icon::Close, false) {
                    acts.push(Act::Remove);
                }
            });
            if !item.meta.homepage.is_empty() {
                ui.hyperlink(tr("Open homepage"), &item.meta.homepage);
            }

            if item.needs_more {
                ui.space(2.);
                note(
                    ui,
                    tr("This extension now asks for additional permissions. Turn it off and on again to allow."),
                    PINK,
                );
            }
            if let Some(error) = &item.error {
                ui.space(2.);
                note(ui, &ellipsize(&short_error(error, &item.file), 400), PINK);
            }
        });
    }

    fn detail_images(&mut self, ui: &mut Ui, item: &ExtSnapshot, enlarge: &mut Option<(ImageSet, Rect)>) {
        let gallery: Vec<ImageSet> = item
            .meta
            .images
            .iter()
            .filter_map(|raw| extension_image_set(raw))
            .collect();
        if !gallery.is_empty() {
            detail_card(ui, ("ext-images", &item.file), |ui| {
                section_heading(ui, tr("Images & Previews"));
                let gw = ui.available_width();
                let gap = 12.;
                let cols = if gallery.len() == 1 || gw < 520. { 1 } else { 2 };
                let img_w = (gw - gap * (cols as f32 - 1.)) / cols as f32;
                let img_h = (img_w * 0.58).clamp(160., 340.);
                for chunk in gallery.chunks(cols) {
                    let strip = row(ui, img_h);
                    for (idx, art) in chunk.iter().enumerate() {
                        let slot = sub(strip, idx as f32 * (img_w + gap), 0., img_w, img_h);
                        let (ir, ih) = hit(
                            ui,
                            ("ext-gallery-img", &item.file, idx),
                            slot,
                            tr("Enlarge image"),
                        );
                        {
                            let mut p = ui.painter();
                            p.fill(slot, 12., Color::black(0.32));
                            p.stroke(slot, 12., 1., Color::white(0.08 + 0.16 * ih));
                        }
                        self.cover_plain(ui, slot.shrink(4.), art, Icon::Photo);
                        if ih > 0.05 {
                            let hint = Rect::from_center_size(
                                vec2(slot.right() - 24., slot.bottom() - 24.),
                                Vec2::splat(30.),
                            );
                            ui.painter().fill(hint, Corner::Capsule, Color::black(0.6 * ih));
                            ui.painter().icon(
                                hint.center(),
                                14.,
                                Icon::ArrowsOut,
                                WHITE.fade(ih),
                            );
                        }
                        if ir.clicked() {
                            *enlarge = Some((art.clone(), slot));
                        }
                    }
                }
            });
        }
    }

    fn detail_settings(&mut self, ui: &mut Ui, item: &ExtSnapshot, acts: &mut Vec<Act>) {
        if item.enabled && !item.settings.is_empty() {
            if let Some(run_id) = item.run_id {
                let user_playlists = self.playlist_choices();
                detail_card(ui, ("ext-settings", &item.file), |ui| {
                    section_heading(ui, tr("Settings"));
                    self.render_extension_settings_fields(
                        ui,
                        &item.file,
                        run_id,
                        &item.settings,
                        &user_playlists,
                        acts,
                    );
                });
            }
        }
    }

    fn detail_source(&mut self, ui: &mut Ui, item: &ExtSnapshot) {
        if !item.code_preview.is_empty() {
            detail_card(ui, ("ext-source", &item.file), |ui| {
                let key = format!("ext-src:{}", item.file);
                let open = self.extensions.expanded.contains(&key);
                let hdr = row(ui, 30.);
                let (hr, hh) = hit(ui, ("ext-src-toggle", &item.file), hdr, tr("Source preview"));
                ui.painter().fill(hdr, 10., Color::white(0.04 * hh));
                text(
                    ui,
                    sub(hdr, 8., 0., hdr.width() - 40., 30.),
                    tr("Source preview"),
                    14.5,
                    Weight::Semibold,
                    WHITE,
                );
                ui.painter().icon(
                    vec2(hdr.right() - 16., hdr.center().y),
                    16.,
                    if open { Icon::ChevronUp } else { Icon::ChevronDown },
                    muted_color().lerp(WHITE, hh),
                );
                if hr.clicked() {
                    if open {
                        self.extensions.expanded.remove(&key);
                    } else {
                        self.extensions.expanded.insert(key);
                    }
                }
                if open {
                    ui.space(4.);
                    let paint = |p: &mut Painter<'_>, r: Rect| p.fill(r, 10., Color::black(0.3));
                    backed(ui, ("ext-code-box", &item.file), vec2(12., 10.), paint, |ui| {
                        ui.styled_text(
                            &item.code_preview,
                            TextStyle::new(12.).wrap(ui.available_width()),
                            muted_color(),
                        );
                    });
                }
            });
        }
    }
}

fn detail_about(ui: &mut Ui, item: &ExtSnapshot) {
    detail_card(ui, ("ext-about", &item.file), |ui| {
        section_heading(ui, tr("About"));
        let has_about = !item.meta.about.is_empty();
        if !item.meta.description.is_empty() {
            ui.styled_text(
                &item.meta.description,
                TextStyle::new(14.5)
                    .weight(if has_about { Weight::Medium } else { Weight::Regular })
                    .wrap(ui.available_width()),
                if has_about { WHITE } else { muted_color() },
            );
        }
        if has_about {
            for paragraph in item.meta.about.split("\n\n").filter(|s| !s.trim().is_empty()) {
                ui.styled_text(
                    paragraph.trim(),
                    TextStyle::new(14.).wrap(ui.available_width()),
                    muted_color(),
                );
            }
        } else if item.meta.description.is_empty() {
            para(
                ui,
                tr("This extension does not include a description header. You can inspect its permissions or source preview below."),
            );
        }

        // Permissions strip.
        ui.space(6.);
        let perms = item.meta.permission_labels();
        let perm_line = if perms.is_empty() {
            tr("Playback & UI only (no internet or library write access)").to_owned()
        } else {
            perms.join(" • ")
        };
        let pr = row(ui, 30.);
        ui.painter().fill(pr, 10., Color::white(0.04));
        text(
            ui,
            sub(pr, 12., 0., 116., 30.),
            tr("Permissions"),
            12.5,
            Weight::Semibold,
            faint_color(),
        );
        text(
            ui,
            sub(pr, 128., 0., (pr.width() - 140.).max(40.), 30.),
            &perm_line,
            13.,
            Weight::Medium,
            WHITE,
        );
    });
}

fn detail_usage(ui: &mut Ui, item: &ExtSnapshot) {
    let has_live_controls =
        !item.keys.is_empty() || !item.buttons.is_empty() || item.menu_items > 0;
    if !item.meta.examples.is_empty() || has_live_controls {
        detail_card(ui, ("ext-examples", &item.file), |ui| {
            section_heading(ui, tr("Examples & Usage"));
            for (idx, ex) in item.meta.examples.iter().enumerate() {
                let paint = |p: &mut Painter<'_>, r: Rect| {
                    p.fill(r, 12., Color::white(0.038));
                    p.stroke(r, 12., 1., Color::white(0.065));
                };
                backed(ui, ("ext-ex-row", &item.file, idx), vec2(12., 10.), paint, |ui| {
                    let old_sp = ui.spacing;
                    ui.spacing = 3.;
                    if let Some((head, body)) = ex.split_once(": ") {
                        ui.styled_text(
                            head.trim(),
                            TextStyle::new(13.5)
                                .weight(Weight::Semibold)
                                .wrap(ui.available_width()),
                            WHITE,
                        );
                        ui.styled_text(
                            body.trim(),
                            TextStyle::new(13.5).wrap(ui.available_width()),
                            muted_color(),
                        );
                    } else {
                        ui.styled_text(
                            ex,
                            TextStyle::new(13.5).wrap(ui.available_width()),
                            muted_color(),
                        );
                    }
                    ui.spacing = old_sp;
                });
            }

            if has_live_controls {
                ui.space(4.);
                let mut parts: Vec<String> = Vec::new();
                if !item.keys.is_empty() {
                    parts.push(format!("Shortcuts: {}", item.keys.join(", ")));
                }
                if !item.buttons.is_empty() {
                    let names: Vec<&str> =
                        item.buttons.iter().map(|(l, _)| l.as_str()).collect();
                    parts.push(format!("Buttons: {}", names.join(", ")));
                }
                if item.menu_items > 0 {
                    parts.push(format!("Context menu items: {}", item.menu_items));
                }
                settings::setting_hint(ui, &parts.join("  •  "));
            }
        });
    }
}
