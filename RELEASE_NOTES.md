# Stopify 0.3.3

Stopify is a lightweight, native Spotify client for Windows. This patch release fixes immediate discovery on the Extensions tab, ensures extension Spotify API calls complete reliably while Stopify is minimized or covered, widens the Extensions toolbar buttons, and refreshes the project README.

## What's new

- Fixed the **Extensions** tab showing `0 installed` when opened directly with no extensions enabled yet — it now scans the extensions folder immediately upon opening
- Fixed background and minimized extension API replies (`Stopify.playlists`, `Stopify.library`, `Stopify.catalog`) so extension requests complete without timing out when Stopify is covered by another window or minimized
- Widened the Extensions toolbar buttons (`+ Add extension…`, `Open folder`, `Reload all`) so labels no longer clip
- Refreshed the project `README.md` with updated features, Extensions documentation, and badges

## Downloads

| File | |
| --- | --- |
| `Stopify-0.3.3-Setup.exe` | Installs Stopify on Windows 10 or 11 |
| `Stopify-0.3.3-Portable.exe` | Runs without installing |

The files are not signed yet, so Windows may show a warning about an unknown publisher the first time. `SHA256SUMS.txt` lets you check that a download arrived intact.
