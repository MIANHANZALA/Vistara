# Vistara v1.1.1 — Final Release Validation Report

Branch: `stabilize/v1.1.1` · Baseline: `4b84987` (`v1.1.0`) · Release Candidate Commit: `2671a25`

## 1. Automated Quality Gate Matrix (All Passed)
| Check | Result | Details |
|---|---|---|
| `cargo fmt --check` | **PASS** | Exit `0` |
| `cargo check` | **PASS** | Exit `0` |
| `cargo test --all-targets` | **PASS** | **`79 passed; 0 failed; 0 ignored`** |
| `cargo clippy --all-targets -- -D warnings` | **PASS** | `0 warnings, 0 errors` |
| `npm run test` (Vitest) | **PASS** | **`8 passed; 0 failed`** |
| `npm run lint` (ESLint) | **PASS** | `0 errors, 0 warnings` |
| `npm run build` (`tsc --noEmit && vite build`) | **PASS** | Built in `1.04s` |
| `npm run tauri:build` | **PASS** | `vistara.exe`, NSIS (`2.63 MiB`), MSI (`3.58 MiB`) |

## 2. Independent Codex Review History
1. **Four-reviewer parallel pass (`4b84987..8fc8720`)**: 10 P2 findings across rendering, lifecycle, downloads, and frontend → all fixed in `dcd8387`. Confirmed zero GPL-3.0 code copied from `_reference/frame-rust`.
2. **Post-fix & FramePacer pass (`dcd8387`, `f4ec962`, `dfd3a25`)**: 2 P2 + 1 P3 findings (`engine/mod.rs:843,949` rollback paths, `VistaraContext.tsx:1392` out-of-order `updateSettings` revert, `d3d11_video.rs:1287` `frames_late_resyncs` label) → all fixed in `2671a25`.

## 3. Release Candidate Artifacts & SHA-256 Checksums
Generated in `C:\Vistara\src-tauri\target\release\bundle\SHA256SUMS.txt`:
```
3cfce7f73de3c242687cf6a2f097eb281865ba23295a636d0c4938e3c65041b4  vistara.exe
db9e5c1979b8d931c234ddd8ae90a06ced7fb6f08018f15b19934812c0c4f42b  Vistara_1.1.1_x64-setup.exe
aea0d60a6da3c73741c88c16b55ef71a014dbe83cb9f6b51de340dba9543043f  Vistara_1.1.1_x64_en-US.msi
```

## 4. Installed Upgrade & Data Preservation Verification
- Previous installation backed up to `scratch\backup-pre-1.1.1\` (`vistara.exe` + `vistara.db`).
- Installed via `Vistara_1.1.1_x64-setup.exe /S` → **`NSIS_EXIT_CODE=0`**.
- Startup log confirmed: `INFO vistara_lib: Starting Vistara v1.1.1` + `D3D11 Media Foundation hardware decode active (NV12 shader, PTS clock)`.
- SQLite DB verified intact: `SCHEMA_VER=4`, `TABLES=15`, `IMPORTED=1`, `PRAGMA integrity_check=ok`.
- `C:\UniversalMail` untouched.

## 5. Physical vs Automated vs Untested Windows Scenarios
- **Physically verified on installed `v1.1.1`**:
  - Single-instance enforcement (`BUG-28`), NSIS upgrade, schema v4 migration.
  - Frame pacing at `15 / 24 / 30 / 60 FPS` on 60 FPS 4K video (`0.21–0.24 ms` avg jitter at 15/30/60, `0` late resyncs).
  - 60-second sustained benchmarks (`Idle`, `Single 4K`, `Dual 4K`, `Paused Dual 4K`).
  - **30-minute continuous dual-4K soak** (`254` loops, `0` errors, `0` leaks, `0` remaining procs).
  - 20-cycle minimized start/stop.
- **Verified via isolated automated / fault-injection tests**:
  - `BUG-05..12`, `BUG-21` (local HTTP `200`/`206`/`416` server), `BUG-22`, `BUG-23`, `BUG-25`, `BUG-27` (corrupt DB backup/recovery), `BUG-29`, `BUG-33..38`.
- **Not executed interactively on active desktop** (to avoid disruption):
  - Physical monitor hot-unplug/reconnect, Windows Explorer restart, physical sleep/wake & lock/unlock, live audio/A-V sync across VFR/multi-codec sources, 50-cycle live UI Apply → Remove → Reapply, and 60s benchmarks of Main UI open / 1080p / 1440p / dual different / shader wallpaper.
