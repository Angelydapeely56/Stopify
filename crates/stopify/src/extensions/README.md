# Stopify extensions

An extension is one JavaScript file. Put it in this folder, or drop it on the window, then turn it
on in **Settings → Extensions**. Save the file and it starts again with your changes.

```js
// @name Skip short songs
// @description Goes on when a song is shorter than a minute.
// @version 1.0
// @author You

Spicetify.Player.addEventListener("songchange", () => {
    if (Spicetify.Player.getDuration() < 60_000) Spicetify.Player.next();
});
```

What `console.log` prints and every error lands in `../extension-data/<file>.log`. What an
extension stores is next to it.

## Extensions made for Spicetify

The interface has the names of Spicetify's, so extensions that only control the player, the queue,
menus or shortcuts can run as they are, or with small changes. Stopify is not a web page, though:
there is no `document`, no HTML and CSS, no React, and no Spotify-internal modules. Extensions that
build their own web elements stop with a message that says so.

## What there is

`Spicetify` and `Stopify` are the same, except for what is marked with a star, which only `Stopify` has.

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
| `Queue`, `addToQueue([{ uri }])`, `Stopify.playNext(uris)`* | The next 50 songs, and adding to them. |
| `showNotification(text, isError)` | |
| `new Topbar.Button(label, icon, onClick, disabled)` | In the menu of the player, and at the top of the Spotify version. |
| `new Playbar.Button(label, icon, onClick, disabled, active)` | In the menu of the player. |
| `new Menu.Item(name, checked, onClick, icon).register()` | In the same menu. `setState(checked)`, `setName(name)`. |
| `new ContextMenu.Item(name, onClick(uris), shouldAdd(uris), icon).register()` | In the menus of songs, albums, artists and playlists. |
| `Keyboard.registerShortcut("ctrl+shift+k", fn)`, `Mousetrap.bind(…)` | Shortcuts of the app come first. |
| `PopupModal.display({ title, content })`, `hide()` | `content` is text. |
| `LocalStorage.get/set/remove/clear`, `localStorage` | Up to 1 MB for each extension. |
| `Platform.History.push("/album/…")`, `goBack()`, `goForward()`, `listen(fn)` | |
| `Platform.ClipboardAPI.copy(text)` | |
| `URI.fromString(…)`, `URI.isTrack(uri)`, … | |
| `Stopify.theme.set({ accent: "#ff8800", bgTop: "#000" })`*, `theme.reset()`* | The names are those of the variables in `custom.css`, such as `--bg-top`. |
| `fetch(url, { method, headers, body })`, `CosmosAsync.get(url)` | Needs the line `// @permission network`. |
| `setTimeout`, `setInterval`, `console`, `Promise`, `async`/`await` | |

Icons go by name: `Heart`, `Star`, `Clock`, `Pin`, `Music`, `Queue`, `Palette`, `Sparkles`, `Flash`,
`Download`, `Link`, `Search`, `Gear` and so on, or by the names in `Spicetify.SVGIcons`.

## Limits

An extension runs on its own, apart from the app and from other extensions. It cannot read files, start programs or see
your Spotify login. It reaches the internet only with permission, only over `https://`, and never
your local network. It may use 64 MB of memory, and one that is busy for more than two seconds at a
time is stopped. The menu of the player has room for the first ten buttons.
