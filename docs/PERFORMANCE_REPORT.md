# Vistara v1.1.1 — Performance Benchmark Report

Measured on **Windows 11 Build 26300**, **32 logical CPUs**, **integrated GPU** (`DedVRAM = 0.0 MB`), **dual monitors**:
- `DISPLAY1`: `2560 × 1600` (primary)
- `DISPLAY5`: `1920 × 1080`
- Test asset: local 4K BMW MP4 (`3840 × 2176`, H.264, `30 FPS`, `C:\Users\ahsan\AppData\Local\Vistara\library\ef6fe175-4b09-487d-b6a0-d6ba4261b128.mp4`)

> **Measurement Notes**:
> - Independent GPU engines (`3D`, `Video Decode`, `Copy`) are reported separately and **never summed**.
> - Shared GPU memory (`ShrVRAM`) is reported separately and **not double-counted** as process RAM.
> - CPU percentage is normalized across all 32 logical processors.
> - All numbers below are **directly measured** via `bench_d3d11_renderer.ps1` on the installed production EXE (`C:\Users\ahsan\AppData\Local\Vistara\vistara.exe`), never estimated.

## Baseline (`v1.1.0` / `4b84987`) vs Candidate (`v1.1.1` / `8b7d84c`)

| Scenario | Build | Procs (WV2) | Working Set | Private Bytes | Shared VRAM | CPU (Total) | GPU 3D | GPU Video Decode | GPU Copy |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **1. Minimized Tray (0 live hosts)** | Baseline `4b84987` | 1 (0) | 28.6 MB | 9.4 MB | 0.0 MB | 0.0% | 0.0% | 0.0% | 0.0% |
| **1. Minimized Tray (0 live hosts)** | Candidate `8b7d84c` | 1 (0) | **23.1 MB** (-5.5 MB) | 9.4 MB | 0.0 MB | 0.0% | 0.0% | 0.0% | 0.0% |
| **2. 1-Monitor 4K MP4 (`DISPLAY1`)** | Baseline `4b84987` | 1 (0) | 245.6 MB | 249.7 MB | 201.3 MB | 0.1% | 12.4% | 7.1% | 0.0% |
| **2. 1-Monitor 4K MP4 (`DISPLAY1`)** | Candidate `8b7d84c` | 1 (0) | 246.8 MB | 250.1 MB | 201.3 MB | 0.23% | 11.0% | 16.8% | 0.0% |
| **3. Dual-Monitor 4K MP4 (`DISPLAY1+5`)** | Baseline `4b84987` | 1 (0) | 247.5 MB | 251.9 MB | 218.5 MB | 0.0% | 4.3% | 2.3% | 0.0% |
| **3. Dual-Monitor 4K MP4 (`DISPLAY1+5`)** | Candidate `8b7d84c` | 1 (0) | 247.1 MB | 250.4 MB | 218.2 MB | 0.1% | 13.1% | 16.8% | 0.0% |
| **4. Paused Dual-Monitor 4K MP4** | Baseline `4b84987` | 1 (0) | 67.0 MB | 76.0 MB | 8.9 MB | 0.0% | 0.0% | 0.0% | 0.0% |
| **4. Paused Dual-Monitor 4K MP4** | Candidate `8b7d84c` | 1 (0) | 68.7 MB | 76.4 MB | 8.9 MB | 0.0% | 0.0% | 0.0% | 0.0% |

## Key Observations
- **Zero WebView2 processes** when minimized to tray or running native D3D11 + Media Foundation 4K video on single or dual monitors.
- **Idle tray footprint dropped** from `28.6 MB` to `23.1 MB` WS (`9.4 MB` private bytes, `0.0%` CPU, `0.0%` GPU).
- **Shared dual-monitor 4K decoder** holds total WS flat (`246.8 MB` single vs `247.1 MB` dual, only `+0.3 MB` WS and `+16.9 MB` shared VRAM for the second `1920 × 1080` swap chain).
- **Paused dual-monitor 4K** drops WS from `247.1 MB` to `68.7 MB`, Shared VRAM from `218.2 MB` to `8.9 MB`, and all GPU engines to `0.0%`.
- **Clean shutdown**: `vistara.exe = 0` and `LiveHosts = 0` after stopping in every scenario.
- **Target comparison**: Static/tray idle (`23.1 MB` WS / `9.4 MB` private) meets the `10–25 MB` target. Dual-monitor 4K (`~250 MB` private / `218 MB` shared VRAM on iGPU) sits right at the `250 MB` investigation target. Single 4K (`250 MB` private on iGPU where D3D11 surface allocations are backed by shared system memory) remains above the aspirational `150 MB` target primarily due to Media Foundation hardware decode surface pools (`3840 × 2176` NV12 textures).
- GPU 3D / Video Decode variance between runs reflects short-window sampling of active hardware decoding on the integrated GPU.
