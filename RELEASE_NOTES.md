# Stopify 0.6.1

## What’s new

- **Hoverable auto-hide sidebar:** enable **Auto-hide sidebar (show on hover)** in **Settings → Appearance** or click the pin icon in the sidebar header to tuck the library away and reveal it smoothly when hovering the left edge.
- **Per-Monitor V2 DPI awareness & cross-monitor resizing:** Stopify is now Per-Monitor V2 DPI-aware on Windows and proportionally resizes when moved between monitors of different resolutions or DPI scales (including 4K DSR, 2K, and 1080p) so the window never blows up or overflows.
- **Spotify & third-party listening history reporting:** fixed playback telemetry (`RawCoreStream` / `RawCoreStreamSegment`) monotonic timestamps, completion reasons (`trackdone`), track positions, and session IDs so finished plays are properly recorded in Spotify's recently played history and trackers like Stats.fm.
- **Search plays like Spotify:** playing a song from Search now plays that song alone and lets Spotify Autoplay queue similar recommendations, instead of queuing every other search result.
- **Queue cleanup buttons:** added a **Clear all** button in the Queue panel, **Clear** buttons on every queue section (*Added by you*, *From …*, and *Similar songs*), and per-track remove buttons — all backed by **Undo**.

## Downloads

| File | Use it to |
| --- | --- |
| `Stopify-0.6.1-Setup.exe` | Install Stopify on Windows 10 or 11 |
| `Stopify-0.6.1-Portable.exe` | Run Stopify without installing |
| `SHA256SUMS.txt` | Check the SHA-256 hash of either download |

The Windows builds are unsigned. Check the download against the matching entry in `SHA256SUMS.txt` before running it.
