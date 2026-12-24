pub mod cpu_video;
#[cfg(windows)]
pub mod windows;
#[cfg(windows)]
pub mod windows_events;
pub use cpu_video::{
    compute_fit_rects, compute_frame_interval, is_mf_video_candidate, CpuVideoAttachRequest,
    CpuVideoDiagnostics, CpuVideoManager, DecodedFrame, PixelRect, PlaybackClock,
};
pub mod d3d11_video;
pub use d3d11_video::{D3D11VideoAttachRequest, D3D11VideoDiagnostics, D3D11VideoManager};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemEvent {
    DisplayChanged,
    ExplorerRestarted,
    SessionLocked,
    SessionUnlocked,
    PowerSuspended,
    PowerResumed,
    PowerStatusChanged,
}

pub struct SystemEventListenerHandle {
    #[cfg(windows)]
    inner: Option<windows_events::WindowsEventListener>,
}

pub fn enable_dpi_awareness() {
    #[cfg(windows)]
    windows::enable_per_monitor_dpi_awareness();
}

pub fn destroy_live_hwnd(hwnd: isize) {
    #[cfg(windows)]
    windows::destroy_live_hwnd(hwnd);
    #[cfg(not(windows))]
    let _ = hwnd;
}

impl SystemEventListenerHandle {
    pub fn shutdown(&mut self) {
        #[cfg(windows)]
        if let Some(mut listener) = self.inner.take() {
            listener.shutdown();
        }
    }
}
impl Drop for SystemEventListenerHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

pub fn spawn_system_event_listener() -> VistaraResult<(
    tokio::sync::mpsc::UnboundedReceiver<SystemEvent>,
    SystemEventListenerHandle,
)> {
    #[cfg(windows)]
    {
        let (rx, listener) = windows_events::spawn()?;
        Ok((
            rx,
            SystemEventListenerHandle {
                inner: Some(listener),
            },
        ))
    }
    #[cfg(not(windows))]
    {
        let (_tx, rx) = tokio::sync::mpsc::unbounded_channel();
        Ok((rx, SystemEventListenerHandle {}))
    }
}

use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::config::QualityTier;
use crate::error::VistaraResult;

pub fn gpu_preference_registry_value(pref: &str) -> &'static str {
    match pref {
        "integrated" => "GpuPreference=1;",
        "dedicated" => "GpuPreference=2;",
        _ => "GpuPreference=0;",
    }
}
pub fn apply_windows_gpu_preference(pref: &str) -> VistaraResult<String> {
    #[cfg(windows)]
    {
        windows::apply_windows_gpu_preference(pref)
    }
    #[cfg(not(windows))]
    {
        let _ = pref;
        Ok("GPU preference registry is only available on Windows".into())
    }
}
pub fn pick_local_wallpaper_file() -> Option<String> {
    #[cfg(windows)]
    {
        windows::pick_local_wallpaper_file()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RendererCapabilities {
    pub active_live_backend: String,
    pub static_backend: String,
    pub gpu_adapter: String,
    pub libmpv_available: bool,
    pub wgpu_ready: bool,
    pub per_monitor_static_supported: bool,
}

pub fn detect_gpu_adapter_name() -> String {
    #[cfg(windows)]
    {
        windows::detect_gpu_adapter_name()
    }
    #[cfg(not(windows))]
    {
        "Unknown".into()
    }
}
pub fn probe_renderer_capabilities() -> RendererCapabilities {
    #[cfg(windows)]
    {
        windows::probe_renderer_capabilities()
    }
    #[cfg(not(windows))]
    {
        RendererCapabilities {
            active_live_backend: "webview".into(),
            static_backend: "system".into(),
            gpu_adapter: "Unknown".into(),
            libmpv_available: false,
            wgpu_ready: false,
            per_monitor_static_supported: false,
        }
    }
}
pub fn is_on_battery() -> bool {
    #[cfg(windows)]
    {
        windows::is_on_battery()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum FitMode {
    Fill,
    Fit,
    Stretch,
    Center,
    Span,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedMonitor {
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
}

pub fn classify_aspect_ratio(width: u32, height: u32) -> String {
    if height == 0 {
        return "16:9".to_string();
    }
    let ratio = width as f64 / height as f64;
    if ratio >= 3.2 {
        "32:9".to_string()
    } else if ratio >= 2.1 {
        "21:9".to_string()
    } else {
        "16:9".to_string()
    }
}

pub fn recommend_quality_for_resolution(width: u32, height: u32) -> QualityTier {
    if width >= 3440 || height >= 2000 {
        QualityTier::Q4K
    } else if width >= 2560 || height >= 1400 {
        QualityTier::Q2K
    } else {
        QualityTier::Live1080
    }
}

pub fn detect_monitors() -> Vec<DetectedMonitor> {
    #[cfg(windows)]
    {
        let list = windows::enumerate_monitors();
        if !list.is_empty() {
            return list;
        }
    }
    vec![DetectedMonitor {
        id: "display-1".to_string(),
        name: "Display 1 · Primary".to_string(),
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
        refresh_hz: 60,
        is_primary: true,
        aspect_ratio: "16:9".to_string(),
        recommended_quality: QualityTier::Live1080,
    }]
}

pub fn apply_static_wallpaper(
    source_path: &Path,
    cache_dir: &Path,
    fit_mode: FitMode,
    target_size: Option<(u32, u32)>,
) -> VistaraResult<()> {
    #[cfg(windows)]
    {
        windows::apply_static_wallpaper(source_path, cache_dir, fit_mode, target_size)
    }
    #[cfg(not(windows))]
    {
        let _ = (source_path, cache_dir, fit_mode, target_size);
        Ok(())
    }
}

pub fn get_current_static_wallpaper_path() -> Option<String> {
    #[cfg(windows)]
    {
        windows::get_current_static_wallpaper_path()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub fn get_monitor_static_wallpaper_path(monitor_rect: (i32, i32, u32, u32)) -> Option<String> {
    #[cfg(windows)]
    {
        windows::get_monitor_static_wallpaper_path(monitor_rect)
    }
    #[cfg(not(windows))]
    {
        let _ = monitor_rect;
        None
    }
}

pub fn restore_monitor_static_wallpaper(
    monitor_rect: (i32, i32, u32, u32),
    previous_path: Option<&str>,
) -> VistaraResult<()> {
    #[cfg(windows)]
    {
        windows::restore_monitor_static_wallpaper(monitor_rect, previous_path)
    }
    #[cfg(not(windows))]
    {
        let _ = (monitor_rect, previous_path);
        Ok(())
    }
}

pub fn restore_default_static_wallpaper(previous_path: Option<&str>) -> VistaraResult<()> {
    #[cfg(windows)]
    {
        windows::restore_default_static_wallpaper(previous_path)
    }
    #[cfg(not(windows))]
    {
        let _ = previous_path;
        Ok(())
    }
}

pub fn apply_static_wallpaper_for_monitor(
    source_path: &Path,
    cache_dir: &Path,
    fit_mode: FitMode,
    monitor_rect: Option<(i32, i32, u32, u32)>,
    target_size: Option<(u32, u32)>,
) -> VistaraResult<()> {
    #[cfg(windows)]
    {
        windows::apply_static_wallpaper_for_monitor(
            source_path,
            cache_dir,
            fit_mode,
            monitor_rect,
            target_size,
        )
    }
    #[cfg(not(windows))]
    {
        let _ = (source_path, cache_dir, fit_mode, monitor_rect, target_size);
        Ok(())
    }
}

pub fn is_session_locked() -> bool {
    #[cfg(windows)]
    {
        windows::detect_session_locked()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn is_window_valid(hwnd: isize) -> bool {
    #[cfg(windows)]
    {
        windows::is_window_valid(hwnd)
    }
    #[cfg(not(windows))]
    {
        hwnd != 0
    }
}

pub fn get_current_workerw() -> Option<isize> {
    #[cfg(windows)]
    {
        windows::get_current_workerw()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub fn reposition_live_hwnd(
    hwnd: isize,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) -> VistaraResult<()> {
    #[cfg(windows)]
    {
        windows::reposition_live_hwnd(hwnd, x, y, width, height)
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, x, y, width, height);
        Ok(())
    }
}

pub fn attach_live_hwnd(hwnd: isize, x: i32, y: i32, width: u32, height: u32) -> VistaraResult<()> {
    #[cfg(windows)]
    {
        windows::attach_window_to_desktop(hwnd, x, y, width, height)
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, x, y, width, height);
        Ok(())
    }
}

pub fn detach_live_hwnd(hwnd: isize) {
    #[cfg(windows)]
    {
        windows::detach_window_from_desktop(hwnd);
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
    }
}

pub fn is_fullscreen_or_game_active() -> bool {
    #[cfg(windows)]
    {
        windows::detect_fullscreen_app()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn is_battery_saver_active() -> bool {
    #[cfg(windows)]
    {
        windows::detect_battery_saver()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn set_launch_on_startup(enabled: bool) -> VistaraResult<()> {
    #[cfg(windows)]
    {
        windows::set_windows_startup(enabled)
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_recommendation_matches_resolution() {
        assert_eq!(
            recommend_quality_for_resolution(1920, 1080),
            QualityTier::Live1080
        );
        assert_eq!(
            recommend_quality_for_resolution(2560, 1440),
            QualityTier::Q2K
        );
        assert_eq!(
            recommend_quality_for_resolution(3840, 2160),
            QualityTier::Q4K
        );
        assert_eq!(
            recommend_quality_for_resolution(3440, 1440),
            QualityTier::Q4K
        );
    }

    #[test]
    fn aspect_ratio_classification() {
        assert_eq!(classify_aspect_ratio(1920, 1080), "16:9");
        assert_eq!(classify_aspect_ratio(3440, 1440), "21:9");
        assert_eq!(classify_aspect_ratio(5120, 1440), "32:9");
    }
}
