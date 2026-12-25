# Changelog

All notable changes to **Vistara** are documented in this file.

## [1.1.1] - 2026-12-25
### Added
- **Precise `FramePacer` & RAII `HighResTimerGuard` (`cpu_video.rs`, `d3d11_video.rs`)**:
  - Lead-tolerance slot pacing decoupled from media PTS playback speed (`15.03 / 24.05 / 30.06 / 59.99 FPS` actual on `60 FPS` 4K source, `0.21–0.24 ms` avg jitter at 15/30/60 FPS, `0` late resyncs).
  - Dynamic `winmm.dll` `timeBeginPeriod(1)` / `timeEndPeriod(1)` guard active only while unpaused and dropped immediately on pause/exit.
  - Per-loop telemetry: `loop_count`, `frames_presented`, `frames_pacing_skipped`, `frames_late_resyncs`, `actual_fps`, `loop_elapsed_seconds`, `jitter_ms_avg`, `jitter_ms_max`.
- **Per-Monitor Wallpaper Restoration (`BUG-12`, SQLite migration v4)**:
  - Added non-destructive migration `v4` (`monitor_previous_wallpapers`) and per-monitor `IDesktopWallpaper` capture/restore with `CoTaskMemFree` cleanup on every COM `PWSTR`.
- **Single-Instance Enforcement (`BUG-28`)**:
  - Clean-room Win32 named mutex + wake event with retry loop on `ERROR_ALREADY_EXISTS`.
- **Isolated Fault-Injection Test Suite**:
  - Expanded Rust tests to **79 passed / 0 failed**, including local disposable HTTP `200`/`206`/`416` server tests, DB corruption recovery, disconnected monitor preservation, WorkerW backoff, and generation handshake tests.

### Fixed
- **All 38 Stabilization Audit Findings (`BUG-01..38`)** tracked in `docs/BUG_AUDIT_38.md`.
- **Playback Speed vs FPS Decoupling (`BUG-01`)**: `PlaybackClock` obeys media PTS independently of monitor FPS caps.
- **Transactional Multi-Monitor Apply & Rollback (`BUG-29`, `BUG-05`)**: Real `apply_generation` handshake, pre-commit validation, and rollback on host or DB write failures.
- **D3D11 Device-Lost Context Rebuild (`BUG-04`)** & **Color Matrix/Range/HDR Handling (`BUG-24`)**.
- **Downloads & Cache Safety (`BUG-20..22`, `BUG-33..38`)**: Collision-resistant SHA-256 cache keys, strict HTTP `206`/`416` validation (including rejecting `206` with no partial file), `permit_debt` dynamic concurrency enforcement, streaming 64 KB SHA-256 verification with `.corrupt` quarantine, atomic `.staging-{id}.{ext}` import staging, interrupted download recovery, and LRU `touch_cache_entry`.
- **Frontend & IPC Safety (`BUG-13..19`, `BUG-30`, `BUG-32`)**: Fixed `save_wallpaper_customization` arg, synchronous `updateSettings` persistence with sequence guard against out-of-order reverts, `vistara.wallpaperMeta` persistence & readback, strict preset JSON validation rejecting unknown keys, React `ErrorBoundary`, and bulk Remove confirmation.
- **Source Path Bug in D3D11 Shared Stream Keys (`f4ec962`)**: Kept `@speed` bucket solely in `HashMap` key while passing canonical `source_path` to Media Foundation.

### Verified
- **60-minute continuous dual-monitor 4K soak**: `494` consecutive loops, `0` error lines, `0` remaining processes (`min=01: 247.6 MB WS` → `min=60: 240.7 MB WS` — no continuous leak).
- **29.2% GPU 3D reduction** on dual 4K (`1a45206` cached RTV + phase-locked shared-FPS subscribers): `25.66% → 18.16%` avg (`32.5% → 21.8%` peak), jitter `16.67 ms → 0.43 ms`, `30.04 FPS` exact.
- **60-second sustained & multi-res benchmarks**: Idle `23.07 MB WS / 0% GPU`; Single 1080p `137.95 MB WS / 6.78% 3D / 4.38% VidDec`; Single 1440p `164.88 MB WS / 9.50% 3D / 7.15% VidDec`; Dual 4K `246.64 MB WS / 18.16% 3D / 17.17% VidDec`; Paused Dual 4K `68.97 MB WS / 8.9 MB ShrVRAM / 0% GPU`.

## [1.1.0] - 2026-12-20
### Added
- **Native D3D11 + Media Foundation Zero-Copy Video Renderer (`d3d11_video.rs`)**:
  - Hardware-accelerated `NV12` decoding via `MFCreateDXGIDeviceManager` and `IMFSourceReader` with `MF_LOW_LATENCY = 1` and zero CPU readback.
  - Shared single-slice `NV12` SRV texture with compiled BT.709 `NV12 → BGRA` HLSL shader (`D3DCompile`) and DirectComposition `DXGI_SWAP_EFFECT_FLIP_DISCARD` presentation attached to `WorkerW`.
  - Shared decode stream across multiple monitors displaying the same video.
  - One-shot decoder readiness handshake so initialization failures cleanly fall back without leaving a blank wallpaper.
- **CPU-Only Media Foundation + Win32 GDI Fallback (`cpu_video.rs`)**:
  - Automatic fallback when D3D11/DXVA is unavailable, with `WS_EX_LAYERED` support for Windows 11 24H2+ `Progman` (`WS_EX_NOREDIRECTIONBITMAP`) and verbatim `\\?\` path normalization.
- **Verified Apply Handshake, Remove Wallpaper & Runtime Diagnostics**:
  - Verified `apply_and_verify` notifications, editable Custom width/height/FPS inputs, per-monitor **Remove from Desktop** (restoring previous Windows static wallpaper), and runtime diagnostics panel.
- **Event-Driven Win32 System Monitor (Phase 1A)**:
  - Replaced high-frequency polling with Win32 display, Explorer restart, session lock/unlock, and power event listeners.
- **Documentation & Visual Assets**:
  - Rewrote `README.md` with banner and real application screenshots in `docs/images/`.
  - Added `docs/BUILDING.md`, `docs/TROUBLESHOOTING.md`, and `docs/PERFORMANCE.md`; updated `docs/INSTALLATION.md`, `docs/ARCHITECTURE.md`, and `docs/THIRD_PARTY_NOTICES.md`.

### Changed
- **Minimize-to-Tray WebView2 Destruction**: Both minimizing (`_`) and closing (`X`) the main window now destroy the WebView2 UI process tree immediately (~660 MB freed) while native wallpapers continue running; left-clicking the tray icon recreates the UI on demand.
- **RAM Optimization**: Replaced per-monitor `ID3D11VideoProcessor` with a shared `NV12 → BGRA` HLSL shader, reducing dual-monitor 4K Working Set from `390.1 MB` to `246.6 MB` (`~28 MB` app-only memory + `218.6 MB` shared GPU buffers on integrated GPU).
- **Production Packaging**: Added `custom-protocol` feature and official `npm run tauri:build` script.

### Fixed
- Local wallpaper import preview, video poster thumbnails, and direct Apply workflow (never invokes remote download pipeline).
- Windows 11 24H2+ (Build 26300) child `WorkerW` attachment and Per-Monitor V2 DPI rectangle calculations.
- Clean teardown of Vistara-owned live host windows on exit without leaving orphaned processes.
- Removed hardcoded personal paths from unit tests and aligned version logging to `env!("CARGO_PKG_VERSION")`.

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
