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
        throw new Error(`${what} is not available: Mystify has no web page. Use Mystify.settings, Mystify.playlists, Mystify.library, Mystify.catalog, Player, Topbar, Playbar, Menu, ContextMenu, PopupModal and showNotification instead.`);
    };

    // ---- Standard Web JS polyfills for QuickJS -------------------------------------------------
    if (typeof global.DOMException !== "function") {
        class DOMException extends Error {
            constructor(message = "", name = "Error") {
                super(String(message));
                this.name = String(name);
                this.code = name === "AbortError" ? 20 : 0;
            }
        }
        global.DOMException = DOMException;
    }

    if (typeof global.structuredClone !== "function") {
        const clone = (v, seen) => {
            if (v === null || typeof v !== "object") return v;
            if (seen.has(v)) return seen.get(v);
            if (v instanceof Date) return new Date(v.getTime());
            if (v instanceof RegExp) return new RegExp(v.source, v.flags);
            if (Array.isArray(v)) {
                const out = [];
                seen.set(v, out);
                for (let i = 0; i < v.length; i++) out[i] = clone(v[i], seen);
                return out;
            }
            if (v instanceof Map) {
                const out = new Map();
                seen.set(v, out);
                v.forEach((val, k) => out.set(clone(k, seen), clone(val, seen)));
                return out;
            }
            if (v instanceof Set) {
                const out = new Set();
                seen.set(v, out);
                v.forEach((val) => out.add(clone(val, seen)));
                return out;
            }
            const out = {};
            seen.set(v, out);
            for (const [k, val] of Object.entries(v)) out[k] = clone(val, seen);
            return out;
        };
        global.structuredClone = (value) => clone(value, new WeakMap());
    }

    if (typeof global.atob !== "function" || typeof global.btoa !== "function") {
        const B64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        global.btoa = (input) => {
            const s = String(input);
            let out = "";
            for (let i = 0; i < s.length; i += 3) {
                const a = s.charCodeAt(i);
                const b = i + 1 < s.length ? s.charCodeAt(i + 1) : NaN;
                const c = i + 2 < s.length ? s.charCodeAt(i + 2) : NaN;
                if (a > 255 || b > 255 || c > 255) throw new global.DOMException("Character out of Latin1 range", "InvalidCharacterError");
                const n = (a << 16) | ((b || 0) << 8) | (c || 0);
                out += B64[(n >> 18) & 63] + B64[(n >> 12) & 63] + (Number.isNaN(b) ? "=" : B64[(n >> 6) & 63]) + (Number.isNaN(c) ? "=" : B64[n & 63]);
            }
            return out;
        };
        global.atob = (input) => {
            const s = String(input).replace(/[\t\n\f\r ]+/g, "").replace(/=+$/, "");
            if (s.length % 4 === 1) throw new global.DOMException("Invalid base64 string", "InvalidCharacterError");
            let out = "";
            for (let i = 0; i < s.length; i += 4) {
                const idx = (j) => (j < s.length ? B64.indexOf(s[j]) : 0);
                const a = idx(i), b = idx(i + 1), c = idx(i + 2), d = idx(i + 3);
                if (a < 0 || b < 0 || c < 0 || d < 0) throw new global.DOMException("Invalid base64 character", "InvalidCharacterError");
                const n = (a << 18) | (b << 12) | (c << 6) | d;
                out += String.fromCharCode((n >> 16) & 255);
                if (i + 2 < s.length) out += String.fromCharCode((n >> 8) & 255);
                if (i + 3 < s.length) out += String.fromCharCode(n & 255);
            }
            return out;
        };
    }

    if (typeof global.URLSearchParams !== "function") {
        const enc = (s) => encodeURIComponent(String(s)).replace(/%20/g, "+");
        const dec = (s) => decodeURIComponent(String(s).replace(/\+/g, " "));
        class URLSearchParams {
            #list = [];
            #onChange = null;
            constructor(init = "", onChange = null) {
                this.#onChange = onChange;
                if (typeof init === "string") {
                    const s = init.startsWith("?") ? init.slice(1) : init;
                    if (s) {
                        for (const part of s.split("&")) {
                            if (!part) continue;
                            const eq = part.indexOf("=");
                            const k = eq < 0 ? part : part.slice(0, eq);
                            const v = eq < 0 ? "" : part.slice(eq + 1);
                            this.#list.push([dec(k), dec(v)]);
                        }
                    }
                } else if (init instanceof URLSearchParams) {
                    for (const [k, v] of init) this.#list.push([k, v]);
                } else if (Array.isArray(init)) {
                    for (const pair of init) this.#list.push([String(pair[0]), String(pair[1])]);
                } else if (init && typeof init === "object") {
                    for (const [k, v] of Object.entries(init)) this.#list.push([String(k), String(v)]);
                }
            }
            #notify() {
                this.#onChange?.(this.toString());
            }
            get size() {
                return this.#list.length;
            }
            append(name, value) {
                this.#list.push([String(name), String(value)]);
                this.#notify();
            }
            delete(name) {
                const key = String(name);
                this.#list = this.#list.filter(([k]) => k !== key);
                this.#notify();
            }
            get(name) {
                const key = String(name);
                const found = this.#list.find(([k]) => k === key);
                return found ? found[1] : null;
            }
            getAll(name) {
                const key = String(name);
                return this.#list.filter(([k]) => k === key).map(([, v]) => v);
            }
            has(name) {
                const key = String(name);
                return this.#list.some(([k]) => k === key);
            }
            set(name, value) {
                const key = String(name);
                const val = String(value);
                let set = false;
                this.#list = this.#list.filter(([k]) => {
                    if (k !== key) return true;
                    if (!set) {
                        set = true;
                        return true;
                    }
                    return false;
                });
                if (set) {
                    for (const pair of this.#list) if (pair[0] === key) { pair[1] = val; break; }
                } else {
                    this.#list.push([key, val]);
                }
                this.#notify();
            }
            sort() {
                this.#list.sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0));
                this.#notify();
            }
            entries() {
                return this.#list[Symbol.iterator]();
            }
            keys() {
                return this.#list.map(([k]) => k)[Symbol.iterator]();
            }
            values() {
                return this.#list.map(([, v]) => v)[Symbol.iterator]();
            }
            forEach(fn, thisArg) {
                for (const [k, v] of this.#list) fn.call(thisArg, v, k, this);
            }
            toString() {
                return this.#list.map(([k, v]) => `${enc(k)}=${enc(v)}`).join("&");
            }
            [Symbol.iterator]() {
                return this.entries();
            }
        }
        global.URLSearchParams = URLSearchParams;
    }

    if (typeof global.URL !== "function") {
        class URL {
            #search = "";
            #params;
            constructor(input, base) {
                let raw = String(input);
                if (base !== undefined) {
                    const b = base instanceof URL ? base : new URL(base);
                    if (/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(raw)) {
                        // already absolute
                    } else if (raw.startsWith("//")) {
                        raw = `${b.protocol}${raw}`;
                    } else if (raw.startsWith("/")) {
                        raw = `${b.origin}${raw}`;
                    } else {
                        const dir = b.pathname.replace(/[^/]*$/, "");
                        raw = `${b.origin}${dir}${raw}`;
                    }
                }
                const m = /^([a-zA-Z][a-zA-Z0-9+.-]*:)\/\/([^/?#]*)([^?#]*)(\?[^#]*)?(#.*)?$/.exec(raw);
                if (!m) throw new TypeError(`Invalid URL: ${raw}`);
                this.protocol = m[1].toLowerCase();
                const authority = m[2];
                const at = authority.lastIndexOf("@");
                const hostport = at >= 0 ? authority.slice(at + 1) : authority;
                const colon = hostport.startsWith("[") ? hostport.indexOf("]:") : hostport.lastIndexOf(":");
                if (colon >= 0) {
                    const split = hostport.startsWith("[") ? colon + 1 : colon;
                    this.hostname = hostport.slice(0, split).toLowerCase();
                    this.port = hostport.slice(split + 1);
                } else {
                    this.hostname = hostport.toLowerCase();
                    this.port = "";
                }
                this.host = this.port ? `${this.hostname}:${this.port}` : this.hostname;
                this.origin = `${this.protocol}//${this.host}`;
                this.pathname = m[3] || "/";
                this.#search = m[4] || "";
                this.hash = m[5] || "";
                this.#params = new global.URLSearchParams(this.#search, (qs) => {
                    this.#search = qs ? `?${qs}` : "";
                });
            }
            get search() {
                return this.#search;
            }
            set search(v) {
                const s = String(v ?? "");
                this.#search = s ? (s.startsWith("?") ? s : `?${s}`) : "";
                this.#params = new global.URLSearchParams(this.#search, (qs) => {
                    this.#search = qs ? `?${qs}` : "";
                });
            }
            get searchParams() {
                return this.#params;
            }
            get href() {
                return `${this.origin}${this.pathname}${this.#search}${this.hash}`;
            }
            toString() {
                return this.href;
            }
            toJSON() {
                return this.href;
            }
        }
        global.URL = URL;
    }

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

    if (typeof global.AbortController !== "function") {
        class AbortSignal {
            #listeners = new Set();
            aborted = false;
            reason = undefined;
            onabort = null;
            addEventListener(type, fn, opts) {
                if (type !== "abort" || typeof fn !== "function") return;
                if (this.aborted) {
                    if (opts?.once) run(fn, { type: "abort", target: this });
                    return;
                }
                this.#listeners.add({ fn, once: !!opts?.once });
            }
            removeEventListener(type, fn) {
                if (type !== "abort") return;
                for (const entry of this.#listeners) if (entry.fn === fn) this.#listeners.delete(entry);
            }
            throwIfAborted() {
                if (this.aborted) throw this.reason;
            }
            _abort(reason) {
                if (this.aborted) return;
                this.aborted = true;
                this.reason = reason !== undefined ? reason : new global.DOMException("The operation was aborted.", "AbortError");
                const ev = { type: "abort", target: this };
                if (typeof this.onabort === "function") run(this.onabort, ev);
                for (const entry of [...this.#listeners]) {
                    if (entry.once) this.#listeners.delete(entry);
                    run(entry.fn, ev);
                }
            }
            static abort(reason) {
                const s = new AbortSignal();
                s._abort(reason);
                return s;
            }
            static timeout(ms) {
                const s = new AbortSignal();
                setTimeout(() => s._abort(new global.DOMException("The operation timed out.", "TimeoutError")), ms);
                return s;
            }
        }
        class AbortController {
            signal = new AbortSignal();
            abort(reason) {
                this.signal._abort(reason);
            }
        }
        global.AbortSignal = AbortSignal;
        global.AbortController = AbortController;
    }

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

    // ---- Simple event emitter helper -----------------------------------------------------------
    const makeEmitter = () => {
        const map = new Map();
        const add = (type, fn) => {
            if (typeof fn !== "function") throw new TypeError("A listener needs a function");
            if (!map.has(type)) map.set(type, new Set());
            map.get(type).add(fn);
        };
        const remove = (type, fn) => void map.get(type)?.delete(fn);
        return {
            api: { addListener: add, removeListener: remove, addEventListener: add, removeEventListener: remove },
            emit: (type, data) => {
                const ev = { type, data };
                for (const fn of [...(map.get(type) ?? [])]) run(fn, ev);
            },
        };
    };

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

    // ---- Native Extension Settings -------------------------------------------------------------
    const SETTINGS_KEY = "__stopify_settings__";
    let settingsValues = {};
    const settingsChangeListeners = new Set();
    const settingsActionListeners = new Set();
    const loadSavedSettings = () => {
        try {
            const raw = storage.getItem(SETTINGS_KEY);
            const parsed = raw ? JSON.parse(raw) : {};
            return parsed && typeof parsed === "object" && !Array.isArray(parsed) ? parsed : {};
        } catch {
            return {};
        }
    };
    const saveSettings = () => {
        storage.setItem(SETTINGS_KEY, JSON.stringify(settingsValues));
    };
    const settingsApi = {
        define(fields) {
            if (!Array.isArray(fields)) throw new TypeError("Mystify.settings.define expects an array of fields");
            const saved = loadSavedSettings();
            settingsValues = { ...saved };
            const normalized = fields.map((f, idx) => {
                const kind = String(f?.type ?? "info").toLowerCase();
                const id = String(f?.id ?? `${kind}_${idx}`);
                let value = Object.hasOwn(settingsValues, id) ? settingsValues[id] : f?.default;
                if (value === undefined) {
                    if (kind === "toggle") value = false;
                    else if (kind === "number") value = Number(f?.min ?? 0);
                    else if (kind === "select") value = String(f?.options?.[0]?.value ?? f?.options?.[0] ?? "");
                    else if (kind === "info") value = String(f?.text ?? f?.value ?? "");
                    else value = "";
                }
                if (kind !== "section" && kind !== "button" && kind !== "info") {
                    settingsValues[id] = value;
                }
                const options = Array.isArray(f?.options)
                    ? f.options.map((o) => (typeof o === "object" && o !== null ? { value: String(o.value), label: String(o.label ?? o.value) } : { value: String(o), label: String(o) }))
                    : [];
                return {
                    id,
                    type: kind,
                    label: String(f?.label ?? ""),
                    description: String(f?.description ?? ""),
                    placeholder: String(f?.placeholder ?? ""),
                    icon: String(f?.icon ?? ""),
                    options,
                    min: f?.min != null ? Number(f.min) : null,
                    max: f?.max != null ? Number(f.max) : null,
                    step: f?.step != null ? Number(f.step) : null,
                    value: value ?? null,
                    disabled: !!f?.disabled,
                };
            });
            saveSettings();
            send("settings_schema", { fields: normalized });
            return { ...settingsValues };
        },
        get(id) {
            return settingsValues[String(id)];
        },
        getAll() {
            return { ...settingsValues };
        },
        set(id, value) {
            const key = String(id);
            settingsValues[key] = value;
            saveSettings();
            send("settings_value", { id: key, value: value ?? null });
            const snapshot = { ...settingsValues };
            for (const fn of [...settingsChangeListeners]) run(fn, key, value, snapshot);
        },
        setInfo(id, text) {
            send("settings_value", { id: String(id), value: String(text ?? "") });
        },
        onChange(fn) {
            if (typeof fn !== "function") throw new TypeError("A listener needs a function");
            settingsChangeListeners.add(fn);
            return () => settingsChangeListeners.delete(fn);
        },
        onAction(fn) {
            if (typeof fn !== "function") throw new TypeError("A listener needs a function");
            settingsActionListeners.add(fn);
            return () => settingsActionListeners.delete(fn);
        },
    };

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
        const { method = "GET", headers = {}, body, signal } = options;
        if (signal?.aborted) throw signal.reason ?? new global.DOMException("The operation was aborted.", "AbortError");
        if (body != null && typeof body !== "string") throw new TypeError("The body of a request has to be a string");
        const req = request("fetch", { url: String(url), method: String(method).toUpperCase(), headers: [...new Headers(headers)], body: body ?? null });
        const r = await (signal
            ? new Promise((resolve, reject) => {
                  const onAbort = () => reject(signal.reason ?? new global.DOMException("The operation was aborted.", "AbortError"));
                  signal.addEventListener("abort", onAbort, { once: true });
                  req.then(
                      (val) => {
                          signal.removeEventListener("abort", onAbort);
                          resolve(val);
                      },
                      (err) => {
                          signal.removeEventListener("abort", onAbort);
                          reject(err);
                      }
                  );
              })
            : req);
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
            throw new Error(`${url} needs your Spotify account, which Mystify does not share with extensions. Use Spicetify.Platform.PlaylistAPI / RootlistAPI / LibraryAPI or Mystify.playlists / library / catalog instead.`);
        const r = await fetch(url, { method, headers: { ...(body ? { "content-type": "application/json" } : {}), ...headers }, body: body ? (typeof body === "string" ? body : JSON.stringify(body)) : undefined });
        const raw = await r.text();
        try {
            return JSON.parse(raw);
        } catch {
            return raw;
        }
    };

    // ---- Spotify Rootlist, Playlist, Library & Catalog APIs ------------------------------------
    const libraryEvents = makeEmitter();
    const playlistEvents = makeEmitter();
    const curationEvents = makeEmitter();

    const positionFromOpts = (opts) => {
        if (!opts || typeof opts !== "object") return { position: null, anchor: null };
        if (opts.before !== undefined) {
            const a = typeof opts.before === "object" && opts.before ? opts.before.uid ?? opts.before.uri ?? "" : String(opts.before);
            return { position: "before", anchor: a };
        }
        if (opts.after !== undefined) {
            const a = typeof opts.after === "object" && opts.after ? opts.after.uid ?? opts.after.uri ?? "" : String(opts.after);
            return { position: "after", anchor: a };
        }
        if (opts.position !== undefined) {
            return { position: String(opts.position), anchor: opts.anchor != null ? String(opts.anchor) : null };
        }
        return { position: null, anchor: null };
    };

    const normalizeUrisArg = (arg) => {
        if (Array.isArray(arg)) return arg.map(text);
        if (arg && typeof arg === "object" && Array.isArray(arg.uris)) return arg.uris.map(text);
        if (arg != null) return [text(arg)];
        return [];
    };

    const RootlistAPI = {
        getContents: () => request("rootlist_contents", {}),
        createPlaylist: async (name, opts = {}) => {
            const pos = positionFromOpts(opts);
            const res = await request("create_playlist", {
                name: String(name ?? ""),
                description: opts?.description != null ? String(opts.description) : null,
                public: typeof opts?.public === "boolean" ? opts.public : null,
                ...pos,
            });
            return res?.uri ?? res;
        },
        createFolder: async (name, opts = {}) => {
            const pos = positionFromOpts(opts);
            const res = await request("create_folder", { name: String(name ?? ""), ...pos });
            return res?.uri ?? res;
        },
        renameFolder: (uri, name) => request("rename_folder", { uri: text(uri), name: String(name ?? "") }),
        remove: (uris) => request("remove_from_rootlist", { uris: normalizeUrisArg(uris) }),
        move: (uris, opts = {}) => {
            const pos = positionFromOpts(opts);
            return request("move_in_rootlist", { uris: normalizeUrisArg(uris), position: pos.position ?? "top", anchor: pos.anchor });
        },
    };

    const PlaylistAPI = {
        getContents: (uri, opts = {}) =>
            request("playlist_contents", {
                uri: text(uri),
                offset: Math.max(0, Number(opts?.offset) || 0),
                limit: Math.max(0, Number(opts?.limit) || 500),
            }),
        getMetadata: async (uri) => {
            const data = await request("playlist_contents", { uri: text(uri), offset: 0, limit: 1 });
            const { items, offset, limit, ...meta } = data;
            return meta;
        },
        getPlaylist: async (uri, opts = {}) => {
            const data = await request("playlist_contents", {
                uri: text(uri),
                offset: Math.max(0, Number(opts?.offset) || 0),
                limit: Math.max(0, Number(opts?.limit) || 500),
            });
            const { items, offset, limit, totalLength, unfilteredTotalLength, ...metadata } = data;
            return { metadata, contents: { items, offset, limit, totalLength, unfilteredTotalLength } };
        },
        add: (uri, uris, opts = {}) => {
            const pos = positionFromOpts(opts);
            return request("playlist_add", { uri: text(uri), uris: normalizeUrisArg(uris), ...pos });
        },
        remove: (uri, items) => {
            const list = (Array.isArray(items) ? items : items?.uids ? items.uids.map((uid) => ({ uid })) : [items]).map((x) =>
                typeof x === "string" ? { uri: x, uid: "" } : { uri: x?.uri ? text(x.uri) : "", uid: String(x?.uid ?? "") }
            );
            return request("playlist_remove", { uri: text(uri), items: list });
        },
        move: (uri, uids, opts = {}) => {
            const pos = positionFromOpts(opts);
            const list = [uids].flat().map((u) => (typeof u === "object" && u ? String(u.uid ?? "") : String(u)));
            return request("playlist_move", { uri: text(uri), uids: list, position: pos.position ?? "bottom", anchor: pos.anchor });
        },
        updateDetails: (uri, details = {}) =>
            request("playlist_update", {
                uri: text(uri),
                name: details?.name != null ? String(details.name) : null,
                description: details?.description != null ? String(details.description) : null,
            }),
        resync: (uri) => request("playlist_resync", { uri: text(uri) }),
        getEvents: () => playlistEvents.api,
    };

    const LibraryAPI = {
        getTracks: (opts = {}) =>
            request("library_tracks", {
                offset: Math.max(0, Number(opts?.offset) || 0),
                limit: Math.max(0, Number(opts?.limit) || 500),
                sort_field: opts?.sort?.field ? String(opts.sort.field) : null,
                sort_order: opts?.sort?.order ? String(opts.sort.order) : null,
            }),
        contains: (...args) => {
            const uris = args.flat().map(text);
            return request("library_contains", { uris });
        },
        add: (arg) => request("library_modify", { uris: normalizeUrisArg(arg), add: true }),
        remove: (arg) => request("library_modify", { uris: normalizeUrisArg(arg), add: false }),
        getEvents: () => libraryEvents.api,
    };

    const CurationAPI = {
        getEvents: () => curationEvents.api,
    };

    // ---- Interactive Modals --------------------------------------------------------------------
    const modalCallbacks = new Map();
    const showModal = ({ title = info.name, content = "", text: bodyText, sections = [], buttons = [], progress: prog = null } = {}) => {
        if (content !== undefined && content !== null && typeof content !== "string") pageOnly("A web element in a popup")();
        modalCallbacks.clear();
        const wireButtons = Array.isArray(buttons)
            ? buttons.map((b, i) => {
                  const id = String(b?.id ?? `btn_${i}`);
                  if (typeof b?.onClick === "function") modalCallbacks.set(id, b.onClick);
                  return { id, label: String(b?.label ?? "OK"), primary: !!b?.primary, danger: !!b?.danger, disabled: !!b?.disabled };
              })
            : [];
        const wireSections = Array.isArray(sections)
            ? sections.map((s) => ({
                  heading: String(s?.heading ?? ""),
                  text: String(s?.text ?? ""),
                  items: Array.isArray(s?.items) ? s.items.map((x) => String(x)) : [],
              }))
            : [];
        act("modal", {
            title: String(title ?? info.name),
            text: String(bodyText ?? content ?? ""),
            sections: wireSections,
            buttons: wireButtons,
            progress: typeof prog === "number" && Number.isFinite(prog) ? Math.min(Math.max(prog, 0), 1) : null,
        });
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
            display: showModal,
            hide: () => {
                modalCallbacks.clear();
                act("close_modal");
            },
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
            RootlistAPI,
            PlaylistAPI,
            LibraryAPI,
            CurationAPI,
        },
        Events: { platformLoaded: ready, webpackLoaded: ready },
    };
    for (const name of ["React", "ReactDOM", "ReactDOMServer", "ReactComponent", "ReactHook", "ReactQuery", "ReactFlipToolkit", "Tippy", "TippyProps", "GraphQL", "Snackbar", "Locale", "classnames", "getAudioData", "colorExtractor"])
        define(api, name, pageOnly(`Spicetify.${name}`));

    /** What only this app has. */
    const Mystify = Object.create(api);
    Mystify.version = info.version;
    Mystify.name = info.name;
    Mystify.playNext = (tracks) => enqueue(tracks, true);
    Mystify.theme = {
        /** Colors by the names of the variables in custom.css, such as { accent: "#ff8800", bgTop: "#000" }. */
        set: (colors) => act("theme", { colors: Object.fromEntries(Object.entries(colors).map(([k, v]) => [k.replace(/[A-Z]/g, (c) => "-" + c.toLowerCase()).replace(/^-+/, ""), String(v)])) }),
        reset: () => act("theme", { colors: null }),
    };
    Mystify.settings = settingsApi;
    Mystify.ui = {
        showModal,
        closeModal: () => {
            modalCallbacks.clear();
            act("close_modal");
        },
    };
    Mystify.playlists = {
        list: async () => {
            const root = await RootlistAPI.getContents();
            const out = [];
            const walk = (items) => {
                for (const it of items ?? []) {
                    if (it.type === "folder") walk(it.items);
                    else if (it.type === "playlist") out.push(it);
                }
            };
            walk(root?.items);
            return out;
        },
        tree: () => RootlistAPI.getContents(),
        get: (uri, opts) => PlaylistAPI.getContents(uri, opts),
        getMetadata: (uri) => PlaylistAPI.getMetadata(uri),
        create: (name, opts) => RootlistAPI.createPlaylist(name, opts),
        createFolder: (name, opts) => RootlistAPI.createFolder(name, opts),
        renameFolder: (uri, name) => RootlistAPI.renameFolder(uri, name),
        delete: (uri) => RootlistAPI.remove([uri]),
        add: (uri, uris, opts) => PlaylistAPI.add(uri, uris, opts),
        remove: (uri, items) => PlaylistAPI.remove(uri, items),
        move: (uri, uids, opts) => PlaylistAPI.move(uri, uids, opts),
        update: (uri, details) => PlaylistAPI.updateDetails(uri, details),
        resync: (uri) => PlaylistAPI.resync(uri),
        onChange: (fn) => {
            playlistEvents.api.addListener("operation_complete", fn);
            return () => playlistEvents.api.removeListener("operation_complete", fn);
        },
    };
    Mystify.library = {
        getTracks: (opts) => LibraryAPI.getTracks(opts),
        contains: (uris) => LibraryAPI.contains(uris),
        like: (uris) => LibraryAPI.add({ uris: normalizeUrisArg(uris) }),
        unlike: (uris) => LibraryAPI.remove({ uris: normalizeUrisArg(uris) }),
        onChange: (fn) => {
            libraryEvents.api.addListener("operation_complete", fn);
            return () => libraryEvents.api.removeListener("operation_complete", fn);
        },
    };
    Mystify.catalog = {
        getTracks: (uris) => request("catalog_tracks", { uris: normalizeUrisArg(uris) }),
        getAlbum: (uri) => request("catalog_album", { uri: text(uri) }),
        getArtist: (uri) => request("catalog_artist", { uri: text(uri) }),
        search: (query, opts = {}) => request("catalog_search", { query: String(query ?? ""), limit: opts?.limit != null ? Number(opts.limit) : null }),
        getTempos: (uris) => request("catalog_tempos", { uris: normalizeUrisArg(uris) }),
        getProfile: () => request("profile", {}),
    };

    global.Spicetify = api;
    global.Mystify = Mystify;
    // Preserve the API and settings of extensions installed before the rename.
    global.Stopify = Mystify;
    global.window = global.self = global;
    global.alert = (message) => notify(message);
    global.navigator = { userAgent: `Mystify/${info.version}`, language: info.language, clipboard: { writeText: copy } };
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
        settings_change({ id, value }) {
            settingsValues[id] = value;
            saveSettings();
            const snapshot = { ...settingsValues };
            for (const fn of [...settingsChangeListeners]) run(fn, id, value, snapshot);
        },
        settings_action({ id }) {
            for (const fn of [...settingsActionListeners]) run(fn, id);
        },
        modal_action({ id }) {
            const fn = modalCallbacks.get(id);
            if (fn) run(fn);
        },
        library_event({ operation, uris }) {
            const list = Array.isArray(uris) ? uris : [];
            libraryEvents.emit("operation_complete", { operation, uris: list, error: null });
            libraryEvents.emit("update", { operation, uris: list });
            const add = operation === "add";
            for (const uri of list) {
                curationEvents.emit("operation_complete", {
                    curatedItemUri: uri,
                    addedCurationContextUris: add ? ["spotify:collection:tracks"] : [],
                    removedCurationContextUris: add ? [] : ["spotify:collection:tracks"],
                    error: null,
                });
            }
        },
        playlist_event({ uri, operation, uris }) {
            const list = Array.isArray(uris) ? uris : [];
            playlistEvents.emit("operation_complete", { uri, operation, uris: list, items: list.map((u) => ({ uri: u })), error: null });
            playlistEvents.emit("update", { uri, operation, uris: list });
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
