# Changelog

All notable changes to **Vistara** are documented in this file.

## [1.0.0] - 2026-12-18
### Added
- **Vistara v1.0.0 Production Release**: Verified Windows desktop wallpaper engine with Rust core, Tauri 2, React 19 + TypeScript, and SQLite v3 persistence.
- **Native Windows Desktop Integration**: Per-monitor static wallpapers via `IDesktopWallpaper` COM (`SPI_SETDESKWALLPAPER` fallback) and `WorkerW` / `Progman` live wallpaper host supporting WebGL2 shaders, particles, telemetry HUD, `<video>`, and sandboxed `<iframe>` plugins.
- **Four Quality Modes**: `Live 1080`, `2K`, `4K`, and `Custom` with automatic monitor resolution detection and recommendations.
- **Add Wallpapers From PC, Playlists, & Performance Profiles**: Native `IFileOpenDialog` import, portal-based dropdowns, dedicated Playlists sidebar view, and end-to-end `EffectiveEngineConfig` + Windows DirectX GPU preference integration.

### Fixed
- **Imported Wallpaper Data-Loss Guard (`BUG-019`)**: Excluded `imported_wallpapers` from `prune_cache_to_limit`, `verify_cache_integrity`, `clear_unused_cache`, `clear_all_cache`, and `delete_cache_item` so cache management never deletes user-imported library files.
- **UI & Engine Version Alignment**: Updated Settings badge and Rust startup log from `v1.0.0-rc.1` to `v1.0.0`.

## [1.0.0-rc.1] - 2026-12-18
### Added
- **Add Wallpapers From PC**: Native Win32 `IFileOpenDialog` picker, `library/mod.rs` magic-byte + 512 MB validation, SQLite Migration v3 (`imported_wallpapers`), `Add from PC` buttons, `LOCAL` badge, and safe removal preserving original files.
- **End-to-End Performance Profiles & GPU Preference**: `EffectiveEngineConfig` enforcing FPS, `renderScale`, particle cap, and blur rules on active live hosts; `HKCU\Software\Microsoft\DirectX\UserGpuPreferences` registration (`auto`/`integrated`/`dedicated`).
- **Dedicated Playlists Sidebar Item**: Direct **Playlists** navigation entry in Sidebar Library section.

### Fixed
- **Dropdown Clipping (`BUG-013`)**: Portaled `Select.tsx` to `document.body` with `position: fixed`, viewport clamping, and upward auto-flip.
- **Download & Apply Flashing/Silent Errors (`BUG-016`)**: Created live host windows hidden until `WorkerW` attachment, added `get_live_host_payload` pull on mount, removed duplicate frontend apply, and propagated async download/apply failures to UI.

## [0.7.0] - 2026-12-18
### Added
- Windows `IDesktopWallpaper` COM per-monitor static wallpapers, Customize Studio, Plugin SDK + example plugins, Automation Schedules, and live Network telemetry.

## [0.3.0] - 2026-12-18
### Added
- Stable Win32 monitor IDs, Explorer restart recovery, lock auto-pause, deterministic `.part` resume, and MSI + NSIS installers.
