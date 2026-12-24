use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::catalog::{
    curated_open_wallpapers, pick_source_url, search_wallhaven, CatalogSearchQuery,
    CatalogSearchResult, CatalogWallpaper,
};
use crate::config::{
    app_data_root, AppConfig, CustomQualitySpec, EffectiveEngineConfig, QualityTier,
};
use crate::db::{
    AutomationSchedule, CacheEntryRecord, Database, DownloadRecord, ImportedWallpaperRecord,
    PlaylistRecord, PluginState, WallpaperCustomization,
};
use crate::downloads::{make_cache_key, DownloadManager};
use crate::engine::{
    ApplyWallpaperRequest, EngineStatus, LiveHostDiagnostics, MonitorView, RuntimeDiagnostics, SystemMetrics, WallpaperEngine,
};
use crate::platform::{self, FitMode};
use crate::playlists::pick_next_playlist_item;
use crate::plugins::{discover_plugins_with_states, InstalledPlugin};

pub struct AppState {
    pub db: Arc<Database>,
    pub config: Mutex<AppConfig>,
    pub downloads: Arc<DownloadManager>,
    pub engine: Arc<WallpaperEngine>,
    pub gpu_registry_applied: AtomicBool,
}

#[tauri::command]
pub fn pick_local_wallpaper_file() -> Option<String> {
    platform::pick_local_wallpaper_file()
}

#[tauri::command]
pub fn import_local_wallpaper(
    state: State<'_, AppState>,
    source_path: String,
) -> Result<ImportedWallpaperRecord, String> {
    crate::library::import_local_wallpaper(
        &state.db,
        Path::new(&source_path),
        &app_data_root().join("library"),
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_imported_wallpapers(
    state: State<'_, AppState>,
) -> Result<Vec<ImportedWallpaperRecord>, String> {
    let mut records = state
        .db
        .list_imported_wallpapers()
        .map_err(|e| e.to_string())?;
    let library = app_data_root().join("library");
    for rec in &mut records {
        crate::library::resolve_imported_metadata(rec, &library);
    }
    Ok(records)
}

#[tauri::command]
pub fn remove_imported_wallpaper(state: State<'_, AppState>, id: String) -> Result<(), String> {
    crate::library::remove_imported_wallpaper(&state.db, &id, &app_data_root().join("library"))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_effective_engine_config(
    state: State<'_, AppState>,
) -> Result<EffectiveEngineConfig, String> {
    let cfg = state.config.lock().map_err(|_| "Config lock poisoned")?;
    Ok(cfg.effective_config(
        platform::detect_gpu_adapter_name(),
        state.gpu_registry_applied.load(Ordering::Relaxed),
    ))
}

#[tauri::command]
pub fn get_live_host_payload(
    state: State<'_, AppState>,
    monitor_id: String,
) -> Option<crate::engine::LiveHostPayload> {
    state.engine.get_live_host_payload(&monitor_id)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheVerifyResult {
    pub valid: usize,
    pub removed: usize,
}

#[tauri::command]
pub async fn catalog_search(
    state: State<'_, AppState>,
    query: CatalogSearchQuery,
) -> Result<CatalogSearchResult, String> {
    let mut items = curated_open_wallpapers();
    let api_key = {
        let cfg = state.config.lock().map_err(|_| "Config lock poisoned")?;
        cfg.wallhaven_api_key.clone()
    };

    let mut provider_note: Option<String> = None;
    let mut wallhaven_active = false;

    if (query.provider == "all" || query.provider == "wallhaven") && query.kind != "live" {
        match search_wallhaven(&state.downloads.client, &query, &api_key).await {
            Ok(mut wh_items) => {
                wallhaven_active = true;
                if query.provider == "wallhaven" {
                    items = wh_items;
                } else {
                    items.append(&mut wh_items);
                }
            }
            Err(err) => {
                provider_note = Some(format!(
                        "Wallhaven online feed unavailable ({err}); showing open-source Vistara catalog."
                    ));
                if query.provider == "wallhaven" {
                    items = curated_open_wallpapers();
                }
            }
        }
    }

    // Apply local filtering to Vistara Open items
    let q_lower = query.query.trim().to_lowercase();
    items.retain(|w| {
        if query.provider == "vistara-open" && w.provider != "vistara-open" {
            return false;
        }
        if query.kind != "all" && w.kind != query.kind {
            return false;
        }
        if query.category != "All" && w.category.to_lowercase() != query.category.to_lowercase() {
            return false;
        }
        if query.aspect_ratio != "all" && w.aspect_ratio != query.aspect_ratio {
            return false;
        }
        if !q_lower.is_empty() && w.provider == "vistara-open" {
            let hay = format!(
                "{} {} {} {}",
                w.title,
                w.author,
                w.category,
                w.tags.join(" ")
            )
            .to_lowercase();
            if !hay.contains(&q_lower) {
                return false;
            }
        }
        true
    });

    Ok(CatalogSearchResult {
        items,
        provider_note,
        wallhaven_active,
    })
}

#[tauri::command]
pub fn get_engine_status(state: State<'_, AppState>) -> Result<EngineStatus, String> {
    let guard = state
        .engine
        .inner
        .lock()
        .map_err(|_| "Engine lock poisoned")?;
    Ok(guard.status())
}

#[tauri::command]
pub fn list_monitors(state: State<'_, AppState>) -> Result<Vec<MonitorView>, String> {
    let guard = state
        .engine
        .inner
        .lock()
        .map_err(|_| "Engine lock poisoned")?;
    Ok(guard.monitor_views())
}

#[tauri::command]
pub fn refresh_monitors(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<MonitorView>, String> {
    // BUG-26: Route manual monitor refresh through the same reconciliation pipeline
    // used by automatic topology/WorkerW recovery.
    let _ = state
        .engine
        .reconcile_monitors_and_workerw(&app, &state.db);
    let mut guard = state
        .engine
        .inner
        .lock()
        .map_err(|_| "Engine lock poisoned")?;
    Ok(guard.refresh_monitors(&state.db))
}

#[tauri::command]
pub async fn apply_wallpaper(
    app: AppHandle,
    state: State<'_, AppState>,
    request: ApplyWallpaperRequest,
) -> Result<EngineStatus, String> {
    let cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock poisoned")?
        .clone();
    state
        .engine
        .apply_and_verify(&app, &state.db, &cfg, request).await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn remove_wallpaper(app: AppHandle, state: State<'_, AppState>, monitor_id: Option<String>) -> Result<EngineStatus, String> {
    state.engine.remove_wallpaper(&app, &state.db, monitor_id.as_deref()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn report_live_host_diagnostics(state: State<'_, AppState>, report: LiveHostDiagnostics) {
    state.engine.record_host_diagnostics(report);
}

#[tauri::command]
pub fn get_runtime_diagnostics(state: State<'_, AppState>) -> Result<RuntimeDiagnostics, String> {
    Ok(state.engine.get_runtime_diagnostics())
}

#[tauri::command]
pub fn set_playback_state(
    app: AppHandle,
    state: State<'_, AppState>,
    paused: bool,
) -> Result<EngineStatus, String> {
    {
        let mut guard = state
            .engine
            .inner
            .lock()
            .map_err(|_| "Engine lock poisoned")?;
        guard.manual_paused = paused;
    }
    let guard = state
        .engine
        .inner
        .lock()
        .map_err(|_| "Engine lock poisoned")?;
    let effective = guard.manual_paused || guard.auto_pause_reason.is_some();
    drop(guard);
    state.engine.broadcast_pause(&app, effective);
    let guard = state
        .engine
        .inner
        .lock()
        .map_err(|_| "Engine lock poisoned")?;
    Ok(guard.status())
}

#[tauri::command]
pub fn set_monitor_config(
    app: AppHandle,
    state: State<'_, AppState>,
    monitor_id: String,
    fit_mode: Option<FitMode>,
    paused: Option<bool>,
    volume: Option<f32>,
    fps_override: Option<u32>,
) -> Result<Vec<MonitorView>, String> {
    let mut guard = state
        .engine
        .inner
        .lock()
        .map_err(|_| "Engine lock poisoned")?;
    if let Some(rec) = guard.configs.get_mut(&monitor_id) {
        if let Some(fm) = fit_mode {
            rec.fit_mode = fm.as_str().to_string();
        }
        if let Some(p) = paused {
            rec.paused = p;
        }
        if let Some(v) = volume {
            rec.volume = v.clamp(0.0, 1.0);
        }
        if let Some(fps) = fps_override {
            rec.fps_override = Some(fps.clamp(15, 144));
        }
        let cloned = rec.clone();
        let _ = state.db.save_monitor_config(&cloned);
    }
    let views = guard.monitor_views();
    drop(guard);
    state.engine.sync_monitor_live_host(&app, &monitor_id);
    Ok(views)
}

#[tauri::command]
pub fn get_system_metrics(state: State<'_, AppState>) -> Result<SystemMetrics, String> {
    let mut guard = state
        .engine
        .inner
        .lock()
        .map_err(|_| "Engine lock poisoned")?;
    Ok(guard.sample_metrics())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn start_download(
    app: AppHandle,
    state: State<'_, AppState>,
    wallpaper: CatalogWallpaper,
    quality: QualityTier,
    custom_spec: Option<CustomQualitySpec>,
    target_monitor_id: String,
    auto_apply: bool,
    fit_mode: Option<FitMode>,
    volume: Option<f32>,
    muted: Option<bool>,
    speed: Option<f32>,
    mouse_interactive: Option<bool>,
) -> Result<String, String> {
    if wallpaper.provider == "local-import"
        || state
            .db
            .is_imported_wallpaper(&wallpaper.id)
            .unwrap_or(false)
    {
        let mut rec = state
            .db
            .get_imported_wallpaper(&wallpaper.id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Imported wallpaper record was not found".to_string())?;
        crate::library::resolve_imported_metadata(&mut rec, &app_data_root().join("library"));
        if !rec.file_exists {
            return Err(format!(
                "Imported wallpaper file is missing: {}",
                rec.file_path
            ));
        }
        if auto_apply {
            let cfg = state
                .config
                .lock()
                .map_err(|_| "Config lock poisoned")?
                .clone();
            let preserved_fit_mode = {
                let guard = state
                    .engine
                    .inner
                    .lock()
                    .map_err(|_| "Engine lock poisoned")?;
                let key = if target_monitor_id == "all" {
                    guard.detected.first().map(|m| m.id.as_str())
                } else {
                    Some(target_monitor_id.as_str())
                };
                key.and_then(|id| guard.configs.get(id))
                    .map(|c| FitMode::parse(&c.fit_mode))
                    .unwrap_or(FitMode::Fill)
            };
            let req = ApplyWallpaperRequest {
                wallpaper_id: rec.id,
                monitor_id: if target_monitor_id == "all" {
                    None
                } else {
                    Some(target_monitor_id)
                },
                quality,
                custom_spec,
                fit_mode: fit_mode.unwrap_or(preserved_fit_mode),
                is_live: rec.kind == "live",
                live_renderer: if rec.kind == "live" {
                    Some("video".into())
                } else {
                    None
                },
                shader_preset: None,
                file_path: Some(rec.file_path),
                image_url: None,
                volume: Some(volume.unwrap_or(cfg.volume)),
                muted: Some(muted.unwrap_or(cfg.muted)),
                speed: Some(speed.unwrap_or(1.0)),
                mouse_interactive: Some(mouse_interactive.unwrap_or(true)),
            };
            state
                .engine
                .apply(&app, &state.db, &cfg, req)
                .map_err(|e| e.to_string())?;
        }
        return Ok("local-applied".into());
    }
    let cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock poisoned")?
        .clone();

    let source_url = pick_source_url(&wallpaper, quality)
        .ok_or_else(|| "No downloadable source URL for selected quality".to_string())?;

    // Built-in live shaders/particles don't need HTTP download; apply directly
    if source_url.starts_with("vistara://") {
        if auto_apply {
            let req = ApplyWallpaperRequest {
                wallpaper_id: wallpaper.id.clone(),
                monitor_id: if target_monitor_id == "all" {
                    None
                } else {
                    Some(target_monitor_id.clone())
                },
                quality,
                custom_spec,
                fit_mode: fit_mode.unwrap_or(FitMode::Fill),
                is_live: true,
                live_renderer: wallpaper.live_renderer.clone(),
                shader_preset: wallpaper.shader_preset.clone(),
                file_path: None,
                image_url: Some(wallpaper.image_url.clone()),
                volume: Some(volume.unwrap_or(cfg.volume)),
                muted: Some(muted.unwrap_or(cfg.muted)),
                speed: Some(1.0),
                mouse_interactive: Some(true),
            };
            state
                .engine
                .apply(&app, &state.db, &cfg, req)
                .map_err(|e| e.to_string())?;
        }
        return Ok("builtin-applied".to_string());
    }

    let cache_key = make_cache_key(&wallpaper.id, quality, custom_spec.as_ref());
    if let Ok(Some(existing)) = state.db.get_cache_entry(&cache_key) {
        if Path::new(&existing.file_path).exists() {
            let _ = state.db.touch_cache_entry(&cache_key);
            if auto_apply {
                let req = ApplyWallpaperRequest {
                    wallpaper_id: wallpaper.id.clone(),
                    monitor_id: if target_monitor_id == "all" {
                        None
                    } else {
                        Some(target_monitor_id.clone())
                    },
                    quality,
                    custom_spec,
                    fit_mode: FitMode::Fill,
                    is_live: wallpaper.kind == "live",
                    live_renderer: wallpaper.live_renderer.clone(),
                    shader_preset: wallpaper.shader_preset.clone(),
                    file_path: Some(existing.file_path),
                    image_url: Some(wallpaper.image_url),
                    volume: Some(cfg.volume),
                    muted: Some(cfg.muted),
                    speed: Some(1.0),
                    mouse_interactive: Some(true),
                };
                state
                    .engine
                    .apply(&app, &state.db, &cfg, req)
                    .map_err(|e| e.to_string())?;
            }
            return Ok("cached-applied".to_string());
        }
    }

    let download_id = format!("dl-{}", uuid::Uuid::new_v4());
    let ctrl = state.downloads.register_control(&download_id);
    let downloads = Arc::clone(&state.downloads);
    let db = Arc::clone(&state.db);
    let engine = Arc::clone(&state.engine);
    let dl_id_clone = download_id.clone();
    let wp_clone = wallpaper.clone();
    let target_clone = target_monitor_id.clone();

    tauri::async_runtime::spawn(async move {
        let app_for_progress = app.clone();
        let res = downloads
            .download_to_cache(
                &db,
                Path::new(&cfg.cache_directory),
                &dl_id_clone,
                &wp_clone.id,
                quality,
                custom_spec.clone(),
                &target_clone,
                &source_url,
                ctrl,
                move |evt| {
                    let _ = app_for_progress.emit("download://progress", &evt);
                },
            )
            .await;

        downloads.remove_control(&dl_id_clone);

        let completion: Result<(), String> = match res {
            Ok(entry) => {
                if cfg.auto_prune_cache {
                    let pinned: Vec<String> = {
                        let guard = engine.inner.lock().expect("engine mutex poisoned");
                        guard
                            .configs
                            .values()
                            .filter_map(|c| c.active_wallpaper_id.clone())
                            .collect()
                    };
                    let max_bytes = u64::from(cfg.max_cache_gb) * 1024 * 1024 * 1024;
                    let _ = db.prune_cache_to_limit(max_bytes, &pinned);
                }

                if auto_apply {
                    let req = ApplyWallpaperRequest {
                        wallpaper_id: wp_clone.id.clone(),
                        monitor_id: if target_clone == "all" {
                            None
                        } else {
                            Some(target_clone.clone())
                        },
                        quality,
                        custom_spec,
                        fit_mode: FitMode::Fill,
                        is_live: wp_clone.kind == "live",
                        live_renderer: wp_clone.live_renderer.clone(),
                        shader_preset: wp_clone.shader_preset.clone(),
                        file_path: Some(entry.file_path),
                        image_url: Some(wp_clone.image_url),
                        volume: Some(cfg.volume),
                        muted: Some(cfg.muted),
                        speed: Some(1.0),
                        mouse_interactive: Some(true),
                    };
                    if let Err(err) = engine.apply(&app, &db, &cfg, req) {
                        Err(err.to_string())
                    } else {
                        Ok(())
                    }
                } else {
                    Ok(())
                }
            }
            Err(err) => Err(err.to_string()),
        };
        if let Err(error) = completion {
            let _ = app.emit("download://progress", serde_json::json!({"id": dl_id_clone, "wallpaperId": wp_clone.id, "status": "failed", "error": error}));
        }
    });

    Ok(download_id)
}

#[tauri::command]
pub fn pause_download(state: State<'_, AppState>, id: String) -> bool {
    state.downloads.set_paused(&id, true)
}

#[tauri::command]
pub fn resume_download(state: State<'_, AppState>, id: String) -> bool {
    state.downloads.set_paused(&id, false)
}

#[tauri::command]
pub fn cancel_download(state: State<'_, AppState>, id: String) -> bool {
    state.downloads.cancel(&id)
}

#[tauri::command]
pub fn list_downloads(state: State<'_, AppState>) -> Result<Vec<DownloadRecord>, String> {
    state.db.list_downloads(50).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_cache(state: State<'_, AppState>) -> Result<Vec<CacheEntryRecord>, String> {
    state.db.list_cache_entries().map_err(|e| e.to_string())
}

fn clear_cache_entries(
    db: &Database,
    entries: Vec<CacheEntryRecord>,
    pinned: &[String],
) -> Result<usize, String> {
    let imported_ids = db
        .list_imported_wallpaper_ids()
        .map_err(|e| e.to_string())?;
    let mut removed = 0;
    let mut errors = Vec::new();
    for entry in entries {
        if imported_ids.contains(&entry.wallpaper_id) || pinned.contains(&entry.wallpaper_id) {
            continue;
        }
        // BUG-22: Verify filesystem deletion before removing DB records.
        let path = Path::new(&entry.file_path);
        if path.exists() {
            if let Err(err) = std::fs::remove_file(path) {
                errors.push(format!("{}: {err}", path.display()));
                continue;
            }
        }
        if db
            .delete_cache_entry(&entry.cache_key)
            .map_err(|e| e.to_string())?
            .is_some()
        {
            removed += 1;
        }
    }
    if !errors.is_empty() {
        return Err(format!(
            "Failed to delete {} cached file(s): {}",
            errors.len(),
            errors.join("; ")
        ));
    }
    Ok(removed)
}

#[tauri::command]
pub fn delete_cache_item(state: State<'_, AppState>, cache_key: String) -> Result<(), String> {
    if let Some(entry) = state
        .db
        .get_cache_entry(&cache_key)
        .map_err(|e| e.to_string())?
    {
        if state
            .db
            .is_imported_wallpaper(&entry.wallpaper_id)
            .map_err(|e| e.to_string())?
        {
            return Err(
                "Imported wallpapers must be removed from the library, not cache".to_string(),
            );
        }
        let is_pinned = state
            .engine
            .inner
            .lock()
            .map(|g| {
                g.configs
                    .values()
                    .any(|c| c.active_wallpaper_id.as_deref() == Some(entry.wallpaper_id.as_str()))
            })
            .unwrap_or(false);
        if is_pinned {
            return Err("Cannot delete cache entry while wallpaper is active".to_string());
        }
        let path = Path::new(&entry.file_path);
        if path.exists() {
            std::fs::remove_file(path)
                .map_err(|e| format!("Failed to delete cached file {}: {e}", path.display()))?;
        }
    }
    let _ = state
        .db
        .delete_cache_entry(&cache_key)
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn clear_unused_cache(state: State<'_, AppState>) -> Result<usize, String> {
    let pinned: Vec<String> = {
        let guard = state
            .engine
            .inner
            .lock()
            .map_err(|_| "Engine lock poisoned")?;
        guard
            .configs
            .values()
            .filter_map(|c| c.active_wallpaper_id.clone())
            .collect()
    };
    let entries = state.db.list_cache_entries().map_err(|e| e.to_string())?;
    clear_cache_entries(&state.db, entries, &pinned)
}

#[tauri::command]
pub fn clear_all_cache(state: State<'_, AppState>) -> Result<(), String> {
    let pinned: Vec<String> = {
        let guard = state
            .engine
            .inner
            .lock()
            .map_err(|_| "Engine lock poisoned")?;
        guard
            .configs
            .values()
            .filter_map(|c| c.active_wallpaper_id.clone())
            .collect()
    };
    let entries = state.db.list_cache_entries().map_err(|e| e.to_string())?;
    clear_cache_entries(&state.db, entries, &pinned)?;
    Ok(())
}

#[tauri::command]
pub fn verify_cache_integrity(state: State<'_, AppState>) -> Result<CacheVerifyResult, String> {
    let (valid, removed) = state
        .db
        .verify_cache_integrity()
        .map_err(|e| e.to_string())?;
    Ok(CacheVerifyResult { valid, removed })
}

#[tauri::command]
pub fn get_favorites(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    state.db.list_favorites().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn toggle_favorite(state: State<'_, AppState>, wallpaper_id: String) -> Result<bool, String> {
    state
        .db
        .toggle_favorite(&wallpaper_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_recent(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    state.db.list_recent(20).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<AppConfig, String> {
    let cfg = state.config.lock().map_err(|_| "Config lock poisoned")?;
    Ok(cfg.clone())
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    mut settings: AppConfig,
) -> Result<AppConfig, String> {
    settings.validate();
    let _ = platform::set_launch_on_startup(settings.launch_on_startup);
    platform::apply_windows_gpu_preference(&settings.gpu_preference).map_err(|e| e.to_string())?;
    state
        .gpu_registry_applied
        .store(cfg!(windows), Ordering::Relaxed);
    state
        .db
        .save_settings(&settings)
        .map_err(|e| e.to_string())?;
    let mut guard = state.config.lock().map_err(|_| "Config lock poisoned")?;
    *guard = settings.clone();
    drop(guard);
    // BUG-37: Apply dynamic concurrent download limit without restarting.
    state
        .downloads
        .set_concurrency(settings.concurrent_downloads as usize);
    // BUG-34: Scope asset protocol access to user-selected external cache directory.
    let cache_path = std::path::PathBuf::from(&settings.cache_directory);
    if cache_path.is_dir() {
        let _ = app.asset_protocol_scope().allow_directory(&cache_path, true);
    }
    state.engine.apply_settings_live(&app, &settings);
    Ok(settings)
}

#[tauri::command]
pub fn backup_database(state: State<'_, AppState>) -> Result<String, String> {
    let dest = app_data_root().join("backups");
    state.db.backup_database(&dest).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_playlists(state: State<'_, AppState>) -> Result<Vec<PlaylistRecord>, String> {
    state.db.list_playlists().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_playlist(state: State<'_, AppState>, playlist: PlaylistRecord) -> Result<(), String> {
    state.db.save_playlist(&playlist).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_playlist(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.db.delete_playlist(&id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn advance_active_playlist(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let playlists = state.db.list_playlists().map_err(|e| e.to_string())?;
    let Some(active) = playlists.into_iter().find(|p| p.active) else {
        return Ok(None);
    };
    let current = {
        let guard = state
            .engine
            .inner
            .lock()
            .map_err(|_| "Engine lock poisoned")?;
        guard
            .configs
            .values()
            .next()
            .and_then(|c| c.active_wallpaper_id.clone())
    };
    let hour = chrono::Local::now().hour();
    let Some(next_id) = pick_next_playlist_item(&active, current.as_deref(), hour) else {
        return Ok(None);
    };

    let cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock poisoned")?
        .clone();
    let catalog = curated_open_wallpapers();
    if let Some(wp) = catalog.into_iter().find(|w| w.id == next_id) {
        let cached_path = state
            .db
            .list_cache_entries()
            .ok()
            .and_then(|entries| {
                entries
                    .into_iter()
                    .find(|e| e.wallpaper_id == wp.id && Path::new(&e.file_path).is_file())
                    .map(|e| e.file_path)
            });
        let req = ApplyWallpaperRequest {
            wallpaper_id: wp.id,
            monitor_id: None,
            quality: cfg.default_quality,
            custom_spec: Some(cfg.custom_quality_spec.clone()),
            fit_mode: FitMode::Fill,
            is_live: wp.kind == "live",
            live_renderer: wp.live_renderer,
            shader_preset: wp.shader_preset,
            file_path: cached_path,
            image_url: Some(wp.image_url),
            volume: Some(cfg.volume),
            muted: Some(cfg.muted),
            speed: Some(1.0),
            mouse_interactive: Some(true),
        };
        state
            .engine
            .apply(&app, &state.db, &cfg, req)
            .map_err(|e| e.to_string())?;
    } else if let Some(mut rec) = state
        .db
        .get_imported_wallpaper(&next_id)
        .map_err(|e| e.to_string())?
    {
        crate::library::resolve_imported_metadata(&mut rec, &app_data_root().join("library"));
        if !rec.file_exists {
            return Err(format!(
                "Imported wallpaper file missing for playlist item '{next_id}'"
            ));
        }
        let req = ApplyWallpaperRequest {
            wallpaper_id: rec.id,
            monitor_id: None,
            quality: cfg.default_quality,
            custom_spec: Some(cfg.custom_quality_spec.clone()),
            fit_mode: FitMode::Fill,
            is_live: rec.kind == "live",
            live_renderer: if rec.kind == "live" {
                Some("video".into())
            } else {
                None
            },
            shader_preset: None,
            file_path: Some(rec.file_path),
            image_url: None,
            volume: Some(cfg.volume),
            muted: Some(cfg.muted),
            speed: Some(1.0),
            mouse_interactive: Some(true),
        };
        state
            .engine
            .apply(&app, &state.db, &cfg, req)
            .map_err(|e| e.to_string())?;
    } else if let Some(entry) = state
        .db
        .list_cache_entries()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|e| e.wallpaper_id == next_id && Path::new(&e.file_path).is_file())
    {
        let _ = state.db.touch_cache_entry(&entry.cache_key);
        let is_video = entry.mime_type.starts_with("video/");
        let req = ApplyWallpaperRequest {
            wallpaper_id: next_id.clone(),
            monitor_id: None,
            quality: cfg.default_quality,
            custom_spec: Some(cfg.custom_quality_spec.clone()),
            fit_mode: FitMode::Fill,
            is_live: is_video,
            live_renderer: if is_video { Some("video".into()) } else { None },
            shader_preset: None,
            file_path: Some(entry.file_path),
            image_url: None,
            volume: Some(cfg.volume),
            muted: Some(cfg.muted),
            speed: Some(1.0),
            mouse_interactive: Some(true),
        };
        state
            .engine
            .apply(&app, &state.db, &cfg, req)
            .map_err(|e| e.to_string())?;
    } else {
        return Err(format!(
            "Could not resolve playlist wallpaper '{next_id}' in catalog, library, or cache"
        ));
    }

    Ok(Some(next_id))
}

#[tauri::command]
pub fn list_plugins(state: State<'_, AppState>) -> Vec<InstalledPlugin> {
    let plugins_dir = app_data_root().join("plugins");
    discover_plugins_with_states(
        &plugins_dir,
        &state.db.list_plugin_states().unwrap_or_default(),
    )
}

#[tauri::command]
pub fn get_renderer_capabilities() -> platform::RendererCapabilities {
    platform::probe_renderer_capabilities()
}
#[tauri::command]
pub fn get_wallpaper_customization(
    state: State<'_, AppState>,
    wallpaper_id: String,
) -> Result<Option<WallpaperCustomization>, String> {
    state
        .db
        .get_wallpaper_customization(&wallpaper_id)
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn save_wallpaper_customization(
    app: AppHandle,
    state: State<'_, AppState>,
    custom: WallpaperCustomization,
) -> Result<(), String> {
    state
        .db
        .save_wallpaper_customization(&custom)
        .map_err(|e| e.to_string())?;
    state
        .engine
        .apply_customization_live(&app, &custom.wallpaper_id, &custom);
    Ok(())
}
#[tauri::command]
pub fn reset_wallpaper_customization(
    state: State<'_, AppState>,
    wallpaper_id: String,
) -> Result<(), String> {
    state
        .db
        .delete_wallpaper_customization(&wallpaper_id)
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn list_schedules(state: State<'_, AppState>) -> Result<Vec<AutomationSchedule>, String> {
    state.db.list_schedules().map_err(|e| e.to_string())
}
#[tauri::command]
pub fn save_schedule(
    state: State<'_, AppState>,
    schedule: AutomationSchedule,
) -> Result<(), String> {
    state.db.save_schedule(&schedule).map_err(|e| e.to_string())
}
#[tauri::command]
pub fn delete_schedule(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.db.delete_schedule(&id).map_err(|e| e.to_string())
}
#[tauri::command]
pub fn set_plugin_enabled(
    state: State<'_, AppState>,
    plugin_id: String,
    enabled: bool,
) -> Result<(), String> {
    let old = state
        .db
        .get_plugin_state(&plugin_id)
        .map_err(|e| e.to_string())?;
    state
        .db
        .save_plugin_state(&PluginState {
            plugin_id,
            enabled,
            settings_json: old.map(|s| s.settings_json).unwrap_or_else(|| "{}".into()),
            updated_at: 0,
        })
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn save_plugin_settings(
    state: State<'_, AppState>,
    plugin_id: String,
    settings_json: String,
) -> Result<(), String> {
    let old = state
        .db
        .get_plugin_state(&plugin_id)
        .map_err(|e| e.to_string())?;
    state
        .db
        .save_plugin_state(&PluginState {
            plugin_id,
            enabled: old.map(|s| s.enabled).unwrap_or(true),
            settings_json,
            updated_at: 0,
        })
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn install_plugin(source_dir: String) -> Result<InstalledPlugin, String> {
    crate::plugins::install_plugin_from_dir(
        Path::new(&source_dir),
        &app_data_root().join("plugins"),
    )
    .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn remove_plugin(plugin_id: String) -> Result<(), String> {
    crate::plugins::remove_plugin(&plugin_id, &app_data_root().join("plugins"))
        .map_err(|e| e.to_string())
}

use chrono::Timelike;

#[cfg(test)]
mod cache_clear_tests {
    use super::*;
    use crate::db::ImportedWallpaperRecord;

    #[test]
    fn cache_clear_preserves_imported_files_and_rows() {
        let db = Database::open_in_memory().unwrap();
        let root = std::env::temp_dir().join(format!("vistara-clear-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let imported_path = root.join("imported.png");
        let download_path = root.join("download.png");
        std::fs::write(&imported_path, b"imported").unwrap();
        std::fs::write(&download_path, b"download").unwrap();
        db.insert_imported_wallpaper(&ImportedWallpaperRecord {
            id: "imported-id".into(),
            title: "Imported".into(),
            kind: "static".into(),
            file_path: imported_path.to_string_lossy().into_owned(),
            mime_type: "image/png".into(),
            width: 1,
            height: 1,
            size_bytes: 8,
            sha256: "x".into(),
            created_at: 1,
            thumbnail_path: None,
            file_exists: true,
        })
        .unwrap();
        for (key, wallpaper_id, path) in [
            ("imported-key", "imported-id", &imported_path),
            ("download-key", "download-id", &download_path),
        ] {
            db.upsert_cache_entry(&CacheEntryRecord {
                cache_key: key.into(),
                wallpaper_id: wallpaper_id.into(),
                quality: "original".into(),
                custom_spec: None,
                file_path: path.to_string_lossy().into_owned(),
                mime_type: "image/png".into(),
                size_bytes: 8,
                sha256: "x".into(),
                cached_at: 1,
                last_accessed_at: 1,
            })
            .unwrap();
        }
        assert_eq!(
            clear_cache_entries(&db, db.list_cache_entries().unwrap(), &[]).unwrap(),
            1
        );
        assert!(imported_path.exists());
        assert!(!download_path.exists());
        assert_eq!(db.list_imported_wallpapers().unwrap().len(), 1);
        let cache = db.list_cache_entries().unwrap();
        assert_eq!(cache.len(), 1);
        assert_eq!(cache[0].wallpaper_id, "imported-id");
        let _ = std::fs::remove_dir_all(root);
    }
}
