# Vistara v1.1.1 — Final Validation Report

Branch: `stabilize/v1.1.1` · Baseline: `4b84987` (`v1.1.0`) · Candidate Code HEAD: `f4ec962`

## 1. Automated Test & Build Matrix
All required automated gates passed:

| Check | Result | Details |
|---|---|---|
| `cargo fmt --check` | **PASS** | Dedicated formatting commit `ebbd6fc`; clean exit `0` |
| `cargo check` | **PASS** | Clean |
| `cargo test --all-targets` | **PASS** | **`76 passed; 0 failed; 0 ignored`** (including local HTTP server `200`/`206`/`416` & D3D11 HW probe) |
| `cargo clippy --all-targets -- -D warnings` | **PASS** | `0 warnings, 0 errors` |
| `npm run test` (Vitest) | **PASS** | **`8 passed; 0 failed`** |
| `npm run lint` (ESLint) | **PASS** | `0 errors, 0 warnings` |
| `npm run build` (`tsc --noEmit && vite build`) | **PASS** | Built cleanly in `1.95s` |
| `npm run tauri:build` | **PASS** | EXE, NSIS (`2.63 MiB`), MSI (`3.58 MiB`) |

## 2. Four Independent Read-Only Codex Reviews
All 4 reviewers ran against `4b84987..8fc8720` with disjoint scopes:
1. **Reviewer #1 — Native Rendering, GPU, Timing & Memory** (`d3d11_video.rs`, `cpu_video.rs`, `platform/mod.rs`): 2 P2 findings (device-lost context rebuild; shared-stream playback speed isolation). Confirmed zero GPL-3.0 code copied from `_reference/frame-rust`.
2. **Reviewer #2 — Windows Lifecycle, Monitors & Concurrency** (`lib.rs`, `engine/mod.rs`, `windows.rs`, `windows_events.rs`, `playlists/mod.rs`): 4 P2 findings (`CoTaskMemFree` leaks on `GetMonitorDevicePathAt` × 2; multi-monitor partial rollback; single-instance mutex→event wake race).
3. **Reviewer #3 — Downloads, SQLite, Cache & File Safety** (`downloads/`, `db/`, `library/`, `commands.rs`, `config.rs`): 1 P2 finding (reject `206` when `existing_len == 0` + validate `Content-Range` end/total).
4. **Reviewer #4 — Frontend, Tauri IPC & Application State** (`src/`): 3 P2 findings (`updateSettings` deferred updater skipping `saveSettingsIPC`; `vistara.wallpaperMeta` never read back; `presetSchema.ts` allowing unknown keys on mixed objects).

**All 10 P2 findings were fixed and committed in `dcd8387`.**

## 3. Additional Bug Caught by Live Windows Benchmarking
- After `dcd8387`, live benchmarking (`bench_d3d11_renderer.ps1`) caught `MFCreateSourceReaderFromURL: 0x80070002` caused by `d3d11_video.rs:subscribe_or_spawn` passing `stream_key` (with `@100x` speed suffix) instead of canonical `source_path`.
- Fixed by Codex in `f4ec962` with a regression unit test; re-verified live on installed binary (`VistaraD3D11LiveHost` active, `D3D11 Media Foundation hardware decode active`, 4 clean 60 FPS loops).

## 4. Production Install, Checksums & Data Safety
- Previous working backup: `scratch\backup-pre-final\` (`vistara.exe` + `vistara.db`) and original `v1.1.0` backup: `scratch\backup-v1.1.0\`.
- Installer: `C:\Vistara\src-tauri\target\release\bundle\nsis\Vistara_1.1.0_x64-setup.exe /S` → **`NSIS_EXIT_CODE=0`**
- Installed binary: `C:\Users\ahsan\AppData\Local\Vistara\vistara.exe`
- SQLite DB migrated cleanly to **schema v4** (`monitor_previous_wallpapers` table added non-destructively): `SCHEMA_VER=4`, `TABLES=15`, `IMPORTED=1`, `PRAGMA integrity_check=ok`.
- `C:\UniversalMail` untouched.

SHA-256 Checksums (`C:\Vistara\src-tauri\target\release\bundle\SHA256SUMS.txt`):
```
c1fcb1010299baafb0a5354dcb2bceb399cb6f748b9e709c2002cc750544fec2  vistara.exe
f3f348bf2837ce0344fdc82e65aa7c6af620777c6a0728900505cc4694e3adba  Vistara_1.1.0_x64-setup.exe
0268cd22a56a75d3f19bc8f11c816cf2b0ff3179752a669926a1091bed16def1  Vistara_1.1.0_x64_en-US.msi
```

## 5. Untested Interactive / Long-Duration Scenarios
Not run interactively on the user's active desktop to avoid disruption:
- Full **30-minute** continuous playback soak (verified 35s sustained + 20-cycle start/stop instead).
- Full **50-cycle** live Apply → Remove → Reapply UI soak.
- Physical monitor hot-unplug/reconnect (`BUG-08` verified via unit test).
- Restarting Windows Explorer (`BUG-11` backoff verified via unit test).
- Physical sleep/resume and lock screen transitions.
- Live audio/speed A/V sync test across multiple codecs/VFR assets.
