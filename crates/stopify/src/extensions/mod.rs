//! JavaScript extensions with an interface like Spicetify's. `README.md` next to this file tells
//! listeners how to write one, `api.js` is what the extensions see, [`engine`] runs them, and
//! [`bridge`] handles capability-gated Spotify library, playlist, and catalog calls.
use super::*;
pub use bridge::{execute as execute_api, ApiOutcome, ApiRequest, ChangeNotice};
pub use engine::{ModalButton, ModalSection, Place, SettingField, SettingKind};
use engine::{Button, Call, Handle, MenuItem, Start};
use rust_glass::{context::Waker, input::Modifiers};
use serde_json::{json, Value};
use std::time::SystemTime;

mod bridge;
mod engine;

const README: &str = include_str!("README.md");
const EXAMPLES: [(&str, &str); 3] = [
    ("skip-explicit.js", include_str!("examples/skip-explicit.js")),
    ("bookmarks.js", include_str!("examples/bookmarks.js")),
    ("cover-accent.js", include_str!("examples/cover-accent.js")),
];
const LARGEST: u64 = 2 << 20;
/// How many songs of the queue extensions see.
const QUEUE: usize = 50;
/// The most text an extension puts on a button or in a message.
const LABEL: usize = 80;
const RESPONSE: usize = 4 << 20;

/// An extension the listener has turned on. Kept in the settings.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Enabled {
    pub file: String,
    /// Whether it asked for the internet when it was turned on.
    #[serde(default)]
    pub network: bool,
    /// Whether it asked to read the library, Liked Songs, playlists, or catalog metadata.
    #[serde(default)]
    pub library: bool,
    /// Whether it asked to create or edit playlists, folders, or Liked Songs.
    #[serde(default)]
    pub playlists: bool,
}

/// What a file says about itself, in comments at its top.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meta {
    pub name: String,
    pub description: String,
    pub version: String,
    pub author: String,
    pub network: bool,
    pub library: bool,
    pub playlists: bool,
}
impl Meta {
    /// Reads `// @name …`, and `// NAME: …` as in the extensions of Spicetify.
    fn parse(file: &str, code: &str) -> Self {
        let mut meta = Self::default();
        let mut asked = false;
        for line in code.lines().take(60) {
            let line = line.trim().trim_start_matches(['/', '*', ' ', '\t']);
            let Some((key, value)) = line
                .strip_prefix('@')
                .and_then(|l| l.split_once(char::is_whitespace))
                .or_else(|| line.split_once(": ").filter(|l| l.0.chars().all(|c| c.is_ascii_uppercase())))
            else {
                continue;
            };
            let slot = match key.to_ascii_lowercase().as_str() {
                "name" => &mut meta.name,
                "description" => &mut meta.description,
                "version" => &mut meta.version,
                "author" => &mut meta.author,
                "permission" | "permissions" => {
                    asked = true;
                    for token in value.split(|c: char| c == ',' || c.is_whitespace()) {
                        match token.trim().to_ascii_lowercase().as_str() {
                            "network" => meta.network = true,
                            "library" => meta.library = true,
                            "playlists" | "playlist" => {
                                meta.playlists = true;
                                meta.library = true;
                            }
                            _ => (),
                        }
                    }
                    continue;
                }
                _ => continue,
            };
            if slot.is_empty() {
                *slot = plain(value, 200)
            }
        }
        if meta.name.is_empty() {
            meta.name = file.trim_end_matches(".js").to_owned()
        }
        // Those written for Spicetify do not know that they have to ask.
        if !asked {
            meta.network |= code.contains("fetch(") || code.contains("CosmosAsync");
            let uses_library_api = [
                "PlaylistAPI",
                "RootlistAPI",
                "LibraryAPI",
                "CurationAPI",
                "Stopify.playlists",
                "Stopify.library",
                "Stopify.catalog",
            ]
            .iter()
            .any(|needle| code.contains(needle));
            let writes_playlists = uses_library_api
                && [
                    "createPlaylist",
                    "createFolder",
                    "renameFolder",
                    "updateDetails",
                    ".add(",
                    ".remove(",
                    ".move(",
                    ".create(",
                    ".delete(",
                    ".like(",
                    ".unlike(",
                ]
                .iter()
                .any(|needle| code.contains(needle));
            meta.library |= uses_library_api;
            meta.playlists |= writes_playlists;
        }
        if meta.playlists {
            meta.library = true;
        }
        meta
    }
    /// Whether the file now asks for a permission not granted when it was turned on.
    fn needs_more(&self, granted: &Enabled) -> bool {
        (self.network && !granted.network)
            || (self.library && !granted.library)
            || (self.playlists && !granted.playlists)
    }
    fn permission_labels(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.network {
            out.push("Internet");
        }
        if self.playlists {
            out.push("Playlists & Library");
        } else if self.library {
            out.push("Library (read)");
        }
        out
    }
}
/// One line without markup, `most` characters long.
fn plain(text: &str, most: usize) -> String {
    ellipsize(&strip_html(text).split_whitespace().collect::<Vec<_>>().join(" "), most)
}

pub struct Found {
    pub file: String,
    pub meta: Meta,
    code: Arc<str>,
    /// Comes with the app and is not in the folder.
    pub bundled: bool,
}
fn found(file: &str, code: &str, bundled: bool) -> Found {
    Found { file: file.into(), meta: Meta::parse(file, code), code: code.into(), bundled }
}

pub fn folder() -> PathBuf {
    user_data::data_dir().join("extensions")
}
fn data_folder() -> PathBuf {
    user_data::data_dir().join("extension-data")
}
type Seen = HashMap<PathBuf, (SystemTime, u64, Arc<str>)>;
/// Reads the folder. Files that did not change since the last time come out of `seen`.
fn scan(dir: &std::path::Path, seen: &mut Seen) -> Vec<Found> {
    let mut list = Vec::new();
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    files.retain(|p| p.extension().is_some_and(|e| e == "js"));
    files.sort();
    files.truncate(200);
    seen.retain(|p, _| files.contains(p));
    for path in files {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
        let Ok(info) = std::fs::metadata(&path) else { continue };
        if !info.is_file() || info.len() > LARGEST {
            continue;
        }
        let stamp = info.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        let code = match seen.get(&path) {
            Some((at, size, code)) if (*at, *size) == (stamp, info.len()) => code.clone(),
            _ => {
                let Ok(raw) = std::fs::read(&path) else { continue };
                let code: Arc<str> = String::from_utf8_lossy(&raw).trim_start_matches('\u{feff}').into();
                seen.insert(path.clone(), (stamp, info.len(), code.clone()));
                code
            }
        };
        list.push(Found { file: name.into(), meta: Meta::parse(name, &code), code, bundled: false });
    }
    for (file, code) in EXAMPLES {
        if !list.iter().any(|f| f.file == file) {
            list.push(found(file, code, true))
        }
    }
    list.sort_by_key(|f| (f.bundled, f.meta.name.to_lowercase()));
    list
}

/// An extension that was started. `handle` is gone once it has ended by itself.
struct Run {
    id: u64,
    file: String,
    name: String,
    code: Arc<str>,
    network: bool,
    library: bool,
    playlists: bool,
    handle: Option<Handle>,
    error: Option<String>,
    buttons: Vec<Button>,
    keys: Vec<String>,
    menu_items: usize,
    settings: Vec<SettingField>,
    colors: css::CustomTheme,
    fetching: Arc<std::sync::atomic::AtomicUsize>,
    said: Option<Instant>,
}
impl Run {
    fn send(&self, event: Value) {
        if let Some(h) = &self.handle {
            h.send(&event)
        }
    }
}
/// The state extensions were told last.
struct Told {
    state: Value,
    playing: bool,
    loading: bool,
    position: u64,
    duration: u64,
    serial: u64,
    shuffle: bool,
    repeat: u8,
    volume_bits: u32,
    liked: bool,
    page: String,
    item_uri: String,
    item_color: Option<u32>,
    context_uri: String,
    at: Instant,
    queue: *const Vec<stopify_player::UpcomingItem>,
}
/// A menu that is open, and what extensions put in it.
struct Opened {
    token: u64,
    key: String,
    uris: Vec<String>,
    context: String,
    items: Vec<(u64, MenuItem)>,
}
pub struct Extensions {
    pub list: Vec<Found>,
    runs: Vec<Run>,
    calls: (mpsc::Sender<(u64, Call)>, mpsc::Receiver<(u64, Call)>),
    /// Calls that need a window, from while there was none.
    later: Vec<(u64, Call)>,
    waker: Option<Waker>,
    last: u64,
    told: Option<Told>,
    menu: Option<Opened>,
    scanned: Option<Instant>,
    scanning: Option<mpsc::Receiver<(Vec<Found>, Seen)>>,
    seen: Seen,
    http: Option<reqwest::Client>,
    /// Which extension cards are expanded in Settings → Extensions.
    expanded: HashSet<String>,
}
impl Default for Extensions {
    fn default() -> Self {
        Self {
            list: Vec::new(),
            runs: Vec::new(),
            calls: mpsc::channel(),
            later: Vec::new(),
            waker: None,
            last: 0,
            told: None,
            menu: None,
            scanned: None,
            scanning: None,
            seen: Seen::new(),
            http: None,
            expanded: HashSet::new(),
        }
    }
}
/// A button of an extension as it is drawn.
pub struct Shown {
    pub run: u64,
    pub id: u64,
    pub label: String,
    pub icon: Icon,
    pub disabled: bool,
    pub active: bool,
    pub place: Place,
}
impl Extensions {
    fn run(&mut self, id: u64) -> Option<&mut Run> {
        self.runs.iter_mut().find(|r| r.id == id)
    }
    pub fn reload(&mut self, file: &str) {
        self.runs.retain(|r| r.file != file);
        self.scanned = None;
    }
    pub fn reload_all(&mut self) {
        self.runs.clear();
        self.scanned = None;
        css::set_added(Default::default());
    }
    pub fn clear_storage(&mut self, file: &str) {
        // Stop first so its thread flushes before we remove the file.
        self.runs.retain(|r| r.file != file);
        let _ = std::fs::remove_file(data_folder().join(format!("{file}.json")));
        self.scanned = None;
    }
    pub fn remove_file(&mut self, file: &str) -> std::io::Result<()> {
        if file.contains(['/', '\\']) || file == "." || file == ".." {
            return Err(std::io::Error::from(std::io::ErrorKind::InvalidInput));
        }
        self.runs.retain(|r| r.file != file);
        let path = folder().join(file);
        if path.is_file() {
            std::fs::remove_file(path)?;
        }
        self.scanned = None;
        Ok(())
    }
    pub fn read_log(&self, file: &str) -> String {
        let path = data_folder().join(format!("{file}.log"));
        let Ok(raw) = std::fs::read_to_string(&path) else {
            return "No log output yet.".into();
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return "No log output yet.".into();
        }
        // Keep the last ~16 KB so very verbose logs still open fast.
        if trimmed.len() <= 16_000 {
            trimmed.to_owned()
        } else {
            let start = trimmed.len() - 16_000;
            let cut = trimmed.ceil_char_boundary(start);
            format!("…\n{}", &trimmed[cut..])
        }
    }
    pub fn notify_change(&self, notice: &ChangeNotice) {
        let event = match notice {
            ChangeNotice::Library { add, uris } => json!({
                "type": "library_event",
                "operation": if *add { "add" } else { "remove" },
                "uris": uris,
            }),
            ChangeNotice::Playlist { uri, operation, uris } => json!({
                "type": "playlist_event",
                "uri": uri,
                "operation": operation,
                "uris": uris,
            }),
        };
        for r in self.runs.iter().filter(|r| r.library || r.playlists) {
            r.send(event.clone());
        }
    }
    pub fn press_modal(&self, run: u64, id: &str) {
        if let Some(r) = self.runs.iter().find(|r| r.id == run) {
            r.send(json!({ "type": "modal_action", "id": id }))
        }
    }
    pub fn send_setting_change(&mut self, run: u64, id: &str, value: Value) {
        if let Some(r) = self.run(run) {
            if let Some(field) = r.settings.iter_mut().find(|f| f.id == id) {
                field.value = value.clone();
            }
            r.send(json!({ "type": "settings_change", "id": id, "value": value }));
        }
    }
    pub fn send_setting_action(&self, run: u64, id: &str) {
        if let Some(r) = self.runs.iter().find(|r| r.id == run) {
            r.send(json!({ "type": "settings_action", "id": id }));
        }
    }
    pub fn buttons(&self) -> Vec<Shown> {
        let all = self.runs.iter().flat_map(|r| r.buttons.iter().map(move |b| (r, b)));
        all.map(|(r, b)| Shown {
            run: r.id,
            id: b.id,
            label: plain(&b.label, LABEL),
            icon: icon_named(&b.icon),
            disabled: b.disabled,
            active: b.active,
            place: b.place,
        })
        .collect()
    }
    pub fn press(&self, run: u64, id: u64) {
        if let Some(r) = self.runs.iter().find(|r| r.id == run) {
            r.send(json!({ "type": "click", "id": id }))
        }
    }
    /// Gives a key to the extension that waits for it.
    pub fn key(&self, key: Key, m: Modifiers) -> bool {
        let Some(keys) = combination(key, m) else { return false };
        let mut any = false;
        for r in self.runs.iter().filter(|r| r.keys.contains(&keys)) {
            r.send(json!({ "type": "key", "keys": keys }));
            any = true
        }
        any
    }
    /// What extensions add to the menu of `key`. Asks them when it has just opened.
    pub fn menu_items(&self, key: &str) -> Vec<(u64, u64, String, Icon, bool)> {
        let Some(open) = self.menu.as_ref().filter(|m| m.key == key) else { return Vec::new() };
        open.items.iter().map(|(run, i)| (*run, i.id, plain(&i.name, LABEL), icon_named(&i.icon), i.disabled)).collect()
    }
    pub fn open_menu(&mut self, key: String, uris: Vec<String>, context: String) {
        if self.menu.as_ref().is_some_and(|m| m.key == key) {
            return;
        }
        self.last += 1;
        let token = self.last;
        for r in self.runs.iter().filter(|r| r.menu_items > 0) {
            r.send(json!({ "type": "menu", "token": token, "uris": uris, "context": context }))
        }
        self.menu = Some(Opened { token, key, uris, context, items: Vec::new() });
    }
    pub fn close_menu(&mut self) {
        self.menu = None
    }
    pub fn press_menu(&self, run: u64, id: u64) {
        if let (Some(m), Some(r)) = (&self.menu, self.runs.iter().find(|r| r.id == run)) {
            r.send(json!({ "type": "menu_click", "id": id, "uris": m.uris, "context": m.context }))
        }
    }
    /// Answers a call that was waiting, unless its extension was restarted in between.
    pub fn reply(&self, run: u64, id: u64, result: Result<Value, String>) {
        if let Some(r) = self.runs.iter().find(|r| r.id == run) {
            r.send(answer(id, result))
        }
    }
    /// Ends all of them. They write down what they want to keep first.
    pub fn close(&mut self) {
        self.runs.clear();
        css::set_added(Default::default())
    }
    /// Looks at the folder now and then. Reading it can take a moment, so that happens elsewhere.
    fn look(&mut self, every: Duration) {
        if let Some(rx) = &self.scanning {
            match rx.try_recv() {
                Ok((list, seen)) => (self.list, self.seen, self.scanning) = (list, seen, None),
                Err(mpsc::TryRecvError::Disconnected) => self.scanning = None,
                Err(mpsc::TryRecvError::Empty) => (),
            }
        } else if self.scanned.is_none_or(|t| t.elapsed() > every) {
            self.scanned = Some(Instant::now());
            let (tx, rx) = mpsc::channel();
            let (mut seen, waker) = (std::mem::take(&mut self.seen), self.waker.clone());
            self.scanning = Some(rx);
            tokio::task::spawn_blocking(move || {
                let list = scan(&folder(), &mut seen);
                let _ = tx.send((list, seen));
                if let Some(w) = waker {
                    w.wake()
                }
            });
        }
    }
    /// Starts and stops what the settings say, and starts again what has changed.
    fn follow(&mut self, enabled: &[Enabled]) {
        let list = &self.list;
        self.runs.retain(|r| {
            enabled
                .iter()
                .any(|e| e.file == r.file && e.network == r.network && e.library == r.library && e.playlists == r.playlists)
                && list.iter().any(|f| f.file == r.file && f.code == r.code)
        });
        for e in enabled {
            if self.runs.iter().any(|r| r.file == e.file) {
                continue;
            }
            let (Some(f), Some(told)) = (self.list.iter().find(|f| f.file == e.file), &self.told) else { continue };
            self.last += 1;
            let data = data_folder();
            let start = Start {
                run: self.last,
                file: f.file.clone(),
                code: f.code.clone(),
                storage: data.join(format!("{}.json", f.file)),
                log: data.join(format!("{}.log", f.file)),
                info: json!({
                    "name": f.meta.name,
                    "version": env!("CARGO_PKG_VERSION"),
                    "language": i18n::current().code(),
                    "state": told.state,
                    "queue": [],
                }),
            };
            let waker = self.waker.clone();
            let handle = Handle::start(start, self.calls.0.clone(), Arc::new(move || {
                if let Some(w) = &waker {
                    w.wake()
                }
            }));
            let error = handle.as_ref().err().map(|e| e.to_string());
            self.runs.push(Run {
                id: self.last,
                file: f.file.clone(),
                name: f.meta.name.clone(),
                code: f.code.clone(),
                network: e.network,
                library: e.library,
                playlists: e.playlists,
                handle: handle.ok(),
                error,
                buttons: Vec::new(),
                keys: Vec::new(),
                menu_items: 0,
                settings: Vec::new(),
                colors: Default::default(),
                fetching: Default::default(),
                said: None,
            });
            // The new one does not know the queue yet.
            if let Some(told) = &mut self.told {
                told.queue = std::ptr::null()
            }
        }
    }
    fn paint(&self) {
        css::set_added(self.runs.iter().rev().fold(Default::default(), |all: css::CustomTheme, r| all.over(r.colors)))
    }
    fn fetch(&mut self, run: u64, r: engine::Request) {
        let http = self.http.get_or_insert_with(client).clone();
        let Some(ext) = self.run(run) else { return };
        let Some(events) = ext.handle.as_ref().map(|h| h.events.clone()) else { return };
        let refuse = |why: &str| { let _ = events.send(answer(r.id, Err(why.into())).to_string()); };
        if !ext.network {
            return refuse("This extension may not use the internet. Add the line \"// @permission network\" to its top, then turn it off and on again.");
        }
        let busy = ext.fetching.clone();
        if busy.fetch_add(1, std::sync::atomic::Ordering::Relaxed) >= 8 {
            busy.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
            return refuse("Too many requests at once");
        }
        tokio::spawn(async move {
            let id = r.id;
            let result = tokio::time::timeout(Duration::from_secs(30), download(http, r)).await.unwrap_or(Err("The request took too long".into()));
            busy.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
            let _ = events.send(answer(id, result).to_string());
        });
    }
}
fn answer(id: u64, result: Result<Value, String>) -> Value {
    match result {
        Ok(value) => json!({ "type": "reply", "id": id, "value": value }),
        Err(error) => json!({ "type": "reply", "id": id, "error": error }),
    }
}

/// Only the public internet, and only encrypted: neither this computer nor what is in the house.
fn allowed(url: &reqwest::Url) -> Result<(), &'static str> {
    if url.scheme() != "https" {
        return Err("Only https:// addresses can be opened");
    }
    let host = url.host_str().unwrap_or_default().trim_matches(['[', ']']).trim_end_matches('.').to_ascii_lowercase();
    let near = match host.parse() {
        Ok(ip) => nearby(ip),
        Err(_) => local_name(&host),
    };
    if near { Err(NEARBY) } else { Ok(()) }
}
const NEARBY: &str = "Addresses in the local network cannot be opened";
fn local_name(host: &str) -> bool {
    !host.contains('.') || [".local", ".localhost", ".internal", ".lan", ".home.arpa"].iter().any(|s| host.ends_with(s))
}
/// Whether an address is on this computer or in its network.
fn nearby(ip: std::net::IpAddr) -> bool {
    use std::net::IpAddr;
    match ip.to_canonical() {
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            a == 0 || (a == 100 && b & 0xc0 == 64) || ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_multicast() || ip.is_broadcast()
        }
        IpAddr::V6(ip) => {
            let first = ip.segments()[0];
            ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() || first & 0xfe00 == 0xfc00 || first & 0xffc0 == 0xfe80
        }
    }
}
/// Anybody can give a public name to an address in the house, so what a name leads to counts as well.
/// Behind a proxy it is the proxy that looks names up. Its own name can be a local one: [`allowed`]
/// has refused those everywhere else.
struct PublicNames;
impl reqwest::dns::Resolve for PublicNames {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        Box::pin(async move {
            let found: Vec<std::net::SocketAddr> = tokio::net::lookup_host((name.as_str(), 0)).await?.filter(|a| local_name(name.as_str()) || !nearby(a.ip())).collect();
            if found.is_empty() {
                return Err(NEARBY.into());
            }
            Ok(Box::new(found.into_iter()) as reqwest::dns::Addrs)
        })
    }
}
/// Without cookies, and without anything of the Spotify account.
fn client() -> reqwest::Client {
    let redirects = reqwest::redirect::Policy::custom(|to| match allowed(to.url()) {
        Ok(()) if to.previous().len() < 6 => to.follow(),
        Ok(()) => to.error("too many redirects"),
        Err(why) => to.error(why),
    });
    stopify_core::proxy::client_builder().redirect(redirects).dns_resolver(Arc::new(PublicNames)).user_agent("Stopify extension").build().unwrap_or_default()
}
async fn download(http: reqwest::Client, r: engine::Request) -> Result<Value, String> {
    let url = reqwest::Url::parse(&r.url).map_err(|_| "This is not a full address".to_string())?;
    allowed(&url)?;
    let method = match r.method.as_str() {
        m @ ("GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD") => reqwest::Method::from_bytes(m.as_bytes()).expect("a valid method"),
        m => return Err(format!("{m} requests are not possible")),
    };
    let mut request = http.request(method, url);
    for (k, v) in &r.headers {
        request = request.header(k, v)
    }
    if let Some(body) = r.body {
        request = request.body(body)
    }
    // The address can hold a key, so it stays out of the message.
    let failed = |e: reqwest::Error| {
        let e = e.without_url();
        std::error::Error::source(&e).map_or_else(|| e.to_string(), |s| format!("{e}: {s}"))
    };
    let mut response = request.send().await.map_err(failed)?;
    let headers: Vec<(String, String)> = response.headers().iter().filter_map(|(k, v)| Some((k.to_string(), v.to_str().ok()?.to_owned()))).collect();
    let (status, url) = (response.status().as_u16(), response.url().to_string());
    let mut body = Vec::new();
    while let Some(part) = response.chunk().await.map_err(failed)? {
        if body.len() + part.len() > RESPONSE {
            return Err("The answer is larger than 4 MB".into());
        }
        body.extend_from_slice(&part)
    }
    Ok(json!({ "status": status, "url": url, "headers": headers, "body": String::from_utf8_lossy(&body) }))
}

/// How `api.js` writes a key: `ctrl+shift+b`. Ctrl is Command on a Mac.
fn combination(key: Key, m: Modifiers) -> Option<String> {
    let name = match key {
        Key::Char(c) => c.to_lowercase().to_string(),
        key => format!("{key:?}").to_lowercase(),
    };
    let held = [(m.command || m.ctrl, "ctrl+"), (m.alt, "alt+"), (m.shift, "shift+")];
    Some(held.iter().filter(|h| h.0).map(|h| h.1).collect::<String>() + &name)
}
/// An icon by our name or by the one Spicetify has for it. Drawings of their own become a star.
fn icon_named(name: &str) -> Icon {
    let other = match name {
        "album" | "playlist" | "your-library" => "Library",
        "artist" | "follow" => "User",
        "block" | "x" => "Close",
        "brightness" => "Sun",
        "chart-up" | "visualizer" | "waveform" => "Wave",
        "copy" | "clipboard" => "Copy",
        "edit" => "Pencil",
        "heart-active" => "Heart",
        "lightning" => "Flash",
        "locked" | "podcasts" | "mic" => "Mic",
        "minimize" => "ArrowsIn",
        "fullscreen" => "Expand",
        "more" => "Ellipsis",
        "play-pause" => "Pause",
        "plus-alt" | "plus2px" => "Plus",
        "skip-back" | "skip-back15" => "SkipBack",
        "skip-forward" | "skip-forward15" => "SkipForward",
        "spotify" | "track" => "Music",
        "star-alt" => "Star",
        "volume-off" => "VolumeX",
        "watch" => "Clock",
        "external-link" => "Link",
        "exclamation-circle" => "WarningCircle",
        "search-active" => "Search",
        "home-active" => "Home",
        "settings" => "Gear",
        n => n,
    };
    Icon::ALL.iter().copied().find(|i| i.name().eq_ignore_ascii_case(&other.replace(['-', '_'], ""))).unwrap_or(Icon::Sparkles)
}

/// A song the way `api.js` wants it.
fn song(t: &Track, color: Option<u32>) -> Value {
    json!({
        "uri": t.uri,
        "title": t.title,
        "artists": t.artists.iter().map(|a| json!({ "name": a.name, "uri": a.uri })).collect::<Vec<_>>(),
        "album": t.album.as_ref().map_or("", |a| &a.name),
        "albumUri": t.album.as_ref().map_or("", |a| &a.uri),
        "duration": t.duration_ms,
        "explicit": t.explicit,
        // A local cover is a path on this computer.
        "image": t.art.pick(300).filter(|u| u.starts_with("https://")).unwrap_or_default(),
        "color": t.color.or(color).map(|c| format!("#{c:06x}")),
    })
}

impl Desk {
    /// Lets extensions know what happened and does what they ask for. There is no `ctx` while the
    /// window is minimized.
    pub fn extensions_step(&mut self, mut ctx: Option<&mut Context>) {
        if let (Some(ctx), None) = (&ctx, &self.extensions.waker) {
            self.extensions.waker = ctx.waker()
        }
        let settings = self.route == Route::Settings && ctx.is_some();
        if self.extra.extensions.is_empty() && self.extensions.runs.is_empty() && !settings {
            return;
        }
        self.extensions.look(Duration::from_secs(if settings { 1 } else { 3 }));
        // Local playback goes on without frames, and `audio` is from the last one.
        let audio = if self.v.connect_remote.is_empty() { self.local.clone() } else { self.audio.clone() };
        self.tell_extensions(&audio);
        let wanted = std::mem::take(&mut self.extra.extensions);
        self.extensions.follow(&wanted);
        self.extra.extensions = wanted;
        let mut calls = std::mem::take(&mut self.extensions.later);
        calls.extend(self.extensions.calls.1.try_iter().take(200));
        if !calls.is_empty() {
            self.audio = audio
        }
        for (run, call) in calls {
            self.extension_call(ctx.as_deref_mut(), run, call)
        }
        self.extensions.paint();
    }
    fn tell_extensions(&mut self, audio: &PlayerState) {
        let liked = audio.now_playing.as_ref().is_some_and(|t| self.saved(&t.uri));
        let page = match &self.route {
            Route::Item(u, _) if u == LIKED => "spotify:collection:tracks",
            r => r.uri(),
        };
        let playing = audio.is_playing();
        let repeat = match audio.repeat { RepeatMode::Off => 0, RepeatMode::Context => 1, RepeatMode::Track => 2 };
        let volume_bits = audio.volume.to_bits();
        let item_uri = audio.now_playing.as_ref().map_or("", |t| t.uri.as_str());
        let item_color = audio.now_playing.as_ref().and_then(|t| t.color.or_else(|| self.art.color(&t.art)));
        let queue = Arc::as_ptr(&audio.upcoming);
        let old = self.extensions.told.as_ref();
        // Fast scalar comparison avoids allocating JSON every frame when nothing changed.
        let same = old.is_some_and(|t| {
            let expected = t.position + if t.playing { t.at.elapsed().as_millis() as u64 } else { 0 };
            t.playing == playing
                && t.loading == audio.audio_loading
                && t.duration == audio.duration_ms
                && t.serial == audio.playback_generation
                && t.shuffle == audio.shuffle
                && t.repeat == repeat
                && t.volume_bits == volume_bits
                && t.liked == liked
                && t.page == page
                && t.item_uri == item_uri
                && t.item_color == item_color
                && t.context_uri == audio.context_uri
                && expected.abs_diff(audio.position_ms) < 600
        });
        let known = old.map_or(std::ptr::null(), |t| t.queue);
        if !same {
            let item = audio.now_playing.as_ref().map(|t| song(t, item_color));
            let state = json!({
                "playing": playing,
                "loading": audio.audio_loading,
                "position": audio.position_ms,
                "duration": audio.duration_ms,
                "serial": audio.playback_generation,
                "shuffle": audio.shuffle,
                "repeat": repeat,
                "volume": audio.volume,
                "liked": liked,
                "page": page,
                "item": item,
                "context": { "uri": audio.context_uri, "name": audio.context_label },
            });
            for r in &self.extensions.runs {
                r.send(json!({ "type": "state", "state": state }))
            }
            self.extensions.told = Some(Told {
                state,
                playing,
                loading: audio.audio_loading,
                position: audio.position_ms,
                duration: audio.duration_ms,
                serial: audio.playback_generation,
                shuffle: audio.shuffle,
                repeat,
                volume_bits,
                liked,
                page: page.to_owned(),
                item_uri: item_uri.to_owned(),
                item_color,
                context_uri: audio.context_uri.clone(),
                at: Instant::now(),
                queue: known,
            })
        }
        if known != queue && !self.extensions.runs.is_empty() {
            let items: Vec<Value> = audio.upcoming.iter().take(QUEUE).map(|i| song(&i.track, None)).collect();
            for r in &self.extensions.runs {
                r.send(json!({ "type": "queue", "items": items }))
            }
            if let Some(told) = &mut self.extensions.told {
                told.queue = queue
            }
        }
    }
    fn dispatch_api(&mut self, run: u64, id: u64, needs_write: bool, req: ApiRequest) {
        let Some(r) = self.extensions.runs.iter().find(|r| r.id == run) else { return };
        let allowed = if needs_write { r.playlists } else { r.library || r.playlists };
        if !allowed {
            let perm = if needs_write { "playlists" } else { "library" };
            self.extensions.reply(
                run,
                id,
                Err(format!(
                    "This extension does not have {perm} permission. Add \"// @permission {perm}\" to its top, then turn it off and on again."
                )),
            );
            return;
        }
        self.jobs.extension_api(run, id, req);
    }
    fn extension_call(&mut self, ctx: Option<&mut Context>, run: u64, call: Call) {
        let Some(r) = self.extensions.run(run) else { return };
        if let Call::Over(end) = call {
            // Its thread is done, so this does not wait.
            r.handle = None;
            r.buttons.clear();
            r.keys.clear();
            r.menu_items = 0;
            r.settings.clear();
            r.colors = Default::default();
            if let Some(end) = end {
                r.error = Some(end);
                if let Some(ctx) = ctx {
                    ctx.toast(Some(Icon::Warning), tf("“{name}” has stopped. Settings shows why.", &[("name", &r.name)]))
                }
            }
            return;
        }
        let window = matches!(
            call,
            Call::Heart { .. }
                | Call::PlayUri { .. }
                | Call::Open { .. }
                | Call::Copy { .. }
                | Call::Modal { .. }
                | Call::CloseModal
                | Call::GoBack
                | Call::GoForward
        );
        if window && ctx.is_none() {
            if self.extensions.later.len() < 50 {
                self.extensions.later.push((run, call));
                return;
            }
        }
        let Some(r) = self.extensions.run(run) else { return };
        if let Some(h) = &r.handle {
            h.handled()
        }
        match call {
            Call::Error { message } => r.error = Some(message),
            Call::Button(b) => match r.buttons.iter().position(|o| o.id == b.id) {
                Some(n) => r.buttons[n] = b,
                None if r.buttons.len() < 24 => r.buttons.push(b),
                None => r.error = Some("Too many buttons".into()),
            },
            Call::RemoveButton { id } => r.buttons.retain(|b| b.id != id),
            Call::MenuItems { count } => r.menu_items = count,
            Call::Keys { keys } => r.keys = keys,
            Call::SettingsSchema { mut fields } => {
                fields.truncate(64);
                r.settings = fields;
            }
            Call::SettingsValue { id, value } => {
                if let Some(field) = r.settings.iter_mut().find(|f| f.id == id) {
                    field.value = value;
                }
            }
            Call::Theme { colors } => {
                let mut theme = css::from_vars(colors.iter());
                // The play button follows, as it does in the themes of the app.
                if let Some(accent) = theme.accent {
                    theme.play_bg = theme.play_bg.or(Some(accent));
                    theme.play_color = theme.play_color.or(Some(if accent.luma() > 0.4 { Color::hex(0x101010) } else { Color::WHITE }))
                }
                r.colors = theme
            }
            Call::Notify { text, error } => {
                if r.said.is_none_or(|t| t.elapsed() > Duration::from_millis(250)) {
                    r.said = Some(Instant::now());
                    if let Some(ctx) = ctx {
                        ctx.toast(Some(if error { Icon::Warning } else { Icon::Info }), plain(&text, 160))
                    }
                }
            }
            Call::Menu { token, mut items } => {
                if let Some(m) = self.extensions.menu.as_mut().filter(|m| m.token == token) {
                    items.truncate(12);
                    m.items.extend(items.into_iter().map(|i| (run, i)));
                }
            }
            Call::Fetch(request) => self.extensions.fetch(run, request),
            Call::RootlistContents { id } => self.dispatch_api(run, id, false, ApiRequest::RootlistContents),
            Call::CreatePlaylist { id, name, description, public, position, anchor } => {
                self.dispatch_api(run, id, true, ApiRequest::CreatePlaylist { name, description, public, position, anchor })
            }
            Call::CreateFolder { id, name, position, anchor } => {
                self.dispatch_api(run, id, true, ApiRequest::CreateFolder { name, position, anchor })
            }
            Call::RenameFolder { id, uri, name } => {
                self.dispatch_api(run, id, true, ApiRequest::RenameFolder { uri, name })
            }
            Call::RemoveFromRootlist { id, uris } => {
                self.dispatch_api(run, id, true, ApiRequest::RemoveFromRootlist { uris })
            }
            Call::MoveInRootlist { id, uris, position, anchor } => {
                self.dispatch_api(run, id, true, ApiRequest::MoveInRootlist { uris, position, anchor })
            }
            Call::PlaylistContents { id, uri, offset, limit } => {
                self.dispatch_api(run, id, false, ApiRequest::PlaylistContents { uri, offset, limit })
            }
            Call::PlaylistAdd { id, uri, uris, position, anchor } => {
                self.dispatch_api(run, id, true, ApiRequest::PlaylistAdd { uri, uris, position, anchor })
            }
            Call::PlaylistRemove { id, uri, items } => {
                self.dispatch_api(run, id, true, ApiRequest::PlaylistRemove { uri, items })
            }
            Call::PlaylistMove { id, uri, uids, position, anchor } => {
                self.dispatch_api(run, id, true, ApiRequest::PlaylistMove { uri, uids, position, anchor })
            }
            Call::PlaylistUpdate { id, uri, name, description } => {
                self.dispatch_api(run, id, true, ApiRequest::PlaylistUpdate { uri, name, description })
            }
            Call::PlaylistResync { id, uri } => {
                self.dispatch_api(run, id, false, ApiRequest::PlaylistResync { uri })
            }
            Call::LibraryTracks { id, offset, limit, sort_field, sort_order } => {
                self.dispatch_api(run, id, false, ApiRequest::LibraryTracks { offset, limit, sort_field, sort_order })
            }
            Call::LibraryContains { id, uris } => {
                self.dispatch_api(run, id, false, ApiRequest::LibraryContains { uris })
            }
            Call::LibraryModify { id, uris, add } => {
                self.dispatch_api(run, id, true, ApiRequest::LibraryModify { uris, add })
            }
            Call::CatalogTracks { id, uris } => {
                self.dispatch_api(run, id, false, ApiRequest::CatalogTracks { uris })
            }
            Call::CatalogAlbum { id, uri } => {
                self.dispatch_api(run, id, false, ApiRequest::CatalogAlbum { uri })
            }
            Call::CatalogArtist { id, uri } => {
                self.dispatch_api(run, id, false, ApiRequest::CatalogArtist { uri })
            }
            Call::CatalogSearch { id, query, limit } => {
                self.dispatch_api(run, id, false, ApiRequest::CatalogSearch { query, limit })
            }
            Call::CatalogTempos { id, uris } => {
                self.dispatch_api(run, id, false, ApiRequest::CatalogTempos { uris })
            }
            Call::Profile { id } => self.dispatch_api(run, id, false, ApiRequest::Profile),
            Call::Play => {
                if !self.audio.is_playing() {
                    self.toggle()
                }
            }
            Call::Pause => {
                if self.audio.is_playing() {
                    self.toggle()
                }
            }
            Call::Toggle => self.toggle(),
            Call::Next => self.skip(1),
            Call::Back => self.skip(-1),
            Call::Seek { ms } => self.seek_active(ms.min(self.audio.duration_ms.max(1) - 1)),
            Call::Volume { value } if value.is_finite() => self.set_volume_active(value.clamp(0., 1.)),
            Call::Volume { .. } => (),
            Call::Mute { on } => {
                if on != Some(self.audio.volume <= 0.) {
                    self.mute()
                }
            }
            Call::Shuffle { on } => {
                if on != Some(self.audio.shuffle) {
                    self.toggle_shuffle_active()
                }
            }
            Call::Repeat { mode } => match mode {
                Some(0) => self.set_repeat_active(RepeatMode::Off),
                Some(1) => self.set_repeat_active(RepeatMode::Context),
                Some(_) => self.set_repeat_active(RepeatMode::Track),
                None => self.cycle_repeat_active(),
            },
            Call::Queue { id, uris, next } => {
                let uris: Vec<String> = uris.into_iter().filter(|u| playable(u)).take(100).collect();
                if uris.is_empty() {
                    self.extensions.reply(run, id, Err("Only songs and episodes can be queued".into()))
                } else {
                    self.jobs.extension_tracks(run, id, uris, if next { TrackUse::Next } else { TrackUse::Queue })
                }
            }
            call => {
                if let Some(ctx) = ctx {
                    self.extension_window_call(ctx, run, call)
                }
            }
        }
    }
    fn extension_window_call(&mut self, ctx: &mut Context, run: u64, call: Call) {
        match call {
            Call::Heart { on } => {
                if let Some(t) = self.audio.now_playing.clone() {
                    if on != Some(self.saved(&t.uri)) {
                        self.like(ctx, &t)
                    }
                }
            }
            Call::PlayUri { id, uri } => {
                if playable(&uri) {
                    self.jobs.extension_tracks(run, id, vec![uri], TrackUse::Play);
                    return;
                }
                let route = Route::link(&uri).filter(|r| matches!(r, Route::Item(..)));
                let done = route.is_some();
                if let Some(route) = route {
                    // Pressing play on what is already playing would pause it.
                    if self.audio.is_context_active(route.uri()) && self.audio.is_playing() {
                        self.seek_active(0)
                    } else {
                        self.play_route(ctx, route)
                    }
                }
                self.extensions.reply(run, id, if done { Ok(Value::Null) } else { Err(format!("{uri} cannot be played")) })
            }
            Call::Open { uri } => match uri.as_str() {
                "home" => self.go(Route::home()),
                "settings" => self.go(Route::Settings),
                "spotify:collection:tracks" => self.go(Route::item(LIKED)),
                u => match u.strip_prefix("search:") {
                    Some(q) => self.go(Route::Search(q.trim().to_owned())),
                    None => self.open(ctx, u),
                },
            },
            Call::GoBack => self.history_back(),
            Call::GoForward => self.history_forward(),
            Call::Copy { text } => ctx.copy_text(text),
            // Never over something the listener is in the middle of.
            Call::Modal { .. } if !matches!(self.v.menu, None | Some(menus::Menu::Message { .. })) => (),
            Call::Modal { title, text, sections, buttons, progress } => {
                let from = self.extensions.run(run).map(|r| r.name.clone()).unwrap_or_default();
                let clean_sections: Vec<ModalSection> = sections
                    .into_iter()
                    .take(24)
                    .map(|s| ModalSection {
                        heading: plain(&s.heading, LABEL),
                        text: strip_html(&s.text),
                        items: s.items.into_iter().take(200).map(|i| plain(&i, 160)).collect(),
                    })
                    .collect();
                let clean_buttons: Vec<ModalButton> = buttons
                    .into_iter()
                    .take(4)
                    .map(|b| ModalButton {
                        id: b.id,
                        label: plain(&b.label, 40),
                        primary: b.primary,
                        danger: b.danger,
                        disabled: b.disabled,
                    })
                    .collect();
                let msg = menus::Menu::Message {
                    run: Some(run),
                    title: plain(&title, LABEL),
                    from,
                    body: strip_html(&text),
                    sections: clean_sections,
                    buttons: clean_buttons,
                    progress: progress.map(|p| p.clamp(0., 1.)),
                };
                if matches!(self.v.menu, Some(menus::Menu::Message { run: Some(open_run), .. }) if open_run == run) {
                    // Live update in-place without re-running open animation.
                    self.v.menu = Some(msg);
                    ctx.request_repaint();
                } else {
                    self.popup(ctx, msg);
                }
            }
            Call::CloseModal => {
                if matches!(self.v.menu, Some(menus::Menu::Message { .. })) {
                    self.v.menu = None
                }
            }
            _ => (),
        }
    }
    /// The songs an extension asked for have arrived.
    pub fn extension_tracks(&mut self, run: u64, id: u64, tracks: Vec<Track>, to: TrackUse) {
        let tracks: Vec<Track> = tracks.into_iter().filter(|t| !self.track_blocked(t)).collect();
        let result = if tracks.is_empty() { Err("None of these can be played".to_string()) } else { Ok(json!(tracks.len())) };
        match to {
            TrackUse::Play => tracks.first().into_iter().for_each(|t| self.single(t)),
            TrackUse::Queue => tracks.iter().for_each(|t| self.queue_track_active(t, false)),
            // Each one goes to the front, so the last has to be the first.
            TrackUse::Next => tracks.iter().rev().for_each(|t| self.queue_track_active(t, true)),
        }
        self.extensions.reply(run, id, result)
    }
    /// An async Spotify API request from an extension has finished.
    pub fn extension_reply(&mut self, run: u64, id: u64, outcome: ApiOutcome) {
        if let Some((uris, add)) = outcome.likes_delta {
            for u in uris {
                if add {
                    self.likes.insert(u);
                } else {
                    self.likes.remove(&u);
                }
            }
        }
        for route in outcome.refresh {
            if route == Route::library() || self.pages.contains_key(&route) {
                self.reload(route);
            }
        }
        if let Some(notice) = outcome.notice {
            self.extensions.notify_change(&notice);
        }
        self.extensions.reply(run, id, outcome.result);
    }
    pub fn enable_extension(&mut self, file: &str, on: bool) {
        self.extra.extensions.retain(|e| e.file != file);
        if on {
            let meta = self.extensions.list.iter().find(|f| f.file == file).map(|f| &f.meta);
            self.extra.extensions.push(Enabled {
                file: file.into(),
                network: meta.is_some_and(|m| m.network),
                library: meta.is_some_and(|m| m.library),
                playlists: meta.is_some_and(|m| m.playlists),
            })
        }
        self.save()
    }
    /// Copies a file into the folder. It has to be turned on in Settings, also when it is a new
    /// version of one that was on.
    pub fn install_extension(&mut self, ctx: &mut Context, path: &std::path::Path) {
        match install(path, &folder()) {
            Ok(file) => {
                self.enable_extension(&file, false);
                self.extensions.scanned = None;
                self.go(Route::Settings);
                ctx.toast(Some(Icon::Check), tr("Extension added. Turn it on in Settings."))
            }
            Err(_) => ctx.toast(Some(Icon::Warning), tr("Couldn’t add this extension")),
        }
    }
    /// The part of Settings about extensions.
    pub fn extension_settings(&mut self, ui: &mut Ui) {
        self.settings_card(
            ui,
            "extensions",
            tr("Extensions"),
            tr("JavaScript add-ons with playlists, library, and custom settings"),
            |this, ui| {
                settings::setting_hint(
                    ui,
                    tr("Extensions can control playback, read or organize playlists (with permission), and add native settings here. Only turn on extensions you trust."),
                );
                // Top management toolbar.
                ui.horizontal(|ui| {
                    if action(ui, tr("Add extension…"), Icon::Plus, true) {
                        this.jobs.pick_extension();
                    }
                    if action(ui, tr("Open folder"), Icon::Folder, false) {
                        let dir = folder();
                        let _ = std::fs::create_dir_all(&dir);
                        let guide = dir.join("README.md");
                        let _ = std::fs::write(&guide, README);
                        css::open_folder(&guide)
                    }
                    if action(ui, tr("Reload all"), Icon::Repeat, false) {
                        this.extensions.reload_all();
                        ui.ctx.toast(Some(Icon::Check), tr("Extensions reloaded"));
                    }
                });
                ui.space(4.);

                // Snapshot user playlists once for `playlist` setting pickers.
                let user_playlists: Vec<(String, String)> = this
                    .library()
                    .iter()
                    .filter(|i| i.kind == LibraryKind::Playlist)
                    .map(|i| (i.uri.clone(), i.name.clone()))
                    .collect();

                // Collect snapshot of extensions to render without borrowing `this` mutably inside iteration.
                let items: Vec<(String, String, String, String, String, bool, Vec<&'static str>, bool)> = this
                    .extensions
                    .list
                    .iter()
                    .map(|f| {
                        let enabled = this.extra.extensions.iter().find(|e| e.file == f.file);
                        let needs_more = enabled.is_some_and(|e| f.meta.needs_more(e));
                        (
                            f.file.clone(),
                            f.meta.name.clone(),
                            f.meta.description.clone(),
                            f.meta.version.clone(),
                            f.meta.author.clone(),
                            f.bundled,
                            f.meta.permission_labels(),
                            needs_more,
                        )
                    })
                    .collect();

                let mut switch = None;
                let mut reload_file: Option<String> = None;
                let mut clear_file: Option<String> = None;
                let mut remove_file: Option<(String, String)> = None;
                let mut open_log: Option<(String, String)> = None;
                let mut setting_updates: Vec<(u64, String, Value)> = Vec::new();
                let mut setting_actions: Vec<(u64, String)> = Vec::new();

                for (file, name, desc, version, author, bundled, perms, needs_more) in items {
                    let is_on = this.extra.extensions.iter().any(|e| e.file == file);
                    let run_info = this
                        .extensions
                        .runs
                        .iter()
                        .find(|r| r.file == file)
                        .map(|r| (r.id, r.handle.is_some(), r.error.clone(), r.settings.clone()));
                    let has_error = is_on && run_info.as_ref().is_some_and(|(_, _, e, _)| e.is_some());
                    let is_running = is_on && run_info.as_ref().is_some_and(|(_, active, _, _)| *active);
                    let has_settings = run_info.as_ref().is_some_and(|(_, _, _, s)| !s.is_empty());

                    if this.keyed_switch(ui, &file, &name, is_on) {
                        switch = Some((file.clone(), !is_on));
                    }

                    // Metadata + status + permissions summary line.
                    let mut meta_parts: Vec<String> = Vec::new();
                    if is_on {
                        meta_parts.push(if has_error {
                            tr("Error").to_owned()
                        } else if is_running {
                            tr("Running").to_owned()
                        } else {
                            tr("Starting…").to_owned()
                        });
                    }
                    if bundled {
                        meta_parts.push(tr("Comes with the app").to_owned());
                    } else {
                        meta_parts.push(file.clone());
                    }
                    if !version.is_empty() {
                        meta_parts.push(format!("v{version}"));
                    }
                    if !author.is_empty() {
                        meta_parts.push(author);
                    }
                    if !perms.is_empty() {
                        meta_parts.push(format!("Permissions: {}", perms.join(", ")));
                    }
                    let mut about: Vec<String> = Vec::new();
                    if !desc.is_empty() {
                        about.push(desc);
                    }
                    about.push(meta_parts.join(" • "));
                    if needs_more {
                        about.push(tr("Now asks for additional permissions. Turn it off and on again to allow.").to_owned());
                    }
                    settings::setting_hint(ui, &about.join("\n"));

                    if let Some((_, _, Some(error), _)) = &run_info {
                        if is_on {
                            note(ui, &ellipsize(&short_error(error, &file), 300), PINK);
                        }
                    }

                    // Per-extension controls bar (Configure, Reload, View log, Clear data, Remove).
                    let expanded = this.extensions.expanded.contains(&file);
                    ui.horizontal(|ui| {
                        ui.space(10.);
                        if is_on && has_settings {
                            let label = if expanded { tr("Hide settings") } else { tr("Configure") };
                            if action(ui, label, Icon::Gear, expanded) {
                                if expanded {
                                    this.extensions.expanded.remove(&file);
                                } else {
                                    this.extensions.expanded.insert(file.clone());
                                }
                            }
                        }
                        if is_on && action(ui, tr("Reload"), Icon::Repeat, false) {
                            reload_file = Some(file.clone());
                        }
                        if action(ui, tr("Log"), Icon::Info, false) {
                            open_log = Some((file.clone(), name.clone()));
                        }
                        if action(ui, tr("Clear data"), Icon::Trash, false) {
                            clear_file = Some(file.clone());
                        }
                        if !bundled && action(ui, tr("Remove"), Icon::Close, false) {
                            remove_file = Some((file.clone(), name.clone()));
                        }
                    });

                    // Render extension's declared native settings panel when expanded.
                    if is_on && expanded {
                        if let Some((run_id, _, _, fields)) = run_info {
                            if !fields.is_empty() {
                                this.fold_body(ui, |this, ui| {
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
                                                if !field.label.is_empty() && field.value.as_str().is_some_and(|v| !v.is_empty() && v != field.label) {
                                                    let r = row(ui, 24.);
                                                    text(ui, sub(r, 0., 0., r.width() * 0.42, 24.), &field.label, 13., Weight::Medium, MUTED);
                                                    right(ui, sub(r, r.width() * 0.42, 0., r.width() * 0.58, 24.), msg, 13., Weight::Medium, WHITE);
                                                } else {
                                                    settings::setting_hint(ui, msg);
                                                }
                                            }
                                            SettingKind::Toggle => {
                                                let current = field.value.as_bool().unwrap_or(false);
                                                if this.keyed_switch(ui, &key, &field.label, current) {
                                                    setting_updates.push((run_id, field.id.clone(), json!(!current)));
                                                }
                                            }
                                            SettingKind::Text | SettingKind::Secret => {
                                                let b = this.setting_with(ui, &field.label, 240.);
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
                                                this.v.editing |= r.focused;
                                                if val != before {
                                                    setting_updates.push((run_id, field.id.clone(), json!(val)));
                                                }
                                            }
                                            SettingKind::Select => {
                                                let b = this.setting_with(ui, &field.label, 220.);
                                                let labels: Vec<&str> = field.options.iter().map(|o| o.label.as_str()).collect();
                                                if !labels.is_empty() {
                                                    let cur_val = field.value.as_str().unwrap_or_default();
                                                    let mut idx = field.options.iter().position(|o| o.value == cur_val).unwrap_or(0);
                                                    let picked = ui.in_rect(&key, b, |ui| ComboBox::new(&mut idx, &labels).width(b.width()).show(ui));
                                                    if picked {
                                                        if let Some(opt) = field.options.get(idx) {
                                                            setting_updates.push((run_id, field.id.clone(), json!(opt.value)));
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
                                                let b = this.setting_with(ui, &field.label, 240.);
                                                let track = sub(b, 0., 1., (b.width() - 56.).max(40.), 32.);
                                                let r = ui.in_rect(&key, track, |ui| {
                                                    ui.add(Slider::new(&mut cur, min..=max).step(step).width(track.width()).scale(0.72).tint(accent_color()))
                                                });
                                                let fmt = if step >= 1. { format!("{cur:.0}") } else { format!("{cur:.2}") };
                                                right(ui, sub(b, b.width() - 52., 0., 52., 34.), &fmt, 13.5, Weight::Semibold, WHITE);
                                                if r.changed() {
                                                    let rounded = ((cur as f64 / step as f64).round() * step as f64 * 10000.).round() / 10000.;
                                                    setting_updates.push((run_id, field.id.clone(), json!(rounded)));
                                                }
                                            }
                                            SettingKind::Playlist => {
                                                let b = this.setting_with(ui, &field.label, 240.);
                                                let cur_uri = field.value.as_str().unwrap_or_default();
                                                let mut labels: Vec<String> = vec![tr("None (auto-detect)").to_owned()];
                                                let mut uris: Vec<String> = vec![String::new()];
                                                for (u, pname) in &user_playlists {
                                                    labels.push(pname.clone());
                                                    uris.push(u.clone());
                                                }
                                                if !cur_uri.is_empty() && !uris.iter().any(|u| u == cur_uri) {
                                                    labels.push(cur_uri.to_owned());
                                                    uris.push(cur_uri.to_owned());
                                                }
                                                let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
                                                let mut idx = uris.iter().position(|u| u == cur_uri).unwrap_or(0);
                                                let picked = ui.in_rect(&key, b, |ui| ComboBox::new(&mut idx, &label_refs).width(b.width()).show(ui));
                                                if picked {
                                                    if let Some(u) = uris.get(idx) {
                                                        setting_updates.push((run_id, field.id.clone(), json!(u)));
                                                    }
                                                }
                                            }
                                            SettingKind::Button => {
                                                ui.horizontal(|ui| {
                                                    if action(ui, &field.label, icon_named(&field.icon), false) {
                                                        setting_actions.push((run_id, field.id.clone()));
                                                    }
                                                });
                                            }
                                        }
                                        ui.enabled = old_enabled;
                                        if !field.description.is_empty() && field.kind != SettingKind::Section {
                                            settings::setting_hint(ui, &field.description);
                                        }
                                    }
                                });
                            }
                        }
                    }
                    ui.space(4.);
                }

                for (run_id, id, value) in setting_updates {
                    this.extensions.send_setting_change(run_id, &id, value);
                }
                for (run_id, id) in setting_actions {
                    this.extensions.send_setting_action(run_id, &id);
                }
                if let Some((file, on)) = switch {
                    this.enable_extension(&file, on);
                }
                if let Some(file) = reload_file {
                    this.extensions.reload(&file);
                    ui.ctx.toast(Some(Icon::Check), tr("Extension reloaded"));
                }
                if let Some(file) = clear_file {
                    this.extensions.clear_storage(&file);
                    ui.ctx.toast(Some(Icon::Check), tr("Extension data cleared"));
                }
                if let Some((file, name)) = remove_file {
                    this.enable_extension(&file, false);
                    this.extensions.expanded.remove(&file);
                    match this.extensions.remove_file(&file) {
                        Ok(()) => ui.ctx.toast(Some(Icon::Check), tf("Removed “{name}”", &[("name", &name)])),
                        Err(_) => ui.ctx.toast(Some(Icon::Warning), tr("Couldn’t remove this extension")),
                    }
                }
                if let Some((file, name)) = open_log {
                    let body = this.extensions.read_log(&file);
                    this.popup(
                        ui.ctx,
                        menus::Menu::Message {
                            run: None,
                            title: format!("{name} — Log"),
                            from: file,
                            body,
                            sections: Vec::new(),
                            buttons: Vec::new(),
                            progress: None,
                        },
                    );
                }
                settings::setting_hint(ui, tr("You can also drag and drop a .js file onto this window to install it."));
            },
        );
    }
}
/// What went wrong and where in the file of the extension. The lines of `api.js` help nobody.
fn short_error(error: &str, file: &str) -> String {
    let mut lines = error.lines().map(str::trim).filter(|l| !l.is_empty());
    let what = lines.next().unwrap_or_default();
    lines.find(|l| l.contains(&format!("{file}:"))).map_or_else(|| what.to_owned(), |at| format!("{what}\n{at}"))
}
fn playable(uri: &str) -> bool {
    uri.starts_with("spotify:track:") || uri.starts_with("spotify:episode:")
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackUse {
    Play,
    Queue,
    Next,
}
/// Keeps the version that was there as `.bak`.
fn install(from: &std::path::Path, dir: &std::path::Path) -> std::io::Result<String> {
    let bad = || std::io::Error::from(std::io::ErrorKind::InvalidInput);
    let name = from.file_name().and_then(|n| n.to_str()).ok_or_else(bad)?.to_owned();
    if std::fs::metadata(from)?.len() > LARGEST {
        return Err(bad());
    }
    std::fs::create_dir_all(dir)?;
    let to = dir.join(&name);
    if to.exists() && to.canonicalize()? == from.canonicalize()? {
        return Ok(name);
    }
    let code = std::fs::read(from)?;
    if to.exists() && std::fs::read(&to)? != code {
        std::fs::copy(&to, dir.join(format!("{name}.bak")))?;
    }
    std::fs::write(to, code)?;
    Ok(name)
}

#[cfg(test)]
mod tests;
