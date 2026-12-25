//! The pictures a listener picks: the cover of a playlist and the background of the app.
use super::*;
use std::path::{Component, Path};

/// Limits for a picked picture. Decoding needs about four bytes for every pixel.
struct Limits {
    bytes: usize,
    side: u32,
    memory: u64,
}

const BACKGROUND: Limits = Limits { bytes: 16 << 20, side: 8192, memory: 128 << 20 };
const COVER: Limits = Limits { bytes: 8 << 20, side: 4096, memory: 64 << 20 };

fn covers_dir() -> PathBuf {
    user_data::data_dir().join("covers")
}

/// Copies the picture at `source` into our own folder as `<name>-<time>.img`.
fn store(source: &str, name: &str, limits: Limits) -> Option<String> {
    let bytes = std::fs::read(source).ok()?;
    if bytes.is_empty() || bytes.len() > limits.bytes {
        return None;
    }
    let mut reader = image::ImageReader::new(std::io::Cursor::new(&bytes)).with_guessed_format().ok()?;
    let mut decoder = image::Limits::default();
    decoder.max_image_width = Some(limits.side);
    decoder.max_image_height = Some(limits.side);
    decoder.max_alloc = Some(limits.memory);
    reader.limits(decoder);
    reader.decode().ok()?;

    let covers = covers_dir();
    std::fs::create_dir_all(&covers).ok()?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = covers.join(format!("{name}-{stamp}.img"));
    std::fs::write(&path, &bytes).ok()?;
    Some(path.to_string_lossy().into_owned())
}

/// Deletes a picture that is no longer used, but only one of our own copies.
fn discard(path: &str) {
    let path = Path::new(path);
    if path.starts_with(covers_dir()) && !path.components().any(|c| c == Component::ParentDir) {
        let _ = std::fs::remove_file(path);
    }
}

impl Desk {
    pub fn choose_playlist_cover(&mut self, ctx: &mut Context, uri: &str) {
        if let Some(path) = native::pick_image() {
            self.set_playlist_cover(ctx, uri, Some(&path));
        }
    }

    pub fn set_custom_background(&mut self, ctx: &mut Context, source: Option<&str>) {
        let new = match source {
            Some(source) => {
                let Some(path) = store(source, "bg", BACKGROUND) else {
                    return ctx.toast(Some(Icon::Warning), tr("Couldn't use this image"));
                };
                Some(path)
            }
            None => None,
        };
        let updated = new.is_some();
        let old = std::mem::replace(&mut self.extra.custom_background, new);
        if updated {
            ctx.toast(Some(Icon::Check), tr("Custom background updated"));
        } else if old.is_some() {
            ctx.toast(Some(Icon::Check), tr("Custom background removed"));
        }
        if let Some(old) = old {
            discard(&old);
        }
        self.save();
        ctx.request_repaint();
    }

    pub fn set_playlist_cover(&mut self, ctx: &mut Context, uri: &str, source: Option<&str>) {
        use std::hash::{Hash, Hasher};
        if !uri.starts_with("spotify:") {
            return;
        }
        let old = if let Some(source) = source {
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            uri.hash(&mut hasher);
            let Some(path) = store(source, &format!("{:016x}", hasher.finish()), COVER) else {
                return ctx.toast(Some(Icon::Warning), tr("Couldn't use this image"));
            };
            self.extra.playlist_covers.insert(uri.to_owned(), path)
        } else {
            self.extra.playlist_covers.remove(uri)
        };
        if let Some(old) = old {
            discard(&old);
        }
        let had_library = self.pages.contains_key(&Route::library());
        self.v.found = Default::default();
        self.pages.clear();
        self.loading.clear();
        self.errors.clear();
        if had_library {
            self.reload(Route::library());
        }
        let current = self.route.clone();
        if !matches!(current, Route::Settings | Route::Listening | Route::Extensions(_)) {
            self.ensure(&current);
        }
        self.save();
        ctx.request_repaint();
    }
}
