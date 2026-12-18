<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="branding/vistara-logo-full-dark.svg" />
    <source media="(prefers-color-scheme: light)" srcset="branding/vistara-logo-full-light.svg" />
    <img alt="Vistara" src="branding/vistara-logo-full-dark.svg" width="260" />
  </picture>

  <h3>Open-Source Windows Wallpaper Engine</h3>

  <p>
    Lightweight, dark-first desktop wallpaper engine built with <strong>Rust</strong>, <strong>Tauri 2</strong>, and <strong>React + TypeScript</strong>.<br />
    No AI features. No user accounts. No subscriptions.
  </p>

  <p>
    <a href="https://github.com/MIANHANZALA/Vistara/releases/tag/v1.0.0"><strong>Download v1.0.0</strong></a> •
    <a href="docs/ANNOUNCEMENT_V1.0.0.md">Release Announcement</a> •
    <a href="docs/V1.1_PLAN.md">v1.1.0 Plan</a> •
    <a href="#features">Features</a> •
    <a href="#installation">Installation</a> •
    <a href="LICENSE">MIT License</a>
  </p>
</div>

---

## Features

- **Native Windows Desktop Integration**
  - **Static Wallpapers** (`JPG`, `JPEG`, `PNG`, `WebP`, `BMP`) applied per monitor via Windows `IDesktopWallpaper` COM (with `SPI_SETDESKWALLPAPER` fallback) supporting `Fill`, `Fit`, `Stretch`, `Center`, and `Span`.
  - **Live Wallpapers** hosted behind desktop icons inside a Win32 `WorkerW` / `Progman` child window (`WebGL2` shaders, particle systems, harmonic audio-reactive spectrum, `sysinfo` telemetry HUD, `<video>`, and sandboxed `<iframe>` plugins).
- **Online Catalog & Safe Local Import**
  - Browse the documented **Wallhaven Public API v1** (with optional API key in Settings) alongside **Vistara Open** live shaders and particles.
  - **Add from PC** via native Win32 `IFileOpenDialog` into a managed `%LOCALAPPDATA%\Vistara\library\` store protected from cache pruning; removing an imported wallpaper never deletes your original source file.
  - Resumable HTTP downloads (`Range`), magic-byte MIME validation, streaming SHA-256 verification, SQLite v3 WAL persistence, and LRU cache pruning.
- **Multi-Monitor, Playlists & Automation**
  - Stable Win32 `EnumDisplayMonitors` device IDs, independent or spanned wallpapers, and per-monitor quality/FPS/fit controls.
  - Dedicated **Playlists** sidebar view, day/night windows, weekly schedules, and automatic pause on fullscreen apps, games, workstation lock, or Battery Saver.
- **Performance Profiles & GPU Preference**
  - `Performance`, `Balanced`, `Quality`, and `Custom` profiles dynamically enforce FPS, render scale, particle caps, and blur rules on active live hosts.
  - Windows DirectX GPU preference integration (`Auto`, `Integrated`, `Dedicated`) via `HKCU\Software\Microsoft\DirectX\UserGpuPreferences`.
- **Customize Studio & Sandboxed Plugins**
  - Per-wallpaper visual customization presets with SQLite persistence and JSON import/export.
  - Capability-restricted `vistara-plugin.json` manifest allowlist (`mouse_input`, `system_metrics`, `audio_reactive`) with symlink/path-traversal protection.

---

## Quality Modes

| Mode | Resolution | Notes |
|---|---|---|
| **Live 1080** | `1920 × 1080` | Ideal for 1080p displays and low power draw |
| **2K** | `2560 × 1440` | Recommended default for QHD monitors |
| **4K** | `3840 × 2160` | Ultra-HD source selection without unnecessary upscaling |
| **Custom** | User-defined | Custom width, height, and target FPS |

---

## Installation

> **Requirements:** Windows 10 or Windows 11 (x64) and Microsoft Edge WebView2 Runtime (pre-installed on Windows 10/11).

1. Download the desired v1.0.0 artifact from the **Releases** page:
   - **NSIS Installer (Recommended):** `Vistara_1.0.0_x64-setup.exe`
   - **WiX MSI Installer:** `Vistara_1.0.0_x64_en-US.msi`
   - **Portable Executable:** `vistara.exe`
2. Verify integrity against `SHA256SUMS.txt`:
   ```powershell
   Get-FileHash .\Vistara_1.0.0_x64-setup.exe -Algorithm SHA256
   ```
3. Run the installer or launch `vistara.exe` directly (`--minimized` starts directly to the system tray).

See the [Windows Installation & Troubleshooting Guide](docs/INSTALLATION.md) for upgrade, SmartScreen, and diagnostic details.

---

## Building from Source

### Prerequisites
- **Node.js** 20+ (22 recommended) and **npm**
- **Rust** toolchain (`stable-x86_64-pc-windows-msvc`)
- **WiX Toolset** / **NSIS** (automatically handled by Tauri bundler on Windows)

### Commands
```powershell
npm install
npm run dev          # Frontend Vite dev server
npm run tauri dev    # Full Tauri 2 desktop app
npm run lint         # ESLint
npm run test         # Vitest unit tests
npm run build        # TypeScript check + Vite production bundle
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
npm run tauri build  # Builds vistara.exe, NSIS setup, and WiX MSI
```

---

## Documentation

- [Installation & Troubleshooting](docs/INSTALLATION.md)
- [v1.0.0 Release Announcement](docs/ANNOUNCEMENT_V1.0.0.md)
- [v1.1.0 Technical Plan](docs/V1.1_PLAN.md)
- [Architecture Overview](docs/ARCHITECTURE.md)
- [Catalog Providers](docs/CATALOG_PROVIDERS.md)
- [Plugin SDK Guide](docs/PLUGINS.md)
- [Changelog](CHANGELOG.md)
- [Roadmap](ROADMAP.md)
- [Known Bugs & Backlog](BUGS.md)
- [Contributing](CONTRIBUTING.md) · [Code of Conduct](CODE_OF_CONDUCT.md) · [Security Policy](SECURITY.md)
- [Third-Party Notices](docs/THIRD_PARTY_NOTICES.md)

---

## Known Limitations

- **Live Rendering Host**: Live shaders, particles, audio-reactive bars, telemetry HUD, and `<video>` run in a `WorkerW`-reparented WebView2 host (`live-host.html`) rather than a native `wgpu` / `libmpv` decoder.
- **Audio-Reactive Input**: Visualizations use harmonic simulation rather than WASAPI system audio loopback.
- **GPU Telemetry**: System telemetry reports the GPU adapter name rather than per-process GPU utilization percentage.

---

## License

Released under the [MIT License](LICENSE).
