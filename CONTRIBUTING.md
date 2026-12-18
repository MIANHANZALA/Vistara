# Contributing to Vistara

Thank you for contributing to **Vistara**!

## Project Principles
1. Keep Windows-specific Win32 APIs isolated inside `src-tauri/src/platform/windows.rs`.
2. Keep the rendering engine decoupled from the React UI via typed Tauri IPC commands.
3. Never introduce AI features, user accounts, subscriptions, or unrestricted script execution.
4. Preserve user data across SQLite migrations (`src-tauri/src/db/migrations.rs`) and never delete original source files from `Add from PC`.

## Before Opening a Pull Request
Run the full local verification suite from `C:\Vistara`:
```powershell
npm run lint
npm run test
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

## Reporting Bugs
Use the **Bug Report** issue template and include:
- Windows version (e.g., Windows 11 23H2) and GPU model(s)
- Vistara version (shown in **Settings**) and install type (NSIS / MSI / Portable)
- Steps to reproduce and relevant lines from `%LOCALAPPDATA%\Vistara\logs\vistara.log`
