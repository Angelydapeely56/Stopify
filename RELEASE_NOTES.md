# Stopify 0.3.0

Stopify is a lightweight, native Spotify client for Windows. This release greatly expands the JavaScript extension platform with playlist, library, catalog, and native settings APIs, adds saved window size and close-to-quit defaults, improves song and album navigation, fixes the in-app changelog viewer, and reduces CPU, RAM, and GPU usage.

## What's new

- Expanded extensions with Spicetify-compatible `PlaylistAPI`, `RootlistAPI`, `LibraryAPI`, and `CurationAPI`, plus `Stopify.playlists`, `Stopify.library`, `Stopify.catalog`, capability-gated `library` / `playlists` permissions, and standard JS Web API helpers (`URL`, `URLSearchParams`, `AbortController`, `structuredClone`, `DOMException`)
- Upgraded **Settings → Extensions** with native extension settings (`Stopify.settings`), interactive modals with progress bars and action buttons, an **Add extension…** picker, **Reload**, **Log** viewer, **Clear data**, **Remove**, permission labels, and larger storage/memory budgets
- Fixed the in-app **Stopify updated** changelog modal so every bullet wraps cleanly inside a scrollable list without being cut off, and added a **What’s new** button in **Settings → About Stopify**
- Pressing a song title in the player bar, Details tab, or expanded player now opens its album (or the solo song page for single-track releases), and pressing the album cover in the Details tab opens the album directly
- Pressing the close (`X`) button now fully quits Stopify by default (minimize-to-tray remains available in **Settings → General**)
- Stopify now remembers and restores your window size and maximized state across restarts
- Faster playlist scrolling and lower resource usage with cached playlist sort/filter ordering, background periodic position saving, zero-allocation extension state checks, fewer idle repaints, tighter cache budgets, and no dummy blur GPU textures on the Spotify look

## Downloads

| File | |
| --- | --- |
| `Stopify-0.3.0-Setup.exe` | Installs Stopify on Windows 10 or 11 |
| `Stopify-0.3.0-Portable.exe` | Runs without installing |

The files are not signed yet, so Windows may show a warning about an unknown publisher the first time. `SHA256SUMS.txt` lets you check that a download arrived intact.
