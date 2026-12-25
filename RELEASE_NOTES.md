# Stopify 0.2.1

Stopify is a lightweight, native Spotify client for Windows. This release reorganizes Settings, improves playlist readability and homepage customization, refines the UI, and lowers RAM, cache, CPU, and idle GPU usage.

## What's new

- Structured Settings with category tabs (`General`, `Audio`, `Appearance`, `Performance`, `Controls`, `System`, `All`), accent-marked section headers with subtitles, bordered cards, indented fold guides, and `Ctrl+F` search
- Responsive playlist columns that keep Title and Artist readable on narrow windows, plus customizable visibility toggles for `Album`, `Date added`, `Plays`, and `Time`
- Category toggles for dynamic Home page sections (`For fans of …`, `More like …`, `Made for you`, `Because you listen to …`, `Popular with listeners of …`, etc.) instead of cluttering the list with individual duplicates
- Removed duplicate `Shuffle` and `Repeat` controls from Settings
- Moved playlist and album download actions into the `...` more options menu, refined the explicit (`E`) badge, and made album copyright text smaller
- Full-window artwork viewer and compact thumbnail preview, customizable player bar tools, compact themes with a saved gradient and accent picker, and manual release checks
- Lower RAM, disk cache, CPU, and idle GPU usage with smarter idle repaints, tighter cache budgets, single-hop cached cover decoding, and no eager prefetching of unvisited Home tabs

## Downloads

| File | |
| --- | --- |
| `Stopify-0.2.1-Setup.exe` | Installs Stopify on Windows 10 or 11 |
| `Stopify-0.2.1-Portable.exe` | Runs without installing |

The files are not signed yet, so Windows may show a warning about an unknown publisher the first time. `SHA256SUMS.txt` lets you check that a download arrived intact.
