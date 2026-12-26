# Build things for Mystify

You can change how Mystify behaves and looks, on your own computer or for everyone.

| I want to | What it takes | Guide |
| --- | --- | --- |
| Add a button, a shortcut or automatic behavior | One JavaScript file | [Extensions](extensions.md) |
| Change colors, shapes, sizes, the font or the wallpaper | Nothing, or one CSS file | [Themes](themes.md) |
| Change the app itself, or fix a translation | Rust, or a JSON file | [The app](app.md) |

Extensions and themes work with the downloaded app. You don't have to build Mystify for them.

## Ideas to build

Not sure where to start? All of these are possible with what extensions can do today.

| Idea | Uses |
| --- | --- |
| Turn the volume down in the evening | `setInterval`, `Player.setVolume` |
| Pause after a chosen number of songs | `songchange`, `Player.pause`, a `number` setting |
| Skip artists you don't want to hear | `Player.data.item.artists`, a `text` setting |
| Show the tempo and key of the playing song | `Mystify.catalog.getTempos`, `library` permission |
| Find songs that are in a playlist twice | `Mystify.playlists.get`, `Mystify.ui.showModal`, `library` permission |
| Start a new playlist from the playing song | `Mystify.playlists.create` and `add`, `playlists` permission |
| Send what you play to a service of your own | `fetch`, `network` permission |

Extensions can't add their own pages, play sound of their own, read files, or see your Spotify login.
If your idea needs something like that, [suggest it](../README.md#suggest-a-feature).
