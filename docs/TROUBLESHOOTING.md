# Troubleshooting & FAQ

## Windows SmartScreen Warning
Open-source Vistara releases are unsigned. To run safely:
1. Verify the file hash against `SHA256SUMS.txt` on the [GitHub Release page](https://github.com/MIANHANZALA/Vistara/releases/latest).
2. Click **More info** → **Run anyway**.

## Live Wallpaper Says "Applied" but Doesn't Show
- Make sure Windows desktop icons are enabled (`Right-click Desktop → View → Show desktop icons`).
- If Explorer restarted recently, wait 1–2 seconds for Vistara's automatic `WorkerW` re-attachment, or click **Refresh** in **Monitors**.
- Check whether **Pause on Fullscreen** or **Pause on Battery Saver** paused playback (check the tray menu).
- Open `%LOCALAPPDATA%\Vistara\logs\vistara.log` and inspect for any `D3D11` / `Media Foundation` fallback warnings.

## Why Does RAM Jump When the Settings Window Is Open?
The Settings/Discover UI runs inside an on-demand WebView2 window (~660 MB across 6 Chromium processes). **Minimize (`_`)** or **close (`X`)** the window (with *Minimize to System Tray* enabled) and Vistara immediately destroys those WebView2 processes, leaving only a single `vistara.exe` process running your native D3D11 desktop wallpaper.

## Why Does Task Manager Show Shared GPU Memory Inside `vistara.exe`?
On **integrated GPUs** (no dedicated VRAM), Windows maps GPU video textures and swap chains into *Shared GPU Memory* and counts that inside `vistara.exe`'s Working Set. For dual 4K MP4 playback, ~218 MB is GPU-shared 4K buffers and only **~28 MB** is Vistara's own application memory.

## Imported Video Shows Fallback or High CPU Usage
- `.mp4`, `.m4v`, `.mov`, `.wmv`, `.avi`, and `.mkv` use D3D11 + Media Foundation hardware decoding when supported by your GPU driver.
- Unsupported codecs (e.g., some 10-bit profiles) automatically fall back to CPU Media Foundation + Win32 GDI.
- `.webm`, built-in WebGL2 shaders, and HTML plugins use WebView2.
- If a 4K video causes high load on an older PC, set **Custom** resolution to `1920 × 1080` and **Target FPS** to `24` or `30`.

## Multi-Monitor Alignment or Gaps
- Vistara uses Per-Monitor V2 DPI awareness for physical pixel rects.
- After changing display scaling or rearranging monitors in Windows Settings, Vistara automatically reconciles `WorkerW` geometry; if a display still looks offset, click **Refresh** in **Monitors**.

## Blank Page (`localhost refused to connect`)
This only happens if someone runs an unbundled dev binary directly. Always install using `Vistara_1.1.0_x64-setup.exe`, `Vistara_1.1.0_x64_en-US.msi`, or the release `vistara.exe` built via `npm run tauri:build`.

## Removing a Wallpaper vs Deleting from Library
- **Remove from Desktop** stops the live host, frees GPU memory, and restores your previous static Windows wallpaper. It **never** deletes your imported file or library record.
- Cache cleanup under **Settings** only prunes downloaded cache items and **never** deletes files in `%LOCALAPPDATA%\Vistara\library\`.

## Where Are Logs & User Data Stored?
```text
%LOCALAPPDATA%\Vistara\
├── vistara.db          # Settings, favorites, playlists, monitor configs
├── library\            # Imported local wallpapers (protected)
├── cache\              # Downloaded catalog wallpapers
├── plugins\            # Installed plugins
└── logs\vistara.log    # Runtime diagnostics & errors
```

When reporting a bug, attach the relevant lines from `vistara.log` (removing any personal paths or Wallhaven API keys).
