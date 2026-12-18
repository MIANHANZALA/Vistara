pub mod catalog;
mod commands;
pub mod config;
pub mod db;
pub mod downloads;
pub mod engine;
pub mod error;
pub mod library;
pub mod logging;
pub mod platform;
pub mod playlists;
pub mod plugins;

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{Emitter, Manager, WindowEvent};

use commands::AppState;
use config::app_data_root;
use db::Database;
use downloads::DownloadManager;
use engine::WallpaperEngine;

struct SystemEventsState(Mutex<Option<platform::SystemEventListenerHandle>>);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let root = app_data_root();
    logging::init_logging(&root.join("logs"));
    tracing::info!("Starting Vistara v1.0.0");
    let start_minimized = std::env::args().any(|arg| arg == "--minimized");

    let cache_dir = root.join("cache");
    let _ = std::fs::create_dir_all(&cache_dir);

    let db = Arc::new(
        Database::open(&root.join("vistara.db"))
            .unwrap_or_else(|_| Database::open_in_memory().expect("in-memory sqlite failed")),
    );
    let config = db
        .load_settings(&cache_dir)
        .unwrap_or_else(|_| config::AppConfig::default_with_dirs(&cache_dir));
    let gpu_registry_applied =
        cfg!(windows) && platform::apply_windows_gpu_preference(&config.gpu_preference).is_ok();

    let downloads = Arc::new(DownloadManager::new(config.concurrent_downloads as usize));
    let engine = Arc::new(WallpaperEngine::new(&db));

    let state = AppState {
        db: Arc::clone(&db),
        config: Mutex::new(config),
        downloads,
        engine: Arc::clone(&engine),
        gpu_registry_applied: AtomicBool::new(gpu_registry_applied),
    };

    tauri::Builder::default()
        .manage(state)
        .setup(move |app| {
            let (mut event_rx, event_handle) = platform::spawn_system_event_listener()?;
            app.manage(SystemEventsState(Mutex::new(Some(event_handle))));
            if start_minimized {
                if let Some(main) = app.get_webview_window("main") {
                    let _ = main.hide();
                }
            }
            let show_item = MenuItem::with_id(app, "show", "Open Vistara", true, None::<&str>)?;
            let pause_item = MenuItem::with_id(
                app,
                "toggle_pause",
                "Pause / Resume Live",
                true,
                None::<&str>,
            )?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit Vistara", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &pause_item, &quit_item])?;

            if let Some(icon) = app.default_window_icon().cloned() {
                let _ = TrayIconBuilder::new()
                    .icon(icon)
                    .menu(&menu)
                    .tooltip("Vistara — Open-Source Wallpaper Engine")
                    .on_menu_event(|app, event| match event.id.as_ref() {
                        "show" => {
                            if let Some(win) = app.get_webview_window("main") {
                                let _ = win.show();
                                let _ = win.set_focus();
                            }
                        }
                        "toggle_pause" => {
                            let st = app.state::<AppState>();
                            let next = {
                                let mut guard = st.engine.inner.lock().expect("engine mutex");
                                guard.manual_paused = !guard.manual_paused;
                                guard.manual_paused
                            };
                            st.engine.broadcast_pause(app, next);
                            let _ = app.emit("engine://pause-changed", next);
                        }
                        "quit" => {
                            let st = app.state::<AppState>();
                            st.engine.teardown_all_live_hosts(app);
                            if let Some(events) = app.try_state::<SystemEventsState>() { if let Ok(mut slot) = events.0.lock() { if let Some(handle) = slot.as_mut() { handle.shutdown(); } } }
                            app.exit(0);
                        }
                        _ => {}
                    })
                    .build(app);
            }

            // Background watchdog: auto-pause on fullscreen/battery & emit live telemetry
            let app_handle = app.handle().clone();
            let event_app = app_handle.clone();
            tauri::async_runtime::spawn(async move {
                while let Some(event) = event_rx.recv().await {
                    let st = event_app.state::<AppState>();
                    let cfg = st.config.lock().map(|c| c.clone()).unwrap_or_else(|_| config::AppConfig::default_with_dirs(&std::env::temp_dir()));
                    let action = st.engine.apply_system_event(event, &cfg);
                    if action.pause_changed {
                        st.engine.broadcast_pause(&event_app, action.paused);
                        let _ = event_app.emit("engine://pause-changed", action.paused);
                    }
                    if action.reconcile {
                        let mut deadline = tokio::time::Instant::now() + std::time::Duration::from_millis(300);
                        loop {
                            tokio::select! {
                                _ = tokio::time::sleep_until(deadline) => break,
                                next = event_rx.recv() => {
                                    let Some(next) = next else { break; };
                                    let st = event_app.state::<AppState>();
                                    let cfg = st.config.lock().map(|c| c.clone()).unwrap_or_else(|_| config::AppConfig::default_with_dirs(&std::env::temp_dir()));
                                    let next_action = st.engine.apply_system_event(next, &cfg);
                                    if next_action.pause_changed {
                                        st.engine.broadcast_pause(&event_app, next_action.paused);
                                        let _ = event_app.emit("engine://pause-changed", next_action.paused);
                                    }
                                    if next_action.reconcile { deadline = tokio::time::Instant::now() + std::time::Duration::from_millis(300); }
                                }
                            }
                        }
                        let st = event_app.state::<AppState>();
                        if !st.engine.reconcile_monitors_and_workerw(&event_app, &st.db) {
                            tokio::time::sleep(std::time::Duration::from_millis(1000)).await;
                            let st = event_app.state::<AppState>();
                            let _ = st.engine.reconcile_monitors_and_workerw(&event_app, &st.db);
                        }
                    }
                }
            });
            tauri::async_runtime::spawn(async move {
                let mut ticker = tokio::time::interval(std::time::Duration::from_secs(3));
                let mut last_rotation: Option<std::time::Instant> = None;
                loop {
                    ticker.tick().await;
                    let st = app_handle.state::<AppState>();
                    let cfg = match st.config.lock() {
                        Ok(c) => c.clone(),
                        Err(_) => continue,
                    };

                    if !cfg.schedule_suspended {
                        use chrono::{Datelike, Timelike};
                        let now = chrono::Local::now();
                        let hour = now.hour();
                        let day_bit = 1u32 << now.weekday().num_days_from_sunday();
                        if let Ok(schedules) = st.db.list_schedules() {
                            if let Some(schedule) = schedules.into_iter().find(|s| {
                                s.enabled
                                    && s.days_mask & day_bit != 0
                                    && match s.power_trigger.as_str() {
                                        "on_battery" => platform::is_on_battery(),
                                        "ac" => !platform::is_on_battery(),
                                        _ => true,
                                    }
                                    && if s.start_hour <= s.end_hour {
                                        hour >= s.start_hour && hour < s.end_hour
                                    } else {
                                        hour >= s.start_hour || hour < s.end_hour
                                    }
                            }) {
                                if let Ok(mut playlists) = st.db.list_playlists() {
                                    for p in &mut playlists {
                                        let active = p.id == schedule.playlist_id;
                                        if p.active != active {
                                            p.active = active;
                                            let _ = st.db.save_playlist(p);
                                        }
                                    }
                                }
                            }
                        }
                        let paused = st
                            .engine
                            .inner
                            .lock()
                            .map(|g| {
                                g.manual_paused
                                    || g.auto_pause_reason.is_some()
                                    || g.configs.values().any(|c| c.paused)
                            })
                            .unwrap_or(true);
                        let active = st
                            .db
                            .list_playlists()
                            .ok()
                            .and_then(|ps| ps.into_iter().find(|p| p.active));
                        if !paused
                            && active
                                .as_ref()
                                .map(|p| {
                                    last_rotation
                                        .map(|t| {
                                            t.elapsed().as_secs()
                                                >= u64::from(p.rotation_minutes.max(1)) * 60
                                        })
                                        .unwrap_or(true)
                                })
                                .unwrap_or(false)
                        {
                            last_rotation = Some(std::time::Instant::now());
                            let _ = commands::advance_active_playlist(
                                app_handle.clone(),
                                app_handle.state::<AppState>(),
                            );
                        }
                    }

                    let (metrics, prev_auto, next_auto, manual_paused) = {
                        let mut guard = match st.engine.inner.lock() {
                            Ok(g) => g,
                            Err(_) => continue,
                        };
                        let m = guard.sample_metrics();
                        let prev = guard.auto_pause_reason.clone();
                        let next = engine::resolve_auto_pause_reason(
                            guard.session_locked || platform::is_session_locked(),
                            guard.power_suspended,
                            cfg.pause_on_fullscreen,
                            m.fullscreen_detected,
                            cfg.pause_on_battery,
                            m.battery_saver_detected,
                        );
                        guard.auto_pause_reason = next.clone();
                        (m, prev, next, guard.manual_paused)
                    };

                    if prev_auto != next_auto && !manual_paused {
                        st.engine.broadcast_pause(&app_handle, next_auto.is_some());
                    }

                    let _ = st.engine.reconcile_monitors_and_workerw(&app_handle, &st.db);

                    let _ = app_handle.emit("system://metrics", &metrics);
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    let app = window.app_handle();
                    let minimize = app
                        .state::<AppState>()
                        .config
                        .lock()
                        .map(|c| c.minimize_to_tray)
                        .unwrap_or(false);
                    if minimize {
                        api.prevent_close();
                        let _ = window.hide();
                    } else {
                        app.state::<AppState>().engine.teardown_all_live_hosts(app);
                        if let Some(events) = app.try_state::<SystemEventsState>() { if let Ok(mut slot) = events.0.lock() { if let Some(handle) = slot.as_mut() { handle.shutdown(); } } }
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::pick_local_wallpaper_file,
            commands::import_local_wallpaper,
            commands::list_imported_wallpapers,
            commands::remove_imported_wallpaper,
            commands::get_effective_engine_config,
            commands::get_live_host_payload,
            commands::catalog_search,
            commands::get_engine_status,
            commands::list_monitors,
            commands::refresh_monitors,
            commands::apply_wallpaper,
            commands::set_playback_state,
            commands::set_monitor_config,
            commands::get_system_metrics,
            commands::start_download,
            commands::pause_download,
            commands::resume_download,
            commands::cancel_download,
            commands::list_downloads,
            commands::list_cache,
            commands::delete_cache_item,
            commands::clear_unused_cache,
            commands::clear_all_cache,
            commands::verify_cache_integrity,
            commands::get_favorites,
            commands::toggle_favorite,
            commands::get_recent,
            commands::get_settings,
            commands::save_settings,
            commands::backup_database,
            commands::list_playlists,
            commands::save_playlist,
            commands::delete_playlist,
            commands::advance_active_playlist,
            commands::list_plugins,
            commands::get_renderer_capabilities,
            commands::get_wallpaper_customization,
            commands::save_wallpaper_customization,
            commands::reset_wallpaper_customization,
            commands::list_schedules,
            commands::save_schedule,
            commands::delete_schedule,
            commands::set_plugin_enabled,
            commands::save_plugin_settings,
            commands::install_plugin,
            commands::remove_plugin,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Vistara application");
}
