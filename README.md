<div align="center">
  <img alt="Vistara — Open-Source Windows Wallpaper Engine" src="docs/images/banner.jpg" width="100%" />

  <h1>Vistara</h1>

  <p>
    <strong>Lightweight, open-source Windows desktop wallpaper engine</strong> built with <strong>Rust</strong>, <strong>Tauri 2</strong>, <strong>Direct3D 11</strong>, <strong>Media Foundation</strong>, and <strong>React + TypeScript</strong>.<br />
    No accounts. No subscriptions. No ads. No telemetry.
  </p>

  <p>
    <a href="https://github.com/MIANHANZALA/Vistara/releases/latest">
      <img alt="Latest Release" src="https://img.shields.io/github/v/release/MIANHANZALA/Vistara?style=for-the-badge&color=38BDF8" />
    </a>
    <a href="LICENSE">
      <img alt="MIT License" src="https://img.shields.io/github/license/MIANHANZALA/Vistara?style=for-the-badge&color=6366F1" />
    </a>
    <a href="https://github.com/MIANHANZALA/Vistara/actions/workflows/windows-build.yml">
      <img alt="Windows Build" src="https://img.shields.io/github/actions/workflow/status/MIANHANZALA/Vistara/windows-build.yml?branch=main&style=for-the-badge&label=CI" />
    </a>
    <img alt="Platform Windows 10/11 x64" src="https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0EA5E9?style=for-the-badge" />
  </p>

  <p>
    <a href="https://github.com/MIANHANZALA/Vistara/releases/latest"><strong>⬇ Download v1.1.1</strong></a> ·
    <a href="#screenshots">Screenshots</a> ·
    <a href="#architecture">Architecture</a> ·
    <a href="#performance-benchmarks">Benchmarks</a> ·
    <a href="docs/INSTALLATION.md">Installation Guide</a> ·
    <a href="docs/BUILDING.md">Build from Source</a> ·
    <a href="docs/TROUBLESHOOTING.md">Troubleshooting</a>
  </p>
</div>

---

## Why Vistara?

Most desktop wallpaper engines either lock features behind paid storefronts or run a persistent Chromium browser process behind your desktop icons. **Vistara v1.1.1** combines a **native zero-copy D3D11 + Media Foundation hardware video renderer** with an **on-demand UI shell** that unloads completely when minimized or closed to the system tray.

- **~23 MB RAM & 0% GPU** when idle in the system tray.
- **~28 MB app memory** (+ shared GPU 4K video buffers) during dual-monitor 4K MP4 playback.
- **0.08% CPU** across 32 logical cores during dual-monitor 4K hardware playback.
- **Single `vistara.exe` process** — zero WebView2 subprocesses while playing native video wallpapers.

---

## Screenshots

### Discover & Quick Quality Controls
![Vistara Discover Screen](docs/images/discover.png)

### Live Wallpapers & Browse Grid
![Vistara Live Wallpapers Library](docs/images/library.png)

### Wallpaper Details, Preview & Direct Local Apply
![Vistara Wallpaper Detail Preview](docs/images/detail-preview.jpg)

### Multi-Monitor Topology & Per-Display Controls
![Vistara Multi-Monitor Management](docs/images/monitors.png)

### Scheduled Playlists & Automation
![Vistara Playlists and Schedules](docs/images/playlists.png)

### Settings & Performance Profiles
![Vistara Settings Interface](docs/images/settings.png)

---

## Key Features

- **Native Hardware Video Renderer (v1.1.0)**
  - Clean-room **Direct3D 11 + Media Foundation + DirectComposition** zero-copy pipeline (`MFCreateDXGIDeviceManager` → GPU-resident `NV12` `ID3D11Texture2D` → shared `NV12 → BGRA` BT.709 HLSL shader → `DXGI_SWAP_EFFECT_FLIP_DISCARD` swap chain attached to `WorkerW`).
  - Dual-monitor playback of the same video **shares a single hardware decoder and single GPU `NV12` texture**.
  - Automatic fallback to **CPU-only Media Foundation + Win32 GDI** (`WS_EX_LAYERED` for Windows 11 24H2+) and then **WebView2** for unsupported formats, shaders, or HTML plugins.
- **On-Demand UI Shell (Phase 1 Lifecycle)**
  - Both **minimizing (`_`)** and **closing (`X`)** the main window destroy the WebView2 UI process tree immediately when *Minimize to System Tray* is enabled, freeing ~660 MB while live wallpapers keep running uninterrupted.
  - Left-click the system tray icon or choose **Open Vistara** to recreate the UI on demand.
- **Static Wallpapers**
  - Applied per monitor via native Windows **`IDesktopWallpaper` COM** (`SPI_SETDESKWALLPAPER` fallback) with zero persistent renderer overhead.
  - Safely saves and restores your previous Windows wallpaper when removing a wallpaper.
- **Safe Local Import (`Add from PC`)**
  - Native Win32 `IFileOpenDialog` picker copies selected images/videos into `%LOCALAPPDATA%\Vistara\library\`.
  - Original user files are never modified or deleted; imported records are strictly isolated from cache cleanup and LRU pruning.
  - Automatic thumbnails/posters and direct **Apply to Desktop** / **Remove from Desktop** controls with verified success/failure notifications.
- **Multi-Monitor, Custom Resolution & FPS**
  - Per-Monitor V2 DPI-aware rectangle math supporting mixed scaling percentages, multiple resolutions, and negative virtual-screen coordinates.
  - Editable **Custom** width, height, and target FPS (`15–144` FPS) inputs with keyboard typing, selection, and paste support.
  - Independent wallpapers per display or `Span` across displays with `Fill`, `Fit`, `Stretch`, `Center`, and `Span` fit modes.
- **Playlists, Schedules & Smart Auto-Pause**
  - Event-driven Win32 monitoring automatically pauses decoding on **fullscreen apps/games**, **workstation lock**, **sleep/suspend**, or **Battery Saver**.
  - Scheduled rotation playlists with day/night windows, weekly rules, shuffle, and transition settings.
- **Sandboxed Plugins & SQLite Persistence**
  - Capability-restricted `vistara-plugin.json` manifest allowlist (`mouse_input`, `system_metrics`, `audio_reactive`) with path-traversal protection.
  - Local SQLite (WAL mode) persistence with non-destructive versioned migrations.

---

## Architecture

```mermaid
flowchart LR
  UI["React + TypeScript UI (On-Demand WebView2)"] -->|Tauri IPC| Engine["Rust WallpaperEngine"]
  Engine --> Static["Static: IDesktopWallpaper COM"]
  Engine --> D3D["Primary Video: D3D11 + MF Zero-Copy NV12 Shader"]
  D3D -->|Fallback| CPU["Fallback: CPU MF + Win32 GDI"]
  CPU -->|Fallback| WV["Fallback: WebView2 Live Host (Shaders / .webm / Plugins)"]
  D3D --> WW["Win32 WorkerW / Progman"]
  CPU --> WW
  WV --> WW
```

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for full details on window lifecycle, `WorkerW` attachment on Windows 11 24H2+, shared decode streams, and security boundaries.

---

## Supported Formats & Quality Modes

| Category | Formats / Modes | Renderer |
|---|---|---|
| **Static Images** | `.jpg`, `.jpeg`, `.png`, `.webp`, `.bmp` | Native Windows `IDesktopWallpaper` COM |
| **Native Video** | `.mp4`, `.m4v`, `.mov`, `.wmv`, `.avi`, `.mkv` | D3D11 + Media Foundation (CPU-GDI fallback) |
| **Fallback / Web** | `.webm`, WebGL2 shaders, particles, HTML plugins | `WorkerW`-attached WebView2 host |

| Quality Mode | Resolution | Notes |
|---|---|---|
| **Live 1080** | `1920 × 1080` | Low power draw for 1080p displays |
| **2K** | `2560 × 1440` | Recommended default for QHD monitors |
| **4K** | `3840 × 2160` | Full UHD without unnecessary upscaling |
| **Custom** | User-defined | Custom width, height, and FPS (`15–144`) |

---

## Performance Benchmarks

Measured on Windows 11 Build 26300 (x64, 32 logical threads, integrated GPU with `0.0 MB` dedicated VRAM) using the installed production binary (`--minimized`) with a **3840×2176 @ 30 FPS MP4** on `DISPLAY1` (`2560×1600`) and `DISPLAY5` (`1920×1080`):

| Scenario | Renderer | Procs (WebView2) | Total WS | Private | Shared VRAM | App-Only WS* | CPU (32 logical) | GPU 3D / VidDec |
|---|---|---:|---:|---:|---:|---:|---:|---|
| **Idle (Tray)** | **v1.1.0 D3D11** | **1 (0)** | **23.0 MB** | **8.9 MB** | **0.0 MB** | **23.0 MB** | **0.00%** | **0.0% / 0.0%** |
| **Paused Dual 4K** | **v1.1.0 D3D11** | **1 (0)** | **66.9 MB** | **75.8 MB** | **8.9 MB** | **58.0 MB** | **0.00%** | **0.0% / 0.0%** |
| **1-Monitor 4K** | Phase 1 (WebView2) | 7 (6) | 565.3 MB | 319.9 MB | 322.6 MB | 242.7 MB | — | 10% / 21% |
| **1-Monitor 4K** | CPU-only GDI | 1 (0) | 848.4 MB | 889.6 MB | 0.0 MB | 848.4 MB | 7.30% | 0.0% / 0.0% |
| **1-Monitor 4K** | **v1.1.0 D3D11 (NV12)** | **1 (0)** | **254.3 MB** | **251.2 MB** | **201.3 MB** | **53.0 MB** | **0.11%** | **18.2% / 10.3%** |
| **Dual-Monitor 4K** | Phase 1 (WebView2) | 8 (7) | 757.4 MB | 477.8 MB | 579.8 MB | 177.6 MB | — | 16% / 41% |
| **Dual-Monitor 4K** | CPU-only GDI | 1 (0) | 821.3 MB | 886.9 MB | 0.0 MB | 821.3 MB | 7.50% | 0.0% / 0.0% |
| **Dual-Monitor 4K** | **v1.1.0 D3D11 (NV12)** | **1 (0)** | **246.6 MB** | **250.9 MB** | **218.6 MB** | **28.0 MB** | **0.08%** | **19.2% / 10.1%** |

*\*On integrated GPUs, Windows counts shared GPU frame buffers inside the process Working Set. Windows Desktop Window Manager (DWM) independently uses GPU resources for desktop composition.*

See [docs/PERFORMANCE.md](docs/PERFORMANCE.md) for the full breakdown, including the `ID3D11VideoProcessor` vs HLSL `NV12` shader trade-off.

---

## System Requirements

- **OS:** Windows 10 (1903+) or Windows 11 (x64)
- **GPU:** DirectX 11-capable GPU recommended for hardware video decoding (automatic CPU-GDI fallback available)
- **Runtime:** Microsoft Edge WebView2 Runtime (pre-installed on Windows 10/11)

---

## Installation

Download the latest release from **[GitHub Releases](https://github.com/MIANHANZALA/Vistara/releases/latest)**:

- **NSIS Installer (Recommended):** `Vistara_1.1.0_x64-setup.exe`
- **WiX MSI Installer:** `Vistara_1.1.0_x64_en-US.msi`
- **Portable Executable:** `vistara.exe`
- **Checksums:** `SHA256SUMS.txt`

Verify integrity in PowerShell:
```powershell
Get-FileHash .\Vistara_1.1.0_x64-setup.exe -Algorithm SHA256
```

- **Portable usage:** Put `vistara.exe` in any writable folder and run it directly (`--minimized` starts directly in the system tray).
- **Upgrading:** Running the new installer preserves all data under `%LOCALAPPDATA%\Vistara\` (`vistara.db`, `library/`, `cache/`, `plugins/`, `logs/`).
- **SmartScreen:** Because open-source builds are unsigned, verify the SHA-256 hash, click **More info**, and choose **Run anyway**.

Full instructions: [docs/INSTALLATION.md](docs/INSTALLATION.md)

---

## Building from Source

```powershell
git clone https://github.com/MIANHANZALA/Vistara.git
cd Vistara
npm ci
npm run lint
npm run test
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
npm run tauri:build
```

Detailed setup & troubleshooting: [docs/BUILDING.md](docs/BUILDING.md)

---

## Documentation

- [Installation & User Setup Guide](docs/INSTALLATION.md)
- [Architecture Overview](docs/ARCHITECTURE.md)
- [Building from Source](docs/BUILDING.md)
- [Performance Benchmarks & Analysis](docs/PERFORMANCE.md)
- [Troubleshooting & FAQ](docs/TROUBLESHOOTING.md)
- [Catalog Providers](docs/CATALOG_PROVIDERS.md)
- [Plugin SDK Guide](docs/PLUGINS.md)
- [Changelog](CHANGELOG.md) · [Roadmap](ROADMAP.md) · [Known Issues](BUGS.md)
- [Contributing](CONTRIBUTING.md) · [Code of Conduct](CODE_OF_CONDUCT.md) · [Security Policy](SECURITY.md)
- [Third-Party Notices](docs/THIRD_PARTY_NOTICES.md)

---

## Contributing & License

Contributions, bug reports, and feature ideas are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) before opening a pull request.

Vistara is released under the **[MIT License](LICENSE)**. No proprietary code or assets from commercial wallpaper engines are included. See [docs/THIRD_PARTY_NOTICES.md](docs/THIRD_PARTY_NOTICES.md) for all open-source dependency credits.
