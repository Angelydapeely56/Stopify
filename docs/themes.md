# Make a theme

Stopify reads colors from a file named `custom.css`. Changes show as soon as you save.

1. Open **Settings → Appearance** and turn on **Custom CSS (hot-reload)**.
2. Choose **Open file**. Stopify creates the file if there is none.
3. Paste this below what is there and save:

   ```css
   :root {
     --bg-top: #10243a;
     --bg-bottom: #060d16;
     --panel: #0c1a2a;
     --raised: #14293f;
     --hover: #1d3a57;
     --popup: #14293f;
     --text: #eaf4ff;
     --muted: #a3bdd6;
     --accent: #5cc8ff;
     --play-bg: #5cc8ff;
     --play-color: #060d16;
   }
   ```

Your colors go on top of the built-in theme you chose, so you can set only a few. Turn the switch off
to go back.

## Variables

| Variable | Colors |
| --- | --- |
| `--bg-top`, `--bg-bottom` | The background, from top to bottom |
| `--bg-glow` | The glow in the background |
| `--accent` | Highlights and active controls |
| `--text`, `--muted`, `--faint` | Text, from strongest to weakest |
| `--ink` | Text and icons on top of bright colors |
| `--panel`, `--raised`, `--hover` | Panels, the cards on them, and cards under the pointer |
| `--popup` | Menus and dialogs without glass |
| `--button-bg`, `--button-hover-bg`, `--button-color`, `--button-border` | Buttons |
| `--button-active-bg`, `--button-active-color` | Selected buttons |
| `--play-bg`, `--play-color` | The play button |
| `--icon-color`, `--icon-hover-bg` | Buttons that are only an icon |
| `--surface-bg`, `--surface-border` | Cards and settings |

| Variable | Sets |
| --- | --- |
| `--glass-opacity`, `--button-opacity`, `--surface-opacity` | How solid something is, from `0` to `1` |
| `--wallpaper-opacity` | How strongly a wallpaper shows, from `0` to `1` |
| `--blur` | How blurred the glass is, such as `32px` |

Colors can be `#rrggbb`, `#rrggbbaa`, `rgb()`, `rgba()`, `hsl()` or `hsla()`. `var(--name)` works too.

## What doesn't work

Stopify is not a web page. It takes colors, opacity and blur from the file and ignores the rest, so
you can't change sizes, positions or fonts, or hide things.

## Colors that change by themselves

An extension can set the same variables while the app runs, for example to match the cover:

```js
Stopify.theme.set({ accent: "#5cc8ff", bgTop: "#10243a" });
Stopify.theme.reset();
```

Colors from extensions go on top of `custom.css`.

## Add a theme to the app

Built-in themes are one line each in [`themes.rs`](../crates/stopify/src/themes.rs). To propose
yours, [suggest it](../README.md#suggest-a-feature) with your `custom.css` and a screenshot, or add
the line and open a pull request as described in [Change the app](app.md).
