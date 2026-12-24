use super::*;
use std::sync::atomic::{AtomicU32, Ordering};

fn a_song(id: &str, explicit: bool) -> Track {
    Track {
        uri: format!("spotify:track:{id}"),
        title: format!("Song {id}"),
        artists: vec![ArtistRef { uri: "spotify:artist:a".into(), name: "Somebody".into() }],
        duration_ms: 200_000,
        color: Some(0x401020),
        explicit,
        ..Default::default()
    }
}
fn state(t: &Track, playing: bool, position: u64) -> Value {
    json!({
        "playing": playing, "loading": false, "position": position, "duration": t.duration_ms, "serial": 1, "shuffle": false, "repeat": 0,
        "volume": 0.5, "liked": true, "page": "spotify:album:x", "item": song(t, None), "context": { "uri": "spotify:album:x", "name": "X" },
    })
}
struct Bench {
    handle: Handle,
    calls: mpsc::Receiver<(u64, Call)>,
    storage: PathBuf,
}
fn temp() -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("stopify-extension-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
fn start_in(dir: &std::path::Path, code: &str) -> Bench {
    let (tx, calls) = mpsc::channel();
    let start = Start {
        run: 7,
        file: "test.js".into(),
        code: code.into(),
        storage: dir.join("test.json"),
        log: dir.join("test.log"),
        info: json!({ "name": "Test", "version": "1", "language": "en", "state": state(&a_song("one", false), true, 1000), "queue": [song(&a_song("two", false), None)] }),
    };
    Bench { handle: Handle::start(start, tx, Arc::new(|| ())).unwrap(), calls, storage: dir.join("test.json") }
}
fn start(code: &str) -> Bench {
    start_in(&temp(), code)
}
impl Bench {
    fn next(&self) -> Call {
        let call = self.calls.recv_timeout(Duration::from_secs(20)).expect("a call").1;
        self.handle.handled();
        call
    }
    /// What the extension tells with `alert`.
    fn said(&self) -> String {
        match self.next() {
            Call::Notify { text, .. } => text,
            other => panic!("{other:?}"),
        }
    }
    fn error(&self) -> String {
        match self.next() {
            Call::Error { message } => message,
            other => panic!("{other:?}"),
        }
    }
    fn end(&self) -> String {
        match self.next() {
            Call::Over(Some(why)) => why,
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn the_player_is_there_from_the_first_line() {
    let b = start("const { item, context } = Spicetify.Player.data; alert([item.name, item.artists[0].name, item.color, context.uri, Spicetify.Player.getHeart(), Spicetify.Queue.nextTracks[0].contextTrack.uri].join())");
    assert_eq!(b.said(), "Song one,Somebody,#401020,spotify:album:x,true,spotify:track:two");
    let b = start("const p = Spicetify.Player.getProgress(); setTimeout(() => alert(p >= 1000 && Spicetify.Player.getProgress() >= p + 40), 60)");
    assert_eq!(b.said(), "true", "it goes on by itself");
}
#[test]
fn commands_reach_the_player() {
    let b = start("const p = Spicetify.Player; p.next(); p.seek(0.5); p.seek(3000); p.setVolume(4); p.toggleMute(); p.setRepeat(2); p.setHeart(false); p.playUri('spotify:track:x')");
    assert_eq!(b.next(), Call::Next);
    assert_eq!(b.next(), Call::Seek { ms: 100_000 });
    assert_eq!(b.next(), Call::Seek { ms: 3000 });
    assert_eq!(b.next(), Call::Volume { value: 1. });
    assert_eq!(b.next(), Call::Mute { on: None });
    assert_eq!(b.next(), Call::Repeat { mode: Some(2) });
    assert_eq!(b.next(), Call::Heart { on: Some(false) });
    assert!(matches!(b.next(), Call::PlayUri { uri, .. } if uri == "spotify:track:x"));
}
#[test]
fn events_tell_songs_from_pauses() {
    let b = start("for (const e of ['songchange', 'onplaypause']) Spicetify.Player.addEventListener(e, (x) => alert(e + x.data.item.name + x.data.isPaused))");
    b.handle.send(&json!({ "type": "state", "state": state(&a_song("one", false), false, 0) }));
    assert_eq!(b.said(), "onplaypauseSong onetrue");
    b.handle.send(&json!({ "type": "state", "state": state(&a_song("two", false), false, 0) }));
    assert_eq!(b.said(), "songchangeSong twotrue");
    let b = start("Spicetify.Player.addEventListener('onprogress', (e) => alert(e.data > 1000))");
    assert_eq!((b.said(), b.said()), ("true".into(), "true".into()));
}
#[test]
fn answers_go_to_whoever_asked() {
    let b = start("Spicetify.addToQueue([{ uri: 'spotify:track:x' }]).then((n) => alert('queued ' + n), (e) => alert(e.message))");
    for (result, text) in [(Ok(json!(1)), "queued 1"), (Err("none".to_string()), "none")] {
        let b = if text == "none" { start("Stopify.playNext('spotify:track:x').catch((e) => alert(e.message))") } else { start("Spicetify.addToQueue([{ uri: 'spotify:track:x' }]).then((n) => alert('queued ' + n))") };
        let Call::Queue { id, uris, next } = b.next() else { panic!() };
        assert_eq!((uris.as_slice(), next), (["spotify:track:x".to_string()].as_slice(), text == "none"));
        b.handle.send(&answer(id, result));
        assert_eq!(b.said(), text);
    }
    drop(b)
}
#[test]
fn buttons_menus_and_keys_come_back() {
    let b = start("const b = new Spicetify.Topbar.Button('Hi', 'heart', (self) => { self.label = 'Bye' }); Spicetify.Mousetrap.bind('shift+B', () => alert('key')); new Spicetify.ContextMenu.Item('Look up', (u) => alert(u[0]), (u) => u[0].includes('track')).register()");
    let Call::Button(button) = b.next() else { panic!() };
    assert_eq!((button.label.as_str(), button.place, icon_named(&button.icon)), ("Hi", Place::Topbar, Icon::Heart));
    b.handle.send(&json!({ "type": "click", "id": button.id }));
    let pressed = combination(Key::Char('b'), Modifiers { shift: true, ..Default::default() }).unwrap();
    assert_eq!(b.next(), Call::Keys { keys: vec![pressed.clone()] });
    assert_eq!(b.next(), Call::MenuItems { count: 1 });
    assert!(matches!(b.next(), Call::Button(b) if b.label == "Bye" && b.id == button.id));
    b.handle.send(&json!({ "type": "key", "keys": pressed }));
    assert_eq!(b.said(), "key");
    b.handle.send(&json!({ "type": "menu", "token": 3, "uris": ["spotify:album:x"], "context": "" }));
    assert_eq!(b.next(), Call::Menu { token: 3, items: vec![] });
    b.handle.send(&json!({ "type": "menu", "token": 4, "uris": ["spotify:track:x"], "context": "" }));
    let Call::Menu { token: 4, items } = b.next() else { panic!() };
    b.handle.send(&json!({ "type": "menu_click", "id": items[0].id, "uris": ["spotify:track:x"], "context": "" }));
    assert_eq!(b.said(), "spotify:track:x");
}
#[test]
fn keys_have_the_same_names_on_both_sides() {
    let all = Modifiers { shift: true, ctrl: true, alt: true, command: true };
    for (key, m, written) in [
        (Key::Char('k'), all, "'Shift+Alt+Ctrl+K'"),
        (Key::Left, Modifiers { command: true, ..Default::default() }, "'meta+ArrowLeft'"),
        (Key::PageUp, Default::default(), "{ key: Spicetify.Keyboard.KEYS.PAGE_UP }"),
        (Key::Space, Modifiers { alt: true, ..Default::default() }, "{ key: ' ', alt: true }"),
    ] {
        let b = start(&format!("Spicetify.Keyboard.registerShortcut({written}, () => 0)"));
        assert_eq!(b.next(), Call::Keys { keys: vec![combination(key, m).unwrap()] });
    }
}
#[test]
fn storage_outlives_a_run_and_has_an_end() {
    let dir = temp();
    let b = start_in(&dir, "localStorage.setItem('a', 5); Spicetify.LocalStorage.set('b', 'x'); localStorage.removeItem('b'); alert(localStorage.length)");
    assert_eq!(b.said(), "1");
    let file = b.storage.clone();
    drop(b);
    assert_eq!(std::fs::read_to_string(file).unwrap(), r#"{"a":"5"}"#);
    let b = start_in(&dir, "alert(Spicetify.LocalStorage.get('a') + Spicetify.LocalStorage.get('b')); localStorage.setItem('big', 'x'.repeat(2e6))");
    assert_eq!(b.said(), "5null");
    assert!(b.end().contains("storage of this extension is full"));
}
#[test]
fn a_web_page_is_missed_in_plain_words() {
    for code in ["document.querySelector('x')", "Spicetify.React.createElement('div')", "new Spicetify.Topbar.Button('a', 'b', () => 0).element.classList"] {
        let b = start(code);
        let why = loop {
            match b.next() {
                Call::Over(why) => break why.unwrap(),
                Call::Button(_) => (),
                other => panic!("{other:?}"),
            }
        };
        assert!(why.contains("Stopify has no web page"), "{why}");
    }
}
#[test]
fn mistakes_are_reported_and_do_not_end_it() {
    assert!(start("let = ;").end().starts_with("SyntaxError"));
    let b = start("setTimeout(() => { nothing.here }, 0); setTimeout(() => Promise.reject(new Error('lost')), 5); Promise.reject(1).catch(() => 0); Spicetify.Player.addEventListener('songchange', () => alert('still here'))");
    let first = b.error();
    assert!(first.contains("ReferenceError") && first.contains("test.js:1"), "{first}");
    assert!(b.error().contains("lost"));
    b.handle.send(&json!({ "type": "state", "state": state(&a_song("two", false), true, 0) }));
    assert_eq!(b.said(), "still here");
}
#[test]
fn errors_point_into_the_extension() {
    let error = "Error: no\n    at <anonymous> (stopify:39:28)\n    at <eval> (a.js:2:1)\n";
    assert_eq!(short_error(error, "a.js"), "Error: no\nat <eval> (a.js:2:1)");
    assert_eq!(short_error("Stopped because", "a.js"), "Stopped because");
}
#[test]
fn an_endless_loop_ends() {
    let all = ["while (true);", "const f = () => { Promise.resolve().then(f) }; f()", "for (;;) try { while (true); } catch {}"];
    let running: Vec<_> = all.iter().map(|code| start(&format!("setTimeout(() => {{ {code} }}, 0)"))).collect();
    for b in running {
        assert!(b.end().contains("busy for more than 2 seconds"));
    }
    // One that is told to go does not finish first.
    let b = start("alert(1); while (true);");
    b.said();
    let at = Instant::now();
    drop(b);
    assert!(at.elapsed() < Duration::from_secs(1));
}
#[test]
fn greed_stops_at_the_limit() {
    let why = start("const a = []; for (;;) a.push('x'.repeat(1e6) + a.length)").end();
    assert!(why.contains("memory") || why.contains("busy"), "{why}");
    let why = start("const f = () => f() + 1; f()").end();
    assert!(why.contains("stack"), "{why}");
    let b = start("for (;;) Spicetify.Player.next()");
    // Nobody takes these calls, so they have to run out.
    let why = std::iter::from_fn(|| b.calls.recv_timeout(Duration::from_secs(20)).ok()).find_map(|c| if let Call::Over(why) = c.1 { why } else { None }).unwrap();
    assert!(why.contains("Too many calls"), "{why}");
}
#[test]
fn only_the_public_internet_is_open() {
    let ok = |u: &str| allowed(&reqwest::Url::parse(u).unwrap()).is_ok();
    assert!(ok("https://api.example.com/x") && ok("https://1.1.1.1/"));
    for u in [
        "http://example.com", "https://localhost/", "https://router/", "https://nas.local/", "https://127.0.0.1/", "https://10.1.2.3/", "https://192.168.1.1/", "https://169.254.169.254/",
        "https://[::1]/", "https://[::ffff:192.168.0.1]/", "https://[fd00::1]/", "https://2130706433/", "https://localhost./", "https://100.64.0.1/", "https://0.1.2.3/",
    ] {
        assert!(!ok(u), "{u}");
    }
}
#[tokio::test]
async fn a_name_for_the_local_network_leads_nowhere() {
    use reqwest::dns::Resolve;
    // Numbers are looked up without asking a server.
    for near in ["127.0.0.1", "192.168.1.1"] {
        assert_eq!(PublicNames.resolve(near.parse().unwrap()).await.err().expect("nothing").to_string(), NEARBY);
    }
    assert!(PublicNames.resolve("1.1.1.1".parse().unwrap()).await.is_ok());
    assert!(PublicNames.resolve("localhost".parse().unwrap()).await.is_ok(), "a proxy on this computer");
}
#[tokio::test]
async fn the_internet_needs_permission() {
    let mut all = Extensions::default();
    let b = start("fetch('https://example.com').catch((e) => alert(e.message))");
    let Call::Fetch(request) = b.next() else { panic!() };
    let meta = Meta::parse("a.js", "");
    all.runs.push(Run {
        id: 7, file: "a.js".into(), name: meta.name, code: "".into(), network: false, handle: Some(b.handle), error: None, buttons: vec![], keys: vec![], menu_items: 0,
        colors: Default::default(), fetching: Default::default(), said: None,
    });
    all.fetch(7, request);
    let Call::Notify { text, .. } = b.calls.recv_timeout(Duration::from_secs(20)).unwrap().1 else { panic!() };
    assert!(text.contains("may not use the internet"));
    // Nor is there a way to the account of the listener.
    let b = start("Spicetify.CosmosAsync.get('https://api.spotify.com/v1/me').catch((e) => alert(e.message))");
    assert!(b.said().contains("does not share"));
}
#[test]
fn files_say_who_they_are() {
    let m = Meta::parse("a.js", "// @name  Lyrics <b>Plus</b>\n// @description Text\n// @permission network\nfetch('x')");
    assert_eq!((m.name.as_str(), m.description.as_str(), m.network), ("Lyrics Plus", "Text", true));
    let m = Meta::parse("b.js", "//@ts-check\n// NAME: Old one\n// AUTHOR: me\n/// <reference path=\"x\" />\nfetch('x')");
    assert_eq!((m.name.as_str(), m.author.as_str(), m.network), ("Old one", "me", true), "written for Spicetify");
    let m = Meta::parse("c.js", "// @permission none\nfetch('x')");
    assert_eq!((m.name.as_str(), m.network), ("c", false));
}
#[test]
fn the_folder_is_read_and_filled() {
    let (dir, from) = (temp(), temp());
    let list = scan(&dir.join("missing"), &mut Seen::new());
    assert_eq!(list.len(), EXAMPLES.len(), "the examples are always there");
    let new = from.join("mine.js");
    std::fs::write(&new, "// @name Mine\n1").unwrap();
    std::fs::write(dir.join("notes.txt"), "x").unwrap();
    assert_eq!(install(&new, &dir).unwrap(), "mine.js");
    let mut seen = Seen::new();
    let list = scan(&dir, &mut seen);
    assert_eq!((list.len(), list[0].meta.name.as_str(), list[0].bundled), (EXAMPLES.len() + 1, "Mine", false));
    std::fs::write(&new, "// @name Mine, but newer\n2").unwrap();
    install(&new, &dir).unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("mine.js.bak")).unwrap(), "// @name Mine\n1");
    assert_eq!(scan(&dir, &mut seen)[0].meta.name, "Mine, but newer");
    // Dropping the installed file itself must not empty it.
    install(&dir.join("mine.js"), &dir).unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("mine.js")).unwrap(), "// @name Mine, but newer\n2");
}
#[test]
fn the_examples_work() {
    let example = |n: usize| start(EXAMPLES[n].1);
    let b = example(0);
    b.handle.send(&json!({ "type": "state", "state": state(&a_song("rude", true), true, 0) }));
    assert_eq!(b.next(), Call::Next);
    assert_eq!(b.said(), "Skipped Song rude");
    let b = example(1);
    let mut buttons = 0;
    while !matches!(b.next(), Call::Keys { keys } if keys.len() == 2) {
        buttons += 1
    }
    assert!(buttons >= 2);
    b.handle.send(&json!({ "type": "key", "keys": "shift+b" }));
    while !matches!(b.next(), Call::Notify { text, .. } if text.starts_with("Bookmarked at 0:0")) {}
    b.handle.send(&json!({ "type": "key", "keys": "shift+g" }));
    while !matches!(b.next(), Call::Seek { ms } if ms >= 1000) {}
    let b = example(2);
    let Call::Theme { colors: Some(colors) } = b.next() else { panic!() };
    assert!(css::from_vars([&colors].into_iter()).accent.unwrap().luma() > 0.5);
    for (file, code) in EXAMPLES {
        let m = Meta::parse(file, code);
        assert!(!m.network && !m.description.is_empty() && m.name != file);
    }
}
#[test]
fn colors_of_extensions_are_on_top() {
    let mut colors = std::collections::BTreeMap::new();
    colors.insert("accent".to_string(), "#ff0000".to_string());
    colors.insert("no-such-thing".to_string(), "#00ff00".to_string());
    css::set_active(css::CustomTheme { accent: Some(Color::hex(0xff)), text: Some(Color::hex(0xff)), ..Default::default() });
    css::set_added(css::from_vars([&colors].into_iter()));
    assert_eq!((css::active().accent, css::active().text), (Some(Color::hex(0xff0000)), Some(Color::hex(0xff))));
    css::set_added(Default::default());
    assert_eq!(css::active().accent, Some(Color::hex(0xff)));
    css::set_active(Default::default());
}
