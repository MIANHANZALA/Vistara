# Vistara — Implementation Status

Last updated: 2026-12-18 (v1.0.0 Production Release)

## Fully Implemented
- **Issue A — Portal Dropdowns**: `Select.tsx` renders via `createPortal` + `position: fixed` with viewport clamping and upward auto-flip (`z-[9999]`), eliminating clipping across all views.
- **Issue B — Add Wallpapers From PC**: Native Win32 `IFileOpenDialog` picker, `library/mod.rs` magic-byte/512MB validation, SHA-256 managed copy to `%LOCALAPPDATA%\Vistara\library\`, SQLite Migration v3 (`imported_wallpapers`), `Add from PC` UI buttons, and safe removal preserving original source files.
- **Issue C — Performance Profiles & GPU Preference**: `EffectiveEngineConfig` enforces `Performance`, `Balanced`, `Quality`, and `Custom` FPS/render-scale/particle/blur limits on live hosts; `apply_windows_gpu_preference` writes `HKCU\Software\Microsoft\DirectX\UserGpuPreferences`.
- **Issue D — Download & Apply Stability**: Hidden-until-attached `.visible(false)` `WorkerW` live hosts, `get_live_host_payload` pull on mount, and full async error propagation (`status: "failed"` + UI retry/error feedback).
- **Issue E — Playlists Sidebar Navigation**: Dedicated **Playlists** item in `Sidebar.tsx` routing directly to the Playlists editor.
- **Core Platform**: `IDesktopWallpaper` COM per-monitor static wallpapers, `WorkerW` live host, Customize Studio + JSON export/import, sandboxed Plugin SDK + example plugins, Automation Schedules, Wallhaven API v1 + Vistara Open catalog, SQLite v3 WAL + backup, and portable/NSIS/MSI builds.

## Known Limitations (Documented)
- **Direct `wgpu` / `libmpv` Native Decoder**: Live shaders, particles, audio-reactive bars, telemetry HUD, and `<video>` run in the `WorkerW`-reparented WebView2 host (`live-host.html`).
- **WASAPI Audio Loopback & Per-Process GPU %**: Audio-reactive bars use harmonic simulation; GPU telemetry reports adapter name rather than per-process GPU % (DXGI/PDH counters deferred post-RC).
