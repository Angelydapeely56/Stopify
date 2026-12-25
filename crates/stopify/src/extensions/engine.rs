//! One extension on its own thread, in its own JavaScript engine. The two sides only exchange JSON,
//! and an extension that hangs or eats memory stops without the app noticing.
use rquickjs::{CatchResultExt, CaughtError, Context, Ctx, Exception, Function, Object, Runtime, Value};
use serde::Deserialize;
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    io::Write,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
        mpsc::{Receiver, RecvTimeoutError, Sender},
        Arc,
    },
    time::{Duration, Instant},
};

const API: &str = include_str!("api.js");
const MEMORY: usize = 128 << 20;
const STACK: usize = 1 << 20;
/// How long an extension may take to start, and to answer one event.
const START: Duration = Duration::from_secs(5);
const TURN: Duration = Duration::from_secs(2);
/// Calls the app has not got to yet.
const WAITING: usize = 256;
const MESSAGE: usize = 2 << 20;
const STORAGE: usize = 8 << 20;
const LOG: u64 = 512 << 10;

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct MenuItem {
    pub id: u64,
    pub name: String,
    pub icon: String,
    pub disabled: bool,
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    Topbar,
    Playbar,
    Menu,
}
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Button {
    pub id: u64,
    pub place: Place,
    pub label: String,
    pub icon: String,
    pub disabled: bool,
    pub active: bool,
}
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Request {
    pub id: u64,
    pub url: String,
    pub method: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
}
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PlaylistRemoveItem {
    #[serde(default)]
    pub uri: String,
    #[serde(default)]
    pub uid: String,
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SettingKind {
    Section,
    Info,
    Toggle,
    Text,
    Secret,
    Select,
    Number,
    Playlist,
    Button,
}
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct SettingOption {
    pub value: String,
    pub label: String,
}
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct SettingField {
    #[serde(default)]
    pub id: String,
    #[serde(rename = "type")]
    pub kind: SettingKind,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub placeholder: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub options: Vec<SettingOption>,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
    #[serde(default)]
    pub step: Option<f64>,
    #[serde(default)]
    pub value: serde_json::Value,
    #[serde(default)]
    pub disabled: bool,
}
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ModalSection {
    #[serde(default)]
    pub heading: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub items: Vec<String>,
}
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ModalButton {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub primary: bool,
    #[serde(default)]
    pub danger: bool,
    #[serde(default)]
    pub disabled: bool,
}
/// What an extension can ask for. This list is all there is.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Call {
    Play,
    Pause,
    Toggle,
    Next,
    Back,
    Seek { ms: u64 },
    Volume { value: f32 },
    Mute { on: Option<bool> },
    Shuffle { on: Option<bool> },
    Repeat { mode: Option<u8> },
    Heart { on: Option<bool> },
    PlayUri { id: u64, uri: String },
    Queue { id: u64, uris: Vec<String>, next: bool },
    Notify { text: String, error: bool },
    Open { uri: String },
    GoBack,
    GoForward,
    Copy { text: String },
    Button(Button),
    RemoveButton { id: u64 },
    MenuItems { count: usize },
    Menu { token: u64, items: Vec<MenuItem> },
    Keys { keys: Vec<String> },
    Modal {
        title: String,
        #[serde(default)]
        text: String,
        #[serde(default)]
        sections: Vec<ModalSection>,
        #[serde(default)]
        buttons: Vec<ModalButton>,
        #[serde(default)]
        progress: Option<f32>,
    },
    CloseModal,
    Theme { colors: Option<BTreeMap<String, String>> },
    Fetch(Request),
    SettingsSchema { fields: Vec<SettingField> },
    SettingsValue { id: String, value: serde_json::Value },
    RootlistContents { id: u64 },
    CreatePlaylist {
        id: u64,
        name: String,
        #[serde(default)]
        description: Option<String>,
        #[serde(default)]
        public: Option<bool>,
        #[serde(default)]
        position: Option<String>,
        #[serde(default)]
        anchor: Option<String>,
    },
    CreateFolder {
        id: u64,
        name: String,
        #[serde(default)]
        position: Option<String>,
        #[serde(default)]
        anchor: Option<String>,
    },
    RenameFolder { id: u64, uri: String, name: String },
    RemoveFromRootlist { id: u64, uris: Vec<String> },
    MoveInRootlist {
        id: u64,
        uris: Vec<String>,
        position: String,
        #[serde(default)]
        anchor: Option<String>,
    },
    PlaylistContents {
        id: u64,
        uri: String,
        #[serde(default)]
        offset: usize,
        #[serde(default)]
        limit: usize,
    },
    PlaylistAdd {
        id: u64,
        uri: String,
        uris: Vec<String>,
        #[serde(default)]
        position: Option<String>,
        #[serde(default)]
        anchor: Option<String>,
    },
    PlaylistRemove {
        id: u64,
        uri: String,
        items: Vec<PlaylistRemoveItem>,
    },
    PlaylistMove {
        id: u64,
        uri: String,
        uids: Vec<String>,
        position: String,
        #[serde(default)]
        anchor: Option<String>,
    },
    PlaylistUpdate {
        id: u64,
        uri: String,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        description: Option<String>,
    },
    PlaylistResync { id: u64, uri: String },
    LibraryTracks {
        id: u64,
        #[serde(default)]
        offset: usize,
        #[serde(default)]
        limit: usize,
        #[serde(default)]
        sort_field: Option<String>,
        #[serde(default)]
        sort_order: Option<String>,
    },
    LibraryContains { id: u64, uris: Vec<String> },
    LibraryModify { id: u64, uris: Vec<String>, add: bool },
    CatalogTracks { id: u64, uris: Vec<String> },
    CatalogAlbum { id: u64, uri: String },
    CatalogArtist { id: u64, uri: String },
    CatalogSearch {
        id: u64,
        query: String,
        #[serde(default)]
        limit: Option<usize>,
    },
    CatalogTempos { id: u64, uris: Vec<String> },
    Profile { id: u64 },
    Error { message: String },
    /// The extension is over, with the reason unless it was told to stop.
    #[serde(skip)]
    Over(Option<String>),
}

pub struct Start {
    /// Tells the calls of this run from those of an earlier one.
    pub run: u64,
    pub file: String,
    pub code: Arc<str>,
    pub storage: PathBuf,
    pub log: PathBuf,
    /// Name, version, language and the state of the player.
    pub info: serde_json::Value,
}
/// The app's end of an extension. Dropping it stops the extension.
pub struct Handle {
    pub events: Sender<String>,
    stop: Arc<AtomicBool>,
    waiting: Arc<AtomicUsize>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Handle {
    pub fn start(start: Start, calls: Sender<(u64, Call)>, wake: Arc<dyn Fn() + Send + Sync>) -> std::io::Result<Self> {
        let (events, rx) = std::sync::mpsc::channel();
        let (stop, waiting) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicUsize::new(0)));
        let out = Out { run: start.run, calls, waiting: waiting.clone(), wake };
        let ends = stop.clone();
        let thread = std::thread::Builder::new().name("stopify-extension".into()).stack_size(8 << 20).spawn(move || {
            let end = run(&start, &rx, &out, &ends);
            let _ = out.calls.send((out.run, Call::Over(end)));
            (out.wake)()
        })?;
        Ok(Self { events, stop, waiting, thread: Some(thread) })
    }
    pub fn send(&self, event: &serde_json::Value) {
        let _ = self.events.send(event.to_string());
    }
    /// One of its calls was taken care of.
    pub fn handled(&self) {
        let _ = self.waiting.fetch_update(Relaxed, Relaxed, |n| n.checked_sub(1));
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        // Wakes the thread out of its wait.
        let _ = self.events.send(String::new());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Out {
    run: u64,
    calls: Sender<(u64, Call)>,
    waiting: Arc<AtomicUsize>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

/// What an extension keeps between visits. Written at most once a second and when it ends.
struct Storage {
    path: PathBuf,
    all: BTreeMap<String, String>,
    size: usize,
    changed: Option<Instant>,
}
impl Storage {
    fn load(path: &Path) -> Self {
        let all: BTreeMap<String, String> = std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let size = all.iter().map(|(k, v)| k.len() + v.len()).sum();
        Self { path: path.into(), all, size, changed: None }
    }
    fn set(&mut self, key: String, value: Option<String>) -> bool {
        let old = self.all.get(&key).map_or(0, |v| key.len() + v.len());
        let new = value.as_ref().map_or(0, |v| key.len() + v.len());
        if self.size - old + new > STORAGE {
            return false;
        }
        if self.all.get(&key) == value.as_ref() {
            return true;
        }
        self.size = self.size - old + new;
        match value {
            Some(value) => self.all.insert(key, value),
            None => self.all.remove(&key),
        };
        self.changed.get_or_insert_with(Instant::now);
        true
    }
    fn write(&mut self) {
        if self.changed.take().is_none() {
            return;
        }
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = self.path.with_extension("tmp");
        if serde_json::to_vec(&self.all).is_ok_and(|b| std::fs::write(&tmp, b).is_ok()) {
            let _ = std::fs::rename(tmp, &self.path);
        }
    }
}

/// The latest run in a text file, for whoever writes the extension.
struct Log(Option<std::fs::File>, u64);
impl Log {
    fn create(path: &Path) -> Self {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        Self(std::fs::File::create(path).ok(), 0)
    }
    fn line(&mut self, text: &str) {
        if self.1 < LOG {
            if let Some(file) = &mut self.0 {
                let text: String = text.chars().take(4000).collect();
                self.1 += text.len() as u64 + 1;
                let _ = writeln!(file, "{text}");
            }
        }
    }
}

fn describe(e: CaughtError) -> String {
    match e {
        CaughtError::Exception(e) => {
            let name = e.get::<_, String>("name").unwrap_or_else(|_| "Error".into());
            let stack = e.stack().unwrap_or_default();
            format!("{name}: {}\n{}", e.message().unwrap_or_default(), stack.trim_end())
        }
        // There may be no room left for an error.
        CaughtError::Value(v) if v.is_null() => "Out of memory".into(),
        CaughtError::Value(v) => v.as_string().and_then(|s| s.to_string().ok()).unwrap_or_else(|| "It threw something that is not an error".into()),
        CaughtError::Error(e) => e.to_string(),
    }
}

/// Runs until the app lets go of it (`None`) or it cannot go on (the reason).
fn run(start: &Start, events: &Receiver<String>, out: &Out, stop: &Arc<AtomicBool>) -> Option<String> {
    let Ok(rt) = Runtime::new() else { return Some("The JavaScript engine did not start".into()) };
    rt.set_memory_limit(MEMORY);
    rt.set_max_stack_size(STACK);
    // When the code that is running has to be done.
    let until: Rc<Cell<Option<Instant>>> = Rc::default();
    let late: Rc<Cell<bool>> = Rc::default();
    rt.set_interrupt_handler(Some(Box::new({
        let (until, late, stop) = (until.clone(), late.clone(), stop.clone());
        move || {
            if until.get().is_some_and(|t| Instant::now() > t) {
                late.set(true);
            }
            late.get() || stop.load(Relaxed)
        }
    })));
    // Promises that failed and that nobody has looked after so far.
    let failed: Rc<RefCell<Vec<(usize, String)>>> = Rc::default();
    rt.set_host_promise_rejection_tracker(Some(Box::new({
        let failed = failed.clone();
        move |_, promise, reason, handled| {
            let id = unsafe { promise.as_raw().u.ptr } as usize;
            if handled {
                failed.borrow_mut().retain(|f| f.0 != id)
            } else {
                let what = match reason.clone().into_object().and_then(Exception::from_object) {
                    Some(e) => describe(CaughtError::Exception(e)),
                    None => describe(CaughtError::Value(reason)),
                };
                failed.borrow_mut().push((id, what))
            }
        }
    })));
    let Ok(context) = Context::full(&rt) else { return Some("The JavaScript engine did not start".into()) };
    let storage = Rc::new(RefCell::new(Storage::load(&start.storage)));
    let log = Rc::new(RefCell::new(Log::create(&start.log)));
    let end = context.with(|ctx| {
        let complain = |text: String| {
            log.borrow_mut().line(&format!("error {text}"));
            if out.waiting.load(Relaxed) >= WAITING {
                return;
            }
            out.waiting.fetch_add(1, Relaxed);
            let _ = out.calls.send((out.run, Call::Error { message: text }));
            (out.wake)()
        };
        // Runs `f` and everything that waits for it. `Err` ends the extension.
        let turn = |limit: Duration, f: &dyn Fn() -> rquickjs::Result<()>| -> Result<Result<(), String>, Option<String>> {
            until.set(Some(Instant::now() + limit));
            let done = f().catch(&ctx).map_err(describe);
            while let Err(e) = ctx.drain_jobs() {
                if late.get() || stop.load(Relaxed) {
                    break;
                }
                if let Ok(value) = e.into_value(&ctx) {
                    complain(describe(CaughtError::Value(value)))
                }
            }
            until.set(None);
            if stop.load(Relaxed) {
                return Err(None);
            }
            if late.get() {
                return Err(Some(format!("Stopped because it was busy for more than {} seconds", limit.as_secs())));
            }
            for (_, what) in failed.take() {
                complain(what)
            }
            Ok(done)
        };
        let api: RefCell<Option<Object>> = RefCell::new(None);
        let ready = turn(START, &|| {
            let make: Function = eval(&ctx, "stopify", API)?;
            let info = ctx.json_parse(start.info.to_string())?;
            *api.borrow_mut() = Some(make.call((host(&ctx, out, &storage, &log)?, info))?);
            eval::<Value>(&ctx, &start.file, &start.code).map(|_| ())
        });
        match ready {
            Ok(Ok(())) => (),
            Ok(Err(e)) => return Some(e),
            Err(end) => return end,
        }
        let Some(api) = api.into_inner() else { return Some("The JavaScript engine did not start".into()) };
        let (Ok(tick), Ok(dispatch)) = (api.get::<_, Function>("tick"), api.get::<_, Function>("dispatch")) else {
            return Some("The JavaScript engine did not start".into());
        };
        loop {
            let next = Cell::new(-1.);
            match turn(TURN, &|| tick.call::<_, f64>(()).map(|n| next.set(n))) {
                Ok(done) => done.err().into_iter().for_each(&complain),
                Err(end) => return end,
            }
            let mut wait = (next.get() >= 0.).then(|| Duration::from_millis(next.get().ceil() as u64));
            let due = storage.borrow().changed.map(|t| Duration::from_secs(1).saturating_sub(t.elapsed()));
            if due.is_some_and(|d| d.is_zero()) {
                storage.borrow_mut().write()
            } else if let Some(due) = due {
                wait = Some(wait.map_or(due, |w| w.min(due)))
            }
            let event = match wait {
                Some(wait) => match events.recv_timeout(wait) {
                    Ok(event) => event,
                    Err(RecvTimeoutError::Timeout) => continue,
                    Err(RecvTimeoutError::Disconnected) => return None,
                },
                None => match events.recv() {
                    Ok(event) => event,
                    Err(_) => return None,
                },
            };
            if stop.load(Relaxed) {
                return None;
            }
            match turn(TURN, &|| dispatch.call((event.as_str(),))) {
                Ok(done) => done.err().into_iter().for_each(&complain),
                Err(end) => return end,
            }
        }
    });
    storage.borrow_mut().write();
    if let Some(end) = &end {
        log.borrow_mut().line(&format!("error {end}"))
    }
    end
}

fn eval<'js, V: rquickjs::FromJs<'js>>(ctx: &Ctx<'js>, file: &str, code: &str) -> rquickjs::Result<V> {
    let mut options = rquickjs::context::EvalOptions::default();
    options.strict = false;
    options.filename = Some(file.into());
    ctx.eval_with_options(code, options)
}

/// The functions `api.js` is built on.
fn host<'js>(ctx: &Ctx<'js>, out: &Out, storage: &Rc<RefCell<Storage>>, log: &Rc<RefCell<Log>>) -> rquickjs::Result<Object<'js>> {
    let host = Object::new(ctx.clone())?;
    let (run, calls, waiting, wake) = (out.run, out.calls.clone(), out.waiting.clone(), out.wake.clone());
    host.set("send", Function::new(ctx.clone(), move |ctx: Ctx, json: String| {
        if json.len() > MESSAGE {
            return Err(Exception::throw_message(&ctx, "That is too much at once"));
        }
        let call: Call = serde_json::from_str(&json).map_err(|e| Exception::throw_message(&ctx, &format!("Stopify does not understand this: {e}")))?;
        if waiting.fetch_add(1, Relaxed) >= WAITING {
            waiting.fetch_sub(1, Relaxed);
            return Err(Exception::throw_message(&ctx, "Too many calls in a short time"));
        }
        let _ = calls.send((run, call));
        wake();
        Ok(())
    })?)?;
    let s = storage.clone();
    host.set("load", Function::new(ctx.clone(), move |key: String| s.borrow().all.get(&key).cloned())?)?;
    let s = storage.clone();
    host.set("keys", Function::new(ctx.clone(), move || s.borrow().all.keys().cloned().collect::<Vec<_>>())?)?;
    let s = storage.clone();
    host.set("store", Function::new(ctx.clone(), move |ctx: Ctx, key: String, value: String| {
        if s.borrow_mut().set(key, Some(value)) { Ok(()) } else { Err(Exception::throw_message(&ctx, "The storage of this extension is full")) }
    })?)?;
    let s = storage.clone();
    host.set("remove", Function::new(ctx.clone(), move |key: String| {
        s.borrow_mut().set(key, None);
    })?)?;
    let l = log.clone();
    host.set("log", Function::new(ctx.clone(), move |text: String| l.borrow_mut().line(&text))?)?;
    Ok(host)
}
