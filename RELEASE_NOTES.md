# Stopify 0.3.2

Stopify is a lightweight, native Spotify client for Windows. This update introduces a dedicated Extensions tab with Grid and List layouts and rich detail pages, custom wallpaper backgrounds for both Liquid Glass and Spotify themes, faster cold startup, and ensures existing installs close cleanly on `X`.

## What's new

- Added a dedicated **Extensions** tab button in the Library header (and Spotify-style top bar) with a saved **Grid / List** view switcher and live search filter
- Clicking any extension opens a full detail page with multi-paragraph descriptions (`@about`), clickable preview image galleries (`@image` / `@screenshot`) with full-screen zoom, usage examples (`@example`), permissions, live shortcuts/buttons, inline native settings, and a collapsible source preview
- Added **Custom background** wallpaper support in **Settings → Appearance → Theme** with live preview and an adjustable **Background dim** slider, working across both **Liquid Glass** and **Normal (Spotify)** themes
- Improved cold startup speed by loading Windows system fonts asynchronously in the background, compiling GPU shaders and pipelines in parallel across CPU cores, preloading session data concurrently with window initialization, and deferring non-critical background checks
- Fixed an upgrade migration so existing installs switch to closing Stopify completely when pressing the window `X` button instead of staying minimized in the system tray

## Downloads

| File | |
| --- | --- |
| `Stopify-0.3.2-Setup.exe` | Installs Stopify on Windows 10 or 11 |
| `Stopify-0.3.2-Portable.exe` | Runs without installing |

The files are not signed yet, so Windows may show a warning about an unknown publisher the first time. `SHA256SUMS.txt` lets you check that a download arrived intact.
