//! The part of Settings that makes and changes theme files.
use super::*;
use files::Theme;

const GUIDE: &str = include_str!("../../../../docs/themes.md");
pub const COLORS: &str = "theme-colors";
type Hue = (&'static str, &'static str, fn(&CustomTheme) -> Option<Color>, Color);
/// Label, variable, field, and what is there without a theme.
const HUES: [Hue; 13] = [
    ("Background, top", "--bg-top", |t| t.bg_top, Color::hex(0x211c38)),
    ("Background, bottom", "--bg-bottom", |t| t.bg_bottom, Color::hex(0x090911)),
    ("Accent color", "--accent", |t| t.accent, ACCENT),
    ("Main text", "--text", |t| t.text, WHITE),
    ("Secondary text", "--muted", |t| t.muted, MUTED),
    ("Panels", "--panel", |t| t.panel, Color::hex(0x121212)),
    ("Cards on panels", "--raised", |t| t.raised, Color::hex(0x1f1f1f)),
    ("Cards under the pointer", "--hover", |t| t.hover, Color::hex(0x2a2a2a)),
    ("Menus and dialogs", "--popup", |t| t.popup, Color::hex(0x282828)),
    ("Buttons", "--button-bg", |t| t.button_bg, Color::hex(0x2a2a2a)),
    ("Text on buttons", "--button-color", |t| t.button_color, WHITE),
    ("Play button", "--play-bg", |t| t.play_bg, WHITE),
    ("Icon on the play button", "--play-color", |t| t.play_color, INK),
];
struct Size {
    label: &'static str,
    variable: &'static str,
    field: fn(&CustomTheme) -> Option<f32>,
    /// What is there without a theme.
    usual: fn(&Look) -> f32,
    range: std::ops::RangeInclusive<f32>,
}
const SIZES: [Size; 8] = [
    Size { label: "Panel corners", variable: "--panel-radius", field: |t| t.panel_radius, usual: |l| l.radius, range: 0.0..=40. },
    Size { label: "Card corners", variable: "--card-radius", field: |t| t.card_radius, usual: |_| 12., range: 0.0..=30. },
    Size { label: "Button corners", variable: "--button-radius", field: |t| t.button_radius, usual: |_| 20., range: 0.0..=20. },
    Size { label: "Cover corners", variable: "--cover-radius", field: |t| t.cover_radius, usual: |_| 8., range: 0.0..=40. },
    Size { label: "Space between panels", variable: "--gap", field: |t| t.gap, usual: |l| l.gap, range: 4.0..=28. },
    Size { label: "Height of songs", variable: "--row-height", field: |t| t.row_height, usual: |l| l.row, range: 38.0..=64. },
    Size { label: "Size of covers", variable: "--cover-size", field: |t| t.cover_size, usual: |l| l.card, range: 120.0..=260. },
    Size { label: "Glass blur", variable: "--blur", field: |t| t.blur, usual: |l| l.blur, range: 0.0..=48. },
];

fn css_color(c: Color) -> String {
    let alpha = (c.a.clamp(0., 1.) * 255.).round() as u8;
    if alpha == 255 { format!("#{:06x}", c.to_hex()) } else { format!("#{:06x}{alpha:02x}", c.to_hex()) }
}
/// The variables of `theme`, a line each.
pub fn written(theme: &CustomTheme) -> String {
    let glow = theme.bg_glow.map(|c| ("--bg-glow", css_color(c)));
    let hues = HUES.iter().filter_map(|(_, variable, field, _)| Some((*variable, css_color(field(theme)?))));
    let sizes = SIZES.iter().filter_map(|s| Some((s.variable, format!("{}px", (s.field)(theme)?))));
    hues.chain(glow).chain(sizes).map(|(variable, value)| format!("  {variable}: {value};\n")).collect()
}

impl Desk {
    /// Makes, adds and changes the listener's own themes.
    pub(super) fn own_themes(&mut self, ui: &mut Ui) {
        ui.space(2.);
        let a = row(ui, 38.);
        let w = ((a.width() - 16.) / 3.).min(172.);
        let slot = |n: f32| sub(a, n * (w + 8.), 0., w, 38.);
        self.v.settings_find.mark(ui, slot(0.), tr("New theme"));
        if pill(ui, "new-theme", slot(0.), tr("New theme"), Some(Icon::Plus), false) {
            self.new_theme(ui.ctx);
        }
        if pill(ui, "add-theme", slot(1.), tr("Add theme…"), Some(Icon::Download), false) {
            self.jobs.pick_theme();
        }
        if pill(ui, "themes-folder", slot(2.), tr("Themes folder"), Some(Icon::Folder), false) {
            let guide = folder().join("README.md");
            let _ = std::fs::create_dir_all(folder()).and_then(|()| std::fs::write(&guide, GUIDE));
            css::open_folder(&guide);
        }
        settings::setting_hint(ui, tr("New theme starts with the look you have now. To share a theme, send its file. To add one, drop the file on this window."));
        if let Some(theme) = self.themes.find(self.effective_theme()).cloned() {
            self.edit_theme(ui, theme);
        }
    }
    fn edit_theme(&mut self, ui: &mut Ui, theme: Theme) {
        let mut next = theme.clone();
        let mut name = theme.name.clone();
        let b = self.setting(ui, tr("Theme name"));
        let r = ui.in_rect("theme-name", b, |ui| ui.add(TextEdit::new(&mut name).width(b.width())));
        ui.ctx.access_label(r.id, tr("Theme name"));
        self.v.editing |= r.focused;
        if name != theme.name && !name.trim().is_empty() {
            next.rename(&name);
        }
        if !theme.author.is_empty() {
            settings::setting_hint(ui, &tf("Made by {name}", &[("name", &theme.author)]));
        }
        let now = Base::File(theme.colors).colors(self.extra.skin.unwrap_or_default());
        if self.fold(ui, COLORS, tr("Colors"), "") {
            self.fold_body(ui, |this, ui| {
                for (label, variable, field, usual) in HUES {
                    let label = tr(label);
                    let b = this.setting_with(ui, label, 140.);
                    let mut color = field(&now).unwrap_or(usual);
                    text(ui, sub(b, 0., 0., 90., 34.), &format!("#{:06X}", color.to_hex()), 14., Weight::Medium, MUTED);
                    let r = ui.in_rect(variable, sub(b, 94., 2., 46., 30.), |ui| ui.color_picker(&mut color));
                    ui.ctx.access_label(r.id, label);
                    if r.changed() {
                        next.set(variable, &css_color(color));
                    }
                }
            });
        }
        if self.fold(ui, "theme-sizes", tr("Shapes and sizes"), "") {
            let look = Look::of(self.extra.skin.unwrap_or_default());
            self.fold_body(ui, |this, ui| {
                for s in SIZES.iter().filter(|s| s.variable != "--blur" || !css::spotify()) {
                    let label = tr(s.label);
                    let b = this.setting_with(ui, label, 230.);
                    let mut value = (s.field)(&now).unwrap_or_else(|| (s.usual)(&look));
                    let track = sub(b, 0., 1., (b.width() - 48.).max(40.), 32.);
                    let r = ui.in_rect(s.variable, track, |ui| {
                        ui.add(Slider::new(&mut value, s.range.clone()).step(1.).width(track.width()).scale(0.72).tint(accent_color()))
                    });
                    ui.ctx.access_label(r.id, label);
                    right(ui, sub(b, b.width() - 44., 0., 44., 34.), &format!("{value:.0}"), 13.5, Weight::Semibold, WHITE);
                    if r.changed() {
                        next.set(s.variable, &format!("{value:.0}px"));
                    }
                }
            });
        }
        let mut font = theme.font.clone().unwrap_or_default();
        let before = font.clone();
        let b = self.setting(ui, tr("Font"));
        let r = ui.in_rect("theme-font", b, |ui| ui.add(TextEdit::new(&mut font).hint(FONT).width(b.width())));
        ui.ctx.access_label(r.id, tr("Font"));
        self.v.editing |= r.focused;
        if font != before {
            font.retain(|c| !matches!(c, '"' | ';' | '{' | '}' | '\n'));
            next.set("--font", &format!("\"{font}\""));
        }
        settings::setting_hint(ui, tr("The name of a font installed on this computer. Leave it empty for the usual one."));
        if next != theme {
            self.themes.change(&theme.id, |t| *t = next);
            ui.ctx.request_repaint();
        }
        let a = row(ui, 38.);
        let w = ((a.width() - 8.) * 0.5).min(172.);
        if pill(ui, "theme-file", sub(a, 0., 0., w, 38.), tr("Open file"), Some(Icon::Pencil), false) {
            css::open_file(&folder().join(&theme.file));
        }
        if pill(ui, "remove-theme", sub(a, w + 8., 0., w, 38.), tr("Remove theme"), Some(Icon::Trash), false) {
            self.remove_theme(ui.ctx, &theme.id);
        }
    }
}
