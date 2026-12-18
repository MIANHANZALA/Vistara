# Vistara Roadmap

## v1.0.0 (Current — Production Release)
- Windows `IDesktopWallpaper` COM per-monitor static wallpapers + `WorkerW` live host.
- Add Wallpapers From PC (`IFileOpenDialog` + managed `%LOCALAPPDATA%\Vistara\library\` storage protected from cache pruning).
- Wallpaper Customization Studio with SQLite presets & JSON export/import.
- Sandboxed Plugin SDK (`install_plugin` / `remove_plugin`) + example plugins.
- Dedicated Playlists sidebar view, weekly/time/power Automation Schedules, and live Network/CPU/RAM telemetry.
- End-to-end Performance Profiles (`EffectiveEngineConfig`) and Windows DirectX GPU Preference (`HKCU\Software\Microsoft\DirectX\UserGpuPreferences`).

## Post-v1.0.0 (Future Enhancements)
- Optional native `libmpv` / `wgpu` rendering backend alongside the WebView2 `WorkerW` host.
- Native WASAPI audio loopback for real-time audio-reactive spectrum and DXGI/PDH per-process GPU % telemetry.
- Windows `WM_DISPLAYCHANGE` & `WTSRegisterSessionNotification` native event hooks.
