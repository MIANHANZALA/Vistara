# Vistara v1.1.1 — Performance, GPU Optimization & 60-Minute Soak Report

Measured on **Windows 11 Build 26300**, **32 logical CPUs**, **integrated GPU** (`DedVRAM = 0.0 MB`), **dual monitors**:
- `DISPLAY1`: `2560 × 1600` (primary)
- `DISPLAY5`: `1920 × 1080`
- Primary 4K asset: H.264 MP4 (`3840 × 2176`, `60.1 FPS` source / `440 frames`, `~7.32 s` duration)
- Disposable test assets: `1080p@30`, `1440p@30`, `1080p alt@30`, `1080p VFR`

> **Measurement Notes**:
> - Independent GPU engines (`3D`, `Video Decode`, `Copy`, `Video Processing`) are reported separately and **never summed**.
> - Shared GPU memory (`ShrVRAM`) is reported separately and **not double-counted** as process RAM.
> - CPU percentage is normalized across all 32 logical processors.
> - All numbers below are **directly measured** on installed `Vistara v1.1.1` (`%LOCALAPPDATA%\Vistara\vistara.exe`), never estimated.

## 1. Frame Pacing Matrix (`FramePacer` + `HighResTimerGuard`, 60 FPS 4K Source)

| Target Cap | Actual Presented FPS | Presented / Skipped | Late Resyncs | Avg Jitter | Max Jitter | Loop Elapsed |
|---:|---:|---:|---:|---:|---:|---:|
| **15 FPS** | **15.03 FPS** | `110 / 330` | `0` | **0.21 ms** | `0.70–2.07 ms` | `7.318 s` |
| **24 FPS** | **24.05 FPS** | `176 / 264` | `0` | `8.31 ms` *(3:2 pulldown on 60 FPS)* | `9.12–9.61 ms` | `7.318 s` |
| **30 FPS** | **30.06 FPS** | `220 / 220` | `0` | **0.24 ms** | `0.71–1.17 ms` | `7.318 s` |
| **60 FPS** | **59.99 FPS** | `439 / 1` | `0` | **0.23 ms** | `0.86–1.95 ms` | `7.318 s` |

## 2. Dual-4K GPU Optimization Comparison (`1a45206`)

Cached per-presenter `ID3D11RenderTargetView`, unbound OM/SRV slots after `Draw`, and phase-locked shared-FPS subscribers via `FramePacer::sync_phase_from`:

| Metric (60s Sustained Dual 4K @ 30 FPS) | Pre-Opt (`2671a25`) | Post-Opt (`1a45206`) | Delta |
|---|---:|---:|---:|
| **GPU 3D Avg / Peak** | `25.66% / 32.50%` | **`18.16% / 21.80%`** | **-29.2% avg (-32.9% peak)** |
| **Dual Loop Presented / Skipped** | `440 / 0` (offset phases) | **`220 / 220`** | **-50% `CopySubresourceRegion` calls** |
| **Avg Jitter** | `16.67 ms` | **`0.43 ms`** | **-97.4%** |
| **Actual FPS** | `60.12` (union) | **`30.04 FPS`** (locked) | Exact target |
| **Working Set Avg / Peak** | `247.31 / 247.60 MB` | **`246.64 / 247.50 MB`** | `-0.67 MB` |
| **Private Bytes Avg / Peak** | `250.73 / 250.90 MB` | **`249.67 / 250.70 MB`** | `-1.06 MB` |

## 3. Full Scenario Matrix (Installed `v1.1.1`)

| Scenario | Duration | Procs (WV2) | WS Avg / Peak | Priv Avg / Peak | ShrVRAM Avg | CPU Avg | GPU 3D Avg / Peak | VidDec Avg / Peak | Copy | Actual FPS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Idle Minimized** | 60s | 1 (0) | **23.07 / 23.10 MB** | **9.75 / 9.80 MB** | 0.0 MB | 0.00% | 0.00 / 0.00% | 0.00 / 0.00% | 0% | — |
| **Main UI Open (idle)** | 6s | 2 (1) | 440.9 MB total | — | — | — | — | — | — | — |
| **Single 1080p @ 30 FPS** | 20s | 1 (0) | 137.95 / 138.1 MB | 129.17 / 129.4 MB | 93.8 MB | 0.11% | 6.78 / 7.0% | 4.38 / 4.9% | 0% | **29.99** |
| **Single 1440p @ 30 FPS** | 20s | 1 (0) | 164.88 / 165.0 MB | 155.88 / 155.9 MB | 117.4 MB | 0.12% | 9.50 / 10.0% | 7.15 / 8.0% | 0% | **29.99** |
| **Dual Different (`1080p + alt`)** | 20s | 1 (0) | 186.58 / 186.6 MB | 178.58 / 178.6 MB | 153.0 MB | 0.21% | 12.80 / 13.0% | 8.80 / 9.1% | 0% | **29.99** (both) |
| **Single 1080p VFR** | 20s | 1 (0) | 138.98 / 139.0 MB | 129.80 / 129.8 MB | 93.8 MB | 0.15% | 6.82 / 7.0% | 7.02 / 7.3% | 0% | **29.99** |
| **Single 4K @ 30 FPS** | 60s | 1 (0) | 247.79 / 247.9 MB | 251.33 / 251.5 MB | 201.3 MB | 0.17% | 16.38 / 19.3% | 19.89 / 24.1% | 0% | **30.06** |
| **Dual 4K Identical @ 30 FPS** | 60s | 1 (0) | 246.64 / 247.5 MB | 249.67 / 250.7 MB | 217.9 MB | 0.24% | 18.16 / 21.8% | 17.17 / 20.4% | 0% | **30.04** |
| **Mixed 30/60 FPS on 4K 60** | 20s | 1 (0) | 247.52 / 247.7 MB | 250.75 / 250.9 MB | 217.9 MB | 0.22% | 31.58 / 36.6% | 16.25 / 19.6% | 0% | **60.13** (stream) |
| **Paused Dual 4K** | 60s | 1 (0) | **68.97 / 69.0 MB** | **76.33 / 76.4 MB** | **8.9 MB** | 0.00% | 0.00 / 0.00% | 0.00 / 0.00% | 0% | — |

## 4. 60-Minute Continuous Dual-4K Memory Stability Soak (`1a45206`)

| Minute | WS (MB) | Private (MB) | Shared VRAM (MB) | Dedicated VRAM | GPU 3D (%) | VidDec (%) | Copy (%) | Handles | Threads |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **01** | 247.6 | 251.1 | 217.9 | 0.0 MB | 20.8 | 21.2 | 0.0 | 724 | 52 |
| **10** | 254.1 | 257.1 | 205.2 | 0.0 MB | 21.3 | 21.2 | 0.0 | 714 | 50 |
| **20** | 254.1 | 257.1 | 205.2 | 0.0 MB | 19.9 | 19.4 | 0.0 | 712 | 49 |
| **30** | 274.6 | 277.4 | 225.2 | 0.0 MB | 21.5 | 21.8 | 0.0 | 712 | 49 |
| **40** | 275.4 | 277.5 | 225.4 | 0.0 MB | 14.8 | 13.8 | 0.0 | 713 | 48 |
| **50** | 275.8 | 277.8 | 225.4 | 0.0 MB | 15.4 | 13.8 | 0.0 | 711 | 49 |
| **60** | **240.7** | **270.4** | **215.4** | 0.0 MB | 17.8 | 15.8 | 0.0 | 736 | 53 |

- **Result**: **No continuous memory leak.** Initial `+27 MB` rise from min 1 → min 30 is DXVA/Media Foundation surface pool warm-up; WS plateaued at `~275 MB` from min 30–50 and **returned to `240.7 MB` at min 60** (`-6.9 MB` vs min 1).
- **Loops completed**: **`494`** (`~60.3 min` continuous 4K playback, zero stalls).
- **Errors / Remaining processes**: **`0`** / **`0`**.
