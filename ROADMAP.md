# Vistara Roadmap

## v1.0.0 (Published — Production Release)
- Windows `IDesktopWallpaper` COM per-monitor static wallpapers + `WorkerW` live host.
- Add Wallpapers From PC (`IFileOpenDialog` + managed `%LOCALAPPDATA%\Vistara\library\` storage protected from cache pruning).
- Wallpaper Customization Studio with SQLite presets & JSON export/import.
- Sandboxed Plugin SDK (`install_plugin` / `remove_plugin`) + example plugins.
- Dedicated Playlists sidebar view, weekly/time/power Automation Schedules, and live Network/CPU/RAM telemetry.
- End-to-end Performance Profiles (`EffectiveEngineConfig`) and Windows DirectX GPU Preference (`HKCU\Software\Microsoft\DirectX\UserGpuPreferences`).

## v1.1.0 (Next Development Cycle — Prioritized)
See [docs/V1.1_PLAN.md](docs/V1.1_PLAN.md) for full feasibility, licensing, and architecture details.

### Priority 1 — Reliability, Native Audio & Real GPU Telemetry
- **Event-Driven Windows Hooks**: Replace polling loops with `WM_DISPLAYCHANGE`, `WTSRegisterSessionNotification` (lock/unlock), and `WM_POWERBROADCAST` (sleep/wake/battery) to lower idle CPU usage and improve sleep/wake recovery.
- **Real WASAPI System Audio Loopback**: Capture desktop audio via `IAudioClient` (`AUDCLNT_STREAMFLAGS_LOOPBACK`) in Rust and stream 32-band FFT spectrum frames to live hosts (replacing harmonic simulation).
- **Accurate Per-Process & Engine GPU Telemetry**: Query Windows PDH (`GPU Engine(*)\Utilization Percentage`) / DXGI adapter memory metrics so the telemetry HUD reports real GPU load alongside adapter names.
- **Lower Idle Resource Usage & Multi-Monitor Sync**: Shared frame-pacing clock across monitors, visibility-based suspension, and reduced WebView2 idle timer overhead.

### Priority 2 — Native `wgpu` Rendering, Transitions & Developer Ecosystem
- **Native `wgpu` Shader/Particle Backend**: Introduce a `RendererBackend` trait in Rust supporting a direct DX12/Vulkan `wgpu` `WorkerW` child surface for native GLSL/WGSL shaders & particles alongside the WebView2 fallback.
- **Crossfade Transitions & Customization**: Smooth opacity/shader transitions between static and playlist wallpapers without desktop flicker.
- **Additional Legitimate Catalog Providers**: Add documented public API providers (e.g., Unsplash / Pexels / Wikimedia Commons) behind the existing `CatalogProvider` interface with clear attribution and optional API keys.
- **Plugin SDK DX**: Local hot-reload dev mode, TypeScript manifest schema, and CLI validation helper.

### Priority 3 — Native Video Playback Evaluation (`Media Foundation` vs `libmpv`)
- Evaluate **Windows Media Foundation (`IMFMediaEngine`)** (built-in OS codecs, zero LGPL/GPL bundling concerns, hardware DXVA2/D3D11VA) vs **opt-in dynamically loaded `libmpv`** (LGPL-2.1+ / GPL-2.0+ depending on FFmpeg build) for high-bitrate 4K60 video playback.
