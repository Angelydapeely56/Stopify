//! The color themes that come with the app. They work in both versions of the interface, and the
//! listener's own `custom.css` goes on top of them. [`files`] has the themes that listeners make.
use super::*;
use css::{Base, CustomTheme};

mod editor;
mod files;
pub use files::{folder, is_own, Library, PICTURE};

pub const FONT: &str = "Spotify Mix UI";
pub const TITLE_FONT: &str = "Spotify Mix UI Title";

/// The colors a theme is made of, from the darkest surface to the lightest text.
#[derive(PartialEq)]
pub struct Preset {
    /// What the settings store. Never change one.
    pub id: &'static str,
    pub name: &'static str,
    /// Behind everything.
    pub base: u32,
    /// Panels, and the lighter end of the backdrop.
    pub panel: u32,
    /// Cards and fields on a panel.
    pub raised: u32,
    /// Menus, and a card under the pointer.
    pub hover: u32,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
}

macro_rules! presets {
    ($($id:literal $name:literal $base:literal $panel:literal $raised:literal $hover:literal $text:literal $muted:literal $accent:literal;)*) => {
        pub const PRESETS: &[Preset] = &[$(Preset {
            id: $id, name: $name, base: $base, panel: $panel, raised: $raised, hover: $hover, text: $text, muted: $muted, accent: $accent,
        }),*];
    };
}
presets! {
    // id          name                  base     panel    raised   hover    text     muted    accent
    "catppuccin"   "Catppuccin Mocha"    0x11111b 0x1e1e2e 0x313244 0x45475a 0xcdd6f4 0xb4bbd6 0xcba6f7;
    "dracula"      "Dracula"             0x191a21 0x282a36 0x363948 0x44475a 0xf8f8f2 0xb9bfda 0xbd93f9;
    "nord"         "Nord"                0x242933 0x2e3440 0x3b4252 0x434c5e 0xeceff4 0xc3cbd9 0x88c0d0;
    "gruvbox"      "Gruvbox"             0x1d2021 0x282828 0x3c3836 0x504945 0xebdbb2 0xc9baa0 0xfabd2f;
    "tokyo-night"  "Tokyo Night"         0x13131a 0x1a1b26 0x292e42 0x3b4261 0xc0caf5 0xa9b1d6 0x7aa2f7;
    "rose-pine"    "Rosé Pine"           0x13111c 0x1f1d2e 0x2a2740 0x403d52 0xe0def4 0xaaa6c3 0xebbcba;
    "everforest"   "Everforest"          0x1e2326 0x2d353b 0x36403f 0x434e53 0xe0d5ba 0xb5bfb0 0xa7c080;
    "solarized"    "Solarized Dark"      0x00212b 0x002b36 0x073642 0x11485a 0xeee8d5 0xa3b1b1 0x2aa198;
    "one-dark"     "One Dark"            0x1b1e23 0x282c34 0x353b45 0x3e4451 0xdce0e8 0xb3bac6 0x61afef;
    "midnight"     "Midnight"            0x000000 0x0a0a0a 0x181818 0x262626 0xffffff 0xb0b0b0 0xe8e8e8;
    "synthwave"    "Synthwave"           0x150d26 0x241b3a 0x352954 0x473870 0xffffff 0xc0b3e0 0xff7edb;
    "ocean"        "Ocean"               0x06141f 0x0b2030 0x123047 0x1b4260 0xe6f4ff 0x9cbdd4 0x38bdf8;
    "sunset"       "Sunset"              0x1a0e14 0x28141d 0x3d1f2a 0x55293a 0xffeee6 0xdab3ab 0xff8a5c;
    "forest"       "Forest"              0x0b1510 0x12211a 0x1c3227 0x274436 0xe9f5ec 0xa3c2ae 0x5fd38d;
    "cherry"       "Cherry"              0x17090e 0x240f16 0x3a1823 0x522232 0xffe9ee 0xdcaeb9 0xff6b95;
}

pub fn find(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.id == id)
}

impl Preset {
    pub fn colors(&self, skin: Skin) -> CustomTheme {
        let c = |hex| Some(Color::hex(hex));
        let shared = CustomTheme {
            accent: c(self.accent),
            text: c(self.text),
            muted: c(self.muted),
            faint: Some(Color::hex(self.muted).lerp(Color::hex(self.panel), 0.22)),
            ink: c(self.base),
            play_bg: c(self.accent),
            play_color: c(self.base),
            panel: c(self.panel),
            raised: c(self.raised),
            hover: c(self.hover),
            popup: c(self.raised),
            ..Default::default()
        };
        match skin {
            // White over glass takes on the color of the backdrop, so the surfaces stay as they are.
            Skin::Glass => CustomTheme {
                bg_top: Some(Color::hex(self.panel).lerp(Color::hex(self.raised), 0.5)),
                bg_bottom: c(self.base),
                bg_glow: Some(Color::hex(self.accent).fade(0.2)),
                ..shared
            },
            Skin::Spotify => CustomTheme {
                bg_top: c(self.base),
                bg_bottom: c(self.base),
                button_bg: c(self.raised),
                button_hover_bg: c(self.hover),
                button_active_bg: c(self.text),
                button_active_color: c(self.base),
                surface_bg: c(self.raised),
                ..shared
            },
        }
    }
}

/// Store the listener's exact choices. Adapt only the rendered colors so
/// white text and the dark play icon remain legible on extreme selections.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Palette {
    top: u32,
    bottom: u32,
    accent: u32,
}

impl Default for Palette {
    fn default() -> Self {
        Self { top: 0x493568, bottom: 0x100f27, accent: 0xf39acf }
    }
}

impl Palette {
    pub fn theme(self, skin: Skin) -> CustomTheme {
        let surface = |rgb| {
            let (h, s, v) = Color::hex(rgb).to_hsv();
            Color::from_hsv(h, s, v.min(0.44))
        };
        let top = surface(self.top);
        let bottom = surface(self.bottom);
        let panel = bottom.lerp(top, 0.3).lerp(Color::BLACK, 0.32);
        let accent = Color::hex(self.accent);
        let accent = if accent.luma() < 0.56 { accent.lerp(Color::WHITE, (0.56 - accent.luma()) / (1. - accent.luma())) } else { accent };
        let preset = Preset {
            id: "custom", name: "Custom", base: 0x090914, panel: panel.to_hex(),
            raised: panel.lerp(Color::WHITE, 0.08).to_hex(),
            hover: panel.lerp(Color::WHITE, 0.16).to_hex(),
            text: 0xffffff, muted: 0xd3d3df, accent: accent.to_hex(),
        };
        CustomTheme {
            bg_top: Some(top), bg_bottom: Some(bottom),
            bg_glow: Some(accent.fade(0.08)), ..preset.colors(skin)
        }
    }
}

const GAP: f32 = 8.;
const NAME: f32 = 32.;
fn grid(w: f32) -> (usize, f32, f32) {
    let card = (w - GAP * 4.) / 5.;
    (5, card, (card - 16.) * 0.52 + 8. + NAME)
}

/// How many themes are shown. Those of the listener always are.
fn shown(own: usize, expanded: bool) -> usize {
    if expanded { own + PRESETS.len() + 1 } else { (own + 1).next_multiple_of(5) }
}
fn cards_height(w: f32, own: usize, expanded: bool) -> f32 {
    let (columns, _, h) = grid(w);
    let rows = shown(own, expanded).div_ceil(columns);
    rows as f32 * (h + GAP) - GAP
}
/// A window in the colors of a theme.
fn preview(ui: &mut Ui, a: Rect, theme: &CustomTheme) {
    let k = a.width() / 100.;
    let at = |x: f32, y: f32, w: f32, h: f32| sub(a, x * k, y * k, w * k, h * k);
    let or = |c: Option<Color>, d: u32| c.unwrap_or(Color::hex(d));
    let glass = !css::spotify();
    let (panel, raised) = if glass { (Color::white(0.12), Color::white(0.24)) } else { (or(theme.panel, 0x121212), or(theme.raised, 0x2a2a2a)) };
    let (accent, title) = (or(theme.accent, if glass { ACCENT.to_hex() } else { 0x1ed760 }), theme.text.unwrap_or(Color::WHITE));
    let line = theme.muted.unwrap_or(MUTED).fade(0.6);
    let mut p = ui.painter();
    let (top, bottom) = if glass { (or(theme.bg_top, 0x4b3d80), or(theme.bg_bottom, 0x15142b)) } else { (or(theme.bg_top, 0), or(theme.bg_bottom, 0)) };
    p.gradient(a, 7., top, bottom, vec2(0.25, 1.));
    p.fill(at(4., 4., 24., 44.), 4., panel);
    p.fill(at(32., 4., 64., 32.), 4., panel);
    for n in 0..4 {
        p.fill(at(8., 8. + n as f32 * 9.6, 6., 6.), 2., raised);
        p.fill(at(17., 10.2 + n as f32 * 9.6, 8., 1.8), 1., line);
    }
    p.gradient(at(36., 8., 15., 15.), 3., accent, accent.lerp(bottom, 0.55), vec2(0.6, 1.));
    p.fill(at(55., 11., 28., 4.), 2., title);
    p.fill(at(55., 18., 18., 2.), 1., line);
    p.fill(at(36., 28., 40., 1.8), 1., line);
    p.fill(at(36., 32., 32., 1.8), 1., line);
    p.fill(at(32., 40., 64., 8.), 4., panel);
    p.fill(at(47., 43.4, 40., 1.4), 1., raised);
    p.fill(at(47., 43.4, 18., 1.4), 1., accent);
    p.fill(at(37., 41.8, 4.6, 4.6), Corner::Capsule, accent);
}
/// Every theme. Returns the id of the one that was pressed.
fn cards(ui: &mut Ui, a: Rect, on: &str, own: &Library, expanded: bool) -> Option<String> {
    let (columns, w, h) = grid(a.width());
    let on = if on == "custom" || own.find(on).is_some() { on } else { find(on).map_or("", |p| p.id) };
    let mut picked = None;
    let skin = if css::spotify() { Skin::Spotify } else { Skin::Glass };
    let all = std::iter::once(("", tr("Default"), CustomTheme::default()))
        .chain(own.list.iter().map(|t| (t.id.as_str(), t.name.as_str(), Base::File(t.colors).colors(skin))))
        .chain(PRESETS.iter().map(|p| (p.id, p.name, p.colors(skin))));
    for (n, (id, name, theme)) in all.take(shown(own.list.len(), expanded)).enumerate() {
        let b = sub(a, (n % columns) as f32 * (w + GAP), (n / columns) as f32 * (h + GAP), w, h);
        let (r, hover) = hit(ui, ("theme", id), b, name);
        let t = ui.ctx.animate_bool(r.id.with("on"), on == id, Tuning::SNAP);
        ui.painter().fill(b, 12., Color::white(0.05 + 0.05 * hover));
        ui.painter().stroke(b, 12., 2., accent_color().fade(t.max(hover * 0.5)));
        let pic = sub(b, 8., 8., w - 16., (w - 16.) * 0.52);
        preview(ui, pic, &theme);
        let short = if w < 154. && id == "catppuccin" { "Mocha" } else { name };
        let label = rect(b.left() + 4., pic.bottom(), w - 8., NAME);
        center(ui, label, short, if w < 92. { 11. } else { 13. }, Weight::Semibold, WHITE);
        if t > 0.01 {
            let badge = rect(b.right() - 23., b.top() + 4., 19., 19.);
            ui.painter().fill(badge, Corner::Capsule, Color::black(0.75 * t));
            ui.painter().icon(badge.center(), 15. * t, Icon::Check, accent_color().fade(t));
        }
        if r.hovered && (w < 115. || short != name) {
            rust_glass::widgets::popup::tooltip(ui.ctx, r.id, b, name);
        }
        if r.clicked() {
            picked = Some(id.to_owned())
        }
    }
    picked
}

impl Desk {
    pub fn theme_settings(&mut self, ui: &mut Ui) {
        let expanded = self.v.all_themes;
        let a = row(ui, cards_height(ui.available_width(), self.themes.list.len(), expanded));
        if let Some(id) = cards(ui, a, self.effective_theme(), &self.themes, expanded) {
            self.set_theme(ui.ctx, &id);
        }
        let custom = self.extra.theme == "custom";
        let a = row(ui, 38.);
        let w = ((a.width() - 8.) * 0.5).min(172.);
        let toggle = if expanded { tr("See less") } else { tr("See more") };
        let arrow = if expanded { Icon::ChevronUp } else { Icon::ChevronDown };
        if pill(ui, "more-themes", sub(a, 0., 0., w, 38.), toggle, Some(arrow), false) {
            self.v.all_themes = !expanded;
            ui.ctx.request_repaint();
        }
        let edit = sub(a, w + 8., 0., w, 38.);
        self.v.settings_find.mark(ui, edit, tr("Custom theme"));
        if pill(ui, "custom-theme", edit, tr("Custom theme"), Some(Icon::Pencil), custom) && !custom {
            self.set_theme(ui.ctx, "custom");
        }
        if custom {
            let a = row(ui, 56.);
            let theme = self.extra.custom_colors.theme(self.extra.skin.unwrap_or_default());
            ui.painter().gradient(a, 12., theme.bg_top.unwrap(), theme.bg_bottom.unwrap(), vec2(1., 0.));
            ui.painter().stroke(a, 12., 1., Color::white(0.16));
            text(ui, a.shrink2(vec2(16., 0.)), tr("Gradient"), 15., Weight::Semibold, WHITE);
            let mut palette = self.extra.custom_colors;
            for (label, rgb) in [
                (tr("Gradient top"), &mut palette.top),
                (tr("Gradient bottom"), &mut palette.bottom),
                (tr("Accent color"), &mut palette.accent),
            ] {
                let b = self.setting_with(ui, label, 140.);
                let mut color = Color::hex(*rgb);
                let r = ui.in_rect(label, sub(b, 94., 2., 46., 30.), |ui| ui.color_picker(&mut color));
                ui.ctx.access_label(r.id, label);
                *rgb = color.to_hex();
                text(ui, sub(b, 0., 0., 90., 34.), &format!("#{:06X}", *rgb), 14., Weight::Medium, MUTED);
            }
            let a = row(ui, 36.);
            if pill(ui, "reset-colors", sub(a, 0., 0., 156., 36.), tr("Reset colors"), None, false) {
                palette = Palette::default();
            }
            if palette != self.extra.custom_colors {
                self.extra.custom_colors = palette;
                self.v.color_dirty = true;
                ui.ctx.request_repaint();
            }
        }
        self.own_themes(ui);

        // Custom background image (works in both Liquid Glass and Spotify themes).
        ui.space(6.);
        let bg_head = row(ui, 28.);
        self.v.settings_find.mark(ui, bg_head, tr("Custom background"));
        text(ui, sub(bg_head, 0., 0., bg_head.width() - 90., 28.), tr("Custom background"), 15., Weight::Semibold, WHITE);
        let has_bg = self.extra.custom_background.is_some();
        right(
            ui,
            sub(bg_head, bg_head.width() - 90., 0., 90., 28.),
            if has_bg { tr("Active") } else { tr("Default") },
            13.5,
            Weight::Medium,
            if has_bg { accent_color() } else { MUTED },
        );
        if let Some(path) = self.extra.custom_background.clone() {
            let preview_row = row(ui, 68.);
            {
                let mut p = ui.painter();
                p.fill(preview_row, 12., Color::white(0.04));
                p.stroke(preview_row, 12., 1., Color::white(0.09));
            }
            let thumb = sub(preview_row, 8., 8., 96., 52.);
            let art = custom_background_art(&path);
            self.cover(ui, thumb, &art, false, Icon::Photo);
            let change_w = button_width(ui, tr("Change image…"), 13.5, 38., 138.);
            let remove_w = button_width(ui, tr("Remove"), 13.5, 38., 98.);
            let rx = preview_row.width() - remove_w - 10.;
            if pill(ui, "custom-bg-remove", sub(preview_row, rx, 16., remove_w, 36.), tr("Remove"), Some(Icon::Trash), false) {
                self.set_custom_background(ui.ctx, None);
            }
            let cx = (rx - change_w - 8.).max(114.);
            if pill(ui, "custom-bg-change", sub(preview_row, cx, 16., change_w, 36.), tr("Change image…"), Some(Icon::Photo), false) {
                self.jobs.pick_background();
            }
            let dim_slot = self.setting_with(ui, tr("Background dim"), 230.);
            let mut dim = self.extra.custom_background_dim.min(85) as f32;
            let track = sub(dim_slot, 0., 1., (dim_slot.width() - 52.).max(40.), 32.);
            let r = ui.in_rect("custom-bg-dim", track, |ui| {
                ui.add(Slider::new(&mut dim, 0.0..=85.0).step(1.).width(track.width()).scale(0.72).tint(accent_color()))
            });
            ui.ctx.access_label(r.id, tr("Background dim"));
            right(ui, sub(dim_slot, dim_slot.width() - 48., 0., 48., 34.), &format!("{dim:.0}%"), 13.5, Weight::Semibold, WHITE);
            if r.changed() {
                self.extra.custom_background_dim = dim.round().clamp(0., 85.) as u8;
                self.v.color_dirty = true;
                ui.ctx.request_repaint();
            }
        } else {
            let a = row(ui, 38.);
            let w = button_width(ui, tr("Choose image…"), 14., 40., 164.);
            if pill(ui, "custom-bg-pick", sub(a, 0., 0., w, 38.), tr("Choose image…"), Some(Icon::Photo), false) {
                self.jobs.pick_background();
            }
        }
        settings::setting_hint(ui, tr("Use a custom wallpaper image in both Liquid Glass and Spotify themes."));
    }

    pub fn theme_base(&self) -> Base {
        self.themes.base(self.effective_theme(), self.extra.custom_colors)
    }

    /// What Settings calls the chosen theme.
    pub fn theme_name(&self) -> String {
        match self.extra.theme.as_str() {
            "custom" => tr("Custom theme").to_owned(),
            id => match self.themes.find(id) {
                Some(theme) => theme.name.clone(),
                None => find(id).map_or(tr("Default"), |t| t.name).to_owned(),
            },
        }
    }

    pub fn set_theme(&mut self, ctx: &mut Context, id: &str) {
        self.manual_theme();
        self.extra.theme = id.to_owned();
        if let Some(skin) = self.themes.find(id).and_then(|t| t.layout).filter(|s| *s != self.extra.skin.unwrap_or_default()) {
            self.set_skin(ctx, skin);
        }
        css::set_base(self.theme_base());
        self.save();
        ctx.request_repaint()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contrast(a: u32, b: u32) -> f32 {
        let light = |hex: u32| {
            let part = |shift: u32| {
                let v = (hex >> shift & 255) as f32 / 255.;
                if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0)
        };
        let (a, b) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn every_theme_can_be_read() {
        for p in PRESETS {
            let check = |what: &str, a, b, least: f32| {
                let c = contrast(a, b);
                assert!(c >= least, "{}: {what} is {c:.2}:1", p.name);
            };
            check("text on cards", p.text, p.raised, 7.);
            check("text on menus", p.text, p.hover, 4.5);
            check("grey text on panels", p.muted, p.panel, 4.5);
            check("grey text on cards", p.muted, p.raised, 4.5);
            check("accent on panels", p.accent, p.panel, 4.5);
            check("icon on the play button", p.base, p.accent, 4.5);
        }
    }

    #[test]
    fn ids_are_unique_and_an_unknown_one_is_the_default() {
        let mut ids: Vec<_> = PRESETS.iter().map(|p| p.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), PRESETS.len());
        assert!(find("").is_none() && find("from-a-newer-version").is_none());
        let extra: Extras = serde_json::from_str(r#"{"theme":"from-a-newer-version"}"#).unwrap();
        assert_eq!(extra.theme, "from-a-newer-version", "kept for the version that knows it");
    }

    #[test]
    fn own_css_goes_over_a_theme_and_a_theme_over_the_version() {
        let nord = find("nord").unwrap();
        for skin in Skin::ALL.map(|s| s.0) {
            css::set_skin(skin);
            css::set_base(Base::Preset(nord));
            css::set_active(CustomTheme { accent: Some(Color::hex(0xff0000)), ..Default::default() });
            let t = css::active();
            assert_eq!(t.accent, Some(Color::hex(0xff0000)));
            assert_eq!((t.text, t.panel), (Some(Color::hex(nord.text)), Some(Color::hex(nord.panel))));
            css::set_base(Base::Plain);
            assert_ne!(css::active().panel, Some(Color::hex(nord.panel)));
            css::set_active(CustomTheme::default());
        }
        css::set_skin(Skin::Glass);
    }
}
