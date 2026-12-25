use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use super::FitMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Debug, Clone)]
pub struct DecodedFrame {
    pub width: u32,
    pub height: u32,
    pub top_down: bool,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct CpuVideoDiagnostics {
    pub generation: u64,
    pub monitor_id: String,
    pub wallpaper_id: String,
    pub hwnd: isize,
    pub actual_width: u32,
    pub actual_height: u32,
    pub actual_fps: f32,
    pub video_state: String,
    pub last_error: Option<String>,
}

pub type DiagCallback = Arc<dyn Fn(CpuVideoDiagnostics) + Send + Sync>;

pub struct CpuVideoAttachRequest<'a> {
    pub playback_speed: f32,
    pub generation: u64,
    pub monitor_id: &'a str,
    pub wallpaper_id: &'a str,
    pub path: &'a Path,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub fit_mode: FitMode,
    pub paused: bool,
    pub target_fps: u32,
    pub on_diag: DiagCallback,
}

/// Monotonic media clock used independently of presentation cadence.
#[derive(Debug, Clone)]
pub struct PlaybackClock {
    pub base_media_pts_100ns: i64,
    anchor: std::time::Instant,
    pub playback_speed: f32,
    pub paused: bool,
}

impl PlaybackClock {
    pub fn new(base_media_pts_100ns: i64, playback_speed: f32, paused: bool) -> Self {
        Self {
            base_media_pts_100ns,
            anchor: std::time::Instant::now(),
            playback_speed: playback_speed.clamp(0.25, 4.0),
            paused,
        }
    }
    pub fn media_pts_100ns(&self) -> i64 {
        if self.paused {
            self.base_media_pts_100ns
        } else {
            self.base_media_pts_100ns.saturating_add(
                (self.anchor.elapsed().as_secs_f64() * 10_000_000.0 * self.playback_speed as f64)
                    as i64,
            )
        }
    }
    pub fn reset(&mut self, pts: i64) {
        self.base_media_pts_100ns = pts;
        self.anchor = std::time::Instant::now();
    }
    pub fn set_paused(&mut self, paused: bool) {
        if paused != self.paused {
            self.base_media_pts_100ns = self.media_pts_100ns();
            self.anchor = std::time::Instant::now();
            self.paused = paused;
        }
    }
    pub fn set_speed(&mut self, speed: f32) {
        self.base_media_pts_100ns = self.media_pts_100ns();
        self.anchor = std::time::Instant::now();
        self.playback_speed = speed.clamp(0.25, 4.0);
    }
}

/// Strips Windows extended-length verbatim path prefixes (`\\?\`, `\\?\UNC\`)
/// that `fs::canonicalize` returns on Windows because `MFCreateSourceReaderFromURL`
/// rejects verbatim paths with `0x80070035` (`ERROR_BAD_NETPATH`).
pub fn normalize_mf_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        stripped.to_string()
    } else {
        raw.into_owned()
    }
}

/// Computes source crop and destination draw rectangles for Win32 `StretchDIBits`.
pub fn compute_fit_rects(
    src_w: i32,
    src_h: i32,
    dst_w: i32,
    dst_h: i32,
    fit_mode: FitMode,
) -> (PixelRect, PixelRect) {
    let sw = src_w.max(1);
    let sh = src_h.max(1);
    let dw = dst_w.max(1);
    let dh = dst_h.max(1);

    let full_src = PixelRect {
        x: 0,
        y: 0,
        w: sw,
        h: sh,
    };
    let full_dst = PixelRect {
        x: 0,
        y: 0,
        w: dw,
        h: dh,
    };

    match fit_mode {
        FitMode::Stretch | FitMode::Span => (full_src, full_dst),
        FitMode::Center => {
            let cw = sw.min(dw);
            let ch = sh.min(dh);
            let src = PixelRect {
                x: (sw - cw) / 2,
                y: (sh - ch) / 2,
                w: cw,
                h: ch,
            };
            let dst = PixelRect {
                x: (dw - cw) / 2,
                y: (dh - ch) / 2,
                w: cw,
                h: ch,
            };
            (src, dst)
        }
        FitMode::Fit => {
            let src_ar = sw as f64 / sh as f64;
            let dst_ar = dw as f64 / dh as f64;
            let (out_w, out_h) = if src_ar > dst_ar {
                (dw, ((dw as f64 / src_ar).round() as i32).max(1).min(dh))
            } else {
                (((dh as f64 * src_ar).round() as i32).max(1).min(dw), dh)
            };
            let dst = PixelRect {
                x: (dw - out_w) / 2,
                y: (dh - out_h) / 2,
                w: out_w,
                h: out_h,
            };
            (full_src, dst)
        }
        FitMode::Fill => {
            let src_ar = sw as f64 / sh as f64;
            let dst_ar = dw as f64 / dh as f64;
            let (crop_w, crop_h) = if src_ar > dst_ar {
                (((sh as f64 * dst_ar).round() as i32).max(1).min(sw), sh)
            } else {
                (sw, ((sw as f64 / dst_ar).round() as i32).max(1).min(sh))
            };
            let src = PixelRect {
                x: (sw - crop_w) / 2,
                y: (sh - crop_h) / 2,
                w: crop_w,
                h: crop_h,
            };
            (src, full_dst)
        }
    }
}

pub fn compute_frame_interval(fps: u32) -> Duration {
    Duration::from_secs_f64(1.0 / f64::from(fps.clamp(1, 240)))
}

#[derive(Debug, Clone)]
pub struct FramePacer {
    next_present_at: Option<std::time::Instant>,
    pub target_fps: u32,
}

impl FramePacer {
    pub fn new(target_fps: u32) -> Self {
        let target_fps = target_fps.clamp(1, 240);
        let _ = compute_frame_interval(target_fps);
        Self {
            next_present_at: None,
            target_fps,
        }
    }
    pub fn set_target_fps(&mut self, target_fps: u32) {
        let target_fps = target_fps.clamp(1, 240);
        if self.target_fps != target_fps {
            self.target_fps = target_fps;
            self.reset();
        }
    }
    pub fn reset(&mut self) {
        self.next_present_at = None;
    }
    pub fn sync_phase_from(&mut self, other: &FramePacer) {
        if self.target_fps == other.target_fps {
            self.next_present_at = other.next_present_at;
        }
    }
    pub fn should_present(&mut self, now: std::time::Instant) -> bool {
        let interval = compute_frame_interval(self.target_fps);
        let tolerance = (interval / 4).min(Duration::from_millis(4));
        let Some(next) = self.next_present_at else {
            self.next_present_at = Some(now + interval);
            return true;
        };
        if now + tolerance >= next {
            self.next_present_at = Some(if now > next + interval {
                now + interval
            } else {
                next + interval
            });
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod frame_pacer_sync_tests {
    use super::FramePacer;
    use std::time::{Duration, Instant};

    #[test]
    fn sync_phase_from_copies_matching_fps_and_ignores_mismatch() {
        let now = Instant::now();
        let mut source = FramePacer::new(30);
        assert!(source.should_present(now));

        let mut matching = FramePacer::new(30);
        matching.should_present(now + Duration::from_millis(3));
        matching.sync_phase_from(&source);
        assert!(!matching.should_present(now + Duration::from_millis(5)));

        let mut mismatched = FramePacer::new(60);
        mismatched.should_present(now + Duration::from_millis(3));
        let before = mismatched.clone();
        mismatched.sync_phase_from(&source);
        assert_eq!(mismatched.next_present_at, before.next_present_at);
    }
}

#[cfg(windows)]
pub struct HighResTimerGuard {
    module: isize,
    end: unsafe extern "system" fn(u32) -> u32,
}
#[cfg(not(windows))]
pub struct HighResTimerGuard;

impl HighResTimerGuard {
    pub fn new() -> Self {
        #[cfg(windows)]
        unsafe {
            use std::ffi::c_void;
            #[link(name = "kernel32")]
            extern "system" {
                fn LoadLibraryW(name: *const u16) -> isize;
                fn GetProcAddress(module: isize, name: *const u8) -> *mut c_void;
                fn FreeLibrary(module: isize) -> i32;
            }
            let name: Vec<u16> = "winmm.dll".encode_utf16().chain(Some(0)).collect();
            let module = LoadLibraryW(name.as_ptr());
            if module != 0 {
                let begin = GetProcAddress(module, c"timeBeginPeriod".as_ptr().cast());
                let end = GetProcAddress(module, c"timeEndPeriod".as_ptr().cast());
                if !begin.is_null() && !end.is_null() {
                    let begin: unsafe extern "system" fn(u32) -> u32 = std::mem::transmute(begin);
                    let end: unsafe extern "system" fn(u32) -> u32 = std::mem::transmute(end);
                    if begin(1) == 0 {
                        return Self { module, end };
                    }
                }
                FreeLibrary(module);
            }
            Self {
                module: 0,
                end: noop_timer_end,
            }
        }
        #[cfg(not(windows))]
        {
            Self
        }
    }
}
impl Default for HighResTimerGuard {
    fn default() -> Self {
        Self::new()
    }
}
#[cfg(windows)]
unsafe extern "system" fn noop_timer_end(_: u32) -> u32 {
    0
}
#[cfg(windows)]
impl Drop for HighResTimerGuard {
    fn drop(&mut self) {
        if self.module != 0 {
            unsafe {
                (self.end)(1);
                #[link(name = "kernel32")]
                extern "system" {
                    fn FreeLibrary(module: isize) -> i32;
                }
                FreeLibrary(self.module);
            }
        }
    }
}

pub(crate) fn unsubscribe_matching<T>(subs: &mut Vec<T>, matches_monitor: impl Fn(&T) -> bool) {
    subs.retain(|subscriber| !matches_monitor(subscriber));
}

pub fn is_mf_video_candidate(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "mp4" | "m4v" | "mov" | "wmv" | "avi" | "mkv"
            )
        })
        .unwrap_or(false)
}

#[cfg(test)]
mod playback_clock_tests {
    use super::PlaybackClock;
    #[test]
    fn playback_clock_speed_pause_loop_and_clamp() {
        let mut clock = PlaybackClock::new(100, 2.0, false);
        std::thread::sleep(std::time::Duration::from_millis(5));
        let moving = clock.media_pts_100ns();
        assert!(moving > 100);
        clock.set_paused(true);
        let frozen = clock.media_pts_100ns();
        std::thread::sleep(std::time::Duration::from_millis(5));
        assert_eq!(clock.media_pts_100ns(), frozen);
        clock.set_paused(false);
        std::thread::sleep(std::time::Duration::from_millis(5));
        assert!(clock.media_pts_100ns() > frozen);
        clock.reset(0);
        assert!(clock.media_pts_100ns() < 1_000_000);
        clock.set_speed(99.0);
        assert_eq!(clock.playback_speed, 4.0);
        clock.set_speed(0.0);
        assert_eq!(clock.playback_speed, 0.25);
    }
}

#[cfg(test)]
mod frame_pacer_tests {
    use super::FramePacer;
    use std::time::{Duration, Instant};

    #[test]
    fn simulated_60_fps_source_holds_caps_without_drift() {
        for fps in [15, 24, 30, 60] {
            let mut pacer = FramePacer::new(fps);
            let start = Instant::now();
            let mut totals = [0usize; 10];
            for tick in 0..600 {
                let now = start + Duration::from_nanos((tick * 1_000_000_000u64) / 60);
                if pacer.should_present(now) {
                    totals[(tick / 60) as usize] += 1;
                }
            }
            for count in totals {
                assert!(
                    (count as i32 - fps as i32).abs() <= 1,
                    "{fps} FPS produced {count} frames in a simulated second"
                );
            }
        }
    }

    #[test]
    fn early_frame_inside_tolerance_uses_current_slot() {
        let mut pacer = FramePacer::new(30);
        let start = Instant::now();
        assert!(pacer.should_present(start));
        assert!(pacer.should_present(start + Duration::from_millis(32)));
    }

    #[test]
    fn reset_and_long_stall_do_not_catch_up_in_a_burst() {
        let mut pacer = FramePacer::new(30);
        let start = Instant::now();
        assert!(pacer.should_present(start));
        pacer.reset();
        assert!(pacer.should_present(start + Duration::from_secs(10)));
        assert!(!pacer.should_present(start + Duration::from_secs(10) + Duration::from_millis(1)));
        assert!(pacer.should_present(start + Duration::from_secs(11)));
    }
}

#[cfg(test)]
#[derive(Debug, Default)]
struct StreamSubscriberSummary {
    count: usize,
    any_unpaused: bool,
    max_fps: u32,
}

#[cfg(test)]
fn summarize_subscribers<'a>(
    subs: impl Iterator<Item = (&'a bool, &'a u32)>,
) -> StreamSubscriberSummary {
    let mut summary = StreamSubscriberSummary::default();
    for (&paused, &fps) in subs {
        summary.count += 1;
        if !paused {
            summary.any_unpaused = true;
            summary.max_fps = summary.max_fps.max(fps.clamp(15, 144));
        }
    }
    summary
}

#[cfg(windows)]
mod win_impl {
    use std::collections::HashMap;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{mpsc, Arc, Condvar, Mutex};
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};

    use windows::core::{GUID, HSTRING, PROPVARIANT};
    use windows::Win32::Media::MediaFoundation::{
        IMFAttributes, IMFMediaBuffer, IMFSample, IMFSourceReader, MFCreateAttributes,
        MFCreateMediaType, MFCreateSourceReaderFromURL, MFMediaType_Video, MFShutdown, MFStartup,
        MFVideoFormat_RGB32, MFSTARTUP_NOSOCKET, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_SIZE,
        MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS,
        MF_SOURCE_READERF_ENDOFSTREAM, MF_SOURCE_READER_ALL_STREAMS, MF_SOURCE_READER_DISABLE_DXVA,
        MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_VERSION,
    };
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, InvalidateRect,
        SetStretchBltMode, StretchDIBits, UpdateWindow, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        DIB_RGB_COLORS, HALFTONE, PAINTSTRUCT, SRCCOPY,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect,
        GetWindowLongPtrW, PostMessageW, RegisterClassW, SetLayeredWindowAttributes,
        SetWindowLongPtrW, TranslateMessage, CREATESTRUCTW, CW_USEDEFAULT, GWLP_USERDATA,
        LWA_ALPHA, MSG, WM_APP, WM_CLOSE, WM_CREATE, WM_DESTROY, WM_ERASEBKGND, WM_PAINT,
        WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
    };

    use super::{
        compute_fit_rects, compute_frame_interval, unsubscribe_matching, CpuVideoAttachRequest,
        CpuVideoDiagnostics, DecodedFrame, DiagCallback,
    };
    use crate::error::{VistaraError, VistaraResult};
    use crate::platform::{windows as win_plat, FitMode};

    const WM_APP_FRAME: u32 = WM_APP + 1;
    const CLASS_NAME: &str = "VistaraCpuLiveHost";

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    struct HostPaintState {
        frame: Option<Arc<DecodedFrame>>,
        fit_mode: FitMode,
    }

    struct WindowContext {
        state: Arc<Mutex<HostPaintState>>,
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_CREATE => {
                let cs = &*(lparam as *const CREATESTRUCTW);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
                0
            }
            WM_ERASEBKGND => 1,
            WM_APP_FRAME => {
                InvalidateRect(hwnd, null(), 0);
                UpdateWindow(hwnd);
                0
            }
            WM_PAINT => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowContext;
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                let mut client: RECT = std::mem::zeroed();
                GetClientRect(hwnd, &mut client);
                let dst_w = (client.right - client.left).max(1);
                let dst_h = (client.bottom - client.top).max(1);

                let bg_brush = CreateSolidBrush(0x0014_0E0B); // #0B0E14 in BGR
                let mut painted = false;
                if !ptr.is_null() {
                    let ctx = &*ptr;
                    if let Ok(guard) = ctx.state.lock() {
                        if let Some(frame) = guard.frame.as_ref() {
                            let (src, dst) = compute_fit_rects(
                                frame.width as i32,
                                frame.height as i32,
                                dst_w,
                                dst_h,
                                guard.fit_mode,
                            );
                            if dst.x > 0 || dst.y > 0 || dst.w < dst_w || dst.h < dst_h {
                                FillRect(hdc, &client, bg_brush);
                            }
                            let bmi = BITMAPINFO {
                                bmiHeader: BITMAPINFOHEADER {
                                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                                    biWidth: frame.width as i32,
                                    biHeight: if frame.top_down {
                                        -(frame.height as i32)
                                    } else {
                                        frame.height as i32
                                    },
                                    biPlanes: 1,
                                    biBitCount: 32,
                                    biCompression: BI_RGB,
                                    biSizeImage: frame.data.len() as u32,
                                    biXPelsPerMeter: 0,
                                    biYPelsPerMeter: 0,
                                    biClrUsed: 0,
                                    biClrImportant: 0,
                                },
                                bmiColors: [std::mem::zeroed(); 1],
                            };
                            SetStretchBltMode(hdc, HALFTONE);
                            let lines = StretchDIBits(
                                hdc,
                                dst.x,
                                dst.y,
                                dst.w,
                                dst.h,
                                src.x,
                                src.y,
                                src.w,
                                src.h,
                                frame.data.as_ptr() as *const _,
                                &bmi,
                                DIB_RGB_COLORS,
                                SRCCOPY,
                            );
                            if lines <= 0 {
                                static WARNED: AtomicBool = AtomicBool::new(false);
                                if !WARNED.swap(true, Ordering::Relaxed) {
                                    tracing::warn!(
                                        lines,
                                        src_w = src.w,
                                        src_h = src.h,
                                        dst_w = dst.w,
                                        dst_h = dst.h,
                                        "StretchDIBits returned <= 0 while painting CPU live host"
                                    );
                                }
                            }
                            painted = true;
                        }
                    }
                }
                if !painted {
                    FillRect(hdc, &client, bg_brush);
                }
                DeleteObject(bg_brush as _);
                EndPaint(hwnd, &ps);
                0
            }
            WM_CLOSE => {
                DestroyWindow(hwnd);
                0
            }
            WM_DESTROY => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowContext;
                if !ptr.is_null() {
                    drop(Box::from_raw(ptr));
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                }
                windows_sys::Win32::UI::WindowsAndMessaging::PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    struct CpuWindowHost {
        hwnd: isize,
        paint_state: Arc<Mutex<HostPaintState>>,
        thread: Option<JoinHandle<()>>,
    }

    impl CpuWindowHost {
        fn spawn(
            x: i32,
            y: i32,
            width: u32,
            height: u32,
            fit_mode: FitMode,
        ) -> VistaraResult<Self> {
            let paint_state = Arc::new(Mutex::new(HostPaintState {
                frame: None,
                fit_mode,
            }));
            let state_for_thread = Arc::clone(&paint_state);
            let (tx, rx) = mpsc::channel::<VistaraResult<isize>>();

            let thread = thread::Builder::new()
                .name("vistara-cpu-gdi-host".into())
                .spawn(move || unsafe {
                    let hinstance = GetModuleHandleW(null());
                    let class_w = to_wide(CLASS_NAME);
                    let wc = WNDCLASSW {
                        lpfnWndProc: Some(wnd_proc),
                        hInstance: hinstance,
                        lpszClassName: class_w.as_ptr(),
                        ..std::mem::zeroed()
                    };
                    let _ = RegisterClassW(&wc);

                    let ctx = Box::new(WindowContext {
                        state: state_for_thread,
                    });
                    let ctx_ptr = Box::into_raw(ctx);
                    let title_w = to_wide("Vistara CPU Live Host");
                    // Windows 11 24H2+ gives Progman WS_EX_NOREDIRECTIONBITMAP, so child
                    // GDI windows need WS_EX_LAYERED to receive a redirection surface.
                    let hwnd = CreateWindowExW(
                        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
                        class_w.as_ptr(),
                        title_w.as_ptr(),
                        WS_POPUP,
                        CW_USEDEFAULT,
                        CW_USEDEFAULT,
                        width.max(1) as i32,
                        height.max(1) as i32,
                        null_mut(),
                        null_mut(),
                        hinstance,
                        ctx_ptr as *mut _,
                    );
                    if hwnd.is_null() {
                        drop(Box::from_raw(ctx_ptr));
                        let _ = tx.send(Err(VistaraError::Platform(
                            "CreateWindowExW(VistaraCpuLiveHost) failed".into(),
                        )));
                        return;
                    }
                    let _ = SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);

                    if let Err(err) =
                        win_plat::attach_window_to_desktop(hwnd as isize, x, y, width, height)
                    {
                        DestroyWindow(hwnd);
                        let _ = tx.send(Err(err));
                        return;
                    }
                    let _ = SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);

                    let _ = tx.send(Ok(hwnd as isize));

                    let mut msg: MSG = std::mem::zeroed();
                    while windows_sys::Win32::UI::WindowsAndMessaging::GetMessageW(
                        &mut msg,
                        null_mut(),
                        0,
                        0,
                    ) > 0
                    {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                })
                .map_err(|e| VistaraError::Platform(e.to_string()))?;

            let hwnd = rx
                .recv()
                .map_err(|_| VistaraError::Platform("CPU host thread exited early".into()))??;

            Ok(Self {
                hwnd,
                paint_state,
                thread: Some(thread),
            })
        }

        fn set_fit_mode(&self, fit_mode: FitMode) {
            if let Ok(mut guard) = self.paint_state.lock() {
                guard.fit_mode = fit_mode;
            }
            if win_plat::is_window_valid(self.hwnd) {
                unsafe {
                    PostMessageW(self.hwnd as HWND, WM_APP_FRAME, 0, 0);
                }
            }
        }

        fn shutdown(mut self) {
            if win_plat::is_window_valid(self.hwnd) {
                unsafe {
                    PostMessageW(self.hwnd as HWND, WM_CLOSE, 0, 0);
                }
            }
            if let Some(handle) = self.thread.take() {
                let _ = handle.join();
            }
        }
    }

    struct StreamSubscriber {
        generation: u64,
        monitor_id: String,
        wallpaper_id: String,
        hwnd: isize,
        paint_state: Arc<Mutex<HostPaintState>>,
        paused: bool,
        target_fps: u32,
        playback_speed: f32,
        pacer: super::FramePacer,
        on_diag: DiagCallback,
    }

    struct StreamControl {
        stop: AtomicBool,
        alive: AtomicBool,
        subs: Mutex<Vec<StreamSubscriber>>,
        wake: Condvar,
    }

    struct SharedDecodeStream {
        control: Arc<StreamControl>,
        thread: Mutex<Option<JoinHandle<()>>>,
    }

    impl SharedDecodeStream {
        fn spawn(path: PathBuf) -> Result<Self, String> {
            let control = Arc::new(StreamControl {
                stop: AtomicBool::new(false),
                alive: AtomicBool::new(true),
                subs: Mutex::new(Vec::new()),
                wake: Condvar::new(),
            });
            let ctrl = Arc::clone(&control);
            let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<(), String>>(1);
            let handle = thread::Builder::new()
                .name("vistara-mf-cpu-decode".into())
                .spawn(move || run_decode_thread(&path, &ctrl, ready_tx))
                .map_err(|e| format!("spawn cpu decode thread: {e}"))?;

            match ready_rx.recv_timeout(Duration::from_secs(3)) {
                Ok(Ok(())) => Ok(Self {
                    control,
                    thread: Mutex::new(Some(handle)),
                }),
                Ok(Err(err)) => {
                    control.stop.store(true, Ordering::SeqCst);
                    control.alive.store(false, Ordering::Release);
                    control.wake.notify_all();
                    let _ = handle.join();
                    Err(err)
                }
                Err(_) => {
                    control.stop.store(true, Ordering::SeqCst);
                    control.alive.store(false, Ordering::Release);
                    control.wake.notify_all();
                    Err("CPU Media Foundation decoder initialization timed out".into())
                }
            }
        }

        fn is_alive(&self) -> bool {
            self.control.alive.load(Ordering::Acquire) && !self.control.stop.load(Ordering::Acquire)
        }

        fn signal_stop(&self) {
            self.control.stop.store(true, Ordering::SeqCst);
            self.control.wake.notify_all();
        }

        fn stop_and_join(&self) {
            self.signal_stop();
            if let Ok(mut slot) = self.thread.lock() {
                if let Some(h) = slot.take() {
                    let _ = h.join();
                }
            }
        }
    }

    fn emit_error_to_subs(ctrl: &StreamControl, err: &str) {
        let callbacks: Vec<(DiagCallback, CpuVideoDiagnostics)> = ctrl
            .subs
            .lock()
            .map(|subs| {
                subs.iter()
                    .map(|s| {
                        (
                            Arc::clone(&s.on_diag),
                            CpuVideoDiagnostics {
                                generation: s.generation,
                                monitor_id: s.monitor_id.clone(),
                                wallpaper_id: s.wallpaper_id.clone(),
                                hwnd: s.hwnd,
                                actual_width: 0,
                                actual_height: 0,
                                actual_fps: 0.0,
                                video_state: "error".into(),
                                last_error: Some(err.to_string()),
                            },
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        for (cb, d) in callbacks {
            cb(d);
        }
    }

    fn emit_paused_to_subs(ctrl: &StreamControl, width: u32, height: u32) {
        let callbacks: Vec<(DiagCallback, CpuVideoDiagnostics)> = ctrl
            .subs
            .lock()
            .map(|subs| {
                subs.iter()
                    .map(|s| {
                        (
                            Arc::clone(&s.on_diag),
                            CpuVideoDiagnostics {
                                generation: s.generation,
                                monitor_id: s.monitor_id.clone(),
                                wallpaper_id: s.wallpaper_id.clone(),
                                hwnd: s.hwnd,
                                actual_width: width,
                                actual_height: height,
                                actual_fps: 0.0,
                                video_state: "paused".into(),
                                last_error: None,
                            },
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        for (cb, d) in callbacks {
            cb(d);
        }
    }

    fn run_decode_thread(
        path: &Path,
        ctrl: &StreamControl,
        ready_tx: mpsc::SyncSender<Result<(), String>>,
    ) {
        unsafe {
            let com_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let mf_started = MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET).is_ok();
            if !mf_started {
                let msg = "MFStartup failed";
                let _ = ready_tx.try_send(Err(msg.into()));
                ctrl.alive.store(false, Ordering::Release);
                emit_error_to_subs(ctrl, msg);
                if com_ok {
                    CoUninitialize();
                }
                return;
            }

            let mut ready_tx = Some(ready_tx);
            let res = decode_loop(path, ctrl, &mut ready_tx);
            if let Err(err) = res {
                if let Some(tx) = ready_tx.take() {
                    let _ = tx.try_send(Err(err.clone()));
                }
                tracing::warn!(path = %path.display(), error = %err, "CPU Media Foundation decode stopped with error");
                emit_error_to_subs(ctrl, &err);
            }
            ctrl.alive.store(false, Ordering::Release);

            let _ = MFShutdown();
            if com_ok {
                CoUninitialize();
            }
        }
    }

    unsafe fn decode_loop(
        path: &Path,
        ctrl: &StreamControl,
        ready_tx: &mut Option<mpsc::SyncSender<Result<(), String>>>,
    ) -> Result<(), String> {
        let mut attrs: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut attrs, 3).map_err(|e| format!("MFCreateAttributes: {e}"))?;
        let attrs = attrs.ok_or("MFCreateAttributes returned null")?;
        // Strict CPU-only software decoding: disable hardware MFTs and DXVA.
        attrs
            .SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 0)
            .map_err(|e| format!("SetUint32(HW transforms=0): {e}"))?;
        attrs
            .SetUINT32(&MF_SOURCE_READER_DISABLE_DXVA, 1)
            .map_err(|e| format!("SetUint32(DISABLE_DXVA=1): {e}"))?;
        attrs
            .SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)
            .map_err(|e| format!("SetUint32(ENABLE_VIDEO_PROCESSING=1): {e}"))?;

        let mf_path = super::normalize_mf_path(path);
        let url = HSTRING::from(mf_path.as_str());
        let reader: IMFSourceReader = MFCreateSourceReaderFromURL(&url, &attrs)
            .map_err(|e| format!("MFCreateSourceReaderFromURL: {e}"))?;

        reader
            .SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)
            .map_err(|e| format!("Deselect all streams: {e}"))?;
        reader
            .SetStreamSelection(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, true)
            .map_err(|e| format!("Select video stream: {e}"))?;

        let out_type = MFCreateMediaType().map_err(|e| format!("MFCreateMediaType: {e}"))?;
        out_type
            .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
            .map_err(|e| format!("SetGUID(Major): {e}"))?;
        out_type
            .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)
            .map_err(|e| format!("SetGUID(RGB32): {e}"))?;
        reader
            .SetCurrentMediaType(
                MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
                None,
                &out_type,
            )
            .map_err(|e| format!("SetCurrentMediaType(RGB32): {e}"))?;

        let actual_type = reader
            .GetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32)
            .map_err(|e| format!("GetCurrentMediaType: {e}"))?;
        let packed_size = actual_type
            .GetUINT64(&MF_MT_FRAME_SIZE)
            .map_err(|e| format!("GetUINT64(FRAME_SIZE): {e}"))?;
        let width = (packed_size >> 32) as u32;
        let height = (packed_size & 0xFFFF_FFFF) as u32;
        if width == 0 || height == 0 {
            return Err("Decoded video reported zero dimensions".into());
        }
        let default_stride = actual_type
            .GetUINT32(&MF_MT_DEFAULT_STRIDE)
            .map(|v| v as i32)
            .unwrap_or((width * 4) as i32);
        let top_down = default_stride >= 0;
        let src_stride = default_stride.unsigned_abs() as usize;
        let row_bytes = (width as usize) * 4;

        if let Some(tx) = ready_tx.take() {
            let _ = tx.try_send(Ok(()));
        }

        let mut clock = super::PlaybackClock::new(0, 1.0, false);
        let mut clock_initialized = false;
        let mut last_diag = Instant::now() - Duration::from_secs(5);
        let mut fps_window_start = Instant::now();
        let mut fps_frames = 0u32;
        let mut measured_fps = 0.0f32;
        let mut reported_first_frame = false;
        let mut timer_guard: Option<super::HighResTimerGuard> = None;

        loop {
            if ctrl.stop.load(Ordering::SeqCst) {
                break;
            }

            let active_speed = {
                let mut guard = ctrl.subs.lock().map_err(|_| "stream mutex poisoned")?;
                loop {
                    if ctrl.stop.load(Ordering::SeqCst) {
                        return Ok(());
                    }
                    if guard.is_empty() {
                        return Ok(());
                    }
                    let speed_opt = guard
                        .iter()
                        .filter(|s| !s.paused)
                        .map(|s| s.playback_speed.clamp(0.25, 4.0))
                        .next();
                    if let Some(spd) = speed_opt {
                        break spd;
                    }
                    drop(guard);
                    timer_guard.take();
                    clock.set_paused(true);
                    emit_paused_to_subs(ctrl, width, height);
                    guard = ctrl.subs.lock().map_err(|_| "stream mutex poisoned")?;
                    if !ctrl.stop.load(Ordering::SeqCst)
                        && !guard.is_empty()
                        && guard.iter().all(|s| s.paused)
                    {
                        guard = ctrl
                            .wake
                            .wait(guard)
                            .map_err(|_| "stream condvar poisoned")?;
                    }
                }
            };
            if timer_guard.is_none() {
                timer_guard = Some(super::HighResTimerGuard::new());
            }
            clock.set_paused(false);
            if (clock.playback_speed - active_speed).abs() > 0.001 {
                clock.set_speed(active_speed);
            }

            let mut stream_flags = 0u32;
            let mut timestamp_100ns = 0i64;
            let mut sample: Option<IMFSample> = None;
            let read_res = reader.ReadSample(
                MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
                0,
                None,
                Some(&mut stream_flags),
                Some(&mut timestamp_100ns),
                Some(&mut sample),
            );
            if let Err(err) = read_res {
                return Err(format!("ReadSample failed: {err}"));
            }
            if (stream_flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0 {
                let zero = PROPVARIANT::from(0i64);
                reader
                    .SetCurrentPosition(&GUID::zeroed(), &zero)
                    .map_err(|e| format!("Failed to loop video at end-of-stream: {e}"))?;
                clock.reset(0);
                clock_initialized = false;
                continue;
            }

            let Some(sample) = sample else {
                continue;
            };

            // BUG-01: Pace presentation strictly by media PTS vs monotonic clock,
            // completely decoupled from per-monitor FPS caps.
            if !clock_initialized {
                clock.reset(timestamp_100ns.max(0));
                clock_initialized = true;
            } else {
                let clock_pts = clock.media_pts_100ns();
                let delta_100ns = timestamp_100ns.saturating_sub(clock_pts);
                if delta_100ns > 20_000 {
                    // Wait until this sample's PTS arrives (bounded to avoid stalling on bad timestamps).
                    let wait_secs =
                        (delta_100ns as f64 / 10_000_000.0 / f64::from(clock.playback_speed))
                            .min(0.25);
                    if wait_secs > 0.002 {
                        thread::sleep(Duration::from_secs_f64(wait_secs));
                    }
                } else if delta_100ns < -1_000_000 {
                    // Severely behind (e.g. system stall or VFR jump): resync clock.
                    clock.reset(timestamp_100ns.max(0));
                }
            }

            // BUG-23: Skip BGRA copy if no unpaused subscriber is due for a frame.
            let now = Instant::now();
            let due_monitors: std::collections::HashSet<String> = ctrl
                .subs
                .lock()
                .map(|subs| {
                    subs.iter()
                        .filter(|s| !s.paused)
                        .filter(|s| {
                            // Pacers are advanced in the presentation pass below.
                            s.pacer
                                .next_present_at
                                .map(|next| {
                                    now + (compute_frame_interval(s.target_fps) / 4)
                                        .min(Duration::from_millis(4))
                                        >= next
                                })
                                .unwrap_or(true)
                        })
                        .map(|s| s.monitor_id.clone())
                        .collect()
                })
                .unwrap_or_default();
            if due_monitors.is_empty() {
                continue;
            }

            let buffer: IMFMediaBuffer = sample
                .ConvertToContiguousBuffer()
                .map_err(|e| format!("ConvertToContiguousBuffer: {e}"))?;
            let mut ptr: *mut u8 = null_mut();
            let mut cur_len = 0u32;
            buffer
                .Lock(&mut ptr, None, Some(&mut cur_len))
                .map_err(|e| format!("IMFMediaBuffer::Lock: {e}"))?;

            let mut data = vec![0u8; row_bytes * (height as usize)];
            if !ptr.is_null() {
                let stride = if src_stride >= row_bytes {
                    src_stride
                } else {
                    row_bytes
                };
                let max_bytes = cur_len as usize;
                for y in 0..(height as usize) {
                    let src_off = y * stride;
                    if src_off + row_bytes <= max_bytes {
                        let dst_off = y * row_bytes;
                        std::ptr::copy_nonoverlapping(
                            ptr.add(src_off),
                            data.as_mut_ptr().add(dst_off),
                            row_bytes,
                        );
                    }
                }
            }
            let _ = buffer.Unlock();

            let frame = Arc::new(DecodedFrame {
                width,
                height,
                top_down,
                data,
            });

            fps_frames += 1;
            let fps_elapsed = fps_window_start.elapsed().as_secs_f32();
            if fps_elapsed >= 1.0 {
                measured_fps = fps_frames as f32 / fps_elapsed;
                fps_frames = 0;
                fps_window_start = Instant::now();
            }

            let mut diag_batch = Vec::new();
            let should_diag = !reported_first_frame || last_diag.elapsed().as_secs_f32() >= 2.0;
            if let Ok(mut subs) = ctrl.subs.lock() {
                for s in subs.iter_mut() {
                    if !s.paused
                        && due_monitors.contains(&s.monitor_id)
                        && s.pacer.should_present(now)
                    {
                        if let Ok(mut ps) = s.paint_state.lock() {
                            ps.frame = Some(Arc::clone(&frame));
                        }
                        if win_plat::is_window_valid(s.hwnd) {
                            PostMessageW(s.hwnd as HWND, WM_APP_FRAME, 0, 0);
                        }
                        if should_diag {
                            diag_batch.push((
                                Arc::clone(&s.on_diag),
                                CpuVideoDiagnostics {
                                    generation: s.generation,
                                    monitor_id: s.monitor_id.clone(),
                                    wallpaper_id: s.wallpaper_id.clone(),
                                    hwnd: s.hwnd,
                                    actual_width: width,
                                    actual_height: height,
                                    actual_fps: measured_fps,
                                    video_state: "playing".into(),
                                    last_error: None,
                                },
                            ));
                        }
                    }
                }
            }
            if should_diag {
                if !reported_first_frame {
                    tracing::info!(
                        path = %mf_path,
                        width,
                        height,
                        speed = active_speed,
                        "CPU Media Foundation decode active (PTS clock)"
                    );
                }
                reported_first_frame = true;
                last_diag = Instant::now();
                for (cb, d) in diag_batch {
                    cb(d);
                }
            }
        }

        Ok(())
    }

    struct CpuMonitorEntry {
        host: CpuWindowHost,
        stream_key: PathBuf,
        wallpaper_id: String,
        fit_mode: FitMode,
        paused: bool,
        target_fps: u32,
        on_diag: DiagCallback,
    }

    #[derive(Default)]
    struct ManagerState {
        hosts: HashMap<String, CpuMonitorEntry>,
        streams: HashMap<PathBuf, Arc<SharedDecodeStream>>,
    }

    pub struct CpuVideoManager {
        inner: Mutex<ManagerState>,
    }

    impl Default for CpuVideoManager {
        fn default() -> Self {
            Self::new()
        }
    }

    impl CpuVideoManager {
        pub fn new() -> Self {
            Self {
                inner: Mutex::new(ManagerState::default()),
            }
        }

        pub fn attach_or_update(&self, req: CpuVideoAttachRequest<'_>) -> VistaraResult<isize> {
            let canonical = req
                .path
                .canonicalize()
                .unwrap_or_else(|_| req.path.to_path_buf());
            let stream_key = PathBuf::from(format!(
                "{}@{}x",
                canonical.display(),
                (req.playback_speed.clamp(0.25, 4.0) * 100.0).round() as u32
            ));
            let mut state = self.inner.lock().expect("cpu_video mutex poisoned");

            // Evict dead/exited streams (BUG-07) before deciding whether to reuse.
            let reuse_host = state
                .hosts
                .get(req.monitor_id)
                .map(|e| e.stream_key == stream_key && win_plat::is_window_valid(e.host.hwnd))
                .unwrap_or(false)
                && state
                    .streams
                    .get(&stream_key)
                    .map(|s| s.is_alive())
                    .unwrap_or(false);

            if reuse_host {
                if let Some(entry) = state.hosts.get_mut(req.monitor_id) {
                    entry.fit_mode = req.fit_mode;
                    entry.paused = req.paused;
                    entry.target_fps = req.target_fps.clamp(1, 240);
                    entry.wallpaper_id = req.wallpaper_id.to_string();
                    entry.on_diag = Arc::clone(&req.on_diag);
                    entry.host.set_fit_mode(req.fit_mode);
                    let _ = win_plat::reposition_live_hwnd(
                        entry.host.hwnd,
                        req.x,
                        req.y,
                        req.width,
                        req.height,
                    );
                    let hwnd = entry.host.hwnd;
                    if let Some(stream) = state.streams.get(&stream_key) {
                        if let Ok(mut subs) = stream.control.subs.lock() {
                            if let Some(sub) =
                                subs.iter_mut().find(|s| s.monitor_id == req.monitor_id)
                            {
                                sub.generation = req.generation;
                                if sub.paused != req.paused {
                                    sub.pacer.reset();
                                }
                                sub.paused = req.paused;
                                sub.pacer.set_target_fps(req.target_fps);
                                sub.target_fps = req.target_fps.clamp(1, 240);
                                sub.playback_speed = req.playback_speed.clamp(0.25, 4.0);
                                sub.wallpaper_id = req.wallpaper_id.to_string();
                                sub.on_diag = Arc::clone(&req.on_diag);
                            }
                        }
                        stream.control.wake.notify_all();
                    }
                    return Ok(hwnd);
                }
            }

            // BUG-25: always unsubscribe old stream when replacing an invalid or changed host.
            if let Some(old) = state.hosts.remove(req.monitor_id) {
                Self::unsubscribe_and_maybe_stop(
                    &mut state.streams,
                    &old.stream_key,
                    req.monitor_id,
                );
                old.host.shutdown();
            }

            // BUG-07: evict any dead/exited stream for this canonical path.
            if state
                .streams
                .get(&stream_key)
                .map(|s| !s.is_alive())
                .unwrap_or(false)
            {
                if let Some(dead) = state.streams.remove(&stream_key) {
                    dead.signal_stop();
                }
            }

            let stream = if let Some(existing) = state.streams.get(&stream_key) {
                Arc::clone(existing)
            } else {
                let spawned = Arc::new(
                    SharedDecodeStream::spawn(canonical.clone()).map_err(VistaraError::Platform)?,
                );
                state
                    .streams
                    .insert(stream_key.clone(), Arc::clone(&spawned));
                spawned
            };

            let host = CpuWindowHost::spawn(req.x, req.y, req.width, req.height, req.fit_mode)?;
            let hwnd = host.hwnd;
            let paint_state = Arc::clone(&host.paint_state);

            if let Ok(mut subs) = stream.control.subs.lock() {
                unsubscribe_matching(&mut subs, |s| s.monitor_id == req.monitor_id);
                subs.push(StreamSubscriber {
                    generation: req.generation,
                    monitor_id: req.monitor_id.to_string(),
                    wallpaper_id: req.wallpaper_id.to_string(),
                    hwnd,
                    paint_state,
                    paused: req.paused,
                    target_fps: req.target_fps.clamp(1, 240),
                    playback_speed: req.playback_speed.clamp(0.25, 4.0),
                    pacer: super::FramePacer::new(req.target_fps),
                    on_diag: Arc::clone(&req.on_diag),
                });
            }
            stream.control.wake.notify_all();

            state.hosts.insert(
                req.monitor_id.to_string(),
                CpuMonitorEntry {
                    host,
                    stream_key,
                    wallpaper_id: req.wallpaper_id.to_string(),
                    fit_mode: req.fit_mode,
                    paused: req.paused,
                    target_fps: req.target_fps.clamp(1, 240),
                    on_diag: req.on_diag,
                },
            );

            Ok(hwnd)
        }

        fn unsubscribe_and_maybe_stop(
            streams: &mut HashMap<PathBuf, Arc<SharedDecodeStream>>,
            stream_key: &Path,
            monitor_id: &str,
        ) {
            let should_stop = if let Some(stream) = streams.get(stream_key) {
                let empty = stream
                    .control
                    .subs
                    .lock()
                    .map(|mut subs| {
                        unsubscribe_matching(&mut subs, |s| s.monitor_id == monitor_id);
                        subs.is_empty()
                    })
                    .unwrap_or(true);
                stream.control.wake.notify_all();
                empty
            } else {
                false
            };
            if should_stop {
                if let Some(stream) = streams.remove(stream_key) {
                    // Signal stop without blocking callers inside synchronous ReadSample.
                    // The decode thread drops IMFSourceReader and exits after its current read.
                    stream.signal_stop();
                }
            }
        }

        pub fn has_host(&self, monitor_id: &str) -> bool {
            self.inner
                .lock()
                .map(|s| s.hosts.contains_key(monitor_id))
                .unwrap_or(false)
        }

        pub fn host_hwnd(&self, monitor_id: &str) -> Option<isize> {
            self.inner
                .lock()
                .ok()
                .and_then(|s| s.hosts.get(monitor_id).map(|e| e.host.hwnd))
        }

        pub fn update_monitor(
            &self,
            monitor_id: &str,
            fit_mode: FitMode,
            paused: bool,
            target_fps: u32,
        ) {
            let clamped = target_fps.clamp(1, 240);
            if let Ok(mut state) = self.inner.lock() {
                let stream_key = if let Some(entry) = state.hosts.get_mut(monitor_id) {
                    entry.fit_mode = fit_mode;
                    entry.paused = paused;
                    entry.target_fps = clamped;
                    entry.host.set_fit_mode(fit_mode);
                    Some(entry.stream_key.clone())
                } else {
                    None
                };
                if let Some(key) = stream_key {
                    if let Some(stream) = state.streams.get(&key) {
                        if let Ok(mut subs) = stream.control.subs.lock() {
                            if let Some(sub) = subs.iter_mut().find(|s| s.monitor_id == monitor_id)
                            {
                                if sub.paused != paused {
                                    sub.pacer.reset();
                                }
                                sub.paused = paused;
                                sub.target_fps = clamped;
                                sub.pacer.set_target_fps(clamped);
                            }
                        }
                        stream.control.wake.notify_all();
                    }
                }
            }
        }

        pub fn update_speed(&self, monitor_id: &str, speed: f32) {
            let spd = speed.clamp(0.25, 4.0);
            if let Ok(state) = self.inner.lock() {
                if let Some(entry) = state.hosts.get(monitor_id) {
                    if let Some(stream) = state.streams.get(&entry.stream_key) {
                        if let Ok(mut subs) = stream.control.subs.lock() {
                            if let Some(sub) = subs.iter_mut().find(|s| s.monitor_id == monitor_id)
                            {
                                sub.playback_speed = spd;
                            }
                        }
                        stream.control.wake.notify_all();
                    }
                }
            }
        }

        pub fn set_all_paused(&self, paused: bool) {
            if let Ok(mut state) = self.inner.lock() {
                for entry in state.hosts.values_mut() {
                    entry.paused = paused;
                }
                for stream in state.streams.values() {
                    if let Ok(mut subs) = stream.control.subs.lock() {
                        for sub in subs.iter_mut() {
                            if sub.paused != paused {
                                sub.pacer.reset();
                            }
                            if sub.paused != paused {
                                sub.pacer.reset();
                            }
                            sub.paused = paused;
                        }
                    }
                    stream.control.wake.notify_all();
                }
            }
        }

        pub fn reposition_host(&self, monitor_id: &str, x: i32, y: i32, width: u32, height: u32) {
            if let Some(hwnd) = self.host_hwnd(monitor_id) {
                let _ = win_plat::reposition_live_hwnd(hwnd, x, y, width, height);
            }
        }

        pub fn reattach_host(
            &self,
            monitor_id: &str,
            x: i32,
            y: i32,
            width: u32,
            height: u32,
        ) -> VistaraResult<isize> {
            let hwnd = self.host_hwnd(monitor_id).ok_or_else(|| {
                VistaraError::NotFound(format!("CPU host not found: {monitor_id}"))
            })?;
            win_plat::attach_window_to_desktop(hwnd, x, y, width, height)?;
            Ok(hwnd)
        }

        pub fn remove_host(&self, monitor_id: &str) {
            let removed = if let Ok(mut state) = self.inner.lock() {
                let entry = state.hosts.remove(monitor_id);
                if let Some(ref e) = entry {
                    Self::unsubscribe_and_maybe_stop(&mut state.streams, &e.stream_key, monitor_id);
                }
                entry
            } else {
                None
            };
            if let Some(entry) = removed {
                entry.host.shutdown();
            }
        }

        pub fn remove_all(&self) {
            let (hosts, streams) = if let Ok(mut state) = self.inner.lock() {
                let hosts: Vec<_> = state.hosts.drain().map(|(_, e)| e).collect();
                let streams: Vec<_> = state.streams.drain().map(|(_, s)| s).collect();
                (hosts, streams)
            } else {
                return;
            };
            for stream in streams {
                stream.stop_and_join();
            }
            for entry in hosts {
                entry.host.shutdown();
            }
        }
    }
}

#[cfg(not(windows))]
mod win_impl {
    use super::{CpuVideoAttachRequest, FitMode};
    use crate::error::{VistaraError, VistaraResult};

    #[derive(Default)]
    pub struct CpuVideoManager;

    impl CpuVideoManager {
        pub fn new() -> Self {
            Self
        }

        pub fn attach_or_update(&self, _req: CpuVideoAttachRequest<'_>) -> VistaraResult<isize> {
            Err(VistaraError::Platform(
                "CPU Media Foundation renderer is only available on Windows".into(),
            ))
        }

        pub fn has_host(&self, _monitor_id: &str) -> bool {
            false
        }

        pub fn host_hwnd(&self, _monitor_id: &str) -> Option<isize> {
            None
        }

        pub fn update_monitor(
            &self,
            _monitor_id: &str,
            _fit_mode: FitMode,
            _paused: bool,
            _target_fps: u32,
        ) {
        }

        pub fn set_all_paused(&self, _paused: bool) {}
        pub fn update_speed(&self, _monitor_id: &str, _speed: f32) {}

        pub fn reposition_host(
            &self,
            _monitor_id: &str,
            _x: i32,
            _y: i32,
            _width: u32,
            _height: u32,
        ) {
        }

        pub fn reattach_host(
            &self,
            _monitor_id: &str,
            _x: i32,
            _y: i32,
            _width: u32,
            _height: u32,
        ) -> VistaraResult<isize> {
            Err(VistaraError::Platform("Not supported".into()))
        }

        pub fn remove_host(&self, _monitor_id: &str) {}

        pub fn remove_all(&self) {}
    }
}

pub use win_impl::CpuVideoManager;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compute_fit_rects_handles_all_modes() {
        let (src, dst) = compute_fit_rects(1920, 1080, 2560, 1600, FitMode::Fill);
        assert_eq!(
            dst,
            PixelRect {
                x: 0,
                y: 0,
                w: 2560,
                h: 1600
            }
        );
        assert!(src.w < 1920 && src.h == 1080 && src.x > 0);

        let (src_fit, dst_fit) = compute_fit_rects(1920, 1080, 2560, 1600, FitMode::Fit);
        assert_eq!(
            src_fit,
            PixelRect {
                x: 0,
                y: 0,
                w: 1920,
                h: 1080
            }
        );
        assert_eq!(dst_fit.w, 2560);
        assert!(dst_fit.h < 1600 && dst_fit.y > 0);

        let (src_stretch, dst_stretch) =
            compute_fit_rects(1920, 1080, 2560, 1600, FitMode::Stretch);
        assert_eq!(
            src_stretch,
            PixelRect {
                x: 0,
                y: 0,
                w: 1920,
                h: 1080
            }
        );
        assert_eq!(
            dst_stretch,
            PixelRect {
                x: 0,
                y: 0,
                w: 2560,
                h: 1600
            }
        );

        let (_src_span, dst_span) = compute_fit_rects(1920, 1080, 4480, 1600, FitMode::Span);
        assert_eq!(
            dst_span,
            PixelRect {
                x: 0,
                y: 0,
                w: 4480,
                h: 1600
            }
        );

        let (src_c, dst_c) = compute_fit_rects(1920, 1080, 2560, 1600, FitMode::Center);
        assert_eq!(
            src_c,
            PixelRect {
                x: 0,
                y: 0,
                w: 1920,
                h: 1080
            }
        );
        assert_eq!(
            dst_c,
            PixelRect {
                x: 320,
                y: 260,
                w: 1920,
                h: 1080
            }
        );
    }

    #[test]
    fn frame_interval_clamps_fps() {
        assert_eq!(compute_frame_interval(0), compute_frame_interval(1));
        assert_eq!(compute_frame_interval(241), compute_frame_interval(240));
        assert!(compute_frame_interval(30) > compute_frame_interval(60));
    }

    #[test]
    fn mf_video_candidate_checks_supported_extensions() {
        assert!(is_mf_video_candidate(Path::new("C:/x/bmw.MP4")));
        assert!(is_mf_video_candidate(Path::new("loop.mov")));
        assert!(is_mf_video_candidate(Path::new("clip.wmv")));
        assert!(!is_mf_video_candidate(Path::new("clip.webm")));
        assert!(!is_mf_video_candidate(Path::new("image.png")));
    }

    #[test]
    fn normalize_mf_path_strips_windows_verbatim_prefixes() {
        assert_eq!(
            normalize_mf_path(Path::new(r"\\?\C:\Users\demo\video.mp4")),
            r"C:\Users\demo\video.mp4"
        );
        assert_eq!(
            normalize_mf_path(Path::new(r"\\?\UNC\server\share\video.mp4")),
            r"\\server\share\video.mp4"
        );
        assert_eq!(
            normalize_mf_path(Path::new(r"C:\Users\demo\video.mp4")),
            r"C:\Users\demo\video.mp4"
        );
    }

    #[test]
    fn subscriber_summary_tracks_pause_and_max_fps() {
        let paused = [(true, 60u32), (true, 30u32)];
        let s1 = summarize_subscribers(paused.iter().map(|(p, f)| (p, f)));
        assert_eq!(s1.count, 2);
        assert!(!s1.any_unpaused);
        assert_eq!(s1.max_fps, 0);

        let mixed = [(true, 60u32), (false, 30u32), (false, 45u32)];
        let s2 = summarize_subscribers(mixed.iter().map(|(p, f)| (p, f)));
        assert_eq!(s2.count, 3);
        assert!(s2.any_unpaused);
        assert_eq!(s2.max_fps, 45);
    }

    #[test]
    fn shared_subscribers_keep_pause_isolation_and_fastest_active_pacing() {
        let monitors = [(true, 15u32), (false, 60u32)];
        let summary = summarize_subscribers(monitors.iter().map(|(p, f)| (p, f)));
        assert_eq!(summary.count, 2);
        assert!(summary.any_unpaused);
        assert_eq!(summary.max_fps, 60);
        assert_eq!(
            compute_frame_interval(summary.max_fps),
            std::time::Duration::from_nanos(16_666_667)
        );
        let paused = [(true, 15u32), (true, 60u32)];
        assert!(!summarize_subscribers(paused.iter().map(|(p, f)| (p, f))).any_unpaused);
    }

    #[test]
    fn replacing_invalid_host_unsubscribes_old_stream_subscriber() {
        let mut subscribers = vec!["monitor-A", "monitor-B"];
        unsubscribe_matching(&mut subscribers, |id| *id == "monitor-A");
        assert_eq!(subscribers, vec!["monitor-B"]);
    }
}
