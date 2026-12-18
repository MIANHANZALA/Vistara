# Contributing to Vistara

Thank you for contributing to **Vistara**!

## Development Guidelines
1. Keep Windows-specific Win32 APIs isolated inside `src-tauri/src/platform/windows.rs`.
2. Keep the rendering engine decoupled from the React UI via typed Tauri IPC commands.
3. Never introduce AI features, user accounts, or unrestricted script execution.
4. Run all checks before opening a PR:
   - `npm run build`
   - `npm run lint`
   - `npm run test`
   - `cargo test` (in `src-tauri`)
