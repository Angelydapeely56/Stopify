# Stopify 0.3.1

Stopify is a lightweight, native Spotify client for Windows. This update adds a quiet startup update check with a dismissible update button at the bottom of the Library sidebar, without auto-updating or interrupting playback.

## What's new

- Quietly checks GitHub Releases on startup and shows a compact **Update to <version>** button at the bottom of the Library sidebar when a new version is available (never auto-downloads or pops up uninvited)
- Added a dismiss (`X`) button on the sidebar update banner so you can hide a release until a newer version arrives
- Manual **Check for updates** in **Settings → System → Updates** continues to open the update sheet immediately

## Downloads

| File | |
| --- | --- |
| `Stopify-0.3.1-Setup.exe` | Installs Stopify on Windows 10 or 11 |
| `Stopify-0.3.1-Portable.exe` | Runs without installing |

The files are not signed yet, so Windows may show a warning about an unknown publisher the first time. `SHA256SUMS.txt` lets you check that a download arrived intact.
