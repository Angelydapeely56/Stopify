//! What can be done with an extension, and the settings it declares itself.
use super::*;

pub(in crate::extensions) enum Act {
    Enable(bool),
    Reload,
    ShowLog,
    ClearData,
    Remove,
    /// Run, field and its new value.
    Set(u64, String, Value),
    /// Run and the button that was pressed.
    Press(u64, String),
}

impl Desk {
    /// Returns whether the extension is gone now.
    pub(in crate::extensions) fn carry_out(&mut self, ctx: &mut Context, file: &str, name: &str, act: Act) -> bool {
        match act {
            Act::Enable(on) => self.enable_extension(file, on),
            Act::Reload => {
                self.extensions.reload(file);
                ctx.toast(Some(Icon::Check), tr("Extension reloaded"));
            }
            Act::ShowLog => {
                let body = self.extensions.read_log(file);
                self.popup(
                    ctx,
                    menus::Menu::Message {
                        run: None,
                        title: format!("{name} — Log"),
                        from: file.to_owned(),
                        body,
                        sections: Vec::new(),
                        buttons: Vec::new(),
                        progress: None,
                    },
                );
            }
            Act::ClearData => {
                self.extensions.clear_storage(file);
                ctx.toast(Some(Icon::Check), tr("Extension data cleared"));
            }
            Act::Remove => {
                self.enable_extension(file, false);
                self.extensions.expanded.remove(file);
                let removed = self.extensions.remove_file(file).is_ok();
                if removed {
                    ctx.toast(Some(Icon::Check), tf("Removed “{name}”", &[("name", name)]));
                } else {
                    ctx.toast(Some(Icon::Warning), tr("Couldn’t remove this extension"));
                }
                return removed;
            }
            Act::Set(run, id, value) => self.extensions.send_setting_change(run, &id, value),
            Act::Press(run, id) => self.extensions.send_setting_action(run, &id),
        }
        false
    }

    /// Address and name of the playlists a `playlist` field offers.
    pub(in crate::extensions) fn playlist_choices(&self) -> Vec<(String, String)> {
        self.library()
            .iter()
            .filter(|i| i.kind == LibraryKind::Playlist)
            .map(|i| (i.uri.clone(), i.name.clone()))
            .collect()
    }

    /// Shared renderer for `Mystify.settings` fields, used by both Settings → Extensions and the Extensions detail page.
    pub(in crate::extensions) fn render_extension_settings_fields(
        &mut self,
        ui: &mut Ui,
        file: &str,
        run_id: u64,
        fields: &[SettingField],
        user_playlists: &[(String, String)],
        acts: &mut Vec<Act>,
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
                        acts.push(Act::Set(run_id, field.id.clone(), json!(!current)));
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
                        acts.push(Act::Set(run_id, field.id.clone(), json!(val)));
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
                                acts.push(Act::Set(run_id, field.id.clone(), json!(opt.value)));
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
                        acts.push(Act::Set(run_id, field.id.clone(), json!(rounded)));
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
                            acts.push(Act::Set(run_id, field.id.clone(), json!(u)));
                        }
                    }
                }
                SettingKind::Button => {
                    ui.horizontal(|ui| {
                        if action(ui, &field.label, icon_named(&field.icon), false) {
                            acts.push(Act::Press(run_id, field.id.clone()));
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
