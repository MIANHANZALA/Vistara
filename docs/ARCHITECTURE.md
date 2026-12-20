# Vistara Architecture (v1.1.0)

Vistara separates an **on-demand React + TypeScript UI shell** (`src/`) from a **lightweight Rust core & native Windows rendering engine** (`src-tauri/src/`).

## 1. High-Level Diagram

```mermaid
flowchart TD
  Tray["System Tray Icon"] -->|Open Vistara / Left-Click| UI["Main Window (On-Demand WebView2)"]
  UI -->|Minimize or Close| DestroyUI["Destroy Main WebView2 (~660 MB freed)"]
  UI -->|Tauri IPC| Engine["WallpaperEngine (Rust)"]
  Events["Win32 Event Listener (Phase 1A)"] -->|Display / Lock / Power / Explorer| Engine
  Engine --> DB["SQLite WAL (vistara.db)"]
  Engine --> Static["IDesktopWallpaper COM (Static Images)"]
  Engine --> D3D["D3D11 + Media Foundation Zero-Copy (NV12 HLSL Shader)"]
  D3D -->|Init/Decode Fallback| CPU["CPU Media Foundation + Win32 GDI (WS_EX_LAYERED)"]
  CPU -->|Format/Plugin Fallback| WV["WebView2 Live Host (live-host.html)"]
  D3D --> WorkerW["Win32 WorkerW / Progman"]
  CPU --> WorkerW
  WV --> WorkerW
```

## 2. Rendering Pipelines

### Native D3D11 + Media Foundation Zero-Copy (`src-tauri/src/platform/d3d11_video.rs`)
- **Primary backend** for local/cached `.mp4`, `.m4v`, `.mov`, `.wmv`, `.avi`, and `.mkv` video wallpapers.
- **Lazy shared GPU context (`SharedD3D11Context`)**:
  - Created only when the first video host attaches (`D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT`).
  - Bound to `IMFDXGIDeviceManager` (`MFCreateDXGIDeviceManager`).
  - Dropped completely when the last video host is removed so idle/removed states hold `0 MB` VRAM and `0%` GPU.
- **Shared hardware decode stream (`SharedD3D11DecodeStream`)**:
  - Keyed by canonical path so multiple monitors playing the same video share **one** `IMFSourceReader` thread and **one** GPU-resident `NV12` `ID3D11Texture2D` surface.
  - Uses `MF_SOURCE_READER_D3D_MANAGER`, `MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS = 1`, and `MF_LOW_LATENCY = 1`.
  - Strips Windows verbatim path prefixes (`\\?\`, `\\?\UNC\`) before calling `MFCreateSourceReaderFromURL`.
  - One-shot `ready_tx`/`ready_rx` handshake (3s timeout) guarantees clean fallback if hardware decode initialization fails.
- **Shared `NV12 → BGRA` HLSL shader + DirectComposition presentation**:
  - Copies each decoded GPU `NV12` subresource once via GPU-only `CopySubresourceRegion` into a single-slice `NV12` SRV texture (no CPU readback, zero per-monitor `ID3D11VideoProcessor` driver surfaces).
  - Draws a fullscreen triangle with a compiled BT.709 `NV12 → BGRA` pixel shader (`D3DCompile`, built-in `d3dcompiler_47.dll`) into each monitor's `DXGI_SWAP_EFFECT_FLIP_DISCARD` `IDXGISwapChain1`, bound via `IDCompositionDevice`.
  - Respects all 5 `FitMode`s (`Fill`, `Fit`, `Stretch`, `Center`, `Span`) and enforced FPS pacing (`15–144`).
- **Pause & cleanup**:
  - When all subscribers pause, releases the shared `NV12` surface, calls `ClearState()` + `Flush()` + `IDXGIDevice3::Trim()`, and blocks on a `Condvar`.

### CPU Media Foundation + Win32 GDI Fallback (`src-tauri/src/platform/cpu_video.rs`)
- Used automatically when D3D11 hardware initialization/decode fails.
- Disables hardware transforms and DXVA (`MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS = 0`, `MF_SOURCE_READER_DISABLE_DXVA = 1`).
- Presents via `StretchDIBits` into a `WS_EX_LAYERED` (`LWA_ALPHA = 255`) `VistaraCpuLiveHost` window — required on Windows 11 24H2+ where `Progman` uses `WS_EX_NOREDIRECTIONBITMAP`.

### WebView2 Live Host Fallback (`live-host.html`)
- Used only for `.webm`, built-in WebGL2 shaders, particles, telemetry HUD, and sandboxed `<iframe>` plugins.

### Static Wallpapers (`src-tauri/src/platform/windows.rs`)
- Applied per monitor via `IDesktopWallpaper` COM (`SPI_SETDESKWALLPAPER` fallback).
- Saves the user's pre-Vistara wallpaper path once and restores it when removing a static wallpaper.

## 3. Window Lifecycle & Windows 11 24H2+ Desktop Attachment
- **On-demand main window** (`src-tauri/src/lib.rs`): `tauri.conf.json` configures `"windows": []`. Opening the app normally creates `"main"`; `--minimized` starts with zero WebView2 processes.
- **Minimize & close destruction**: When `minimizeToTray` is enabled, both `CloseRequested` and `Resized` (while `is_minimized()`) destroy `"main"`, freeing all WebView2 processes immediately while native desktop hosts keep running.
- **`WorkerW` discovery**: Handles both classic Windows 10/11 top-level `WorkerW` siblings and Windows 11 24H2+ (Build 26300) child `WorkerW` inside `Progman`, using Per-Monitor V2 DPI-aware physical rectangles.

## 4. Event-Driven System Monitoring (`src-tauri/src/platform/windows_events.rs`)
- Hidden Win32 message window listens for display changes, `TaskbarCreated` (Explorer restart), `WTS` session lock/unlock, and power suspend/resume/AC-battery transitions without high-frequency polling.

## 5. Persistence & Security
- **SQLite (WAL mode)** (`src-tauri/src/db/`): versioned non-destructive migrations storing settings, favorites, downloads, cache entries, `imported_wallpapers`, monitor configs, playlists, schedules, customizations, and plugin states.
- **Imported library isolation**: `imported_wallpapers` in `%LOCALAPPDATA%\Vistara\library\` are excluded from cache cleanup and LRU pruning; removing a wallpaper from the desktop never deletes the original file.
- **Security**: magic-byte MIME verification, streaming SHA-256 checksums, `safe_join` path-traversal guards, deterministic `.part` resume, restrictive Tauri CSP, and capability-allowlisted plugin manifests.
