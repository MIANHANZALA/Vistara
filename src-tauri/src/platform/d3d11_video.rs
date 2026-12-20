#[cfg(any(test, not(windows)))]
use std::path::Path;

#[cfg(not(windows))]
use crate::error::VistaraResult;
use crate::platform::cpu_video::{
    compute_fit_rects, compute_frame_interval, normalize_mf_path, CpuVideoAttachRequest,
    CpuVideoDiagnostics, DiagCallback,
};
#[cfg(not(windows))]
use crate::platform::FitMode;

/// Zero-copy D3D11 video attach request (shares shape with `CpuVideoAttachRequest`).
pub type D3D11VideoAttachRequest<'a> = CpuVideoAttachRequest<'a>;

/// Zero-copy D3D11 video diagnostics snapshot (shares shape with `CpuVideoDiagnostics`).
pub type D3D11VideoDiagnostics = CpuVideoDiagnostics;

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

    use windows::core::{Interface, GUID, HSTRING, PROPVARIANT};
    use windows::Win32::Foundation::{HWND as WIN_HWND, RECT as WIN_RECT};
    use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0};
    use windows::Win32::Graphics::Direct3D11::{
        D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Multithread, ID3D11Texture2D,
        ID3D11VideoContext, ID3D11VideoDevice, ID3D11VideoProcessor,
        ID3D11VideoProcessorEnumerator, ID3D11VideoProcessorInputView,
        ID3D11VideoProcessorOutputView, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_SDK_VERSION,
        D3D11_VIDEO_COLOR, D3D11_VIDEO_COLOR_RGBA, D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
        D3D11_VIDEO_PROCESSOR_CONTENT_DESC, D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC,
        D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0, D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC,
        D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0, D3D11_VIDEO_PROCESSOR_STREAM,
        D3D11_VIDEO_USAGE_PLAYBACK_NORMAL, D3D11_VPIV_DIMENSION_TEXTURE2D,
        D3D11_VPOV_DIMENSION_TEXTURE2D, D3D11_TEX2D_VPIV, D3D11_TEX2D_VPOV,
    };
    use windows::Win32::Graphics::DirectComposition::{
        DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
    };
    use windows::Win32::Graphics::Dxgi::Common::{
        DXGI_ALPHA_MODE_IGNORE, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_RATIONAL, DXGI_SAMPLE_DESC,
    };
    use windows::Win32::Graphics::Dxgi::{
        IDXGIDevice, IDXGIDevice3, IDXGIFactory2, IDXGISwapChain1, DXGI_PRESENT,
        DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG,
        DXGI_SWAP_EFFECT_FLIP_DISCARD, DXGI_USAGE_RENDER_TARGET_OUTPUT,
    };
    use windows::Win32::Media::MediaFoundation::{
        IMFAttributes, IMFDXGIBuffer, IMFDXGIDeviceManager, IMFSample, IMFSourceReader,
        MFCreateAttributes, MFCreateDXGIDeviceManager, MFCreateMediaType,
        MFCreateSourceReaderFromURL, MFMediaType_Video, MFShutdown, MFStartup, MFVideoFormat_NV12,
        MFSTARTUP_NOSOCKET, MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE,
        MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, MF_SOURCE_READERF_ENDOFSTREAM,
        MF_SOURCE_READER_ALL_STREAMS, MF_SOURCE_READER_D3D_MANAGER,
        MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_VERSION,
    };
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        PostMessageW, PostQuitMessage, RegisterClassW, TranslateMessage, CW_USEDEFAULT, MSG,
        WM_CLOSE, WM_DESTROY, WM_ERASEBKGND, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        WS_POPUP,
    };

    use super::{compute_fit_rects, compute_frame_interval, normalize_mf_path, DiagCallback};
    use crate::error::{VistaraError, VistaraResult};
    use crate::platform::{windows as win_plat, FitMode};

    const CLASS_NAME: &str = "VistaraD3D11LiveHost";

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    struct SharedD3D11Context {
        device: ID3D11Device,
        _context: ID3D11DeviceContext,
        video_device: ID3D11VideoDevice,
        video_context: ID3D11VideoContext,
        dxgi_factory: IDXGIFactory2,
        dxgi_manager: IMFDXGIDeviceManager,
        _reset_token: u32,
        dcomp_device: IDCompositionDevice,
    }

    unsafe impl Send for SharedD3D11Context {}
    unsafe impl Sync for SharedD3D11Context {}

    impl SharedD3D11Context {
        fn new() -> VistaraResult<Self> {
            unsafe {
                let feature_levels = [D3D_FEATURE_LEVEL_11_0];
                let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT;
                let mut device: Option<ID3D11Device> = None;
                let mut context: Option<ID3D11DeviceContext> = None;
                D3D11CreateDevice(
                    None,
                    D3D_DRIVER_TYPE_HARDWARE,
                    None,
                    flags,
                    Some(&feature_levels),
                    D3D11_SDK_VERSION,
                    Some(&mut device),
                    None,
                    Some(&mut context),
                )
                .map_err(|e| VistaraError::Platform(format!("D3D11CreateDevice: {e}")))?;

                let device = device
                    .ok_or_else(|| VistaraError::Platform("D3D11CreateDevice returned null".into()))?;
                let context = context.ok_or_else(|| {
                    VistaraError::Platform("D3D11CreateDevice returned null context".into())
                })?;

                let multithread: ID3D11Multithread = context
                    .cast()
                    .map_err(|e| VistaraError::Platform(format!("cast ID3D11Multithread: {e}")))?;
                let _ = multithread.SetMultithreadProtected(true);

                let video_device: ID3D11VideoDevice = device
                    .cast()
                    .map_err(|e| VistaraError::Platform(format!("cast ID3D11VideoDevice: {e}")))?;
                let video_context: ID3D11VideoContext = context
                    .cast()
                    .map_err(|e| VistaraError::Platform(format!("cast ID3D11VideoContext: {e}")))?;

                let dxgi_device: IDXGIDevice = device
                    .cast()
                    .map_err(|e| VistaraError::Platform(format!("cast IDXGIDevice: {e}")))?;
                let adapter = dxgi_device
                    .GetAdapter()
                    .map_err(|e| VistaraError::Platform(format!("GetAdapter: {e}")))?;
                let dxgi_factory: IDXGIFactory2 = adapter
                    .GetParent()
                    .map_err(|e| VistaraError::Platform(format!("GetParent(IDXGIFactory2): {e}")))?;

                let mut reset_token = 0u32;
                let mut dxgi_manager: Option<IMFDXGIDeviceManager> = None;
                MFCreateDXGIDeviceManager(&mut reset_token, &mut dxgi_manager)
                    .map_err(|e| VistaraError::Platform(format!("MFCreateDXGIDeviceManager: {e}")))?;
                let dxgi_manager = dxgi_manager.ok_or_else(|| {
                    VistaraError::Platform("MFCreateDXGIDeviceManager returned null".into())
                })?;
                dxgi_manager
                    .ResetDevice(&device, reset_token)
                    .map_err(|e| VistaraError::Platform(format!("ResetDevice: {e}")))?;

                let dcomp_device: IDCompositionDevice = DCompositionCreateDevice(&dxgi_device)
                    .map_err(|e| VistaraError::Platform(format!("DCompositionCreateDevice: {e}")))?;

                Ok(Self {
                    device,
                    _context: context,
                    video_device,
                    video_context,
                    dxgi_factory,
                    dxgi_manager,
                    _reset_token: reset_token,
                    dcomp_device,
                })
            }
        }

        fn trim(&self) {
            unsafe {
                if let Ok(dxgi3) = self.device.cast::<IDXGIDevice3>() {
                    dxgi3.Trim();
                }
            }
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_ERASEBKGND => 1,
            WM_CLOSE => {
                DestroyWindow(hwnd);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    struct VideoProcessorState {
        src_w: u32,
        src_h: u32,
        dst_w: u32,
        dst_h: u32,
        enumerator: ID3D11VideoProcessorEnumerator,
        processor: ID3D11VideoProcessor,
        output_view: ID3D11VideoProcessorOutputView,
    }

    struct D3D11Presenter {
        ctx: Arc<SharedD3D11Context>,
        _dcomp_target: IDCompositionTarget,
        _dcomp_visual: IDCompositionVisual,
        swap_chain: IDXGISwapChain1,
        width: u32,
        height: u32,
        vp: Option<VideoProcessorState>,
    }

    unsafe impl Send for D3D11Presenter {}
    unsafe impl Sync for D3D11Presenter {}

    impl D3D11Presenter {
        fn new(
            ctx: Arc<SharedD3D11Context>,
            hwnd: isize,
            width: u32,
            height: u32,
        ) -> VistaraResult<Self> {
            let w = width.max(1);
            let h = height.max(1);
            unsafe {
                let desc = DXGI_SWAP_CHAIN_DESC1 {
                    Width: w,
                    Height: h,
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    Stereo: false.into(),
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                    BufferCount: 2,
                    Scaling: DXGI_SCALING_STRETCH,
                    SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                    AlphaMode: DXGI_ALPHA_MODE_IGNORE,
                    Flags: 0,
                };
                let swap_chain = ctx
                    .dxgi_factory
                    .CreateSwapChainForComposition(&ctx.device, &desc, None)
                    .map_err(|e| {
                        VistaraError::Platform(format!("CreateSwapChainForComposition: {e}"))
                    })?;

                let target = ctx
                    .dcomp_device
                    .CreateTargetForHwnd(WIN_HWND(hwnd as *mut _), true)
                    .map_err(|e| VistaraError::Platform(format!("CreateTargetForHwnd: {e}")))?;
                let visual = ctx
                    .dcomp_device
                    .CreateVisual()
                    .map_err(|e| VistaraError::Platform(format!("CreateVisual: {e}")))?;
                visual
                    .SetContent(&swap_chain)
                    .map_err(|e| VistaraError::Platform(format!("Visual::SetContent: {e}")))?;
                target
                    .SetRoot(&visual)
                    .map_err(|e| VistaraError::Platform(format!("Target::SetRoot: {e}")))?;
                ctx.dcomp_device
                    .Commit()
                    .map_err(|e| VistaraError::Platform(format!("DComp::Commit: {e}")))?;

                Ok(Self {
                    ctx,
                    _dcomp_target: target,
                    _dcomp_visual: visual,
                    swap_chain,
                    width: w,
                    height: h,
                    vp: None,
                })
            }
        }

        fn ensure_video_processor(
            &mut self,
            src_w: u32,
            src_h: u32,
        ) -> Result<&VideoProcessorState, String> {
            let needs_rebuild = match &self.vp {
                Some(vp) => {
                    vp.src_w != src_w
                        || vp.src_h != src_h
                        || vp.dst_w != self.width
                        || vp.dst_h != self.height
                }
                None => true,
            };
            if needs_rebuild {
                unsafe {
                    let content_desc = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
                        InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
                        InputFrameRate: DXGI_RATIONAL {
                            Numerator: 60,
                            Denominator: 1,
                        },
                        InputWidth: src_w.max(1),
                        InputHeight: src_h.max(1),
                        OutputFrameRate: DXGI_RATIONAL {
                            Numerator: 60,
                            Denominator: 1,
                        },
                        OutputWidth: self.width.max(1),
                        OutputHeight: self.height.max(1),
                        Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
                    };
                    let enumerator = self
                        .ctx
                        .video_device
                        .CreateVideoProcessorEnumerator(&content_desc)
                        .map_err(|e| format!("CreateVideoProcessorEnumerator: {e}"))?;
                    let processor = self
                        .ctx
                        .video_device
                        .CreateVideoProcessor(&enumerator, 0)
                        .map_err(|e| format!("CreateVideoProcessor: {e}"))?;

                    let back_buffer: ID3D11Texture2D = self
                        .swap_chain
                        .GetBuffer(0)
                        .map_err(|e| format!("SwapChain::GetBuffer(0): {e}"))?;
                    let ov_desc = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
                        ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
                        Anonymous: D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0 {
                            Texture2D: D3D11_TEX2D_VPOV { MipSlice: 0 },
                        },
                    };
                    let mut output_view: Option<ID3D11VideoProcessorOutputView> = None;
                    self.ctx
                        .video_device
                        .CreateVideoProcessorOutputView(
                            &back_buffer,
                            &enumerator,
                            &ov_desc,
                            Some(&mut output_view),
                        )
                        .map_err(|e| format!("CreateVideoProcessorOutputView: {e}"))?;
                    let output_view =
                        output_view.ok_or("CreateVideoProcessorOutputView returned null")?;

                    self.vp = Some(VideoProcessorState {
                        src_w,
                        src_h,
                        dst_w: self.width,
                        dst_h: self.height,
                        enumerator,
                        processor,
                        output_view,
                    });
                }
            }
            Ok(self.vp.as_ref().expect("video processor initialized"))
        }

        fn resize(&mut self, width: u32, height: u32) -> Result<(), String> {
            let w = width.max(1);
            let h = height.max(1);
            if self.width == w && self.height == h {
                return Ok(());
            }
            self.vp = None;
            unsafe {
                self.swap_chain
                    .ResizeBuffers(2, w, h, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SWAP_CHAIN_FLAG(0))
                    .map_err(|e| format!("ResizeBuffers: {e}"))?;
            }
            self.width = w;
            self.height = h;
            Ok(())
        }

        fn present_nv12(
            &mut self,
            texture: &ID3D11Texture2D,
            subresource: u32,
            src_w: u32,
            src_h: u32,
            fit_mode: FitMode,
        ) -> Result<(), String> {
            let dst_w = self.width;
            let dst_h = self.height;
            let (src_r, dst_r) =
                compute_fit_rects(src_w as i32, src_h as i32, dst_w as i32, dst_h as i32, fit_mode);

            let ctx = Arc::clone(&self.ctx);
            let vp = self.ensure_video_processor(src_w, src_h)?;
            let iv_desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
                FourCC: 0,
                ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0 {
                    Texture2D: D3D11_TEX2D_VPIV {
                        MipSlice: 0,
                        ArraySlice: subresource,
                    },
                },
            };

            unsafe {
                let mut input_view: Option<ID3D11VideoProcessorInputView> = None;
                ctx.video_device
                    .CreateVideoProcessorInputView(
                        texture,
                        &vp.enumerator,
                        &iv_desc,
                        Some(&mut input_view),
                    )
                    .map_err(|e| format!("CreateVideoProcessorInputView: {e}"))?;
                let input_view =
                    input_view.ok_or("CreateVideoProcessorInputView returned null")?;

                let bg = D3D11_VIDEO_COLOR {
                    Anonymous: windows::Win32::Graphics::Direct3D11::D3D11_VIDEO_COLOR_0 {
                        RGBA: D3D11_VIDEO_COLOR_RGBA {
                            R: 0x0B as f32 / 255.0,
                            G: 0x0E as f32 / 255.0,
                            B: 0x14 as f32 / 255.0,
                            A: 1.0,
                        },
                    },
                };
                ctx.video_context
                    .VideoProcessorSetOutputBackgroundColor(&vp.processor, false, &bg);
                ctx.video_context.VideoProcessorSetStreamFrameFormat(
                    &vp.processor,
                    0,
                    D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
                );

                let src_rect = WIN_RECT {
                    left: src_r.x,
                    top: src_r.y,
                    right: src_r.x + src_r.w,
                    bottom: src_r.y + src_r.h,
                };
                let dst_rect = WIN_RECT {
                    left: dst_r.x,
                    top: dst_r.y,
                    right: dst_r.x + dst_r.w,
                    bottom: dst_r.y + dst_r.h,
                };
                ctx.video_context.VideoProcessorSetStreamSourceRect(
                    &vp.processor,
                    0,
                    true,
                    Some(&src_rect),
                );
                ctx.video_context.VideoProcessorSetStreamDestRect(
                    &vp.processor,
                    0,
                    true,
                    Some(&dst_rect),
                );

                let stream = D3D11_VIDEO_PROCESSOR_STREAM {
                    Enable: true.into(),
                    pInputSurface: std::mem::ManuallyDrop::new(Some(input_view)),
                    ..std::mem::zeroed()
                };
                let streams = [stream];
                let blt_res = ctx.video_context.VideoProcessorBlt(
                    &vp.processor,
                    &vp.output_view,
                    0,
                    &streams,
                );
                // Release the ManuallyDrop input view deterministically.
                let mut stream_back = streams;
                std::mem::ManuallyDrop::drop(&mut stream_back[0].pInputSurface);
                blt_res.map_err(|e| format!("VideoProcessorBlt: {e}"))?;

                let hr = self.swap_chain.Present(0, DXGI_PRESENT(0));
                if hr.is_err() {
                    return Err(format!("SwapChain::Present: {hr:?}"));
                }
            }
            Ok(())
        }

        fn release_resources(&mut self) {
            self.vp = None;
            self.ctx.trim();
        }
    }

    struct D3D11WindowHost {
        hwnd: isize,
        presenter: Arc<Mutex<D3D11Presenter>>,
        thread: Option<JoinHandle<()>>,
    }

    impl D3D11WindowHost {
        fn spawn(
            ctx: Arc<SharedD3D11Context>,
            x: i32,
            y: i32,
            width: u32,
            height: u32,
        ) -> VistaraResult<Self> {
            let (tx, rx) = mpsc::channel::<VistaraResult<isize>>();
            let thread = thread::Builder::new()
                .name("vistara-d3d11-host".into())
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

                    let title_w = to_wide("Vistara D3D11 Live Host");
                    let hwnd = CreateWindowExW(
                        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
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
                        null_mut(),
                    );
                    if hwnd.is_null() {
                        let _ = tx.send(Err(VistaraError::Platform(
                            "CreateWindowExW(VistaraD3D11LiveHost) failed".into(),
                        )));
                        return;
                    }

                    if let Err(err) =
                        win_plat::attach_window_to_desktop(hwnd as isize, x, y, width, height)
                    {
                        DestroyWindow(hwnd);
                        let _ = tx.send(Err(err));
                        return;
                    }

                    let _ = tx.send(Ok(hwnd as isize));

                    let mut msg: MSG = std::mem::zeroed();
                    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                })
                .map_err(|e| VistaraError::Platform(format!("spawn d3d11 window thread: {e}")))?;

            let hwnd = rx
                .recv()
                .map_err(|_| VistaraError::Platform("d3d11 window thread exited early".into()))??;

            match D3D11Presenter::new(ctx, hwnd, width, height) {
                Ok(presenter) => Ok(Self {
                    hwnd,
                    presenter: Arc::new(Mutex::new(presenter)),
                    thread: Some(thread),
                }),
                Err(err) => {
                    unsafe {
                        PostMessageW(hwnd as HWND, WM_CLOSE, 0, 0);
                    }
                    let _ = thread.join();
                    Err(err)
                }
            }
        }

        fn destroy(mut self) {
            if let Ok(mut p) = self.presenter.lock() {
                p.release_resources();
            }
            if win_plat::is_window_valid(self.hwnd) {
                unsafe {
                    PostMessageW(self.hwnd as HWND, WM_CLOSE, 0, 0);
                }
            }
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
        }
    }

    struct StreamSub {
        monitor_id: String,
        wallpaper_id: String,
        hwnd: isize,
        presenter: Arc<Mutex<D3D11Presenter>>,
        fit_mode: FitMode,
        paused: bool,
        target_fps: u32,
        on_diag: DiagCallback,
    }

    struct StreamControl {
        stop: AtomicBool,
        subs: Mutex<Vec<StreamSub>>,
        wake: Condvar,
    }

    struct SharedD3D11DecodeStream {
        control: Arc<StreamControl>,
        thread: Mutex<Option<JoinHandle<()>>>,
    }

    impl SharedD3D11DecodeStream {
        fn spawn(
            ctx: Arc<SharedD3D11Context>,
            path: PathBuf,
            first_sub: StreamSub,
        ) -> Result<Self, String> {
            let control = Arc::new(StreamControl {
                stop: AtomicBool::new(false),
                subs: Mutex::new(vec![first_sub]),
                wake: Condvar::new(),
            });
            let ctrl_thread = Arc::clone(&control);
            let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<(), String>>(1);
            let handle = thread::Builder::new()
                .name("vistara-d3d11-decode".into())
                .spawn(move || run_decode_thread(ctx, &path, &ctrl_thread, ready_tx))
                .map_err(|e| format!("spawn d3d11 decode thread: {e}"))?;

            match ready_rx.recv_timeout(Duration::from_secs(3)) {
                Ok(Ok(())) => Ok(Self {
                    control,
                    thread: Mutex::new(Some(handle)),
                }),
                Ok(Err(err)) => {
                    control.stop.store(true, Ordering::SeqCst);
                    control.wake.notify_all();
                    let _ = handle.join();
                    Err(err)
                }
                Err(_) => {
                    control.stop.store(true, Ordering::SeqCst);
                    control.wake.notify_all();
                    Err("D3D11 hardware decoder initialization timed out".into())
                }
            }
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

    fn emit_diag_to_subs(
        ctrl: &StreamControl,
        width: u32,
        height: u32,
        fps: f32,
        state: &str,
        error: Option<&str>,
    ) {
        let batch: Vec<(DiagCallback, super::D3D11VideoDiagnostics)> = ctrl
            .subs
            .lock()
            .map(|subs| {
                subs.iter()
                    .map(|s| {
                        (
                            Arc::clone(&s.on_diag),
                            super::D3D11VideoDiagnostics {
                                monitor_id: s.monitor_id.clone(),
                                wallpaper_id: s.wallpaper_id.clone(),
                                hwnd: s.hwnd,
                                actual_width: width,
                                actual_height: height,
                                actual_fps: fps,
                                video_state: state.to_string(),
                                last_error: error.map(|e| e.to_string()),
                            },
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        for (cb, d) in batch {
            cb(d);
        }
    }

    fn run_decode_thread(
        ctx: Arc<SharedD3D11Context>,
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
                emit_diag_to_subs(ctrl, 0, 0, 0.0, "error", Some(msg));
                if com_ok {
                    CoUninitialize();
                }
                return;
            }

            let mut ready_tx = Some(ready_tx);
            if let Err(err) = decode_loop(&ctx, path, ctrl, &mut ready_tx) {
                if let Some(tx) = ready_tx.take() {
                    let _ = tx.try_send(Err(err.clone()));
                }
                tracing::warn!(
                    path = %path.display(),
                    error = %err,
                    "D3D11 Media Foundation hardware decode stopped with error"
                );
                emit_diag_to_subs(ctrl, 0, 0, 0.0, "error", Some(&err));
            }

            let _ = MFShutdown();
            if com_ok {
                CoUninitialize();
            }
        }
    }

    unsafe fn open_hw_source_reader(
        ctx: &SharedD3D11Context,
        path: &Path,
    ) -> Result<(IMFSourceReader, u32, u32, String), String> {
        let mut attrs: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut attrs, 3).map_err(|e| format!("MFCreateAttributes: {e}"))?;
        let attrs = attrs.ok_or("MFCreateAttributes returned null")?;
        attrs
            .SetUnknown(&MF_SOURCE_READER_D3D_MANAGER, &ctx.dxgi_manager)
            .map_err(|e| format!("SetUnknown(D3D_MANAGER): {e}"))?;
        attrs
            .SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)
            .map_err(|e| format!("SetUINT32(HW transforms=1): {e}"))?;

        let mf_path = normalize_mf_path(path);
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
            .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)
            .map_err(|e| format!("SetGUID(NV12): {e}"))?;
        reader
            .SetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, None, &out_type)
            .map_err(|e| format!("SetCurrentMediaType(NV12): {e}"))?;

        let actual_type = reader
            .GetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32)
            .map_err(|e| format!("GetCurrentMediaType: {e}"))?;
        let packed_size = actual_type
            .GetUINT64(&MF_MT_FRAME_SIZE)
            .map_err(|e| format!("GetUINT64(FRAME_SIZE): {e}"))?;
        let width = (packed_size >> 32) as u32;
        let height = (packed_size & 0xFFFF_FFFF) as u32;
        if width == 0 || height == 0 {
            return Err("Hardware decoder reported zero dimensions".into());
        }
        Ok((reader, width, height, mf_path))
    }

    unsafe fn get_dxgi_texture(dxgi_buf: &IMFDXGIBuffer) -> Result<ID3D11Texture2D, String> {
        let mut raw: *mut core::ffi::c_void = null_mut();
        dxgi_buf
            .GetResource(&ID3D11Texture2D::IID, &mut raw)
            .map_err(|e| format!("IMFDXGIBuffer::GetResource: {e}"))?;
        if raw.is_null() {
            return Err("IMFDXGIBuffer::GetResource returned null".into());
        }
        Ok(ID3D11Texture2D::from_raw(raw))
    }

    unsafe fn decode_loop(
        ctx: &SharedD3D11Context,
        path: &Path,
        ctrl: &StreamControl,
        ready_tx: &mut Option<mpsc::SyncSender<Result<(), String>>>,
    ) -> Result<(), String> {
        let (reader, width, height, mf_path) = open_hw_source_reader(ctx, path)?;
        if let Some(tx) = ready_tx.take() {
            let _ = tx.try_send(Ok(()));
        }
        let mut last_present = Instant::now() - Duration::from_secs(1);
        let mut last_diag = Instant::now() - Duration::from_secs(5);
        let mut fps_window_start = Instant::now();
        let mut fps_frames = 0u32;
        let mut measured_fps = 0.0f32;
        let mut reported_first_frame = false;

        loop {
            if ctrl.stop.load(Ordering::SeqCst) {
                break;
            }

            let target_fps = {
                let mut guard = ctrl.subs.lock().map_err(|_| "stream mutex poisoned")?;
                loop {
                    if ctrl.stop.load(Ordering::SeqCst) || guard.is_empty() {
                        return Ok(());
                    }
                    let max_fps = guard
                        .iter()
                        .filter(|s| !s.paused)
                        .map(|s| s.target_fps.clamp(15, 144))
                        .max();
                    if let Some(fps) = max_fps {
                        break fps;
                    }
                    drop(guard);
                    ctx.trim();
                    emit_diag_to_subs(ctrl, width, height, 0.0, "paused", None);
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

            let interval = compute_frame_interval(target_fps);
            let mut stream_flags = 0u32;
            let mut sample: Option<IMFSample> = None;
            reader
                .ReadSample(
                    MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
                    0,
                    None,
                    Some(&mut stream_flags),
                    None,
                    Some(&mut sample),
                )
                .map_err(|e| format!("ReadSample: {e}"))?;

            if (stream_flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0 {
                let zero = PROPVARIANT::from(0i64);
                reader
                    .SetCurrentPosition(&GUID::zeroed(), &zero)
                    .map_err(|e| format!("SetCurrentPosition(loop): {e}"))?;
                continue;
            }

            let Some(sample) = sample else {
                continue;
            };

            let now = Instant::now();
            let elapsed = now.duration_since(last_present);
            if elapsed < interval {
                let sleep_for = interval.saturating_sub(elapsed);
                if sleep_for > Duration::from_millis(2) {
                    thread::sleep(sleep_for);
                } else {
                    continue;
                }
            }
            last_present = Instant::now();

            // Zero-copy extraction: never call ConvertToContiguousBuffer().
            let buffer = sample
                .GetBufferByIndex(0)
                .map_err(|e| format!("GetBufferByIndex(0): {e}"))?;
            let dxgi_buf: IMFDXGIBuffer = buffer
                .cast()
                .map_err(|e| format!("cast IMFDXGIBuffer (non-GPU sample): {e}"))?;
            let texture: ID3D11Texture2D = get_dxgi_texture(&dxgi_buf)?;
            let subresource = dxgi_buf
                .GetSubresourceIndex()
                .map_err(|e| format!("IMFDXGIBuffer::GetSubresourceIndex: {e}"))?;

            let targets: Vec<(Arc<Mutex<D3D11Presenter>>, FitMode)> = ctrl
                .subs
                .lock()
                .map(|subs| {
                    subs.iter()
                        .filter(|s| !s.paused)
                        .map(|s| (Arc::clone(&s.presenter), s.fit_mode))
                        .collect()
                })
                .unwrap_or_default();

            for (presenter, fit_mode) in targets {
                if let Ok(mut p) = presenter.lock() {
                    if let Err(err) = p.present_nv12(&texture, subresource, width, height, fit_mode) {
                        tracing::warn!(error = %err, "D3D11 present_nv12 failed");
                    }
                }
            }

            fps_frames += 1;
            let fps_elapsed = fps_window_start.elapsed().as_secs_f32();
            if fps_elapsed >= 1.0 {
                measured_fps = fps_frames as f32 / fps_elapsed;
                fps_frames = 0;
                fps_window_start = Instant::now();
            }

            if !reported_first_frame || last_diag.elapsed().as_secs_f32() >= 2.0 {
                if !reported_first_frame {
                    tracing::info!(
                        path = %mf_path,
                        width,
                        height,
                        target_fps,
                        "D3D11 Media Foundation hardware decode active"
                    );
                }
                reported_first_frame = true;
                last_diag = Instant::now();
                emit_diag_to_subs(ctrl, width, height, measured_fps, "playing", None);
            }
        }

        Ok(())
    }

    struct D3D11MonitorEntry {
        host: D3D11WindowHost,
        stream_key: PathBuf,
        wallpaper_id: String,
        fit_mode: FitMode,
        paused: bool,
        target_fps: u32,
        on_diag: DiagCallback,
    }

    #[derive(Default)]
    struct D3D11Inner {
        ctx: Option<Arc<SharedD3D11Context>>,
        monitors: HashMap<String, D3D11MonitorEntry>,
        streams: HashMap<PathBuf, Arc<SharedD3D11DecodeStream>>,
    }

    #[derive(Default)]
    pub struct D3D11VideoManager {
        inner: Mutex<D3D11Inner>,
    }

    impl D3D11VideoManager {
        pub fn new() -> Self {
            Self::default()
        }

        fn ensure_ctx(inner: &mut D3D11Inner) -> VistaraResult<Arc<SharedD3D11Context>> {
            if let Some(ctx) = inner.ctx.as_ref() {
                return Ok(Arc::clone(ctx));
            }
            let ctx = Arc::new(SharedD3D11Context::new()?);
            inner.ctx = Some(Arc::clone(&ctx));
            Ok(ctx)
        }

        pub fn attach_or_update(
            &self,
            req: super::D3D11VideoAttachRequest<'_>,
        ) -> VistaraResult<isize> {
            let stream_key =
                std::fs::canonicalize(req.path).unwrap_or_else(|_| req.path.to_path_buf());
            let mut inner = self
                .inner
                .lock()
                .map_err(|_| VistaraError::Platform("d3d11 video mutex poisoned".into()))?;
            let ctx = Self::ensure_ctx(&mut inner)?;

            let mut old_entry_to_destroy = None;
            let reuse_host = inner
                .monitors
                .get(req.monitor_id)
                .map(|e| win_plat::is_window_valid(e.host.hwnd))
                .unwrap_or(false);

            if !reuse_host {
                old_entry_to_destroy = inner.monitors.remove(req.monitor_id);
            }

            let inner_ref = &mut *inner;
            let hwnd = if let Some(entry) = inner_ref.monitors.get_mut(req.monitor_id) {
                let _ = win_plat::reposition_live_hwnd(
                    entry.host.hwnd,
                    req.x,
                    req.y,
                    req.width,
                    req.height,
                );
                if let Ok(mut p) = entry.host.presenter.lock() {
                    let _ = p.resize(req.width, req.height);
                }
                let old_key = entry.stream_key.clone();
                entry.wallpaper_id = req.wallpaper_id.to_string();
                entry.fit_mode = req.fit_mode;
                entry.paused = req.paused;
                entry.target_fps = req.target_fps.clamp(15, 144);
                entry.on_diag = Arc::clone(&req.on_diag);
                let presenter = Arc::clone(&entry.host.presenter);
                let hwnd = entry.host.hwnd;

                if old_key != stream_key {
                    Self::unsubscribe_and_maybe_stop(&mut inner_ref.streams, &old_key, req.monitor_id);
                    entry.stream_key = stream_key.clone();
                    Self::subscribe_or_spawn(
                        &ctx,
                        &mut inner_ref.streams,
                        stream_key,
                        StreamSub {
                            monitor_id: req.monitor_id.to_string(),
                            wallpaper_id: req.wallpaper_id.to_string(),
                            hwnd,
                            presenter,
                            fit_mode: req.fit_mode,
                            paused: req.paused,
                            target_fps: req.target_fps.clamp(15, 144),
                            on_diag: Arc::clone(&req.on_diag),
                        },
                    )?;
                } else if let Some(stream) = inner_ref.streams.get(&old_key) {
                    if let Ok(mut subs) = stream.control.subs.lock() {
                        if let Some(sub) = subs.iter_mut().find(|s| s.monitor_id == req.monitor_id)
                        {
                            sub.wallpaper_id = req.wallpaper_id.to_string();
                            sub.fit_mode = req.fit_mode;
                            sub.paused = req.paused;
                            sub.target_fps = req.target_fps.clamp(15, 144);
                            sub.on_diag = Arc::clone(&req.on_diag);
                        }
                    }
                    stream.control.wake.notify_all();
                }
                hwnd
            } else {
                let host = D3D11WindowHost::spawn(
                    Arc::clone(&ctx),
                    req.x,
                    req.y,
                    req.width,
                    req.height,
                )?;
                let hwnd = host.hwnd;
                let presenter = Arc::clone(&host.presenter);
                if let Err(err) = Self::subscribe_or_spawn(
                    &ctx,
                    &mut inner.streams,
                    stream_key.clone(),
                    StreamSub {
                        monitor_id: req.monitor_id.to_string(),
                        wallpaper_id: req.wallpaper_id.to_string(),
                        hwnd,
                        presenter,
                        fit_mode: req.fit_mode,
                        paused: req.paused,
                        target_fps: req.target_fps.clamp(15, 144),
                        on_diag: Arc::clone(&req.on_diag),
                    },
                ) {
                    host.destroy();
                    return Err(err);
                }
                inner.monitors.insert(
                    req.monitor_id.to_string(),
                    D3D11MonitorEntry {
                        host,
                        stream_key,
                        wallpaper_id: req.wallpaper_id.to_string(),
                        fit_mode: req.fit_mode,
                        paused: req.paused,
                        target_fps: req.target_fps.clamp(15, 144),
                        on_diag: req.on_diag,
                    },
                );
                hwnd
            };

            drop(inner);
            if let Some(old) = old_entry_to_destroy {
                old.host.destroy();
            }
            Ok(hwnd)
        }

        fn subscribe_or_spawn(
            ctx: &Arc<SharedD3D11Context>,
            streams: &mut HashMap<PathBuf, Arc<SharedD3D11DecodeStream>>,
            key: PathBuf,
            sub: StreamSub,
        ) -> VistaraResult<()> {
            if let Some(stream) = streams.get(&key) {
                if let Ok(mut subs) = stream.control.subs.lock() {
                    subs.retain(|s| s.monitor_id != sub.monitor_id);
                    subs.push(sub);
                }
                stream.control.wake.notify_all();
                return Ok(());
            }
            let stream = Arc::new(
                SharedD3D11DecodeStream::spawn(Arc::clone(ctx), key.clone(), sub)
                    .map_err(VistaraError::Platform)?,
            );
            streams.insert(key, stream);
            Ok(())
        }

        fn unsubscribe_and_maybe_stop(
            streams: &mut HashMap<PathBuf, Arc<SharedD3D11DecodeStream>>,
            key: &Path,
            monitor_id: &str,
        ) {
            let mut should_remove = false;
            if let Some(stream) = streams.get(key) {
                if let Ok(mut subs) = stream.control.subs.lock() {
                    subs.retain(|s| s.monitor_id != monitor_id);
                    should_remove = subs.is_empty();
                }
            }
            if should_remove {
                if let Some(stream) = streams.remove(key) {
                    stream.signal_stop();
                }
            }
        }

        pub fn has_host(&self, monitor_id: &str) -> bool {
            self.inner
                .lock()
                .map(|inner| inner.monitors.contains_key(monitor_id))
                .unwrap_or(false)
        }

        pub fn reposition_host(
            &self,
            monitor_id: &str,
            x: i32,
            y: i32,
            width: u32,
            height: u32,
        ) {
            if let Ok(inner) = self.inner.lock() {
                if let Some(entry) = inner.monitors.get(monitor_id) {
                    let _ = win_plat::reposition_live_hwnd(entry.host.hwnd, x, y, width, height);
                    if let Ok(mut p) = entry.host.presenter.lock() {
                        let _ = p.resize(width, height);
                    }
                }
            }
        }

        pub fn update_monitor(
            &self,
            monitor_id: &str,
            fit_mode: FitMode,
            paused: bool,
            target_fps: u32,
        ) {
            self.update_settings(monitor_id, fit_mode, target_fps);
            self.set_paused(monitor_id, paused);
        }

        pub fn update_settings(&self, monitor_id: &str, fit_mode: FitMode, target_fps: u32) {
            let fps = target_fps.clamp(15, 144);
            if let Ok(mut inner) = self.inner.lock() {
                let key = if let Some(entry) = inner.monitors.get_mut(monitor_id) {
                    entry.fit_mode = fit_mode;
                    entry.target_fps = fps;
                    Some(entry.stream_key.clone())
                } else {
                    None
                };
                if let Some(key) = key {
                    if let Some(stream) = inner.streams.get(&key) {
                        if let Ok(mut subs) = stream.control.subs.lock() {
                            if let Some(sub) = subs.iter_mut().find(|s| s.monitor_id == monitor_id)
                            {
                                sub.fit_mode = fit_mode;
                                sub.target_fps = fps;
                            }
                        }
                        stream.control.wake.notify_all();
                    }
                }
            }
        }

        pub fn set_paused(&self, monitor_id: &str, paused: bool) {
            if let Ok(mut inner) = self.inner.lock() {
                let key = if let Some(entry) = inner.monitors.get_mut(monitor_id) {
                    entry.paused = paused;
                    Some(entry.stream_key.clone())
                } else {
                    None
                };
                if let Some(key) = key {
                    if let Some(stream) = inner.streams.get(&key) {
                        if let Ok(mut subs) = stream.control.subs.lock() {
                            if let Some(sub) = subs.iter_mut().find(|s| s.monitor_id == monitor_id)
                            {
                                sub.paused = paused;
                            }
                        }
                        stream.control.wake.notify_all();
                    }
                }
            }
        }

        pub fn set_all_paused(&self, paused: bool) {
            if let Ok(mut inner) = self.inner.lock() {
                for entry in inner.monitors.values_mut() {
                    entry.paused = paused;
                }
                for stream in inner.streams.values() {
                    if let Ok(mut subs) = stream.control.subs.lock() {
                        for sub in subs.iter_mut() {
                            sub.paused = paused;
                        }
                    }
                    stream.control.wake.notify_all();
                }
                if paused {
                    if let Some(ctx) = inner.ctx.as_ref() {
                        ctx.trim();
                    }
                }
            }
        }

        pub fn reattach_host(
            &self,
            monitor_id: &str,
            x: i32,
            y: i32,
            width: u32,
            height: u32,
        ) -> VistaraResult<Option<isize>> {
            let mut inner = self
                .inner
                .lock()
                .map_err(|_| VistaraError::Platform("d3d11 video mutex poisoned".into()))?;
            let Some(entry) = inner.monitors.get_mut(monitor_id) else {
                return Ok(None);
            };
            win_plat::attach_window_to_desktop(entry.host.hwnd, x, y, width, height)?;
            if let Ok(mut p) = entry.host.presenter.lock() {
                let _ = p.resize(width, height);
            }
            Ok(Some(entry.host.hwnd))
        }

        pub fn remove_host(&self, monitor_id: &str) {
            let removed = if let Ok(mut inner) = self.inner.lock() {
                let entry = inner.monitors.remove(monitor_id);
                if let Some(ref e) = entry {
                    Self::unsubscribe_and_maybe_stop(&mut inner.streams, &e.stream_key, monitor_id);
                }
                if inner.monitors.is_empty() && inner.streams.is_empty() {
                    inner.ctx = None;
                }
                entry
            } else {
                None
            };
            if let Some(entry) = removed {
                entry.host.destroy();
            }
        }

        pub fn remove_all(&self) {
            let (entries, streams, ctx) = if let Ok(mut inner) = self.inner.lock() {
                let entries: Vec<D3D11MonitorEntry> =
                    inner.monitors.drain().map(|(_, v)| v).collect();
                let streams: Vec<Arc<SharedD3D11DecodeStream>> =
                    inner.streams.drain().map(|(_, v)| v).collect();
                let ctx = inner.ctx.take();
                (entries, streams, ctx)
            } else {
                return;
            };
            for s in streams {
                s.stop_and_join();
            }
            for e in entries {
                e.host.destroy();
            }
            if let Some(ctx) = ctx {
                ctx.trim();
            }
        }
    }

    impl Drop for D3D11VideoManager {
        fn drop(&mut self) {
            self.remove_all();
        }
    }

    #[cfg(test)]
    pub fn run_hardware_prototype_probe(video_path: &Path) -> Result<(u32, u32, u32), String> {
        unsafe {
            let com_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let mf_ok = MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET).is_ok();
            if !mf_ok {
                if com_ok {
                    CoUninitialize();
                }
                return Err("MFStartup failed".into());
            }

            let res = (|| -> Result<(u32, u32, u32), String> {
                let ctx = SharedD3D11Context::new().map_err(|e| e.to_string())?;
                let (reader, w, h, mf_path) = open_hw_source_reader(&ctx, video_path)?;
                let mut stream_flags = 0u32;
                let mut sample: Option<IMFSample> = None;
                reader
                    .ReadSample(
                        MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
                        0,
                        None,
                        Some(&mut stream_flags),
                        None,
                        Some(&mut sample),
                    )
                    .map_err(|e| format!("ReadSample: {e}"))?;
                let sample = sample.ok_or("ReadSample returned None")?;
                let buffer = sample
                    .GetBufferByIndex(0)
                    .map_err(|e| format!("GetBufferByIndex: {e}"))?;
                let dxgi_buf: IMFDXGIBuffer = buffer
                    .cast()
                    .map_err(|e| format!("cast IMFDXGIBuffer: {e}"))?;
                let texture: ID3D11Texture2D = get_dxgi_texture(&dxgi_buf)?;
                let subresource = dxgi_buf
                    .GetSubresourceIndex()
                    .map_err(|e| format!("GetSubresourceIndex: {e}"))?;
                tracing::info!(path = %mf_path, width = w, height = h, subresource, "Prototype NV12 GPU sample decoded");
                let _ = texture;
                Ok((w, h, subresource))
            })();

            let _ = MFShutdown();
            if com_ok {
                CoUninitialize();
            }
            res
        }
    }
}

#[cfg(not(windows))]
mod win_impl {
    use super::*;

    #[derive(Default)]
    pub struct D3D11VideoManager;

    impl D3D11VideoManager {
        pub fn new() -> Self {
            Self
        }
        pub fn attach_or_update(&self, _req: D3D11VideoAttachRequest<'_>) -> VistaraResult<isize> {
            Err(crate::error::VistaraError::Platform(
                "D3D11 video renderer is only available on Windows".into(),
            ))
        }
        pub fn has_host(&self, _monitor_id: &str) -> bool {
            false
        }
        pub fn reposition_host(
            &self,
            _monitor_id: &str,
            _x: i32,
            _y: i32,
            _width: u32,
            _height: u32,
        ) {
        }
        pub fn update_monitor(
            &self,
            _monitor_id: &str,
            _fit_mode: FitMode,
            _paused: bool,
            _target_fps: u32,
        ) {
        }
        pub fn update_settings(&self, _monitor_id: &str, _fit_mode: FitMode, _target_fps: u32) {}
        pub fn set_paused(&self, _monitor_id: &str, _paused: bool) {}
        pub fn set_all_paused(&self, _paused: bool) {}
        pub fn reattach_host(
            &self,
            _monitor_id: &str,
            _x: i32,
            _y: i32,
            _width: u32,
            _height: u32,
        ) -> VistaraResult<Option<isize>> {
            Ok(None)
        }
        pub fn remove_host(&self, _monitor_id: &str) {}
        pub fn remove_all(&self) {}
    }
}

pub use win_impl::D3D11VideoManager;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_d3d11_video_hardware_decode_prototype() {
        #[cfg(windows)]
        {
            let sample = Path::new(
                r"C:\Users\ahsan\AppData\Local\Vistara\library\ef6fe175-4b09-487d-b6a0-d6ba4261b128.mp4",
            );
            if !sample.is_file() {
                println!("Skipping hardware prototype probe: sample MP4 not present");
                return;
            }
            let res = win_impl::run_hardware_prototype_probe(sample);
            match res {
                Ok((w, h, sub)) => {
                    println!("SUCCESS: Hardware NV12 GPU frame decoded: {w}x{h} subresource={sub}");
                    assert!(w > 0 && h > 0);
                }
                Err(err) => {
                    panic!("Hardware prototype probe FAILED: {err}");
                }
            }
        }
    }
}
