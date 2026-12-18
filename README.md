# Vistara — Open-Source Windows Wallpaper Engine

**Vistara** is a lightweight, dark-first open-source Windows wallpaper engine built with **Rust**, **Tauri 2**, and **React + TypeScript**. Browse online wallpapers, select your target quality (**Live 1080**, **2K**, **4K**, or **Custom**), download with integrity verification, and apply static or GPU-accelerated live wallpapers directly to your Windows desktop.

## Features
- **Native Windows Desktop Integration**:
  - Static wallpapers (`JPG`, `PNG`, `WebP`, `BMP`) applied via Win32 `SystemParametersInfoW` with `Fill`, `Fit`, `Stretch`, `Center`, and `Span` modes.
  - Live wallpapers hosted behind desktop icons via a `WorkerW` / `Progman` native Win32 child window (`WebGL2` shaders, particles, simulated audio-reactive spectrum, system telemetry HUD, and WebView2 `<video>`).
- **Four Quality Modes**: `Live 1080` (1920×1080), `2K` (2560×1440), `4K` (3840×2160), and `Custom` (user-defined width, height, and FPS) with automatic monitor resolution recommendations.
- **Online Catalog, PC Import & Offline Cache**:
  - Integrates the documented **Wallhaven Public API v1** (optional API key in Settings) alongside **Vistara Open** live shaders/particles.
  - Native **Add from PC** (`IFileOpenDialog`) import into a managed local library protected from cache pruning, plus resumable HTTP downloads (`Range`), magic-byte MIME validation, SHA-256 verification, SQLite persistence, and LRU cache pruning.
- **Multi-Monitor & Power Awareness**:
  - Win32 `EnumDisplayMonitors` detection, independent or spanned wallpapers, and automatic pause when fullscreen apps/games or Battery Saver are active.
- **Playlists & Sandboxed Plugins**:
  - Scheduled rotation with day/night windows and a permission-restricted plugin manifest (`vistara-plugin.json`).

## Building from Source (Windows)

### Prerequisites
- **Node.js** 20+ and **npm**
- **Rust** toolchain (`stable-x86_64-pc-windows-msvc`)
- **WebView2** Runtime (pre-installed on Windows 10/11)

### Commands
```powershell
npm install
npm run dev          # Frontend preview
npm run tauri dev    # Full Tauri 2 desktop app
npm run build        # TypeScript + Vite production bundle
npm run tauri build  # Standalone vistara.exe + Windows installer
```

## Known Limitations (v1.0.0)
- Live wallpaper rendering uses a `WorkerW`-reparented WebView2 host (`live-host.html`) rather than a native `wgpu` / `libmpv` decoder.
- Audio-reactive visualizations use harmonic simulation rather than WASAPI system audio loopback.
- System telemetry reports the GPU adapter name rather than per-process GPU utilization percentage.

## License
MIT — see [LICENSE](LICENSE).
