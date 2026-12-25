# Make a theme

A theme changes the colors, corners, spacing, sizes, font and wallpaper of Stopify. You can make one
in Settings without any code, or write the file yourself.

## In Settings

1. Open **Settings → Appearance** and choose **New theme**. It starts with the look you have now.
2. Give it a name.
3. Open **Colors** and **Shapes and sizes** and change what you like. The app follows right away.
4. For another font, type its name under **Font**. It has to be installed on your computer.

Stopify saves as you go. Your theme sits next to the built-in ones, so you can switch at any time.

**Remove theme** takes it off the list. Its file stays in the themes folder with `.bak` at the end.
Take that ending away to get the theme back.

## Share a theme

1. Choose **Themes folder** in **Settings → Appearance**.
2. Send the `.css` file of your theme. If it has a wallpaper, send that picture too.

To use a theme somebody sent you, drop the `.css` file on the Stopify window, or choose
**Add theme…**. Keep its wallpaper in the same folder when you do, and Stopify takes both.

A theme can't run anything or reach the internet. It only changes how the app looks.

To have your theme come with Stopify, [suggest it](https://github.com/Angelydapeely56/Stopify#suggest-a-feature)
with the file and a screenshot.

## Write the file yourself

Every `.css` file in the themes folder is a theme. Choose **Open file** below your theme to edit it.
Stopify shows your changes about a second after you save.

```css
/*
 * @name Neon night
 * @author You
 * @layout spotify
 */

:root {
  --bg-top: #1b1140;
  --bg-bottom: #07050f;
  --panel: #120c26;
  --raised: #1f163d;
  --hover: #2e2158;
  --text: #f4efff;
  --muted: #b9add9;
  --accent: #3df5c4;

  --button-radius: 6px;
  --cover-radius: 2px;

  --font: "Segoe UI";
  --wallpaper: url("city.jpg");
  --wallpaper-dim: 40%;
}
```

You can leave out anything. Buttons and the play button take their colors from the main ones unless
you set them. A complete example to start from:
[neon-night.css](https://github.com/Angelydapeely56/Stopify/blob/main/docs/examples/neon-night.css).

The lines at the top are optional:

| Line | What it does |
| --- | --- |
| `@name` | The name in Settings. Without it, the name of the file |
| `@author` | Who made it |
| `@layout` | `glass` or `spotify`. Switches to that layout when the theme is chosen |

## Variables

### Colors

| Variable | Colors |
| --- | --- |
| `--bg-top`, `--bg-bottom` | The background, from top to bottom |
| `--bg-glow` | The glow in the background |
| `--accent` | Highlights and active controls |
| `--text`, `--muted`, `--faint` | Text, from strongest to weakest |
| `--ink` | Text and icons on top of bright colors |
| `--panel`, `--raised`, `--hover` | Panels, the cards on them, and cards under the pointer |
| `--popup` | Menus and dialogs |
| `--button-bg`, `--button-hover-bg`, `--button-color`, `--button-border` | Buttons |
| `--button-active-bg`, `--button-active-color` | Selected buttons |
| `--play-bg`, `--play-color` | The play button |
| `--icon-color`, `--icon-hover-bg` | Buttons that are only an icon |
| `--surface-bg`, `--surface-border` | Cards and settings |

Colors can be `#rrggbb`, `#rrggbbaa`, `rgb()`, `rgba()`, `hsl()` or `hsla()`. `var(--name)` works too.

Liquid Glass panels are see-through, so `--panel`, `--raised` and `--hover` show mostly in the
Spotify layout. The playing song tints the glow of the Liquid Glass background. Set `--bg-glow` to
keep one color, or `transparent` for no glow.

### Shapes and sizes

| Variable | Sets | From | To |
| --- | --- | --- | --- |
| `--panel-radius` | Corners of panels | `0px` | `40px` |
| `--card-radius` | Corners of cards and settings | `0px` | `30px` |
| `--button-radius` | Corners of buttons | `0px` | `30px` |
| `--cover-radius` | Corners of covers. Small covers get less | `0px` | `40px` |
| `--gap` | Space between panels | `4px` | `28px` |
| `--row-height` | Height of a song in a list | `38px` | `64px` |
| `--cover-size` | Width of covers on Home and in shelves | `120px` | `260px` |

Values outside these limits are set to the nearest one, so pages always have room.

### Glass

| Variable | Sets |
| --- | --- |
| `--blur` | How blurred the glass is, such as `28px` |
| `--glass-opacity`, `--button-opacity`, `--surface-opacity` | How solid something is, from `0` to `1` |

### Font and wallpaper

| Variable | Sets |
| --- | --- |
| `--font` | The font, by the name it has in your system |
| `--title-font` | Another font for big titles. Without it they use `--font` |
| `--wallpaper` | A `png`, `jpg` or `webp` picture in the themes folder, up to 16 MB |
| `--wallpaper-dim` | How much the picture is darkened. `45%` unless you set it |

These four work only in theme files. A **Custom background** chosen in Settings goes over the
wallpaper of the theme.

## What a theme can't change

Stopify is not a web page, so other CSS has no effect. A theme can't move buttons, hide parts of the
app or add new ones. Some of that is in Settings:

- **Settings → Appearance** has the layout, the zoom, the columns of song lists and a library that
  shows only covers.
- Drag the edge of the library or the right panel to make it wider.
- The sections on Home can be moved and hidden.

New buttons are possible with an
[extension](https://github.com/Angelydapeely56/Stopify/blob/main/docs/extensions.md).

## Change every theme at once

**Custom CSS (hot-reload)** in **Settings → Appearance** opens `custom.css`. What you set there goes on
top of whichever theme you choose. It takes the same variables, except the font and wallpaper ones.

## Colors that change by themselves

An extension can set the same variables while the app runs, for example to match the cover:

```js
Stopify.theme.set({ accent: "#5cc8ff", buttonRadius: "6px" });
Stopify.theme.reset();
```

This goes on top of the theme and `custom.css`. The font and wallpaper can't be set this way.

## Add a theme to the app

Built-in themes are one line each in
[`themes.rs`](https://github.com/Angelydapeely56/Stopify/blob/main/crates/stopify/src/themes.rs).
[Change the app](https://github.com/Angelydapeely56/Stopify/blob/main/docs/app.md) has the steps.
