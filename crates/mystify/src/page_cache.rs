//! The last known state of pages on disk, shown at once while Spotify sends the current one.
//! One folder per account; a new version of the app starts with an empty one.
use super::*;
use std::{fs, path::Path, time::SystemTime};

const BUDGET: u64 = 24 * 1024 * 1024;
const LARGEST: usize = 12 * 1024 * 1024;

fn root() -> PathBuf {
    cover_cache::dir().with_file_name("pages")
}
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3))
}
/// Only pages that a listener comes back to. The rest is quick, or different every time.
fn file(user: &str, r: &Route) -> Option<PathBuf> {
    let name = match r {
        Route::Home(f) if f.is_empty() => "home".into(),
        Route::Library(f) => format!("library {f}"),
        Route::Item(u, 0) if ["album", "artist", "playlist", "show", "collection"].iter().any(|k| u.split(':').any(|p| p == *k)) => u.clone(),
        Route::Profile => "profile".into(),
        Route::Releases => "releases".into(),
        _ => return None,
    };
    // Titles by Spotify are in the language of the app.
    let user = hash(&format!("{} {} {}", user.to_lowercase(), updater::CURRENT_VERSION, i18n::current().index()));
    (!cfg!(test)).then(|| root().join(format!("{user:016x}")).join(format!("{:016x}.json", hash(&name))))
}
pub fn load(user: &str, r: &Route) -> Option<Page> {
    read(&file(user, r)?)
}
pub fn store(user: &str, r: &Route, page: &Page) {
    static WRITES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    if let Some(path) = file(user, r) {
        write(&path, page);
        if WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % 8 == 7 {
            prune(&root(), BUDGET);
        }
    }
}
pub fn clear() {
    let _ = fs::remove_dir_all(root());
}
pub fn bytes() -> u64 {
    files(&root()).iter().map(|f| f.1).sum()
}

fn read(path: &Path) -> Option<Page> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}
fn write(path: &Path, page: &Page) {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let Ok(bytes) = serde_json::to_vec(page) else { return };
    let Some(dir) = path.parent().filter(|_| bytes.len() <= LARGEST) else { return };
    let tmp = path.with_extension(format!("tmp{}", NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    if fs::create_dir_all(dir).is_err() || fs::write(&tmp, bytes).is_err() || fs::rename(&tmp, path).is_err() {
        let _ = fs::remove_file(tmp);
    }
}
fn files(root: &Path) -> Vec<(SystemTime, u64, PathBuf)> {
    let list = |dir: &Path| fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect::<Vec<_>>();
    list(root)
        .iter()
        .flat_map(|dir| list(dir))
        .filter_map(|p| {
            let m = fs::metadata(&p).ok()?;
            Some((m.modified().ok()?, m.len(), p))
        })
        .collect()
}
/// Pages that were not seen for the longest time go first.
fn prune(root: &Path, budget: u64) {
    let mut all = files(root);
    let mut total: u64 = all.iter().map(|f| f.1).sum();
    if total <= budget {
        return;
    }
    all.sort();
    for (_, len, path) in all {
        if total <= budget / 10 * 9 {
            break;
        }
        if fs::remove_file(path).is_ok() {
            total -= len
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mystify-pages-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_page_comes_back_as_it_was() {
        let dir = folder("same");
        let path = dir.join("a").join("list.json");
        let track = Track { uri: "spotify:track:1".into(), title: "Ünï".into(), added_at: "2026-01-02T03:04:05Z".into(), playcount: Some(7), playable: true, ..Default::default() };
        let page = Page::List(PlaylistPage { uri: "spotify:playlist:1".into(), tracks: vec![track], uids: vec!["id".into()], total_tracks: 1, ..Default::default() });
        assert!(read(&path).is_none());
        write(&path, &page);
        assert_eq!(format!("{:?}", read(&path).unwrap()), format!("{page:?}"));
        fs::write(&path, "{\"List\":{\"uri\":1").unwrap();
        assert!(read(&path).is_none(), "a damaged file counts as none");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_oldest_pages_make_room() {
        let dir = folder("room");
        fs::create_dir_all(dir.join("a")).unwrap();
        for i in 0..10u64 {
            let path = dir.join("a").join(format!("{i}.json"));
            fs::write(&path, [0; 100]).unwrap();
            let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1000 + i);
            fs::File::options().write(true).open(path).unwrap().set_modified(at).unwrap();
        }
        prune(&dir, 1000);
        assert_eq!(files(&dir).len(), 10);
        prune(&dir, 500);
        let mut left: Vec<_> = files(&dir).into_iter().map(|f| f.2.file_stem().unwrap().to_string_lossy().into_owned()).collect();
        left.sort();
        assert_eq!(left, ["6", "7", "8", "9"]);
        fs::remove_dir_all(dir).unwrap();
    }
}
