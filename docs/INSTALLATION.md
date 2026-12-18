# Windows Installation & Troubleshooting Guide

## System Requirements
- **OS:** Windows 10 (1903+) or Windows 11 (x64)
- **Runtime:** Microsoft Edge WebView2 Runtime (pre-installed on Windows 10/11)

## Installation Options

### 1. NSIS Installer (Recommended)
Run `Vistara_1.0.0_x64-setup.exe`. Installs per-user to `%LOCALAPPDATA%\Vistara\vistara.exe` and creates Start Menu and Desktop shortcuts.
- Silent install / upgrade:
  ```powershell
  .\Vistara_1.0.0_x64-setup.exe /S
  ```

### 2. WiX MSI Installer
Run `Vistara_1.0.0_x64_en-US.msi` for standard Windows Installer deployment.

### 3. Portable Executable
Place `vistara.exe` in any writable folder and run it directly. No installer required.
- Launch minimized to system tray:
  ```powershell
  .\vistara.exe --minimized
  ```

## Verifying Checksums
Compare the downloaded file's SHA-256 hash against `SHA256SUMS.txt`:
```powershell
Get-FileHash .\Vistara_1.0.0_x64-setup.exe -Algorithm SHA256
```

## Upgrading & User Data Preservation
Upgrading from an earlier Vistara release preserves all user data stored under `%LOCALAPPDATA%\Vistara\`:
- `vistara.db` (+ `-wal` / `-shm` journals): settings, favorites, playlists, schedules, presets
- `library/`: wallpapers imported via **Add from PC**
- `cache/`: downloaded wallpapers
- `plugins/`: installed plugins
- `logs/vistara.log`: application diagnostics

## Troubleshooting

### Windows SmartScreen Warning
Open-source releases are not signed with a commercial Authenticode EV certificate. If Windows SmartScreen appears, verify the SHA-256 hash against `SHA256SUMS.txt`, click **More info**, and select **Run anyway**.

### Live Wallpaper Not Visible Behind Desktop Icons
- Ensure Windows desktop icons are enabled (`Right-click Desktop -> View -> Show desktop icons`).
- If Windows Explorer was restarted, Vistara automatically re-attaches `WorkerW` hosts; you can also toggle pause/resume from the system tray or **Monitors** view.
- If a fullscreen game or Battery Saver is active, live wallpapers pause automatically when those rules are enabled in **Settings**.

### Changing GPU Preference
In **Settings -> Performance**, choose `Auto`, `Integrated`, or `Dedicated`. Vistara writes the Windows DirectX preference under `HKCU\Software\Microsoft\DirectX\UserGpuPreferences`. Restart Vistara for WebView2 subprocesses to adopt a changed GPU adapter policy.

### Collecting Logs for Bug Reports
Logs are written to:
```text
%LOCALAPPDATA%\Vistara\logs\vistara.log
```
Please attach relevant log lines (without personal paths or API keys) when opening a bug report.
