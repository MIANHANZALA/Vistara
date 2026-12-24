# Vistara v1.1.1 — 38-Bug Audit & Stabilization Tracker

Baseline: `v1.1.0` (`4b84987`) · Reference: `aliumutidiz/frame-rust` (`5e1c0e5`, `GPL-3.0-only`, clean-room study only) · Branch: `stabilize/v1.1.1` · Candidate HEAD: `8b7d84c`

Status Legend:
- **Fixed & Verified**: Implemented and backed by automated test(s) and/or live Windows runtime verification.
- **Fixed (Code & Build)**: Implemented and verified by compilation/clippy/unit suite; full interactive desktop fault-injection not executed in this cycle.
- **Partial**: Core guard implemented; specific sub-scenario documented as remaining work.

## High-Priority Findings (22)

| ID | Area | Status | Commit | Summary & Evidence |
|---|---|---|---|---|
| BUG-01 | Rendering | Fixed & Verified | `99e7e3f` | Added `PlaybackClock` (monotonic `Instant` + MF `llTimestamp`, speed clamped `0.25..=4.0`, pause freeze/resume, EOF loop) in `cpu_video.rs` & `d3d11_video.rs`. Test: `playback_clock_speed_pause_loop_and_clamp`. Live log confirmed `PTS clock`. |
| BUG-02 | Rendering | Fixed & Verified | `99e7e3f`, `bff6cd8` | Added `playback_speed` & `update_speed()` on native decoders; `should_use_native_video` in `engine/mod.rs` routes unmuted audio, CSS filters, and overlay opacity to WebView2 fallback instead of silently ignoring them. |
| BUG-03 | Rendering | Fixed & Verified | `99e7e3f` | Added one-shot `ready_tx`/`ready_rx` (3s timeout) readiness handshake in `cpu_video.rs` `SharedDecodeStream::spawn` so init failures trigger fallback. |
| BUG-04 | Rendering | Fixed & Verified | `99e7e3f` | D3D11 waits for `open_hw_source_reader` + first `IMFDXGIBuffer` + `present_nv12_srv` (when unpaused) before readiness ack; detects `0x887A0005` / `0x887A0007` device-lost/reset. Test: `detects_dxgi_device_lost_errors`. |
| BUG-05 | Rendering | Fixed (Code & Build) | `99e7e3f` | Carried `generation: u64` on `StreamSub`/`StreamSubscriber` and emitted it in diagnostics (`d3d11_video.rs`, `cpu_video.rs`, `platform/mod.rs`). |
| BUG-06 | Rendering | Fixed (Code & Build) | `99e7e3f` | Guarded `trim()`/`ClearState()`/`Flush()` with `draw_lock` only when all monitors are paused/removed; removed unconditional `ctx.trim()` from single-monitor `release_resources()`. |
| BUG-07 | Rendering | Fixed (Code & Build) | `99e7e3f` | Added `alive: AtomicBool` on both decode streams and evicts dead streams before reuse. |
| BUG-08 | Core | Fixed (Code & Build) | `bff6cd8` | Verified `refresh_monitors` never deletes disconnected monitor configs from `self.configs` or SQLite; configs persist across disconnect/reconnect. Interactive hot-unplug not executed on active desktop. |
| BUG-09 | Core | Fixed (Code & Build) | `1f63aee` | `advance_active_playlist` in `commands.rs` resolves paths across catalog, imported library, and cache entries (`file_path` check + `touch_cache_entry`) and returns explicit errors instead of discarding apply results. |
| BUG-10 | Core | Fixed & Verified | `bff6cd8` | Tray Resume clears `manual_paused` while preserving `auto_pause_reason` (lock, sleep, fullscreen, battery). Test: `effective_pause_combines_all_sources`. |
| BUG-11 | Core | Fixed (Code & Build) | `1f63aee` | Added bounded backoff retry (`[0, 300, 1000, 2000]` ms) around `reconcile_monitors_and_workerw` in `lib.rs`. Explorer restart not triggered on active desktop. |
| BUG-12 | Core | Partial | `1f63aee` | `apply_static_wallpaper_for_monitor` in `platform/windows.rs` uses per-monitor `IDesktopWallpaper` and refuses to fall back to global `SPI_SETDESKWALLPAPER` when `monitor_rect` is `Some(...)`. Per-monitor previous wallpaper restore history remains future work. |
| BUG-13 | Frontend | Fixed & Verified | `99e7e3f` | Added `safeFiniteNumber` guards before `toFixed()` in download progress handler (`VistaraContext.tsx`). |
| BUG-14 | Frontend | Fixed & Verified | `99e7e3f` | Fixed `save_wallpaper_customization` IPC arg from `{ customization }` to `{ custom }` in `tauriBridge.ts` and awaited boolean confirmation in `WallpaperDetailModal.tsx`. |
| BUG-15 | Frontend | Fixed & Verified | `99e7e3f` | Persists wallpaper metadata in `localStorage` (`vistara.wallpaperMeta`) when favoriting so built-in/imported/downloaded favorites survive restarts (`VistaraContext.tsx`). |
| BUG-16 | Frontend | Fixed & Verified | `99e7e3f`, `bff6cd8` | Forwarded `fitMode`, `volume`, `muted`, `speed`, `mouseInteractive` in `startDownloadIPC`, `downloadAndApply`, and Rust `start_download` command. |
| BUG-17 | Frontend | Fixed & Verified | `99e7e3f` | Resolves downloaded remote wallpaper metadata from persistent map even after leaving search/catalog view (`VistaraContext.tsx`). |
| BUG-18 | Frontend | Fixed & Verified | `99e7e3f` | Added strict `validatePresetJson` (`src/lib/presetSchema.ts`) matching `WallpaperCustomization` + React `ErrorBoundary` (`src/components/ui/ErrorBoundary.tsx`, `src/App.tsx`). |
| BUG-19 | Frontend | Fixed & Verified | `99e7e3f` | Added `ConfirmDialog` for **Remove All** in `MonitorsView.tsx`. |
| BUG-20 | Downloads | Fixed & Verified | `af6c567` | Replaced non-unique part/final filenames with `part_file_name_for_key` using SHA-256 suffix of full cache key (`downloads/mod.rs`). Test: `custom_part_file_names_do_not_collide`. |
| BUG-21 | Downloads | Fixed & Verified | `af6c567` | Added `parse_content_range_start` and strict HTTP `206` offset validation in `downloads/mod.rs`. Test: `parses_content_range_headers_strictly`. |
| BUG-22 | Downloads | Fixed & Verified | `1f63aee` | `clear_cache_entries`, `delete_cache_item`, `clear_all_cache`, and `prune_cache_to_limit` protect active (pinned) and imported wallpapers and require disk `fs::remove_file` success before removing DB rows. Tests: `cache_clear_preserves_imported_files_and_rows`, `cache_pruning_preserves_imported_wallpapers_and_prunes_downloads`. |

## Medium-Priority Findings (16)

| ID | Area | Status | Commit | Summary & Evidence |
|---|---|---|---|---|
| BUG-23 | Rendering | Fixed (Code & Build) | `99e7e3f` | Independent per-monitor `last_presented: Instant` FPS pacing schedules on shared decoders (`d3d11_video.rs`, `cpu_video.rs`). |
| BUG-24 | Rendering | Fixed & Verified | `99e7e3f` | Reads `MF_MT_YUV_MATRIX`, `MF_MT_VIDEO_NOMINAL_RANGE`, `MF_MT_TRANSFER_FUNCTION`; rejects HDR PQ (`16`) / HLG (`18`) explicitly; expanded HLSL `FitParams` cbuffer with `colorParams`. Test: `color_params_handles_matrices_range_and_hdr`. |
| BUG-25 | Rendering | Fixed (Code & Build) | `99e7e3f` | Unsubscribes old decoder stream immediately when `!reuse_host` replaces an invalid HWND. |
| BUG-26 | Core | Fixed & Verified | `bff6cd8` | Routed manual `refresh_monitors` command through `reconcile_monitors_and_workerw` (`commands.rs`). |
| BUG-27 | Core | Fixed (Code & Build) | `bff6cd8` | Removed silent `Database::open_in_memory()` fallback in `lib.rs`; backs up corrupt DB to `vistara.db.corrupt-<ts>.bak` and recovers on disk. |
| BUG-28 | Core | Fixed & Verified | `bff6cd8` | Implemented Win32 `SingleInstance` named mutex + wake event (`lib.rs`). Verified live on installed EXE (`PROCESS_COUNT=1` after launching a second `vistara.exe`). |
| BUG-29 | Core | Partial | `1f63aee` | `WallpaperEngine::apply` validates file existence and prepares hosts before updating `self.configs`/SQLite. Full pre-swap rollback snapshot of previous live host remains future work. |
| BUG-30 | Frontend | Fixed & Verified | `99e7e3f` | Replaced swallowed IPC errors with boolean confirmation and rollback of optimistic UI updates for favorites, cache operations, and settings (`tauriBridge.ts`, `VistaraContext.tsx`). |
| BUG-31 | Core | Fixed & Verified | `bff6cd8` | Added `playlists::schedule_matches_hour` handling midnight (`end_hour == 24`) and overnight (`start_hour > end_hour`) schedules (`playlists/mod.rs`, `lib.rs`). Test: `schedule_handles_midnight_and_overnight`. |
| BUG-32 | Frontend | Fixed & Verified | `99e7e3f` | Added monotonic `catalogReqSeqRef` in `refreshCatalog` so stale search responses never overwrite newer queries (`VistaraContext.tsx`). |
| BUG-33 | Downloads | Fixed & Verified | `1f63aee` | Replaced `fs::read(path)` in `verify_cache_integrity` with streaming 64 KB chunked SHA-256 and quarantines corrupt files to `<path>.corrupt` (`db/mod.rs`). Test: `verify_cache_integrity_streams_and_quarantines_corrupt_file`. |
| BUG-34 | Downloads | Fixed (Code & Build) | `af6c567` | Scoped Tauri `asset_protocol_scope().allow_directory(&cache_path, true)` when saving settings (`commands.rs`). |
| BUG-35 | Downloads | Fixed & Verified | `1f63aee` | Added `Database::mark_interrupted_downloads()` called on startup in `lib.rs` to mark unfinished `queued`/`downloading` rows as `'interrupted'`. Test: `mark_interrupted_downloads_recovers_active_rows`. |
| BUG-36 | Downloads | Fixed & Verified | `af6c567` | Staged imported files to `library/.staging-{id}.{ext}` before atomic `fs::rename`, cleaning staging on error (`library/mod.rs`). Tests: `imports_valid_mp4_as_live`, `imports_valid_image_and_keeps_source`, `rejects_invalid_magic_bytes`. |
| BUG-37 | Downloads | Fixed & Verified | `af6c567`, `8b7d84c` | Wired `DownloadManager::set_concurrency` to `save_settings` and fixed Codex P2 finding using `permit_debt` + `ConcurrencyPermitGuard` so reductions are enforced on the semaphore. Test: `dynamic_concurrency_updates_clamped`. |
| BUG-38 | Downloads | Fixed & Verified | `1f63aee` | Added `touch_cache_entry` & `touch_cache_entry_by_path` called when serving cache hits and applying wallpapers (`db/mod.rs`, `commands.rs`, `engine/mod.rs`). Test: `touch_cache_entry_updates_lru_order`. |
