# Third-Party Notices

Vistara is licensed under the **MIT License** ([LICENSE](../LICENSE)) and bundles or depends on the following open-source packages. All listed dependencies are MIT, Apache-2.0, ISC, BSD, or MPL-2.0 / compatible with MIT open-source distribution.

## Rust Crates (`src-tauri/Cargo.toml`)
| Crate | Purpose | License |
|---|---|---|
| `tauri` / `tauri-build` | Desktop shell, tray icon, asset protocol | Apache-2.0 / MIT |
| `rusqlite` (bundled SQLite) | Local SQLite database + WAL + backup | MIT (SQLite: Public Domain) |
| `reqwest` | HTTP client for Wallhaven catalog & downloads | MIT / Apache-2.0 |
| `tokio` / `futures-util` | Async runtime and streaming I/O | MIT / Apache-2.0 |
| `serde` / `serde_json` | Serialization & IPC payloads | MIT / Apache-2.0 |
| `sha2` / `hex` | Streaming SHA-256 integrity verification | MIT / Apache-2.0 |
| `image` | Image dimension & format inspection | MIT / Apache-2.0 |
| `sysinfo` | CPU and memory telemetry | MIT |
| `windows` / `windows-sys` | Win32 `WorkerW`, `IDesktopWallpaper`, `IFileOpenDialog`, `Media Foundation`, `Direct3D 11`, `DXGI`, `DirectComposition`, `D3DCompile`, Registry | MIT / Apache-2.0 |
| `chrono`, `uuid`, `dirs`, `thiserror`, `tracing`, `tracing-subscriber` | Timestamps, IDs, paths, errors, structured logging | MIT / Apache-2.0 |

## Frontend Packages (`package.json`)
| Package | Purpose | License |
|---|---|---|
| `react` / `react-dom` | UI rendering | MIT |
| `lucide-react` | Vector icons | ISC |
| `@tauri-apps/api` | Tauri IPC client | MIT / Apache-2.0 |
| `tailwindcss` / `@tailwindcss/vite` | Utility CSS styling | MIT |
| `vite` / `@vitejs/plugin-react` / `typescript` | Build & type-checking toolchain | MIT / Apache-2.0 |
| `vitest` / `eslint` | Testing & linting | MIT |
