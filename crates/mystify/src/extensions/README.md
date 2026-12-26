# Mystify extensions

An extension is one JavaScript file. Put it in this folder, drop it on the window, or click **Add
extension…** in **Settings → Extensions**, then turn it on. Save the file and it starts again with
your changes.

```js
// @name Skip short songs
// @description Goes on when a song is shorter than a minute.
// @about Watches track changes and automatically skips short intros, skits, or interludes under 60 seconds.
// @icon SkipForward
// @category Playback, Filter
// @example Automatic skipping: Enable the extension and play any album with short skits.
// @image preview.png
// @version 1.0
// @author You

Spicetify.Player.addEventListener("songchange", () => {
    if (Spicetify.Player.getDuration() < 60_000) Spicetify.Player.next();
});
```

Optional header comments shown in the **Extensions** tab: `@about` (full multi-paragraph description, may be repeated), `@icon` (icon name), `@category` / `@tags` (comma-separated badges), `@image` / `@screenshot` (public `https://` image URL or filename in the extensions folder), `@example` / `@usage` (one or more usage examples, formatted as `Title: details` or plain text), and `@homepage` (`https://` URL).

What `console.log` prints and every error lands in `../extension-data/<file>.log` (you can also
open it directly from **Settings → Extensions → View log**). What an extension stores is next to it.

## Permissions

Add one or more `// @permission` lines at the top of the file to declare what the extension needs:

| Permission | What it allows |
|---|---|
| `// @permission network` | `fetch()` and `CosmosAsync` to public `https://` addresses (never your local network or Spotify tokens). |
| `// @permission library` | Reading playlists, folders, Liked Songs, catalog metadata (tracks, albums, artists, search, tempos), profile info, and watching library/playlist events. |
| `// @permission playlists` | Creating/editing/removing playlists and folders, adding/removing/moving playlist tracks, and liking/unliking songs (also implies `library` read access). |

You can combine permissions on one line: `// @permission network, library, playlists`.

## Extensions made for Spicetify

The interface has the names of Spicetify's, so extensions that control the player, the queue,
playlists, Liked Songs, menus, or shortcuts can run as they are, or with small changes. Mystify is
not a web page, though: there is no `document`, no HTML and CSS, no React, and no Spotify-internal
modules. Use `Mystify.settings` for native extension settings in **Settings → Extensions**, and
`PopupModal.display` / `Mystify.ui.showModal` for native interactive dialogs.

## What there is

`Spicetify` and `Mystify` are the same, except for what is marked with a star, which only `Mystify` has.

| | |
|---|---|
| `Player.data` | The song (`item`), its `context`, `nextItems`, `isPaused`, `shuffle`, `repeat`. `null` without a song. `item.color` is the color of the cover. |
| `Player.addEventListener(type, fn)` | `songchange`, `onplaypause`, `onprogress` (`event.data` is in milliseconds). `removeEventListener` as well. |
| `Player.play()` `pause()` `togglePlay()` `next()` `back()` `isPlaying()` | |
| `Player.seek(to)` | Up to 1 is a part of the song, more are milliseconds. Also `skipForward(ms)`, `skipBack(ms)`. |
| `Player.getProgress()` `getProgressPercent()` `getDuration()` `formatTime(ms)` | |
| `Player.getVolume()` `setVolume(0…1)` `toggleMute()` `getMute()` `setMute(on)` | |
| `Player.getShuffle()` `setShuffle(on)` `getRepeat()` `setRepeat(0, 1 or 2)` | 1 repeats everything, 2 the song. |
| `Player.getHeart()` `setHeart(on)` `toggleHeart()` | Liked Songs. |
| `Player.playUri(uri)` | A song, album, playlist, artist or episode. |
| `Queue`, `addToQueue([{ uri }])`, `Mystify.playNext(uris)`* | The next 50 songs, and adding to them. |
| `Platform.RootlistAPI` | `getContents()`, `createPlaylist(name, opts)`, `createFolder(name, opts)`, `renameFolder(uri, name)`, `remove(uris)`, `move(uris, opts)`. Needs `library` / `playlists`. |
| `Platform.PlaylistAPI` | `getContents(uri, opts)`, `getMetadata(uri)`, `getPlaylist(uri, opts)`, `add(uri, uris, opts)`, `remove(uri, items)`, `move(uri, uids, opts)`, `updateDetails(uri, details)`, `resync(uri)`, `getEvents()`. Needs `library` / `playlists`. |
| `Platform.LibraryAPI` & `CurationAPI` | `getTracks(opts)`, `contains(...uris)`, `add({ uris })`, `remove({ uris })`, `getEvents()`. Needs `library` / `playlists`. |
| `Mystify.playlists`* | `list()`, `tree()`, `get(uri, opts)`, `getMetadata(uri)`, `create(name, opts)`, `createFolder(name, opts)`, `renameFolder(uri, name)`, `delete(uri)`, `add(uri, uris, opts)`, `remove(uri, items)`, `move(uri, uids, opts)`, `update(uri, details)`, `resync(uri)`, `onChange(fn)`. |
| `Mystify.library`* | `getTracks(opts)`, `contains(uris)`, `like(uris)`, `unlike(uris)`, `onChange(fn)`. |
| `Mystify.catalog`* | `getTracks(uris)`, `getAlbum(uri)` (includes `label`, `year`), `getArtist(uri)` (includes `bio`, `topCities`, `editorialPlaylists`), `search(query, opts)`, `getTempos(uris)`, `getProfile()`. Needs `library`. |
| `Mystify.settings`* | Native settings in **Settings → Extensions**: `define(fields)`, `get(id)`, `getAll()`, `set(id, value)`, `setInfo(id, text)`, `onChange(fn)`, `onAction(fn)`. Field types: `section`, `info`, `toggle`, `text`, `secret`, `select`, `number`, `playlist`, `button`. |
| `Mystify.ui.showModal({...})`*, `PopupModal.display({...})`, `hide()` | Native modal with `title`, `text`/`content`, optional `sections: [{ heading, text, items }]`, `progress` (`0…1`), and `buttons: [{ id, label, primary, danger, onClick }]`. |
| `showNotification(text, isError)` | |
| `new Topbar.Button(label, icon, onClick, disabled)` | In the menu of the player, and at the top of the Spotify version. |
| `new Playbar.Button(label, icon, onClick, disabled, active)` | In the menu of the player. |
| `new Menu.Item(name, checked, onClick, icon).register()` | In the same menu. `setState(checked)`, `setName(name)`. |
| `new ContextMenu.Item(name, onClick(uris), shouldAdd(uris), icon).register()` | In the menus of songs, albums, artists and playlists. |
| `Keyboard.registerShortcut("ctrl+shift+k", fn)`, `Mousetrap.bind(…)` | Shortcuts of the app come first. |
| `LocalStorage.get/set/remove/clear`, `localStorage` | Up to 8 MB for each extension. |
| `Platform.History.push("/album/…")`, `goBack()`, `goForward()`, `listen(fn)` | |
| `Platform.ClipboardAPI.copy(text)` | |
| `URI.fromString(…)`, `URI.isTrack(uri)`, … | |
| `Mystify.theme.set({ accent: "#ff8800", bgTop: "#000" })`*, `theme.reset()`* | The names are those of the variables of a [theme](https://github.com/Angelydapeely56/Mystify/blob/main/docs/themes.md#variables), such as `--bg-top`. Sizes work as well: `{ buttonRadius: "6px" }`. |
| `fetch(url, { method, headers, body, signal })`, `CosmosAsync.get(url)` | Needs `// @permission network`. |
| `URL`, `URLSearchParams`, `AbortController`, `structuredClone`, `DOMException`, `atob`/`btoa`, `setTimeout`, `setInterval`, `console`, `Promise`, `async`/`await` | |

Icons go by name: `Heart`, `Star`, `Clock`, `Pin`, `Music`, `Queue`, `Palette`, `Sparkles`, `Flash`,
`Download`, `Link`, `Search`, `Gear` and so on, or by the names in `Spicetify.SVGIcons`.

## Limits

An extension runs on its own, apart from the app and from other extensions. It cannot read files,
start programs or see your Spotify login token. It reaches the internet only with `network`
permission, only over `https://`, and never your local network. It reads or edits your Spotify
library/playlists only with `library`/`playlists` permissions through Mystify's native bridge. It
may use 128 MB of memory and 8 MB of storage, and one that is busy for more than two seconds at a
time is stopped. The menu of the player has room for the first ten buttons.
