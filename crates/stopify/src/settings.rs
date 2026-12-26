//! The settings page, organized into scannable category tabs and bordered cards.
use super::*;
use std::cell::Cell;
use menus::Menu;

const SHORTCUTS: [(&str, &str); 18] = [
    ("Space", "Play or pause"),
    ("Ctrl ← →", "Previous or next"),
    ("Shift ← →", "5 seconds back or ahead"),
    ("Ctrl S", "Shuffle"),
    ("Ctrl R", "Repeat"),
    ("Ctrl ↑ ↓", "Volume"),
    ("M", "Mute"),
    ("Ctrl K", "Search"),
    ("Ctrl J", "Jump to current song"),
    ("Ctrl H", "Listening history"),
    ("Ctrl Z", "Undo removal or playback change"),
    ("Alt ← →", "Back or forward"),
    ("L", "Lyrics"),
    ("Q", "Queue"),
    ("F11", "Full screen"),
    ("Esc", "Close"),
    ("Ctrl + −", "Zoom"),
    ("Ctrl 0", "Default size"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsTab {
    #[default]
    General,
    Audio,
    Appearance,
    Performance,
    Controls,
    System,
    All,
}

impl SettingsTab {
    pub const ALL: [Self; 7] = [
        Self::General,
        Self::Audio,
        Self::Appearance,
        Self::Performance,
        Self::Controls,
        Self::System,
        Self::All,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Audio => "Audio",
            Self::Appearance => "Appearance",
            Self::Performance => "Performance",
            Self::Controls => "Controls",
            Self::System => "System",
            Self::All => "All",
        }
    }
}

/// Compact muted explanatory hint indented beneath its parent setting row.
pub(crate) fn setting_hint(ui: &mut Ui, s: &str) {
    if s.is_empty() {
        return;
    }
    ui.space(-2.);
    let w = (ui.available_width() - 12.).max(60.);
    let l = ui.layout_text(s, &TextStyle::new(12.5).wrap(w));
    let a = row(ui, l.size.y);
    ui.painter().text(vec2(a.left() + 12., a.top()), &l, faint_color());
    ui.space(4.);
}

/// Index the actual translated labels as the page lays them out. Jump once per
/// edit or Enter, leaving wheel scrolling free between searches.
#[derive(Default)]
pub struct Find {
    pub query: String,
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
    pub fn settings_group_with(&self, ui: &mut Ui, label: &str, subtitle: &str) {
        ui.space(12.);
        let has_sub = !subtitle.is_empty();
        let a = row(ui, if has_sub { 44. } else { 28. });
        self.v.settings_find.mark(ui, a, label);
        let bar_y = a.top() + if has_sub { 5. } else { 5.5 };
        ui.painter().fill(rect(a.left(), bar_y, 3.5, 17.), Corner::Capsule, accent_color());
        text(ui, sub(a, 12., 0., (a.width() - 12.).max(40.), 26.), label, 18., Weight::Bold, WHITE);
        if has_sub {
            text(ui, sub(a, 12., 24., (a.width() - 12.).max(40.), 20.), subtitle, 12.5, Weight::Regular, faint_color());
        }
    }

    /// Renders a section header and wraps its controls inside a crisp bordered card.
    pub fn settings_card(
        &mut self,
        ui: &mut Ui,
        id: &'static str,
        label: &str,
        subtitle: &str,
        body: impl FnOnce(&mut Self, &mut Ui),
    ) {
        self.settings_group_with(ui, label, subtitle);
        ui.space(4.);
        let box_id = ui.make_id(("settings-card", id));
        let start = ui.next_pos();
        let w = ui.available_width();
        let prev_h: f32 = ui.ctx.get(box_id);
        if prev_h > 0. {
            let r = rect(start.x, start.y, w, prev_h);
            let mut p = ui.painter();
            p.fill(r, 16., Color::white(0.028));
            p.stroke(r, 16., 1., Color::white(0.09));
        }
        ui.padded(vec2(14., 12.), |ui| {
            let old = ui.spacing;
            ui.spacing = 8.;
            body(self, ui);
            ui.spacing = old;
        });
        let used_h = (ui.cursor.y - start.y).max(0.);
        if (used_h - prev_h).abs() > 0.5 {
            ui.ctx.set(box_id, used_h);
            ui.ctx.request_repaint();
        }
        ui.space(6.);
    }

    /// Indents the expanded body of a [`fold`] with a vertical accent guide bar.
    pub fn fold_body(&mut self, ui: &mut Ui, body: impl FnOnce(&mut Self, &mut Ui)) {
        let start = ui.next_pos();
        let mut h = 0.;
        ui.padded(vec2(16., 6.), |ui| {
            let old = ui.spacing;
            ui.spacing = 8.;
            body(self, ui);
            ui.spacing = old;
            h = ui.used().height();
        });
        if h > 0. {
            ui.painter().fill(
                rect(start.x + 5., start.y + 4., 2.5, (h + 4.).max(8.)),
                Corner::Capsule,
                accent_color().fade(0.45),
            );
        }
    }

    fn settings_tabs(&mut self, ui: &mut Ui) {
        ui.space(12.);
        let full = ui.available_width();
        let gap = 8.;
        let mut lines: Vec<Vec<(SettingsTab, f32)>> = Vec::new();
        let mut line = Vec::new();
        let mut used = 0.;
        for tab in SettingsTab::ALL {
            let w = ui.ctx.measure(tr(tab.label()), 13., Weight::Semibold).x + 26.;
            if !line.is_empty() && used + w > full {
                lines.push(std::mem::take(&mut line));
                used = 0.;
            }
            used += w + gap;
            line.push((tab, w));
        }
        if !line.is_empty() {
            lines.push(line);
        }
        for line in lines {
            let r = row(ui, 34.);
            let mut x = r.left();
            for (tab, w) in line {
                let b = rect(x, r.top() + 1., w, 32.);
                if chip(ui, ("settings-tab", tab as usize), b, tr(tab.label()), 13., self.v.settings_tab == tab) {
                    self.v.settings_tab = tab;
                    ui.ctx.request_repaint();
                }
                x += w + gap;
            }
        }
        ui.space(8.);
        let sep = row(ui, 1.);
        ui.painter().fill(sep, 0., Color::white(0.08));
    }

    pub fn settings(&mut self, ui: &mut Ui) {
        self.v.settings_find.count.set(0);
        self.v.settings_find.target.set(None);
        page_title(ui, tr("Settings"));
        self.account_settings(ui);
        self.settings_tabs(ui);
        let searching = !self.v.settings_find.query.is_empty();
        if searching {
            ui.space(6.);
            setting_hint(ui, tr("Showing all categories while searching."));
        }
        let tab = if searching { SettingsTab::All } else { self.v.settings_tab };
        let show = |target: SettingsTab| tab == SettingsTab::All || tab == target;
        if show(SettingsTab::General) {
            self.general_settings(ui);
            self.connect_settings(ui);
            self.listening_settings(ui);
            self.home_settings(ui);
        }
        if show(SettingsTab::Audio) {
            self.sound_settings(ui);
            self.playback_settings(ui);
            self.everyday_settings(ui);
            self.lyrics_settings(ui);
        }
        if show(SettingsTab::Appearance) {
            self.appearance_settings(ui);
            self.schedule_settings(ui);
        }
        if show(SettingsTab::Performance) {
            self.performance_settings(ui);
        }
        if show(SettingsTab::Controls) {
            self.control_settings(ui);
        }
        if show(SettingsTab::System) {
            self.storage_settings(ui);
            self.extension_settings(ui);
            self.proxy_settings(ui);
            self.about_settings(ui);
        }
        ui.space(16.);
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
        if open {
            let mut p = ui.painter();
            p.fill(a, 12., Color::white(0.03 + 0.04 * h));
            p.stroke(a, 12., 1., accent_color().fade(0.35));
        } else if h > 0.01 {
            ui.painter().fill(a, 12., Color::white(0.05 * h));
        }
        right(ui, sub(b, 0., 0., b.width() - 30., 34.), state, 13.5, Weight::Medium, if open { accent_color().lerp(WHITE, 0.45) } else { MUTED });
        ui.painter().icon(
            vec2(b.right() - 9., b.center().y),
            17.,
            if open { Icon::ChevronUp } else { Icon::ChevronDown },
            if open { accent_color() } else { text_color() },
        );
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
        self.settings_card(
            ui,
            "general",
            tr("General"),
            tr("Language, startup, and window behavior"),
            |this, ui| {
                let b = this.setting(ui, tr("Language"));
                let current = this.extra.language.unwrap_or_else(i18n::current);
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
                        this.extra.language = Some(next);
                        i18n::set(next);
                        ui.ctx.text.set_locale(next.code());
                        this.v.lang_at = ui.ctx.time.max(0.001);
                        this.save();
                        crate::tray::refresh_language();
                        // Spotify's own titles are in the old language.
                        this.pages.retain(|r, _| matches!(r, Route::Profile | Route::Library(_)));
                        this.loading.clear();
                        this.errors.clear();
                        this.reload(Route::library());
                        ui.ctx.request_repaint();
                    }
                }
                #[cfg(windows)]
                this.startup_setting(ui);
                let minimize = this.extra.close_behavior == CloseBehavior::MinimizeToTray;
                if this.setting_switch(ui, tr("Close button should minimize the Stopify window"), minimize) {
                    this.extra.close_behavior = if minimize { CloseBehavior::Quit } else { CloseBehavior::MinimizeToTray };
                    this.save();
                }
                setting_hint(
                    ui,
                    match (tray::enabled(), minimize) {
                        (false, _) => tr("This desktop has no tray, so closing the window quits Stopify."),
                        (true, true) => tr("Stopify keeps playing and waits in the tray."),
                        (true, false) => tr("Closing the window quits Stopify."),
                    },
                );
            },
        );
    }

    /// How good and how loud songs are.
    fn sound_settings(&mut self, ui: &mut Ui) {
        self.settings_card(
            ui,
            "sound",
            tr("Sound"),
            tr("Streaming quality, loudness, and equalizer"),
            |this, ui| {
                let labels: Vec<&str> = AudioQuality::ALL.iter().map(|q| tr(q.label())).collect();
                let b = this.setting(ui, tr("Streaming quality"));
                let mut quality = this.extra.audio_quality.index();
                let picked = ui.in_rect("streaming-quality", b, |ui| {
                    ComboBox::new(&mut quality, &labels)
                        .width(b.width())
                        .show(ui)
                });
                if picked {
                    this.extra.audio_quality = AudioQuality::from_index(quality);
                    stopify_core::spclient::set_audio_quality(this.extra.audio_quality);
                    this.save();
                }
                setting_hint(ui, tr(this.extra.audio_quality.detail()));
                let format = &this.audio.format_label;
                let badge = playback::stream_badge(format).filter(|_| this.audio.now_playing.is_some());
                let display_format = playback::localized_format(format);
                if let Some(badge) = badge {
                    let a = row(ui, 26.);
                    let line = tf("Currently playing: {format}", &[("format", &display_format)]);
                    let text_w = ui.ctx.measure(&line, 12.5, Weight::Regular).x;
                    text(
                        ui,
                        rect(a.left() + 12., a.top(), (text_w + 2.).min((a.width() - 12.).max(40.)), a.height()),
                        &line,
                        12.5,
                        Weight::Regular,
                        faint_color(),
                    );
                    let badge_w = ui.ctx.measure(badge, 11., Weight::Semibold).x + 20.;
                    let bx = (a.left() + 12. + text_w + 10.).min((a.right() - badge_w).max(a.left() + 12.));
                    let b = rect(bx, a.center().y - 10., badge_w, 20.);
                    ui.painter().fill(b, Corner::Capsule, Color::hex(0x3b82f6));
                    center(ui, b, badge, 11., Weight::Semibold, WHITE);
                } else {
                    setting_hint(
                        ui,
                        tr("Auto picks the best quality available. Lossless prefers FLAC and falls back to 320 kbps; requires Spotify Premium."),
                    );
                }
                if this.setting_switch(ui, tr("Normalize volume"), !this.extra.no_normalize) {
                    this.extra.no_normalize ^= true;
                    this.extra.apply_sound(&this.player);
                    this.save()
                }
                setting_hint(ui, tr("Sets the same volume level for all songs and podcasts."));
                if !this.extra.no_normalize {
                    let b = this.setting(ui, tr("Volume level"));
                    let labels = VolumeLevel::ALL.map(|(_, label)| tr(label));
                    let mut level = VolumeLevel::ALL.iter().position(|(l, _)| *l == this.extra.volume_level).unwrap_or(1);
                    if ui.in_rect("volume-level", b, |ui| ui.add(Segmented::new(&mut level, &labels).width(b.width()))).changed() {
                        this.extra.volume_level = VolumeLevel::ALL[level].0;
                        this.extra.apply_sound(&this.player);
                        this.save()
                    }
                    setting_hint(
                        ui,
                        match this.extra.volume_level {
                            VolumeLevel::Loud => tr("For noisy places. The loudest moments are limited, which may cost some audio quality."),
                            VolumeLevel::Normal => tr("For most places. No effect on audio quality."),
                            VolumeLevel::Quiet => tr("For quiet places. No effect on audio quality."),
                        },
                    );
                }
                if this.fold(ui, "equalizer", tr("Equalizer"), if this.extra.eq_enabled { tr("On") } else { tr("Off") }) {
                    this.fold_body(ui, |this, ui| this.equalizer(ui));
                }
            },
        );
    }

    /// How songs follow each other.
    fn playback_settings(&mut self, ui: &mut Ui) {
        self.settings_card(
            ui,
            "playback",
            tr("Playback"),
            tr("Transitions and track advancement"),
            |this, ui| {
                if this.setting_switch(ui, tr("Crossfade songs"), this.extra.crossfade) {
                    this.extra.crossfade ^= true;
                    this.extra.apply_sound(&this.player);
                    this.save()
                }
                if this.extra.crossfade {
                    this.crossfade_length(ui)
                }
                setting_hint(ui, tr("The end of a song fades into the start of the next one."));
                if this.setting_switch(ui, tr("Gapless playback"), !this.extra.no_gapless) {
                    this.extra.no_gapless ^= true;
                    this.extra.apply_sound(&this.player);
                    this.save()
                }
                setting_hint(ui, tr("Songs follow each other without a pause."));
                let enabled = ui.enabled;
                if this.audio.context_uri == stopify_core::dj::URI {
                    setting_hint(ui, tr("DJ controls the order of this set. Your playback settings return when you play something else."));
                    ui.enabled = false;
                }
                if this.setting_switch(ui, tr("Auto-advance"), this.audio.auto_advance) {
                    this.player.set_auto_advance(!this.audio.auto_advance)
                }
                ui.enabled = enabled;
            },
        );
    }

    /// The phone as a remote control, and the listening history.
    fn connect_settings(&mut self, ui: &mut Ui) {
        self.settings_card(
            ui,
            "connect",
            tr("Phone and history"),
            tr("Spotify Connect and listening history"),
            |this, ui| {
                if this.setting_switch(ui, tr("Spotify Connect"), !this.extra.no_connect) {
                    this.extra.no_connect ^= true;
                    this.connect.enable(!this.extra.no_connect);
                    this.save();
                }
                if !this.extra.no_connect {
                    setting_hint(ui, tr(&this.connect.status()));
                    setting_hint(
                        ui,
                        tr("Open Spotify on your phone, tap the devices button and choose this computer to control Stopify from anywhere."),
                    );
                }
                this.history_setting(ui)
            },
        );
    }

    fn history_setting(&mut self, ui: &mut Ui) {
        if self.setting_switch(ui, tr("Add what I play to my Spotify history"), !self.extra.no_history) {
            self.extra.no_history ^= true;
            self.history_log.enable(!self.extra.no_history);
            self.save()
        }
        setting_hint(ui, tr("Songs you listen to for at least 30 seconds count for your history, recommendations and Wrapped. Without internet they are sent later."));
    }

    /// What the app looks like.
    fn appearance_settings(&mut self, ui: &mut Ui) {
        self.settings_card(
            ui,
            "appearance",
            tr("Appearance"),
            tr("Layout, theme, zoom, and track list columns"),
            |this, ui| {
                let a = row(ui, skin::cards_height(ui.available_width()));
                if let Some(skin) = skin::cards(ui, a, this.extra.skin.or(Some(Skin::Glass))) {
                    this.set_skin(ui.ctx, skin)
                }
                ui.space(4.);
                let a = row(ui, 34.);
                this.v.settings_find.mark(ui, a, tr("Theme"));
                text(ui, a, tr("Theme"), 15., Weight::Semibold, WHITE);
                right(ui, a, &this.theme_name(), 14., Weight::Medium, MUTED);
                this.theme_settings(ui);
                ui.space(4.);
                this.zoom_level(ui);
                // The bar of the other version always reaches over the whole window.
                if !css::spotify() && this.setting_switch(ui, tr("Player bar across the whole window"), this.extra.wide_bar) {
                    this.extra.wide_bar ^= true;
                    this.save()
                }
                if this.setting_switch(ui, tr("Library as covers only"), this.extra.compact) {
                    let next = !this.extra.compact;
                    this.fold_library(next)
                }
                if this.setting_switch(ui, tr("Auto-hide sidebar (show on hover)"), this.extra.auto_hide_sidebar) {
                    this.extra.auto_hide_sidebar ^= true;
                    this.v.sidebar_hover_open = false;
                    this.v.sidebar_leave_at = None;
                    this.save();
                }
                if this.extra.auto_hide_sidebar {
                    setting_hint(ui, tr("Hides the left sidebar until you move the pointer to the left edge of the window."));
                }
                let cols = this.extra.track_columns;
                let visible = cols.visible_count();
                let col_state = if visible == 4 { tr("All").to_string() } else { format!("{visible}/4") };
                if this.fold(ui, "track-columns", tr("Track list columns"), &col_state) {
                    this.fold_body(ui, |this, ui| {
                        if this.setting_switch(ui, tr("Album"), !this.extra.track_columns.hide_album) {
                            this.extra.track_columns.hide_album ^= true;
                            this.save();
                        }
                        if this.setting_switch(ui, tr("Date added"), !this.extra.track_columns.hide_added) {
                            this.extra.track_columns.hide_added ^= true;
                            this.save();
                        }
                        if this.setting_switch(ui, tr("Plays"), !this.extra.track_columns.hide_plays) {
                            this.extra.track_columns.hide_plays ^= true;
                            this.save();
                        }
                        if this.setting_switch(ui, tr("Time"), !this.extra.track_columns.hide_time) {
                            this.extra.track_columns.hide_time ^= true;
                            this.save();
                        }
                        setting_hint(ui, tr("Title and artist are always shown. Optional columns hide automatically when the window is narrow."));
                    });
                }
                if this.setting_switch(ui, tr("Canvas in Now Playing"), this.extra.canvas) {
                    this.extra.canvas ^= true;
                    this.save()
                }
                if this.setting_switch(ui, tr("Custom CSS (hot-reload)"), this.extra.custom_css) {
                    this.extra.custom_css ^= true;
                    this.save();
                }
                if this.extra.custom_css {
                    let css_path = css::default_css_path();
                    setting_hint(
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
            },
        );
    }

    /// What costs speed, traffic and battery.
    fn performance_settings(&mut self, ui: &mut Ui) {
        self.settings_card(
            ui,
            "performance",
            tr("Performance"),
            tr("Graphics effects, artwork resolution, and frame rate"),
            |this, ui| {
                let b = this.setting(ui, tr("Graphics quality"));
                let presets = [Graphics::Maximum, Graphics::Medium, Graphics::Off];
                let mut selected = this.extra.graphics as usize;
                let labels = [tr("Maximum"), tr("Medium"), tr("Off")];
                if ui.in_rect("glass-quality", b, |ui| {
                    ui.add(Segmented::new(&mut selected, &labels).width(b.width()))
                }).changed() {
                    this.extra.graphics = presets[selected];
                    this.save();
                    ui.ctx.request_repaint();
                }
                setting_hint(
                    ui,
                    match this.extra.graphics {
                        Graphics::Off => tr("Solid panels and reduced motion. No glass effects."),
                        _ if css::spotify() => tr("Switch to Liquid Glass to see reflections. The Spotify layout stays flat."),
                        _ if this.extra.eco => tr("Energy saver overrides glass quality while it is on."),
                        Graphics::Maximum => tr("Full reflections, refraction and soft glass shadows."),
                        Graphics::Medium => tr("Lighter reflections and blur without glass shadows."),
                    },
                );
                if !css::spotify() && this.extra.graphics != Graphics::Off && this.setting_switch(ui, tr("Blurred artwork"), !this.extra.plain) {
                    this.extra.plain ^= true;
                    this.save()
                }
                let b = this.setting(ui, tr("Artwork quality"));
                let mut quality = this.extra.artwork as usize;
                let labels = ArtworkQuality::ALL.map(|q| tr(q.label()));
                if ui.in_rect("artwork-quality", b, |ui| ui.add(Segmented::new(&mut quality, &labels).width(b.width()))).changed() {
                    this.set_artwork(ui.ctx, ArtworkQuality::ALL[quality])
                }
                setting_hint(
                    ui,
                    match this.extra.artwork {
                        ArtworkQuality::Low => tr("Loads the smallest covers. Saves traffic and memory, but looks soft."),
                        ArtworkQuality::Default => tr("Loads covers as large as they are shown."),
                        ArtworkQuality::Highest => tr("Loads the original of large covers, up to 700 KB each."),
                    },
                );
                let b = this.setting(ui, tr("Frame rate limit"));
                let mut limit = match this.extra.fps_limit {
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
                    this.extra.fps_limit = match limit {
                        0 => FpsLimit::Fps60,
                        1 => FpsLimit::Fps90,
                        _ => FpsLimit::Adaptive,
                    };
                    this.save();
                }
                setting_hint(ui, tr("Adaptive follows the display refresh rate."));
                if this.setting_switch(ui, tr("Energy saver, 30 fps"), this.extra.eco) {
                    this.extra.eco ^= true;
                    this.save()
                }
                if this.setting_switch(ui, tr("Reduce motion"), this.extra.reduce) {
                    this.extra.reduce ^= true;
                    this.save()
                }
            },
        );
    }

    /// How lyrics are shown.
    fn lyrics_settings(&mut self, ui: &mut Ui) {
        self.settings_card(
            ui,
            "lyrics",
            tr("Lyrics"),
            tr("Size, highlighting, script options, and sync offset"),
            |this, ui| {
                let b = this.setting(ui, tr("Text size"));
                let lyric_sizes = [tr("Small"), tr("Normal"), tr("Large")];
                if ui
                    .in_rect("text-size", b, |ui| {
                        ui.add(
                            Segmented::new(&mut this.extra.lyric_size, &lyric_sizes)
                                .width(b.width()),
                        )
                    })
                    .changed()
                {
                    this.save();
                    ui.ctx.request_repaint();
                }
                setting_hint(ui, tr("Applies to lyrics in the side panel, full-screen player, and mini player. Use Zoom level under Appearance to resize the app."));
                let b = this.setting(ui, tr("Highlight"));
                let mut mode = this.extra.lyric_mode as usize;
                let modes = LyricMode::ALL.map(|(_, label)| tr(label));
                if ui.in_rect("lyric-mode", b, |ui| ui.add(Segmented::new(&mut mode, &modes).width(b.width()))).changed() {
                    this.extra.lyric_mode = LyricMode::ALL[mode].0;
                    this.save()
                }
                if this.setting_switch(ui, tr("Furigana above kanji"), !this.extra.no_furigana) {
                    this.extra.no_furigana ^= true;
                    this.save()
                }
                if this.setting_switch(ui, tr("Japanese, Korean and Chinese in Latin letters"), this.extra.lyric_latin) {
                    this.extra.lyric_latin ^= true;
                    this.save()
                }
                let b = this.setting(ui, tr("Timing adjustment"));
                if icon(
                    ui,
                    "earlier",
                    sub(b, 0., 0., 34., 34.),
                    Icon::Minus,
                    tr("Delay by 100 ms"),
                    false,
                ) {
                    this.extra.offset = (this.extra.offset - 100).max(-5000);
                    this.save()
                }
                if icon(
                    ui,
                    "later",
                    sub(b, b.width() - 34., 0., 34., 34.),
                    Icon::Plus,
                    tr("Advance by 100 ms"),
                    false,
                ) {
                    this.extra.offset = (this.extra.offset + 100).min(5000);
                    this.save()
                }
                if pill(
                    ui,
                    "offset-reset",
                    b.shrink2(vec2(42., 0.)),
                    &format!("{:+} ms", this.extra.offset),
                    None,
                    false,
                ) {
                    this.extra.offset = 0;
                    this.save()
                }
            },
        );
    }

    /// Keys.
    fn control_settings(&mut self, ui: &mut Ui) {
        self.settings_card(
            ui,
            "controls",
            tr("Controls"),
            tr("Media keys, global hotkeys, and keyboard shortcuts"),
            |this, ui| {
                if this.setting_switch(ui, tr("Media keys"), !this.extra.no_keys) {
                    this.extra.no_keys ^= true;
                    this.save()
                }
                if !this.extra.no_keys {
                    setting_hint(
                        ui,
                        if this.media.is_some() && !this.v.media_error {
                            tr("Media session ready")
                        } else {
                            tr("Media session unavailable. Toggle to retry.")
                        },
                    )
                }
                if cfg!(windows) {
                    if this.setting_switch(ui, tr("Shortcuts in other windows"), this.extra.hotkeys) {
                        this.extra.hotkeys ^= true;
                        this.save()
                    }
                    if this.extra.hotkeys {
                        let taken = this.hotkeys.as_ref().map(|h| h.taken.join(", ")).filter(|keys| !keys.is_empty());
                        match taken {
                            Some(keys) => setting_hint(ui, &tf("Used by another program: {keys}", &[("keys", &keys)])),
                            None => setting_hint(ui, tr("Ctrl+Alt+Shift with Space plays or pauses, with ← and → changes the track, with ↑ and ↓ the volume")),
                        }
                    }
                }
                if this.fold(ui, "keyboard", tr("Keyboard shortcuts"), "") {
                    this.fold_body(ui, |_this, ui| {
                        let columns = if ui.available_width() < 540. { 1 } else { 2 };
                        let half = ui.available_width() / columns as f32;
                        for pair in SHORTCUTS.chunks(columns) {
                            let a = row(ui, 26.);
                            for (n, (key, what)) in pair.iter().enumerate() {
                                let x = n as f32 * half;
                                text(ui, sub(a, x, 0., 98., 26.), tr(key), 13.5, Weight::Medium, WHITE);
                                text(ui, sub(a, x + 102., 0., (half - 110.).max(40.), 26.), tr(what), 13.5, Weight::Regular, MUTED);
                            }
                        }
                    });
                }
            },
        );
    }

    /// Songs on this computer.
    fn storage_settings(&mut self, ui: &mut Ui) {
        self.settings_card(
            ui,
            "storage",
            tr("Downloads and storage"),
            tr("Download quality, folder location, and cache size"),
            |this, ui| {
                let labels: Vec<&str> = AudioQuality::ALL.iter().map(|q| tr(q.label())).collect();
                let b = this.setting(ui, tr("Download quality"));
                let mut quality = this.extra.download_quality.index();
                let picked = ui.in_rect("download-quality", b, |ui| {
                    ComboBox::new(&mut quality, &labels)
                        .width(b.width())
                        .show(ui)
                });
                if picked {
                    this.extra.download_quality = AudioQuality::from_index(quality);
                    this.save();
                }
                setting_hint(ui, tr(this.extra.download_quality.detail()));
                let a = this.setting(ui, tr("Download folder"));
                if pill(ui, "download-folder", a, tr("Change…"), Some(Icon::Folder), false) {
                    this.pick_download_folder(ui.ctx, None);
                }
                let folder = this.download_dir().display().to_string();
                let a = row(ui, 22.);
                let l = clamp(ui, &folder, 12.5, Weight::Regular, (a.width() - 12.).max(40.), 1);
                ui.painter().text(vec2(a.left() + 12., a.center().y - l.size.y * 0.5), &l, faint_color());
                if let Some(exp) = this.v.export.as_ref() {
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
                        this.cancel_export(ui.ctx);
                    }
                    if !current.is_empty() {
                        let a = row(ui, 20.);
                        let l = clamp(ui, &current, 12., Weight::Regular, a.width(), 1);
                        ui.painter().text(vec2(a.left(), a.center().y - l.size.y * 0.5), &l, MUTED);
                    }
                    ui.ctx.request_repaint_after(Duration::from_millis(33));
                }
                let a = this.setting(ui, tr("Cache limit after restart"));
                let limits = [128, 256, 512, 1024, 2048];
                let mut i = limits
                    .iter()
                    .position(|v| *v == this.prefs.audio_cache_limit_mb)
                    .unwrap_or(2);
                if ui
                    .in_rect("limit", a, |ui| {
                        ui.add(Segmented::new(&mut i, &["128", "256", "512", "1G", "2G"]).width(a.width()))
                    })
                    .changed()
                {
                    this.prefs.audio_cache_limit_mb = limits[i];
                    this.save()
                }
                ui.horizontal(|ui| {
                    let size = (this.v.cache_bytes.unwrap_or(0) / 1048576).to_string();
                    if action(
                        ui,
                        &tf("Clear cache, {size} MB", &[("size", &size)]),
                        Icon::Trash,
                        false,
                    ) {
                        this.popup(ui.ctx, Menu::Clear)
                    }
                });
            },
        );
    }

    /// The way to the internet.
    fn proxy_settings(&mut self, ui: &mut Ui) {
        self.settings_card(
            ui,
            "proxy",
            tr("Proxy"),
            tr("Optional network proxy settings"),
            |this, ui| {
                let a = this.setting(ui, tr("Proxy type"));
                this.v.proxy.mode(ui, a);
                this.v.proxy.fields(ui);
                this.v.editing |= this.v.proxy.typing;
                if this.v.proxy.ready() && action(ui, tr("Apply and reconnect"), Icon::Check, true) {
                    this.v.reconnect = this.v.proxy.apply(ui.ctx)
                }
            },
        );
    }

    /// The version, and where it comes from.
    fn about_settings(&mut self, ui: &mut Ui) {
        self.settings_card(
            ui,
            "about",
            tr("About Stopify"),
            tr("Version, licenses, and diagnostics"),
            |this, ui| {
                let about = tf(
                    "Stopify {version} is an unofficial Spotify client. Stopify is not affiliated with, endorsed by, or sponsored by Spotify AB.",
                    &[("version", updater::CURRENT_VERSION)],
                );
                setting_hint(ui, &about);
                if this.fold(ui, "legal", tr("Legal notices and licenses"), "") {
                    this.fold_body(ui, |this, ui| {
                        para(ui, tr("Spotify and the Spotify logo are trademarks of Spotify or its licensors. Music, artwork, lyrics and other content belong to their respective rights holders."));
                        para(ui, tr("Spotify’s terms apply when you use its service. For information about how Spotify handles your data, see its privacy policy."));
                        ui.hyperlink(tr("Spotify Terms of Use"), "https://www.spotify.com/legal/end-user-agreement/");
                        ui.hyperlink(tr("Spotify Privacy Policy"), "https://www.spotify.com/legal/privacy-policy/");
                        para(ui, tr("Stopify’s source code is available under the MIT License and comes without warranty. Some bundled resources have separate terms."));
                        ui.hyperlink(tr("PlayPlay resource credits"), "https://github.com/Angelydapeely56/Stopify/blob/main/crates/stopify-core/src/playplay/data/NOTICE.md");
                        ui.hyperlink(tr("Lyrics dictionary licenses"), "https://github.com/Angelydapeely56/Stopify/blob/main/crates/stopify-core/src/readings/data/NOTICE.md");
                        if this.fold(ui, "mit-license", tr("View MIT license"), "") {
                            this.fold_body(ui, |_this, ui| {
                                for paragraph in include_str!("../../../LICENSE").replace("\r\n", "\n").trim().split("\n\n") {
                                    para(ui, paragraph);
                                }
                            });
                        }
                    });
                }
                let u = row(ui, 42.);
                let whats_new_w = button_width(ui, tr("What’s new"), 14., 40., 126.);
                let debug_w = 176.;
                text(ui, sub(u, 0., 0., (u.width() - debug_w - whats_new_w - 24.).max(40.), 42.), &debug_info::build(), 14., Weight::Medium, MUTED);
                if pill(ui, "whats-new-btn", sub(u, u.width() - debug_w - whats_new_w - 8., 2., whats_new_w, 38.), tr("What’s new"), Some(Icon::Sparkles), false) {
                    this.news = Some(updater::News::open_now(ui.ctx.time));
                    ui.ctx.request_repaint();
                }
                if pill(ui, "copy-debug-info", sub(u, u.width() - debug_w, 2., debug_w, 38.), tr("Copy debug info"), Some(Icon::Copy), false) {
                    this.v.copy_debug_info = true
                }
                setting_hint(ui, tr("For bug reports: this build, your system and how playback does. No account, file or song names."));
                setting_hint(ui, tr("PlayPlay resources by SpotiRip-Lossless, CC BY-NC-SA 4.0."));
                ui.hyperlink(
                    tr("View PlayPlay license"),
                    "https://creativecommons.org/licenses/by-nc-sa/4.0/",
                );
                #[cfg(windows)]
                crate::setup::portable_action(ui, &mut this.setup_child);
            },
        );
        self.settings_card(
            ui,
            "updates",
            tr("Updates"),
            tr("Check for newer Stopify releases"),
            |this, ui| {
                let checking = this.updater.checking();
                let a = row(ui, 36.);
                let offset = if checking && !this.extra.reduce {
                    sized_spinner(ui, a.min + vec2(10., 18.), 0.9, 8.);
                    26.
                } else { 0. };
                text(ui, sub(a, offset, 0., a.width() - offset, 36.), &this.updater.summary(), 14., Weight::Medium, MUTED);
                let b = row(ui, 40.);
                this.v.settings_find.mark(ui, b, tr("Check for updates"));
                if ui.add_enabled(!checking, |ui| {
                    pill(ui, "check-update", sub(b, 0., 0., b.width().min(214.), 40.), tr("Check for updates"), Some(Icon::Download), false)
                }) {
                    this.updater.check_now();
                    ui.ctx.request_repaint();
                }
            },
        );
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
        let mut p = ui.painter();
        p.fill(a, 12., Color::white(0.052));
        p.stroke(a, 12., 1., Color::white(0.07));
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
        setting_hint(ui, tr("50%–300% · Ctrl + plus, minus or scroll to zoom. Ctrl + 0 resets to 100%. A small window limits how far it goes."));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_tabs_have_unique_labels_and_default_to_general() {
        assert_eq!(SettingsTab::default(), SettingsTab::General);
        let labels: HashSet<&str> = SettingsTab::ALL.iter().map(|t| t.label()).collect();
        assert_eq!(labels.len(), SettingsTab::ALL.len());
        assert!(labels.contains("All"));
        assert!(labels.contains("Audio"));
        assert!(labels.contains("Appearance"));
    }
}
