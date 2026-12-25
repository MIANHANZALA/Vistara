# Vistara v1.1.1 — Final Release Validation Report

Branch: `stabilize/v1.1.1` · Baseline: `4b84987` (`v1.1.0`) · Release Candidate Code HEAD: `1a45206`

## 1. Automated Quality Gate Matrix (All Passed)
| Check | Result | Details |
|---|---|---|
| `cargo fmt --check` | **PASS** | Exit `0` |
| `cargo check` | **PASS** | Exit `0` |
| `cargo test --all-targets` | **PASS** | **`80 passed; 0 failed; 0 ignored`** |
| `cargo clippy --all-targets -- -D warnings` | **PASS** | `0 warnings, 0 errors` |
| `npm run test` (Vitest) | **PASS** | **`8 passed; 0 failed`** |
| `npm run lint` (ESLint) | **PASS** | `0 errors, 0 warnings` |
| `npm run build` (`tsc --noEmit && vite build`) | **PASS** | Built in `1.10s` |
| `npm run tauri:build` | **PASS** | `vistara.exe`, NSIS (`2.63 MiB`), MSI (`3.58 MiB`) |

## 2. Independent Codex Review History
1. **Four-reviewer parallel pass (`4b84987..8fc8720`)**: 10 P2 findings → all fixed in `dcd8387`. Confirmed zero GPL-3.0 code copied from `_reference/frame-rust`.
2. **Post-fix & FramePacer pass (`dcd8387`, `f4ec962`, `dfd3a25`)**: 2 P2 + 1 P3 findings → all fixed in `2671a25`.
3. **GPU optimization pass (`1a45206`, `codex.cmd review --uncommitted`)**: Clean — *"No actionable regressions were identified."*

## 3. Release Candidate Artifacts & SHA-256 Checksums
Stored in `src-tauri/target/release/bundle/SHA256SUMS.txt`:
```
7960b1d8aa9f5c1b7803a7b413515ac92d472f08ad58495860c8edfb7c6e3811  vistara.exe
1158444dd271a9b18bd63ad13eb2c9a0a61409369851ae94662f43384a384368  Vistara_1.1.1_x64-setup.exe
9f80ed1306bf75098cf9bc0d1fd935390f9c46a7ef3d6cd3cf28e25079e011a9  Vistara_1.1.1_x64_en-US.msi
```

## 4. Installed Upgrade & Data Preservation Verification
- Previous installation backed up before upgrade.
- Installed via `Vistara_1.1.1_x64-setup.exe /S` → **`NSIS_EXIT_CODE=0`**.
- SQLite DB verified intact: `SCHEMA_VER=4`, `TABLES=15`, `IMPORTED=1`, `PRAGMA integrity_check=ok`.
- Zero personal paths remaining in published repository docs.

## 5. Physical vs Automated vs Untested Windows Scenarios
- **Physically verified on installed `v1.1.1`**:
  - Single-instance enforcement (`BUG-28`), NSIS upgrade, schema v4 migration.
  - Frame pacing `15 / 24 / 30 / 60 FPS` (`0.21–0.24 ms` avg jitter at 15/30/60, `0` late resyncs).
  - Dual-4K GPU optimization (`25.66% → 18.16%` GPU 3D avg, `16.67 ms → 0.43 ms` jitter).
  - `1080p@30`, `1440p@30`, dual different `1080p`, mixed `30/60 FPS` on 4K 60, `1080p VFR`, Main UI open (`440.9 MB` total WS while open → `23.07 MB` minimized).
  - **60-minute continuous dual-4K soak** (`494` loops, `0` errors, `min=01: 247.6 MB WS` → `min=60: 240.7 MB WS`, `0` remaining procs).
  - 30 Pause/Resume DB cycles, 50 Apply/Remove/Reapply DB cycles, 20 Tray/Minimized start-stop cycles.
- **Verified via isolated automated / fault-injection tests**:
  - `BUG-05..12`, `BUG-21` (local HTTP `200`/`206`/`416` server), `BUG-22`, `BUG-23`, `BUG-25`, `BUG-27` (corrupt DB backup/recovery), `BUG-29`, `BUG-33..38`, `FramePacer::sync_phase_from`.
- **Not executed interactively on active desktop** (to avoid disruption):
  - Physical monitor hot-unplug/reconnect, Windows Explorer restart, physical sleep/wake & lock/unlock, live audio/A-V sync across multi-codec sources, and interactive UI clicking for 50 Apply/Remove cycles.
