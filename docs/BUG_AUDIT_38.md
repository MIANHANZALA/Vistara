# Vistara v1.1.1 — 38-Bug Audit & Stabilization Tracker

Baseline: `v1.1.0` (`4b84987`) · Reference: `aliumutidiz/frame-rust` (`5e1c0e5`) · Branch: `stabilize/v1.1.1`

## High-Priority Findings (22)

| ID | Area | Status | Summary |
|---|---|---|---|
| BUG-01 | Rendering | In Progress | Decouple video playback speed from presentation FPS using monotonic clock + MF `llTimestamp` |
| BUG-02 | Rendering | In Progress | Forward & honor volume, mute, speed, effects, mouse interaction, fit modes, custom dims |
| BUG-03 | Rendering | In Progress | CPU decoder readiness handshake so init failures trigger fallback |
| BUG-04 | Rendering | In Progress | D3D11 readiness requires first-frame present + device-removed/reset handling |
| BUG-05 | Rendering | In Progress | Monotonic `apply_generation` first-frame handshake in `apply_and_verify` |
| BUG-06 | Rendering | In Progress | Guard `trim()`/`ClearState()` with `draw_lock` and only trim when all monitors paused/removed |
| BUG-07 | Rendering | In Progress | Evict failed/exited decoder streams so reapply creates healthy replacement |
| BUG-08 | Core | Planned | Preserve disconnected monitor configs & auto-restore on reconnect |
| BUG-09 | Core | Planned | Resolve static playlist paths from DB/library/cache and propagate errors |
| BUG-10 | Core | Planned | Combine manual, per-monitor, and auto pause reasons; respect guards on Resume |
| BUG-11 | Core | Planned | Explorer/`WorkerW` recovery with bounded backoff independent of topology changes |
| BUG-12 | Core | Planned | Per-monitor `IDesktopWallpaper` apply and per-monitor previous wallpaper save/restore |
| BUG-13 | Frontend | Planned | Validate download event payloads (finite numeric guards before `toFixed()`) |
| BUG-14 | Frontend | Planned | Fix Customize Studio Save IPC argument mismatch & await confirmation |
| BUG-15 | Frontend | Planned | Persist metadata in SQLite for Favorites across all wallpaper sources |
| BUG-16 | Frontend | Planned | Forward all selected options through Download & Apply |
| BUG-17 | Frontend | Planned | Resolve downloaded remote wallpaper IDs from persistent metadata |
| BUG-18 | Frontend | Planned | Strict preset JSON schema validation + React `ErrorBoundary` |
| BUG-19 | Frontend | Planned | Targeted Remove Wallpaper + explicit confirmation for bulk removal |
| BUG-20 | Downloads | Planned | Collision-resistant cache keys (ID + quality + custom spec + URL hash) |
| BUG-21 | Downloads | Planned | Strict HTTP resume (`If-Range`, `ETag`, `Content-Range`, 200/206/416) |
| BUG-22 | Downloads | Planned | Protect active/imported files from cache deletion; verify disk delete before DB delete |

## Medium-Priority Findings (16)

| ID | Area | Status | Summary |
|---|---|---|---|
| BUG-23 | Rendering | In Progress | Independent per-monitor FPS presentation schedules on shared decoders |
| BUG-24 | Rendering | In Progress | Read BT.601/BT.709/BT.2020 + limited/full range; explicit HDR detection |
| BUG-25 | Rendering | In Progress | Unsubscribe old decoder stream when replacing invalid native HWND |
| BUG-26 | Core | Planned | Route manual `refresh_monitors` through `reconcile_monitors_and_workerw` |
| BUG-27 | Core | Planned | Remove silent in-memory SQLite fallback; surface recovery error |
| BUG-28 | Core | Planned | Single-instance Windows named mutex + focus/reopen wake event |
| BUG-29 | Core | Planned | Transactional wallpaper replacement (prepare/verify before replacing; rollback on failure) |
| BUG-30 | Frontend | Planned | Typed IPC errors + rollback of failed optimistic UI updates |
| BUG-31 | Core | Planned | Proper playlist selection in scheduling + midnight (`24`) and overnight support |
| BUG-32 | Frontend | Planned | Cancel/ignore stale catalog search responses |
| BUG-33 | Downloads | Planned | Streaming 64 KB chunk SHA-256 cache verification + quarantine corrupt files |
| BUG-34 | Downloads | Planned | Scoped Tauri `AssetProtocolScope` for external cache directories |
| BUG-35 | Downloads | Planned | Persist download lifecycle states & recover interrupted downloads on restart |
| BUG-36 | Downloads | Planned | Stage imported media into temp file before committing; clean orphans on failure |
| BUG-37 | Downloads | Planned | Dynamic runtime concurrent download limit without restart |
| BUG-38 | Downloads | Planned | Update `last_accessed_at` on actual cache use + true LRU eviction |
