//! The settings page, in the order people look for things: the account, the sound, how it looks,
//! and what is rarely touched at the end.
use super::*;
use std::cell::Cell;
use menus::Menu;

const SHORTCUTS: [(&str, &str); 15] = [
    ("Space", "Play or pause"),
    ("Ctrl ← →", "Previous or next"),
    ("Shift ← →", "5 seconds back or ahead"),
    ("Ctrl S", "Shuffle"),
    ("Ctrl R", "Repeat"),
    ("Ctrl ↑ ↓", "Volume"),
    ("M", "Mute"),
    ("Ctrl K", "Search"),
    ("Alt ← →", "Back or forward"),
    ("L", "Lyrics"),
    ("Q", "Queue"),
    ("F11", "Full screen"),
    ("Esc", "Close"),
    ("Ctrl + −", "Zoom"),
    ("Ctrl 0", "Default size"),
];

/// Index the actual translated labels as the page lays them out. Jump once per
/// edit or Enter, leaving wheel scrolling free between searches.
#[derive(Default)]
pub struct Find {
    query: String,
    current: usize,
    count: Cell<usize>,
    target: Cell<Option<f32>>,
    jump: bool,
}

impl Find {
    pub fn new(query: &str) -> Self {
        Self { query: query.trim().to_lowercase(), jump: true, ..Self::default() }
    }

    pub fn next(&mut self, reverse: bool) {
        let n = self.count.get().max(1);
        self.current = (self.current + if reverse { n - 1 } else { 1 }) % n;
        self.jump = true;
    }

    pub fn mark(&self, ui: &mut Ui, a: Rect, label: &str) {
        if self.query.is_empty() || !label.to_lowercase().contains(&self.query) {
            return;
        }
        let selected = self.count.get() == self.current;
        self.count.set(self.count.get() + 1);
        if selected {
            self.target.set(Some(a.top()));
        }
        ui.painter().fill(a, 12., accent_color().fade(if selected { 0.26 } else { 0.1 }));
    }

    pub fn scroll_target(&mut self) -> Option<f32> {
        if self.jump && self.target.get().is_some() {
            self.jump = false;
            return self.target.take();
        }
        None
    }
}

impl Desk {
    pub fn settings_group(&self, ui: &mut Ui, label: &str) {
        ui.space(14.);
        let a = row(ui, 32.);
        self.v.settings_find.mark(ui, a, label);
        text(ui, a, label, section_size(), Weight::Bold, WHITE)
    }

    pub fn settings(&mut self, ui: &mut Ui) {
        self.v.settings_find.count.set(0);
        self.v.settings_find.target.set(None);
        page_title(ui, tr("Settings"));
        self.account_settings(ui);
        self.general_settings(ui);
        self.sound_settings(ui);
        self.playback_settings(ui);
        self.connect_settings(ui);
        self.home_settings(ui);
        self.appearance_settings(ui);
        self.performance_settings(ui);
        self.lyrics_settings(ui);
        self.control_settings(ui);
        self.storage_settings(ui);
        self.extension_settings(ui);
        self.proxy_settings(ui);
        self.about_settings(ui);
        let find = &mut self.v.settings_find;
        if !find.query.is_empty() {
            let n = find.count.get();
            if find.current >= n && find.current != 0 {
                find.current = 0;
                find.jump = true;
                ui.ctx.request_repaint();
            }
            self.v.playlist_find_matches = Some(((find.current + 1).min(n), n));
        }
    }
    /// A line that shows or hides what belongs to it. Returns whether that is shown.
    pub fn fold(&mut self, ui: &mut Ui, key: &'static str, label: &str, state: &str) -> bool {
        let open = self.v.unfolded.contains(key);
        let b = self.setting_with(ui, label, 110.);
        let a = rect(ui.max_rect.left(), b.top() - 7., ui.available_width(), 48.);
        let (r, h) = hit_with(ui, ("fold", key), a, |n| {
            n.label(label).expanded(open);
        });
        ui.painter().fill(a, 13., Color::white(0.05 * h));
        right(ui, sub(b, 0., 0., b.width() - 30., 34.), state, 14., Weight::Medium, MUTED);
        ui.painter().icon(vec2(b.right() - 9., b.center().y), 17., if open { Icon::ChevronUp } else { Icon::ChevronDown }, text_color());
        if r.clicked() {
            if self.v.unfolded.remove(key) {
                self.extra.open_settings.remove(key);
            } else {
                self.v.unfolded.insert(key);
                self.extra.open_settings.insert(key.into());
            }
            self.save();
        }
        open
    }
    /// Who is signed in.
    fn account_settings(&mut self, ui: &mut Ui) {
        let a = row(ui, 94.);
        surface(ui, a, 23., 0.);
        let exit = button_width(ui, tr("Sign out"), 14., 32., 118.);
        if let Some(p) = self.pages.get(&Route::Profile).cloned() {
            if let Page::Profile(user) = p.as_ref() {
                self.cover(
                    ui,
                    sub(a, 15., 14., 66., 66.),
                    &user.avatar,
                    true,
                    Icon::User,
                );
                text(
                    ui,
                    sub(a, 98., 14., a.width() - exit - 137., 36.),
                    &user.display_name,
                    22.,
                    Weight::Bold,
                    WHITE,
                );
                let status = if self.v.plan.is_empty() {
                    tr("Signed in with Spotify").into()
                } else {
                    format!("Spotify {}, {}", self.v.plan, self.v.market)
                };
                text(
                    ui,
                    sub(a, 98., 49., a.width() - exit - 137., 25.),
                    &status,
                    14.,
                    Weight::Regular,
                    MUTED,
                )
            }
        } else {
            text(
                ui,
                a.shrink(18.),
                tr("Spotify account"),
                19.,
                Weight::Semibold,
                WHITE,
            )
        }
        if pill(
            ui,
            "exit",
            sub(a, a.width() - 19. - exit, 28., exit, 38.),
            tr("Sign out"),
            None,
            false,
        ) {
            self.popup(ui.ctx, Menu::Logout)
        }
    }
    /// The language, and what the window does.
    fn general_settings(&mut self, ui: &mut Ui) {
        self.settings_group(ui, tr("General"));
        let b = self.setting(ui, tr("Language"));
        let current = self.extra.language.unwrap_or_else(i18n::current);
        let mut selected = current.index();
        let names: Vec<&str> = Language::ALL.iter().map(|l| l.native_name()).collect();
        let picked = ui.in_rect("language", b, |ui| {
            ComboBox::new(&mut selected, &names)
                .width(b.width())
                .max_height(330.)
                .show(ui)
        });
        if picked {
            let next = Language::from_index(selected);
            if next != current {
                self.extra.language = Some(next);
                i18n::set(next);
                ui.ctx.text.set_locale(next.code());
                self.v.lang_at = ui.ctx.time.max(0.001);
                self.save();
                crate::tray::refresh_language();
                // Spotify's own titles are in the old language.
                self.pages.retain(|r, _| matches!(r, Route::Profile | Route::Library(_)));
                self.loading.clear();
                self.errors.clear();
                self.reload(Route::library());
                ui.ctx.request_repaint();
            }
        }
        #[cfg(windows)]
        self.startup_setting(ui);
        let minimize = self.extra.close_behavior == CloseBehavior::MinimizeToTray;
        if self.setting_switch(ui, tr("Close button should minimize the Stopify window"), minimize) {
            self.extra.close_behavior = if minimize { CloseBehavior::Quit } else { CloseBehavior::MinimizeToTray };
            self.save();
        }
        para(
            ui,
            match (tray::enabled(), minimize) {
                (false, _) => tr("This desktop has no tray, so closing the window quits Stopify."),
                (true, true) => tr("Stopify keeps playing and waits in the tray."),
                (true, false) => tr("Closing the window quits Stopify."),
            },
        );
    }
    /// How good and how loud songs are.
    fn sound_settings(&mut self, ui: &mut Ui) {
        self.settings_group(ui, tr("Sound"));
        let labels: Vec<&str> = AudioQuality::ALL.iter().map(|q| tr(q.label())).collect();
        let b = self.setting(ui, tr("Streaming quality"));
        let mut quality = self.extra.audio_quality.index();
        let picked = ui.in_rect("streaming-quality", b, |ui| {
            ComboBox::new(&mut quality, &labels)
                .width(b.width())
                .show(ui)
        });
        if picked {
            self.extra.audio_quality = AudioQuality::from_index(quality);
            stopify_core::spclient::set_audio_quality(self.extra.audio_quality);
            self.save();
        }
        para(ui, tr(self.extra.audio_quality.detail()));
        let format = &self.audio.format_label;
        let badge = playback::stream_badge(format).filter(|_| self.audio.now_playing.is_some());
        let display_format = playback::localized_format(format);
        let a = row(ui, 28.);
        if let Some(badge) = badge {
            let line = tf("Currently playing: {format}", &[("format", &display_format)]);
            let text_w = ui.ctx.measure(&line, 14., Weight::Regular).x;
            text(
                ui,
                rect(a.left(), a.top(), (text_w + 2.).min(a.width()), a.height()),
                &line,
                14.,
                Weight::Regular,
                MUTED,
            );
            let badge_w = ui.ctx.measure(badge, 11.5, Weight::Semibold).x + 22.;
            let bx = (a.left() + text_w + 10.).min((a.right() - badge_w).max(a.left()));
            let b = rect(bx, a.center().y - 11., badge_w, 22.);
            ui.painter().fill(b, Corner::Capsule, Color::hex(0x3b82f6));
            center(ui, b, badge, 11.5, Weight::Semibold, WHITE);
        } else {
            para(
                ui,
                tr("Auto picks the best quality available. Lossless prefers FLAC and falls back to 320 kbps; requires Spotify Premium."),
            );
        }
        if self.setting_switch(ui, tr("Normalize volume"), !self.extra.no_normalize) {
            self.extra.no_normalize ^= true;
            self.extra.apply_sound(&self.player);
            self.save()
        }
        para(ui, tr("Sets the same volume level for all songs and podcasts."));
        if !self.extra.no_normalize {
            let b = self.setting(ui, tr("Volume level"));
            let labels = VolumeLevel::ALL.map(|(_, label)| tr(label));
            let mut level = VolumeLevel::ALL.iter().position(|(l, _)| *l == self.extra.volume_level).unwrap_or(1);
            if ui.in_rect("volume-level", b, |ui| ui.add(Segmented::new(&mut level, &labels).width(b.width()))).changed() {
                self.extra.volume_level = VolumeLevel::ALL[level].0;
                self.extra.apply_sound(&self.player);
                self.save()
            }
            para(ui, match self.extra.volume_level {
                VolumeLevel::Loud => tr("For noisy places. The loudest moments are limited, which may cost some audio quality."),
                VolumeLevel::Normal => tr("For most places. No effect on audio quality."),
                VolumeLevel::Quiet => tr("For quiet places. No effect on audio quality."),
            });
        }
        if self.fold(ui, "equalizer", tr("Equalizer"), if self.extra.eq_enabled { tr("On") } else { tr("Off") }) {
            self.equalizer(ui)
        }
    }
    /// How songs follow each other.
    fn playback_settings(&mut self, ui: &mut Ui) {
        self.settings_group(ui, tr("Playback"));
        if self.setting_switch(ui, tr("Crossfade songs"), self.extra.crossfade) {
            self.extra.crossfade ^= true;
            self.extra.apply_sound(&self.player);
            self.save()
        }
        if self.extra.crossfade {
            self.crossfade_length(ui)
        }
        para(ui, tr("The end of a song fades into the start of the next one."));
        if self.setting_switch(ui, tr("Gapless playback"), !self.extra.no_gapless) {
            self.extra.no_gapless ^= true;
            self.extra.apply_sound(&self.player);
            self.save()
        }
        para(ui, tr("Songs follow each other without a pause."));
        let enabled = ui.enabled;
        if self.audio.context_uri == stopify_core::dj::URI {
            para(ui, tr("DJ controls the order of this set. Your playback settings return when you play something else."));
            ui.enabled = false;
        }
        if self.setting_switch(ui, tr("Auto-advance"), self.audio.auto_advance) {
            self.player.set_auto_advance(!self.audio.auto_advance)
        }
        ui.enabled = enabled;
    }
    /// The phone as a remote control, and the listening history.
    fn connect_settings(&mut self, ui: &mut Ui) {
        self.settings_group(ui, tr("Phone and history"));
        if self.setting_switch(ui, tr("Spotify Connect"), !self.extra.no_connect) {
            self.extra.no_connect ^= true;
            self.connect.enable(!self.extra.no_connect);
            self.save();
        }
        if !self.extra.no_connect {
            para(ui, tr(&self.connect.status()));
            para(
                ui,
                tr("Open Spotify on your phone, tap the devices button and choose this computer to control Stopify from anywhere."),
            );
        }
        self.history_setting(ui)
    }
    fn history_setting(&mut self, ui: &mut Ui) {
        if self.setting_switch(ui, tr("Add what I play to my Spotify history"), !self.extra.no_history) {
            self.extra.no_history ^= true;
            self.history_log.enable(!self.extra.no_history);
            self.save()
        }
        para(ui, tr("Songs you listen to for at least 30 seconds count for your history, recommendations and Wrapped. Without internet they are sent later."));
    }
    /// What the app looks like.
    fn appearance_settings(&mut self, ui: &mut Ui) {
        self.settings_group(ui, tr("Appearance"));
        let a = row(ui, skin::cards_height(ui.available_width()));
        if let Some(skin) = skin::cards(ui, a, self.extra.skin.or(Some(Skin::Glass))) {
            self.set_skin(ui.ctx, skin)
        }
        ui.space(6.);
        let a = row(ui, 34.);
        self.v.settings_find.mark(ui, a, tr("Theme"));
        text(ui, a, tr("Theme"), 15., Weight::Semibold, WHITE);
        let current = if self.extra.theme == "custom" {
            tr("Custom theme")
        } else {
            themes::find(&self.extra.theme).map_or(tr("Default"), |t| t.name)
        };
        right(ui, a, current, 14., Weight::Medium, MUTED);
        self.theme_settings(ui);
        ui.space(6.);
        self.zoom_level(ui);
        // The bar of the other version always reaches over the whole window.
        if !css::spotify() && self.setting_switch(ui, tr("Player bar across the whole window"), self.extra.wide_bar) {
            self.extra.wide_bar ^= true;
            self.save()
        }
        if self.setting_switch(ui, tr("Library as covers only"), self.extra.compact) {
            let next = !self.extra.compact;
            self.fold_library(next)
        }
        let cols = self.extra.track_columns;
        let visible = cols.visible_count();
        let col_state = if visible == 4 { tr("All").to_string() } else { format!("{visible}/4") };
        if self.fold(ui, "track-columns", tr("Track list columns"), &col_state) {
            if self.setting_switch(ui, tr("Album"), !self.extra.track_columns.hide_album) {
                self.extra.track_columns.hide_album ^= true;
                self.save();
            }
            if self.setting_switch(ui, tr("Date added"), !self.extra.track_columns.hide_added) {
                self.extra.track_columns.hide_added ^= true;
                self.save();
            }
            if self.setting_switch(ui, tr("Plays"), !self.extra.track_columns.hide_plays) {
                self.extra.track_columns.hide_plays ^= true;
                self.save();
            }
            if self.setting_switch(ui, tr("Time"), !self.extra.track_columns.hide_time) {
                self.extra.track_columns.hide_time ^= true;
                self.save();
            }
            para(ui, tr("Title and artist are always shown. Optional columns hide automatically when the window is narrow."));
        }
        if self.setting_switch(ui, tr("Canvas in Now Playing"), self.extra.canvas) {
            self.extra.canvas ^= true;
            self.save()
        }
        if self.setting_switch(ui, tr("Custom CSS (hot-reload)"), self.extra.custom_css) {
            self.extra.custom_css ^= true;
            self.save();
        }
        if self.extra.custom_css {
            let css_path = css::default_css_path();
            para(
                ui,
                &tf(
                    "CSS file: {path}",
                    &[("path", &css_path.display().to_string())],
                ),
            );
            ui.horizontal(|ui| {
                if action(ui, tr("Open folder"), Icon::Folder, false) {
                    css::open_folder(&css_path);
                }
                if action(ui, tr("Open file"), Icon::Pencil, false) {
                    css::open_file(&css_path);
                }
            });
        }
    }
    /// What costs speed, traffic and battery.
    fn performance_settings(&mut self, ui: &mut Ui) {
        self.settings_group(ui, tr("Performance"));
        let b = self.setting(ui, tr("Graphics quality"));
        let presets = [Graphics::Maximum, Graphics::Medium, Graphics::Off];
        let mut selected = self.extra.graphics as usize;
        let labels = [tr("Maximum"), tr("Medium"), tr("Off")];
        if ui.in_rect("glass-quality", b, |ui| {
            ui.add(Segmented::new(&mut selected, &labels).width(b.width()))
        }).changed() {
            self.extra.graphics = presets[selected];
            self.save();
            ui.ctx.request_repaint();
        }
        para(ui, match self.extra.graphics {
            Graphics::Off => tr("Solid panels and reduced motion. No glass effects."),
            _ if css::spotify() => tr("Switch to Liquid Glass to see reflections. The Spotify layout stays flat."),
            _ if self.extra.eco => tr("Energy saver overrides glass quality while it is on."),
            Graphics::Maximum => tr("Full reflections, refraction and soft glass shadows."),
            Graphics::Medium => tr("Lighter reflections and blur without glass shadows."),
        });
        if !css::spotify() && self.extra.graphics != Graphics::Off && self.setting_switch(ui, tr("Blurred artwork"), !self.extra.plain) {
            self.extra.plain ^= true;
            self.save()
        }
        let b = self.setting(ui, tr("Artwork quality"));
        let mut quality = self.extra.artwork as usize;
        let labels = ArtworkQuality::ALL.map(|q| tr(q.label()));
        if ui.in_rect("artwork-quality", b, |ui| ui.add(Segmented::new(&mut quality, &labels).width(b.width()))).changed() {
            self.set_artwork(ui.ctx, ArtworkQuality::ALL[quality])
        }
        para(
            ui,
            match self.extra.artwork {
                ArtworkQuality::Low => tr("Loads the smallest covers. Saves traffic and memory, but looks soft."),
                ArtworkQuality::Default => tr("Loads covers as large as they are shown."),
                ArtworkQuality::Highest => tr("Loads the original of large covers, up to 700 KB each."),
            },
        );
        let b = self.setting(ui, tr("Frame rate limit"));
        let mut limit = match self.extra.fps_limit {
            FpsLimit::Fps60 => 0,
            FpsLimit::Fps90 => 1,
            FpsLimit::Adaptive => 2,
        };
        let fps_labels = [tr("60 fps"), tr("90 fps"), tr("Adaptive")];
        if ui
            .in_rect("fps-limit", b, |ui| {
                ui.add(Segmented::new(&mut limit, &fps_labels).width(b.width()))
            })
            .changed()
        {
            self.extra.fps_limit = match limit {
                0 => FpsLimit::Fps60,
                1 => FpsLimit::Fps90,
                _ => FpsLimit::Adaptive,
            };
            self.save();
        }
        para(ui, tr("Adaptive follows the display refresh rate."));
        if self.setting_switch(ui, tr("Energy saver, 30 fps"), self.extra.eco) {
            self.extra.eco ^= true;
            self.save()
        }
        if self.setting_switch(ui, tr("Reduce motion"), self.extra.reduce) {
            self.extra.reduce ^= true;
            self.save()
        }
    }
    /// How lyrics are shown.
    fn lyrics_settings(&mut self, ui: &mut Ui) {
        self.settings_group(ui, tr("Lyrics"));
        let b = self.setting(ui, tr("Text size"));
        let lyric_sizes = [tr("Small"), tr("Normal"), tr("Large")];
        if ui
            .in_rect("text-size", b, |ui| {
                ui.add(
                    Segmented::new(&mut self.extra.lyric_size, &lyric_sizes)
                        .width(b.width()),
                )
            })
            .changed()
        {
            self.save();
            ui.ctx.request_repaint();
        }
        para(ui, tr("Applies to lyrics in the side panel, full-screen player, and mini player. Use Zoom level under Appearance to resize the app."));
        let b = self.setting(ui, tr("Highlight"));
        let mut mode = self.extra.lyric_mode as usize;
        let modes = LyricMode::ALL.map(|(_, label)| tr(label));
        if ui.in_rect("lyric-mode", b, |ui| ui.add(Segmented::new(&mut mode, &modes).width(b.width()))).changed() {
            self.extra.lyric_mode = LyricMode::ALL[mode].0;
            self.save()
        }
        if self.setting_switch(ui, tr("Furigana above kanji"), !self.extra.no_furigana) {
            self.extra.no_furigana ^= true;
            self.save()
        }
        if self.setting_switch(ui, tr("Japanese, Korean and Chinese in Latin letters"), self.extra.lyric_latin) {
            self.extra.lyric_latin ^= true;
            self.save()
        }
        let b = self.setting(ui, tr("Timing adjustment"));
        if icon(
            ui,
            "earlier",
            sub(b, 0., 0., 34., 34.),
            Icon::Minus,
            tr("Delay by 100 ms"),
            false,
        ) {
            self.extra.offset = (self.extra.offset - 100).max(-5000);
            self.save()
        }
        if icon(
            ui,
            "later",
            sub(b, b.width() - 34., 0., 34., 34.),
            Icon::Plus,
            tr("Advance by 100 ms"),
            false,
        ) {
            self.extra.offset = (self.extra.offset + 100).min(5000);
            self.save()
        }
        if pill(
            ui,
            "offset-reset",
            b.shrink2(vec2(42., 0.)),
            &format!("{:+} ms", self.extra.offset),
            None,
            false,
        ) {
            self.extra.offset = 0;
            self.save()
        }
    }
    /// Keys.
    fn control_settings(&mut self, ui: &mut Ui) {
        self.settings_group(ui, tr("Controls"));
        if self.setting_switch(ui, tr("Media keys"), !self.extra.no_keys) {
            self.extra.no_keys ^= true;
            self.save()
        }
        if !self.extra.no_keys {
            para(
                ui,
                if self.media.is_some() && !self.v.media_error {
                    tr("Media session ready")
                } else {
                    tr("Media session unavailable. Toggle to retry.")
                },
            )
        }
        if cfg!(windows) {
            if self.setting_switch(ui, tr("Shortcuts in other windows"), self.extra.hotkeys) {
                self.extra.hotkeys ^= true;
                self.save()
            }
            if self.extra.hotkeys {
                let taken = self.hotkeys.as_ref().map(|h| h.taken.join(", ")).filter(|keys| !keys.is_empty());
                match taken {
                    Some(keys) => para(ui, &tf("Used by another program: {keys}", &[("keys", &keys)])),
                    None => para(ui, tr("Ctrl+Alt+Shift with Space plays or pauses, with ← and → changes the track, with ↑ and ↓ the volume")),
                }
            }
        }
        if !self.fold(ui, "keyboard", tr("Keyboard shortcuts"), "") {
            return;
        }
        let columns = if ui.available_width() < 560. { 1 } else { 2 };
        let half = ui.available_width() / columns as f32;
        for pair in SHORTCUTS.chunks(columns) {
            let a = row(ui, 26.);
            for (n, (key, what)) in pair.iter().enumerate() {
                let x = n as f32 * half;
                text(ui, sub(a, x, 0., 98., 26.), tr(key), 14., Weight::Medium, WHITE);
                text(ui, sub(a, x + 102., 0., half - 110., 26.), tr(what), 14., Weight::Regular, MUTED);
            }
        }
    }
    /// Songs on this computer.
    fn storage_settings(&mut self, ui: &mut Ui) {
        self.settings_group(ui, tr("Downloads and storage"));
        let labels: Vec<&str> = AudioQuality::ALL.iter().map(|q| tr(q.label())).collect();
        let b = self.setting(ui, tr("Download quality"));
        let mut quality = self.extra.download_quality.index();
        let picked = ui.in_rect("download-quality", b, |ui| {
            ComboBox::new(&mut quality, &labels)
                .width(b.width())
                .show(ui)
        });
        if picked {
            self.extra.download_quality = AudioQuality::from_index(quality);
            self.save();
        }
        para(ui, tr(self.extra.download_quality.detail()));
        let a = self.setting(ui, tr("Download folder"));
        if pill(ui, "download-folder", a, tr("Change…"), Some(Icon::Folder), false) {
            self.pick_download_folder(ui.ctx, None);
        }
        let folder = self.download_dir().display().to_string();
        let a = row(ui, 24.);
        let l = clamp(ui, &folder, 12.5, Weight::Regular, a.width(), 1);
        ui.painter().text(vec2(a.left(), a.center().y - l.size.y * 0.5), &l, MUTED);
        if let Some(exp) = self.v.export.as_ref() {
            let (done, total, current, canceling) =
                (exp.done, exp.total, exp.current.clone(), exp.canceling);
            let label = if canceling {
                tr("Canceling…").to_string()
            } else if total > 0 {
                tf(
                    "Downloading {done} of {total}",
                    &[("done", &done.to_string()), ("total", &total.to_string())],
                )
            } else {
                tr("Downloading…").to_string()
            };
            let a = row(ui, 32.);
            text(ui, sub(a, 0., 0., a.width() - 92., 32.), &label, 13., Weight::Medium, WHITE);
            if outline(ui, "cancel-export", sub(a, a.width() - 84., 0., 84., 30.), tr("Cancel")) {
                self.cancel_export(ui.ctx);
            }
            if !current.is_empty() {
                let a = row(ui, 20.);
                let l = clamp(ui, &current, 12., Weight::Regular, a.width(), 1);
                ui.painter().text(vec2(a.left(), a.center().y - l.size.y * 0.5), &l, MUTED);
            }
            ui.ctx.request_repaint_after(Duration::from_millis(33));
        }
        let a = self.setting(ui, tr("Cache limit after restart"));
        let limits = [128, 256, 512, 1024, 2048];
        let mut i = limits
            .iter()
            .position(|v| *v == self.prefs.audio_cache_limit_mb)
            .unwrap_or(2);
        if ui
            .in_rect("limit", a, |ui| {
                ui.add(Segmented::new(&mut i, &["128", "256", "512", "1G", "2G"]).width(a.width()))
            })
            .changed()
        {
            self.prefs.audio_cache_limit_mb = limits[i];
            self.save()
        }
        ui.horizontal(|ui| {
            let size = (self.v.cache_bytes.unwrap_or(0) / 1048576).to_string();
            if action(
                ui,
                &tf("Clear cache, {size} MB", &[("size", &size)]),
                Icon::Trash,
                false,
            ) {
                self.popup(ui.ctx, Menu::Clear)
            }
        });
    }
    /// The way to the internet.
    fn proxy_settings(&mut self, ui: &mut Ui) {
        self.settings_group(ui, tr("Proxy"));
        let a = self.setting(ui, tr("Proxy type"));
        self.v.proxy.mode(ui, a);
        self.v.proxy.fields(ui);
        self.v.editing |= self.v.proxy.typing;
        if self.v.proxy.ready() && action(ui, tr("Apply and reconnect"), Icon::Check, true) {
            self.v.reconnect = self.v.proxy.apply(ui.ctx)
        }
    }
    /// The version, and where it comes from.
    fn about_settings(&mut self, ui: &mut Ui) {
        self.settings_group(ui, tr("About Stopify"));
        let about = tf(
            "Stopify {version} is an unofficial Spotify client. Stopify is not affiliated with, endorsed by, or sponsored by Spotify AB.",
            &[("version", updater::CURRENT_VERSION)],
        );
        para(ui, &about);
        if self.fold(ui, "legal", tr("Legal notices and licenses"), "") {
            para(ui, tr("Spotify and the Spotify logo are trademarks of Spotify or its licensors. Music, artwork, lyrics and other content belong to their respective rights holders."));
            para(ui, tr("Spotify’s terms apply when you use its service. For information about how Spotify handles your data, see its privacy policy."));
            ui.hyperlink(tr("Spotify Terms of Use"), "https://www.spotify.com/legal/end-user-agreement/");
            ui.hyperlink(tr("Spotify Privacy Policy"), "https://www.spotify.com/legal/privacy-policy/");
            para(ui, tr("Stopify’s source code is available under the MIT License and comes without warranty. Some bundled resources have separate terms."));
            ui.hyperlink(tr("PlayPlay resource credits"), "https://github.com/Angelydapeely56/Stopify/blob/main/crates/stopify-core/src/playplay/data/NOTICE.md");
            ui.hyperlink(tr("Lyrics dictionary licenses"), "https://github.com/Angelydapeely56/Stopify/blob/main/crates/stopify-core/src/readings/data/NOTICE.md");
            if self.fold(ui, "mit-license", tr("View MIT license"), "") {
                for paragraph in include_str!("../../../LICENSE").replace("\r\n", "\n").trim().split("\n\n") {
                    para(ui, paragraph);
                }
            }
        }
        let u = row(ui, 42.);
        text(ui, sub(u, 0., 0., u.width() - 200., 42.), &debug_info::build(), 14., Weight::Medium, MUTED);
        if pill(ui, "copy-debug-info", sub(u, u.width() - 176., 2., 176., 38.), tr("Copy debug info"), Some(Icon::Copy), false) {
            self.v.copy_debug_info = true
        }
        para(ui, tr("For bug reports: this build, your system and how playback does. No account, file or song names."));
        para(ui, tr("PlayPlay resources by SpotiRip-Lossless, CC BY-NC-SA 4.0."));
        ui.hyperlink(
            tr("View PlayPlay license"),
            "https://creativecommons.org/licenses/by-nc-sa/4.0/",
        );
        #[cfg(windows)]
        crate::setup::portable_action(ui, &mut self.setup_child);
        self.settings_group(ui, tr("Updates"));
        let checking = self.updater.checking();
        let a = row(ui, 36.);
        let offset = if checking && !self.extra.reduce {
            sized_spinner(ui, a.min + vec2(10., 18.), 0.9, 8.);
            26.
        } else { 0. };
        text(ui, sub(a, offset, 0., a.width() - offset, 36.), &self.updater.summary(), 14., Weight::Medium, MUTED);
        let b = row(ui, 40.);
        self.v.settings_find.mark(ui, b, tr("Check for updates"));
        if ui.add_enabled(!checking, |ui| {
            pill(ui, "check-update", sub(b, 0., 0., b.width().min(214.), 40.), tr("Check for updates"), Some(Icon::Download), false)
        }) {
            self.updater.check_now();
            ui.ctx.request_repaint();
        }
    }
    fn crossfade_length(&mut self, ui: &mut Ui) {
        let b = self.setting(ui, tr("Crossfade length"));
        let mut secs = self.extra.crossfade_secs() as f32;
        let track = sub(b, 0., 1., b.width() - 48., 32.);
        let r = ui.in_rect("crossfade", track, |ui| {
            ui.add(Slider::new(&mut secs, 1.0..=MAX_CROSSFADE as f32).step(1.).width(track.width()).scale(0.72).tint(accent_color()))
        });
        ui.ctx.access_label(r.id, tr("Crossfade length"));
        right(ui, sub(b, b.width() - 46., 0., 46., 34.), &tf("{n} s", &[("n", &format!("{secs:.0}"))]), 14., Weight::Semibold, WHITE);
        if r.changed() {
            self.extra.crossfade_length = secs.round() as u8;
            self.extra.apply_sound(&self.player);
            self.save()
        }
    }
    fn zoom_level(&mut self, ui: &mut Ui) {
        let now = self.extra.percent();
        let w = ui.available_width();
        let a = row(ui, 98.);
        ui.painter().fill(a, 13., Color::white(0.044));
        self.v.settings_find.mark(ui, a, tr("Zoom level"));
        text(ui, sub(a, 15., 12., w - 158., 28.), tr("Zoom level"), 15., Weight::Medium, WHITE);
        let b = sub(a, 14., 48., w - 28., 34.);
        let mut pct: f32 = ui.ctx.get(ui.make_id("zoom-preview"));
        if pct == 0. { pct = now as f32; }
        let r = ui.in_rect("zoom-slider", b, |ui| {
            ui.add(Slider::new(&mut pct, MIN_ZOOM as f32..=MAX_ZOOM as f32)
                .step(5.).width(b.width()).scale(0.72).tint(accent_color()))
        });
        ui.ctx.access_label(r.id, tr("Zoom level"));
        center(ui, sub(a, w - 152., 12., 58., 28.), &format!("{pct:.0}%"), 15., Weight::Bold, accent_color());
        // Resizing the slider under the pointer makes it impossible to drag to either end.
        ui.ctx.set(ui.make_id("zoom-preview"), if r.held { pct } else { 0. });
        if !r.held && (r.released || r.changed()) {
            self.set_zoom(ui.ctx, pct.round() as u16);
        }
        if ui.add_enabled(now != 100, |ui| pill(ui, "zoom-reset", sub(a, w - 92., 9., 78., 34.), tr("Reset"), None, false)) {
            self.set_zoom(ui.ctx, 100);
        }
        ui.ctx.access_label(ui.make_id("zoom-reset"), tr("Reset zoom level"));
        para(ui, tr("50%–300% · Ctrl + plus, minus or scroll to zoom. Ctrl + 0 resets to 100%. A small window limits how far it goes."));
    }
    #[cfg(windows)]
    fn startup_setting(&mut self, ui: &mut Ui) {
        use crate::autostart::Mode;
        let modes = [Mode::Off, Mode::Normal, Mode::Minimized];
        let labels = [tr("No"), tr("Yes"), tr("Minimized")];
        let b = self.setting_with(ui, tr("Launch Stopify on Windows startup"), 158.);
        // Refresh external changes without querying the registry every frame.
        let current = match self.startup {
            Some((at, mode)) if at.elapsed() < Duration::from_secs(1) => mode,
            _ => {
                let mode = Mode::current().unwrap_or_default();
                self.startup = Some((Instant::now(), mode));
                mode
            }
        };
        let mut selected = current as usize;
        let picked = ui.in_rect("windows-startup", b, |ui| {
            ComboBox::new(&mut selected, &labels)
                .width(b.width())
                .show(ui)
        });
        let next = modes.get(selected).copied().unwrap_or(current);
        if picked && next != current {
            if next.apply().is_err() {
                ui.ctx.toast(
                    Some(Icon::Warning),
                    tr("Couldn’t change Windows startup settings."),
                );
            }
            self.startup = None;
        }
    }
}
