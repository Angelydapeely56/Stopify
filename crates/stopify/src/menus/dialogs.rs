//! The dialogs that ask for something or confirm it.
use super::*;

pub(super) fn sign_out_dialog(
    ctx: &mut Context,
    opened: f64,
    t: f32,
    presence: f32,
    closing: bool,
    escape: bool,
) -> Option<bool> {
    let screen = ctx.screen;
    let area = Rect::from_center_size(screen.center(), vec2(506., 200.));
    let layer = ctx.layer(Id::new("sign-out-scrim"), Order::Modal);
    ctx.interact(
        Id::new("sign-out-block"),
        screen,
        screen,
        layer,
        Sense::Click,
    );
    let dismiss = escape || ctx.pressed_outside(area);
    if !ctx.theme.reduce_motion && ctx.quality != Quality::Low && t > 0.01 {
        ctx.painter(layer, screen).blur(screen, 0., 8. * t);
    }
    ctx.painter(layer, screen)
        .fill(screen, 0., Color::black(0.42 * t));
    let offset = 1. - presence;
    let panel = area.scale_from_center(1. - 0.08 * offset, 1. - 0.12 * offset);
    Panel::new("sign-out", panel)
        .order(Order::Popup)
        .presence(presence)
        .corner(36.)
        .padding(28.)
        .show(ctx, |ui| {
            if closing || dismiss {
                freeze_menu(ui);
            }
            let a = ui.available();
            center(
                ui,
                sub(a, 0., 0., a.width(), 38.),
                tr("Sign out of Stopify?"),
                30.,
                Weight::Bold,
                WHITE,
            );
            center(
                ui,
                sub(a, 0., 39., a.width(), 24.),
                tr("Playback will stop and you’ll be signed out on this device."),
                14.,
                Weight::Medium,
                MUTED,
            );
            let w = (a.width() - 12.) * 0.5;
            let cancel = rect(a.left(), a.bottom() - 54., w, 54.);
            let confirm = cancel.translate(vec2(w + 12., 0.));
            if ui.enabled && ui.ctx.time > opened && !ui.ctx.shows_focus(ui.make_id("sign-out")) {
                ui.ctx.set_focus(Some(ui.make_id("update-secondary")));
            }
            let cancelled = updater::update_secondary(ui, cancel, tr("Cancel"));
            let (r, hover) = hit(ui, "sign-out", confirm, tr("Sign out"));
            let body = confirm.shrink(press(ui, &r) * 1.5);
            let red = Color::hex(0xff485c);
            {
                let mut p = ui.painter();
                p.shadow(body, Corner::Capsule, 15., red.fade(0.2 + 0.12 * hover));
                p.gradient(
                    body,
                    Corner::Capsule,
                    Color::hex(0xf74458).lerp(Color::hex(0xff5869), hover),
                    Color::hex(0xcc1d3d).lerp(Color::hex(0xe82948), hover),
                    vec2(0.12, 1.),
                );
                p.stroke(body, Corner::Capsule, 1., Color::white(0.22));
            }
            center(ui, body, tr("Sign out"), 17., Weight::Bold, Color::WHITE);
            if dismiss || cancelled {
                Some(false)
            } else if r.clicked() {
                Some(true)
            } else {
                None
            }
        })
}

fn buttons(ui: &mut Ui, a: Rect, ok: &str, close: &mut bool) -> bool {
    let w = button_width(ui, ok, 14., 32., 114.);
    let b = rect(a.right() - w, a.bottom() - 39., w, 39.);
    if pill(
        ui,
        "cancel",
        b.translate(vec2(-w - 12., 0.)),
        tr("Cancel"),
        None,
        false,
    ) {
        *close = true
    }
    pill(ui, "confirm", b, ok, None, true)
}

/// Asks before a song goes into a playlist that may have it already.
pub(super) fn add_dialog(
    ui: &mut Ui,
    a: Rect,
    item: &LibraryItem,
    track: &Track,
    status: AddCheck,
    close: &mut bool,
) -> Option<Do> {
    let title = match status {
        AddCheck::Checking => tr("Checking playlist…"),
        AddCheck::Duplicate => tr("Already in this playlist"),
        _ => tr("Couldn’t check every song"),
    };
    heading(ui, title);
    let body = tf("{song} · {playlist}", &[("song", &track.title), ("playlist", &item.name)]);
    para(ui, &ellipsize(&body, 96));
    if status == AddCheck::Checking {
        let b = rect(a.right() - 114., a.bottom() - 39., 114., 39.);
        if pill(ui, "cancel-check", b, tr("Cancel"), None, false) {
            *close = true;
        }
        None
    } else {
        buttons(ui, a, tr("Add anyway"), close)
            .then(|| Do::Change(Change::Add(item.uri.clone(), track.clone(), item.name.clone())))
    }
}

impl Desk {
    pub(super) fn edit_dialog(
        &mut self,
        ui: &mut Ui,
        a: Rect,
        uri: &str,
        name: &mut String,
        desc: &mut String,
        folder: bool,
        close: &mut bool,
    ) -> Option<Do> {
        let create = uri.is_empty();
        heading(
            ui,
            match (create, folder) {
                (true, true) => tr("Create folder"),
                (true, false) => tr("Create playlist"),
                (false, true) => tr("Rename folder"),
                _ => tr("Edit playlist"),
            },
        );
        let r = ui.add(TextEdit::new(name).width(a.width()).hint(tr("Name")));
        if self.v.menu_focus {
            ui.ctx.set_focus(Some(r.id));
            self.v.menu_focus = false;
        }
        if !folder && !create {
            ui.add(
                TextEdit::new(desc)
                    .width(a.width())
                    .rows(3)
                    .hint(tr("Description")),
            );
        }
        let ok = if create { tr("Create") } else { tr("Save") };
        if !buttons(ui, a, ok, close) || name.trim().is_empty() {
            return None;
        }
        Some(Do::Change(if create {
            Change::Create(name.trim().into(), folder)
        } else {
            Change::Edit(uri.into(), name.trim().into(), desc.trim().into())
        }))
    }

    pub(super) fn message_dialog(&mut self, ui: &mut Ui, a: Rect, m: &Menu, close: &mut bool) {
        let Message { run, title, from, body, sections, buttons, progress } = m else { return };
        heading(ui, title);
        let mut top = a.top() + 42.;
        if let Some(p) = *progress {
            let p = p.clamp(0., 1.);
            let bar = rect(a.left(), top + 4., a.width(), 8.);
            ui.painter().fill(bar, Corner::Capsule, Color::white(0.10));
            if p > 0.001 {
                ui.painter().fill(rect(bar.left(), bar.top(), (bar.width() * p).max(8.), bar.height()), Corner::Capsule, accent_color());
            }
            top += 22.;
        }
        let shown = rect(a.left(), top, a.width(), (a.height() - (top - a.top()) - 52.).max(40.));
        ui.in_rect("message", shown, |ui| {
            ScrollArea::new().show(ui, |ui| {
                for line in body.lines() {
                    if line.trim().is_empty() { ui.space(6.) } else { para(ui, line) }
                }
                for sec in sections.iter() {
                    if !sec.heading.is_empty() {
                        ui.space(8.);
                        let r = row(ui, 24.);
                        text(ui, r, &sec.heading, 14.5, Weight::Bold, WHITE);
                    }
                    if !sec.text.is_empty() {
                        for line in sec.text.lines() {
                            if line.trim().is_empty() { ui.space(4.) } else { para(ui, line) }
                        }
                    }
                    for item in &sec.items {
                        let r = row(ui, 22.);
                        text(ui, sub(r, 8., 0., (r.width() - 8.).max(20.), 22.), item, 13., Weight::Regular, MUTED);
                    }
                }
            })
        });
        let close_w = button_width(ui, tr("Close"), 14., 32., 88.);
        let mut x = a.right();
        let by = a.bottom() - 39.;
        x -= close_w;
        if pill(ui, "close", rect(x, by, close_w, 39.), tr("Close"), None, buttons.is_empty()) {
            *close = true
        }
        if let Some(run_id) = *run {
            for btn in buttons.iter().rev().take(4) {
                let w = button_width(ui, &btn.label, 13.5, 28., 84.).min(168.);
                x -= w + 8.;
                let old_enabled = std::mem::replace(&mut ui.enabled, !btn.disabled);
                let clicked = if btn.danger {
                    outline(ui, ("modal-btn", &btn.id), rect(x, by + 2., w, 35.), &btn.label)
                } else {
                    pill(ui, ("modal-btn", &btn.id), rect(x, by, w, 39.), &btn.label, None, btn.primary)
                };
                ui.enabled = old_enabled;
                if clicked {
                    self.extensions.press_modal(run_id, &btn.id);
                }
            }
        }
        let left_w = (x - a.left() - 10.).max(0.);
        if left_w > 30. {
            text(ui, rect(a.left(), by, left_w, 39.), from, 12.5, Weight::Medium, FAINT);
        }
    }

    /// Confirms removing something from the library or clearing the cache.
    pub(super) fn confirm_dialog(&mut self, ui: &mut Ui, a: Rect, m: &Menu, close: &mut bool) -> Option<Do> {
        let (label, body, ok) = match m {
            Delete(u, n) => (
                tr("Remove from library?"),
                if u.contains(":folder:") {
                    tf("Delete “{name}” and all playlists inside this folder?", &[("name", n)])
                } else {
                    tf("Remove “{name}” from your library?", &[("name", n)])
                },
                tr("Delete"),
            ),
            _ => (
                tr("Clear audio cache?"),
                tr("Downloaded audio will be fetched again as needed. Local files are kept.").into(),
                tr("Clear"),
            ),
        };
        heading(ui, label);
        para(ui, &ellipsize(&body, 120));
        if !buttons(ui, a, ok, close) {
            return None;
        }
        *close = true;
        if let Delete(u, _) = m {
            return Some(Do::Change(Change::Delete(u.clone())));
        }
        self.jobs.cache(true);
        None
    }

    pub(super) fn profile_dialog(&mut self, ui: &mut Ui, m: &mut Menu, close: &mut bool) {
        let ProfileEdit { username, name, original, avatar, saving, error } = m else { return };
        let head_row = row(ui, 34.);
        text(
            ui,
            sub(head_row, 0., 0., head_row.width() - 40., 34.),
            tr("Profile details"),
            20.,
            Weight::Bold,
            WHITE,
        );
        if icon(
            ui,
            "profile-edit-close",
            sub(head_row, head_row.width() - 34., 0., 34., 34.),
            Icon::Close,
            tr("Close"),
            false,
        ) {
            *close = true;
        }
        ui.space(8.);
        let body = row(ui, 144.);
        self.cover(ui, sub(body, 0., 6., 120., 120.), avatar, true, Icon::User);
        let bx = 140.;
        let bw = (body.width() - bx).max(120.);
        let input_rect = sub(body, bx, 8., bw, 46.);
        let r = ui.in_rect(("profile-edit-name", username.as_str()), input_rect, |ui| {
            ui.add(TextEdit::new(name).width(bw).hint(tr("Name")))
        });
        if self.v.menu_focus {
            ui.ctx.set_focus(Some(r.id));
            self.v.menu_focus = false;
        }
        let valid = !name.trim().is_empty()
            && name.trim() != original.as_str()
            && !*saving
            && !*close;
        let sw = 92.;
        let save_rect = sub(body, bx + bw - sw, 66., sw, 36.);
        let old = ui.enabled;
        ui.enabled = old && valid;
        let label = if *saving { tr("Saving…") } else { tr("Save") };
        let save = pill(ui, "profile-edit-save", save_rect, label, None, false);
        ui.enabled = old;
        if save && valid {
            *saving = true;
            *error = false;
            self.jobs
                .set_profile_name(username.clone(), name.trim().to_string());
            ui.ctx.request_repaint();
        }
        if *error {
            text(
                ui,
                sub(body, bx, 112., bw, 24.),
                tr("Couldn’t update profile. Try again."),
                12.5,
                Weight::Regular,
                PINK,
            );
        }
        ui.space(10.);
        para(
            ui,
            tr("By proceeding, you agree to give Spotify access to the image you choose to upload. Please make sure you have the right to upload the image."),
        );
    }
}
