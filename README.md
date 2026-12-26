<div align="center">

<img src="assets/logo-256.png" width="96" alt="Mystify logo">

# Mystify

**A native Windows player for your Spotify library and local music, built in Rust.**

[![Latest release](https://img.shields.io/github/v/release/Angelydapeely56/Mystify?style=flat-square&color=b69aff&label=release)](https://github.com/Angelydapeely56/Mystify/releases/latest)
[![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%2F%2011-3787e5?style=flat-square)](#install)
[![MIT license](https://img.shields.io/badge/license-MIT-48c6a9?style=flat-square)](LICENSE)

[**Download for Windows**](https://github.com/Angelydapeely56/Mystify/releases/latest) · [What's new](RELEASE_NOTES.md) · [Shortcuts](#everyday-listening) · [Make a theme](docs/themes.md) · [Build from source](#build-from-source)

</div>

<p align="center">
  <img src="docs/images/home.webp" alt="Mystify Home page in Liquid Glass look">
</p>

Mystify puts your music, lyrics, and queue in one window. Pin your library beside an album, tuck it away for a listening session, or switch to the mini-player while you work. The interface renders directly on the GPU and runs without Electron or Chromium.

## What's new in 0.6.1

| Try this | How it works |
| --- | --- |
| **Give the album more room** | Unpin the sidebar. Hover over the left edge to bring it back, then pin it when you want it to stay. |
| **Clean up the queue** | Press **Q** to remove a track, clear one section, or **Clear all**. Use **Undo** if you change your mind. |
| **Play a single search result** | Pick a song and hear just that track. With Autoplay on, similar tracks can follow. |
| **Switch monitors** | Drag the window between screens. Its size adjusts to each display’s resolution and scaling. |
| **Keep history in sync** | Completed tracks report more reliably to Spotify and connected listening trackers. |

## Install

1. Open [the latest release](https://github.com/Angelydapeely56/Mystify/releases/latest). Choose the file ending in **-Setup.exe** to install or **-Portable.exe** to run directly. Builds published before the rename keep their original filenames.
2. Windows builds are unsigned. In PowerShell, run the command below with the actual filename. Compare the result with the matching entry in **SHA256SUMS.txt** on the release page. Discard the download if the hashes differ.
3. Run the verified file, sign in with Spotify, and select **This computer** in Devices for local playback. Some features require Spotify Premium.

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath '.\your-downloaded-file.exe'
```

**Upgrading from an earlier build?** Close the previous player before starting Mystify. On first launch, Mystify looks for your existing profile and moves it to `%LOCALAPPDATA%\mystify` if that folder is free. The installed and portable builds share that profile.

## Make it yours

| Appearance | Listening | Discovery |
| --- | --- | --- |
| Choose **Liquid Glass** or the flat **Mystify** layout. Change glass quality, zoom, wallpaper, and colors. | Tune the 6- or 12-band equalizer, set crossfade up to 12 seconds, and remember volume per output. | Arrange Home sections, find new releases from artists you follow, and revisit forgotten favorites. |
| [Create and share a theme](docs/themes.md) | [Pick a shuffle style](#choose-a-shuffle-style) | [Explore your history](#listening-history-and-privacy) |

Open **Settings → Appearance → New theme** to adjust colors, fonts, spacing, and corners with a live preview. Drop a shared theme file onto the window to use it. Under **Automatic themes**, choose day and night presets and set a schedule or follow Windows.

<p align="center">
  <img src="docs/images/spotify.webp" alt="Album view in the flat layout">
</p>

<p align="center">
  <img src="docs/images/themes.webp" alt="Themes and appearance settings">
</p>

## Features

### Everyday listening

These controls work when you play music on this computer. Both layouts support them.

| What you want to do | How to do it |
| --- | --- |
| Find the playing song | Press **Ctrl+J** or open the queue and select **Find song**. Mystify scrolls to the song and highlights its row. |
| Search a long playlist | Use **Ctrl+F** to filter the view. Starting a match keeps the full playlist in its current sort order. |
| Queue a song without interrupting playback | Middle-click a song. Press **Q** to see the number and total duration of songs you added to the queue. |
| Listen to one request | Right-click a song and choose **Play once**. When it ends, the previous song resumes where you left it. |
| Give a song a break | Right-click it and choose **Snooze song** for 1, 7 or 30 days. Automatic playback skips it. Choose **Stop snoozing** to bring it back early. |
| Undo a mistake | Press **Ctrl+Z** within 30 seconds of removing a song from a playlist or Liked Songs. For queue edits, use **Undo** in the queue. |
| Pick up an earlier session | Press **Q** and choose **Resume a session**. Choose from up to five saved sessions, including playback position and queue. |
| Search lyrics | Press **L**, then choose **Find in lyrics** to search the loaded lyrics. Select a synced line to seek to it. |

Hover over **Next** to preview the next song or over the progress bar to see a timestamp. Click the time on the right to switch to remaining time. Scroll over the player to adjust the volume.

**Playlist shortcuts.** The playlist summary includes duration, artist counts and duplicate songs. **Add to playlist** remembers your three most recent destinations and warns you about duplicates. Right-click an artist and choose **Add to favorite artists** to pin them on Home.

**Playback preferences.** Open **Settings → Audio → Everyday listening**. Mystify remembers shuffle by playlist and starts albums in order. Smart crossfade avoids overlapping consecutive album tracks. You can also adjust the final-minute sleep fade and automatic pause when an output disconnects. Each output remembers its volume, normalization and equalizer settings.

### Choose a shuffle style

**Right-click Shuffle in the player bar** to see the three styles. A check mark shows your current choice. Left-click Shuffle or press **Ctrl+S** to turn it on or off.

| Style | How Mystify chooses the next songs |
| --- | --- |
| **Random** | Shuffles the remaining songs in no particular order. |
| **Balanced** | Spaces out songs by the same artist when the playlist allows it. |
| **Fresh** | Favors songs you haven't played recently on this computer. It uses local listening history. |

You can change styles in the middle of a playlist. The current song keeps playing, songs you queued manually keep their places, and only the remaining playlist order changes. With shuffle off, your choice is saved for next time. The same preference is in **Settings → Audio → Everyday listening**. Other Connect devices control their own play order.

### Listening history and privacy

Press **Ctrl+H** to search the **Timeline** or open **Listening stats**. See your listening time, top songs, artists, playlists and skips for today, this week, this month or the year. Click a date on the calendar to see that day's songs.

- **Settings → General → Listening history** controls recording. When enabled, Mystify keeps up to 100,000 local plays per account. Playback on other Connect devices is excluded.
- Turn off **Remember local listening** to stop adding entries and saving sessions. Existing entries stay on disk. To remove them, choose **Clear history and sessions** and confirm.
- The timeline is stored in `%LOCALAPPDATA%\mystify\listening\<account-key>.jsonl` and sessions in `%LOCALAPPDATA%\mystify\sessions-<account-key>.json`. These controls only affect Mystify's local records. Spotify playback, likes and playlist edits still use your account.

### Playback and lyrics

- Play gapless albums, local files, and offline downloads. Adjust loudness normalization or choose Lossless with a supported Premium account.
- Follow synced lyrics word by word when available. Japanese, Korean, and Chinese lyrics support romanization.
- Select this computer in **Spotify Connect** to control playback from your phone.
- Open **Settings → System → About** for the changelog and update checks. You choose when to install an available update.

<p align="center">
  <img src="docs/images/equalizer.webp" alt="Mystify equalizer with live frequency spectrum">
</p>

<p align="center">
  <img src="docs/images/lyrics.webp" alt="Word-by-word synced lyrics">
</p>

<p align="center">
  <img src="docs/images/sections.webp" alt="Customizing Home page sections">
</p>

## Extensions

Drag a JavaScript file onto Mystify or choose **Add extension** in the Extensions tab. Review its permissions before enabling it. Extensions can see what you play and may request network or playlist access.

Mystify runs extensions in QuickJS. Use the native `Mystify.*` APIs for settings, playlists, the library, and custom dialogs. Existing extensions can keep using the previous API name. A subset of the Spicetify API is also available.

[Write your first extension](docs/extensions.md) · [API reference](crates/mystify/src/extensions/README.md) · [Example extensions](crates/mystify/src/extensions/examples)

## Build from source

Requires [Rust](https://rustup.rs) and the **Visual Studio C++ Build Tools** on Windows.

```bash
git clone https://github.com/Angelydapeely56/Mystify.git
cd Mystify
cargo build --locked --release -p mystify
```

Cargo writes the executable to `target/release/Mystify.exe`.

Run the app, player, audio and interface tests from the repository root.

```bash
cargo test --locked -p rust-glass -p mystify -p mystify-player -p mystify-audio
```

---

## Feedback and contributions

[Suggest a feature](https://github.com/Angelydapeely56/Mystify/issues/new?title=Suggestion%3A%20) · [Report a problem](https://github.com/Angelydapeely56/Mystify/issues) · [Contributor guides](docs/README.md)

Search existing issues first. For bugs, describe what you did, what you expected, and what happened. **Settings → System → About → Copy debug info** provides build and playback details. Review your report for private information before posting.

## Independent project

Mystify is an unofficial client. It is not affiliated with, endorsed by, or sponsored by Spotify AB. Spotify and its logo are trademarks of their respective owners. Spotify’s terms apply when you use its service. All artists, songs, and album covers shown in screenshots are fictional placeholders.

## License

Mystify uses the [MIT License](LICENSE). These bundled resources have separate terms.
- [PlayPlay resources](crates/mystify-core/src/playplay/data/NOTICE.md) (CC BY-NC-SA 4.0, non-commercial)
- [Lyrics reading dictionaries](crates/mystify-core/src/readings/data/NOTICE.md)
