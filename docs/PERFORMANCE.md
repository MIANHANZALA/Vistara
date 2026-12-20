# Performance Benchmarks & Architecture Comparison

All figures below were measured directly on the same PC using installed production builds (`--minimized` where noted). Nothing is estimated or hardcoded.

## Test System
- **OS:** Windows 11 Build 26300 (x64)
- **CPU:** 32 logical threads
- **GPU:** Integrated GPU (`0.0 MB` dedicated VRAM; Windows maps GPU buffers into Shared GPU Memory inside process Working Set)
- **Displays:** `DISPLAY1` (`2560×1600`), `DISPLAY5` (`1920×1080`)
- **Test Media:** Local 4K MP4 (`3840×2176`, H.264, `target_fps = 30`)

## Full Comparison

| Scenario | Build / Renderer | Procs (WebView2) | Total WS (MB) | Private (MB) | Shared VRAM (MB) | App-Only WS* (MB) | CPU (32 logical) | GPU 3D | Video Decode | Copy |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Idle (Tray)** | Phase 1 (`fe6ee1a`) | 1 (0) | 21.0 | 8.9 | 0.0 | 21.0 | ~0.0% | 0.0% | 0.0% | 0.0% |
| **Idle (Tray)** | CPU-only GDI (`1bf7eef`) | 1 (0) | 21.6 | 8.9 | 0.0 | 21.6 | 0.00% | 0.0% | 0.0% | 0.0% |
| **Idle (Tray)** | **v1.1.0 D3D11 (`ff259c5`)** | **1 (0)** | **23.0** | **8.9** | **0.0** | **23.0** | **0.00%** | **0.0%** | **0.0%** | **0.0%** |
| **UI Open (Settled)** | Phase 1 (WebView2 UI) | 7 (6) | 958.3 | 670.4 | 546.6 | 411.7 | — | 0.0% | 0.0% | 0.0% |
| **Dual 4K (w/ UI Open)** | Before minimize-destroy fix | 7 (6) | 1,039.1 | — | — | — | 0.1% | 31.5% total | — | — |
| **Paused Dual 4K** | D3D11 `VideoProcessor` (`6512f43`) | 1 (0) | 62.7 | 73.6 | 6.9 | 55.8 | 0.00% | 0.0% | 0.0% | 0.0% |
| **Paused Dual 4K** | **v1.1.0 D3D11 NV12 (`ff259c5`)** | **1 (0)** | **66.9** | **75.8** | **8.9** | **58.0** | **0.00%** | **0.0%** | **0.0%** | **0.0%** |
| **1-Monitor 4K** | Phase 1 (WebView2) | 7 (6) | 565.3 | 319.9 | 322.6 | 242.7 | — | 10.0% | 21.0% | — |
| **1-Monitor 4K** | CPU-only GDI (`1bf7eef`) | 1 (0) | 848.4 | 889.6 | 0.0 | 848.4 | 7.30% | 0.0% | 0.0% | 0.0% |
| **1-Monitor 4K** | D3D11 `VideoProcessor` (`6512f43`) | 1 (0) | 308.4 | 326.6 | 260.6 | 47.8 | 0.07% | 0.0% | 11.0% | 0.0% |
| **1-Monitor 4K** | **v1.1.0 D3D11 NV12 (`ff259c5`)** | **1 (0)** | **254.3** | **251.2** | **201.3** | **53.0** | **0.11%** | **18.2%** | **10.3%** | **0.0%** |
| **Dual-Monitor 4K** | Phase 1 (WebView2) | 8 (7) | 757.4 | 477.8 | 579.8 | 177.6 | — | 16.0% | 41.0% | — |
| **Dual-Monitor 4K** | CPU-only GDI (`1bf7eef`) | 1 (0) | 821.3 | 886.9 | 0.0 | 821.3 | 7.50% | 0.0% | 0.0% | 0.0% |
| **Dual-Monitor 4K** | D3D11 `VideoProcessor` (`6512f43`) | 1 (0) | 390.1 | 420.5 | 351.9 | 38.2 | 0.13% | 0.0% | 9.3% | 0.0% |
| **Dual-Monitor 4K** | **v1.1.0 D3D11 NV12 (`ff259c5`)** | **1 (0)** | **246.6** | **250.9** | **218.6** | **28.0** | **0.08%** | **19.2%** | **10.1%** | **0.0%** |

*\*App-Only WS = `Total WS - Shared VRAM`. On discrete GPUs with dedicated VRAM, Task Manager reports only the smaller system-RAM footprint in the Memory column.*

## Key Architectural Trade-offs
1. **Minimize-to-tray destruction:** Eliminates ~660 MB of WebView2 UI memory immediately on minimize (`_`) or close (`X`), leaving a single `vistara.exe` process.
2. **NV12 HLSL shader vs `ID3D11VideoProcessor`:**
   - The shared `NV12 → BGRA` HLSL shader cuts **143.5 MB RAM (-37%)** and **169.6 MB private memory (-40%)** on dual 4K playback compared to per-monitor `ID3D11VideoProcessor`.
   - Trade-off: color conversion runs on the GPU 3D engine (`~18–19%` on this integrated GPU) rather than the dedicated Video Processor engine (`0.0%` 3D).
3. **Shared multi-monitor decode:** Both monitors sample from a single hardware-decoded `NV12` texture, so dual-monitor 4K CPU (`0.08%`) and RAM (`246.6 MB`) stay virtually identical to single-monitor 4K (`254.3 MB`).
4. **DWM disclaimer:** Windows Desktop Window Manager (`dwm.exe`) independently consumes GPU resources to composite the desktop.

## Tuning Tips for Lower Resource Usage
- **Minimize or close the UI window** after applying a wallpaper so WebView2 unloads completely.
- Use **Custom** resolution (`1920×1080`) and **24–30 FPS** for lower VRAM and GPU usage on laptops.
- Enable **Pause on Fullscreen** and **Pause on Battery Saver** in **Settings**.
- Static wallpapers use native `IDesktopWallpaper` COM with **zero** live renderer overhead.
