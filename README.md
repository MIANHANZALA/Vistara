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
- **Exact `15 / 24 / 30 / 60 FPS` frame pacing** (`0.21–0.24 ms` avg jitter at 15/30/60 FPS, `0` late resyncs) decoupled from playback speed.
- **~18.2% GPU 3D & 0.24% CPU** (across 32 logical cores) during **dual-monitor 4K** hardware playback, with **29.2% lower GPU 3D** than pre-opt builds.
- **60-minute continuous dual-4K soak verified** (`494` loops, `0` errors, `0` leaked processes).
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

- **Native Hardware Video Renderer (`v1.1.1`)**
  - Clean-room **Direct3D 11 + Media Foundation + DirectComposition** zero-copy pipeline (`MFCreateDXGIDeviceManager` → GPU-resident `NV12` `ID3D11Texture2D` → shared `NV12 → BGRA` BT.601/BT.709/BT.2020 HLSL shader → cached `ID3D11RenderTargetView` + `DXGI_SWAP_EFFECT_FLIP_DISCARD` swap chain attached to `WorkerW`).
  - Lead-tolerance **`FramePacer`** + RAII **`HighResTimerGuard`** (`winmm.dll` `timeBeginPeriod(1)` active only while unpaused) locks presentation to `15 / 24 / 30 / 60 FPS` independently of media PTS playback speed.
  - Dual-monitor playback of the same video **shares a single hardware decoder and single GPU `NV12` texture**, phase-locking matching FPS caps to cut `CopySubresourceRegion` work in half.
  - Automatic fallback to **CPU-only Media Foundation + Win32 GDI** (`WS_EX_LAYERED` for Windows 11 24H2+) and then **WebView2** for unsupported formats, shaders, unmuted audio, CSS filters, or HTML plugins.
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

Measured on **Windows 11 Build 26300** (x64, 32 logical CPUs, integrated GPU with `0.0 MB` dedicated VRAM) using the installed **`v1.1.1`** production binary (`--minimized`) on `DISPLAY1` (`2560×1600`) and `DISPLAY5` (`1920×1080`):

| Scenario | Procs (WebView2) | WS Avg / Peak | Private Avg | Shared VRAM | CPU (32 logical) | GPU 3D Avg | VidDec Avg | Copy | Actual FPS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Idle (Tray, 60s)** | **1 (0)** | **23.07 / 23.10 MB** | **9.75 MB** | **0.0 MB** | **0.00%** | **0.00%** | **0.00%** | **0%** | — |
| **Paused Dual 4K (60s)** | **1 (0)** | **68.97 / 69.00 MB** | **76.33 MB** | **8.9 MB** | **0.00%** | **0.00%** | **0.00%** | **0%** | — |
| **Single 1080p @ 30 FPS** | 1 (0) | 137.95 / 138.1 MB | 129.17 MB | 93.8 MB | 0.11% | 6.78% | 4.38% | 0% | **29.99** |
| **Single 1440p @ 30 FPS** | 1 (0) | 164.88 / 165.0 MB | 155.88 MB | 117.4 MB | 0.12% | 9.50% | 7.15% | 0% | **29.99** |
| **Dual Different (`1080p + alt`)** | 1 (0) | 186.58 / 186.6 MB | 178.58 MB | 153.0 MB | 0.21% | 12.80% | 8.80% | 0% | **29.99** |
| **Single 1080p VFR** | 1 (0) | 138.98 / 139.0 MB | 129.80 MB | 93.8 MB | 0.15% | 6.82% | 7.02% | 0% | **29.99** |
| **Single 4K @ 30 FPS (60s)** | 1 (0) | 247.79 / 247.9 MB | 251.33 MB | 201.3 MB | 0.17% | 16.38% | 19.89% | 0% | **30.06** |
| **Dual 4K Identical @ 30 FPS (60s)** | **1 (0)** | **246.64 / 247.5 MB** | **249.67 MB** | **217.9 MB** | **0.24%** | **18.16%** | **17.17%** | **0%** | **30.04** |
| **60-min Dual-4K Soak** | **1 (0)** | **247.6 → 240.7 MB** | **251.1 → 270.4 MB** | **217.9 → 215.4 MB** | — | 14.8–21.5% | 13.8–21.8% | **0%** | **494 loops / 0 err** |

*Independent GPU engines (`3D`, `Video Decode`, `Copy`) are reported separately and never summed. Shared GPU memory (`ShrVRAM`) on integrated GPUs is reported separately and not double-counted as process RAM. Windows Desktop Window Manager (DWM) independently uses GPU resources for desktop composition.*

See [docs/PERFORMANCE_REPORT.md](docs/PERFORMANCE_REPORT.md) and [docs/PERFORMANCE.md](docs/PERFORMANCE.md) for the full frame-pacing matrix (`15/24/30/60 FPS`), before/after GPU optimization delta (`-29.2%` GPU 3D avg, `-97.4%` jitter), and minute-by-minute soak data.

---

## Known Limitations

- **Unsigned Windows binary:** SmartScreen may warn on first run; verify the SHA-256 checksum and choose **More info → Run anyway**.
- **Native video feature routing:** Unmuted audio playback, custom CSS filters, overlay opacity, and `.webm`/HTML plugins automatically route to the WebView2 fallback host rather than silently ignoring user settings.
- **HDR PQ/HLG streams:** Explicitly rejected by the SDR `NV12` HLSL shader so playback falls back cleanly instead of displaying washed-out colors.
- **Interactive hardware fault tests:** Physical monitor hot-unplug, Windows Explorer restart, and physical sleep/wake/lock transitions are verified via isolated automated tests rather than forced on the active desktop.

---

## System Requirements

- **OS:** Windows 10 (1903+) or Windows 11 (x64)
- **GPU:** DirectX 11-capable GPU recommended for hardware video decoding (automatic CPU-GDI fallback available)
- **Runtime:** Microsoft Edge WebView2 Runtime (pre-installed on Windows 10/11)

---

## Installation

Download the latest release from **[GitHub Releases](https://github.com/MIANHANZALA/Vistara/releases/latest)**:

- **NSIS Installer (Recommended):** `Vistara_1.1.1_x64-setup.exe`
- **WiX MSI Installer:** `Vistara_1.1.1_x64_en-US.msi`
- **Portable Executable:** `vistara.exe`
- **Checksums:** `SHA256SUMS.txt`

Verify integrity in PowerShell:
```powershell
Get-FileHash .\Vistara_1.1.1_x64-setup.exe -Algorithm SHA256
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
- [Release Notes (v1.1.1)](docs/RELEASE_NOTES_v1.1.1.md)
- [Architecture Overview](docs/ARCHITECTURE.md)
- [Building from Source](docs/BUILDING.md)
- [Performance Report (v1.1.1)](docs/PERFORMANCE_REPORT.md) · [Validation Report](docs/VALIDATION_REPORT.md) · [38-Bug Audit](docs/BUG_AUDIT_38.md)
- [Performance History & Analysis](docs/PERFORMANCE.md)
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
