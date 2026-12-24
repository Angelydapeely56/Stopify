# Rustify Custom for Windows x64

This is a personal build based on [Rustify 41fc6d7](https://github.com/Davidonchik/rustify/tree/41fc6d7d7e23be7b559624a88d08a9fc327dc2a3). Original credits, notices and licenses are included. The original README describes upstream downloads. Those downloads lack the custom changes.

## Start

1. Quit any open Rustify instance, including its tray icon. Rustify allows one running instance.
2. Launch Rustify-Playback.exe directly. Rustify-Custom.exe in this folder is an identical copy for existing shortcuts. No installer is needed. This local build is unsigned.
3. Choose Liquid Glass to use the glass presets. Sign in through Spotify's own device authorization page. The portable copy uses the same local Rustify profile and saved session as upstream at `%LOCALAPPDATA%\rustify`. Back up that folder first if you want to keep an untouched copy. Keep the backup private.
4. Open Settings → Appearance. Fresh profiles start at 125% with Medium quality. An existing profile retains the previous zoom until you change it.

## Standalone playback

This build plays music locally. It adds no dependency on Spotify Desktop. The existing Spotify Connect option can control other players when enabled. To isolate local playback, turn off Settings → Playback → Spotify Connect (beta).

When a selected track fails to start with HTTP 500, 502, 503 or 504, Rustify waits 0.65, 2.2 and 6 seconds between attempts. Pressing Next or Stop can cancel a pending load. Background prefetch does not perform those extra retries. The retry logic leaves permission errors and rate limits alone.

A persistent server error still prevents streaming. The last error category and status are kept locally in %LOCALAPPDATA%\rustify\last-playback-error.txt. The file contains no song names, account names, request URLs or tokens. Its timestamp identifies the failure, and it may remain after a successful play.

## Controls

| Action | Control |
|---|---|
| Enlarge by 5 percentage points | Ctrl and +, or Ctrl and = |
| Shrink by 5 percentage points | Ctrl and − |
| Adjust with the mouse | Ctrl and the scroll wheel |
| Return to 100% | Ctrl and 0, or Reset |
| Pick 50%–300% | Drag Zoom level and release to apply |
| Pan when enlarged beyond the window | Move the pointer to a window edge or use Ctrl, Shift and the arrow keys |

Zoom is relative to the app's normal display and layout scaling. The separate mini-player keeps its compact size. Its volume slider and the main player's slider show rounded 0%–100% values. On narrow player bars, find volume in the three-dot menu or Settings → Playback.

| Graphics quality | What changes |
|---|---|
| Maximum | Full glass shading, reflections and glass shadows |
| Medium | Keeps refraction, scales the blur radius to 68%, skips glass shadows, color dispersion and light spill |
| Off | Solid panels with no glass passes, a plain main background, reduced motion and a 30 fps UI limit |

The Spotify layout stays flat. Energy saver overrides glass quality for lower power use. Off still uses the GPU for drawing the interface. Audio quality settings are independent.

## Rebuild

Install stable Rust with the x86_64-pc-windows-msvc toolchain, Visual Studio C++ Build Tools and the Windows SDK. Extract the source archive, open PowerShell in its project folder and run the following command.

```powershell
cargo build --locked --release -p rustify
```

The result is `target\release\Rustify.exe`. The current lockfile and vendored renderer are included. Cargo downloads remaining dependencies on first build. Use `cargo test --locked --release -p rustify --bin Rustify display::tests` for the display unit tests.

Upstream update checks and replacement downloads are disabled in this build so your changes survive. Review upstream fixes manually and rebuild to take updates. Do not rely on the original release links to update this copy.
