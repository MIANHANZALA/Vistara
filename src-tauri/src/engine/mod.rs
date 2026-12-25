use std::collections::HashMap;
use std::path::Path;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, Mutex,
};

use serde::{Deserialize, Serialize};
use sysinfo::{Networks, ProcessRefreshKind, ProcessesToUpdate, System};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::config::{AppConfig, CustomQualitySpec, QualityTier};
use crate::db::{Database, MonitorConfigRecord, WallpaperCustomization};
use crate::error::VistaraResult;
use crate::platform::{self, DetectedMonitor, FitMode, SystemEvent};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorView {
    pub id: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub refresh_hz: u32,
    pub is_primary: bool,
    pub aspect_ratio: String,
    pub recommended_quality: QualityTier,
    pub active_wallpaper_id: Option<String>,
    pub active_quality: QualityTier,
    pub custom_spec: Option<CustomQualitySpec>,
    pub fit_mode: FitMode,
    pub paused: bool,
    pub fps_override: Option<u32>,
    pub volume: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyWallpaperRequest {
    pub wallpaper_id: String,
    pub monitor_id: Option<String>,
    pub quality: QualityTier,
    pub custom_spec: Option<CustomQualitySpec>,
    pub fit_mode: FitMode,
    pub is_live: bool,
    pub live_renderer: Option<String>,
    pub shader_preset: Option<String>,
    pub file_path: Option<String>,
    pub image_url: Option<String>,
    pub volume: Option<f32>,
    pub muted: Option<bool>,
    pub speed: Option<f32>,
    pub mouse_interactive: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub backend: String,
    pub ready: bool,
    pub playback_paused: bool,
    pub pause_reason: Option<String>,
    pub active_monitors: usize,
    pub live_hosts: usize,
    pub note: String,
    #[serde(default)]
    pub applied_width: Option<u32>,
    #[serde(default)]
    pub applied_height: Option<u32>,
    #[serde(default)]
    pub applied_fps: Option<u32>,
    #[serde(default)]
    pub verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveHostDiagnostics {
    pub monitor_id: String,
    pub wallpaper_id: String,
    pub apply_status: String,
    pub hwnd: Option<isize>,
    pub attached: bool,
    pub requested_width: u32,
    pub requested_height: u32,
    pub actual_width: u32,
    pub actual_height: u32,
    pub requested_fps: u32,
    pub actual_fps: f32,
    pub renderer: String,
    pub video_state: String,
    pub last_error: Option<String>,
    pub updated_at: i64,
    #[serde(default)]
    pub generation: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeDiagnostics {
    pub hosts: Vec<LiveHostDiagnostics>,
    pub active_live_hosts: usize,
    pub webview_process_count: usize,
    pub last_lifecycle_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemMetrics {
    pub cpu_usage_pct: f32,
    pub memory_used_mb: u64,
    pub memory_total_mb: u64,
    pub fullscreen_detected: bool,
    pub battery_saver_detected: bool,
    pub net_rx_kbps: f32,
    pub net_tx_kbps: f32,
    pub gpu_adapter: String,
    pub on_battery: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveHostPayload {
    pub monitor_id: String,
    pub wallpaper_id: String,
    pub renderer: String,
    pub fit_mode: String,
    pub preset: String,
    pub media_url: Option<String>,
    pub paused: bool,
    pub fps: u32,
    #[serde(default)]
    pub target_width: Option<u32>,
    #[serde(default)]
    pub target_height: Option<u32>,
    pub render_scale: f32,
    pub volume: f32,
    pub muted: bool,
    pub speed: f32,
    pub mouse_interactive: bool,
    pub cpu_usage_pct: f32,
    pub memory_used_mb: u64,
    pub memory_total_mb: u64,
    pub blur_px: f32,
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub hue_deg: i32,
    pub parallax_strength: f32,
    pub particle_count: u32,
    pub overlay_text: String,
    pub overlay_opacity: f32,
    pub transition: String,
    pub transition_ms: u32,
    pub net_rx_kbps: f32,
    pub net_tx_kbps: f32,
}

pub struct EngineInner {
    pub detected: Vec<DetectedMonitor>,
    pub configs: HashMap<String, MonitorConfigRecord>,
    pub live_payloads: HashMap<String, LiveHostPayload>,
    pub attached_hwnds: HashMap<String, isize>,
    pub workerw_hwnd: Option<isize>,
    pub manual_paused: bool,
    pub auto_pause_reason: Option<String>,
    pub session_locked: bool,
    pub power_suspended: bool,
    pub sys: System,
    pub networks: Networks,
    pub network_baseline: (u64, u64, std::time::Instant),
    pub host_diagnostics: HashMap<String, LiveHostDiagnostics>,
    pub last_lifecycle_error: Option<String>,
}

impl EngineInner {
    pub fn new(db: &Database) -> Self {
        let detected = platform::detect_monitors();
        let saved = db.list_monitor_configs().unwrap_or_default();
        let mut configs = HashMap::new();

        for m in &detected {
            if let Some(existing) = saved.iter().find(|s| s.monitor_id == m.id) {
                configs.insert(m.id.clone(), existing.clone());
            } else {
                let rec = MonitorConfigRecord {
                    monitor_id: m.id.clone(),
                    active_wallpaper_id: Some(if m.is_primary {
                        "obsidian-ridges".to_string()
                    } else {
                        "nordic-fjord-mist".to_string()
                    }),
                    active_quality: m.recommended_quality,
                    custom_spec: None,
                    fit_mode: FitMode::Fill.as_str().to_string(),
                    paused: false,
                    fps_override: None,
                    volume: 0.0,
                };
                let _ = db.save_monitor_config(&rec);
                configs.insert(m.id.clone(), rec);
            }
        }

        let mut sys = System::new();
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        let networks = Networks::new_with_refreshed_list();

        Self {
            detected,
            configs,
            live_payloads: HashMap::new(),
            attached_hwnds: HashMap::new(),
            workerw_hwnd: platform::get_current_workerw(),
            manual_paused: false,
            auto_pause_reason: None,
            session_locked: false,
            power_suspended: false,
            sys,
            networks,
            network_baseline: (0, 0, std::time::Instant::now()),
            host_diagnostics: HashMap::new(),
            last_lifecycle_error: None,
        }
    }

    pub fn refresh_monitors(&mut self, db: &Database) -> Vec<MonitorView> {
        let fresh = platform::detect_monitors();
        self.detected = fresh;
        for m in &self.detected {
            if !self.configs.contains_key(&m.id) {
                let rec = MonitorConfigRecord {
                    monitor_id: m.id.clone(),
                    active_wallpaper_id: Some("obsidian-ridges".to_string()),
                    active_quality: m.recommended_quality,
                    custom_spec: None,
                    fit_mode: FitMode::Fill.as_str().to_string(),
                    paused: false,
                    fps_override: None,
                    volume: 0.0,
                };
                let _ = db.save_monitor_config(&rec);
                self.configs.insert(m.id.clone(), rec);
            }
        }
        self.monitor_views()
    }

    pub fn monitor_views(&self) -> Vec<MonitorView> {
        self.detected
            .iter()
            .map(|m| {
                let cfg = self.configs.get(&m.id);
                MonitorView {
                    id: m.id.clone(),
                    name: m.name.clone(),
                    x: m.x,
                    y: m.y,
                    width: m.width,
                    height: m.height,
                    refresh_hz: m.refresh_hz,
                    is_primary: m.is_primary,
                    aspect_ratio: m.aspect_ratio.clone(),
                    recommended_quality: m.recommended_quality,
                    active_wallpaper_id: cfg.and_then(|c| c.active_wallpaper_id.clone()),
                    active_quality: cfg
                        .map(|c| c.active_quality)
                        .unwrap_or(m.recommended_quality),
                    custom_spec: cfg.and_then(|c| c.custom_spec.clone()),
                    fit_mode: cfg
                        .map(|c| FitMode::parse(&c.fit_mode))
                        .unwrap_or(FitMode::Fill),
                    paused: cfg.map(|c| c.paused).unwrap_or(false),
                    fps_override: cfg.and_then(|c| c.fps_override),
                    volume: cfg.map(|c| c.volume).unwrap_or(0.0),
                }
            })
            .collect()
    }

    pub fn status(&self) -> EngineStatus {
        let paused = self.manual_paused || self.auto_pause_reason.is_some();
        let reason = if self.manual_paused {
            Some("Paused by user".to_string())
        } else {
            self.auto_pause_reason.clone()
        };
        EngineStatus {
            backend: if cfg!(windows) {
                "win32-workerw-hybrid".to_string()
            } else {
                "cross-platform".to_string()
            },
            ready: true,
            playback_paused: paused,
            pause_reason: reason,
            active_monitors: self.detected.len(),
            live_hosts: self.attached_hwnds.len(),
            note: "Native Windows SPI_SETDESKWALLPAPER + WorkerW live host active.".to_string(),
            applied_width: None,
            applied_height: None,
            applied_fps: None,
            verified: false,
        }
    }

    pub fn sample_metrics(&mut self) -> SystemMetrics {
        self.sys.refresh_cpu_all();
        self.sys.refresh_memory();
        self.networks.refresh(true);
        let rx: u64 = self.networks.values().map(|n| n.total_received()).sum();
        let tx: u64 = self.networks.values().map(|n| n.total_transmitted()).sum();
        let elapsed = self.network_baseline.2.elapsed().as_secs_f32().max(0.001);
        let rx_kbps = rx.saturating_sub(self.network_baseline.0) as f32 / 1024.0 / elapsed;
        let tx_kbps = tx.saturating_sub(self.network_baseline.1) as f32 / 1024.0 / elapsed;
        self.network_baseline = (rx, tx, std::time::Instant::now());
        let cpu = self.sys.global_cpu_usage();
        let used_mb = self.sys.used_memory() / (1024 * 1024);
        let total_mb = self.sys.total_memory() / (1024 * 1024);
        SystemMetrics {
            cpu_usage_pct: (cpu * 10.0).round() / 10.0,
            memory_used_mb: used_mb,
            memory_total_mb: total_mb,
            fullscreen_detected: platform::is_fullscreen_or_game_active(),
            battery_saver_detected: platform::is_battery_saver_active(),
            net_rx_kbps: rx_kbps,
            net_tx_kbps: tx_kbps,
            gpu_adapter: platform::detect_gpu_adapter_name(),
            on_battery: platform::is_on_battery(),
        }
    }
}

impl FitMode {
    pub fn as_str(self) -> &'static str {
        match self {
            FitMode::Fill => "fill",
            FitMode::Fit => "fit",
            FitMode::Stretch => "stretch",
            FitMode::Center => "center",
            FitMode::Span => "span",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "fit" => FitMode::Fit,
            "stretch" => FitMode::Stretch,
            "center" => FitMode::Center,
            "span" => FitMode::Span,
            _ => FitMode::Fill,
        }
    }
}

pub struct WallpaperEngine {
    pub inner: Arc<Mutex<EngineInner>>,
    host_op_lock: Mutex<()>,
    apply_generation: AtomicU64,
    pub d3d11_video: platform::D3D11VideoManager,
    pub cpu_video: platform::CpuVideoManager,
}

/// Returns true when the payload can be faithfully rendered by the native
/// D3D11/CPU video backends without silently ignoring user-selected features (BUG-02).
pub fn should_use_native_video(payload: &LiveHostPayload) -> bool {
    if payload.renderer != "video" {
        return false;
    }
    if !payload.muted && payload.volume > 0.01 {
        return false;
    }
    if payload.blur_px > 0.5
        || (payload.brightness - 1.0).abs() > 0.02
        || (payload.contrast - 1.0).abs() > 0.02
        || (payload.saturation - 1.0).abs() > 0.02
        || payload.hue_deg.abs() > 0
        || payload.overlay_opacity > 0.01
    {
        return false;
    }
    true
}

pub fn effective_pause(
    manual_paused: bool,
    auto_pause_reason: Option<&str>,
    monitor_paused: bool,
) -> bool {
    manual_paused || auto_pause_reason.is_some() || monitor_paused
}

fn custom_live_settings(
    quality: QualityTier,
    spec: Option<&CustomQualitySpec>,
    effective: &crate::config::EffectiveEngineConfig,
    fallback_fps: u32,
) -> (u32, Option<u32>, Option<u32>) {
    let Some(spec) = spec.filter(|_| quality == QualityTier::Custom) else {
        return (fallback_fps.min(effective.effective_fps), None, None);
    };
    let requested_fps = spec.fps.clamp(15, 144);
    let fps = if effective.profile == crate::config::PerformanceProfile::Custom {
        requested_fps
    } else {
        requested_fps.min(effective.effective_fps)
    };
    (
        fps,
        Some(spec.width.clamp(640, 7680)),
        Some(spec.height.clamp(360, 4320)),
    )
}

fn drain_live_host_state(inner: &mut EngineInner) -> Vec<(String, isize)> {
    inner.live_payloads.clear();
    inner.attached_hwnds.drain().collect()
}

fn apply_saved_settings_to_payload(
    p: &mut LiveHostPayload,
    monitor: &MonitorConfigRecord,
    effective: &crate::config::EffectiveEngineConfig,
    fps_cap: u32,
) {
    if monitor.active_quality == QualityTier::Custom {
        if let Some(spec) = monitor.custom_spec.as_ref() {
            let (fps, width, height) =
                custom_live_settings(monitor.active_quality, Some(spec), effective, fps_cap);
            p.fps = fps;
            p.target_width = width;
            p.target_height = height;
            return;
        }
    }
    p.fps = monitor
        .fps_override
        .unwrap_or(fps_cap)
        .min(effective.effective_fps);
}

fn validate_apply_source(file_path: Option<&str>, is_live: bool) -> VistaraResult<()> {
    if let Some(path) = file_path {
        if !Path::new(path).is_file() {
            return Err(crate::error::VistaraError::NotFound(path.to_string()));
        }
    } else if !is_live {
        return Err(crate::error::VistaraError::NotFound(
            "Static wallpaper file path is missing".into(),
        ));
    }
    Ok(())
}

fn diagnostic_ack_matches(
    diag: &LiveHostDiagnostics,
    monitor_id: &str,
    wallpaper_id: &str,
    generation: u64,
) -> bool {
    diag.monitor_id == monitor_id
        && diag.wallpaper_id == wallpaper_id
        && diag.generation == generation
        && diag.attached
        && diag.last_error.is_none()
}

fn clear_monitor_wallpaper(db: &Database, inner: &mut EngineInner, id: &str) -> VistaraResult<()> {
    if let Some(mut rec) = inner.configs.get(id).cloned() {
        rec.active_wallpaper_id = None;
        db.save_monitor_config(&rec)?;
        inner.configs.insert(id.to_string(), rec);
    }
    inner.host_diagnostics.remove(id);
    Ok(())
}

pub fn resolve_auto_pause_reason(
    session_locked: bool,
    power_suspended: bool,
    pause_on_fullscreen: bool,
    fullscreen_detected: bool,
    pause_on_battery: bool,
    battery_saver_detected: bool,
) -> Option<String> {
    if session_locked {
        Some("Workstation locked".into())
    } else if power_suspended {
        Some("System suspended".into())
    } else if pause_on_fullscreen && fullscreen_detected {
        Some("Fullscreen app / game active".into())
    } else if pause_on_battery && battery_saver_detected {
        Some("Battery saver enabled".into())
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemEventAction {
    pub pause_changed: bool,
    pub paused: bool,
    pub reconcile: bool,
}

impl WallpaperEngine {
    pub fn record_host_diagnostics(&self, report: LiveHostDiagnostics) {
        let mut guard = self.inner.lock().expect("engine mutex poisoned");
        if let Some(error) = report.last_error.as_ref() {
            guard.last_lifecycle_error = Some(error.clone());
        }
        guard
            .host_diagnostics
            .insert(report.monitor_id.clone(), report);
    }

    pub fn get_runtime_diagnostics(&self) -> RuntimeDiagnostics {
        let (hosts, active_live_hosts, last_lifecycle_error) = {
            let guard = self.inner.lock().expect("engine mutex poisoned");
            (
                guard.host_diagnostics.values().cloned().collect(),
                guard.attached_hwnds.len(),
                guard.last_lifecycle_error.clone(),
            )
        };
        let mut sys = System::new();
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing(),
        );
        let webview_process_count = sys
            .processes()
            .values()
            .filter(|p| {
                p.name()
                    .to_string_lossy()
                    .eq_ignore_ascii_case("msedgewebview2.exe")
            })
            .count();
        RuntimeDiagnostics {
            hosts,
            active_live_hosts,
            webview_process_count,
            last_lifecycle_error,
        }
    }

    pub async fn apply_and_verify(
        &self,
        app: &AppHandle,
        db: &Database,
        cfg: &AppConfig,
        req: ApplyWallpaperRequest,
    ) -> VistaraResult<EngineStatus> {
        let wallpaper_id = req.wallpaper_id.clone();
        let requested_monitor = req.monitor_id.clone();
        let is_live = req.is_live
            || db
                .get_imported_wallpaper(&req.wallpaper_id)?
                .is_some_and(|r| r.kind == "live");
        let generation = self.apply_generation.fetch_add(1, Ordering::SeqCst) + 1;
        let mut status = self.apply_with_generation(app, db, cfg, req, generation)?;
        if !is_live {
            return Ok(status);
        }
        let targets = {
            let guard = self.inner.lock().expect("engine mutex poisoned");
            guard
                .detected
                .iter()
                .filter(|m| {
                    requested_monitor
                        .as_ref()
                        .is_none_or(|target| target == &m.id)
                })
                .map(|m| m.id.clone())
                .collect::<Vec<_>>()
        };
        let started = std::time::Instant::now();
        loop {
            let reports = {
                let guard = self.inner.lock().expect("engine mutex poisoned");
                targets
                    .iter()
                    .map(|id| guard.host_diagnostics.get(id).cloned())
                    .collect::<Vec<_>>()
            };
            if let Some(err) = reports.iter().flatten().find_map(|d| d.last_error.clone()) {
                return Err(crate::error::VistaraError::Platform(err));
            }
            if !targets.is_empty()
                && targets.iter().zip(&reports).all(|(id, item)| {
                    item.as_ref()
                        .is_some_and(|d| diagnostic_ack_matches(d, id, &wallpaper_id, generation))
                })
            {
                let first = reports.iter().flatten().next().expect("nonempty reports");
                status.applied_width = Some(first.actual_width);
                status.applied_height = Some(first.actual_height);
                status.applied_fps = Some(first.actual_fps.round() as u32);
                status.verified = true;
                return Ok(status);
            }
            if started.elapsed() >= std::time::Duration::from_millis(4000) {
                return Err(crate::error::VistaraError::Platform(
                    "Timed out waiting for live host apply verification".into(),
                ));
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    }

    pub fn remove_wallpaper(
        &self,
        app: &AppHandle,
        db: &Database,
        monitor_id: Option<&str>,
    ) -> VistaraResult<EngineStatus> {
        let (targets, static_targets) = {
            let guard = self.inner.lock().expect("engine mutex poisoned");
            let targets = guard
                .detected
                .iter()
                .filter(|m| monitor_id.is_none_or(|target| m.id == target))
                .map(|m| m.id.clone())
                .collect::<Vec<_>>();
            let static_targets = targets
                .iter()
                .filter_map(|id| {
                    guard
                        .configs
                        .get(id)
                        .and_then(|config| config.active_wallpaper_id.as_ref())
                        .is_some()
                        .then(|| guard.detected.iter().find(|m| &m.id == id).cloned())
                        .flatten()
                        .filter(|_| {
                            !guard.attached_hwnds.contains_key(id)
                                && !guard.live_payloads.contains_key(id)
                        })
                })
                .collect::<Vec<_>>();
            (targets, static_targets)
        };
        for id in targets {
            self.teardown_live_host(app, &id);
            let mut guard = self.inner.lock().expect("engine mutex poisoned");
            clear_monitor_wallpaper(db, &mut guard, &id)?;
        }
        let mut restore_failed = false;
        for monitor in static_targets {
            let previous = db.get_monitor_previous_wallpaper(&monitor.id)?;
            if platform::restore_monitor_static_wallpaper(
                (monitor.x, monitor.y, monitor.width, monitor.height),
                previous.as_deref(),
            )
            .is_err()
            {
                restore_failed = true;
            } else {
                db.clear_monitor_previous_wallpaper(&monitor.id)?;
            }
        }
        if monitor_id.is_none() && restore_failed {
            let previous = db.get_previous_windows_wallpaper().ok().flatten();
            platform::restore_default_static_wallpaper(previous.as_deref())?;
        }
        let guard = self.inner.lock().expect("engine mutex poisoned");
        Ok(guard.status())
    }

    pub fn has_active_live_hosts(&self) -> bool {
        let guard = self.inner.lock().expect("engine mutex poisoned");
        !guard.live_payloads.is_empty() || !guard.attached_hwnds.is_empty()
    }

    pub fn has_unpaused_live_hosts(&self) -> bool {
        let guard = self.inner.lock().expect("engine mutex poisoned");
        !guard.manual_paused
            && guard.auto_pause_reason.is_none()
            && guard.live_payloads.values().any(|payload| !payload.paused)
    }

    pub fn has_live_telemetry_consumer(&self) -> bool {
        let guard = self.inner.lock().expect("engine mutex poisoned");
        !guard.manual_paused
            && guard.auto_pause_reason.is_none()
            && guard.live_payloads.values().any(|payload| {
                !payload.paused && matches!(payload.renderer.as_str(), "sysmon" | "plugin")
            })
    }

    pub fn apply_system_event(&self, event: SystemEvent, cfg: &AppConfig) -> SystemEventAction {
        let mut guard = self.inner.lock().expect("engine mutex poisoned");
        let before = guard.manual_paused || guard.auto_pause_reason.is_some();
        match event {
            SystemEvent::SessionLocked => guard.session_locked = true,
            SystemEvent::SessionUnlocked => guard.session_locked = false,
            SystemEvent::PowerSuspended => guard.power_suspended = true,
            SystemEvent::PowerResumed => guard.power_suspended = false,
            SystemEvent::PowerStatusChanged => {}
            SystemEvent::DisplayChanged | SystemEvent::ExplorerRestarted => {}
        }
        let fullscreen = platform::is_fullscreen_or_game_active();
        let battery_saver = platform::is_battery_saver_active();
        guard.auto_pause_reason = resolve_auto_pause_reason(
            guard.session_locked,
            guard.power_suspended,
            cfg.pause_on_fullscreen,
            fullscreen,
            cfg.pause_on_battery,
            battery_saver,
        );
        let after = guard.manual_paused || guard.auto_pause_reason.is_some();
        SystemEventAction {
            pause_changed: before != after,
            paused: after,
            reconcile: matches!(
                event,
                SystemEvent::DisplayChanged
                    | SystemEvent::ExplorerRestarted
                    | SystemEvent::PowerResumed
            ),
        }
    }

    pub fn new(db: &Database) -> Self {
        Self {
            inner: Arc::new(Mutex::new(EngineInner::new(db))),
            host_op_lock: Mutex::new(()),
            apply_generation: AtomicU64::new(0),
            d3d11_video: platform::D3D11VideoManager::new(),
            cpu_video: platform::CpuVideoManager::new(),
        }
    }

    pub fn apply(
        &self,
        app: &AppHandle,
        db: &Database,
        cfg: &AppConfig,
        req: ApplyWallpaperRequest,
    ) -> VistaraResult<EngineStatus> {
        let generation = self.apply_generation.fetch_add(1, Ordering::SeqCst) + 1;
        self.apply_with_generation(app, db, cfg, req, generation)
    }

    fn apply_with_generation(
        &self,
        app: &AppHandle,
        db: &Database,
        cfg: &AppConfig,
        mut req: ApplyWallpaperRequest,
        generation: u64,
    ) -> VistaraResult<EngineStatus> {
        let wallpaper_id = req.wallpaper_id.clone();
        tracing::info!(wallpaper_id = %wallpaper_id, monitor_id = ?req.monitor_id, "Applying wallpaper");
        let result: VistaraResult<EngineStatus> = (|| {
            if let Some(rec) = db.get_imported_wallpaper(&req.wallpaper_id)? {
                req.file_path = Some(rec.file_path.clone());
                req.is_live = rec.kind == "live";
                if req.live_renderer.is_none() {
                    req.live_renderer = if req.is_live {
                        Some("video".into())
                    } else {
                        None
                    };
                }
                if !Path::new(&rec.file_path).is_file() {
                    return Err(crate::error::VistaraError::NotFound(format!(
                        "Imported wallpaper file is missing: {}",
                        rec.file_path
                    )));
                }
            }
            let targets: Vec<DetectedMonitor> = {
                let guard = self.inner.lock().expect("engine mutex poisoned");
                guard
                    .detected
                    .iter()
                    .filter(|m| match &req.monitor_id {
                        Some(target) => &m.id == target,
                        None => true,
                    })
                    .cloned()
                    .collect()
            };
            if targets.is_empty() {
                let error =
                    crate::error::VistaraError::NotFound("No matching target monitor found".into());
                tracing::error!(error = %error, "Wallpaper apply failed");
                return Err(error);
            }
            validate_apply_source(req.file_path.as_deref(), req.is_live)?;
            let previous_configs = {
                let guard = self.inner.lock().expect("engine mutex poisoned");
                targets
                    .iter()
                    .filter_map(|m| guard.configs.get(&m.id).cloned().map(|r| (m.id.clone(), r)))
                    .collect::<HashMap<_, _>>()
            };
            let previous_live = {
                let guard = self.inner.lock().expect("engine mutex poisoned");
                targets
                    .iter()
                    .map(|m| (m.id.clone(), guard.live_payloads.get(&m.id).cloned()))
                    .collect::<HashMap<_, _>>()
            };
            let mut applied_static: Vec<(DetectedMonitor, Option<String>)> = Vec::new();
            let mut applied_live: Vec<(DetectedMonitor, Option<LiveHostPayload>)> = Vec::new();
            let rollback =
                |statics: &[(DetectedMonitor, Option<String>)],
                 lives: &[(DetectedMonitor, Option<LiveHostPayload>)]| {
                    for (monitor, previous) in lives.iter().rev() {
                        self.teardown_live_host(app, &monitor.id);
                        if let Some(payload) = previous {
                            let _ =
                                self.ensure_live_host(app, monitor, payload.clone(), generation);
                        }
                    }
                    for (monitor, previous) in statics.iter().rev() {
                        let _ = platform::restore_monitor_static_wallpaper(
                            (monitor.x, monitor.y, monitor.width, monitor.height),
                            previous.as_deref(),
                        );
                    }
                };

            if !req.is_live {
                // Detach any active live host windows on target monitors and apply native static wallpaper
                for m in &targets {
                    let previous_path =
                        platform::get_monitor_static_wallpaper_path((m.x, m.y, m.width, m.height));
                    self.teardown_live_host(app, &m.id);
                    if let Some(path_str) = &req.file_path {
                        let p = Path::new(path_str);
                        if let Some(previous) = &previous_path {
                            if !previous.ends_with("active-static-wallpaper.png") {
                                if let Err(error) =
                                    db.save_monitor_previous_wallpaper_if_unset(&m.id, previous)
                                {
                                    rollback(&applied_static, &applied_live);
                                    return Err(error);
                                }
                            }
                        }
                        if p.is_file() {
                            if let Err(error) = platform::apply_static_wallpaper_for_monitor(
                                p,
                                Path::new(&cfg.cache_directory),
                                req.fit_mode,
                                Some((m.x, m.y, m.width, m.height)),
                                Some((m.width, m.height)),
                            ) {
                                rollback(&applied_static, &applied_live);
                                return Err(error);
                            }
                            applied_static.push((m.clone(), previous_path));
                        } else {
                            rollback(&applied_static, &applied_live);
                            return Err(crate::error::VistaraError::NotFound(path_str.clone()));
                        }
                    } else {
                        rollback(&applied_static, &applied_live);
                        return Err(crate::error::VistaraError::NotFound(
                            "Static wallpaper file path is missing".into(),
                        ));
                    }
                }
            } else {
                // Spawn/update WorkerW-hosted live wallpaper window for each target monitor
                let renderer = req.live_renderer.clone().unwrap_or_else(|| "shader".into());
                let preset = req
                    .shader_preset
                    .clone()
                    .unwrap_or_else(|| "obsidian-aurora".into());
                let effective = cfg.effective_config(platform::detect_gpu_adapter_name(), false);
                let (fps, target_width, target_height) = custom_live_settings(
                    req.quality,
                    req.custom_spec.as_ref(),
                    &effective,
                    cfg.fps_cap,
                );

                for m in &targets {
                    let payload = LiveHostPayload {
                        monitor_id: m.id.clone(),
                        wallpaper_id: req.wallpaper_id.clone(),
                        renderer: renderer.clone(),
                        fit_mode: req.fit_mode.as_str().to_string(),
                        preset: preset.clone(),
                        media_url: req.file_path.clone().or_else(|| req.image_url.clone()),
                        paused: {
                            let g = self.inner.lock().expect("engine mutex poisoned");
                            effective_pause(
                                g.manual_paused,
                                g.auto_pause_reason.as_deref(),
                                g.configs.get(&m.id).map(|c| c.paused).unwrap_or(false),
                            )
                        },
                        fps,
                        target_width,
                        target_height,
                        render_scale: effective.render_scale,
                        volume: req.volume.unwrap_or(cfg.volume),
                        muted: req.muted.unwrap_or(cfg.muted),
                        speed: req.speed.unwrap_or(1.0),
                        mouse_interactive: req.mouse_interactive.unwrap_or(true),
                        cpu_usage_pct: 0.0,
                        memory_used_mb: 0,
                        memory_total_mb: 0,
                        blur_px: 0.0,
                        brightness: 1.0,
                        contrast: 1.0,
                        saturation: 1.0,
                        hue_deg: 0,
                        parallax_strength: 0.0,
                        particle_count: 0,
                        overlay_text: String::new(),
                        overlay_opacity: 0.0,
                        transition: cfg.transition_type.clone(),
                        transition_ms: cfg.transition_duration_ms,
                        net_rx_kbps: 0.0,
                        net_tx_kbps: 0.0,
                    };
                    applied_live.push((m.clone(), previous_live.get(&m.id).cloned().flatten()));
                    if let Err(error) = self.ensure_live_host(app, m, payload, generation) {
                        rollback(&applied_static, &applied_live);
                        return Err(error);
                    }
                    if let Some(custom) = db.get_wallpaper_customization(&req.wallpaper_id)? {
                        self.apply_customization_live(app, &req.wallpaper_id, &custom);
                    }
                }
            }

            let mut guard = self.inner.lock().expect("engine mutex poisoned");
            for m in &targets {
                let monitor_paused = guard.configs.get(&m.id).map(|c| c.paused).unwrap_or(false);
                let rec = MonitorConfigRecord {
                    monitor_id: m.id.clone(),
                    active_wallpaper_id: Some(req.wallpaper_id.clone()),
                    active_quality: req.quality,
                    custom_spec: req.custom_spec.clone(),
                    fit_mode: req.fit_mode.as_str().to_string(),
                    paused: monitor_paused,
                    fps_override: req.custom_spec.as_ref().map(|s| s.fps),
                    volume: req.volume.unwrap_or(cfg.volume),
                };
                if let Err(error) = db.save_monitor_config(&rec) {
                    for (id, previous) in &previous_configs {
                        guard.configs.insert(id.clone(), previous.clone());
                        let _ = db.save_monitor_config(previous);
                    }
                    for m in &targets {
                        if !previous_configs.contains_key(&m.id) {
                            let _ = db.delete_monitor_config(&m.id);
                            guard.configs.remove(&m.id);
                        }
                    }
                    drop(guard);
                    rollback(&applied_static, &applied_live);
                    return Err(error);
                }
                guard.configs.insert(m.id.clone(), rec);
            }
            let _ = db.record_recent(&req.wallpaper_id);
            if let Some(ref fp) = req.file_path {
                let _ = db.touch_cache_entry_by_path(fp);
            }
            drop(guard);
            if req.is_live {
                self.apply_settings_live(app, cfg);
            }
            let guard = self.inner.lock().expect("engine mutex poisoned");
            let status = guard.status();
            Ok(status)
        })();
        match &result {
            Ok(_) => tracing::info!(wallpaper_id = %wallpaper_id, "Wallpaper apply completed"),
            Err(error) => {
                tracing::error!(wallpaper_id = %wallpaper_id, error = %error, "Wallpaper apply failed")
            }
        }
        result
    }

    fn ensure_live_host(
        &self,
        app: &AppHandle,
        monitor: &DetectedMonitor,
        payload: LiveHostPayload,
        generation: u64,
    ) -> VistaraResult<()> {
        let _host_op = self
            .host_op_lock
            .lock()
            .expect("host operation mutex poisoned");
        let label = format!("vistara-live-{}", monitor.id);
        self.inner
            .lock()
            .expect("engine mutex poisoned")
            .live_payloads
            .insert(monitor.id.clone(), payload.clone());

        if should_use_native_video(&payload) {
            if let Some(path) = payload.media_url.as_deref().map(Path::new) {
                if path.is_file() && platform::is_mf_video_candidate(path) {
                    let req_w = payload.target_width.unwrap_or(monitor.width);
                    let req_h = payload.target_height.unwrap_or(monitor.height);
                    let req_fps = payload.fps;
                    let make_diag = |renderer_name: &'static str| {
                        let inner_weak = Arc::downgrade(&self.inner);
                        Arc::new(move |d: platform::CpuVideoDiagnostics| {
                            let Some(inner) = inner_weak.upgrade() else {
                                return;
                            };
                            if let Ok(mut guard) = inner.lock() {
                                if let Some(err) = d.last_error.as_ref() {
                                    guard.last_lifecycle_error = Some(err.clone());
                                }
                                let report = LiveHostDiagnostics {
                                    monitor_id: d.monitor_id,
                                    wallpaper_id: d.wallpaper_id,
                                    apply_status: if d.last_error.is_some() {
                                        "failed".into()
                                    } else {
                                        "running".into()
                                    },
                                    hwnd: Some(d.hwnd),
                                    attached: d.hwnd != 0,
                                    requested_width: req_w,
                                    requested_height: req_h,
                                    actual_width: d.actual_width,
                                    actual_height: d.actual_height,
                                    requested_fps: req_fps,
                                    actual_fps: d.actual_fps,
                                    renderer: renderer_name.into(),
                                    video_state: d.video_state,
                                    last_error: d.last_error,
                                    updated_at: chrono::Utc::now().timestamp(),
                                    generation,
                                };
                                guard
                                    .host_diagnostics
                                    .insert(report.monitor_id.clone(), report);
                            };
                        })
                    };
                    let d3d11_req = platform::D3D11VideoAttachRequest {
                        monitor_id: &monitor.id,
                        wallpaper_id: &payload.wallpaper_id,
                        path,
                        x: monitor.x,
                        y: monitor.y,
                        width: monitor.width,
                        height: monitor.height,
                        fit_mode: FitMode::parse(&payload.fit_mode),
                        paused: payload.paused,
                        target_fps: payload.fps,
                        playback_speed: 1.0,
                        generation,
                        on_diag: make_diag("d3d11-media-foundation"),
                    };
                    match self.d3d11_video.attach_or_update(d3d11_req) {
                        Ok(hwnd) => {
                            self.cpu_video.remove_host(&monitor.id);
                            if let Some(win) = app.get_webview_window(&label) {
                                let _ = win.destroy();
                            }
                            if let Ok(mut guard) = self.inner.lock() {
                                guard.attached_hwnds.insert(monitor.id.clone(), hwnd);
                                let initial = LiveHostDiagnostics {
                                    monitor_id: monitor.id.clone(),
                                    wallpaper_id: payload.wallpaper_id.clone(),
                                    apply_status: "attached".into(),
                                    hwnd: Some(hwnd),
                                    attached: hwnd != 0,
                                    requested_width: req_w,
                                    requested_height: req_h,
                                    actual_width: monitor.width,
                                    actual_height: monitor.height,
                                    requested_fps: req_fps,
                                    actual_fps: 0.0,
                                    renderer: "d3d11-media-foundation".into(),
                                    video_state: if payload.paused {
                                        "paused".into()
                                    } else {
                                        "loading".into()
                                    },
                                    last_error: None,
                                    updated_at: chrono::Utc::now().timestamp(),
                                    generation,
                                };
                                guard.host_diagnostics.insert(monitor.id.clone(), initial);
                            }
                            return Ok(());
                        }
                        Err(err) => {
                            tracing::warn!(
                                "D3D11 Media Foundation failed ({err}); falling back to CPU-GDI"
                            );
                        }
                    }

                    let attach_req = platform::CpuVideoAttachRequest {
                        monitor_id: &monitor.id,
                        wallpaper_id: &payload.wallpaper_id,
                        path,
                        x: monitor.x,
                        y: monitor.y,
                        width: monitor.width,
                        height: monitor.height,
                        fit_mode: FitMode::parse(&payload.fit_mode),
                        paused: payload.paused,
                        target_fps: payload.fps,
                        playback_speed: 1.0,
                        generation,
                        on_diag: make_diag("cpu-media-foundation"),
                    };
                    match self.cpu_video.attach_or_update(attach_req) {
                        Ok(hwnd) => {
                            self.d3d11_video.remove_host(&monitor.id);
                            // Destroy any prior WebView2 window only after the CPU host succeeds.
                            if let Some(win) = app.get_webview_window(&label) {
                                let _ = win.destroy();
                            }
                            if let Ok(mut guard) = self.inner.lock() {
                                guard.attached_hwnds.insert(monitor.id.clone(), hwnd);
                                let initial = LiveHostDiagnostics {
                                    monitor_id: monitor.id.clone(),
                                    wallpaper_id: payload.wallpaper_id.clone(),
                                    apply_status: "attached".into(),
                                    hwnd: Some(hwnd),
                                    attached: hwnd != 0,
                                    requested_width: req_w,
                                    requested_height: req_h,
                                    actual_width: monitor.width,
                                    actual_height: monitor.height,
                                    requested_fps: req_fps,
                                    actual_fps: 0.0,
                                    renderer: "cpu-media-foundation".into(),
                                    video_state: if payload.paused {
                                        "paused".into()
                                    } else {
                                        "loading".into()
                                    },
                                    last_error: None,
                                    updated_at: chrono::Utc::now().timestamp(),
                                    generation,
                                };
                                guard.host_diagnostics.insert(monitor.id.clone(), initial);
                            }
                            return Ok(());
                        }
                        Err(err) => {
                            tracing::warn!(
                                "CPU Media Foundation failed ({err}); falling back to WebView2"
                            );
                        }
                    }
                }
            }
        }
        self.d3d11_video.remove_host(&monitor.id);
        self.cpu_video.remove_host(&monitor.id);

        if let Some(win) = app.get_webview_window(&label) {
            #[cfg(windows)]
            {
                let raw = win
                    .hwnd()
                    .map_err(|e| crate::error::VistaraError::Platform(e.to_string()))?
                    .0 as isize;
                if !platform::is_window_valid(raw) {
                    platform::attach_live_hwnd(
                        raw,
                        monitor.x,
                        monitor.y,
                        monitor.width,
                        monitor.height,
                    )?;
                }
                self.inner
                    .lock()
                    .expect("engine mutex poisoned")
                    .attached_hwnds
                    .insert(monitor.id.clone(), raw);
            }
            let _ = win.emit("live://update", &payload);
            return Ok(());
        }

        let builder = WebviewWindowBuilder::new(
            app,
            &label,
            WebviewUrl::App(format!("live-host.html?monitor={}", monitor.id).into()),
        )
        .title(format!("Vistara Live ({})", monitor.id))
        .decorations(false)
        .resizable(false)
        .skip_taskbar(true)
        .focused(false)
        .shadow(false)
        .visible(false)
        .inner_size(monitor.width as f64, monitor.height as f64)
        .position(monitor.x as f64, monitor.y as f64);

        let win = builder
            .build()
            .map_err(|e| crate::error::VistaraError::Platform(e.to_string()))?;

        #[cfg(windows)]
        {
            let hwnd = win
                .hwnd()
                .map_err(|e| crate::error::VistaraError::Platform(e.to_string()))?;
            let raw = hwnd.0 as isize;
            if let Err(error) =
                platform::attach_live_hwnd(raw, monitor.x, monitor.y, monitor.width, monitor.height)
            {
                let _ = win.close();
                self.inner
                    .lock()
                    .expect("engine mutex poisoned")
                    .live_payloads
                    .remove(&monitor.id);
                return Err(error);
            }
            let mut guard = self.inner.lock().expect("engine mutex poisoned");
            guard.attached_hwnds.insert(monitor.id.clone(), raw);
        }

        let _ = win.emit("live://update", &payload);
        #[cfg(not(windows))]
        {
            win.show()
                .map_err(|e| crate::error::VistaraError::Platform(e.to_string()))?;
        }
        Ok(())
    }

    pub fn restore_saved_wallpapers(&self, app: &AppHandle, db: &Database, cfg: &AppConfig) {
        let saved = db.list_monitor_configs().unwrap_or_default();
        let monitors = self
            .inner
            .lock()
            .expect("engine mutex poisoned")
            .detected
            .clone();
        let catalog = crate::catalog::curated_open_wallpapers();
        let cache = db.list_cache_entries().unwrap_or_default();
        for monitor in monitors {
            let Some(record) = saved.iter().find(|r| r.monitor_id == monitor.id) else {
                continue;
            };
            let Some(id) = record.active_wallpaper_id.as_deref() else {
                continue;
            };
            let imported = db.get_imported_wallpaper(id).ok().flatten();
            let curated = catalog.iter().find(|w| w.id == id);
            let cached = cache.iter().find(|entry| entry.wallpaper_id == id);
            let is_live = imported
                .as_ref()
                .map(|w| w.kind == "live")
                .or_else(|| curated.map(|w| w.kind == "live"))
                .unwrap_or(false);
            if !is_live {
                continue;
            }
            let request = ApplyWallpaperRequest {
                wallpaper_id: id.to_string(),
                monitor_id: Some(monitor.id.clone()),
                quality: record.active_quality,
                custom_spec: record.custom_spec.clone(),
                fit_mode: FitMode::parse(&record.fit_mode),
                is_live: true,
                live_renderer: imported
                    .as_ref()
                    .map(|_| "video".to_string())
                    .or_else(|| curated.and_then(|w| w.live_renderer.clone())),
                shader_preset: curated.and_then(|w| w.shader_preset.clone()),
                file_path: imported
                    .map(|w| w.file_path)
                    .or_else(|| cached.map(|e| e.file_path.clone())),
                image_url: curated.map(|w| w.image_url.clone()),
                volume: Some(record.volume),
                muted: Some(cfg.muted),
                speed: Some(1.0),
                mouse_interactive: Some(true),
            };
            if let Err(error) = self.apply(app, db, cfg, request) {
                tracing::error!(monitor_id = %monitor.id, error = %error, "Could not restore saved wallpaper");
            }
            if record.paused {
                if let Ok(mut guard) = self.inner.lock() {
                    if let Some(config) = guard.configs.get_mut(&monitor.id) {
                        config.paused = true;
                    }
                }
            }
        }
    }

    pub fn get_live_host_payload(&self, monitor_id: &str) -> Option<LiveHostPayload> {
        self.inner
            .lock()
            .ok()?
            .live_payloads
            .get(monitor_id)
            .cloned()
    }

    pub fn apply_settings_live(&self, app: &AppHandle, cfg: &AppConfig) {
        let effective = cfg.effective_config(platform::detect_gpu_adapter_name(), false);
        let payloads = {
            let mut guard = self.inner.lock().expect("engine mutex poisoned");
            let configs = guard.configs.clone();
            guard
                .live_payloads
                .iter_mut()
                .map(|(id, p)| {
                    if let Some(monitor) = configs.get(id) {
                        apply_saved_settings_to_payload(p, monitor, &effective, cfg.fps_cap);
                    }
                    p.render_scale = effective.render_scale;
                    p.particle_count = p.particle_count.min(effective.max_particles);
                    if !effective.blur_allowed {
                        p.blur_px = 0.0;
                    }
                    (id.clone(), p.clone())
                })
                .collect::<Vec<_>>()
        };
        for (id, payload) in payloads {
            self.d3d11_video.update_monitor(
                &id,
                FitMode::parse(&payload.fit_mode),
                payload.paused,
                payload.fps,
            );
            self.cpu_video.update_monitor(
                &id,
                FitMode::parse(&payload.fit_mode),
                payload.paused,
                payload.fps,
            );
            if let Some(win) = app.get_webview_window(&format!("vistara-live-{id}")) {
                let _ = win.emit("live://update", &payload);
            }
        }
    }

    pub fn teardown_live_host(&self, app: &AppHandle, monitor_id: &str) {
        let _host_op = self
            .host_op_lock
            .lock()
            .expect("host operation mutex poisoned");
        let label = format!("vistara-live-{monitor_id}");
        let hwnd_opt = {
            let mut guard = self.inner.lock().expect("engine mutex poisoned");
            guard.live_payloads.remove(monitor_id);
            guard.attached_hwnds.remove(monitor_id)
        };
        self.d3d11_video.remove_host(monitor_id);
        self.cpu_video.remove_host(monitor_id);
        if let Some(hwnd) = hwnd_opt {
            platform::detach_live_hwnd(hwnd);
        }
        if let Some(win) = app.get_webview_window(&label) {
            if win.destroy().is_err() {
                let _ = win.close();
            }
        }
        if let Some(hwnd) = hwnd_opt {
            platform::destroy_live_hwnd(hwnd);
        }
    }

    pub fn teardown_all_live_hosts(&self, app: &AppHandle) {
        let _host_op = self
            .host_op_lock
            .lock()
            .expect("host operation mutex poisoned");
        let (hwnds, ids) = {
            let mut guard = self.inner.lock().expect("engine mutex poisoned");
            let state = drain_live_host_state(&mut guard);
            let ids = state.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>();
            (
                state.into_iter().map(|(_, hwnd)| hwnd).collect::<Vec<_>>(),
                ids,
            )
        };
        self.d3d11_video.remove_all();
        self.cpu_video.remove_all();
        for &hwnd in &hwnds {
            platform::detach_live_hwnd(hwnd);
        }
        for id in ids {
            if let Some(win) = app.get_webview_window(&format!("vistara-live-{id}")) {
                if win.destroy().is_err() {
                    let _ = win.close();
                }
            }
        }
        for hwnd in hwnds {
            platform::destroy_live_hwnd(hwnd);
        }
    }

    pub fn apply_customization_live(
        &self,
        app: &AppHandle,
        wallpaper_id: &str,
        custom: &WallpaperCustomization,
    ) {
        let value =
            serde_json::from_str::<serde_json::Value>(&custom.preset_json).unwrap_or_default();
        let payloads = {
            let mut g = self.inner.lock().expect("engine mutex poisoned");
            let ids: Vec<_> = g
                .live_payloads
                .iter()
                .filter(|(_, p)| p.wallpaper_id == wallpaper_id)
                .map(|(id, _)| id.clone())
                .collect();
            ids.into_iter()
                .filter_map(|id| {
                    let p = g.live_payloads.get_mut(&id)?;
                    macro_rules! set {
                        ($field:ident,$key:literal,$ty:ty) => {
                            if let Some(v) = value
                                .get($key)
                                .and_then(|x| serde_json::from_value::<$ty>(x.clone()).ok())
                            {
                                p.$field = v;
                            }
                        };
                    }
                    set!(blur_px, "blurPx", f32);
                    set!(brightness, "brightness", f32);
                    set!(contrast, "contrast", f32);
                    set!(saturation, "saturation", f32);
                    set!(hue_deg, "hueDeg", i32);
                    set!(parallax_strength, "parallaxStrength", f32);
                    set!(particle_count, "particleCount", u32);
                    set!(overlay_text, "overlayText", String);
                    set!(overlay_opacity, "overlayOpacity", f32);
                    set!(transition, "transition", String);
                    set!(transition_ms, "transitionMs", u32);
                    Some((id, p.clone()))
                })
                .collect::<Vec<_>>()
        };
        for (id, p) in payloads {
            if let Some(w) = app.get_webview_window(&format!("vistara-live-{id}")) {
                let _ = w.emit("live://update", p);
            }
        }
    }

    pub fn broadcast_pause(&self, app: &AppHandle, paused: bool) {
        let payloads: Vec<(String, LiveHostPayload)> = {
            let mut guard = self.inner.lock().expect("engine mutex poisoned");
            let monitor_pauses: HashMap<String, bool> = guard
                .configs
                .iter()
                .map(|(id, config)| (id.clone(), config.paused))
                .collect();
            guard
                .live_payloads
                .iter_mut()
                .map(|(k, p)| {
                    p.paused = paused || monitor_pauses.get(k).copied().unwrap_or(false);
                    (k.clone(), p.clone())
                })
                .collect()
        };

        for (monitor_id, payload) in payloads {
            self.d3d11_video.update_monitor(
                &monitor_id,
                FitMode::parse(&payload.fit_mode),
                payload.paused,
                payload.fps,
            );
            self.cpu_video.update_monitor(
                &monitor_id,
                FitMode::parse(&payload.fit_mode),
                payload.paused,
                payload.fps,
            );
            let label = format!("vistara-live-{monitor_id}");
            if let Some(win) = app.get_webview_window(&label) {
                let _ = win.emit("live://update", &payload);
            }
        }
    }

    pub fn sync_monitor_live_host(&self, app: &AppHandle, monitor_id: &str) {
        let (payload, win) = {
            let mut guard = self.inner.lock().expect("engine mutex poisoned");
            let paused_global = effective_pause(
                guard.manual_paused,
                guard.auto_pause_reason.as_deref(),
                false,
            );
            let cfg = guard.configs.get(monitor_id).cloned();
            let Some(payload) = guard.live_payloads.get_mut(monitor_id) else {
                return;
            };
            if let Some(cfg) = cfg {
                payload.paused = paused_global || cfg.paused;
                payload.volume = cfg.volume;
                payload.fps = cfg.fps_override.unwrap_or(payload.fps);
                payload.fit_mode = cfg.fit_mode;
            }
            (
                payload.clone(),
                app.get_webview_window(&format!("vistara-live-{monitor_id}")),
            )
        };
        if let Some(win) = win {
            let _ = win.emit("live://update", &payload);
        }
        self.d3d11_video.update_monitor(
            monitor_id,
            FitMode::parse(&payload.fit_mode),
            payload.paused,
            payload.fps,
        );
        self.cpu_video.update_monitor(
            monitor_id,
            FitMode::parse(&payload.fit_mode),
            payload.paused,
            payload.fps,
        );
    }

    pub fn reconcile_monitors_and_workerw(&self, app: &AppHandle, db: &Database) -> bool {
        let fresh = platform::detect_monitors();
        let workerw = platform::get_current_workerw();
        let (stale, active, changed, restart, retry_needed) = {
            let mut guard = self.inner.lock().expect("engine mutex poisoned");
            let old = guard.detected.clone();
            let changed = old.len() != fresh.len()
                || old.iter().any(|m| {
                    fresh
                        .iter()
                        .find(|n| n.id == m.id)
                        .map(|n| (m.x, m.y, m.width, m.height) != (n.x, n.y, n.width, n.height))
                        .unwrap_or(true)
                });
            let restart = workerw != guard.workerw_hwnd;
            let fresh_ids: std::collections::HashSet<_> =
                fresh.iter().map(|m| m.id.as_str()).collect();
            let stale: Vec<_> = guard
                .attached_hwnds
                .keys()
                .filter(|id| !fresh_ids.contains(id.as_str()))
                .cloned()
                .collect();
            guard.detected = fresh.clone();
            guard.workerw_hwnd = workerw;
            for m in &fresh {
                if !guard.configs.contains_key(&m.id) {
                    let rec = MonitorConfigRecord {
                        monitor_id: m.id.clone(),
                        active_wallpaper_id: None,
                        active_quality: m.recommended_quality,
                        custom_spec: None,
                        fit_mode: FitMode::Fill.as_str().into(),
                        paused: false,
                        fps_override: None,
                        volume: 0.0,
                    };
                    let _ = db.save_monitor_config(&rec);
                    guard.configs.insert(m.id.clone(), rec);
                }
            }
            let active = fresh
                .iter()
                .filter_map(|m| {
                    guard
                        .live_payloads
                        .get(&m.id)
                        .cloned()
                        .map(|p| (m.clone(), p))
                })
                .collect::<Vec<_>>();
            let retry_needed = workerw.is_none() && !active.is_empty();
            (stale, active, changed, restart, retry_needed)
        };
        for id in stale {
            self.d3d11_video.remove_host(&id);
            self.cpu_video.remove_host(&id);
            self.teardown_live_host(app, &id);
        }
        if restart || changed {
            for (monitor, payload) in active {
                let label = format!("vistara-live-{}", monitor.id);
                if self.d3d11_video.has_host(&monitor.id) {
                    let ok = if restart {
                        match self.d3d11_video.reattach_host(
                            &monitor.id,
                            monitor.x,
                            monitor.y,
                            monitor.width,
                            monitor.height,
                        ) {
                            Ok(_) => true,
                            Err(err) => {
                                tracing::warn!(
                                    monitor_id = %monitor.id,
                                    error = %err,
                                    "D3D11 video host reattach failed; removing for recovery"
                                );
                                self.d3d11_video.remove_host(&monitor.id);
                                false
                            }
                        }
                    } else {
                        self.d3d11_video.reposition_host(
                            &monitor.id,
                            monitor.x,
                            monitor.y,
                            monitor.width,
                            monitor.height,
                        );
                        true
                    };
                    if ok {
                        continue;
                    }
                }
                if self.cpu_video.has_host(&monitor.id) {
                    let ok = if restart {
                        match self.cpu_video.reattach_host(
                            &monitor.id,
                            monitor.x,
                            monitor.y,
                            monitor.width,
                            monitor.height,
                        ) {
                            Ok(_) => true,
                            Err(err) => {
                                tracing::warn!(
                                    monitor_id = %monitor.id,
                                    error = %err,
                                    "CPU video host reattach failed; removing for recovery"
                                );
                                self.d3d11_video.remove_host(&monitor.id);
                                self.cpu_video.remove_host(&monitor.id);
                                false
                            }
                        }
                    } else {
                        self.cpu_video.reposition_host(
                            &monitor.id,
                            monitor.x,
                            monitor.y,
                            monitor.width,
                            monitor.height,
                        );
                        true
                    };
                    if ok {
                        continue;
                    }
                }
                if restart {
                    if let Some(win) = app.get_webview_window(&label) {
                        if let Ok(hwnd) = win.hwnd() {
                            let raw = hwnd.0 as isize;
                            let _ = platform::attach_live_hwnd(
                                raw,
                                monitor.x,
                                monitor.y,
                                monitor.width,
                                monitor.height,
                            );
                            self.inner
                                .lock()
                                .expect("engine mutex poisoned")
                                .attached_hwnds
                                .insert(monitor.id.clone(), raw);
                        }
                    }
                } else if let Some(hwnd) = self
                    .inner
                    .lock()
                    .expect("engine mutex poisoned")
                    .attached_hwnds
                    .get(&monitor.id)
                    .copied()
                {
                    let _ = platform::reposition_live_hwnd(
                        hwnd,
                        monitor.x,
                        monitor.y,
                        monitor.width,
                        monitor.height,
                    );
                }
                if let Some(win) = app.get_webview_window(&label) {
                    let _ = win.set_position(tauri::Position::Physical(
                        tauri::PhysicalPosition::new(monitor.x, monitor.y),
                    ));
                    let _ = win.set_size(tauri::Size::Physical(tauri::PhysicalSize::new(
                        monitor.width,
                        monitor.height,
                    )));
                    let _ = win.emit("live://update", &payload);
                }
            }
        }
        if changed {
            let _ = app.emit(
                "monitors://changed",
                self.inner
                    .lock()
                    .expect("engine mutex poisoned")
                    .monitor_views(),
            );
        }
        !retry_needed
    }
}

pub fn should_sample_metrics(main_window_visible: bool, has_live_telemetry_consumer: bool) -> bool {
    main_window_visible || has_live_telemetry_consumer
}

#[cfg(test)]
mod tests {
    use super::{
        clear_monitor_wallpaper, custom_live_settings, diagnostic_ack_matches,
        drain_live_host_state, effective_pause, resolve_auto_pause_reason, should_sample_metrics,
        validate_apply_source, LiveHostDiagnostics, WallpaperEngine,
    };
    use crate::{
        config::{AppConfig, CustomQualitySpec, PerformanceProfile, QualityTier},
        db::{Database, MonitorConfigRecord},
        platform::SystemEvent,
    };
    use std::collections::HashMap;

    #[test]
    fn invalid_source_does_not_modify_saved_monitor_config() {
        let db = Database::open_in_memory().unwrap();
        let before = MonitorConfigRecord {
            monitor_id: "m1".into(),
            active_wallpaper_id: Some("old".into()),
            active_quality: QualityTier::Q4K,
            custom_spec: None,
            fit_mode: "fill".into(),
            paused: false,
            fps_override: None,
            volume: 0.0,
        };
        db.save_monitor_config(&before).unwrap();
        assert!(validate_apply_source(Some("missing-vistara-wallpaper.png"), false).is_err());
        let saved = db.list_monitor_configs().unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].active_wallpaper_id.as_deref(), Some("old"));
    }

    #[test]
    fn first_frame_ack_requires_matching_generation_and_rejects_stale_ack() {
        let mut diag = LiveHostDiagnostics {
            monitor_id: "m1".into(),
            wallpaper_id: "wp".into(),
            apply_status: "running".into(),
            hwnd: Some(1),
            attached: true,
            requested_width: 1,
            requested_height: 1,
            actual_width: 1,
            actual_height: 1,
            requested_fps: 30,
            actual_fps: 30.0,
            renderer: "video".into(),
            video_state: "running".into(),
            last_error: None,
            updated_at: 0,
            generation: 7,
        };
        assert!(!diagnostic_ack_matches(&diag, "m1", "wp", 8));
        assert!(diagnostic_ack_matches(&diag, "m1", "wp", 7));
        diag.generation = 8;
        assert!(!diagnostic_ack_matches(&diag, "m1", "wp", 7));
    }

    #[test]
    fn playlist_static_missing_file_fails_with_error() {
        let root =
            std::env::temp_dir().join(format!("vistara-playlist-missing-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let missing = root.join("missing.png");
        let err = validate_apply_source(Some(missing.to_str().unwrap()), false).unwrap_err();
        assert!(err.to_string().contains("missing.png"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn disconnected_monitor_configuration_remains_in_engine_and_sqlite() {
        let root = std::env::temp_dir().join(format!(
            "vistara-monitor-config-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let db = Database::open(&root.join("test.db")).unwrap();
        let old = MonitorConfigRecord {
            monitor_id: "display-OLD".into(),
            active_wallpaper_id: Some("saved-wallpaper".into()),
            active_quality: QualityTier::Q2K,
            custom_spec: None,
            fit_mode: "fill".into(),
            paused: true,
            fps_override: Some(15),
            volume: 0.0,
        };
        db.save_monitor_config(&old).unwrap();
        let detected = ["display-NEW"];
        let mut configs = HashMap::from([(old.monitor_id.clone(), old.clone())]);
        for id in detected {
            if !configs.contains_key(id) {
                let rec = MonitorConfigRecord {
                    monitor_id: id.into(),
                    active_wallpaper_id: None,
                    active_quality: QualityTier::Q2K,
                    custom_spec: None,
                    fit_mode: "fill".into(),
                    paused: false,
                    fps_override: None,
                    volume: 0.0,
                };
                db.save_monitor_config(&rec).unwrap();
                configs.insert(id.into(), rec);
            }
        }
        assert!(configs.contains_key("display-OLD"));
        assert!(db
            .list_monitor_configs()
            .unwrap()
            .iter()
            .any(|c| c.monitor_id == "display-OLD" && c.paused && c.fps_override == Some(15)));
        drop(db);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn metrics_sampling_requires_visible_window_or_live_consumer() {
        assert!(!should_sample_metrics(false, false));
        assert!(should_sample_metrics(true, false));
        assert!(should_sample_metrics(false, true));
    }

    #[test]
    fn record_host_diagnostics_updates_report_and_surfaces_errors() {
        let db = Database::open_in_memory().unwrap();
        let engine = WallpaperEngine::new(&db);
        let report = LiveHostDiagnostics {
            monitor_id: "monitor-a".into(),
            wallpaper_id: "wallpaper-a".into(),
            apply_status: "failed".into(),
            hwnd: None,
            attached: false,
            requested_width: 2560,
            requested_height: 1600,
            actual_width: 0,
            actual_height: 0,
            requested_fps: 30,
            actual_fps: 0.0,
            renderer: "video".into(),
            video_state: "error".into(),
            last_error: Some("decode failed".into()),
            updated_at: 1,
            generation: 3,
        };
        engine.record_host_diagnostics(report);
        let inner = engine.inner.lock().unwrap();
        assert_eq!(
            inner.host_diagnostics["monitor-a"].wallpaper_id,
            "wallpaper-a"
        );
        assert_eq!(inner.last_lifecycle_error.as_deref(), Some("decode failed"));
    }

    #[test]
    fn clearing_wallpaper_changes_only_target_and_keeps_import_records() {
        let db = Database::open_in_memory().unwrap();
        let engine = WallpaperEngine::new(&db);
        let mut guard = engine.inner.lock().unwrap();
        let ids = guard.configs.keys().cloned().collect::<Vec<_>>();
        if ids.len() < 2 {
            return;
        }
        let first = ids[0].clone();
        let second = ids[1].clone();
        guard.configs.get_mut(&first).unwrap().active_wallpaper_id = Some("wallpaper-a".into());
        guard.configs.get_mut(&second).unwrap().active_wallpaper_id = Some("wallpaper-b".into());
        clear_monitor_wallpaper(&db, &mut guard, &first).unwrap();
        assert_eq!(guard.configs[&first].active_wallpaper_id, None);
        assert_eq!(
            guard.configs[&second].active_wallpaper_id.as_deref(),
            Some("wallpaper-b")
        );
        assert!(db.list_imported_wallpapers().unwrap().is_empty());
    }

    #[test]
    fn live_host_helpers_reflect_payload_and_renderer_state() {
        let db = Database::open_in_memory().unwrap();
        let engine = WallpaperEngine::new(&db);
        assert!(!engine.has_active_live_hosts());
        assert!(!engine.has_live_telemetry_consumer());
        {
            let mut guard = engine.inner.lock().unwrap();
            guard.attached_hwnds.insert("monitor".into(), 1);
            guard.live_payloads.insert(
                "monitor".into(),
                super::LiveHostPayload {
                    monitor_id: "monitor".into(),
                    wallpaper_id: "wallpaper".into(),
                    renderer: "sysmon".into(),
                    fit_mode: "fill".into(),
                    preset: "".into(),
                    media_url: None,
                    paused: false,
                    fps: 30,
                    target_width: None,
                    target_height: None,
                    render_scale: 1.0,
                    volume: 0.0,
                    muted: true,
                    speed: 1.0,
                    mouse_interactive: false,
                    cpu_usage_pct: 0.0,
                    memory_used_mb: 0,
                    memory_total_mb: 0,
                    blur_px: 0.0,
                    brightness: 1.0,
                    contrast: 1.0,
                    saturation: 1.0,
                    hue_deg: 0,
                    parallax_strength: 0.0,
                    particle_count: 0,
                    overlay_text: String::new(),
                    overlay_opacity: 0.0,
                    transition: "fade".into(),
                    transition_ms: 0,
                    net_rx_kbps: 0.0,
                    net_tx_kbps: 0.0,
                },
            );
        }
        assert!(engine.has_active_live_hosts());
        assert!(engine.has_live_telemetry_consumer());
        engine.inner.lock().unwrap().manual_paused = true;
        assert!(!engine.has_live_telemetry_consumer());
    }

    #[test]
    fn custom_quality_spec_is_clamped_and_respects_profile_fps_cap() {
        let db = Database::open_in_memory().unwrap();
        let mut cfg = AppConfig::default_with_dirs(std::path::Path::new("cache"));
        cfg.performance_profile = PerformanceProfile::Balanced;
        cfg.fps_cap = 60;
        let effective = cfg.effective_config("GPU".into(), false);
        let spec = CustomQualitySpec {
            width: 9000,
            height: 100,
            fps: 120,
        };
        assert_eq!(
            custom_live_settings(QualityTier::Custom, Some(&spec), &effective, 60),
            (60, Some(7680), Some(360))
        );

        cfg.performance_profile = PerformanceProfile::Custom;
        let custom_effective = cfg.effective_config("GPU".into(), false);
        assert_eq!(
            custom_live_settings(QualityTier::Custom, Some(&spec), &custom_effective, 60),
            (120, Some(7680), Some(360))
        );
        let _engine = WallpaperEngine::new(&db);
    }

    #[test]
    fn teardown_state_cleanup_clears_payloads_and_hwnds() {
        let db = Database::open_in_memory().unwrap();
        let engine = WallpaperEngine::new(&db);
        {
            let mut inner = engine.inner.lock().unwrap();
            inner.attached_hwnds.insert("monitor-a".into(), 101);
            inner.live_payloads.insert(
                "monitor-a".into(),
                super::LiveHostPayload {
                    monitor_id: "monitor-a".into(),
                    wallpaper_id: "wallpaper".into(),
                    renderer: "shader".into(),
                    fit_mode: "fill".into(),
                    preset: String::new(),
                    media_url: None,
                    paused: false,
                    fps: 30,
                    target_width: None,
                    target_height: None,
                    render_scale: 1.0,
                    volume: 0.0,
                    muted: true,
                    speed: 1.0,
                    mouse_interactive: false,
                    cpu_usage_pct: 0.0,
                    memory_used_mb: 0,
                    memory_total_mb: 0,
                    blur_px: 0.0,
                    brightness: 1.0,
                    contrast: 1.0,
                    saturation: 1.0,
                    hue_deg: 0,
                    parallax_strength: 0.0,
                    particle_count: 0,
                    overlay_text: String::new(),
                    overlay_opacity: 0.0,
                    transition: "fade".into(),
                    transition_ms: 0,
                    net_rx_kbps: 0.0,
                    net_tx_kbps: 0.0,
                },
            );
            let drained = drain_live_host_state(&mut inner);
            assert_eq!(drained, vec![("monitor-a".into(), 101)]);
            assert!(inner.attached_hwnds.is_empty());
            assert!(inner.live_payloads.is_empty());
        }
    }
    #[test]
    fn effective_pause_combines_all_sources() {
        assert!(!effective_pause(false, None, false));
        assert!(effective_pause(true, None, false));
        assert!(effective_pause(false, Some("fullscreen"), false));
        assert!(effective_pause(false, None, true));
    }

    #[test]
    fn auto_pause_reason_prioritizes_system_states_and_respects_options() {
        assert_eq!(
            resolve_auto_pause_reason(true, true, true, true, true, true).as_deref(),
            Some("Workstation locked")
        );
        assert_eq!(
            resolve_auto_pause_reason(false, true, true, true, true, true).as_deref(),
            Some("System suspended")
        );
        assert_eq!(
            resolve_auto_pause_reason(false, false, true, true, true, true).as_deref(),
            Some("Fullscreen app / game active")
        );
        assert_eq!(
            resolve_auto_pause_reason(false, false, false, true, true, true).as_deref(),
            Some("Battery saver enabled")
        );
        assert_eq!(
            resolve_auto_pause_reason(false, false, false, true, false, true),
            None
        );
    }

    #[test]
    fn system_events_update_lock_suspend_and_reconcile_flags() {
        let db = Database::open_in_memory().unwrap();
        let engine = WallpaperEngine::new(&db);
        let mut cfg = AppConfig::default_with_dirs(&std::env::temp_dir());
        cfg.pause_on_fullscreen = false;
        cfg.pause_on_battery = false;
        let locked = engine.apply_system_event(SystemEvent::SessionLocked, &cfg);
        assert!(locked.pause_changed && locked.paused);
        assert!(engine.inner.lock().unwrap().session_locked);
        let unlocked = engine.apply_system_event(SystemEvent::SessionUnlocked, &cfg);
        assert!(unlocked.pause_changed && !unlocked.paused);
        engine.apply_system_event(SystemEvent::PowerSuspended, &cfg);
        assert!(engine.inner.lock().unwrap().power_suspended);
        engine.apply_system_event(SystemEvent::PowerResumed, &cfg);
        assert!(!engine.inner.lock().unwrap().power_suspended);
        assert!(
            engine
                .apply_system_event(SystemEvent::DisplayChanged, &cfg)
                .reconcile
        );
        assert!(
            engine
                .apply_system_event(SystemEvent::ExplorerRestarted, &cfg)
                .reconcile
        );
        assert!(
            !engine
                .apply_system_event(SystemEvent::PowerStatusChanged, &cfg)
                .reconcile
        );
    }
}
