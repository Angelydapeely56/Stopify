<div align="center">

<img src="assets/logo-256.png" width="112" alt="Stopify logo">

# Stopify

**A native Spotify client for Windows, built in Rust.**

[![Latest Release](https://img.shields.io/github/v/release/Angelydapeely56/Stopify?style=flat-square&color=1db954&label=release)](https://github.com/Angelydapeely56/Stopify/releases/latest)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0078d4?style=flat-square)](#install)
[![Built with Rust](https://img.shields.io/badge/built%20with-Rust-dea584?style=flat-square)](#build-from-source)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue?style=flat-square)](LICENSE)

[**Download for Windows**](https://github.com/Angelydapeely56/Stopify/releases/latest) · [Shortcuts](#everyday-listening) · [Features](#features) · [Extensions](#extensions) · [Build from source](#build-from-source) · [Suggest a feature](#suggest-a-feature) · [Report a problem](https://github.com/Angelydapeely56/Stopify/issues)

</div>

<p align="center">
  <img src="docs/images/home.webp" alt="Stopify Home page in Liquid Glass look">
</p>

Stopify plays your Spotify library in a lightweight native app of its own. Sign in with your Spotify account to access your playlists, Liked Songs, podcasts, recommendations, and Connect devices — rendered directly on the GPU in Rust with no Chromium or Electron process running in the background.

---

## Get started

1. [Download the latest Windows build](https://github.com/Angelydapeely56/Stopify/releases/latest). Choose **Setup** to install it or **Portable** to run it directly. See [Install](#install) for requirements and download verification.
2. Sign in with Spotify and choose **This computer** in the Devices menu for local playback.
3. Play a playlist. Right-click **Shuffle** to [choose a style](#choose-a-shuffle-style), press **Q** to see your queue or press **Ctrl+H** to see [listening history](#listening-history-and-privacy).

Read the [latest changelog](RELEASE_NOTES.md) or open **Settings → System → About → What's new** in the app.

## Highlights

| Feature | What you get |
| :--- | :--- |
| **Fast cold startup & low resource use** | Native Rust UI with parallel GPU shader compilation, background system font loading, and smart frame/artwork caching. |
| **Two layouts, 15 themes & your own** | Switch instantly between **Liquid Glass** and a classic **Spotify** desktop layout, with 15 built-in themes and custom background images with adjustable dimming. [Make and share your own themes](docs/themes.md). |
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

### Make your own theme

Open **Settings → Appearance** and choose **New theme**. Change colors, corners, spacing, sizes and the font, and watch the app follow. No code needed.

Every theme is one file, so you can send it to a friend. They drop it on the Stopify window to use it. [Make a theme](docs/themes.md) shows how, and lists everything a theme can change.

---

## Features

### Choose a shuffle style

**Right-click Shuffle in the player bar** to see the three styles. A check mark shows your current choice. Left-click Shuffle or press **Ctrl+S** to turn it on or off.

| Style | How Stopify chooses the next songs |
| --- | --- |
| **Random** | Shuffles the remaining songs in no particular order. |
| **Balanced** | Spaces out songs by the same artist when the playlist allows it. |
| **Fresh** | Favors songs you haven't played recently on this computer. It uses local listening history. |

You can change styles in the middle of a playlist. The current song keeps playing, songs you queued manually keep their places, and only the remaining playlist order changes. With shuffle off, your choice is saved for next time. The same preference is in **Settings → Audio → Everyday listening**. Other Connect devices control their own play order.

### Everyday listening

These controls work when you play music on this computer. Both the Liquid Glass and Spotify layouts support them. No extra server or extension is required.

| What you want to do | How to do it |
| --- | --- |
| Find the playing song | Press **Ctrl+J** or open the queue and select **Find song**. Stopify scrolls to the song and highlights its row. |
| Search a long playlist | Use **Ctrl+F** to filter the view. Starting a match keeps the full playlist in its current sort order. |
| Queue a song without interrupting playback | Middle-click a song. Press **Q** to see the number and total duration of songs you added to the queue. |
| Listen to one request | Right-click a song and choose **Play once**. When it ends, the previous song resumes where you left it. |
| Give a song a break | Right-click it and choose **Snooze song** for 1, 7 or 30 days. Automatic playback skips it. Choose **Stop snoozing** to bring it back early. |
| Undo a mistake | Press **Ctrl+Z** within 30 seconds of removing a song from a playlist or Liked Songs. For queue edits, use **Undo** in the queue. |
| Pick up an earlier session | Press **Q** and choose **Resume a session**. Choose from up to five saved sessions, including playback position and queue. |
| Search lyrics | Press **L**, then choose **Find in lyrics** to search the loaded lyrics. Select a synced line to seek to it. |

Hover over **Next** to preview the next song or over the progress bar to see a timestamp. Click the time on the right to switch to remaining time. Scroll over the player to adjust the volume.

**Playlist shortcuts.** The playlist summary includes duration, artist counts and duplicate songs. **Add to playlist** remembers your three most recent destinations and warns you about duplicates. Right-click an artist and choose **Add to favorite artists** to pin them on Home.

**Playback preferences.** Open **Settings → Audio → Everyday listening**. Stopify remembers shuffle by playlist and starts albums in order. Smart crossfade avoids overlapping consecutive album tracks. You can also adjust the final-minute sleep fade and automatic pause when an output disconnects. Each output remembers its volume, normalization and equalizer settings.

**Automatic themes.** In **Settings → Appearance → Automatic themes**, select day and night presets. Choose **Schedule** to set the hours or **Follow Windows** to use the system's app color setting.

### Listening history and privacy

Press **Ctrl+H** to search the **Timeline** or open **Listening stats**. See your listening time, top songs, artists, playlists and skips for today, this week, this month or the year. Click a date on the calendar to see that day's songs.

- **Settings → General → Listening history** controls recording. When enabled, Stopify keeps up to 100,000 local plays per account. Playback on other Connect devices is excluded.
- Turn off **Remember local listening** to stop adding entries and saving sessions. Existing entries stay on disk. To remove them, choose **Clear history and sessions** and confirm.
- The timeline is stored in `%LOCALAPPDATA%\stopify\listening\<account-key>.jsonl` and sessions in `%LOCALAPPDATA%\stopify\sessions-<account-key>.json`. These controls only affect Stopify's local records. Spotify playback, likes and playlist edits still use your account.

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
- **Full in-app changelog** — view complete release notes anytime from **Settings → System → About → What's new**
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

Drag and drop any `.js` file onto the Stopify window (or click **Add extension…** in the **Extensions** tab), review its permissions, and toggle it on. New to it? [Write an extension](docs/extensions.md) goes step by step and has examples to download. The [extension reference](crates/stopify/src/extensions/README.md) lists all APIs and metadata headers.

> [!NOTE]
> Extensions can see what you play and — if granted permissions — access the internet or modify playlists. Only enable extensions you trust.

---

## Install

1. Download **`Stopify-x.x.x-Setup.exe`** from the [latest release](https://github.com/Angelydapeely56/Stopify/releases/latest), or **`Stopify-x.x.x-Portable.exe`** if you prefer a portable build with no installer.
2. Windows may show an unknown publisher warning because the files are unsigned. To verify a download, open PowerShell in the download folder and run the command below, replacing the filename with yours. Compare the hash with the matching line in `SHA256SUMS.txt` on the same release page. If they differ, discard the download.
3. Run the verified file and sign in with Spotify. Both builds keep preferences on this PC under `%LOCALAPPDATA%\stopify`.

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath .\Stopify-0.4.0-Portable.exe
```

**Requirements:** Windows 10 or 11 and a Spotify account. Some features (including Lossless playback and on-demand playback controls) require Spotify Premium.

---

## Build from Source

Requires [Rust](https://rustup.rs) and the **Visual Studio C++ Build Tools** on Windows.

```bash
git clone https://github.com/Angelydapeely56/Stopify.git
cd Stopify
cargo build --locked --release -p stopify
```

The compiled executable is output to `target/release/Stopify.exe`.

Run the app, player, audio and interface tests from the repository root.

```bash
cargo test --locked -p rust-glass -p stopify -p stopify-player -p stopify-audio
```

---

## Suggest a Feature

Have an idea for Stopify? You need a free GitHub account to send it.

1. Search the [existing suggestions](https://github.com/Angelydapeely56/Stopify/issues?q=is%3Aissue). If yours is there, add a 👍 to it instead of opening a new one.
2. Otherwise, [**write a suggestion**](https://github.com/Angelydapeely56/Stopify/issues/new?title=Suggestion%3A%20&body=**What%20I%20want%20to%20do**%0A%0A%0A**How%20I%20do%20it%20today**%0A%0A%0A**How%20it%20could%20work%20in%20Stopify**%0A%0A). The form opens with three short questions.
3. Keep it to one idea. A screenshot or a drawing helps.

Suggestions are public, so leave out your email address and other private details.

**Want to build it yourself?** [Build things for Stopify](docs/README.md) explains extensions, themes and changes to the app, with a list of ideas to start from.

---

## Good to Know

- **Independent project:** Stopify is not made, endorsed, or supported by Spotify. Spotify is a trademark of Spotify AB. Third-party clients may violate Spotify's terms of use; using Stopify with your account is your own choice.
- **Bug reports:** Open an [issue](https://github.com/Angelydapeely56/Stopify/issues) and paste the output of **Copy debug info** from **Settings → System → About**. It never includes your account credentials, local file paths, or song names.
- All artists, songs, and album covers shown in screenshots are fictional placeholders.

---

## License

Stopify is released under the [MIT License](LICENSE). A few bundled components carry their own terms, documented alongside them:
- [PlayPlay resources](crates/stopify-core/src/playplay/data/NOTICE.md) (CC BY-NC-SA 4.0, non-commercial)
- [Lyrics reading dictionaries](crates/stopify-core/src/readings/data/NOTICE.md)
