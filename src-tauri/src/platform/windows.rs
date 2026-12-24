use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{GetLastError, SetLastError, BOOL, HWND, LPARAM, RECT, TRUE};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayDevicesW, EnumDisplayMonitors, EnumDisplaySettingsW, GetMonitorInfoW, DEVMODEW,
    DISPLAY_DEVICEW, ENUM_CURRENT_SETTINGS, HDC, HMONITOR, MONITORINFOEXW,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyW, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ,
};
use windows_sys::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, EnumWindows, FindWindowExW, FindWindowW, GetClassNameW, GetForegroundWindow,
    GetParent, GetSystemMetrics, GetWindowLongW, GetWindowRect, IsWindow, IsWindowVisible,
    SendMessageTimeoutW, SetParent, SetWindowLongW, SetWindowPos, ShowWindow,
    SystemParametersInfoW, GWL_EXSTYLE, GWL_STYLE, HWND_BOTTOM, HWND_TOP, MONITORINFOF_PRIMARY,
    SMTO_NORMAL, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_GETDESKWALLPAPER, SPI_SETDESKWALLPAPER,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, WS_BORDER, WS_CAPTION,
    WS_CHILD, WS_CLIPSIBLINGS, WS_DLGFRAME, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
    WS_THICKFRAME, WS_VISIBLE,
};

pub fn enable_per_monitor_dpi_awareness() {
    let user32_name = to_wide("user32.dll");
    let function_name = b"SetProcessDpiAwarenessContext\0";
    unsafe {
        let mut module = GetModuleHandleW(user32_name.as_ptr());
        if module.is_null() {
            module = LoadLibraryW(user32_name.as_ptr());
        }
        if module.is_null() {
            tracing::warn!("Unable to load user32.dll for per-monitor DPI awareness");
            return;
        }
        let Some(proc) = GetProcAddress(module, function_name.as_ptr()) else {
            tracing::warn!("SetProcessDpiAwarenessContext is unavailable");
            return;
        };
        let set_awareness: unsafe extern "system" fn(*mut std::ffi::c_void) -> i32 =
            std::mem::transmute(proc);
        if set_awareness((-4isize) as *mut std::ffi::c_void) != 0 {
            tracing::info!("Enabled Per-Monitor V2 DPI awareness");
        } else {
            tracing::warn!("Failed to enable Per-Monitor V2 DPI awareness");
        }
    }
}

pub fn compute_workerw_relative_rect(
    monitor_x: i32,
    monitor_y: i32,
    width: u32,
    height: u32,
    workerw_left: i32,
    workerw_top: i32,
) -> (i32, i32, i32, i32) {
    (
        monitor_x.saturating_sub(workerw_left),
        monitor_y.saturating_sub(workerw_top),
        width.max(1) as i32,
        height.max(1) as i32,
    )
}

use super::{classify_aspect_ratio, recommend_quality_for_resolution, DetectedMonitor, FitMode};
use crate::error::{VistaraError, VistaraResult};

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

pub fn fit_mode_registry_values(fit: FitMode) -> (&'static str, &'static str) {
    // (WallpaperStyle, TileWallpaper)
    match fit {
        FitMode::Fill => ("10", "0"),
        FitMode::Fit => ("6", "0"),
        FitMode::Stretch => ("2", "0"),
        FitMode::Center => ("0", "0"),
        FitMode::Span => ("22", "0"),
    }
}

pub fn apply_windows_gpu_preference(pref: &str) -> VistaraResult<String> {
    let exe = std::env::current_exe().map_err(|e| VistaraError::Platform(e.to_string()))?;
    let value = super::gpu_preference_registry_value(pref);
    let subkey = to_wide("Software\\Microsoft\\DirectX\\UserGpuPreferences");
    let name = to_wide(&exe.to_string_lossy());
    let data = to_wide(value);
    unsafe {
        let mut key: HKEY = null_mut();
        let status = RegCreateKeyW(HKEY_CURRENT_USER, subkey.as_ptr(), &mut key);
        if status != 0 {
            return Err(VistaraError::Platform(format!(
                "Unable to open GPU preference registry key: {status}"
            )));
        }
        let status = RegSetValueExW(
            key,
            name.as_ptr(),
            0,
            REG_SZ,
            data.as_ptr() as *const u8,
            (data.len() * 2) as u32,
        );
        RegCloseKey(key);
        if status != 0 {
            return Err(VistaraError::Platform(format!(
                "Unable to set GPU preference: {status}"
            )));
        }
    }
    Ok(value.to_string())
}

pub fn pick_local_wallpaper_file() -> Option<String> {
    use windows::core::PWSTR;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};
    unsafe {
        let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let value = (|| {
            let dialog =
                CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
                    .ok()?;
            dialog.Show(None).ok()?;
            let result = dialog.GetResult().ok()?;
            let path: PWSTR = result.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let value = path.to_string().ok();
            CoTaskMemFree(Some(path.0 as *const _));
            value
        })();
        if initialized {
            CoUninitialize();
        }
        value
    }
}

unsafe extern "system" fn monitor_enum_proc(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let list = &mut *(lparam as *mut Vec<DetectedMonitor>);
    let mut info: MONITORINFOEXW = std::mem::zeroed();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;

    if GetMonitorInfoW(hmonitor, &mut info as *mut MONITORINFOEXW as *mut _) != 0 {
        let rc = info.monitorInfo.rcMonitor;
        let width = (rc.right - rc.left).max(1) as u32;
        let height = (rc.bottom - rc.top).max(1) as u32;
        let is_primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;
        let device_name = from_wide(&info.szDevice);

        let mut devmode: DEVMODEW = std::mem::zeroed();
        devmode.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        let mut refresh_hz = 60u32;
        if EnumDisplaySettingsW(info.szDevice.as_ptr(), ENUM_CURRENT_SETTINGS, &mut devmode) != 0
            && devmode.dmDisplayFrequency > 1
        {
            refresh_hz = devmode.dmDisplayFrequency;
        }

        let clean_dev = device_name.trim_start_matches("\\\\.\\");
        let id = stable_monitor_id(clean_dev);
        let idx = list.len() + 1;
        let label = if is_primary {
            format!("Display {idx} · Primary ({clean_dev})")
        } else {
            format!("Display {idx} ({clean_dev})")
        };

        list.push(DetectedMonitor {
            id,
            name: label,
            x: rc.left,
            y: rc.top,
            width,
            height,
            refresh_hz,
            is_primary,
            aspect_ratio: classify_aspect_ratio(width, height),
            recommended_quality: recommend_quality_for_resolution(width, height),
        });
    }
    TRUE
}

pub fn enumerate_monitors() -> Vec<DetectedMonitor> {
    let mut list: Vec<DetectedMonitor> = Vec::new();
    unsafe {
        let ptr = &mut list as *mut Vec<DetectedMonitor> as LPARAM;
        EnumDisplayMonitors(null_mut(), null(), Some(monitor_enum_proc), ptr);
    }
    list.sort_by_key(|m| (!m.is_primary, m.x, m.y));
    list
}

fn write_hkcu_string(subkey: &str, name: &str, value: &str) -> VistaraResult<()> {
    let subkey_w = to_wide(subkey);
    let name_w = to_wide(name);
    let val_w = to_wide(value);
    unsafe {
        let mut hkey: HKEY = null_mut();
        let rc = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey_w.as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        );
        if rc != 0 {
            return Err(VistaraError::Platform(format!(
                "RegOpenKeyExW({subkey}) failed with code {rc}"
            )));
        }
        let byte_len = (val_w.len() * std::mem::size_of::<u16>()) as u32;
        let set_rc = RegSetValueExW(
            hkey,
            name_w.as_ptr(),
            0,
            REG_SZ,
            val_w.as_ptr() as *const u8,
            byte_len,
        );
        RegCloseKey(hkey);
        if set_rc != 0 {
            return Err(VistaraError::Platform(format!(
                "RegSetValueExW({name}) failed with code {set_rc}"
            )));
        }
    }
    Ok(())
}

pub fn apply_static_wallpaper(
    source_path: &Path,
    cache_dir: &Path,
    fit_mode: FitMode,
    target_size: Option<(u32, u32)>,
) -> VistaraResult<()> {
    let mut img = image::open(source_path)?;
    if let Some((width, height)) = target_size {
        img = downscale_to_fit(img, width, height);
    }
    std::fs::create_dir_all(cache_dir)?;
    let normalized = cache_dir.join("active-static-wallpaper.png");
    img.save_with_format(&normalized, image::ImageFormat::Png)?;

    let (style, tile) = fit_mode_registry_values(fit_mode);
    write_hkcu_string("Control Panel\\Desktop", "WallpaperStyle", style)?;
    write_hkcu_string("Control Panel\\Desktop", "TileWallpaper", tile)?;

    let path_str = normalized.to_string_lossy();
    let path_w = to_wide(&path_str);
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            path_w.as_ptr() as *mut _,
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    };
    if ok == 0 {
        return Err(VistaraError::Platform(
            "SystemParametersInfoW(SPI_SETDESKWALLPAPER) failed".into(),
        ));
    }
    Ok(())
}

pub fn get_current_static_wallpaper_path() -> Option<String> {
    let mut buffer = vec![0u16; 32768];
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buffer.len() as u32,
            buffer.as_mut_ptr() as *mut _,
            0,
        )
    };
    if ok == 0 {
        return None;
    }
    let end = buffer
        .iter()
        .position(|value| *value == 0)
        .unwrap_or(buffer.len());
    if end == 0 {
        None
    } else {
        Some(String::from_utf16_lossy(&buffer[..end]))
    }
}

pub fn get_monitor_static_wallpaper_path(monitor_rect: (i32, i32, u32, u32)) -> Option<String> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper};
    let (x, y, width, height) = monitor_rect;
    unsafe {
        let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let result = (|| {
            let wallpaper =
                CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL)
                    .ok()?;
            for i in 0..wallpaper.GetMonitorDevicePathCount().ok()? {
                let monitor = wallpaper.GetMonitorDevicePathAt(i).ok()?;
                let rect = match wallpaper.GetMonitorRECT(PCWSTR(monitor.0)) {
                    Ok(rect) => rect,
                    Err(_) => {
                        CoTaskMemFree(Some(monitor.0 as _));
                        continue;
                    }
                };
                let matched = rect.left == x
                    && rect.top == y
                    && (rect.right - rect.left) as u32 == width
                    && (rect.bottom - rect.top) as u32 == height;
                if matched {
                    let path = match wallpaper.GetWallpaper(PCWSTR(monitor.0)) {
                        Ok(path) => path,
                        Err(_) => {
                            CoTaskMemFree(Some(monitor.0 as _));
                            return None;
                        }
                    };
                    let value = path.to_string().ok();
                    CoTaskMemFree(Some(path.0 as _));
                    CoTaskMemFree(Some(monitor.0 as _));
                    return value;
                }
                CoTaskMemFree(Some(monitor.0 as _));
            }
            None
        })();
        if initialized {
            CoUninitialize();
        }
        result
    }
}

pub fn restore_monitor_static_wallpaper(
    monitor_rect: (i32, i32, u32, u32),
    previous_path: Option<&str>,
) -> VistaraResult<()> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper};
    let fallback = std::env::var_os("SystemRoot")
        .map(|root| Path::new(&root).join("Web\\Wallpaper\\Windows\\img0.jpg"));
    let path = previous_path
        .map(Path::new)
        .filter(|p| p.is_file())
        .map(|p| p.to_path_buf())
        .or_else(|| fallback.filter(|p| p.is_file()))
        .ok_or_else(|| {
            VistaraError::NotFound("No valid previous or fallback wallpaper file".into())
        })?;
    let (x, y, width, height) = monitor_rect;
    unsafe {
        let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let result = (|| -> VistaraResult<()> {
            let wallpaper =
                CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL)
                    .map_err(|e| {
                        VistaraError::Platform(format!("Create IDesktopWallpaper: {e}"))
                    })?;
            for i in 0..wallpaper
                .GetMonitorDevicePathCount()
                .map_err(|e| VistaraError::Platform(e.to_string()))?
            {
                let monitor = wallpaper
                    .GetMonitorDevicePathAt(i)
                    .map_err(|e| VistaraError::Platform(e.to_string()))?;
                let rect_result = wallpaper.GetMonitorRECT(PCWSTR(monitor.0));
                let rect = match rect_result {
                    Ok(rect) => rect,
                    Err(e) => {
                        CoTaskMemFree(Some(monitor.0 as _));
                        return Err(VistaraError::Platform(e.to_string()));
                    }
                };
                if rect.left == x
                    && rect.top == y
                    && (rect.right - rect.left) as u32 == width
                    && (rect.bottom - rect.top) as u32 == height
                {
                    let wide = to_wide(&path.to_string_lossy());
                    let set_result =
                        wallpaper.SetWallpaper(PCWSTR(monitor.0), PCWSTR(wide.as_ptr()));
                    CoTaskMemFree(Some(monitor.0 as _));
                    set_result.map_err(|e| {
                        VistaraError::Platform(format!("SetWallpaper for monitor: {e}"))
                    })?;
                    return Ok(());
                }
                CoTaskMemFree(Some(monitor.0 as _));
            }
            Err(VistaraError::NotFound(
                "Target monitor not found in IDesktopWallpaper".into(),
            ))
        })();
        if initialized {
            CoUninitialize();
        }
        result
    }
}

pub fn restore_default_static_wallpaper(previous_path: Option<&str>) -> VistaraResult<()> {
    let fallback = std::env::var_os("SystemRoot")
        .map(|root| Path::new(&root).join("Web\\Wallpaper\\Windows\\img0.jpg"));
    let path = previous_path
        .map(Path::new)
        .filter(|path| path.is_file())
        .or_else(|| fallback.as_deref().filter(|path| path.is_file()));
    let wide = path
        .map(|path| to_wide(&path.to_string_lossy()))
        .unwrap_or_else(|| to_wide(""));
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            wide.as_ptr() as *mut _,
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    };
    if ok == 0 {
        return Err(VistaraError::Platform(
            "SystemParametersInfoW(SPI_SETDESKWALLPAPER) failed while restoring wallpaper".into(),
        ));
    }
    Ok(())
}

pub fn apply_static_wallpaper_for_monitor(
    source_path: &Path,
    cache_dir: &Path,
    fit_mode: FitMode,
    monitor_rect: Option<(i32, i32, u32, u32)>,
    target_size: Option<(u32, u32)>,
) -> VistaraResult<()> {
    // Normalize the source exactly as the legacy SPI path does.
    let mut img = image::open(source_path)?;
    if let Some((w, h)) = target_size {
        img = downscale_to_fit(img, w, h);
    }
    std::fs::create_dir_all(cache_dir)?;
    let normalized = cache_dir.join("active-static-wallpaper.png");
    img.save_with_format(&normalized, image::ImageFormat::Png)?;
    if let Some((x, y, w, h)) = monitor_rect {
        let _ = (x, y, w, h);
        use windows::core::PCWSTR;
        use windows::Win32::System::Com::{
            CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
            COINIT_APARTMENTTHREADED,
        };
        use windows::Win32::UI::Shell::{
            DesktopWallpaper, IDesktopWallpaper, DWPOS_CENTER, DWPOS_FILL, DWPOS_FIT, DWPOS_SPAN,
            DWPOS_STRETCH,
        };
        unsafe {
            let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let com = CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL);
            if let Ok(wallpaper) = com {
                let count = wallpaper.GetMonitorDevicePathCount().unwrap_or(0);
                let mut matched = None;
                for i in 0..count {
                    if let Ok(path) = wallpaper.GetMonitorDevicePathAt(i) {
                        let rect_result = wallpaper.GetMonitorRECT(PCWSTR(path.0));
                        if let Ok(rect) = rect_result {
                            let r = rect;
                            if r.left == x
                                && r.top == y
                                && (r.right - r.left) as u32 == w
                                && (r.bottom - r.top) as u32 == h
                            {
                                matched = Some(path.0);
                                break;
                            }
                        }
                        CoTaskMemFree(Some(path.0 as _));
                    }
                }
                if let Some(path) = matched {
                    let image = to_wide(&normalized.to_string_lossy());
                    let pos = match fit_mode {
                        FitMode::Fill => DWPOS_FILL,
                        FitMode::Fit => DWPOS_FIT,
                        FitMode::Stretch => DWPOS_STRETCH,
                        FitMode::Center => DWPOS_CENTER,
                        FitMode::Span => DWPOS_SPAN,
                    };
                    if wallpaper
                        .SetWallpaper(PCWSTR(path), PCWSTR(image.as_ptr()))
                        .is_ok()
                        && wallpaper.SetPosition(pos).is_ok()
                    {
                        CoTaskMemFree(Some(path as _));
                        if initialized {
                            CoUninitialize();
                        }
                        return Ok(());
                    }
                    CoTaskMemFree(Some(path as _));
                }
            }
            if initialized {
                CoUninitialize();
            }
        }
    }
    // COM unavailable or no target rectangle: retain reliable legacy behavior only for global apply.
    if monitor_rect.is_some() {
        return Err(VistaraError::Platform(
            "Unable to apply static wallpaper per-monitor via IDesktopWallpaper".into(),
        ));
    }
    apply_static_wallpaper(&normalized, cache_dir, fit_mode, None)
}

pub fn detect_gpu_adapter_name() -> String {
    unsafe {
        let mut index = 0;
        loop {
            let mut dev: DISPLAY_DEVICEW = std::mem::zeroed();
            dev.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
            if EnumDisplayDevicesW(null(), index, &mut dev, 0) == 0 {
                break;
            }
            let name = from_wide(&dev.DeviceString);
            if !name.trim().is_empty() {
                return name;
            }
            index += 1;
        }
    }
    "Unknown".into()
}

pub fn probe_renderer_capabilities() -> super::RendererCapabilities {
    let exe = std::env::current_exe().ok();
    let adjacent = exe
        .as_ref()
        .and_then(|p| p.parent())
        .map(|p| p.join("libmpv-2.dll").exists() || p.join("mpv-2.dll").exists())
        .unwrap_or(false);
    let in_path = std::env::var_os("PATH")
        .map(|v| {
            std::env::split_paths(&v)
                .any(|p| p.join("libmpv-2.dll").exists() || p.join("mpv-2.dll").exists())
        })
        .unwrap_or(false);
    super::RendererCapabilities {
        active_live_backend: "d3d11-media-foundation-zero-copy (cpu-gdi + webview2 fallback)"
            .into(),
        static_backend: "IDesktopWallpaper".into(),
        gpu_adapter: detect_gpu_adapter_name(),
        libmpv_available: adjacent || in_path,
        wgpu_ready: false,
        per_monitor_static_supported: true,
    }
}

pub fn is_on_battery() -> bool {
    unsafe {
        let mut s: SYSTEM_POWER_STATUS = std::mem::zeroed();
        GetSystemPowerStatus(&mut s) != 0 && s.ACLineStatus == 0
    }
}

fn stable_monitor_id(device_name: &str) -> String {
    let safe: String = device_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase()
            } else {
                '-'
            }
        })
        .collect();
    format!("display-{}", safe.trim_matches('-'))
}

fn downscale_to_fit(
    img: image::DynamicImage,
    max_width: u32,
    max_height: u32,
) -> image::DynamicImage {
    let (width, height) = (img.width(), img.height());
    if max_width == 0 || max_height == 0 || (width <= max_width && height <= max_height) {
        return img;
    }
    let scale = (max_width as f64 / width as f64)
        .min(max_height as f64 / height as f64)
        .min(1.0);
    let new_width = ((width as f64 * scale).round() as u32).max(1);
    let new_height = ((height as f64 * scale).round() as u32).max(1);
    img.resize_exact(new_width, new_height, image::imageops::FilterType::Lanczos3)
}

pub fn is_window_valid(hwnd_raw: isize) -> bool {
    let hwnd = hwnd_raw as HWND;
    !hwnd.is_null() && unsafe { IsWindow(hwnd) != 0 }
}

pub fn get_current_workerw() -> Option<isize> {
    find_or_spawn_workerw().ok().map(|hwnd| hwnd as isize)
}

pub fn reposition_live_hwnd(
    hwnd_raw: isize,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) -> VistaraResult<()> {
    let hwnd = hwnd_raw as HWND;
    if !is_window_valid(hwnd_raw) {
        return Err(VistaraError::Platform("Invalid live host HWND".into()));
    }
    let workerw = find_or_spawn_workerw()?;
    let (ww_left, ww_top) = unsafe {
        let mut rect: RECT = std::mem::zeroed();
        if GetWindowRect(workerw, &mut rect) != 0 {
            (rect.left, rect.top)
        } else {
            (
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
            )
        }
    };
    let (rel_x, rel_y, width, height) =
        compute_workerw_relative_rect(x, y, width, height, ww_left, ww_top);
    if unsafe {
        SetWindowPos(
            hwnd,
            HWND_BOTTOM,
            rel_x,
            rel_y,
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOZORDER,
        )
    } == 0
    {
        return Err(VistaraError::Platform(
            "SetWindowPos(WorkerW) failed".into(),
        ));
    }
    Ok(())
}

pub fn detect_session_locked() -> bool {
    unsafe {
        let mut state: i32 = 0;
        SHQueryUserNotificationState(&mut state as *mut _ as *mut _) == 0
            && state == QUNS_NOT_PRESENT
    }
}

unsafe extern "system" fn find_workerw_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let def_view_name = to_wide("SHELLDLL_DefView");
    let worker_name = to_wide("WorkerW");
    let shell_view = FindWindowExW(hwnd, null_mut(), def_view_name.as_ptr(), null());
    if !shell_view.is_null() {
        let workerw = FindWindowExW(null_mut(), hwnd, worker_name.as_ptr(), null());
        if !workerw.is_null() {
            let out = &mut *(lparam as *mut HWND);
            *out = workerw;
            return 0;
        }
    }
    TRUE
}

pub fn find_or_spawn_workerw() -> VistaraResult<HWND> {
    let progman_name = to_wide("Progman");
    unsafe {
        let progman = FindWindowW(progman_name.as_ptr(), null());
        if progman.is_null() {
            return Err(VistaraError::Platform(
                "Could not locate Progman window".into(),
            ));
        }
        let mut result: usize = 0;
        SendMessageTimeoutW(progman, 0x052C, 0xD, 0x1, SMTO_NORMAL, 1000, &mut result);

        let mut workerw: HWND = null_mut();
        let ptr = &mut workerw as *mut HWND as LPARAM;
        EnumWindows(Some(find_workerw_proc), ptr);

        if !workerw.is_null() {
            return Ok(workerw);
        }
        let child = FindWindowExW(progman, null_mut(), to_wide("WorkerW").as_ptr(), null());
        if !child.is_null() {
            return Ok(child);
        }
        Ok(progman)
    }
}

pub fn attach_window_to_desktop(
    hwnd_raw: isize,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) -> VistaraResult<()> {
    let hwnd = hwnd_raw as HWND;
    if hwnd.is_null() || unsafe { IsWindow(hwnd) } == 0 {
        return Err(VistaraError::Platform("Invalid live host HWND".into()));
    }
    let workerw = find_or_spawn_workerw()?;

    unsafe {
        let style = GetWindowLongW(hwnd, GWL_STYLE);
        let new_style = style
            & !(WS_CAPTION as i32)
            & !(WS_THICKFRAME as i32)
            & !(WS_POPUP as i32)
            & !(WS_BORDER as i32)
            & !(WS_DLGFRAME as i32)
            | (WS_CHILD as i32)
            | (WS_VISIBLE as i32)
            | (WS_CLIPSIBLINGS as i32);
        SetWindowLongW(hwnd, GWL_STYLE, new_style);

        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE);
        SetWindowLongW(
            hwnd,
            GWL_EXSTYLE,
            ex_style | (WS_EX_TOOLWINDOW as i32) | (WS_EX_NOACTIVATE as i32),
        );

        SetLastError(0);
        let prev = SetParent(hwnd, workerw);
        let err = GetLastError();
        if (prev.is_null() && err != 0) || GetParent(hwnd) != workerw {
            return Err(VistaraError::Platform("SetParent(WorkerW) failed".into()));
        }

        let (ww_left, ww_top) = {
            let mut rect: RECT = std::mem::zeroed();
            if GetWindowRect(workerw, &mut rect) != 0 {
                (rect.left, rect.top)
            } else {
                (
                    GetSystemMetrics(SM_XVIRTUALSCREEN),
                    GetSystemMetrics(SM_YVIRTUALSCREEN),
                )
            }
        };
        let (rel_x, rel_y, width, height) =
            compute_workerw_relative_rect(x, y, width, height, ww_left, ww_top);

        let progman_name = to_wide("Progman");
        let progman = FindWindowW(progman_name.as_ptr(), null());
        let def_view = to_wide("SHELLDLL_DefView");
        let insert_after = if workerw == progman {
            let shell = FindWindowExW(workerw, null_mut(), def_view.as_ptr(), null());
            if shell.is_null() {
                HWND_TOP
            } else {
                shell
            }
        } else {
            HWND_TOP
        };
        if SetWindowPos(
            hwnd,
            insert_after,
            rel_x,
            rel_y,
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
        ) == 0
        {
            return Err(VistaraError::Platform(
                "SetWindowPos(WorkerW) failed".into(),
            ));
        }
        tracing::info!(hwnd = hwnd_raw, workerw = ?workerw, rel_x, rel_y, width, height, "Attached live host to desktop");
    }
    Ok(())
}

pub fn destroy_live_hwnd(hwnd_raw: isize) {
    if is_window_valid(hwnd_raw) {
        let hwnd = hwnd_raw as HWND;
        unsafe {
            ShowWindow(hwnd, SW_HIDE);
            SetParent(hwnd, null_mut());
            DestroyWindow(hwnd);
        }
    }
}

#[cfg(test)]
mod workerw_rect_tests {
    use super::compute_workerw_relative_rect;

    #[test]
    fn positive_coordinates_are_relative_to_workerw() {
        assert_eq!(
            compute_workerw_relative_rect(300, 200, 800, 600, 100, 50),
            (200, 150, 800, 600)
        );
    }

    #[test]
    fn negative_coordinates_left_and_above_primary_are_preserved() {
        assert_eq!(
            compute_workerw_relative_rect(-1920, -160, 1920, 1080, 0, 0),
            (-1920, -160, 1920, 1080)
        );
    }

    #[test]
    fn mixed_dpi_physical_rectangles_are_preserved() {
        assert_eq!(
            compute_workerw_relative_rect(0, 0, 2560, 1600, 0, 0),
            (0, 0, 2560, 1600)
        );
        assert_eq!(
            compute_workerw_relative_rect(2560, 0, 1920, 1080, 0, 0),
            (2560, 0, 1920, 1080)
        );
    }
}

pub fn detach_window_from_desktop(hwnd_raw: isize) {
    let hwnd = hwnd_raw as HWND;
    if !hwnd.is_null() {
        unsafe {
            SetParent(hwnd, null_mut());
        }
    }
}

pub fn detect_fullscreen_app() -> bool {
    unsafe {
        let mut state: i32 = 0;
        if SHQueryUserNotificationState(&mut state as *mut _ as *mut _) == 0
            && (state == QUNS_BUSY || state == QUNS_RUNNING_D3D_FULL_SCREEN)
        {
            return true;
        }

        let fg = GetForegroundWindow();
        if fg.is_null() || IsWindowVisible(fg) == 0 {
            return false;
        }

        let mut cls_buf = [0u16; 64];
        let len = GetClassNameW(fg, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
        if len > 0 {
            let cls = from_wide(&cls_buf[..len as usize]);
            if cls == "Progman" || cls == "WorkerW" || cls == "Shell_TrayWnd" {
                return false;
            }
        }

        let mut rc: RECT = std::mem::zeroed();
        if GetWindowRect(fg, &mut rc) != 0 {
            let sw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
            let sh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;
            // Fullscreen coverage heuristic (only when covering primary/virtual bounds)
            if sw > 0 && sh > 0 && w >= sw && h >= sh {
                return true;
            }
        }
    }
    false
}

pub fn detect_battery_saver() -> bool {
    unsafe {
        let mut status: SYSTEM_POWER_STATUS = std::mem::zeroed();
        if GetSystemPowerStatus(&mut status) != 0 {
            // ACLineStatus == 0 (on battery) and SystemStatusFlag == 1 (battery saver on)
            return status.ACLineStatus == 0 && status.SystemStatusFlag == 1;
        }
    }
    false
}

pub fn set_windows_startup(enabled: bool) -> VistaraResult<()> {
    let subkey = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    if enabled {
        let exe = std::env::current_exe()?;
        let cmd = format!("\"{}\" --minimized", exe.to_string_lossy());
        write_hkcu_string(subkey, "Vistara", &cmd)
    } else {
        let subkey_w = to_wide(subkey);
        let name_w = to_wide("Vistara");
        unsafe {
            let mut hkey: HKEY = null_mut();
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey_w.as_ptr(),
                0,
                KEY_SET_VALUE,
                &mut hkey,
            ) == 0
            {
                RegDeleteValueW(hkey, name_w.as_ptr());
                RegCloseKey(hkey);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_mode_maps_to_windows_registry_styles() {
        assert_eq!(fit_mode_registry_values(FitMode::Fill), ("10", "0"));
        assert_eq!(fit_mode_registry_values(FitMode::Fit), ("6", "0"));
        assert_eq!(fit_mode_registry_values(FitMode::Stretch), ("2", "0"));
        assert_eq!(fit_mode_registry_values(FitMode::Center), ("0", "0"));
        assert_eq!(fit_mode_registry_values(FitMode::Span), ("22", "0"));
    }

    #[test]
    fn gpu_preference_values_are_stable() {
        assert_eq!(
            super::super::gpu_preference_registry_value("auto"),
            "GpuPreference=0;"
        );
        assert_eq!(
            super::super::gpu_preference_registry_value("integrated"),
            "GpuPreference=1;"
        );
        assert_eq!(
            super::super::gpu_preference_registry_value("dedicated"),
            "GpuPreference=2;"
        );
    }

    #[test]
    fn monitor_ids_are_stable_from_device_names() {
        assert_eq!(stable_monitor_id("\\\\.\\DISPLAY1"), "display-DISPLAY1");
        assert_eq!(stable_monitor_id("DISPLAY2"), "display-DISPLAY2");
    }

    #[test]
    fn downscaling_never_upscales() {
        let img = image::DynamicImage::new_rgba8(100, 50);
        let same = downscale_to_fit(img.clone(), 200, 200);
        assert_eq!((same.width(), same.height()), (100, 50));
        let smaller = downscale_to_fit(img, 40, 40);
        assert_eq!((smaller.width(), smaller.height()), (40, 20));
    }

    #[test]
    fn windows_monitor_enumeration_returns_at_least_one_display() {
        let monitors = enumerate_monitors();
        assert!(!monitors.is_empty());
        assert!(monitors[0].width > 0 && monitors[0].height > 0);
    }
}
