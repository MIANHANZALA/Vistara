# Vistara v1.1.1 — Validation Report

Branch: `stabilize/v1.1.1` · Baseline: `4b84987` (`v1.1.0`) · Candidate HEAD: `8b7d84c`

## 1. Automated Test & Build Results
All automated gates passed on the final candidate (`8b7d84c` / `1f63aee` for frontend & milestone E):

| Check | Result | Details |
|---|---|---|
| `cargo test --all-targets` | **PASS** | `59 passed; 0 failed; 0 ignored` (includes `probe_d3d11_video_hardware_decode_prototype`) |
| `cargo clippy --all-targets -- -D warnings` | **PASS** | `0 warnings, 0 errors` |
| `npm run test` (Vitest) | **PASS** | `8 passed; 0 failed` |
| `npm run lint` (ESLint) | **PASS** | `0 errors, 0 warnings` |
| `npm run build` (`tsc --noEmit && vite build`) | **PASS** | Built cleanly in `1.90s` |
| `npm run tauri:build` | **PASS** | Generated `vistara.exe`, NSIS (`2.63 MiB`), MSI (`3.57 MiB`) |
| `cargo fmt --check` | **INFO (non-zero)** | Pre-existing formatting drift across several files (`FMT_EXIT=1`); not reformatted broadly to keep diffs minimal |

## 2. Independent Codex Review
Command: `codex.cmd review --base 4b84987` (`OpenAI Codex v0.172.0`, read-only sandbox)
- **Finding `[P2]`**: `src-tauri/src/downloads/mod.rs:168-170` — `set_concurrency` only added permits on increases and did not enforce reductions on the semaphore.
- **Resolution**: Fixed in commit `8b7d84c` using `permit_debt` + `ConcurrencyPermitGuard` guarded by `concurrency_lock`, with regression test coverage for both idle and in-flight reductions (`dynamic_concurrency_updates_clamped`).
- No other definite issues reported.

## 3. Production Install, Checksums & Data Safety
- Installer: `C:\Vistara\src-tauri\target\release\bundle\nsis\Vistara_1.1.0_x64-setup.exe /S` → **`NSIS_EXIT_CODE=0`**
- Installed binary: `C:\Users\ahsan\AppData\Local\Vistara\vistara.exe`
- SQLite DB preserved: `C:\Users\ahsan\AppData\Local\Vistara\vistara.db` (`TABLES=14`, `IMPORTED=1`, `PRAGMA integrity_check=ok`)
- `v1.1.0` backup preserved at: `C:\Users\ahsan\.gemini\antigravity\brain\ef6c1efb-8d32-4195-9e0d-10f347e61af4\scratch\backup-v1.1.0\`
- `C:\UniversalMail` untouched (`git status --short` empty).

SHA-256 Checksums (`C:\Vistara\src-tauri\target\release\bundle\SHA256SUMS.txt`):
```
2460089f68fe1860734c2bdf54b9275d900bfa0e2c4cddfadf6143cf854aee6f  vistara.exe
446331fd95620db1362abf6f4e4d3b07b0ff56629157dd583d6df12bc3383d64  Vistara_1.1.0_x64-setup.exe
564454c8546553c9b32034d4e76111322ac0058cb117814069d707bee0d035f6  Vistara_1.1.0_x64_en-US.msi
```

## 4. Runtime Verification
- **Single-instance (`BUG-28`)**: Launched `vistara.exe --minimized` twice on installed binary → `PROCESS_COUNT=1` (`PID=28900`).
- **Live D3D11 + MF 4K playback**: Confirmed `D3D11 Media Foundation hardware decode active (NV12 shader, PTS clock)`, `DISPLAY1` (`2560x1600`), `DISPLAY5` (`1920x1080`), shared decoder, pause drop to `0.0%` GPU, and clean exit (`vistara.exe=0`, `LiveHosts=0`).

## 5. Untested Interactive / Destructive Scenarios
The following were **not** executed interactively on the user's active desktop to avoid disrupting work:
- Physical monitor disconnect/reconnect (`BUG-08` hotplug).
- Restarting Windows Explorer (`BUG-11`).
- Simulated power sleep/resume and lock screen transitions.
- Corrupting live `vistara.db` on disk to trigger recovery (`BUG-27`).
- Full 50× Apply/Remove soak cycle and long-duration A/V drift measurement.
- Live HTTP server returning crafted `200`/`206`/`416` responses (`BUG-21` tested via unit tests).
