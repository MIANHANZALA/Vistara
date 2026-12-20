# Vistara Installation & Setup Guide

Complete setup guide for both **Windows users** and **developers**.

---

## For Users

### System Requirements
- **OS:** Windows 10 (1903+) or Windows 11 (64-bit / x64)
- **Graphics:** DirectX 11-capable GPU recommended for zero-copy hardware video decoding (CPU-GDI fallback works without DXVA)
- **Runtime:** Microsoft Edge WebView2 Runtime (pre-installed on Windows 10/11)

### 1. Download Vistara
Download your preferred package from the [latest GitHub Release](https://github.com/MIANHANZALA/Vistara/releases/latest):
- **NSIS Installer (Recommended):** `Vistara_1.1.0_x64-setup.exe`
- **WiX MSI Installer:** `Vistara_1.1.0_x64_en-US.msi`
- **Portable Executable:** `vistara.exe`
- **Checksums:** `SHA256SUMS.txt`

Verify the SHA-256 hash in PowerShell before running:
```powershell
Get-FileHash .\Vistara_1.1.0_x64-setup.exe -Algorithm SHA256
```

### 2. Install & Launch
- **NSIS Setup:** Run `Vistara_1.1.0_x64-setup.exe`. Installs per-user to `%LOCALAPPDATA%\Vistara\vistara.exe` and creates Start Menu / Desktop shortcuts.
  - Silent install or upgrade: `.\Vistara_1.1.0_x64-setup.exe /S`
- **WiX MSI:** Run `Vistara_1.1.0_x64_en-US.msi` for standard Windows Installer deployment.
- **Portable EXE:** Place `vistara.exe` in any writable folder and double-click to launch. No installer required.
  - Start directly in the system tray: `.\vistara.exe --minimized`

### 3. Windows SmartScreen (Unsigned Builds)
Open-source builds are not signed with a commercial Authenticode EV certificate. If SmartScreen warns *"Windows protected your PC"*:
1. Confirm the file hash matches `SHA256SUMS.txt` from the official GitHub release.
2. Click **More info**.
3. Click **Run anyway**.

### 4. Import Wallpapers from PC
1. Click **Add from PC** in the top bar.
2. Select a local image (`.jpg`, `.jpeg`, `.png`, `.webp`, `.bmp`) or video (`.mp4`, `.m4v`, `.mov`, `.wmv`, `.avi`, `.mkv`, `.webm`).
3. Vistara copies it safely into `%LOCALAPPDATA%\Vistara\library\` — your original file is **never** modified or deleted.
4. Imported wallpapers display a **LOCAL** badge and an **Apply to Desktop** button (no download step).

### 5. Download & Apply Online Wallpapers
1. Browse **Discover**, **Live Wallpapers**, or **Static Wallpapers**.
2. Click a wallpaper to open the detail preview.
3. Choose quality, target display, and fit mode.
4. Click **Download & Apply** — Vistara verifies the download with magic-byte MIME checks and SHA-256 before applying it to your desktop.

### 6. Configure Monitors, Quality, Resolution & FPS
- **Monitors:** Open **Monitors** in the sidebar to view detected displays, refresh layouts, identify displays, span across monitors, or configure per-display fit mode (`Fill`, `Fit`, `Stretch`, `Center`, `Span`).
- **Custom Resolution & FPS:** Select **Custom** in Quick Quality or the detail modal, then type your exact **Width**, **Height**, and **Target FPS** (`15–144`).

### 7. Manage Playlists & Remove Wallpapers
- **Playlists:** Open **Playlists** in the sidebar to create rotating playlists with day/night windows, intervals, shuffle, and transitions.
- **Remove from Desktop:** Open the wallpaper detail modal or **Monitors** view and click **Remove from Desktop** (or **Remove All**). This stops the live host immediately and restores your previous static Windows wallpaper without deleting your imported file or library entry.

### 8. Startup & System Tray Behavior
- Open **Settings → General & Appearance**:
  - **Launch on Windows Startup:** registers `vistara.exe --minimized` under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
  - **Minimize to System Tray:** when enabled, both **minimizing (`_`)** and **closing (`X`)** the main window destroy the WebView2 UI process (~660 MB freed) while your desktop wallpapers keep running natively.
- **Left-click** the tray icon to reopen the UI, or **right-click** for *Open Vistara*, *Pause / Resume Live*, and *Quit Vistara*.

### 9. Upgrading & Data Preservation
Upgrading preserves everything under `%LOCALAPPDATA%\Vistara\`:
- `vistara.db` (+ `-wal` / `-shm`): settings, favorites, playlists, schedules, presets
- `library/`: imported local wallpapers
- `cache/`: downloaded wallpapers
- `plugins/`: installed plugins
- `logs/vistara.log`: diagnostic logs

For common issues, see [TROUBLESHOOTING.md](TROUBLESHOOTING.md).

---

## For Developers

### Prerequisites
1. **Windows 10/11 (x64)**
2. **Git:** `winget install Git.Git`
3. **Node.js 22 LTS & npm:** `winget install OpenJS.NodeJS.LTS`
4. **Rust & Cargo (MSVC toolchain):** install via [rustup.rs](https://rustup.rs/) with `x86_64-pc-windows-msvc`
5. **Visual Studio C++ Build Tools:** install *"Desktop development with C++"* (MSVC v143 + Windows 10/11 SDK)
6. **WebView2 Runtime:** pre-installed on Windows 10/11 (or via [Microsoft Edge WebView2](https://developer.microsoft.com/en-us/microsoft-edge/webview2/))

### Clone, Install & Run
```powershell
git clone https://github.com/MIANHANZALA/Vistara.git
cd Vistara
npm ci
npm run tauri dev    # Starts Vite dev server + Tauri desktop app
```

### Tests, Lint & Production Build
```powershell
npm run lint
npm run test
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
npm run tauri:build
```

For full build outputs, CI workflow details, and build troubleshooting, see [BUILDING.md](BUILDING.md) and [ARCHITECTURE.md](ARCHITECTURE.md).
