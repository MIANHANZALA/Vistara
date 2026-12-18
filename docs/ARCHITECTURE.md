# Vistara Architecture (v1.0.0)

## 1. Overview
Vistara separates the **React + TypeScript UI shell** (`src/`) from the **Rust Core & Windows Rendering Engine** (`src-tauri/src/`):

- **Static Wallpapers**: `apply_static_wallpaper_for_monitor` uses Windows **`IDesktopWallpaper` COM** (`CoInitializeEx` + `CoCreateInstance(&DesktopWallpaper)`) to assign independent images per physical monitor, with `SPI_SETDESKWALLPAPER` as automatic fallback.
- **Live Wallpapers**: `WallpaperEngine` spawns hidden frameless `vistara-live-<monitor_id>` windows loading `live-host.html`, reparented into Win32 `WorkerW` / `Progman` behind desktop icons before being shown. Supports WebGL2 GLSL shaders, particles, harmonic audio-reactive spectrum, `sysinfo` telemetry HUD, `<video>`, and sandboxed `<iframe>` plugins.
- **Database (`db/migrations.rs`)**: SQLite (WAL mode) with versioned migrations (`v1` → `v3`), storing settings, favorites, downloads, cache entries, imported wallpapers, monitor configs, playlists, automation schedules, wallpaper customizations, and plugin states.
- **Security**: Magic-byte MIME verification, streaming SHA-256, `safe_join` path-traversal protection, deterministic `.part` resume with `Content-Range` checks, imported library isolation from cache pruning, and capability-restricted plugin manifests.

## 2. Known Limitations (v1.0.0)
- Live wallpaper rendering uses a `WorkerW`-reparented WebView2 host (`live-host.html`) rather than a native `wgpu` / `libmpv` decoder.
- Audio-reactive visualizations use harmonic simulation rather than WASAPI system audio loopback.
- System telemetry reports the GPU adapter name rather than per-process GPU utilization percentage.
