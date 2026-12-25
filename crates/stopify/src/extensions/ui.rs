//! Extensions tab UI: Grid & List catalog view and rich per-extension detail page.
use super::*;
use std::hash::Hash;

struct ExtSnapshot {
    file: String,
    meta: Meta,
    bundled: bool,
    enabled: bool,
    needs_more: bool,
    run_id: Option<u64>,
    running: bool,
    error: Option<String>,
    settings: Vec<SettingField>,
    buttons: Vec<(String, Place)>,
    keys: Vec<String>,
    menu_items: usize,
    code_preview: String,
}

impl Desk {
    fn snapshot_extension(&self, f: &Found, with_code: bool) -> ExtSnapshot {
        let granted = self.extra.extensions.iter().find(|e| e.file == f.file);
        let enabled = granted.is_some();
        let needs_more = granted.is_some_and(|e| f.meta.needs_more(e));
        let run = self.extensions.runs.iter().find(|r| r.file == f.file);
        let code_preview = if with_code {
            f.code
                .lines()
                .take(36)
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            String::new()
        };
        ExtSnapshot {
            file: f.file.clone(),
            meta: f.meta.clone(),
            bundled: f.bundled,
            enabled,
            needs_more,
            run_id: run.map(|r| r.id),
            running: enabled && run.is_some_and(|r| r.handle.is_some()),
            error: if enabled {
                run.and_then(|r| r.error.clone())
            } else {
                None
            },
            settings: run.map(|r| r.settings.clone()).unwrap_or_default(),
            buttons: run
                .map(|r| r.buttons.iter().map(|b| (b.label.clone(), b.place)).collect())
                .unwrap_or_default(),
            keys: run.map(|r| r.keys.clone()).unwrap_or_default(),
            menu_items: run.map(|r| r.menu_items).unwrap_or(0),
            code_preview,
        }
    }

    /// Main entry point for `Route::Extensions(file)`.
    pub fn extensions_page(&mut self, ui: &mut Ui, file: &str) {
        if file.is_empty() {
            self.extensions_catalog(ui);
        } else {
            self.extension_detail(ui, file);
        }
    }

    /// Overview page showing all installed extensions with a Grid / List layout switcher.
    fn extensions_catalog(&mut self, ui: &mut Ui) {
        ui.spacing = 10.;
        let w = ui.available_width();
        let all: Vec<ExtSnapshot> = self
            .extensions
            .list
            .iter()
            .map(|f| self.snapshot_extension(f, false))
            .collect();
        let total_count = all.len();
        let active_count = all.iter().filter(|e| e.enabled).count();

        // Top header row: Title + Grid/List switcher.
        let head = row(ui, 44.);
        let switch_w = 152.;
        let title_w = (head.width() - switch_w - 16.).max(140.);
        let title_size = if css::spotify() { 27. } else { 30. };
        text(
            ui,
            sub(head, 0., 0., title_w, 38.),
            tr("Extensions"),
            title_size,
            Weight::Bold,
            WHITE,
        );

        let switcher = sub(head, head.width() - switch_w, 4., switch_w, 36.);
        {
            let mut p = ui.painter();
            p.fill(switcher, 11., Color::white(0.06));
            p.stroke(switcher, 11., 1., Color::white(0.08));
        }
        let half = (switch_w - 6.) * 0.5;
        let views = [
            (ExtensionsView::Grid, Icon::Grid, tr("Grid")),
            (ExtensionsView::List, Icon::List, tr("List")),
        ];
        for (idx, (mode, ic, label)) in views.into_iter().enumerate() {
            let b = sub(switcher, 3. + idx as f32 * half, 3., half, 30.);
            let on = self.extra.extensions_view == mode;
            let (r, h) = hit(ui, ("ext-view", idx), b, label);
            let t = ui.ctx.animate_bool(r.id.with("sel"), on, Tuning::SNAP);
            let bg = Color::white(0.06 * h).lerp(accent_color().fade(0.24), t);
            ui.painter().fill(b, 8., bg);
            if t > 0.01 {
                ui.painter().stroke(b, 8., 1., accent_color().fade(0.45 * t));
            }
            let fg = muted_color().lerp(WHITE, h.max(t));
            let text_w = ui.ctx.measure(label, 12.5, Weight::Semibold).x;
            let total_w = 15. + 5. + text_w;
            let sx = b.center().x - total_w * 0.5;
            ui.painter().icon(vec2(sx + 7.5, b.center().y), 14., ic, fg);
            text(
                ui,
                rect(sx + 20., b.top(), text_w + 4., b.height()),
                label,
                12.5,
                Weight::Semibold,
                fg,
            );
            if r.clicked() && !on {
                self.extra.extensions_view = mode;
                self.save();
            }
        }

        // Subtitle summary line.
        let summary = format!(
            "{} {} • {} {}",
            total_count,
            if total_count == 1 { tr("installed") } else { tr("installed") },
            active_count,
            tr("enabled"),
        );
        let sub_row = row(ui, 20.);
        text(ui, sub_row, &summary, 13.5, Weight::Medium, MUTED);
        ui.space(2.);

        // Search filter + action toolbar.
        let wide_bar = w >= 680.;
        if wide_bar {
            let bar = row(ui, 38.);
            let search_w = (w * 0.36).clamp(200., 340.);
            let r = ui.in_rect("ext-search", sub(bar, 0., 1., search_w, 36.), |ui| {
                ui.add(
                    TextEdit::new(&mut self.v.extensions_query)
                        .search()
                        .hint(tr("Filter extensions…"))
                        .width(search_w),
                )
            });
            self.v.editing |= r.focused;

            let add_w = button_width(ui, tr("Add extension…"), 13.5, 56., 152.);
            let folder_w = button_width(ui, tr("Open folder"), 13.5, 52., 130.);
            let reload_w = button_width(ui, tr("Reload all"), 13.5, 52., 122.);
            let mut rx = bar.width();
            rx -= reload_w;
            if pill(
                ui,
                "ext-reload-all",
                sub(bar, rx, 1., reload_w, 36.),
                tr("Reload all"),
                Some(Icon::Repeat),
                false,
            ) {
                self.extensions.reload_all();
                ui.ctx.toast(Some(Icon::Check), tr("Extensions reloaded"));
            }
            rx -= folder_w + 8.;
            if pill(
                ui,
                "ext-open-folder",
                sub(bar, rx, 1., folder_w, 36.),
                tr("Open folder"),
                Some(Icon::Folder),
                false,
            ) {
                let dir = folder();
                let _ = std::fs::create_dir_all(&dir);
                let guide = dir.join("README.md");
                let _ = std::fs::write(&guide, README);
                css::open_folder(&guide);
            }
            rx -= add_w + 8.;
            if pill(
                ui,
                "ext-add",
                sub(bar, rx, 1., add_w, 36.),
                tr("Add extension…"),
                Some(Icon::Plus),
                true,
            ) {
                self.jobs.pick_extension();
            }
        } else {
            let r = ui.add(
                TextEdit::new(&mut self.v.extensions_query)
                    .search()
                    .hint(tr("Filter extensions…"))
                    .width(w),
            );
            self.v.editing |= r.focused;
            ui.horizontal(|ui| {
                if action(ui, tr("Add extension…"), Icon::Plus, true) {
                    self.jobs.pick_extension();
                }
                if action(ui, tr("Open folder"), Icon::Folder, false) {
                    let dir = folder();
                    let _ = std::fs::create_dir_all(&dir);
                    let guide = dir.join("README.md");
                    let _ = std::fs::write(&guide, README);
                    css::open_folder(&guide);
                }
                if action(ui, tr("Reload all"), Icon::Repeat, false) {
                    self.extensions.reload_all();
                    ui.ctx.toast(Some(Icon::Check), tr("Extensions reloaded"));
                }
            });
        }
        ui.space(4.);

        // Apply search query filter.
        let q = self.v.extensions_query.trim().to_lowercase();
        let filtered: Vec<&ExtSnapshot> = all
            .iter()
            .filter(|e| {
                q.is_empty()
                    || e.meta.name.to_lowercase().contains(&q)
                    || e.meta.description.to_lowercase().contains(&q)
                    || e.meta.about.to_lowercase().contains(&q)
                    || e.meta.author.to_lowercase().contains(&q)
                    || e.file.to_lowercase().contains(&q)
                    || e.meta.tags.iter().any(|t| t.to_lowercase().contains(&q))
            })
            .collect();

        if filtered.is_empty() {
            if !q.is_empty() {
                if state(
                    ui,
                    Icon::Search,
                    tr("No matching extensions"),
                    tr("Try a different search term or clear the filter."),
                    Some((tr("Clear filter"), Icon::Close)),
                ) {
                    self.v.extensions_query.clear();
                }
            } else if state(
                ui,
                Icon::Layers,
                tr("No extensions installed"),
                tr("Drop a .js file onto this window or click Add extension… to get started."),
                Some((tr("Add extension…"), Icon::Plus)),
            ) {
                self.jobs.pick_extension();
            }
            return;
        }

        let mut open_file: Option<String> = None;
        let mut toggle_ext: Option<(String, bool)> = None;

        match self.extra.extensions_view {
            ExtensionsView::Grid => {
                let gap = 14.;
                let cols = ((w + gap) / 280.).floor().clamp(1., 4.) as usize;
                let card_w = (w - gap * (cols as f32 - 1.)) / cols as f32;
                let card_h = 248.;
                for chunk in filtered.chunks(cols) {
                    let strip = row(ui, card_h);
                    for (i, item) in chunk.iter().enumerate() {
                        let card = sub(strip, i as f32 * (card_w + gap), 0., card_w, card_h);
                        let (clicked, toggled) = self.extension_grid_card(ui, card, item);
                        if toggled {
                            toggle_ext = Some((item.file.clone(), !item.enabled));
                        } else if clicked {
                            open_file = Some(item.file.clone());
                        }
                    }
                    ui.space(4.);
                }
            }
            ExtensionsView::List => {
                for item in filtered {
                    let r = row(ui, 84.);
                    let (clicked, toggled) = self.extension_list_row(ui, r, item);
                    if toggled {
                        toggle_ext = Some((item.file.clone(), !item.enabled));
                    } else if clicked {
                        open_file = Some(item.file.clone());
                    }
                }
            }
        }

        ui.space(8.);
        settings::setting_hint(
            ui,
            tr("Click any extension to view its full description, images, examples, and settings. Drag and drop a .js file onto this window to install it."),
        );
        ui.space(16.);

        if let Some((file, on)) = toggle_ext {
            self.enable_extension(&file, on);
        }
        if let Some(file) = open_file {
            self.v.next_transition = Some(Transition::SlideX(1.0));
            self.go(Route::extension(&file));
        }
    }

    /// Renders a single Grid card for an extension. Returns `(card_clicked, switch_toggled)`.
    fn extension_grid_card(&mut self, ui: &mut Ui, card: Rect, item: &ExtSnapshot) -> (bool, bool) {
        let toggle_rect = sub(card, card.width() - 58., card.height() - 40., 46., 28.);
        let (r, h) = hit(ui, ("ext-grid", &item.file), card, &item.meta.name);
        let pointer_on_toggle = r
            .pointer
            .is_some_and(|p| toggle_rect.expand(4.).contains(p));
        let hover_card = if pointer_on_toggle { 0. } else { h };

        // Card container.
        {
            let mut p = ui.painter();
            let base = if css::spotify() {
                crate::spotify::raised_color().lerp(crate::spotify::hover_color(), hover_card)
            } else {
                Color::white(0.042 + 0.045 * hover_card)
            };
            p.fill(card, 16., base);
            let border = if item.error.is_some() {
                PINK.fade(0.42)
            } else if item.enabled {
                accent_color().fade(0.28 + 0.25 * hover_card)
            } else {
                Color::white(0.08 + 0.1 * hover_card)
            };
            p.stroke(card, 16., 1., border);
        }

        // Top visual banner (100px tall).
        let banner = sub(card, 8., 8., card.width() - 16., 96.);
        if let Some(art) = item
            .meta
            .images
            .first()
            .and_then(|raw| extension_image_set(raw))
        {
            self.cover(ui, banner, &art, false, item.meta.display_icon());
            ui.painter().gradient(
                banner,
                10.,
                Color::black(0.05),
                Color::black(0.45),
                vec2(0., 1.),
            );
        } else {
            let mut p = ui.painter();
            let top_tint = if item.error.is_some() {
                PINK.fade(0.18)
            } else if item.enabled {
                accent_color().fade(0.20)
            } else {
                Color::white(0.055)
            };
            let bot_tint = if item.enabled {
                accent_color().fade(0.06)
            } else {
                Color::white(0.02)
            };
            p.gradient(banner, 11., top_tint, bot_tint, vec2(0., 1.));
            let badge = Rect::from_center_size(
                vec2(banner.left() + 38., banner.center().y),
                Vec2::splat(48.),
            );
            p.fill(
                badge,
                14.,
                if item.enabled {
                    accent_color().fade(0.24)
                } else {
                    Color::white(0.08)
                },
            );
            p.icon(
                badge.center(),
                24.,
                item.meta.display_icon(),
                if item.error.is_some() {
                    PINK
                } else if item.enabled {
                    accent_color().lerp(WHITE, 0.35)
                } else {
                    WHITE.fade(0.85)
                },
            );
        }

        // Status pill in top-right of banner.
        draw_status_badge(
            ui,
            vec2(banner.right() - 8., banner.top() + 8.),
            item,
            true,
        );

        // Title & metadata.
        let body_x = 14.;
        let body_w = (card.width() - 28.).max(60.);
        text(
            ui,
            sub(card, body_x, 112., body_w, 24.),
            &item.meta.name,
            16.,
            Weight::Bold,
            WHITE,
        );
        let mut sub_parts: Vec<String> = Vec::new();
        if !item.meta.version.is_empty() {
            sub_parts.push(format!("v{}", item.meta.version));
        }
        if !item.meta.author.is_empty() {
            sub_parts.push(item.meta.author.clone());
        } else if item.bundled {
            sub_parts.push(tr("Built-in").to_owned());
        }
        if !sub_parts.is_empty() {
            text(
                ui,
                sub(card, body_x, 134., body_w, 18.),
                &sub_parts.join(" • "),
                12.,
                Weight::Medium,
                faint_color(),
            );
        }

        // Short description (clamped to 2 lines).
        let desc = if item.meta.description.is_empty() {
            tr("Click to inspect details and settings.")
        } else {
            item.meta.description.as_str()
        };
        let l = clamp(ui, desc, 13., Weight::Regular, body_w, 2);
        ui.painter()
            .text(vec2(card.left() + body_x, card.top() + 156.), &l, muted_color());

        // Footer: tag / capability chip on left, enable Toggle on right.
        let footer_tag = if item.needs_more {
            Some((tr("Permissions updated"), PINK))
        } else if let Some(tag) = item.meta.tags.first() {
            Some((tag.as_str(), muted_color()))
        } else if item.bundled {
            Some((tr("Built-in"), muted_color()))
        } else {
            None
        };
        if let Some((tag_text, tag_col)) = footer_tag {
            let max_tag_w = (card.width() - 88.).max(40.);
            let tw = (ui.ctx.measure(tag_text, 11.5, Weight::Semibold).x + 16.).min(max_tag_w);
            let pill_r = sub(card, body_x, card.height() - 36., tw, 24.);
            ui.painter().fill(pill_r, Corner::Capsule, Color::white(0.065));
            center(ui, pill_r, tag_text, 11.5, Weight::Semibold, tag_col);
        }

        let mut on = item.enabled;
        let tr_resp = ui.in_rect(("ext-grid-toggle", &item.file), toggle_rect, |ui| {
            ui.add(Toggle::new(&mut on).scale(0.8).tint(accent_color()))
        });
        ui.ctx.access_label(tr_resp.id, &item.meta.name);
        let toggled = tr_resp.changed();
        let clicked = r.clicked() && !toggled && !pointer_on_toggle;
        (clicked, toggled)
    }

    /// Renders a single List row for an extension. Returns `(row_clicked, switch_toggled)`.
    fn extension_list_row(&mut self, ui: &mut Ui, row_rect: Rect, item: &ExtSnapshot) -> (bool, bool) {
        let toggle_rect = sub(
            row_rect,
            row_rect.width() - 84.,
            (row_rect.height() - 28.) * 0.5,
            46.,
            28.,
        );
        let (r, h) = hit(ui, ("ext-list", &item.file), row_rect, &item.meta.name);
        let pointer_on_toggle = r
            .pointer
            .is_some_and(|p| toggle_rect.expand(4.).contains(p));
        let hover_row = if pointer_on_toggle { 0. } else { h };

        {
            let mut p = ui.painter();
            let base = if css::spotify() {
                crate::spotify::raised_color().lerp(crate::spotify::hover_color(), hover_row)
            } else {
                Color::white(0.036 + 0.045 * hover_row)
            };
            p.fill(row_rect, 14., base);
            let border = if item.error.is_some() {
                PINK.fade(0.4)
            } else if item.enabled {
                accent_color().fade(0.24 + 0.24 * hover_row)
            } else {
                Color::white(0.075 + 0.09 * hover_row)
            };
            p.stroke(row_rect, 14., 1., border);
        }

        // Left thumbnail or icon tile (54x54).
        let thumb = sub(row_rect, 14., (row_rect.height() - 54.) * 0.5, 54., 54.);
        if let Some(art) = item
            .meta
            .images
            .first()
            .and_then(|raw| extension_image_set(raw))
        {
            self.cover(ui, thumb, &art, false, item.meta.display_icon());
        } else {
            let mut p = ui.painter();
            p.fill(
                thumb,
                13.,
                if item.error.is_some() {
                    PINK.fade(0.18)
                } else if item.enabled {
                    accent_color().fade(0.20)
                } else {
                    Color::white(0.075)
                },
            );
            p.icon(
                thumb.center(),
                24.,
                item.meta.display_icon(),
                if item.error.is_some() {
                    PINK
                } else if item.enabled {
                    accent_color().lerp(WHITE, 0.3)
                } else {
                    WHITE.fade(0.85)
                },
            );
        }

        // Middle content: name + status + author/version on top, short description below.
        let text_x = 82.;
        let right_reserve = 104.;
        let text_w = (row_rect.width() - text_x - right_reserve).max(80.);
        let name_w = ui.ctx.measure(&item.meta.name, 15.5, Weight::Bold).x.min(text_w * 0.65);
        text(
            ui,
            sub(row_rect, text_x, 12., name_w + 6., 24.),
            &item.meta.name,
            15.5,
            Weight::Bold,
            WHITE,
        );

        let badge_x = row_rect.left() + text_x + name_w + 14.;
        let badge_end = draw_status_badge(ui, vec2(badge_x, row_rect.top() + 13.), item, false);

        let mut meta_parts: Vec<String> = Vec::new();
        if !item.meta.version.is_empty() {
            meta_parts.push(format!("v{}", item.meta.version));
        }
        if !item.meta.author.is_empty() {
            meta_parts.push(item.meta.author.clone());
        }
        if item.bundled {
            meta_parts.push(tr("Built-in").to_owned());
        }
        let meta_x = badge_end + 8.;
        let meta_w = (row_rect.left() + text_x + text_w - meta_x).max(0.);
        if !meta_parts.is_empty() && meta_w > 60. {
            text(
                ui,
                rect(meta_x, row_rect.top() + 12., meta_w, 24.),
                &meta_parts.join(" • "),
                12.,
                Weight::Medium,
                faint_color(),
            );
        }

        let desc = if item.meta.description.is_empty() {
            tr("Click to inspect details and settings.")
        } else {
            item.meta.description.as_str()
        };
        let l = clamp(ui, desc, 13.5, Weight::Regular, text_w, 2);
        ui.painter()
            .text(vec2(row_rect.left() + text_x, row_rect.top() + 40.), &l, muted_color());

        // Right side: Toggle switch + chevron indicator.
        let mut on = item.enabled;
        let tr_resp = ui.in_rect(("ext-list-toggle", &item.file), toggle_rect, |ui| {
            ui.add(Toggle::new(&mut on).scale(0.8).tint(accent_color()))
        });
        ui.ctx.access_label(tr_resp.id, &item.meta.name);
        ui.painter().icon(
            vec2(row_rect.right() - 20., row_rect.center().y),
            16.,
            Icon::ChevronRight,
            muted_color().lerp(WHITE, hover_row),
        );

        let toggled = tr_resp.changed();
        let clicked = r.clicked() && !toggled && !pointer_on_toggle;
        (clicked, toggled)
    }

    /// Detailed view for a single extension: full description, images, examples, permissions, and settings.
    fn extension_detail(&mut self, ui: &mut Ui, file: &str) {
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
        let mut toggle_on: Option<bool> = None;
        let mut do_reload = false;
        let mut do_clear = false;
        let mut do_remove = false;
        let mut do_log = false;
        let mut enlarge: Option<(ImageSet, Rect)> = None;
        let mut setting_updates: Vec<(u64, String, Value)> = Vec::new();
        let mut setting_actions: Vec<(u64, String)> = Vec::new();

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

            // Hero header card.
            let hero_box = detail_card(ui, ("ext-hero", &item.file), |ui| {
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
                        enlarge = Some((art, icon_rect));
                    }
                } else {
                    let mut p = ui.painter();
                    p.fill(
                        icon_rect,
                        18.,
                        if item.error.is_some() {
                            PINK.fade(0.2)
                        } else if item.enabled {
                            accent_color().fade(0.22)
                        } else {
                            Color::white(0.08)
                        },
                    );
                    p.icon(
                        icon_rect.center(),
                        34.,
                        item.meta.display_icon(),
                        if item.error.is_some() {
                            PINK
                        } else if item.enabled {
                            accent_color().lerp(WHITE, 0.3)
                        } else {
                            WHITE
                        },
                    );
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
                    &item,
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
                    toggle_on = Some(!item.enabled);
                }

                ui.space(4.);
                // Action toolbar.
                ui.horizontal(|ui| {
                    if item.enabled && action(ui, tr("Reload"), Icon::Repeat, false) {
                        do_reload = true;
                    }
                    if action(ui, tr("View log"), Icon::Info, false) {
                        do_log = true;
                    }
                    if action(ui, tr("Clear data"), Icon::Trash, false) {
                        do_clear = true;
                    }
                    if !item.bundled && action(ui, tr("Remove"), Icon::Close, false) {
                        do_remove = true;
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
            let _ = hero_box;

            // Full Description / About & Permissions card.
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

            // Images & Screenshots gallery (when declared via @image / @screenshot).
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
                                enlarge = Some((art.clone(), slot));
                            }
                        }
                    }
                });
            }

            // Examples, Usage & Live Controls card.
            let has_live_controls =
                !item.keys.is_empty() || !item.buttons.is_empty() || item.menu_items > 0;
            if !item.meta.examples.is_empty() || has_live_controls {
                detail_card(ui, ("ext-examples", &item.file), |ui| {
                    section_heading(ui, tr("Examples & Usage"));
                    for (idx, ex) in item.meta.examples.iter().enumerate() {
                        let box_id = ui.make_id(("ext-ex-row", &item.file, idx));
                        let start = ui.next_pos();
                        let ew = ui.available_width();
                        let prev_h: f32 = ui.ctx.get(box_id);
                        if prev_h > 0. {
                            let r = rect(start.x, start.y, ew, prev_h);
                            let mut p = ui.painter();
                            p.fill(r, 12., Color::white(0.038));
                            p.stroke(r, 12., 1., Color::white(0.065));
                        }
                        ui.padded(vec2(12., 10.), |ui| {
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
                        let used_h = (ui.cursor.y - start.y).max(0.);
                        if (used_h - prev_h).abs() > 0.5 {
                            ui.ctx.set(box_id, used_h);
                            ui.ctx.request_repaint();
                        }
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

            // Native extension settings (when running and declared via Stopify.settings).
            if item.enabled && !item.settings.is_empty() {
                if let Some(run_id) = item.run_id {
                    let user_playlists: Vec<(String, String)> = self
                        .library()
                        .iter()
                        .filter(|i| i.kind == LibraryKind::Playlist)
                        .map(|i| (i.uri.clone(), i.name.clone()))
                        .collect();
                    detail_card(ui, ("ext-settings", &item.file), |ui| {
                        section_heading(ui, tr("Settings"));
                        self.render_extension_settings_fields(
                            ui,
                            &item.file,
                            run_id,
                            &item.settings,
                            &user_playlists,
                            &mut setting_updates,
                            &mut setting_actions,
                        );
                    });
                }
            }

            // Collapsible source preview card.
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
                        let code_box = ui.make_id(("ext-code-box", &item.file));
                        let start = ui.next_pos();
                        let cw = ui.available_width();
                        let prev_h: f32 = ui.ctx.get(code_box);
                        if prev_h > 0. {
                            ui.painter().fill(
                                rect(start.x, start.y, cw, prev_h),
                                10.,
                                Color::black(0.3),
                            );
                        }
                        ui.padded(vec2(12., 10.), |ui| {
                            ui.styled_text(
                                &item.code_preview,
                                TextStyle::new(12.).wrap(ui.available_width()),
                                muted_color(),
                            );
                        });
                        let used_h = (ui.cursor.y - start.y).max(0.);
                        if (used_h - prev_h).abs() > 0.5 {
                            ui.ctx.set(code_box, used_h);
                            ui.ctx.request_repaint();
                        }
                    }
                });
            }

            ui.space(20.);
        });

        for (run_id, id, value) in setting_updates {
            self.extensions.send_setting_change(run_id, &id, value);
        }
        for (run_id, id) in setting_actions {
            self.extensions.send_setting_action(run_id, &id);
        }
        if let Some(on) = toggle_on {
            self.enable_extension(&item.file, on);
        }
        if do_reload {
            self.extensions.reload(&item.file);
            ui.ctx.toast(Some(Icon::Check), tr("Extension reloaded"));
        }
        if do_clear {
            self.extensions.clear_storage(&item.file);
            ui.ctx.toast(Some(Icon::Check), tr("Extension data cleared"));
        }
        if do_log {
            let body = self.extensions.read_log(&item.file);
            self.popup(
                ui.ctx,
                menus::Menu::Message {
                    run: None,
                    title: format!("{} — Log", item.meta.name),
                    from: item.file.clone(),
                    body,
                    sections: Vec::new(),
                    buttons: Vec::new(),
                    progress: None,
                },
            );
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
        if do_remove {
            self.enable_extension(&item.file, false);
            self.extensions.expanded.remove(&item.file);
            match self.extensions.remove_file(&item.file) {
                Ok(()) => {
                    ui.ctx.toast(
                        Some(Icon::Check),
                        tf("Removed “{name}”", &[("name", &item.meta.name)]),
                    );
                    self.v.next_transition = Some(Transition::SlideX(-1.0));
                    self.go(Route::extensions());
                }
                Err(_) => ui.ctx.toast(Some(Icon::Warning), tr("Couldn’t remove this extension")),
            }
        } else if go_back {
            self.v.next_transition = Some(Transition::SlideX(-1.0));
            self.go(Route::extensions());
        }
    }

    /// Shared renderer for `Stopify.settings` fields, used by both Settings → Extensions and the Extensions detail page.
    pub(super) fn render_extension_settings_fields(
        &mut self,
        ui: &mut Ui,
        file: &str,
        run_id: u64,
        fields: &[SettingField],
        user_playlists: &[(String, String)],
        setting_updates: &mut Vec<(u64, String, Value)>,
        setting_actions: &mut Vec<(u64, String)>,
    ) {
        for field in fields {
            let key = format!("ext-set-{file}-{}", field.id);
            let old_enabled = std::mem::replace(&mut ui.enabled, !field.disabled);
            match field.kind {
                SettingKind::Section => {
                    ui.space(4.);
                    let r = row(ui, 24.);
                    text(ui, r, &field.label, 14., Weight::Bold, WHITE);
                }
                SettingKind::Info => {
                    let msg = field.value.as_str().unwrap_or(&field.label);
                    if !field.label.is_empty()
                        && field
                            .value
                            .as_str()
                            .is_some_and(|v| !v.is_empty() && v != field.label)
                    {
                        let r = row(ui, 24.);
                        text(
                            ui,
                            sub(r, 0., 0., r.width() * 0.42, 24.),
                            &field.label,
                            13.,
                            Weight::Medium,
                            MUTED,
                        );
                        right(
                            ui,
                            sub(r, r.width() * 0.42, 0., r.width() * 0.58, 24.),
                            msg,
                            13.,
                            Weight::Medium,
                            WHITE,
                        );
                    } else {
                        settings::setting_hint(ui, msg);
                    }
                }
                SettingKind::Toggle => {
                    let current = field.value.as_bool().unwrap_or(false);
                    if self.keyed_switch(ui, &key, &field.label, current) {
                        setting_updates.push((run_id, field.id.clone(), json!(!current)));
                    }
                }
                SettingKind::Text | SettingKind::Secret => {
                    let b = self.setting_with(ui, &field.label, 240.);
                    let mut val = field.value.as_str().unwrap_or_default().to_owned();
                    let before = val.clone();
                    let mut edit = TextEdit::new(&mut val).width(b.width());
                    if !field.placeholder.is_empty() {
                        edit = edit.hint(&field.placeholder);
                    }
                    if field.kind == SettingKind::Secret {
                        edit = edit.password();
                    }
                    let r = ui.in_rect(&key, b, |ui| ui.add(edit));
                    self.v.editing |= r.focused;
                    if val != before {
                        setting_updates.push((run_id, field.id.clone(), json!(val)));
                    }
                }
                SettingKind::Select => {
                    let b = self.setting_with(ui, &field.label, 220.);
                    let labels: Vec<&str> = field.options.iter().map(|o| o.label.as_str()).collect();
                    if !labels.is_empty() {
                        let cur_val = field.value.as_str().unwrap_or_default();
                        let mut idx = field
                            .options
                            .iter()
                            .position(|o| o.value == cur_val)
                            .unwrap_or(0);
                        let picked = ui.in_rect(&key, b, |ui| {
                            ComboBox::new(&mut idx, &labels).width(b.width()).show(ui)
                        });
                        if picked {
                            if let Some(opt) = field.options.get(idx) {
                                setting_updates
                                    .push((run_id, field.id.clone(), json!(opt.value)));
                            }
                        }
                    }
                }
                SettingKind::Number => {
                    let min = field.min.unwrap_or(0.) as f32;
                    let max = field.max.unwrap_or(100.).max(min as f64 + 0.001) as f32;
                    let step = field.step.unwrap_or(1.).max(0.001) as f32;
                    let mut cur = field.value.as_f64().unwrap_or(min as f64) as f32;
                    cur = cur.clamp(min, max);
                    let b = self.setting_with(ui, &field.label, 240.);
                    let track = sub(b, 0., 1., (b.width() - 56.).max(40.), 32.);
                    let r = ui.in_rect(&key, track, |ui| {
                        ui.add(
                            Slider::new(&mut cur, min..=max)
                                .step(step)
                                .width(track.width())
                                .scale(0.72)
                                .tint(accent_color()),
                        )
                    });
                    let fmt = if step >= 1. {
                        format!("{cur:.0}")
                    } else {
                        format!("{cur:.2}")
                    };
                    right(
                        ui,
                        sub(b, b.width() - 52., 0., 52., 34.),
                        &fmt,
                        13.5,
                        Weight::Semibold,
                        WHITE,
                    );
                    if r.changed() {
                        let rounded =
                            ((cur as f64 / step as f64).round() * step as f64 * 10000.).round()
                                / 10000.;
                        setting_updates.push((run_id, field.id.clone(), json!(rounded)));
                    }
                }
                SettingKind::Playlist => {
                    let b = self.setting_with(ui, &field.label, 240.);
                    let cur_uri = field.value.as_str().unwrap_or_default();
                    let mut labels: Vec<String> = vec![tr("None (auto-detect)").to_owned()];
                    let mut uris: Vec<String> = vec![String::new()];
                    for (u, pname) in user_playlists {
                        labels.push(pname.clone());
                        uris.push(u.clone());
                    }
                    if !cur_uri.is_empty() && !uris.iter().any(|u| u == cur_uri) {
                        labels.push(cur_uri.to_owned());
                        uris.push(cur_uri.to_owned());
                    }
                    let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
                    let mut idx = uris.iter().position(|u| u == cur_uri).unwrap_or(0);
                    let picked = ui.in_rect(&key, b, |ui| {
                        ComboBox::new(&mut idx, &label_refs)
                            .width(b.width())
                            .show(ui)
                    });
                    if picked {
                        if let Some(u) = uris.get(idx) {
                            setting_updates.push((run_id, field.id.clone(), json!(u)));
                        }
                    }
                }
                SettingKind::Button => {
                    ui.horizontal(|ui| {
                        if action(ui, &field.label, icon_named(&field.icon), false) {
                            setting_actions.push((run_id, field.id.clone()));
                        }
                    });
                }
            }
            ui.enabled = old_enabled;
            if !field.description.is_empty() && field.kind != SettingKind::Section {
                settings::setting_hint(ui, &field.description);
            }
        }
    }
}

fn section_heading(ui: &mut Ui, label: &str) {
    let a = row(ui, 26.);
    ui.painter()
        .fill(rect(a.left(), a.top() + 5., 3.5, 16.), Corner::Capsule, accent_color());
    text(
        ui,
        sub(a, 12., 0., (a.width() - 12.).max(40.), 26.),
        label,
        16.5,
        Weight::Bold,
        WHITE,
    );
}

fn detail_card(ui: &mut Ui, id: impl Hash, body: impl FnOnce(&mut Ui)) {
    let box_id = ui.make_id(("ext-detail-card", id));
    let start = ui.next_pos();
    let w = ui.available_width();
    let prev_h: f32 = ui.ctx.get(box_id);
    if prev_h > 0. {
        let r = rect(start.x, start.y, w, prev_h);
        let mut p = ui.painter();
        let bg = if css::spotify() {
            crate::spotify::raised_color()
        } else {
            Color::white(0.036)
        };
        p.fill(r, 16., bg);
        p.stroke(r, 16., 1., Color::white(0.085));
    }
    ui.padded(vec2(16., 14.), |ui| {
        let old = ui.spacing;
        ui.spacing = 8.;
        body(ui);
        ui.spacing = old;
    });
    let used_h = (ui.cursor.y - start.y).max(0.);
    if (used_h - prev_h).abs() > 0.5 {
        ui.ctx.set(box_id, used_h);
        ui.ctx.request_repaint();
    }
}

/// Draws a compact status badge (`Running`, `Error`, `Starting…`, or `Off`).
/// When `align_right` is true, `anchor.x` is the right edge; otherwise it is the left edge.
/// Returns the right X coordinate of the drawn badge.
fn draw_status_badge(ui: &mut Ui, anchor: Vec2, item: &ExtSnapshot, align_right: bool) -> f32 {
    let (label, bg, fg) = if item.error.is_some() {
        (tr("Error"), PINK.fade(0.24), PINK)
    } else if item.running {
        (
            tr("Running"),
            accent_color().fade(0.26),
            accent_color().lerp(WHITE, 0.45),
        )
    } else if item.enabled {
        (tr("Starting…"), Color::white(0.12), WHITE)
    } else {
        (tr("Off"), Color::black(0.32), muted_color())
    };
    let w = ui.ctx.measure(label, 11., Weight::Semibold).x + 18.;
    let x = if align_right { anchor.x - w } else { anchor.x };
    let r = rect(x, anchor.y, w, 21.);
    ui.painter().fill(r, Corner::Capsule, bg);
    center(ui, r, label, 11., Weight::Semibold, fg);
    r.right()
}
