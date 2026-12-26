//! Extensions tab UI: Grid & List catalog view and rich per-extension detail page.
use super::*;
use rust_glass::Painter;
use std::hash::Hash;

mod detail;
pub(super) mod fields;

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
    let paint = |p: &mut Painter<'_>, r: Rect| {
        let bg = if css::spotify() {
            crate::spotify::raised_color()
        } else {
            Color::white(0.036)
        };
        p.fill(r, 16., bg);
        p.stroke(r, 16., 1., Color::white(0.085));
    };
    backed(ui, ("ext-detail-card", id), vec2(16., 14.), paint, |ui| {
        let old = ui.spacing;
        ui.spacing = 8.;
        body(ui);
        ui.spacing = old;
    });
}

/// Paints behind `body`, as high as it was in the frame before.
fn backed(ui: &mut Ui, id: impl Hash, pad: Vec2, paint: impl FnOnce(&mut Painter<'_>, Rect), body: impl FnOnce(&mut Ui)) {
    let box_id = ui.make_id(id);
    let start = ui.next_pos();
    let w = ui.available_width();
    let prev_h: f32 = ui.ctx.get(box_id);
    if prev_h > 0. {
        paint(&mut ui.painter(), rect(start.x, start.y, w, prev_h));
    }
    ui.padded(pad, body);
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
