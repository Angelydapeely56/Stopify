# Write an extension

An extension is one `.js` file. This guide builds one step by step. For every function there is, see
the [extension reference](../crates/stopify/src/extensions/README.md).

## Your first extension

1. Open **Settings → Extensions** in Stopify and choose **Open folder**.
2. Create a file there named `hello.js` with this in it:

   ```js
   // @name Hello
   // @description Says which song starts.
   // @permission none

   Stopify.Player.addEventListener("songchange", () => {
       const song = Stopify.Player.data?.item;
       if (song) Stopify.showNotification(`Now playing: ${song.name}`);
   });
   ```

3. Open the **Extensions** tab, find **Hello** and turn it on.
4. Skip to another song. Stopify shows its name.

Save the file again and the extension restarts with your changes.

## Let listeners change something

`Stopify.settings.define` adds settings to the page of your extension. Stopify draws them and
remembers what was chosen.

```js
Stopify.settings.define([
    { id: "seconds", type: "number", label: "Shortest song, in seconds", min: 10, max: 180, step: 10, default: 60 },
]);

const shortest = Stopify.settings.get("seconds");
```

The field types are `section`, `info`, `toggle`, `text`, `secret`, `select`, `number`, `playlist`
and `button`.

## Ask for permission

Controlling the player needs no permission. For anything below, add a line at the top of the file:

| Line | What it allows |
| --- | --- |
| `// @permission library` | Read playlists, Liked Songs, albums, artists and search |
| `// @permission playlists` | Change playlists and Liked Songs. Includes `library` |
| `// @permission network` | Reach public `https://` addresses |

Write `// @permission none` if you need none of them. Without any such line, Stopify guesses from
your code. Ask only for what you use, because listeners see it before they turn the extension on.

Calls to the library and the internet can fail, so put them in `try` and `catch`:

```js
try {
    await Stopify.playlists.add(target, [song.uri]);
} catch (e) {
    Stopify.showNotification(e.message, true);
}
```

## Complete examples

Download one, drop it on the Stopify window and turn it on.

| File | Shows how to |
| --- | --- |
| [skip-short-songs.js](examples/skip-short-songs.js) | React to a new song and read a setting |
| [copy-link.js](examples/copy-link.js) | Add an entry to the menus of songs, albums, artists and playlists |
| [save-to-playlist.js](examples/save-to-playlist.js) | Add a button and change a playlist |

Three more come with the app: [Skip explicit songs](../crates/stopify/src/extensions/examples/skip-explicit.js),
[Bookmarks](../crates/stopify/src/extensions/examples/bookmarks.js) and
[Colors from the cover](../crates/stopify/src/extensions/examples/cover-accent.js).

## When something doesn't work

- Open the extension in the **Extensions** tab and choose **View log**. Errors and everything from
  `console.log` are there.
- `Player.data` is `null` while no song is loaded. Write `Player.data?.item`.
- There is no web page, so `document`, HTML and React don't exist. Use `Stopify.settings` and
  `Stopify.ui.showModal` instead.
- An extension that is busy for more than two seconds at a time is stopped.
- If you add a permission later, turn the extension off and on again to allow it.

## Extensions made for Spicetify

Many that control the player, the queue, playlists, menus or shortcuts run as they are, because
`Spicetify` has the same names here. Those that change the web page of Spotify don't.

## Share it

Put the file in a repository or gist of your own and link to it. Set `@version`, `@author` and
`@homepage` at the top so listeners know where it is from. To have it come with Stopify,
[suggest it](../README.md#suggest-a-feature) with the link.
