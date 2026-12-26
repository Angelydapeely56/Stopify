# Change the app

Mystify is written in Rust. [Build from source](../README.md#build-from-source) has the commands to
get it running.

For anything bigger than a small fix, [suggest it](../README.md#suggest-a-feature) first, so you
don't put work into something that doesn't fit.

## Where things are

| Folder | What is in it |
| --- | --- |
| `crates/mystify` | The app: pages, menus, settings, themes, extensions |
| `crates/mystify-core` | Everything that talks to Spotify, and lyrics |
| `crates/mystify-player` | The queue and playback |
| `crates/mystify-audio` | Sound: decoding, equalizer, crossfade |
| `crates/mystify-proto` | Spotify's message formats |
| `vendor/rust-glass` | The library that draws the interface |

## Fix or improve a translation

1. Open the file of your language in [`crates/mystify/src/i18n`](../crates/mystify/src/i18n), such as
   `de.json`.
2. Each line has the English text on the left and the translation on the right. Change only the right
   side.
3. Keep words in braces, such as `{path}`, exactly as they are. Mystify fills them in.

You can do this on GitHub with the pencil button, without building anything.

New text in the app needs a line in all 12 files. A test fails when one is missing.

## Open a pull request

1. Fork the repository and make a branch named after the change, such as `feat/sleep-timer` or
   `fix/queue-order`.
2. Keep it to one change.
3. Run the tests:

   ```bash
   cargo test --locked -p rust-glass -p mystify -p mystify-player -p mystify-audio
   ```

4. Say what changes for listeners. Add a screenshot if it can be seen.

Leave the lines in `LICENSE` and the `NOTICE.md` files as they are. They name whose work Mystify
builds on.
