//! The color themes that come with the app. They work in both versions of the interface, and the
//! listener's own `custom.css` goes on top of them.
use super::*;
use css::CustomTheme;

/// The colors a theme is made of, from the darkest surface to the lightest text.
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
    "everforest"   "Everforest"          0x1e2326 0x2d353b 0x3a4448 0x475258 0xe0d5ba 0xb5bfb0 0xa7c080;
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

const GAP: f32 = 12.;
const NAME: f32 = 36.;
fn grid(w: f32) -> (usize, f32, f32) {
    let columns = ((w + GAP) / 172.).floor().clamp(2., 5.);
    let card = (w - GAP * (columns - 1.)) / columns;
    (columns as usize, card, (card - 16.) * 0.52 + 8. + NAME)
}
/// How tall [`cards`] are when they get `w`.
pub fn cards_height(w: f32) -> f32 {
    let (columns, _, h) = grid(w);
    let rows = (PRESETS.len() + 1).div_ceil(columns) as f32;
    rows * (h + GAP) - GAP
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
pub fn cards(ui: &mut Ui, a: Rect, on: &str) -> Option<&'static str> {
    let (columns, w, h) = grid(a.width());
    let on = find(on).map_or("", |p| p.id);
    let mut picked = None;
    let all = std::iter::once(("", tr("Default"), CustomTheme::default()))
        .chain(PRESETS.iter().map(|p| (p.id, p.name, p.colors(if css::spotify() { Skin::Spotify } else { Skin::Glass }))));
    for (n, (id, name, theme)) in all.enumerate() {
        let b = sub(a, (n % columns) as f32 * (w + GAP), (n / columns) as f32 * (h + GAP), w, h);
        let (r, hover) = hit(ui, ("theme", id), b, name);
        let t = ui.ctx.animate_bool(r.id.with("on"), on == id, Tuning::SNAP);
        ui.painter().fill(b, 12., Color::white(0.05 + 0.05 * hover));
        ui.painter().stroke(b, 12., 2., accent_color().fade(t.max(hover * 0.5)));
        let pic = sub(b, 8., 8., w - 16., (w - 16.) * 0.52);
        preview(ui, pic, &theme);
        let label = rect(b.left() + 10., pic.bottom(), w - 20. - 20. * t, NAME);
        text(ui, label, name, 13.5, Weight::Semibold, WHITE);
        if t > 0.01 {
            ui.painter().icon(vec2(b.right() - 18., label.center().y), 16. * t, Icon::CheckCircle, accent_color().fade(t));
        }
        if r.clicked() {
            picked = Some(id)
        }
    }
    picked
}

impl Desk {
    pub fn set_theme(&mut self, ctx: &mut Context, id: &str) {
        self.extra.theme = id.to_owned();
        css::set_preset(id);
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
            css::set_preset("nord");
            css::set_active(CustomTheme { accent: Some(Color::hex(0xff0000)), ..Default::default() });
            let t = css::active();
            assert_eq!(t.accent, Some(Color::hex(0xff0000)));
            assert_eq!((t.text, t.panel), (Some(Color::hex(nord.text)), Some(Color::hex(nord.panel))));
            css::set_preset("");
            assert_ne!(css::active().panel, Some(Color::hex(nord.panel)));
            css::set_active(CustomTheme::default());
        }
        css::set_skin(Skin::Glass);
    }
}
