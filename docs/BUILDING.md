# Building Vistara from Source

## Prerequisites (Windows x64)

| Tool | Recommended Version | Install Command |
|---|---|---|
| Git | Latest | `winget install Git.Git` |
| Node.js + npm | Node 22 LTS | `winget install OpenJS.NodeJS.LTS` |
| Rust + Cargo | Stable (`x86_64-pc-windows-msvc`) | [rustup.rs](https://rustup.rs/) |
| Visual Studio C++ Build Tools | 2022 (*Desktop development with C++* + Windows SDK) | Visual Studio Installer |
| WebView2 Runtime | Pre-installed on Windows 10/11 | [Microsoft Edge WebView2](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) |

## Project Structure

```text
Vistara/
├── src/                      # React 19 + TypeScript + Tailwind CSS frontend
│   ├── components/           # Reusable UI, modals, sidebar, top bar
│   ├── data/                 # Built-in open catalog metadata
│   ├── lib/                  # IPC helpers, utilities, Vitest tests
│   ├── state/                # VistaraContext global state
│   ├── types/                # Shared TypeScript interfaces
│   └── views/                # Discover, Live, Static, Playlists, Monitors, Settings
├── src-tauri/                # Rust core + Tauri 2 + Windows native renderers
│   ├── src/
│   │   ├── commands/         # Tauri IPC handlers
│   │   ├── db/               # SQLite WAL + versioned migrations
│   │   ├── engine/           # WallpaperEngine orchestration & diagnostics
│   │   ├── library/          # Safe local PC import manager
│   │   ├── platform/         # Win32 WorkerW, D3D11 NV12, CPU-GDI, system events
│   │   ├── playlists/        # Rotation & scheduling logic
│   │   └── plugins/          # Sandboxed plugin loader
│   ├── Cargo.toml
│   └── tauri.conf.json
├── docs/                     # Documentation & real screenshots
├── branding/                 # Logos and icons
└── .github/workflows/        # CI (windows-build.yml) & Release (release.yml)
```

## Development Mode

```powershell
git clone https://github.com/MIANHANZALA/Vistara.git
cd Vistara
npm ci
npm run tauri dev
```

`npm run tauri dev` launches the Vite dev server on `http://localhost:5173` and attaches the Tauri desktop window.

## Verification Checks

Run the exact same checks enforced by GitHub Actions:

```powershell
# Frontend
npm run lint
npm run test
npm run build

# Rust
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

Optional hardware prototype test (validates D3D11 + Media Foundation `NV12` GPU decode + shader SRV creation on a local MP4):

```powershell
$env:VISTARA_TEST_VIDEO = "C:\path\to\sample.mp4"
cargo test --manifest-path src-tauri/Cargo.toml probe_d3d11_video_hardware_decode_prototype -- --nocapture
```

## Production Build

Always use the official Tauri CLI build command (do **not** copy bare `cargo build --release` output as a production package, because it omits the embedded `custom-protocol` frontend bundle):

```powershell
npm run tauri:build
```

Outputs:
- Portable executable: `src-tauri/target/release/vistara.exe`
- NSIS installer: `src-tauri/target/release/bundle/nsis/Vistara_1.1.1_x64-setup.exe`
- WiX MSI installer: `src-tauri/target/release/bundle/msi/Vistara_1.1.1_x64_en-US.msi`

Generate `SHA256SUMS.txt`:
```powershell
Get-FileHash src-tauri/target/release/vistara.exe, src-tauri/target/release/bundle/nsis/*.exe, src-tauri/target/release/bundle/msi/*.msi -Algorithm SHA256
```

## Troubleshooting Build Failures
- **`link.exe not found` / MSVC errors:** Open *"Developer PowerShell for VS"* or install the *Desktop development with C++* workload in Visual Studio Build Tools.
- **Blank `ERR_CONNECTION_REFUSED localhost:5173` in packaged exe:** Ensure you built with `npm run tauri:build` (which enables Tauri's `custom-protocol` feature and runs `npm run build` first).
- **NSIS / WiX bundler download timeout:** Re-run `npm run tauri:build`; Tauri caches bundler tools locally after the first download.
- **Clippy warnings:** Run `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` to match CI strictly.
