<div align="center">

<img src="assets/logo-256.png" width="112" alt="Stopify logo">

# Stopify

**A fast, native Spotify desktop client for Windows — built in Rust with zero browser overhead.**

[![Latest Release](https://img.shields.io/github/v/release/Angelydapeely56/Stopify?style=flat-square&color=1db954&label=release)](https://github.com/Angelydapeely56/Stopify/releases/latest)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0078d4?style=flat-square)](#install)
[![Built with Rust](https://img.shields.io/badge/built%20with-Rust-dea584?style=flat-square)](#build-from-source)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue?style=flat-square)](LICENSE)

[**Download Latest**](../../releases/latest) · [Features](#features) · [Extensions](#extensions) · [Build from Source](#build-from-source) · [Report a Problem](../../issues)

</div>

<p align="center">
  <img src="docs/images/home.webp" alt="Stopify Home page in Liquid Glass look">
</p>

Stopify plays your Spotify library in a lightweight native app of its own. Sign in with your Spotify account to access your playlists, Liked Songs, podcasts, recommendations, and Connect devices — rendered directly on the GPU in Rust with no Chromium or Electron process running in the background.

---

## Highlights

| | |
| :--- | :--- |
| **Fast cold startup & low resource use** | Native Rust UI with parallel GPU shader compilation, background system font loading, and smart frame/artwork caching. |
| **Two layouts, 15 themes & custom wallpapers** | Switch instantly between **Liquid Glass** and a classic **Spotify** desktop layout, with 15 built-in themes and custom background images with adjustable dimming. |
| **Dedicated Extensions tab** | Sandboxed QuickJS runtime supporting Spicetify-style and native `Stopify.*` APIs, Grid/List catalog views, rich detail pages, inline settings, and drag-and-drop `.js` install. |
| **Audiophile playback controls** | Gapless playback, up to 12s crossfade, loudness normalization, 6- or 12-band equalizer with live spectrum, and Lossless audio support (with Premium). |
| **Clean desktop ergonomics** | Remembers window size & maximized state, closes cleanly on `X` (or minimizes to tray if preferred), and checks for updates quietly with a dismissible sidebar banner. |

---

## Two Looks, 15 Themes & Custom Wallpapers

Pick the translucent **Liquid Glass** look above, or switch to a familiar **Spotify** desktop layout anytime. Both styles include **15 built-in themes** plus **Custom background** wallpaper support in **Settings → Appearance → Theme** with an adjustable **Background dim** slider.

<p align="center">
  <img src="docs/images/spotify.webp" alt="Album view in the classic Spotify look">
</p>

<p align="center">
  <img src="docs/images/themes.webp" alt="Themes and appearance settings">
</p>

---

## Features

### Playback & Audio
- **Songs that flow:** Gapless album playback and smooth crossfade up to 12 seconds.
- **Consistent volume:** Loudness normalization (**Loud**, **Normal**, or **Quiet**) prevents sudden volume jumps between tracks.
- **6- or 12-band Equalizer:** Built-in presets, audio effects, and a live real-time frequency spectrum.
- **Spotify Connect:** Use your phone as a remote — pick this computer from the Devices menu to skip tracks, control volume, and edit the queue.

<p align="center">
  <img src="docs/images/equalizer.webp" alt="Stopify equalizer with live spectrum">
</p>

### Lyrics & Discovery
- **Word-by-word synced lyrics:** Follows along syllable by syllable when available, including Latin romanization for Japanese, Korean, and Chinese tracks.
- **Customizable Home page:** Reorder the sections you care about to the top and hide the rest.
- **Fast track & album navigation:** Click a song title in the now-playing bar to jump directly to its album (or single page), or click the album cover in the **Details** panel to open the full release.

<p align="center">
  <img src="docs/images/lyrics.webp" alt="Word-by-word synced lyrics">
</p>

<p align="center">
  <img src="docs/images/sections.webp" alt="Customizing Home page sections">
</p>

### Built for Everyday Desktop Use
- **Offline downloads** & **local music files** from disk
- **Mini-player**, **sleep timer**, global **media keys**, and customizable **keyboard shortcuts**
- **Window state persistence** — remembers your window dimensions and maximized state across restarts
- **Non-intrusive updates** — checks quietly in the background and shows a dismissible update banner in the sidebar (never auto-updates without you clicking)
- **Full in-app changelog** — view complete release notes anytime from **Settings → About → What's new**
- **13 interface languages**

---

## Extensions

Stopify includes a dedicated **Extensions** tab (accessible from the Library header or top bar) with **Grid / List** views, live search, and rich detail pages showing descriptions, preview galleries, usage examples, permissions, active shortcuts/buttons, and inline native settings.

Extensions run inside a sandboxed **QuickJS** engine (never exposing your Spotify credentials) with both **Spicetify-compatible** APIs and native **`Stopify.*`** APIs:
- `Stopify.playlists`, `Stopify.library`, `Stopify.catalog` (capability-gated with `@permission library, playlists`)
- `Stopify.settings.define(...)` for native UI toggles, text/secret inputs, selects, sliders, playlist pickers, and action buttons
- `Stopify.ui.showModal(...)` for multi-section interactive modals with live progress bars
- `Spicetify.Player`, `Topbar`, `Playbar`, `ContextMenu`, `Keyboard`, `localStorage`, and `fetch()` (with `@permission network`)

```js
// @name Skip Short Songs
// @description Automatically skips tracks shorter than 60 seconds.
// @category Playback
// @icon SkipForward
Spicetify.Player.addEventListener("songchange", () => {
  if (Spicetify.Player.getDuration() > 0 && Spicetify.Player.getDuration() < 60_000) {
    Spicetify.Player.next();
  }
});
```

Drag and drop any `.js` file onto the Stopify window (or click **Add extension…** in the **Extensions** tab), review its permissions, and toggle it on. Read the full [Extension Authoring Guide](crates/stopify/src/extensions/README.md) for all APIs and metadata headers.

> [!NOTE]
> Extensions can see what you play and — if granted permissions — access the internet or modify playlists. Only enable extensions you trust.

---

## Install

1. Download **`Stopify-x.x.x-Setup.exe`** from the [latest release](../../releases/latest), or **`Stopify-x.x.x-Portable.exe`** if you prefer a portable build with no installer.
2. Run the executable. Because builds are not code-signed yet, Windows SmartScreen may show an unknown publisher warning — click **More info → Run anyway** if you trust the download. (You can also verify integrity against `SHA256SUMS.txt` on the release page.)
3. Sign in with your Spotify account.

**Requirements:** Windows 10 or 11 and a Spotify account. Some features (including Lossless playback and on-demand playback controls) require Spotify Premium.

---

## Build from Source

Requires [Rust](https://rustup.rs) and the **Visual Studio C++ Build Tools** on Windows.

```bash
git clone https://github.com/Angelydapeely56/Stopify.git
cd Stopify
cargo build --release -p stopify
```

The compiled executable is output to `target/release/Stopify.exe`.

Run the test suite with:

```bash
cargo test --locked -p rust-glass -p stopify
```

---

## Good to Know

- **Independent project:** Stopify is not made, endorsed, or supported by Spotify. Spotify is a trademark of Spotify AB. Third-party clients may violate Spotify's terms of use; using Stopify with your account is your own choice.
- **Bug reports:** Open an [issue](../../issues) and paste the output of **Copy debug info** from **Settings → About**. It never includes your account credentials, local file paths, or song names.
- All artists, songs, and album covers shown in screenshots are fictional placeholders.

---

## License

Stopify is released under the [MIT License](LICENSE). A few bundled components carry their own terms, documented alongside them:
- [PlayPlay resources](crates/stopify-core/src/playplay/data/NOTICE.md) (CC BY-NC-SA 4.0, non-commercial)
- [Lyrics reading dictionaries](crates/stopify-core/src/readings/data/NOTICE.md)
