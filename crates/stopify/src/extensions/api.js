// What extensions see. Runs before each of them, in the same engine: no page, no files, no network
// of its own. `host` is the way out, and everything that comes from here is checked again in Rust.
(function (host, info) {
    "use strict";
    const global = globalThis;
    const send = (op, data) => host.send(JSON.stringify({ ...data, op }));

    // ---- Errors and the console ----------------------------------------------------------------
    const show = (v) => {
        if (typeof v === "string") return v;
        if (v instanceof Error) return `${v.name}: ${v.message}${v.stack ? "\n" + v.stack : ""}`;
        try {
            return JSON.stringify(v) ?? String(v);
        } catch {
            return String(v);
        }
    };
    const report = (e) => {
        const text = show(e);
        host.log("error " + text);
        try {
            send("error", { message: text.slice(0, 2000) });
        } catch {}
    };
    const run = (fn, ...args) => {
        try {
            const out = fn(...args);
            if (out && typeof out.then === "function") out.then(undefined, report);
            return out;
        } catch (e) {
            report(e);
        }
    };
    const log = (level) => (...args) => host.log(level + " " + args.map(show).join(" "));
    global.console = { log: log("log"), info: log("info"), debug: log("debug"), warn: log("warn"), error: log("error"), trace: log("trace") };

    const define = (target, name, get) => Object.defineProperty(target, name, { get, configurable: true, enumerable: false });
    const pageOnly = (what) => () => {
        throw new Error(`${what} is not available: Stopify has no web page. Use Player, Topbar, Playbar, Menu, ContextMenu, PopupModal and showNotification instead.`);
    };

    // ---- Timers --------------------------------------------------------------------------------
    const timers = new Map();
    let lastId = 0;
    const timer = (fn, ms, every, args) => {
        if (typeof fn !== "function") throw new TypeError("A timer needs a function");
        ms = Math.min(Math.max(Number(ms) || 0, 0), 2 ** 31);
        const wait = every ? Math.max(ms, 10) : ms;
        timers.set(++lastId, { at: Date.now() + wait, every: every ? wait : 0, fn, args });
        return lastId;
    };
    global.setTimeout = (fn, ms, ...args) => timer(fn, ms, false, args);
    global.setInterval = (fn, ms, ...args) => timer(fn, ms, true, args);
    global.clearTimeout = global.clearInterval = (id) => void timers.delete(id);
    global.queueMicrotask ??= (fn) => void Promise.resolve().then(() => run(fn));
    /** Runs what is due. Returns the milliseconds until the next timer, or -1. */
    const tick = () => {
        const now = Date.now();
        const due = [...timers].filter(([, t]) => t.at <= now).sort((a, b) => a[1].at - b[1].at);
        for (const [id, t] of due) {
            if (!timers.has(id)) continue;
            if (t.every) t.at = now + t.every;
            else timers.delete(id);
            run(t.fn, ...t.args);
        }
        let next = -1;
        for (const t of timers.values()) {
            const left = Math.max(t.at - Date.now(), 0);
            if (next < 0 || left < next) next = left;
        }
        return next;
    };

    // ---- Requests that are answered ------------------------------------------------------------
    const waiting = new Map();
    const request = (op, data) =>
        new Promise((resolve, reject) => {
            const id = ++lastId;
            waiting.set(id, { resolve, reject });
            try {
                send(op, { ...data, id });
            } catch (e) {
                waiting.delete(id);
                reject(e);
            }
        });

    // ---- URIs ----------------------------------------------------------------------------------
    const KINDS = { TRACK: "track", ALBUM: "album", ARTIST: "artist", PLAYLIST: "playlist", PLAYLIST_V2: "playlist", SHOW: "show", EPISODE: "episode", COLLECTION: "collection", PROFILE: "user", LOCAL: "local", SEARCH: "search" };
    class URI {
        constructor(type, id) {
            this.type = type;
            this.id = id;
        }
        static Type = KINDS;
        static fromString(text) {
            if (text instanceof URI) return text;
            const s = String(text).trim();
            const link = s.match(/^https:\/\/open\.spotify\.com\/(?:intl-[a-z-]+\/)?([a-z]+)\/([^/?#]+)/i);
            if (link) return new URI(link[1], link[2]);
            const parts = s.split(":");
            if (parts[0] !== "spotify" || parts.length < 3) throw new TypeError(`Not a Spotify URI: ${s}`);
            if (parts[1] === "user" && parts[3] === "playlist") return new URI("playlist", parts[4]);
            return new URI(parts[1], parts.slice(2).join(":"));
        }
        static from(text) {
            try {
                return URI.fromString(text);
            } catch {
                return null;
            }
        }
        static isSameIdentity(a, b) {
            return URI.from(a)?.toURI() === URI.from(b)?.toURI();
        }
        getPath() {
            return `/${this.type}/${this.id}`;
        }
        toURLPath(slash) {
            return this.getPath().slice(slash ? 0 : 1);
        }
        toURI() {
            return `spotify:${this.type}:${this.id}`;
        }
        toURL() {
            return `https://open.spotify.com${this.getPath()}`;
        }
        toString() {
            return this.toURI();
        }
    }
    for (const kind of ["Track", "Album", "Artist", "Playlist", "Show", "Episode", "Collection", "Local"])
        URI["is" + kind] = (uri) => URI.from(uri)?.type === kind.toLowerCase();
    URI.isPlaylistV1OrV2 = URI.isPlaylistV2 = URI.isPlaylist;
    URI.isProfile = (uri) => URI.from(uri)?.type === "user";
    const text = (uri) => (uri instanceof URI ? uri.toURI() : String(typeof uri === "object" && uri ? uri.uri : uri));

    // ---- The player ----------------------------------------------------------------------------
    let now = { playing: false, loading: false, position: 0, duration: 0, shuffle: false, repeat: 0, volume: 0, liked: false, page: "", item: null, context: null };
    let since = Date.now();
    let item = null;
    let next = [];
    const progress = () => {
        const at = now.position + (now.playing && !now.loading ? Date.now() - since : 0);
        return now.duration ? Math.min(at, now.duration) : at;
    };
    const full = (t) => {
        if (!t) return null;
        const images = t.image ? [{ url: t.image, label: "standard" }] : [];
        const artists = t.artists ?? [];
        return {
            uri: t.uri,
            name: t.title,
            type: URI.from(t.uri)?.type ?? "track",
            duration: { milliseconds: t.duration },
            artists,
            album: { name: t.album, uri: t.albumUri, images },
            images,
            isExplicit: t.explicit,
            color: t.color,
            metadata: {
                title: t.title,
                artist_name: artists.map((a) => a.name).join(", "),
                artist_uri: artists[0]?.uri ?? "",
                album_title: t.album,
                album_uri: t.albumUri,
                image_url: t.image,
                image_xlarge_url: t.image,
                duration: String(t.duration),
                is_explicit: String(t.explicit),
            },
        };
    };
    const listeners = new Map();
    const emit = (type, data) => {
        const event = { type, data };
        for (const fn of [...(listeners.get(type) ?? [])]) run(fn, event);
    };
    let beat = null;
    const heartbeat = () => {
        const on = now.playing && listeners.get("onprogress")?.size > 0;
        if (on && beat === null) beat = setInterval(() => emit("onprogress", progress()), 200);
        else if (!on && beat !== null) {
            clearInterval(beat);
            beat = null;
        }
    };
    const act = (op, data) => send(op, data);
    const Player = {
        get data() {
            if (!item) return null;
            return {
                item,
                track: item,
                context: { uri: now.context?.uri ?? "", metadata: { context_description: now.context?.name ?? "" } },
                context_uri: now.context?.uri ?? "",
                nextItems: next.map(full),
                isPaused: !now.playing,
                is_paused: !now.playing,
                isBuffering: now.loading,
                positionAsOfTimestamp: progress(),
                position_as_of_timestamp: progress(),
                timestamp: Date.now(),
                duration: now.duration,
                shuffle: now.shuffle,
                repeat: now.repeat,
            };
        },
        addEventListener(type, fn) {
            if (typeof fn !== "function") throw new TypeError("A listener needs a function");
            if (!listeners.has(type)) listeners.set(type, new Set());
            listeners.get(type).add(fn);
            heartbeat();
        },
        removeEventListener(type, fn) {
            listeners.get(type)?.delete(fn);
            heartbeat();
        },
        play: () => act("play"),
        pause: () => act("pause"),
        togglePlay: () => act("toggle"),
        isPlaying: () => now.playing,
        next: () => act("next"),
        back: () => act("back"),
        /** Up to 1 is a part of the song, more are milliseconds. */
        seek: (to) => act("seek", { ms: Math.max(0, Math.round(to <= 1 ? to * now.duration : to)) || 0 }),
        skipForward: (ms = 15000) => Player.seek(Math.max(2, progress() + ms)),
        skipBack: (ms = 15000) => Player.seek(Math.max(0, progress() - ms)),
        getProgress: progress,
        getProgressPercent: () => (now.duration ? progress() / now.duration : 0),
        getDuration: () => now.duration,
        formatTime: (ms) => {
            const s = Math.floor(ms / 1000);
            return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
        },
        getVolume: () => now.volume,
        setVolume: (value) => act("volume", { value: Math.min(Math.max(Number(value) || 0, 0), 1) }),
        increaseVolume: () => Player.setVolume(now.volume + 0.05),
        decreaseVolume: () => Player.setVolume(now.volume - 0.05),
        getMute: () => now.volume === 0,
        setMute: (on) => act("mute", { on: !!on }),
        toggleMute: () => act("mute", {}),
        getShuffle: () => now.shuffle,
        setShuffle: (on) => act("shuffle", { on: !!on }),
        toggleShuffle: () => act("shuffle", {}),
        getRepeat: () => now.repeat,
        setRepeat: (mode) => act("repeat", { mode: Number(mode) || 0 }),
        toggleRepeat: () => act("repeat", {}),
        getHeart: () => now.liked,
        setHeart: (on) => act("heart", { on: !!on }),
        toggleHeart: () => act("heart", {}),
        playUri: (uri) => request("play_uri", { uri: text(uri) }),
    };
    const queued = (t) => ({ contextTrack: { uri: t.uri, uid: "", metadata: full(t).metadata }, provider: "context" });
    const enqueue = (tracks, first) => request("queue", { uris: [tracks].flat().map(text), next: first });

    // ---- Buttons, menus and shortcuts ----------------------------------------------------------
    const clicks = new Map();
    class Control {
        #state;
        #id = ++lastId;
        #on = false;
        constructor(place, label, icon, onClick, disabled, active) {
            this.#state = { place, label: String(label ?? ""), icon: String(icon ?? ""), disabled: !!disabled, active: !!active };
            this.onClick = onClick;
            for (const key of ["label", "icon", "disabled", "active"])
                Object.defineProperty(this, key, {
                    get: () => this.#state[key],
                    set: (v) => {
                        this.#state[key] = typeof this.#state[key] === "boolean" ? !!v : String(v ?? "");
                        if (this.#on) this.#send();
                    },
                });
            define(this, "element", pageOnly("The element of a button"));
        }
        #send() {
            send("button", { ...this.#state, id: this.#id });
        }
        register() {
            this.#on = true;
            clicks.set(this.#id, () => this.onClick?.(this));
            this.#send();
        }
        deregister() {
            this.#on = false;
            clicks.delete(this.#id);
            send("remove_button", { id: this.#id });
        }
    }
    class TopbarButton extends Control {
        constructor(label, icon, onClick, disabled = false) {
            super("topbar", label, icon, onClick, disabled, false);
            this.register();
        }
    }
    class PlaybarButton extends Control {
        constructor(label, icon, onClick = () => {}, disabled = false, active = false, registerOnCreate = true) {
            super("playbar", label, icon, onClick, disabled, active);
            if (registerOnCreate) this.register();
        }
    }
    class MenuItem extends Control {
        constructor(name, isEnabled, onClick, icon) {
            super("menu", name, icon, onClick, false, isEnabled);
        }
        get name() {
            return this.label;
        }
        setName(name) {
            this.label = name;
        }
        get isEnabled() {
            return this.active;
        }
        setState(on) {
            this.active = on;
        }
    }
    class MenuSub {
        constructor(name, items) {
            this.items = items;
            for (const i of items) i.label = `${name}: ${i.label}`;
        }
        register() {
            for (const i of this.items) i.register();
        }
        deregister() {
            for (const i of this.items) i.deregister();
        }
    }
    const songMenu = new Set();
    class ContextItem {
        constructor(name, onClick, shouldAdd = () => true, icon = "", disabled = false) {
            Object.assign(this, { name, onClick, shouldAdd, icon, disabled, id: ++lastId });
        }
        register() {
            songMenu.add(this);
            send("menu_items", { count: songMenu.size });
        }
        deregister() {
            songMenu.delete(this);
            send("menu_items", { count: songMenu.size });
        }
    }
    class ContextSub {
        constructor(name, items, shouldAdd = () => true, disabled = false) {
            this.items = [...items].map((i) => new ContextItem(`${name}: ${i.name}`, i.onClick, (...a) => shouldAdd(...a) && i.shouldAdd(...a), i.icon, disabled || i.disabled));
        }
        register() {
            for (const i of this.items) i.register();
        }
        deregister() {
            for (const i of this.items) i.deregister();
        }
    }
    const shortcuts = new Map();
    const NAMES = { control: "ctrl", mod: "ctrl", meta: "ctrl", cmd: "ctrl", command: "ctrl", option: "alt", esc: "escape", return: "enter", del: "delete", arrowleft: "left", arrowright: "right", arrowup: "up", arrowdown: "down", " ": "space" };
    const combo = (keys) => {
        if (keys && typeof keys === "object") keys = [(keys.ctrl || keys.meta) && "ctrl", keys.alt && "alt", keys.shift && "shift", keys.key === " " ? "space" : keys.key].filter(Boolean).join("+");
        keys = String(keys).toLowerCase();
        if (/\S\s+\S/.test(keys)) throw new Error(`Only one combination at a time can be a shortcut, not "${keys}"`);
        const parts = (keys === " " ? [" "] : keys.split("+").map((k) => k.trim())).map((k) => NAMES[k] ?? k);
        const key = parts.pop();
        return [...["ctrl", "alt", "shift"].filter((m) => parts.includes(m)), key].join("+");
    };
    const bind = (keys, fn) => {
        for (const k of [keys].flat()) shortcuts.set(combo(k), fn);
        send("keys", { keys: [...shortcuts.keys()] });
    };
    const unbind = (keys) => {
        for (const k of [keys].flat()) shortcuts.delete(combo(k));
        send("keys", { keys: [...shortcuts.keys()] });
    };

    // ---- Storage -------------------------------------------------------------------------------
    const storage = {
        getItem: (key) => host.load(String(key)) ?? null,
        setItem: (key, value) => host.store(String(key), String(value)),
        removeItem: (key) => host.remove(String(key)),
        clear: () => host.keys().forEach((key) => host.remove(key)),
        key: (n) => host.keys()[n] ?? null,
        get length() {
            return host.keys().length;
        },
    };
    global.localStorage = storage;

    // ---- The network ---------------------------------------------------------------------------
    class Headers {
        #all;
        constructor(from = {}) {
            const pairs = from instanceof Headers ? [...from] : Array.isArray(from) ? from : Object.entries(from);
            this.#all = new Map(pairs.map(([k, v]) => [String(k).toLowerCase(), String(v)]));
        }
        get(k) {
            return this.#all.get(String(k).toLowerCase()) ?? null;
        }
        has(k) {
            return this.#all.has(String(k).toLowerCase());
        }
        set(k, v) {
            this.#all.set(String(k).toLowerCase(), String(v));
        }
        forEach(fn) {
            this.#all.forEach((v, k) => fn(v, k, this));
        }
        [Symbol.iterator]() {
            return this.#all[Symbol.iterator]();
        }
    }
    global.Headers = Headers;
    global.fetch = async (url, options = {}) => {
        const { method = "GET", headers = {}, body } = options;
        if (body != null && typeof body !== "string") throw new TypeError("The body of a request has to be a string");
        const r = await request("fetch", { url: String(url), method: String(method).toUpperCase(), headers: [...new Headers(headers)], body: body ?? null });
        return {
            ok: r.status >= 200 && r.status < 300,
            status: r.status,
            statusText: "",
            url: r.url,
            headers: new Headers(r.headers),
            text: async () => r.body,
            json: async () => JSON.parse(r.body),
        };
    };
    const cosmos = (method) => async (url, body, headers) => {
        url = String(url);
        if (!url.startsWith("https://") || /^https:\/\/([a-z0-9-]+\.)*spotify\.com\//i.test(url))
            throw new Error(`${url} needs your Spotify account, which Stopify does not share with extensions`);
        const r = await fetch(url, { method, headers: { ...(body ? { "content-type": "application/json" } : {}), ...headers }, body: body ? (typeof body === "string" ? body : JSON.stringify(body)) : undefined });
        const raw = await r.text();
        try {
            return JSON.parse(raw);
        } catch {
            return raw;
        }
    };

    // ---- Everything together -------------------------------------------------------------------
    const pathOf = (uri) => {
        const u = URI.from(uri);
        return u ? u.getPath() : "/";
    };
    const pages = new Set();
    const History = {
        push(to) {
            const path = typeof to === "string" ? to : String(to?.pathname ?? "");
            const [, kind, ...rest] = path.split("/");
            if (path.startsWith("spotify:")) act("open", { uri: path });
            else if (kind === "collection") act("open", { uri: "spotify:collection:tracks" });
            else if (!kind) act("open", { uri: "home" });
            else if (kind === "preferences") act("open", { uri: "settings" });
            else if (kind === "search") act("open", { uri: "search:" + decodeURIComponent(rest.join("/")) });
            else act("open", { uri: `spotify:${kind}:${rest[0] ?? ""}` });
        },
        goBack: () => act("go_back"),
        goForward: () => act("go_forward"),
        get location() {
            return { pathname: pathOf(now.page), search: "", hash: "" };
        },
        listen(fn) {
            pages.add(fn);
            return () => pages.delete(fn);
        },
    };
    const copy = (value) => {
        act("copy", { text: typeof value === "string" ? value : JSON.stringify(value) });
        return Promise.resolve();
    };
    const notify = (message, isError = false) => act("notify", { text: String(message), error: !!isError });
    const Keyboard = {
        KEYS: new Proxy({}, { get: (_, name) => String(name).toLowerCase().replaceAll("_", "") }),
        registerShortcut: bind,
        registerImportantShortcut: bind,
        registerIsolatedShortcut: bind,
        _deregisterShortcut: unbind,
        deregisterImportantShortcut: unbind,
    };
    const Mousetrap = { bind, unbind, trigger: (keys) => run(shortcuts.get(combo(keys)) ?? (() => {})) };
    const ready = { on: (fn) => void setTimeout(fn, 0) };
    const api = {
        Player,
        URI,
        get Queue() {
            return { track: item && { contextTrack: { uri: item.uri, uid: "", metadata: item.metadata }, provider: "context" }, nextTracks: next.map(queued), prevTracks: [] };
        },
        addToQueue: (tracks) => enqueue(tracks, false),
        showNotification: notify,
        LocalStorage: { get: storage.getItem, set: storage.setItem, remove: storage.removeItem, clear: storage.clear },
        Topbar: { Button: TopbarButton },
        Playbar: { Button: PlaybarButton, Widget: PlaybarButton },
        Menu: { Item: MenuItem, SubMenu: MenuSub },
        ContextMenu: { Item: ContextItem, SubMenu: ContextSub },
        Keyboard,
        Mousetrap,
        PopupModal: {
            display({ title = info.name, content = "" } = {}) {
                if (typeof content !== "string") pageOnly("A web element in a popup")();
                act("modal", { title: String(title), text: content });
            },
            hide: () => act("close_modal"),
        },
        SVGIcons: new Proxy({}, { get: (_, name) => String(name) }),
        CosmosAsync: { get: cosmos("GET"), post: cosmos("POST"), put: cosmos("PUT"), del: cosmos("DELETE"), patch: cosmos("PATCH") },
        Platform: {
            History,
            ClipboardAPI: { copy, paste: pageOnly("Reading the clipboard") },
            PlayerAPI: {
                resume: async () => Player.play(),
                pause: async () => Player.pause(),
                skipToNext: async () => Player.next(),
                skipToPrevious: async () => Player.back(),
                seekTo: async (ms) => act("seek", { ms: Math.max(0, Math.round(ms)) || 0 }),
                addToQueue: (tracks) => enqueue(tracks, false),
            },
        },
        Events: { platformLoaded: ready, webpackLoaded: ready },
    };
    for (const name of ["React", "ReactDOM", "ReactDOMServer", "ReactComponent", "ReactHook", "ReactQuery", "ReactFlipToolkit", "Tippy", "TippyProps", "GraphQL", "Snackbar", "Locale", "classnames", "getAudioData", "colorExtractor"])
        define(api, name, pageOnly(`Spicetify.${name}`));
    /** What only this app has. */
    const Stopify = Object.create(api);
    Stopify.version = info.version;
    Stopify.name = info.name;
    Stopify.playNext = (tracks) => enqueue(tracks, true);
    Stopify.theme = {
        /** Colors by the names of the variables in custom.css, such as { accent: "#ff8800", bgTop: "#000" }. */
        set: (colors) => act("theme", { colors: Object.fromEntries(Object.entries(colors).map(([k, v]) => [k.replace(/[A-Z]/g, (c) => "-" + c.toLowerCase()).replace(/^-+/, ""), String(v)])) }),
        reset: () => act("theme", { colors: null }),
    };
    global.Spicetify = api;
    global.Stopify = Stopify;
    global.window = global.self = global;
    global.alert = (message) => notify(message);
    global.navigator = { userAgent: `Stopify/${info.version}`, language: info.language, clipboard: { writeText: copy } };
    for (const name of ["document", "MutationObserver", "HTMLElement", "customElements"]) define(global, name, pageOnly(name));

    // ---- What the app says ---------------------------------------------------------------------
    const update = (state) => {
        const before = now;
        now = state;
        since = Date.now();
        const changed = before.item?.uri !== now.item?.uri || before.serial !== now.serial;
        item = full(now.item);
        heartbeat();
        return { before, changed };
    };
    const messages = {
        state({ state }) {
            const { before, changed } = update(state);
            if (changed) emit("songchange", Player.data);
            if (before.playing !== now.playing) emit("onplaypause", Player.data);
            if (before.page !== now.page) for (const fn of [...pages]) run(fn, History.location);
        },
        queue({ items }) {
            next = items;
        },
        click({ id }) {
            const fn = clicks.get(id);
            if (fn) run(fn);
        },
        key({ keys }) {
            const fn = shortcuts.get(keys);
            if (fn) run(fn, { key: keys, preventDefault() {}, stopPropagation() {} }, keys);
        },
        /** A menu opened: which of the items belong in it? */
        menu({ token, uris, context }) {
            const items = [];
            for (const i of songMenu)
                if (run(i.shouldAdd, uris, [], context)) items.push({ id: i.id, name: String(i.name), icon: String(i.icon ?? ""), disabled: !!i.disabled });
            send("menu", { token, items });
        },
        menu_click({ id, uris, context }) {
            for (const i of songMenu) if (i.id === id) run(i.onClick, uris, [], context);
        },
        reply({ id, value, error }) {
            const w = waiting.get(id);
            waiting.delete(id);
            if (error != null) w?.reject(new Error(error));
            else w?.resolve(value);
        },
    };
    update(info.state);
    next = info.queue;
    return { tick, dispatch: (json) => { const m = JSON.parse(json); messages[m.type]?.(m); } };
})
