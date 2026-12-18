# Vistara v1.0.0 — Public Release Announcement

We are excited to announce the first public open-source release of **Vistara v1.0.0** — a lightweight, dark-first Windows desktop wallpaper engine built with **Rust**, **Tauri 2**, and **React + TypeScript**.

- **Repository:** https://github.com/MIANHANZALA/Vistara
- **Release Downloads:** https://github.com/MIANHANZALA/Vistara/releases/tag/v1.0.0

## Highlights in v1.0.0
- **Static & Live Desktop Wallpapers**: Per-monitor static wallpapers via Windows `IDesktopWallpaper` COM (`Fill`, `Fit`, `Stretch`, `Center`, `Span`) and `WorkerW` / `Progman` live wallpaper hosts (WebGL2 shaders, particles, telemetry HUD, `<video>`, and sandboxed `<iframe>` plugins).
- **Four Quality Modes**: `Live 1080`, `2K`, `4K`, and `Custom` with automatic monitor resolution recommendations.
- **Online Browsing & Safe PC Import**: Built-in **Wallhaven Public API v1** + **Vistara Open** catalog, resumable SHA-256 verified downloads, and native **Add from PC** (`IFileOpenDialog`) managed storage protected from cache pruning.
- **Multi-Monitor, Playlists & Performance Profiles**: Independent per-monitor wallpapers, scheduled playlists, fullscreen/game & Battery Saver auto-pause, `Performance`/`Balanced`/`Quality`/`Custom` profiles, and Windows DirectX GPU preference integration.
- **No AI, No Accounts, No Subscriptions**: 100% local-first and MIT licensed.

## Installation & Verification
Download the **NSIS installer** (`Vistara_1.0.0_x64-setup.exe`), **WiX MSI installer** (`Vistara_1.0.0_x64_en-US.msi`), or **Portable EXE** (`vistara.exe`) from the release page and verify against `SHA256SUMS.txt`:
```powershell
Get-FileHash .\Vistara_1.0.0_x64-setup.exe -Algorithm SHA256
```

## Known Limitations (Targeted for v1.1.0)
- Live wallpapers currently render inside a `WorkerW`-reparented WebView2 host (`live-host.html`) rather than native `wgpu` / `libmpv`.
- Audio-reactive visualizations use harmonic simulation rather than WASAPI system audio loopback.
- System telemetry reports the GPU adapter name rather than per-process GPU utilization percentage.

See [docs/V1.1_PLAN.md](V1.1_PLAN.md) and [ROADMAP.md](../ROADMAP.md) for the upcoming **v1.1.0** roadmap.
