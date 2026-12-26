# Mystify 0.6.3

This release fixes in-app **Check for updates** upgrades from previous Stopify installations to **Mystify**. No new features were added.

## What changed

- **Fixed in-app upgrade path:** older Stopify builds (`<= 0.6.1`) look for `Stopify-<version>-Portable.exe` in `SHA256SUMS.txt`. This release includes that transition asset (identical to `Mystify-0.6.3-Portable.exe`) so clicking **Check for updates** seamlessly upgrades directly to **Mystify**.
- **Seamless migration:** on first launch, Mystify automatically moves an existing profile from `%LOCALAPPDATA%\stopify` (or `%LOCALAPPDATA%\rustify`) to `%LOCALAPPDATA%\mystify` if that folder is free.

## Downloads

| File | Use it to |
| --- | --- |
| `Mystify-0.6.3-Setup.exe` | Install Mystify on Windows 10 or 11 |
| `Mystify-0.6.3-Portable.exe` | Run Mystify without installing |
| `SHA256SUMS.txt` | Check the SHA-256 hash of each download |

The Windows builds are unsigned. Compare the SHA-256 hash of your download with its entry in `SHA256SUMS.txt` before running it.
