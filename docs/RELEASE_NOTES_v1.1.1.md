# Vistara v1.1.1 Release Notes

**Stabilization, Precision Frame Pacing, GPU Optimization & Long-Run Verification**

Vistara `v1.1.1` resolves all **38 stabilization audit findings**, introduces exact lead-tolerance frame pacing (`15/24/30/60 FPS` with sub-millisecond jitter), cuts dual-monitor 4K GPU 3D usage by **29.2%**, and is verified across a **60-minute continuous dual-monitor 4K playback soak** (`494` loops, `0` errors, `0` leaked processes).

## Highlights
- **Exact Frame Pacing (`FramePacer` + `HighResTimerGuard`)**: Decoupled presentation FPS from media PTS playback speed (`15.03 / 24.05 / 30.06 / 59.99 FPS` actual on a `60 FPS` 4K source, `0.21–0.24 ms` average jitter at 15/30/60 FPS, `0` late resyncs). Dynamic `winmm.dll` `timeBeginPeriod(1)` is active only during unpaused playback.
- **29.2% Lower Dual-4K GPU 3D Usage**: Cached per-presenter `ID3D11RenderTargetView`, unbound OM/SRV slots immediately after `Draw`, and phase-locked shared-FPS subscribers (`25.66% → 18.16%` GPU 3D avg, `32.5% → 21.8%` peak, `16.67 ms → 0.43 ms` jitter).
- **Per-Monitor Wallpaper Restoration (`BUG-12`)**: Non-destructive SQLite migration **v4** (`monitor_previous_wallpapers`) and per-monitor `IDesktopWallpaper` capture/restore with `CoTaskMemFree` cleanup on every COM `PWSTR`.
- **Transactional Multi-Monitor Apply & Rollback (`BUG-29`, `BUG-05`)**: Real `apply_generation` handshake, pre-commit validation, and rollback on host or database write failures.
- **Single-Instance Enforcement (`BUG-28`)**: Clean-room Win32 named mutex + wake event with retry loop on `ERROR_ALREADY_EXISTS`.
- **Downloads, Cache & Database Safety (`BUG-20..22`, `BUG-27`, `BUG-33..38`)**: Collision-resistant SHA-256 cache keys, strict HTTP `200`/`206`/`416` resume validation, `permit_debt` dynamic concurrency enforcement, streaming 64 KB SHA-256 verification with `.corrupt` quarantine, atomic `.staging-{id}.{ext}` imports, interrupted download recovery, corrupt DB backup-and-recover, and LRU `touch_cache_entry`.
- **Frontend & IPC Hardening (`BUG-13..19`, `BUG-30`, `BUG-32`)**: Fixed customization save IPC arg, synchronous `updateSettings` persistence with sequence guard, persistent favorites metadata readback, strict preset JSON validation rejecting unknown keys, React `ErrorBoundary`, and bulk Remove confirmation.

## Downloads & SHA-256 Checksums
```
7960b1d8aa9f5c1b7803a7b413515ac92d472f08ad58495860c8edfb7c6e3811  vistara.exe
1158444dd271a9b18bd63ad13eb2c9a0a61409369851ae94662f43384a384368  Vistara_1.1.1_x64-setup.exe
9f80ed1306bf75098cf9bc0d1fd935390f9c46a7ef3d6cd3cf28e25079e011a9  Vistara_1.1.1_x64_en-US.msi
```

## Measured Performance (Windows 11, 32 Logical CPUs, Integrated GPU)
- **Idle Minimized**: `23.07 MB WS`, `9.75 MB Private`, `0% CPU`, `0% GPU`, `0` WebView2 processes.
- **Single 1080p @ 30 FPS**: `137.95 MB WS`, `0.11% CPU`, `6.78% GPU 3D`, `4.38% Video Decode`, `29.99 FPS`.
- **Single 1440p @ 30 FPS**: `164.88 MB WS`, `0.12% CPU`, `9.50% GPU 3D`, `7.15% Video Decode`, `29.99 FPS`.
- **Dual 4K Identical @ 30 FPS (post-opt)**: `246.64 MB WS`, `0.24% CPU`, `18.16% GPU 3D`, `17.17% Video Decode`, `0% Copy`, `30.04 FPS`.
- **Paused Dual 4K**: `68.97 MB WS`, `8.9 MB Shared VRAM`, `0% CPU`, `0% GPU`.
- **60-Minute Dual-4K Soak**: `494` loops, `0` errors, `0` leaked processes (`min=01: 247.6 MB WS` → `min=60: 240.7 MB WS`).

## Upgrade Notes
- Upgrades cleanly in place over `v1.1.0`; SQLite schema automatically migrates from `v3` to `v4` without touching existing settings, playlists, favorites, or imported wallpapers.
- Unsigned build: Windows SmartScreen may show a warning on first run; click **More info → Run anyway** after verifying SHA-256 checksums.
