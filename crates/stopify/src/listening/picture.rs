//! The listening stats of a period as a picture to share.
use super::*;
use rust_glass::{app::{App, FrameInfo}, headless::Headless};

/// In points. The picture has [`SCALE`] times as many pixels.
const SIZE: (u32, u32) = (540, 675);
const SCALE: u32 = 2;
const PAD: f32 = 40.;

/// Everything on it, ready to be drawn on another thread.
pub struct Picture {
    pub title: String,
    pub dates: String,
    /// What was counted, and how much.
    pub numbers: [(String, String); 2],
    pub artists: Vec<String>,
    /// Title and artists.
    pub songs: Vec<(String, String)>,
    pub accent: Color,
}

impl App for Picture {
    fn setup(&mut self, ctx: &mut Context) {
        add_fonts(ctx);
        ctx.theme.dark = true;
    }

    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        let all = ctx.screen;
        region(ctx, "picture", all, |ui| {
            let dark = Color::hex(0x0b0b10);
            ui.painter().gradient(all, 0., dark.lerp(self.accent, 0.42), dark, vec2(0.25, 1.));
            let a = all.shrink(PAD);
            let w = a.width();
            text(ui, sub(a, 0., 0., w, 20.), "Stopify", 14., Weight::Bold, self.accent);
            right(ui, sub(a, 0., 0., w, 20.), &self.dates, 13., Weight::Medium, MUTED);
            text(ui, sub(a, 0., 30., w, 50.), &self.title, 38., Weight::Bold, WHITE);
            for ((label, value), x) in self.numbers.iter().zip([0., w * 0.62]) {
                text(ui, sub(a, x, 98., w * 0.6, 20.), label, 13., Weight::Medium, MUTED);
                text(ui, sub(a, x, 118., if x > 0. { w - x } else { w * 0.6 }, 42.), value, 30., Weight::Bold, WHITE);
            }
            let column = (w - 28.) / 2.;
            for (title, x) in [(tr("Top artists"), 0.), (tr("Top songs"), column + 28.)] {
                text(ui, sub(a, x, 186., column, 22.), title, 15., Weight::Bold, self.accent);
            }
            let line = |ui: &mut Ui, x: f32, i: usize, name: &str, detail: &str| {
                let y = 220. + i as f32 * 74.;
                text(ui, sub(a, x, y, 26., 24.), &(i + 1).to_string(), 17., Weight::Bold, self.accent);
                text(ui, sub(a, x + 28., y, column - 28., 24.), name, 17., Weight::Bold, WHITE);
                text(ui, sub(a, x + 28., y + 24., column - 28., 20.), detail, 13., Weight::Regular, MUTED);
            };
            for (i, name) in self.artists.iter().enumerate() {
                line(ui, 0., i, name, "");
            }
            for (i, (name, artists)) in self.songs.iter().enumerate() {
                line(ui, column + 28., i, name, artists);
            }
        });
    }
}

impl Picture {
    fn draw(mut self) -> Result<image::RgbaImage, String> {
        let (w, h) = (SIZE.0 * SCALE, SIZE.1 * SCALE);
        let mut host = Headless::new(w, h, SCALE as f32)?;
        self.setup(&mut host.ctx);
        host.settle(&mut self, 0.5);
        image::RgbaImage::from_raw(w, h, host.pixels()).ok_or_else(|| "an incomplete picture".into())
    }

    /// Returns where it was saved.
    fn save(self) -> Result<std::path::PathBuf, String> {
        let folder = offline::default_download_dir();
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let name: String = format!("Stopify {} {}", self.title, self.dates)
            .chars()
            .map(|c| if c.is_alphanumeric() || " .–".contains(c) { c } else { '-' })
            .collect();
        let path = folder.join(format!("{}.png", name.trim_end()));
        self.draw()?.save(&path).map_err(|e| e.to_string())?;
        Ok(path)
    }
}

pub type Shared = Result<Option<std::path::PathBuf>, &'static str>;

impl Jobs {
    pub fn share_picture(&self, picture: Picture, copy: bool) {
        let j = self.clone();
        tokio::task::spawn_blocking(move || {
            let result = if copy {
                picture.draw().and_then(|image| native::copy_image(&image)).map(|()| None)
            } else {
                picture.save().map(Some)
            };
            j.send(Event::PictureShared(result.map_err(|error| {
                eprintln!("recap picture: {error}");
                if copy { tr("Couldn’t copy the picture. Save it instead.") } else { tr("Couldn’t save the picture. Check disk space and permissions.") }
            })));
        });
    }
}

impl Desk {
    pub(crate) fn picture_shared(&mut self, ctx: &mut Context, result: Shared) {
        match result {
            Ok(Some(path)) => {
                ctx.toast(Some(Icon::Check), tr("Picture saved to Downloads"));
                css::open_folder(&path);
            }
            Ok(None) => ctx.toast(Some(Icon::Check), tr("Picture copied")),
            Err(message) => ctx.toast(Some(Icon::Warning), message),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "needs a GPU"]
    fn a_picture_with_long_names_and_other_scripts() {
        let names = ["Vera Lund", "Тихий час", "雨宿り", "The Unreasonably Long Name of a Loop Collective", "Juno Vale"];
        let picture = Picture {
            title: "This month".into(),
            dates: "01/12/2026 – 25/12/2026".into(),
            numbers: [("Listening time".into(), "41 hr 12 min".into()), ("Plays".into(), "1,204".into())],
            artists: names.map(String::from).into(),
            songs: names.iter().rev().map(|n| (n.to_string(), "Night Ferry, Pale Harbor".to_string())).collect(),
            accent: Color::hex(0x9d7bff),
        };
        let image = picture.draw().expect("a GPU");
        assert_eq!(image.dimensions(), (1080, 1350));
        assert_ne!(image.get_pixel(5, 5), image.get_pixel(5, 1340));
        if let Ok(out) = std::env::var("LAB_OUT") {
            image.save(std::path::Path::new(&out).join("picture.png")).expect("a writable folder");
        }
    }
}
