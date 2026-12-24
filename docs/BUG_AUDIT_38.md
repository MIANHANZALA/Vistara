# Vistara v1.1.1 — 38-Bug Audit & Stabilization Tracker

Baseline: `v1.1.0` (`4b84987`) · Reference: `aliumutidiz/frame-rust` (`5e1c0e5`, `GPL-3.0-only`, clean-room study only) · Branch: `stabilize/v1.1.1` · Candidate Code HEAD: `f4ec962`

## Reconciled Summary (Exact Count = 38)

| Category | Count | IDs |
|---|---:|---|
| **Fixed & Verified (Automated + Live Desktop Runtime)** | **8** | `BUG-01`, `BUG-04`, `BUG-14`, `BUG-16`, `BUG-24`, `BUG-28`, `BUG-37`, `BUG-38` |
| **Fixed & Verified (Automated Unit / Fault-Injection Tests)** | **30** | `BUG-02`, `BUG-03`, `BUG-05..13`, `BUG-15`, `BUG-17..23`, `BUG-25..27`, `BUG-29..36` |
| **Partial / Open** | **0** | *(Interactive fault-injection scenarios not run on active desktop are listed in `VALIDATION_REPORT.md` §5.)* |
| **Total** | **38** | `BUG-01..38` |

## High-Priority Findings (22)

| ID | Area | Verification | Commits | Evidence / Test |
|---|---|---|---|---|
| BUG-01 | Rendering | Live + Auto | `99e7e3f`, `37ed82e`, `f4ec962` | `PlaybackClock` + MF `llTimestamp`. Test: `playback_clock_speed_pause_loop_and_clamp`. Live telemetry: 4 loops at `7.355s / 7.318s / 7.316s / 7.317s` (`440 frames / loop`). |
| BUG-02 | Rendering | Auto | `99e7e3f`, `bff6cd8`, `dcd8387` | `should_use_native_video` routes unmuted audio/FX to WebView2 fallback; shared stream key includes `@speed` bucket (`f4ec962` fixed passing `source_path` separately). |
| BUG-03 | Rendering | Auto | `99e7e3f` | CPU decoder one-shot `ready_tx`/`ready_rx` (3s timeout) readiness handshake triggers fallback on init failure. |
| BUG-04 | Rendering | Live + Auto | `99e7e3f`, `dcd8387` | D3D11 waits for first present + sets `context_lost` on `0x887A0005`/`0x887A0007` and rebuilds `SharedD3D11Context` on next attach. Test: `detects_dxgi_device_lost_errors`. |
| BUG-05 | Rendering | Auto (Fault-Inj) | `99e7e3f`, `37ed82e`, `8fc8720` | Real `apply_generation` on `WallpaperEngine`, `LiveHostDiagnostics`, and decoders. Test: `first_frame_ack_requires_matching_generation_and_rejects_stale_ack`. |
| BUG-06 | Rendering | Auto (Fault-Inj) | `99e7e3f`, `37ed82e`, `8fc8720` | `draw_lock` guards `CopySubresourceRegion` & `trim()`; `active_unpaused_streams` trims only when all streams pause. Test: `shared_subscribers_keep_pause_isolation_and_fastest_active_pacing`. |
| BUG-07 | Rendering | Auto (Fault-Inj) | `99e7e3f`, `8fc8720` | `alive: AtomicBool` evicts exited streams before reuse. Test: `exited_decoder_stream_is_never_reused`. |
| BUG-08 | Core | Auto (Fault-Inj) | `bff6cd8`, `8fc8720` | Disconnected monitor configs preserved in `EngineInner` & SQLite. Test: `disconnected_monitor_configuration_remains_in_engine_and_sqlite`. |
| BUG-09 | Core | Auto (Fault-Inj) | `1f63aee`, `8fc8720` | Playlist resolves catalog/imported/cache paths & propagates errors. Test: `playlist_static_missing_file_fails_with_error`. |
| BUG-10 | Core | Auto | `bff6cd8` | Tray Resume clears `manual_paused` while preserving `auto_pause_reason`. Test: `effective_pause_combines_all_sources`. |
| BUG-11 | Core | Auto (Fault-Inj) | `1f63aee`, `8fc8720` | Bounded WorkerW backoff `[0, 300, 1000, 2000]` ms. Test: `workerw_recovery_backoff_is_bounded`. |
| BUG-12 | Core | Auto (Fault-Inj) | `1f63aee`, `37ed82e`, `dcd8387` | Non-destructive migration **v4** `monitor_previous_wallpapers`, per-monitor `IDesktopWallpaper` capture/restore + `CoTaskMemFree` on every `PWSTR`. Test: `monitor_previous_wallpapers_are_isolated_and_saved_once`. |
| BUG-13 | Frontend | Auto | `99e7e3f` | `safeFiniteNumber` guards before `toFixed()` on download payloads. |
| BUG-14 | Frontend | Live + Auto | `99e7e3f` | Fixed `save_wallpaper_customization` IPC arg (`{ custom }`) and awaited boolean confirmation. |
| BUG-15 | Frontend | Auto | `99e7e3f`, `dcd8387` | `vistara.wallpaperMeta` persisted AND read back on init/lookup for Favorites across restarts. |
| BUG-16 | Frontend | Live + Auto | `99e7e3f`, `bff6cd8` | Forwarded `fitMode`, `volume`, `muted`, `speed`, `mouseInteractive` in `startDownloadIPC` & `start_download`. |
| BUG-17 | Frontend | Auto | `99e7e3f`, `dcd8387` | Persistent wallpaper metadata resolves downloaded remote items outside current catalog search. |
| BUG-18 | Frontend | Auto | `99e7e3f`, `dcd8387` | Strict `validatePresetJson` rejects any unknown field key + React `ErrorBoundary`. Vitest coverage in `vistara.test.ts`. |
| BUG-19 | Frontend | Auto | `99e7e3f` | `ConfirmDialog` required for bulk **Remove All** in `MonitorsView.tsx`. |
| BUG-20 | Downloads | Auto | `af6c567` | SHA-256 cache-key suffix in `part_file_name_for_key`. Test: `custom_part_file_names_do_not_collide`. |
| BUG-21 | Downloads | Auto (HTTP Server) | `af6c567`, `8fc8720`, `dcd8387` | Strict `Content-Range` (`start <= end < total`) + reject `206` when `existing_len == 0`. Local `127.0.0.1:0` tests: `http_200`, `http_206_resumes`, `http_206_mismatch`, `http_206_without_resume`, `http_416`. |
| BUG-22 | Downloads | Auto | `1f63aee` | Protects active (pinned) and imported wallpapers; verifies disk delete before DB delete. Tests: `cache_clear_preserves_imported_files_and_rows`, `cache_pruning_preserves_imported_wallpapers_and_prunes_downloads`. |

## Medium-Priority Findings (16)

| ID | Area | Verification | Commits | Evidence / Test |
|---|---|---|---|---|
| BUG-23 | Rendering | Auto (Fault-Inj) | `99e7e3f`, `8fc8720` | Independent per-monitor `last_presented` FPS schedules on shared decoders. Test: `shared_subscribers_keep_pause_isolation_and_fastest_active_pacing`. |
| BUG-24 | Rendering | Live + Auto | `99e7e3f` | Reads BT.601/BT.709/BT.2020 + limited/full range; rejects HDR PQ (`16`) / HLG (`18`). Test: `color_params_handles_matrices_range_and_hdr`. |
| BUG-25 | Rendering | Auto (Fault-Inj) | `99e7e3f`, `8fc8720` | Immediately unsubscribes old stream when replacing invalid HWND. Test: `replacing_invalid_host_unsubscribes_old_stream_subscriber`. |
| BUG-26 | Core | Auto | `bff6cd8` | `refresh_monitors` routed through `reconcile_monitors_and_workerw`. |
| BUG-27 | Core | Auto (Fault-Inj) | `bff6cd8`, `8fc8720` | Removed silent in-memory SQLite fallback; backs up corrupt DB to `.corrupt-*.bak` and recovers on disk. Test: `corrupt_database_is_backed_up_and_reopened_on_disk`. |
| BUG-28 | Core | Live + Auto | `bff6cd8`, `dcd8387` | Win32 `SingleInstance` mutex + wake event with retry loop on `ERROR_ALREADY_EXISTS`. Verified live: `SINGLE_INSTANCE_COUNT=1`. |
| BUG-29 | Core | Auto (Fault-Inj) | `1f63aee`, `37ed82e`, `dcd8387` | Pre-commit validation + multi-monitor rollback of static/live changes on failure. Test: `invalid_source_does_not_modify_saved_monitor_config`. |
| BUG-30 | Frontend | Auto | `99e7e3f`, `dcd8387` | Synchronous `nextSettings` persistence in `updateSettings` + typed IPC error rollback for favorites/cache. |
| BUG-31 | Core | Auto | `bff6cd8` | `playlists::schedule_matches_hour` supports midnight (`24`) and overnight ranges. Test: `schedule_handles_midnight_and_overnight`. |
| BUG-32 | Frontend | Auto | `99e7e3f` | Monotonic `catalogReqSeqRef` drops stale catalog search responses. |
| BUG-33 | Downloads | Auto | `1f63aee` | Streaming 64 KB chunked SHA-256 + `.corrupt` quarantine. Test: `verify_cache_integrity_streams_and_quarantines_corrupt_file`. |
| BUG-34 | Downloads | Auto (Fault-Inj) | `af6c567`, `8fc8720` | Scoped Tauri `asset_protocol_scope().allow_directory`. Test: `selected_external_cache_path_is_preserved_and_scoped`. |
| BUG-35 | Downloads | Auto | `1f63aee` | `mark_interrupted_downloads()` recovers `queued`/`downloading` rows on startup. Test: `mark_interrupted_downloads_recovers_active_rows`. |
| BUG-36 | Downloads | Auto | `af6c567` | Atomic `.staging-{id}.{ext}` import staging + cleanup on failure. Tests: `imports_valid_mp4_as_live`, `imports_valid_image_and_keeps_source`, `rejects_invalid_magic_bytes`. |
| BUG-37 | Downloads | Live + Auto | `af6c567`, `8b7d84c` | Dynamic runtime concurrency with `permit_debt` + `ConcurrencyPermitGuard` enforcing reductions. Test: `dynamic_concurrency_updates_clamped`. |
| BUG-38 | Downloads | Live + Auto | `1f63aee` | `touch_cache_entry` & `touch_cache_entry_by_path` update LRU order on actual use. Test: `touch_cache_entry_updates_lru_order`. |
