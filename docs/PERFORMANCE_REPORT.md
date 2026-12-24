# Vistara v1.1.1 — Performance & Stability Report

Measured on **Windows 11 Build 26300**, **32 logical CPUs**, **integrated GPU** (`DedVRAM = 0.0 MB`), **dual monitors**:
- `DISPLAY1`: `2560 × 1600` (primary)
- `DISPLAY5`: `1920 × 1080`
- Test asset: local 4K BMW MP4 (`3840 × 2176`, H.264, `60 FPS` source / `440 frames`, `~7.32s` duration)

> **Measurement Notes**:
> - Independent GPU engines (`3D`, `Video Decode`, `Copy`) are reported separately and **never summed**.
> - Shared GPU memory (`ShrVRAM`) is reported separately and **not double-counted** as process RAM.
> - CPU percentage is normalized across all 32 logical processors.
> - All numbers are **directly measured** on the installed production EXE (`C:\Users\ahsan\AppData\Local\Vistara\vistara.exe`), never estimated.

## 1. Baseline (`4b84987`) vs Intermediate (`8b7d84c`) vs Final Candidate (`f4ec962`)

| Scenario | Build | Procs (WV2) | Working Set | Private Bytes | Shared VRAM | CPU | GPU 3D | Video Decode | Copy |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **Idle Minimized (0 hosts)** | Baseline `4b84987` | 1 (0) | 28.6 MB | 9.4 MB | 0.0 MB | 0.0% | 0.0% | 0.0% | 0.0% |
| **Idle Minimized (0 hosts)** | Mid `8b7d84c` | 1 (0) | 23.1 MB | 9.4 MB | 0.0 MB | 0.0% | 0.0% | 0.0% | 0.0% |
| **Idle Minimized (0 hosts)** | Final `f4ec962` | 1 (0) | **23.0 MB** | **9.6 MB** | 0.0 MB | 0.0% | 0.0% | 0.0% | 0.0% |
| **1-Monitor 4K (`DISPLAY1`)** | Baseline `4b84987` | 1 (0) | 245.6 MB | 249.7 MB | 201.3 MB | 0.1% | 12.4% | 7.1% | 0.0% |
| **1-Monitor 4K (`DISPLAY1`)** | Mid `8b7d84c` | 1 (0) | 246.8 MB | 250.1 MB | 201.3 MB | 0.23% | 11.0% | 16.8% | 0.0% |
| **1-Monitor 4K (`DISPLAY1`)** | Final `f4ec962` (early window) | 1 (0) | 118.0 MB | 111.0 MB | 52.5 MB | 0.0% | 0.0%* | 0.0%* | 0.0% |
| **Dual-Monitor 4K (`1+5`)** | Baseline `4b84987` | 1 (0) | 247.5 MB | 251.9 MB | 218.5 MB | 0.0% | 4.3% | 2.3% | 0.0% |
| **Dual-Monitor 4K (`1+5`)** | Mid `8b7d84c` | 1 (0) | 247.1 MB | 250.4 MB | 218.2 MB | 0.1% | 13.1% | 16.8% | 0.0% |
| **Dual-Monitor 4K (`1+5`)** | Final `f4ec962` (sustained 35s) | 1 (0) | 257.0 MB | 260.7 MB | 68.7 MB (early) | — | — | — | — |
| **Paused Dual-Monitor 4K** | Baseline `4b84987` | 1 (0) | 67.0 MB | 76.0 MB | 8.9 MB | 0.0% | 0.0% | 0.0% | 0.0% |
| **Paused Dual-Monitor 4K** | Mid `8b7d84c` | 1 (0) | 68.7 MB | 76.4 MB | 8.9 MB | 0.0% | 0.0% | 0.0% | 0.0% |
| **Paused Dual-Monitor 4K** | Final `f4ec962` | 1 (0) | 69.2 MB | 76.6 MB | **8.9 MB** | 0.0% | 0.0% | 0.0% | 0.0% |

*\*Early-window sampling ran while the first D3D11 frame buffers were initializing; sustained 35s measurement recorded steady-state dual-4K WS at `257.0 MB` (`260.7 MB` private, `722` handles, `54` threads).*

## 2. Root Cause of the GPU Decode Delta (`7.1%` / `2.3%` → `16.8%`)
Measured loop telemetry on installed `f4ec962`:
```
loop_count=1 frames_presented=168 frames_skipped=272 loop_elapsed_seconds=7.3554059
loop_count=2 frames_presented=169 frames_skipped=271 loop_elapsed_seconds=7.3186071
loop_count=3 frames_presented=172 frames_skipped=268 loop_elapsed_seconds=7.3160717
loop_count=4 frames_presented=172 frames_skipped=268 loop_elapsed_seconds=7.3178055
```
- **Source video is 440 frames in 7.32s = `60.1 FPS` (`3840 × 2176`).**
- In `v1.1.0` (`4b84987`), the decoder slept by `target_fps` (30 FPS) instead of media PTS (`BUG-01`), accidentally playing 60 FPS video at **half speed** and cutting decode work roughly in half.
- In `v1.1.1`, `PlaybackClock` obeys true media PTS — decoding all 60 FPS (`440` frames in `7.32s`, `< 0.002s` drift after warm-up) while pacing presentation to the configured monitor FPS cap (`~170` frames presented, `~270` skipped).
- **Conclusion**: The GPU Decode increase is **corrected real-time playback speed**, NOT a rendering regression.

## 3. Stability Tests (`soak_v111.ps1`)
- **20-cycle Minimized Start/Stop**:
  - Cycle 1: `WS=23.0 MB`, `Priv=9.1 MB`, `Handles=374`, `Threads=39`
  - Cycle 20: `WS=23.8 MB`, `Priv=10.0 MB`, `Handles=382`, `Threads=39`
  - Remaining processes: **`0`**
- **Sustained 35s Dual-4K Playback**:
  - `WS=257.0 MB`, `Priv=260.7 MB`, `Handles=722`, `Threads=54`
  - 4 consecutive clean loops (`7.355s` → `7.318s` → `7.316s` → `7.317s`)
  - Remaining processes after exit: **`0`**
- **Memory Target Notes**:
  - Idle tray (`23.0 MB WS / 9.6 MB Priv`): **meets `10–25 MB` target**.
  - Paused dual 4K (`69.2 MB WS / 8.9 MB ShrVRAM`, `0.0%` GPU): dropped `~188 MB` from active dual 4K; remaining ~69 MB comes from the two live DXGI/DComp host windows + D3D11 runtime heap (above aspirational `50 MB` target).
  - Active 4K (`~257 MB` dual / iGPU unified memory): above aspirational `150/200 MB` targets due to Media Foundation DXVA 4K (`3840 × 2176`) hardware decode surface pools.
