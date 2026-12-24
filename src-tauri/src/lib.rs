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

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use commands::AppState;
use config::app_data_root;
use db::Database;
use downloads::DownloadManager;
use engine::WallpaperEngine;

struct SystemEventsState(Mutex<Option<platform::SystemEventListenerHandle>>);

#[cfg(windows)]
#[allow(dead_code)]
struct SingleInstanceState(Option<single_instance::SingleInstance>);

struct AppLifecycleState {
    explicit_quit: AtomicBool,
    main_window_lock: Mutex<()>,
}

fn ensure_main_window(app: &AppHandle) -> Result<(), String> {
    let lifecycle = app.state::<AppLifecycleState>();
    let _guard = lifecycle
        .main_window_lock
        .lock()
        .map_err(|_| "Main window lock poisoned".to_string())?;
    if let Some(window) = app.get_webview_window("main") {
        window.unminimize().map_err(|e| e.to_string())?;
        window.show().map_err(|e| e.to_string())?;
        window.set_focus().map_err(|e| e.to_string())?;
    } else {
        WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
            .title("Vistara")
            .inner_size(1440.0, 900.0)
            .min_inner_size(1080.0, 700.0)
            .resizable(true)
            .center()
            .build()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn shutdown_system_events(app: &AppHandle) {
    if let Some(events) = app.try_state::<SystemEventsState>() {
        if let Ok(mut slot) = events.0.lock() {
            if let Some(handle) = slot.as_mut() {
                handle.shutdown();
            }
        }
    }
}

fn teardown_app(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        state.engine.teardown_all_live_hosts(app);
    }
    shutdown_system_events(app);
}

#[cfg(windows)]
mod single_instance {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
    use windows_sys::Win32::System::Threading::{
        CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE,
        INFINITE,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};

    const MUTEX_NAME: &str = "Local\\VistaraSingleInstanceMutexV1";
    const EVENT_NAME: &str = "Local\\VistaraActivateWindowEventV1";

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    pub struct SingleInstance {
        mutex: HANDLE,
        event: HANDLE,
    }

    unsafe impl Send for SingleInstance {}
    unsafe impl Sync for SingleInstance {}

    impl SingleInstance {
        pub fn acquire() -> Option<Self> {
            unsafe {
                let mname = wide(MUTEX_NAME);
                let ename = wide(EVENT_NAME);
                let mutex = CreateMutexW(std::ptr::null(), 0, mname.as_ptr());
                if mutex.is_null() {
                    return None;
                }
                if GetLastError() == ERROR_ALREADY_EXISTS {
                    CloseHandle(mutex);
                    AllowSetForegroundWindow(ASFW_ANY);
                    let mut ev = std::ptr::null_mut();
                    for _ in 0..10 {
                        ev = OpenEventW(EVENT_MODIFY_STATE, 0, ename.as_ptr());
                        if !ev.is_null() {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(20));
                    }
                    if !ev.is_null() {
                        SetEvent(ev);
                        CloseHandle(ev);
                    }
                    return None;
                }
                let event = CreateEventW(std::ptr::null(), 0, 0, ename.as_ptr());
                if event.is_null() {
                    CloseHandle(mutex);
                    return None;
                }
                Some(Self { mutex, event })
            }
        }

        pub fn spawn_wake_listener<F: Fn() + Send + 'static>(&self, on_wake: F) {
            let ev_raw = self.event as usize;
            std::thread::Builder::new()
                .name("vistara-single-instance".into())
                .spawn(move || unsafe {
                    let ev = ev_raw as HANDLE;
                    loop {
                        let rc = WaitForSingleObject(ev, INFINITE);
                        if rc == 0 {
                            on_wake();
                        } else {
                            break;
                        }
                    }
                })
                .ok();
        }
    }

    impl Drop for SingleInstance {
        fn drop(&mut self) {
            unsafe {
                if !self.event.is_null() {
                    CloseHandle(self.event);
                }
                if !self.mutex.is_null() {
                    CloseHandle(self.mutex);
                }
            }
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    platform::enable_dpi_awareness();
    let root = app_data_root();
    logging::init_logging(&root.join("logs"));
    tracing::info!("Starting Vistara v{}", env!("CARGO_PKG_VERSION"));
    // BUG-28: Single-instance enforcement on Windows.
    #[cfg(windows)]
    let single_instance = match single_instance::SingleInstance::acquire() {
        Some(guard) => Some(guard),
        None => {
            tracing::info!("Another Vistara instance is already running; signaled it to focus.");
            return;
        }
    };
    let start_minimized = std::env::args().any(|arg| arg == "--minimized");

    let cache_dir = root.join("cache");
    let _ = std::fs::create_dir_all(&cache_dir);

    // BUG-27: Never silently fall back to an in-memory SQLite database.
    // On failure, back up the corrupt database file and recover cleanly on disk.
    let db_path = root.join("vistara.db");
    let db = match open_database_with_recovery(&db_path) {
        Ok(db) => Arc::new(db),
        Err(err) => panic!("failed to recover Vistara SQLite database on disk: {err}"),
    };
    let _ = db.mark_interrupted_downloads();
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
        .manage(AppLifecycleState {
            explicit_quit: AtomicBool::new(false),
            main_window_lock: Mutex::new(()),
        })
        .setup(move |app| {
            #[cfg(windows)]
            if let Some(ref si) = single_instance {
                let wake_app = app.handle().clone();
                si.spawn_wake_listener(move || {
                    let app_inner = wake_app.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = ensure_main_window(&app_inner);
                    });
                });
            }
            #[cfg(windows)]
            app.manage(SingleInstanceState(single_instance));
            if !start_minimized {
                ensure_main_window(app.handle()).map_err(std::io::Error::other)?;
            }
            {
                let st = app.state::<AppState>();
                st.engine.inner.lock().unwrap().refresh_monitors(&st.db);
            }
            let (mut event_rx, event_handle) = platform::spawn_system_event_listener()?;
            app.manage(SystemEventsState(Mutex::new(Some(event_handle))));
            let startup_app = app.handle().clone();
            let startup_state = app.state::<AppState>();
            let startup_engine = Arc::clone(&startup_state.engine);
            let startup_db = Arc::clone(&startup_state.db);
            let startup_cfg = startup_state.config.lock().map(|c| c.clone()).unwrap_or_else(|_| config::AppConfig::default_with_dirs(&std::env::temp_dir()));
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(400)).await;
                startup_engine.restore_saved_wallpapers(&startup_app, &startup_db, &startup_cfg);
            });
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

            if let Some(icon) = app.default_window_icon().cloned().or_else(|| {
                image::load_from_memory(include_bytes!("../icons/32x32.png"))
                    .ok()
                    .map(|icon| {
                        let icon = icon.to_rgba8();
                        let (width, height) = icon.dimensions();
                        tauri::image::Image::new_owned(icon.into_raw(), width, height)
                    })
            }) {
                let _ = TrayIconBuilder::new()
                    .icon(icon)
                    .menu(&menu)
                    .tooltip("Vistara — Open-Source Wallpaper Engine")
                    .on_tray_icon_event(|tray, event| {
                        if let TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = event
                        {
                            let app_clone = tray.app_handle().clone();
                            tauri::async_runtime::spawn(async move {
                                if ensure_main_window(&app_clone).is_ok() {
                                    if let Some(st) = app_clone.try_state::<AppState>() {
                                        let metrics =
                                            st.engine.inner.lock().map(|mut guard| guard.sample_metrics());
                                        if let Ok(metrics) = metrics {
                                            let _ = app_clone.emit("system://metrics", &metrics);
                                        }
                                    }
                                }
                            });
                        }
                    })
                    .on_menu_event(|app, event| match event.id.as_ref() {
                        "show" => {
                            let app_clone = app.clone();
                            tauri::async_runtime::spawn(async move {
                                if ensure_main_window(&app_clone).is_ok() {
                                    if let Some(st) = app_clone.try_state::<AppState>() {
                                        let metrics = st.engine.inner.lock().map(|mut guard| guard.sample_metrics());
                                        if let Ok(metrics) = metrics {
                                            let _ = app_clone.emit("system://metrics", &metrics);
                                        }
                                    }
                                }
                            });
                        }
                        "toggle_pause" => {
                            let st = app.state::<AppState>();
                            // BUG-10: Tray Resume clears manual pause while preserving
                            // fullscreen, battery, lock, and sleep protections.
                            let effective = {
                                let mut guard = st.engine.inner.lock().expect("engine mutex");
                                guard.manual_paused = !guard.manual_paused;
                                engine::effective_pause(
                                    guard.manual_paused,
                                    guard.auto_pause_reason.as_deref(),
                                    false,
                                )
                            };
                            st.engine.broadcast_pause(app, effective);
                            let _ = app.emit("engine://pause-changed", effective);
                        }
                        "quit" => {
                            app.state::<AppLifecycleState>().explicit_quit.store(true, Ordering::SeqCst);
                            teardown_app(app);
                            app.exit(0);
                        }
                        _ => {}
                    })
                    .build(app);
            }

            // Background watchdog: auto-pause on fullscreen/battery & emit live telemetry
            let app_handle = app.handle().clone();
            let event_app = app_handle.clone();
            let maintenance_requested = Arc::new(AtomicBool::new(false));
            let event_maintenance_requested = Arc::clone(&maintenance_requested);
            tauri::async_runtime::spawn(async move {
                while let Some(event) = event_rx.recv().await {
                    if matches!(event, platform::SystemEvent::PowerStatusChanged | platform::SystemEvent::PowerResumed) {
                        event_maintenance_requested.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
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
                        // BUG-11: Bounded backoff retry for WorkerW/monitor recovery.
                        for delay in workerw_recovery_delays() {
                            if !delay.is_zero() {
                                tokio::time::sleep(delay).await;
                            }
                            if st.engine.reconcile_monitors_and_workerw(&event_app, &st.db) {
                                break;
                            }
                        }
                    }
                }
            });
            let ticker_maintenance_requested = Arc::clone(&maintenance_requested);
            tauri::async_runtime::spawn(async move {
                let mut ticker = tokio::time::interval(std::time::Duration::from_secs(3));
                let mut last_rotation: Option<std::time::Instant> = None;
                let mut tick_count = 0u8;
                loop {
                    ticker.tick().await;
                    tick_count = tick_count.wrapping_add(1);
                    let st = app_handle.state::<AppState>();
                    let cfg = match st.config.lock() {
                        Ok(c) => c.clone(),
                        Err(_) => continue,
                    };

                    if tick_count >= 10 || ticker_maintenance_requested.swap(false, std::sync::atomic::Ordering::Relaxed) {
                    tick_count = 0;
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
                                    && playlists::schedule_matches_hour(
                                        s.start_hour,
                                        s.end_hour,
                                        hour,
                                    )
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
                            ).await;
                        }
                    }
                    let _ = st.engine.reconcile_monitors_and_workerw(&app_handle, &st.db);
                    }

                    if st.engine.has_active_live_hosts() {
                    let (prev_auto, next_auto, manual_paused) = {
                        let mut guard = match st.engine.inner.lock() {
                            Ok(g) => g,
                            Err(_) => continue,
                        };
                        let prev = guard.auto_pause_reason.clone();
                        let next = engine::resolve_auto_pause_reason(
                            guard.session_locked || platform::is_session_locked(),
                            guard.power_suspended,
                            cfg.pause_on_fullscreen,
                            platform::is_fullscreen_or_game_active(),
                            cfg.pause_on_battery,
                            platform::is_battery_saver_active(),
                        );
                        guard.auto_pause_reason = next.clone();
                        (prev, next, guard.manual_paused)
                    };

                    if prev_auto != next_auto && !manual_paused {
                        st.engine.broadcast_pause(&app_handle, next_auto.is_some());
                    }
                    }

                    let main_visible = app_handle.get_webview_window("main")
                        .and_then(|w| w.is_visible().ok()).unwrap_or(false);
                    if engine::should_sample_metrics(main_visible, st.engine.has_live_telemetry_consumer()) {
                        if let Ok(mut guard) = st.engine.inner.lock() {
                            let metrics = guard.sample_metrics();
                            let _ = app_handle.emit("system://metrics", &metrics);
                        }
                    }
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                match event {
                    WindowEvent::CloseRequested { api, .. } => {
                        let app = window.app_handle();
                        let minimize = app
                            .state::<AppState>()
                            .config
                            .lock()
                            .map(|c| c.minimize_to_tray)
                            .unwrap_or(false);
                        if minimize {
                            api.prevent_close();
                            let window = window.clone();
                            tauri::async_runtime::spawn(async move {
                                let _ = window.destroy();
                            });
                        } else {
                            app.state::<AppLifecycleState>().explicit_quit.store(true, Ordering::SeqCst);
                            teardown_app(app);
                        }
                    }
                    WindowEvent::Resized(_) if window.is_minimized().unwrap_or(false) => {
                        let app = window.app_handle();
                        let minimize = app
                            .state::<AppState>()
                            .config
                            .lock()
                            .map(|c| c.minimize_to_tray)
                            .unwrap_or(false);
                        if minimize {
                            let window = window.clone();
                            tauri::async_runtime::spawn(async move {
                                let _ = window.destroy();
                            });
                        }
                    }
                    _ => {}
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
            commands::remove_wallpaper,
            commands::report_live_host_diagnostics,
            commands::get_runtime_diagnostics,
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
        .build(tauri::generate_context!())
        .expect("error while building Vistara application")
        .run(|app, event| {
            match event {
                tauri::RunEvent::ExitRequested { code, api, .. } => {
                    if code.is_none()
                        && !app
                            .state::<AppLifecycleState>()
                            .explicit_quit
                            .load(Ordering::SeqCst)
                    {
                        api.prevent_exit();
                    } else {
                        teardown_app(app);
                    }
                }
                tauri::RunEvent::Exit => teardown_app(app),
                _ => {}
            }
        });
}

fn open_database_with_recovery(db_path: &std::path::Path) -> crate::error::VistaraResult<Database> {
    match Database::open(db_path) {
        Ok(db) => Ok(db),
        Err(err) => {
            let root = db_path
                .parent()
                .unwrap_or_else(|| std::path::Path::new("."));
            let ts = chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default();
            let backup_path = root.join(format!("vistara.db.corrupt-{ts}.bak"));
            if db_path.exists() {
                std::fs::copy(db_path, &backup_path)?;
                std::fs::remove_file(db_path)?;
            }
            tracing::error!(error = %err, backup = %backup_path.display(), "Failed to open SQLite database; backed up original file and attempting recovery");
            Database::open(db_path)
        }
    }
}

fn workerw_recovery_delays() -> [std::time::Duration; 4] {
    [0, 300, 1000, 2000].map(std::time::Duration::from_millis)
}

#[cfg(test)]
mod lifecycle_tests {
    use super::{open_database_with_recovery, workerw_recovery_delays, AppLifecycleState};
    use crate::db::Database;
    use std::sync::atomic::Ordering;

    #[test]
    fn explicit_quit_tracks_intent_to_exit() {
        let state = AppLifecycleState {
            explicit_quit: std::sync::atomic::AtomicBool::new(false),
            main_window_lock: std::sync::Mutex::new(()),
        };
        assert!(!state.explicit_quit.load(Ordering::SeqCst));
        state.explicit_quit.store(true, Ordering::SeqCst);
        assert!(state.explicit_quit.load(Ordering::SeqCst));
    }

    #[test]
    fn workerw_recovery_backoff_is_bounded() {
        assert_eq!(
            workerw_recovery_delays().map(|d| d.as_millis()),
            [0, 300, 1000, 2000]
        );
    }

    #[test]
    fn corrupt_database_is_backed_up_and_reopened_on_disk() {
        let root = std::env::temp_dir().join(format!(
            "vistara-db-recovery-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("vistara.db");
        let original = b"not a sqlite database";
        std::fs::write(&path, original).unwrap();
        let db = open_database_with_recovery(&path).unwrap();
        drop(db);
        let backup = std::fs::read_dir(&root)
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .find(|p| {
                p.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("vistara.db.corrupt-")
                    && p.extension().is_some_and(|e| e == "bak")
            })
            .unwrap();
        assert_eq!(std::fs::read(backup).unwrap(), original);
        assert!(path.is_file());
        let reopened = Database::open(&path).unwrap();
        assert!(reopened.list_monitor_configs().unwrap().is_empty());
        drop(reopened);
        std::fs::remove_dir_all(root).unwrap();
    }
}
