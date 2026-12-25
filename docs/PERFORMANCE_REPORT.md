# Vistara v1.1.1 — Performance, Frame Pacing & 30-Minute Soak Report

Measured on **Windows 11 Build 26300**, **32 logical CPUs**, **integrated GPU** (`DedVRAM = 0.0 MB`), **dual monitors**:
- `DISPLAY1`: `2560 × 1600` (primary)
- `DISPLAY5`: `1920 × 1080`
- Primary 4K test asset: local BMW MP4 (`3840 × 2176`, H.264, `60.1 FPS` source / `440 frames`, `~7.32s` duration)

> **Measurement Notes**:
> - Independent GPU engines (`3D`, `Video Decode`, `Copy`, `Video Processing`) are reported separately and **never summed**.
> - Shared GPU memory (`ShrVRAM`) is reported separately and **not double-counted** as process RAM.
> - CPU percentage is normalized across all 32 logical processors.
> - All numbers below are **directly measured** on installed `Vistara v1.1.1` (`2671a25`, `C:\Users\ahsan\AppData\Local\Vistara\vistara.exe`), never estimated.

## 1. Frame Pacing Matrix (`FramePacer` + `HighResTimerGuard`, 60 FPS 4K Source)

Before `FramePacer` (`f4ec962`), default 15.6 ms Windows `thread::sleep` granularity caused a 30 FPS cap on 60 FPS video to miss every 2nd/3rd frame (`~23.1 FPS`, 168–172 presented frames per 7.32s loop). After `FramePacer` (`dfd3a25` / `2671a25`):

| Target FPS Cap | Actual Presented FPS | Presented / Pacing Skipped | Late Resyncs | Avg Jitter | Max Jitter | Loop Elapsed |
|---:|---:|---:|---:|---:|---:|---:|
| **15 FPS** | **15.03 FPS** | `110 / 330` | `0` | **0.21 ms** | `0.70–2.07 ms` | `7.318 s` |
| **24 FPS** | **24.05 FPS** | `176 / 264` | `0` | `8.31 ms` *(3:2 pulldown on 60 FPS)* | `9.12–9.61 ms` | `7.318 s` |
| **30 FPS** | **30.06 FPS** | `220 / 220` | `0` | **0.24 ms** | `0.71–1.17 ms` | `7.318 s` |
| **60 FPS** | **59.99 FPS** | `439 / 1` | `0` | **0.23 ms** | `0.86–1.95 ms` | `7.318 s` |

## 2. 60-Second Sustained Benchmarks (Avg / Peak)

| Scenario | Procs (WV2) | WS Avg / Peak | Priv Avg / Peak | ShrVRAM Avg / Peak | CPU Avg / Peak | GPU 3D Avg / Peak | VidDec Avg / Peak | Copy / VidProc | Handles / Threads |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Idle Minimized** | 1 (0) | **23.07 / 23.10 MB** | **9.75 / 9.80 MB** | 0.0 / 0.0 MB | 0.00 / 0.00% | 0.00 / 0.00% | 0.00 / 0.00% | 0.0 / 0.0% | 375.9 / 39.9 |
| **Single 4K @ 30 FPS** | 1 (0) | 247.79 / 247.90 MB | 251.33 / 251.50 MB | 201.3 / 201.3 MB | 0.17 / 0.29% | 16.38 / 19.30% | 19.89 / 24.10% | 0.0 / 0.0% | 712.9 / 52.8 |
| **Dual 4K Identical @ 30 FPS** | 1 (0) | 247.31 / 247.60 MB | 250.73 / 250.90 MB | 217.9 / 217.9 MB | 0.18 / 0.24% | 25.66 / 32.50% | 15.76 / 20.40% | 0.0 / 0.0% | 723.8 / 54.0 |
| **Paused Dual 4K** | 1 (0) | **68.97 / 69.00 MB** | **76.33 / 76.40 MB** | **8.9 / 8.9 MB** | 0.00 / 0.00% | 0.00 / 0.00% | 0.00 / 0.00% | 0.0 / 0.0% | 688.9 / 49.8 |

*Telemetry note*: In dual-monitor mode, `frames_presented` counts decode loop iterations where *any* subscriber presented a frame; if two 30 FPS monitors initialize their pacers half a frame apart (~16 ms), each monitor presents at 30 FPS while the union loop count can reach 440 (`60.12 FPS`). Per-monitor pacing itself remains locked to `target_fps`.

## 3. 30-Minute Continuous Dual-Monitor 4K Soak (`run_soak_30m.ps1`)

| Minute | WS (MB) | Private (MB) | Shared VRAM (MB) | GPU 3D (%) | VidDec (%) | Copy (%) | Handles | Threads |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **01** | 246.9 | 249.9 | 217.9 | 28.0 | 15.5 | 0.0 | 724 | 52 |
| **05** | 248.3 | 251.1 | 200.1 | 23.3 | 14.3 | 0.0 | 712 | 51 |
| **10** | 248.1 | 250.9 | 200.1 | 24.3 | 14.4 | 0.0 | 710 | 50 |
| **15** | 248.6 | 251.2 | 200.1 | 25.4 | 16.3 | 0.0 | 710 | 48 |
| **20** | 264.0 | 266.6 | 215.2 | 28.3 | 15.8 | 0.0 | 712 | 49 |
| **25** | 273.9 | 276.5 | 225.2 | 16.5 | 16.5 | 0.0 | 710 | 47 |
| **30** | 274.7 | 277.3 | 225.2 | 15.2 | 14.6 | 0.0 | 711 | 48 |

- **Total loops completed**: **`254`** (~`31.0 min` of continuous 4K playback, zero stalls).
- **Error log lines**: **`0`**.
- **Remaining processes after exit**: **`0`**.
- **Handles / Threads**: `724 → 711` (**-13**), `52 → 48` (**-4**) — **zero handle or thread leak**.
- **Memory stability**: `+27.8 MB` WS over 30 min (`246.9 → 274.7 MB`, plateaued at `~274 MB` from min 25–30).

## 4. 20-Cycle Tray / Minimized Start-Stop
- Cycle 1: `WS=114.9 MB`, `Priv=158.5 MB`, `Handles=715`, `Threads=54`
- Cycle 20: `WS=63.1 MB`, `Priv=53.8 MB`, `Handles=632`, `Threads=51`
- Zero leaked processes or orphaned desktop hosts.
