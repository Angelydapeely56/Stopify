//! Local playback controls and automatic theme selection.
use super::*;
use mystify_player::ShuffleMode;

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Preferences {
    mode: ShuffleMode,
    always_crossfade: bool,
    pub allow_fallback: bool,
    no_sleep_fade: bool,
    pub remaining: bool,
    snoozes: HashMap<String, (String, u64)>,
    theme: ThemeRule,
}

#[derive(Default)]
pub struct View {
    output_loss: u64,
    sleep_gain: Option<f32>,
    pub sleep_end: Option<u64>,
    theme_checked: Option<Instant>,
    automatic: Option<String>,
    sessions_open: bool,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct ThemeRule {
    mode: usize,
    day: String,
    night: String,
    start: usize,
    end: usize,
}

impl Default for ThemeRule {
    fn default() -> Self {
        Self {
            mode: 0,
            day: "nord".into(),
            night: "midnight".into(),
            start: 7,
            end: 20,
        }
    }
}

fn daytime(hour: usize, start: usize, end: usize) -> bool {
    if start <= end {
        (start..end).contains(&hour)
    } else {
        hour >= start || hour < end
    }
}

#[cfg(windows)]
fn windows_light() -> Option<bool> {
    let key = windows_registry::CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .ok()?;
    Some(key.get_u32("AppsUseLightTheme").ok()? != 0)
}

impl ThemeRule {
    fn current(&self) -> Option<&str> {
        let day = match self.mode {
            1 => daytime(listening::local_hour() as usize, self.start, self.end),
            #[cfg(windows)]
            2 => windows_light()?,
            _ => return None,
        };
        let id = if day { &self.day } else { &self.night };
        themes::find(id).map(|preset| preset.id)
    }
}

fn now() -> u64 {
    session::now_ms() / 1000
}

impl Preferences {
    pub fn configure_sessions(&self, player: &Player, user: &str, disabled: bool) {
        if cfg!(any(test, feature = "lab")) {
            return;
        }
        let path = (!disabled && !user.is_empty()).then(|| {
            user_data::data_dir().join(format!("sessions-{}.json", listening::account_key(user)))
        });
        player.send(PlayerCommand::SetSessionFile(path));
    }

    pub fn configure_player(&mut self, player: &Player, user: &str, disabled: bool) {
        self.configure_sessions(player, user, disabled);
        self.send_snoozes(player);
        player.send(PlayerCommand::SetShuffleMode(self.mode));
        player.send(PlayerCommand::SetSmartCrossfade(!self.always_crossfade));
        player.send(PlayerCommand::SetPauseOnDisconnect(!self.allow_fallback));
    }

    fn send_snoozes(&mut self, player: &Player) {
        let stamp = now();
        self.snoozes.retain(|_, (_, end)| *end > stamp);
        let dates = self
            .snoozes
            .iter()
            .map(|(uri, (_, end))| (uri.clone(), *end))
            .collect();
        player.send(PlayerCommand::SetSnoozes(dates));
    }
}

fn fade_gain(remaining_ms: u64) -> f32 {
    remaining_ms.min(60_000) as f32 / 60_000.
}

impl Desk {
    pub fn apply_sleep_fade(&mut self) {
        // Let the player handle EOF even when the UI is minimized. Connect
        // devices continue to use the progress reported by the remote player.
        let at_end = matches!(self.v.sleep, Some(SleepTimer::EndOfTrack { .. }))
            && self.remote_target().is_none();
        if at_end != self.v.everyday.sleep_end.is_some() {
            self.v.everyday.sleep_end = at_end.then_some(self.local.finished_serial);
            self.player.send(PlayerCommand::SleepAtEnd(at_end));
        }
        let gain = if self.extra.everyday.no_sleep_fade || self.remote_target().is_some() {
            1.
        } else {
            match &self.v.sleep {
                Some(SleepTimer::Minutes { until, .. }) => {
                    fade_gain(until.saturating_duration_since(Instant::now()).as_millis() as u64)
                }
                Some(SleepTimer::EndOfTrack { uri })
                    if self.audio.duration_ms > 0
                        && self
                            .audio
                            .now_playing
                            .as_ref()
                            .is_some_and(|track| track.uri == *uri) =>
                {
                    fade_gain(
                        self.audio
                            .duration_ms
                            .saturating_sub(self.audio.position_ms),
                    )
                }
                _ => 1.,
            }
        };
        if self.v.everyday.sleep_gain != Some(gain) {
            self.player.send(PlayerCommand::SetSleepGain(gain));
            self.v.everyday.sleep_gain = Some(gain);
        }
    }

    pub fn tick_everyday(&mut self, ctx: &mut Context) {
        if self.local.output_lost_serial != self.v.everyday.output_loss {
            self.v.everyday.output_loss = self.local.output_lost_serial;
            ctx.toast(
                Some(Icon::VolumeX),
                tr("Audio output disconnected. Choose an output before resuming."),
            );
        }
        if self
            .v
            .everyday
            .theme_checked
            .is_none_or(|at| at.elapsed() >= Duration::from_secs(20))
        {
            self.v.everyday.theme_checked = Some(Instant::now());
            let new = self.extra.everyday.theme.current();
            if new != self.v.everyday.automatic.as_deref() {
                self.v.everyday.automatic = new.map(str::to_owned);
                css::set_base(self.theme_base());
                ctx.request_repaint();
            }
        }
        if self.extra.everyday.theme.mode != 0 {
            ctx.request_repaint_after(Duration::from_secs(20));
        }
    }
    pub fn effective_theme(&self) -> &str {
        self.v
            .everyday
            .automatic
            .as_deref()
            .unwrap_or(&self.extra.theme)
    }

    pub fn manual_theme(&mut self) {
        self.extra.everyday.theme.mode = 0;
        self.v.everyday.automatic = None;
    }

    /// Says so when playback is on another device.
    pub(crate) fn plays_here(&self, ctx: &mut Context) -> bool {
        let here = self.remote_target().is_none();
        if !here {
            ctx.toast(
                Some(Icon::Info),
                tr("Switch playback to this computer first."),
            );
        }
        here
    }
    pub(crate) fn local_action(&mut self, ctx: &mut Context, action: PlayerCommand) {
        if !self.plays_here(ctx) {
            return;
        }
        self.dj.cancel();
        self.v.radio_seq = self.v.radio_seq.wrapping_add(1);
        self.v.remote_ab.clear();
        self.v.started = true;
        self.v.pending_play = None;
        self.v.restore = None;
        self.player.send(action);
    }
    pub fn play_once(&mut self, ctx: &mut Context, track: &Track) {
        if !track.is_playable() {
            ctx.toast(Some(Icon::Info), tr("This song is not available."));
            return;
        }
        if !self.track_blocked(track) {
            self.local_action(ctx, PlayerCommand::PlayOnce(track.clone()));
        }
    }
    pub fn undo_playback(&mut self, ctx: &mut Context) {
        if self.local.can_undo {
            self.local_action(ctx, PlayerCommand::Undo);
        } else {
            ctx.toast(Some(Icon::Info), tr("Nothing to undo"));
        }
    }
    // Collection controls choose the first eligible song. Clicking a specific
    // row still lets the listener play that song without removing its snooze.
    pub fn start_collection(
        &mut self,
        label: &str,
        uri: &str,
        tracks: &[Track],
        shuffle_at: Option<usize>,
    ) {
        let start = shuffle_at.unwrap_or(0).min(tracks.len().saturating_sub(1));
        let Some(index) = (start..tracks.len())
            .chain(0..start)
            .find(|&i| tracks[i].is_playable() && !self.snoozed(&tracks[i]) && !self.track_blocked(&tracks[i]))
        else {
            return;
        };
        self.start(label, uri, tracks, index);
        if shuffle_at.is_some() {
            self.player.set_shuffle(true);
        }
    }
    pub fn snoozed(&self, track: &Track) -> bool {
        self.extra
            .everyday
            .snoozes
            .get(&track.uri)
            .is_some_and(|(_, end)| *end > now())
    }
    fn unsnooze(&mut self, ctx: &mut Context, uri: &str) {
        self.extra.everyday.snoozes.remove(uri);
        self.extra.everyday.send_snoozes(&self.player);
        self.save();
        ctx.toast(Some(Icon::Check), tr("Song can play again"));
    }
    pub fn snooze_song(&mut self, ctx: &mut Context, track: &Track, days: u64) {
        if days == 0 {
            return self.unsnooze(ctx, &track.uri);
        }
        let title = format!("{} · {}", track.title, track.artist_names);
        let end = now() + days.min(30) * 86400;
        self.extra
            .everyday
            .snoozes
            .insert(track.uri.clone(), (title, end));
        self.extra.everyday.send_snoozes(&self.player);
        self.save();
        ctx.toast(Some(Icon::Moon), tr("Song snoozed on this computer"));
    }

    pub fn shuffle_mode(&self) -> ShuffleMode {
        self.extra.everyday.mode
    }

    pub fn shuffle_choices() -> [(ShuffleMode, &'static str); 3] {
        [
            (ShuffleMode::Random, tr("Random")),
            (ShuffleMode::Balanced, tr("Balanced")),
            (ShuffleMode::Fresh, tr("Fresh")),
        ]
    }

    pub fn select_shuffle_mode(&mut self, mode: ShuffleMode) {
        if self.shuffle_mode() != mode {
            self.extra.everyday.mode = mode;
            self.player.send(PlayerCommand::SetShuffleMode(mode));
            self.save();
        }
    }

    pub fn everyday_settings(&mut self, ui: &mut Ui) {
        self.settings_card(ui, "everyday", tr("Everyday listening"), tr("Shuffle, sleep timer and audio outputs"), |this, ui| {
            let choices = Self::shuffle_choices();
            let mut selected = choices.iter().position(|(mode, _)| *mode == this.shuffle_mode()).unwrap_or_default();
            if this.preference_picker(ui, "shuffle-mode", tr("Shuffle style"), &mut selected, &choices.map(|(_, name)| name)) {
                this.select_shuffle_mode(choices[selected].0);
            }
            settings::setting_hint(ui, tr("Balanced spreads out artists. Fresh favors songs you haven’t played lately."));
            if this.setting_switch(ui, tr("Smart crossfade"), !this.extra.everyday.always_crossfade) {
                this.extra.everyday.always_crossfade ^= true;
                this.player.send(PlayerCommand::SetSmartCrossfade(!this.extra.everyday.always_crossfade));
                this.save();
            }
            settings::setting_hint(ui, tr("When crossfade is on, keep consecutive album tracks together without overlap."));
            if this.setting_switch(ui, tr("Fade during the last minute of the sleep timer"), !this.extra.everyday.no_sleep_fade) {
                this.extra.everyday.no_sleep_fade ^= true;
                this.save();
            }
            if this.setting_switch(ui, tr("Pause when the audio output disconnects"), !this.extra.everyday.allow_fallback) {
                this.extra.everyday.allow_fallback ^= true;
                this.player.send(PlayerCommand::SetPauseOnDisconnect(!this.extra.everyday.allow_fallback));
                this.save();
            }
            settings::setting_hint(ui, tr("Each output remembers its volume, normalization and equalizer settings."));
            let stamp = now();
            let mut active: Vec<_> = this.extra.everyday.snoozes.iter().filter(|(_, (_, until))| *until > stamp).collect();
            active.sort_by_key(|(_, (_, end))| *end);
            let count = active.len();
            if count > 0 {
                let active: Vec<_> = active.into_iter().map(|(uri, (name, end))| (uri.clone(), name.clone(), *end)).collect();
                if this.fold(ui, "snoozes", tr("Snoozed songs"), &count.to_string()) {
                    for (uri, name, end) in active {
                        let label = format!("{name} · {} d", (end - stamp).div_ceil(86400));
                        let b = this.setting_with(ui, &label, 96.);
                        if pill(ui, ("wake", &uri), b, tr("Unsnooze"), None, false) { this.unsnooze(ui.ctx, &uri); }
                    }
                }
            }
        });
    }

    fn preference_picker(
        &self,
        ui: &mut Ui,
        id: &str,
        label: &str,
        selected: &mut usize,
        options: &[&str],
    ) -> bool {
        let b = self.setting(ui, label);
        *selected = (*selected).min(options.len() - 1);
        ui.in_rect(id, b, |ui| {
            ComboBox::new(selected, options)
                .width(b.width())
                .max_height(280.)
                .show(ui)
        })
    }

    pub fn schedule_settings(&mut self, ui: &mut Ui) {
        self.settings_card(
            ui,
            "auto-themes",
            tr("Automatic themes"),
            tr("Choose a preset for day and night"),
            |this, ui| {
                let mut rule = this.extra.everyday.theme.clone();
                let modes = [tr("Manual"), tr("Schedule"), tr("Follow Windows")];
                let mut changed = this.preference_picker(
                    ui,
                    "automatic",
                    tr("Change themes"),
                    &mut rule.mode,
                    &modes[..if cfg!(windows) { 3 } else { 2 }],
                );
                if rule.mode != 0 {
                    let names: Vec<_> = themes::PRESETS.iter().map(|p| p.name).collect();
                    for (key, label, id) in [
                        ("day-preset", tr("Day theme"), &mut rule.day),
                        ("night-preset", tr("Night theme"), &mut rule.night),
                    ] {
                        let mut i = themes::PRESETS
                            .iter()
                            .position(|p| p.id == *id)
                            .unwrap_or_default();
                        if this.preference_picker(ui, key, label, &mut i, &names) {
                            *id = themes::PRESETS[i].id.to_owned();
                            changed = true;
                        }
                    }
                    if rule.mode == 1 {
                        let times: Vec<_> = (0..24).map(|hour| format!("{hour:02}:00")).collect();
                        let times: Vec<_> = times.iter().map(String::as_str).collect();
                        changed |= this.preference_picker(
                            ui,
                            "day-start",
                            tr("Day starts"),
                            &mut rule.start,
                            &times,
                        );
                        changed |= this.preference_picker(
                            ui,
                            "night-start",
                            tr("Night starts"),
                            &mut rule.end,
                            &times,
                        );
                        if rule.start == rule.end {
                            settings::setting_hint(
                                ui,
                                tr("Matching start times keep the night theme active all day."),
                            );
                        }
                    }
                    settings::setting_hint(
                        ui,
                        tr("Choosing a theme manually turns automatic switching off."),
                    );
                }
                if changed {
                    this.extra.everyday.theme = rule;
                    this.v.everyday.theme_checked = None;
                    this.tick_everyday(ui.ctx);
                    this.save();
                }
            },
        );
    }
    pub fn queue_tools(&mut self, ui: &mut Ui) {
        if self.remote_target().is_some() {
            return;
        }
        let local = self.local.clone();
        let a = row(ui, 34.);
        let w = a.width();
        let label = format!(
            "{} {} · {}",
            format_count(local.queued_count as u64),
            tr("queued"),
            format_ms(local.queued_duration_ms)
        );
        let has_upcoming = !local.upcoming.is_empty();
        let clear_w = if has_upcoming {
            (ui.ctx.measure(tr("Clear all"), 13., Weight::Semibold).x + 24.).clamp(78., 110.)
        } else {
            0.
        };
        let undo_w = if local.can_undo { 68. } else { 0. };
        let buttons_w = clear_w + undo_w + if has_upcoming && local.can_undo { 6. } else { 0. };
        text(
            ui,
            sub(a, 6., 0., (w - buttons_w - 10.).max(10.), 34.),
            &label,
            13.,
            Weight::Semibold,
            muted_color(),
        );
        let mut bx = w;
        if has_upcoming {
            bx -= clear_w;
            if pill(
                ui,
                "clear-all-queue",
                sub(a, bx, 1., clear_w, 32.),
                tr("Clear all"),
                None,
                false,
            ) {
                self.player.send(PlayerCommand::ClearUpcoming);
            }
            bx -= 6.;
        }
        if local.can_undo {
            bx -= undo_w;
            if pill(
                ui,
                "undo-playback",
                sub(a, bx, 1., undo_w, 32.),
                tr("Undo"),
                None,
                false,
            ) {
                self.undo_playback(ui.ctx);
            }
        }
        let a = row(ui, 36.);
        let half = (a.width() - 6.) * 0.5;
        if pill(
            ui,
            "jump-song",
            sub(a, 0., 2., half, 32.),
            tr("Find song"),
            None,
            false,
        ) {
            self.jump_to_playing(ui.ctx);
        }
        if pill(
            ui,
            "history",
            sub(a, half + 6., 2., half, 32.),
            tr("History"),
            None,
            false,
        ) {
            self.go(Route::Listening);
        }
        if self.extra.no_local_history || local.sessions.is_empty() {
            return;
        }
        let a = row(ui, 36.);
        let open = self.v.everyday.sessions_open;
        if pill(
            ui,
            "sessions",
            a,
            tr("Resume a session"),
            Some(if open {
                Icon::ChevronUp
            } else {
                Icon::ChevronDown
            }),
            open,
        ) {
            self.v.everyday.sessions_open ^= true;
        }
        if open {
            for (index, session) in local.sessions.iter().enumerate() {
                let a = row(ui, 54.);
                let (r, h) = hit(ui, ("session", index), a, &session.track.title);
                ui.painter().fill(a, 8., Color::white(0.08 * h));
                self.cover(
                    ui,
                    sub(a, 4., 7., 40., 40.),
                    &session.track.art,
                    false,
                    Icon::Music,
                );
                let w = (a.width() - 56.).max(8.);
                text(
                    ui,
                    sub(a, 52., 6., w, 22.),
                    &session.track.title,
                    14.,
                    Weight::Semibold,
                    text_color(),
                );
                let subtitle = format!("{} · {}", format_ms(session.position_ms), session.label);
                text(
                    ui,
                    sub(a, 52., 27., w, 20.),
                    &subtitle,
                    12.,
                    Weight::Regular,
                    muted_color(),
                );
                if r.clicked() {
                    self.local_action(ui.ctx, PlayerCommand::ResumeSession(index));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn schedule_handles_midnight_and_exact_boundaries() {
        assert!(daytime(7, 7, 20));
        assert!(!daytime(20, 7, 20));
        assert!(daytime(2, 22, 6));
        assert!(daytime(23, 22, 6));
        assert!(!daytime(6, 22, 6));
        assert!(!daytime(7, 7, 7));
    }
    #[test]
    fn sleep_timer_only_attenuates_the_final_minute() {
        assert_eq!(fade_gain(120_000), 1.0);
        assert_eq!(fade_gain(30_000), 0.5);
        assert_eq!(fade_gain(0), 0.0);
    }
    #[test]
    fn old_settings_enable_protection_and_keep_manual_theme() {
        let prefs: Extras = serde_json::from_str("{}").unwrap();
        assert!(!prefs.everyday.allow_fallback);
        assert!(prefs.everyday.theme.current().is_none());
        assert!(!prefs.no_local_history);
    }
}
