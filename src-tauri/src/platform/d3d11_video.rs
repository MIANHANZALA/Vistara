#[cfg(any(test, not(windows)))]
use std::path::Path;
#[cfg(any(test, windows))]
use std::path::PathBuf;

fn make_stream_key(path: &std::path::Path, playback_speed: f32) -> PathBuf {
    PathBuf::from(format!(
        "{}@{}x",
        path.display(),
        (playback_speed.clamp(0.25, 4.0) * 100.0).round() as u32
    ))
}

#[cfg(not(windows))]
use crate::error::VistaraResult;
use crate::platform::cpu_video::{
    compute_fit_rects, compute_frame_interval, normalize_mf_path, CpuVideoAttachRequest,
    CpuVideoDiagnostics, DiagCallback,
};

fn should_evict_dead_stream(alive: bool) -> bool {
    !alive
}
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
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{mpsc, Arc, Condvar, Mutex};
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};

    use windows::core::{s, Interface, GUID, HSTRING, PROPVARIANT};
    use windows::Win32::Foundation::HWND as WIN_HWND;
    use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
    use windows::Win32::Graphics::Direct3D::{
        ID3DBlob, D3D11_SRV_DIMENSION_TEXTURE2D, D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0,
        D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST,
    };
    use windows::Win32::Graphics::Direct3D11::{
        D3D11CreateDevice, ID3D11Buffer, ID3D11Device, ID3D11DeviceContext, ID3D11Multithread,
        ID3D11PixelShader, ID3D11RenderTargetView, ID3D11SamplerState, ID3D11ShaderResourceView,
        ID3D11Texture2D, ID3D11VertexShader, D3D11_BIND_CONSTANT_BUFFER,
        D3D11_BIND_SHADER_RESOURCE, D3D11_BUFFER_DESC, D3D11_COMPARISON_NEVER,
        D3D11_CPU_ACCESS_WRITE, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_FILTER_MIN_MAG_MIP_LINEAR,
        D3D11_MAPPED_SUBRESOURCE, D3D11_MAP_WRITE_DISCARD, D3D11_SAMPLER_DESC, D3D11_SDK_VERSION,
        D3D11_SHADER_RESOURCE_VIEW_DESC, D3D11_SHADER_RESOURCE_VIEW_DESC_0, D3D11_TEX2D_SRV,
        D3D11_TEXTURE2D_DESC, D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_USAGE_DEFAULT,
        D3D11_USAGE_DYNAMIC, D3D11_VIEWPORT,
    };
    use windows::Win32::Graphics::DirectComposition::{
        DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
    };
    use windows::Win32::Graphics::Dxgi::Common::{
        DXGI_ALPHA_MODE_IGNORE, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_NV12,
        DXGI_FORMAT_R8G8_UNORM, DXGI_FORMAT_R8_UNORM, DXGI_SAMPLE_DESC,
    };
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, IDXGIAdapter, IDXGIDevice, IDXGIDevice3, IDXGIFactory2, IDXGIFactory6,
        IDXGISwapChain1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_GPU_PREFERENCE_MINIMUM_POWER,
        DXGI_PRESENT, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG,
        DXGI_SWAP_EFFECT_FLIP_DISCARD, DXGI_USAGE_RENDER_TARGET_OUTPUT,
    };
    use windows::Win32::Media::MediaFoundation::{
        IMFAttributes, IMFDXGIBuffer, IMFDXGIDeviceManager, IMFSample, IMFSourceReader,
        MFCreateAttributes, MFCreateDXGIDeviceManager, MFCreateMediaType,
        MFCreateSourceReaderFromURL, MFMediaType_Video, MFShutdown, MFStartup, MFVideoFormat_NV12,
        MFSTARTUP_NOSOCKET, MF_LOW_LATENCY, MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE,
        MF_MT_TRANSFER_FUNCTION, MF_MT_VIDEO_NOMINAL_RANGE, MF_MT_YUV_MATRIX,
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

    use super::{
        compute_fit_rects, compute_frame_interval, make_stream_key, normalize_mf_path,
        should_evict_dead_stream, DiagCallback,
    };
    use crate::error::{VistaraError, VistaraResult};
    use crate::platform::cpu_video::unsubscribe_matching;
    use crate::platform::{windows as win_plat, FitMode};

    const CLASS_NAME: &str = "VistaraD3D11LiveHost";
    const BG_COLOR: [f32; 4] = [
        0x0B as f32 / 255.0,
        0x0E as f32 / 255.0,
        0x14 as f32 / 255.0,
        1.0,
    ];

    const NV12_HLSL: &str = r#"
cbuffer FitParams : register(b0) {
    float4 uvRect;      // x = u0, y = v0, z = uScale, w = vScale
    float4 colorParams; // x = matrix (0=BT.709, 1=BT.601, 2=BT.2020), y = range (0=limited, 1=full)
};

struct VSOut {
    float4 pos : SV_Position;
    float2 uv  : TEXCOORD0;
};

VSOut VSMain(uint id : SV_VertexID) {
    VSOut o;
    float2 p = float2((id == 2) ? 3.0 : -1.0, (id == 1) ? 3.0 : -1.0);
    o.pos = float4(p, 0.0, 1.0);
    float2 t = float2((p.x + 1.0) * 0.5, 1.0 - (p.y + 1.0) * 0.5);
    o.uv = uvRect.xy + t * uvRect.zw;
    return o;
}

Texture2D<float>  texY  : register(t0);
Texture2D<float2> texUV : register(t1);
SamplerState      samp  : register(s0);

float4 PSMain(VSOut i) : SV_Target {
    float rawY = texY.Sample(samp, i.uv);
    float2 rawUV = texUV.Sample(samp, i.uv);
    bool fullRange = colorParams.y > 0.5;
    float y = fullRange ? rawY : (rawY - 16.0 / 255.0) * (255.0 / 219.0);
    float2 uv = fullRange ? (rawUV - 0.5) : (rawUV - 128.0 / 255.0) * (255.0 / 224.0);

    float3 rgb;
    if (colorParams.x > 1.5) {
        // BT.2020 SDR
        rgb.r = y + 1.4746 * uv.y;
        rgb.g = y - 0.16455 * uv.x - 0.57135 * uv.y;
        rgb.b = y + 1.8814 * uv.x;
    } else if (colorParams.x > 0.5) {
        // BT.601
        rgb.r = y + 1.4020 * uv.y;
        rgb.g = y - 0.344136 * uv.x - 0.714136 * uv.y;
        rgb.b = y + 1.7720 * uv.x;
    } else {
        // BT.709 (default)
        rgb.r = y + 1.5748 * uv.y;
        rgb.g = y - 0.187324 * uv.x - 0.468124 * uv.y;
        rgb.b = y + 1.8556 * uv.x;
    }
    return float4(saturate(rgb), 1.0);
}
"#;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct FitParams {
        uv_rect: [f32; 4],
        color_params: [f32; 4],
    }

    pub(crate) fn is_dxgi_device_lost_error(msg: &str) -> bool {
        let lower = msg.to_ascii_lowercase();
        lower.contains("0x887a0005")
            || lower.contains("0x887a0007")
            || lower.contains("device_removed")
            || lower.contains("device_reset")
    }

    pub(crate) fn resolve_color_params(
        yuv_matrix: u32,
        nominal_range: u32,
        transfer_fn: u32,
    ) -> Result<[f32; 4], String> {
        // MFVideoTransFunc_2084 (PQ) = 16, MFVideoTransFunc_HLG = 18
        if transfer_fn == 16 || transfer_fn == 18 {
            return Err(format!(
                "Unsupported HDR transfer function ({transfer_fn}); falling back from NV12 SDR shader"
            ));
        }
        // MFVideoTransferMatrix_BT709 = 1, BT601 = 2, SMPTE240M = 3, BT2020_10 = 4, BT2020_12 = 5
        let matrix = match yuv_matrix {
            2 | 3 => 1.0, // BT.601
            4 | 5 => 2.0, // BT.2020
            _ => 0.0,     // BT.709 default
        };
        // MFNominalRange_0_255 (full) = 1, MFNominalRange_16_235 (limited) = 2
        let range = if nominal_range == 1 { 1.0 } else { 0.0 };
        Ok([matrix, range, 0.0, 0.0])
    }

    unsafe fn select_preferred_hardware_adapter() -> Option<IDXGIAdapter> {
        let factory: IDXGIFactory6 = CreateDXGIFactory1().ok()?;
        let adapter = factory
            .EnumAdapterByGpuPreference::<IDXGIAdapter>(0, DXGI_GPU_PREFERENCE_MINIMUM_POWER)
            .ok()?;
        let desc = adapter.GetDesc().ok()?;
        if (desc.VendorId == 0x1414 && desc.DeviceId == 0x008C)
            || (factory
                .EnumAdapters1(0)
                .ok()
                .and_then(|a| a.GetDesc1().ok())
                .map(|d| d.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0)
                .unwrap_or(false))
        {
            return None;
        }
        Some(adapter)
    }

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    unsafe fn compile_shader(
        source: &str,
        entry: windows::core::PCSTR,
        target: windows::core::PCSTR,
    ) -> VistaraResult<ID3DBlob> {
        let mut blob: Option<ID3DBlob> = None;
        let mut err_blob: Option<ID3DBlob> = None;
        let res = D3DCompile(
            source.as_ptr() as *const _,
            source.len(),
            None,
            None,
            None,
            entry,
            target,
            0,
            0,
            &mut blob,
            Some(&mut err_blob),
        );
        if let Err(e) = res {
            let msg = if let Some(eb) = err_blob {
                let slice = std::slice::from_raw_parts(
                    eb.GetBufferPointer() as *const u8,
                    eb.GetBufferSize(),
                );
                String::from_utf8_lossy(slice).trim().to_string()
            } else {
                e.to_string()
            };
            return Err(VistaraError::Platform(format!("D3DCompile failed: {msg}")));
        }
        blob.ok_or_else(|| VistaraError::Platform("D3DCompile returned null blob".into()))
    }

    struct SharedNv12Surface {
        width: u32,
        height: u32,
        texture: ID3D11Texture2D,
        srv_y: ID3D11ShaderResourceView,
        srv_uv: ID3D11ShaderResourceView,
    }

    struct SharedD3D11Context {
        device: ID3D11Device,
        context: ID3D11DeviceContext,
        dxgi_factory: IDXGIFactory2,
        dxgi_manager: IMFDXGIDeviceManager,
        _reset_token: u32,
        dcomp_device: IDCompositionDevice,
        vs: ID3D11VertexShader,
        ps: ID3D11PixelShader,
        sampler: ID3D11SamplerState,
        fit_cb: ID3D11Buffer,
        draw_lock: Mutex<()>,
        active_unpaused_streams: AtomicUsize,
        context_lost: AtomicBool,
    }

    unsafe impl Send for SharedD3D11Context {}
    unsafe impl Sync for SharedD3D11Context {}

    struct ActiveDecodeStream<'a> {
        ctx: &'a SharedD3D11Context,
        counted: bool,
    }

    impl Drop for ActiveDecodeStream<'_> {
        fn drop(&mut self) {
            if self.counted
                && self
                    .ctx
                    .active_unpaused_streams
                    .fetch_sub(1, Ordering::SeqCst)
                    == 1
            {
                self.ctx.trim();
            }
        }
    }

    impl SharedD3D11Context {
        fn new() -> VistaraResult<Self> {
            unsafe {
                let feature_levels = [D3D_FEATURE_LEVEL_11_0];
                let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT;
                let mut device: Option<ID3D11Device> = None;
                let mut context: Option<ID3D11DeviceContext> = None;
                let preferred = select_preferred_hardware_adapter();
                let driver_type = if preferred.is_some() {
                    windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN
                } else {
                    D3D_DRIVER_TYPE_HARDWARE
                };
                D3D11CreateDevice(
                    preferred.as_ref(),
                    driver_type,
                    None,
                    flags,
                    Some(&feature_levels),
                    D3D11_SDK_VERSION,
                    Some(&mut device),
                    None,
                    Some(&mut context),
                )
                .map_err(|e| VistaraError::Platform(format!("D3D11CreateDevice: {e}")))?;

                let device = device.ok_or_else(|| {
                    VistaraError::Platform("D3D11CreateDevice returned null".into())
                })?;
                let context = context.ok_or_else(|| {
                    VistaraError::Platform("D3D11CreateDevice returned null context".into())
                })?;

                let multithread: ID3D11Multithread = context
                    .cast()
                    .map_err(|e| VistaraError::Platform(format!("cast ID3D11Multithread: {e}")))?;
                let _ = multithread.SetMultithreadProtected(true);

                let dxgi_device: IDXGIDevice = device
                    .cast()
                    .map_err(|e| VistaraError::Platform(format!("cast IDXGIDevice: {e}")))?;
                if let Ok(dxgi_device1) =
                    device.cast::<windows::Win32::Graphics::Dxgi::IDXGIDevice1>()
                {
                    let _ = dxgi_device1.SetMaximumFrameLatency(1);
                }
                let adapter = dxgi_device
                    .GetAdapter()
                    .map_err(|e| VistaraError::Platform(format!("GetAdapter: {e}")))?;
                let dxgi_factory: IDXGIFactory2 = adapter.GetParent().map_err(|e| {
                    VistaraError::Platform(format!("GetParent(IDXGIFactory2): {e}"))
                })?;

                let mut reset_token = 0u32;
                let mut dxgi_manager: Option<IMFDXGIDeviceManager> = None;
                MFCreateDXGIDeviceManager(&mut reset_token, &mut dxgi_manager).map_err(|e| {
                    VistaraError::Platform(format!("MFCreateDXGIDeviceManager: {e}"))
                })?;
                let dxgi_manager = dxgi_manager.ok_or_else(|| {
                    VistaraError::Platform("MFCreateDXGIDeviceManager returned null".into())
                })?;
                dxgi_manager
                    .ResetDevice(&device, reset_token)
                    .map_err(|e| VistaraError::Platform(format!("ResetDevice: {e}")))?;

                let dcomp_device: IDCompositionDevice = DCompositionCreateDevice(&dxgi_device)
                    .map_err(|e| {
                        VistaraError::Platform(format!("DCompositionCreateDevice: {e}"))
                    })?;

                let vs_blob = compile_shader(NV12_HLSL, s!("VSMain"), s!("vs_5_0"))?;
                let ps_blob = compile_shader(NV12_HLSL, s!("PSMain"), s!("ps_5_0"))?;
                let vs_bytes = std::slice::from_raw_parts(
                    vs_blob.GetBufferPointer() as *const u8,
                    vs_blob.GetBufferSize(),
                );
                let ps_bytes = std::slice::from_raw_parts(
                    ps_blob.GetBufferPointer() as *const u8,
                    ps_blob.GetBufferSize(),
                );
                let mut vs: Option<ID3D11VertexShader> = None;
                device
                    .CreateVertexShader(vs_bytes, None, Some(&mut vs))
                    .map_err(|e| VistaraError::Platform(format!("CreateVertexShader: {e}")))?;
                let vs = vs.ok_or_else(|| {
                    VistaraError::Platform("CreateVertexShader returned null".into())
                })?;
                let mut ps: Option<ID3D11PixelShader> = None;
                device
                    .CreatePixelShader(ps_bytes, None, Some(&mut ps))
                    .map_err(|e| VistaraError::Platform(format!("CreatePixelShader: {e}")))?;
                let ps = ps.ok_or_else(|| {
                    VistaraError::Platform("CreatePixelShader returned null".into())
                })?;

                let samp_desc = D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                    AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                    MipLODBias: 0.0,
                    MaxAnisotropy: 1,
                    ComparisonFunc: D3D11_COMPARISON_NEVER,
                    BorderColor: [0.0; 4],
                    MinLOD: 0.0,
                    MaxLOD: f32::MAX,
                };
                let mut sampler: Option<ID3D11SamplerState> = None;
                device
                    .CreateSamplerState(&samp_desc, Some(&mut sampler))
                    .map_err(|e| VistaraError::Platform(format!("CreateSamplerState: {e}")))?;
                let sampler = sampler.ok_or_else(|| {
                    VistaraError::Platform("CreateSamplerState returned null".into())
                })?;

                let cb_desc = D3D11_BUFFER_DESC {
                    ByteWidth: std::mem::size_of::<FitParams>() as u32,
                    Usage: D3D11_USAGE_DYNAMIC,
                    BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                    CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                    MiscFlags: 0,
                    StructureByteStride: 0,
                };
                let mut fit_cb: Option<ID3D11Buffer> = None;
                device
                    .CreateBuffer(&cb_desc, None, Some(&mut fit_cb))
                    .map_err(|e| VistaraError::Platform(format!("CreateBuffer(fit_cb): {e}")))?;
                let fit_cb = fit_cb
                    .ok_or_else(|| VistaraError::Platform("CreateBuffer returned null".into()))?;

                Ok(Self {
                    device,
                    context,
                    dxgi_factory,
                    dxgi_manager,
                    _reset_token: reset_token,
                    dcomp_device,
                    vs,
                    ps,
                    sampler,
                    fit_cb,
                    draw_lock: Mutex::new(()),
                    active_unpaused_streams: AtomicUsize::new(0),
                    context_lost: AtomicBool::new(false),
                })
            }
        }

        fn create_shared_nv12_surface(
            &self,
            width: u32,
            height: u32,
        ) -> Result<SharedNv12Surface, String> {
            unsafe {
                let desc = D3D11_TEXTURE2D_DESC {
                    Width: width.max(2),
                    Height: height.max(2),
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_NV12,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                    CPUAccessFlags: 0,
                    MiscFlags: 0,
                };
                let mut texture: Option<ID3D11Texture2D> = None;
                self.device
                    .CreateTexture2D(&desc, None, Some(&mut texture))
                    .map_err(|e| format!("CreateTexture2D(NV12): {e}"))?;
                let texture = texture.ok_or("CreateTexture2D(NV12) returned null")?;

                let y_desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
                    Format: DXGI_FORMAT_R8_UNORM,
                    ViewDimension: D3D11_SRV_DIMENSION_TEXTURE2D,
                    Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                        Texture2D: D3D11_TEX2D_SRV {
                            MostDetailedMip: 0,
                            MipLevels: 1,
                        },
                    },
                };
                let mut srv_y: Option<ID3D11ShaderResourceView> = None;
                self.device
                    .CreateShaderResourceView(&texture, Some(&y_desc), Some(&mut srv_y))
                    .map_err(|e| format!("CreateSRV(NV12 Y): {e}"))?;
                let srv_y = srv_y.ok_or("CreateSRV(NV12 Y) returned null")?;

                let uv_desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
                    Format: DXGI_FORMAT_R8G8_UNORM,
                    ViewDimension: D3D11_SRV_DIMENSION_TEXTURE2D,
                    Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                        Texture2D: D3D11_TEX2D_SRV {
                            MostDetailedMip: 0,
                            MipLevels: 1,
                        },
                    },
                };
                let mut srv_uv: Option<ID3D11ShaderResourceView> = None;
                self.device
                    .CreateShaderResourceView(&texture, Some(&uv_desc), Some(&mut srv_uv))
                    .map_err(|e| format!("CreateSRV(NV12 UV): {e}"))?;
                let srv_uv = srv_uv.ok_or("CreateSRV(NV12 UV) returned null")?;

                Ok(SharedNv12Surface {
                    width,
                    height,
                    texture,
                    srv_y,
                    srv_uv,
                })
            }
        }

        fn trim(&self) {
            if let Ok(_guard) = self.draw_lock.lock() {
                unsafe {
                    self.context.ClearState();
                    self.context.Flush();
                    if let Ok(dxgi3) = self.device.cast::<IDXGIDevice3>() {
                        dxgi3.Trim();
                    }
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

    struct D3D11Presenter {
        ctx: Arc<SharedD3D11Context>,
        _dcomp_target: IDCompositionTarget,
        _dcomp_visual: IDCompositionVisual,
        swap_chain: IDXGISwapChain1,
        rtv: Option<ID3D11RenderTargetView>,
        width: u32,
        height: u32,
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

                let back_buffer: ID3D11Texture2D = swap_chain
                    .GetBuffer(0)
                    .map_err(|e| VistaraError::Platform(format!("SwapChain::GetBuffer(0): {e}")))?;
                let mut rtv = None;
                ctx.device
                    .CreateRenderTargetView(&back_buffer, None, Some(&mut rtv))
                    .map_err(|e| VistaraError::Platform(format!("CreateRenderTargetView: {e}")))?;
                let rtv = rtv.ok_or_else(|| {
                    VistaraError::Platform("CreateRenderTargetView returned null".into())
                })?;

                Ok(Self {
                    ctx,
                    _dcomp_target: target,
                    _dcomp_visual: visual,
                    swap_chain,
                    rtv: Some(rtv),
                    width: w,
                    height: h,
                })
            }
        }

        fn resize(&mut self, width: u32, height: u32) -> Result<(), String> {
            let w = width.max(1);
            let h = height.max(1);
            if self.width == w && self.height == h {
                return Ok(());
            }
            unsafe {
                let _draw_guard = self
                    .ctx
                    .draw_lock
                    .lock()
                    .map_err(|_| "d3d11 draw mutex poisoned")?;
                self.ctx.context.OMSetRenderTargets(Some(&[None]), None);
                self.rtv = None;
                self.swap_chain
                    .ResizeBuffers(2, w, h, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SWAP_CHAIN_FLAG(0))
                    .map_err(|e| format!("ResizeBuffers: {e}"))?;
                let back_buffer: ID3D11Texture2D = self
                    .swap_chain
                    .GetBuffer(0)
                    .map_err(|e| format!("SwapChain::GetBuffer(0): {e}"))?;
                let mut rtv = None;
                self.ctx
                    .device
                    .CreateRenderTargetView(&back_buffer, None, Some(&mut rtv))
                    .map_err(|e| format!("CreateRenderTargetView: {e}"))?;
                self.rtv = Some(rtv.ok_or("CreateRenderTargetView returned null")?);
            }
            self.width = w;
            self.height = h;
            Ok(())
        }

        fn present_nv12_srv(
            &mut self,
            surface: &SharedNv12Surface,
            src_w: u32,
            src_h: u32,
            fit_mode: FitMode,
            color_params: [f32; 4],
        ) -> Result<(), String> {
            let dst_w = self.width;
            let dst_h = self.height;
            let (src_r, dst_r) = compute_fit_rects(
                src_w as i32,
                src_h as i32,
                dst_w as i32,
                dst_h as i32,
                fit_mode,
            );

            let tex_w = surface.width.max(1) as f32;
            let tex_h = surface.height.max(1) as f32;
            let fit = FitParams {
                uv_rect: [
                    src_r.x as f32 / tex_w,
                    src_r.y as f32 / tex_h,
                    src_r.w as f32 / tex_w,
                    src_r.h as f32 / tex_h,
                ],
                color_params,
            };

            let _draw_guard = self
                .ctx
                .draw_lock
                .lock()
                .map_err(|_| "d3d11 draw mutex poisoned")?;

            unsafe {
                if self.rtv.is_none() {
                    let back_buffer: ID3D11Texture2D = self
                        .swap_chain
                        .GetBuffer(0)
                        .map_err(|e| format!("SwapChain::GetBuffer(0): {e}"))?;
                    let mut rtv = None;
                    self.ctx
                        .device
                        .CreateRenderTargetView(&back_buffer, None, Some(&mut rtv))
                        .map_err(|e| format!("CreateRenderTargetView: {e}"))?;
                    self.rtv = Some(rtv.ok_or("CreateRenderTargetView returned null")?);
                }
                let rtv = self.rtv.as_ref().ok_or("RTV unavailable")?.clone();

                let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
                self.ctx
                    .context
                    .Map(
                        &self.ctx.fit_cb,
                        0,
                        D3D11_MAP_WRITE_DISCARD,
                        0,
                        Some(&mut mapped),
                    )
                    .map_err(|e| format!("Map(fit_cb): {e}"))?;
                std::ptr::copy_nonoverlapping(&fit, mapped.pData as *mut FitParams, 1);
                self.ctx.context.Unmap(&self.ctx.fit_cb, 0);

                let ctx = &self.ctx.context;
                let rtvs = [Some(rtv.clone())];
                ctx.OMSetRenderTargets(Some(&rtvs), None);
                if dst_r.x > 0 || dst_r.y > 0 || dst_r.w < dst_w as i32 || dst_r.h < dst_h as i32 {
                    ctx.ClearRenderTargetView(&rtv, &BG_COLOR);
                }
                let vp = D3D11_VIEWPORT {
                    TopLeftX: dst_r.x as f32,
                    TopLeftY: dst_r.y as f32,
                    Width: dst_r.w.max(1) as f32,
                    Height: dst_r.h.max(1) as f32,
                    MinDepth: 0.0,
                    MaxDepth: 1.0,
                };
                ctx.RSSetViewports(Some(&[vp]));
                ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                ctx.IASetInputLayout(None);
                ctx.VSSetShader(&self.ctx.vs, None);
                let cbs = [Some(self.ctx.fit_cb.clone())];
                ctx.VSSetConstantBuffers(0, Some(&cbs));
                ctx.PSSetShader(&self.ctx.ps, None);
                ctx.PSSetConstantBuffers(0, Some(&cbs));
                let srvs = [Some(surface.srv_y.clone()), Some(surface.srv_uv.clone())];
                ctx.PSSetShaderResources(0, Some(&srvs));
                let samps = [Some(self.ctx.sampler.clone())];
                ctx.PSSetSamplers(0, Some(&samps));
                ctx.Draw(3, 0);

                // Unbind immediately so D3D11 doesn't retain references to SRVs/RTV.
                ctx.PSSetShaderResources(0, Some(&[None, None]));
                ctx.OMSetRenderTargets(Some(&[None]), None);

                let hr = self.swap_chain.Present(0, DXGI_PRESENT(0));
                if hr.is_err() {
                    let code = hr.0 as u32;
                    if code == 0x887A0005 || code == 0x887A0007 {
                        self.ctx.context_lost.store(true, Ordering::SeqCst);
                    }
                    return Err(format!("SwapChain::Present: {hr:?}"));
                }
            }
            Ok(())
        }

        fn release_resources(&mut self) {
            self.rtv = None;
            // BUG-06: Do not call ctx.trim() unconditionally when releasing a single monitor;
            // D3D11VideoManager trims only when all monitors are paused or removed.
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
        generation: u64,
        monitor_id: String,
        wallpaper_id: String,
        hwnd: isize,
        presenter: Arc<Mutex<D3D11Presenter>>,
        fit_mode: FitMode,
        paused: bool,
        target_fps: u32,
        playback_speed: f32,
        pacer: crate::platform::cpu_video::FramePacer,
        on_diag: DiagCallback,
    }

    type PresentTarget = (Arc<Mutex<D3D11Presenter>>, FitMode);

    struct StreamControl {
        stop: AtomicBool,
        alive: AtomicBool,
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
                alive: AtomicBool::new(true),
                subs: Mutex::new(vec![first_sub]),
                wake: Condvar::new(),
            });
            let ctrl_thread = Arc::clone(&control);
            let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<(), String>>(1);
            let handle = thread::Builder::new()
                .name("vistara-d3d11-decode".into())
                .spawn(move || run_decode_thread(ctx, &path, &ctrl_thread, ready_tx))
                .map_err(|e| format!("spawn d3d11 decode thread: {e}"))?;

            match ready_rx.recv_timeout(Duration::from_secs(4)) {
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
                    Err("D3D11 hardware decoder initialization timed out".into())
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
                                generation: s.generation,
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
                ctrl.alive.store(false, Ordering::Release);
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
            ctrl.alive.store(false, Ordering::Release);

            let _ = MFShutdown();
            if com_ok {
                CoUninitialize();
            }
        }
    }

    unsafe fn open_hw_source_reader(
        ctx: &SharedD3D11Context,
        path: &Path,
    ) -> Result<(IMFSourceReader, u32, u32, [f32; 4], String), String> {
        let mut attrs: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut attrs, 3).map_err(|e| format!("MFCreateAttributes: {e}"))?;
        let attrs = attrs.ok_or("MFCreateAttributes returned null")?;
        attrs
            .SetUnknown(&MF_SOURCE_READER_D3D_MANAGER, &ctx.dxgi_manager)
            .map_err(|e| format!("SetUnknown(D3D_MANAGER): {e}"))?;
        attrs
            .SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)
            .map_err(|e| format!("SetUINT32(HW transforms=1): {e}"))?;
        // Hint low-latency decode to shrink internal DXVA frame buffer queues.
        let _ = attrs.SetUINT32(&MF_LOW_LATENCY, 1);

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
            .SetCurrentMediaType(
                MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
                None,
                &out_type,
            )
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
        let yuv_matrix = actual_type.GetUINT32(&MF_MT_YUV_MATRIX).unwrap_or(1);
        let nominal_range = actual_type
            .GetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE)
            .unwrap_or(2);
        let transfer_fn = actual_type.GetUINT32(&MF_MT_TRANSFER_FUNCTION).unwrap_or(0);
        let color_params = resolve_color_params(yuv_matrix, nominal_range, transfer_fn)?;
        Ok((reader, width, height, color_params, mf_path))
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
        let (initial_reader, mut width, mut height, mut color_params, mf_path) =
            open_hw_source_reader(ctx, path)?;
        let start_all_paused = ctrl
            .subs
            .lock()
            .map(|subs| subs.iter().all(|s| s.paused))
            .unwrap_or(false);
        if start_all_paused {
            if let Some(tx) = ready_tx.take() {
                let _ = tx.try_send(Ok(()));
            }
        }
        let mut reader = if start_all_paused {
            None
        } else {
            Some(initial_reader)
        };
        let mut stream_paused = start_all_paused;
        if !start_all_paused {
            ctx.active_unpaused_streams.fetch_add(1, Ordering::SeqCst);
        }
        let mut activity = ActiveDecodeStream {
            ctx,
            counted: !start_all_paused,
        };
        let mut last_pts_100ns = 0i64;
        let mut shared_nv12: Option<SharedNv12Surface> = None;
        let mut clock = crate::platform::cpu_video::PlaybackClock::new(0, 1.0, false);
        let mut clock_initialized = false;
        let mut last_diag = Instant::now() - Duration::from_secs(5);
        let mut fps_window_start = Instant::now();
        let mut fps_frames = 0u32;
        let mut measured_fps = 0.0f32;
        let mut reported_first_frame = false;
        let mut loop_started = Instant::now();
        let mut loop_count = 0u64;
        let mut frames_presented = 0u64;
        let mut frames_pacing_skipped = 0u64;
        let mut frames_late_resyncs = 0u64;
        let mut inter_present_total = 0.0f64;
        let mut jitter_ms_max = 0.0f64;
        let mut previous_present: Option<Instant> = None;
        let mut timer_guard: Option<crate::platform::cpu_video::HighResTimerGuard> = None;

        loop {
            if ctrl.stop.load(Ordering::SeqCst) {
                break;
            }

            let active_speed = {
                let mut guard = ctrl.subs.lock().map_err(|_| "stream mutex poisoned")?;
                loop {
                    if ctrl.stop.load(Ordering::SeqCst) || guard.is_empty() {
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
                    shared_nv12 = None;
                    reader = None;
                    if !stream_paused {
                        stream_paused = true;
                        if ctx.active_unpaused_streams.fetch_sub(1, Ordering::SeqCst) == 1 {
                            ctx.trim();
                        }
                        activity.counted = false;
                    }
                    // BUG-06: Shared context trims only when every decode stream is paused.
                    // while other streams may still be actively rendering on another monitor.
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
            if timer_guard.is_none() {
                timer_guard = Some(crate::platform::cpu_video::HighResTimerGuard::new());
            }
            if stream_paused {
                let (reopened, w, h, params, _path) = open_hw_source_reader(ctx, path)?;
                width = w;
                height = h;
                color_params = params;
                if last_pts_100ns > 0 {
                    let position = PROPVARIANT::from(last_pts_100ns);
                    reopened
                        .SetCurrentPosition(&GUID::zeroed(), &position)
                        .map_err(|e| format!("SetCurrentPosition(resume): {e}"))?;
                }
                reader = Some(reopened);
                clock_initialized = false;
                stream_paused = false;
                ctx.active_unpaused_streams.fetch_add(1, Ordering::SeqCst);
                activity.counted = true;
            }
            clock.set_paused(false);
            if (clock.playback_speed - active_speed).abs() > 0.001 {
                clock.set_speed(active_speed);
            }

            let mut stream_flags = 0u32;
            let mut timestamp_100ns = 0i64;
            let mut sample: Option<IMFSample> = None;
            reader
                .as_ref()
                .ok_or("source reader unavailable")?
                .ReadSample(
                    MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
                    0,
                    None,
                    Some(&mut stream_flags),
                    Some(&mut timestamp_100ns),
                    Some(&mut sample),
                )
                .map_err(|e| format!("ReadSample: {e}"))?;

            if (stream_flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0 {
                let zero = PROPVARIANT::from(0i64);
                reader
                    .as_ref()
                    .ok_or("source reader unavailable")?
                    .SetCurrentPosition(&GUID::zeroed(), &zero)
                    .map_err(|e| format!("SetCurrentPosition(loop): {e}"))?;
                clock.reset(0);
                clock_initialized = false;
                loop_count += 1;
                let loop_elapsed_seconds = loop_started.elapsed().as_secs_f64();
                let actual_fps = frames_presented as f64 / loop_elapsed_seconds.max(f64::EPSILON);
                let jitter_ms_avg = if frames_presented > 1 {
                    inter_present_total / (frames_presented - 1) as f64
                } else {
                    0.0
                };
                tracing::info!(path = %path.display(), loop_count, frames_presented, frames_pacing_skipped, frames_late_resyncs, actual_fps, loop_elapsed_seconds, jitter_ms_avg, jitter_ms_max, "D3D11 video loop wrapped");
                loop_started = Instant::now();
                frames_presented = 0;
                frames_pacing_skipped = 0;
                frames_late_resyncs = 0;
                inter_present_total = 0.0;
                jitter_ms_max = 0.0;
                previous_present = None;
                continue;
            }

            let Some(sample) = sample else {
                continue;
            };
            last_pts_100ns = timestamp_100ns;

            // BUG-01: Pace by media PTS vs monotonic clock, decoupled from per-monitor FPS caps.
            if !clock_initialized {
                clock.reset(timestamp_100ns.max(0));
                clock_initialized = true;
            } else {
                let delta_100ns = timestamp_100ns.saturating_sub(clock.media_pts_100ns());
                if delta_100ns > 20_000 {
                    let wait_secs =
                        (delta_100ns as f64 / 10_000_000.0 / f64::from(clock.playback_speed))
                            .min(0.25);
                    if wait_secs > 0.002 {
                        thread::sleep(Duration::from_secs_f64(wait_secs));
                    }
                } else if delta_100ns < -1_000_000 {
                    frames_late_resyncs += 1;
                    clock.reset(timestamp_100ns.max(0));
                }
            }

            // BUG-23: Check independent per-monitor FPS presentation readiness.
            let now = Instant::now();
            let (targets, active_interval): (Vec<PresentTarget>, Duration) = ctrl
                .subs
                .lock()
                .map(|mut subs| {
                    let active_interval = subs
                        .iter()
                        .find(|s| !s.paused)
                        .map(|s| compute_frame_interval(s.target_fps))
                        .unwrap_or_else(|| compute_frame_interval(30));
                    let targets = subs
                        .iter_mut()
                        .filter_map(|s| {
                            (!s.paused && s.pacer.should_present(now))
                                .then(|| (Arc::clone(&s.presenter), s.fit_mode))
                        })
                        .collect::<Vec<_>>();
                    (targets, active_interval)
                })
                .unwrap_or_default();
            if targets.is_empty() && reported_first_frame {
                frames_pacing_skipped += 1;
                continue;
            }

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

            let mut src_desc = D3D11_TEXTURE2D_DESC::default();
            texture.GetDesc(&mut src_desc);
            let need_new = match &shared_nv12 {
                Some(s) => s.width != src_desc.Width || s.height != src_desc.Height,
                None => true,
            };
            if need_new {
                let created = ctx.create_shared_nv12_surface(src_desc.Width, src_desc.Height);
                if let Err(ref err) = created {
                    if is_dxgi_device_lost_error(err) {
                        return Err(format!("DXGI device lost during CreateTexture2D: {err}"));
                    }
                }
                shared_nv12 = Some(created?);
            }
            let surface = shared_nv12
                .as_ref()
                .expect("shared nv12 surface initialized");
            if !targets.is_empty() {
                let _draw = ctx
                    .draw_lock
                    .lock()
                    .map_err(|_| "D3D11 draw mutex poisoned")?;
                ctx.context.CopySubresourceRegion(
                    &surface.texture,
                    0,
                    0,
                    0,
                    0,
                    &texture,
                    subresource,
                    None,
                );
            }

            let mut any_presented = false;
            let mut fatal_present_err: Option<String> = None;
            for (presenter, fit_mode) in targets {
                if let Ok(mut p) = presenter.lock() {
                    match p.present_nv12_srv(surface, width, height, fit_mode, color_params) {
                        Ok(()) => any_presented = true,
                        Err(err) => {
                            if is_dxgi_device_lost_error(&err) {
                                fatal_present_err = Some(err);
                                break;
                            }
                            tracing::warn!(error = %err, "D3D11 present_nv12_srv failed");
                            if fatal_present_err.is_none() && !reported_first_frame {
                                fatal_present_err = Some(err);
                            }
                        }
                    }
                }
            }
            if let Some(err) = fatal_present_err {
                return Err(err);
            }
            if any_presented {
                frames_presented += 1;
                if let Some(previous) = previous_present {
                    let delta_ms = (now.duration_since(previous).as_secs_f64()
                        - active_interval.as_secs_f64())
                    .abs()
                        * 1000.0;
                    inter_present_total += delta_ms;
                    jitter_ms_max = jitter_ms_max.max(delta_ms);
                }
                previous_present = Some(now);
                if let Some(tx) = ready_tx.take() {
                    let _ = tx.try_send(Ok(()));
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
                        speed = active_speed,
                        "D3D11 Media Foundation hardware decode active (NV12 shader, PTS clock)"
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
            let path = std::fs::canonicalize(req.path).unwrap_or_else(|_| req.path.to_path_buf());
            let stream_key = make_stream_key(&path, req.playback_speed);
            let mut inner = self
                .inner
                .lock()
                .map_err(|_| VistaraError::Platform("d3d11 video mutex poisoned".into()))?;
            if inner
                .ctx
                .as_ref()
                .is_some_and(|ctx| ctx.context_lost.load(Ordering::SeqCst))
            {
                let old = std::mem::take(&mut inner.monitors);
                for (id, entry) in old {
                    Self::unsubscribe_and_maybe_stop(&mut inner.streams, &entry.stream_key, &id);
                    entry.host.destroy();
                }
                inner.streams.clear();
                inner.ctx = None;
            }
            let ctx = Self::ensure_ctx(&mut inner)?;

            let mut old_entry_to_destroy = None;
            let reuse_host = inner
                .monitors
                .get(req.monitor_id)
                .map(|e| win_plat::is_window_valid(e.host.hwnd))
                .unwrap_or(false);

            if !reuse_host {
                old_entry_to_destroy = inner.monitors.remove(req.monitor_id);
                // BUG-25: Immediately unsubscribe old stream when replacing an invalid HWND.
                if let Some(ref old) = old_entry_to_destroy {
                    Self::unsubscribe_and_maybe_stop(
                        &mut inner.streams,
                        &old.stream_key,
                        req.monitor_id,
                    );
                }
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
                entry.target_fps = req.target_fps.clamp(1, 240);
                entry.on_diag = Arc::clone(&req.on_diag);
                let presenter = Arc::clone(&entry.host.presenter);
                let hwnd = entry.host.hwnd;

                let existing_alive = inner_ref
                    .streams
                    .get(&old_key)
                    .map(|s| s.is_alive())
                    .unwrap_or(false);
                if old_key != stream_key || !existing_alive {
                    Self::unsubscribe_and_maybe_stop(
                        &mut inner_ref.streams,
                        &old_key,
                        req.monitor_id,
                    );
                    entry.stream_key = stream_key.clone();
                    Self::subscribe_or_spawn(
                        &ctx,
                        &mut inner_ref.streams,
                        stream_key,
                        path.clone(),
                        StreamSub {
                            generation: req.generation,
                            monitor_id: req.monitor_id.to_string(),
                            wallpaper_id: req.wallpaper_id.to_string(),
                            hwnd,
                            presenter,
                            fit_mode: req.fit_mode,
                            paused: req.paused,
                            target_fps: req.target_fps.clamp(1, 240),
                            playback_speed: req.playback_speed.clamp(0.25, 4.0),
                            pacer: crate::platform::cpu_video::FramePacer::new(req.target_fps),
                            on_diag: Arc::clone(&req.on_diag),
                        },
                    )?;
                } else if let Some(stream) = inner_ref.streams.get(&old_key) {
                    if let Ok(mut subs) = stream.control.subs.lock() {
                        if let Some(sub) = subs.iter_mut().find(|s| s.monitor_id == req.monitor_id)
                        {
                            sub.generation = req.generation;
                            sub.wallpaper_id = req.wallpaper_id.to_string();
                            sub.fit_mode = req.fit_mode;
                            if sub.paused != req.paused {
                                sub.pacer.reset();
                            }
                            sub.paused = req.paused;
                            sub.target_fps = req.target_fps.clamp(1, 240);
                            sub.pacer.set_target_fps(req.target_fps);
                            sub.playback_speed = req.playback_speed.clamp(0.25, 4.0);
                            sub.on_diag = Arc::clone(&req.on_diag);
                        }
                    }
                    stream.control.wake.notify_all();
                }
                hwnd
            } else {
                let host =
                    D3D11WindowHost::spawn(Arc::clone(&ctx), req.x, req.y, req.width, req.height)?;
                let hwnd = host.hwnd;
                let presenter = Arc::clone(&host.presenter);
                if let Err(err) = Self::subscribe_or_spawn(
                    &ctx,
                    &mut inner.streams,
                    stream_key.clone(),
                    path.clone(),
                    StreamSub {
                        generation: req.generation,
                        monitor_id: req.monitor_id.to_string(),
                        wallpaper_id: req.wallpaper_id.to_string(),
                        hwnd,
                        presenter,
                        fit_mode: req.fit_mode,
                        paused: req.paused,
                        target_fps: req.target_fps.clamp(1, 240),
                        playback_speed: req.playback_speed.clamp(0.25, 4.0),
                        pacer: crate::platform::cpu_video::FramePacer::new(req.target_fps),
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
                        target_fps: req.target_fps.clamp(1, 240),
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
            source_path: PathBuf,
            mut sub: StreamSub,
        ) -> VistaraResult<()> {
            // BUG-07: evict dead/exited decoder streams before reusing.
            if streams
                .get(&key)
                .map(|s| should_evict_dead_stream(s.is_alive()))
                .unwrap_or(false)
            {
                if let Some(dead) = streams.remove(&key) {
                    dead.signal_stop();
                }
            }
            if let Some(stream) = streams.get(&key) {
                if let Ok(mut subs) = stream.control.subs.lock() {
                    unsubscribe_matching(&mut subs, |s| s.monitor_id == sub.monitor_id);
                    if let Some(existing) = subs
                        .iter()
                        .find(|existing| !existing.paused && existing.target_fps == sub.target_fps)
                    {
                        sub.pacer.sync_phase_from(&existing.pacer);
                    }
                    subs.push(sub);
                }
                stream.control.wake.notify_all();
                return Ok(());
            }
            let stream = Arc::new(
                SharedD3D11DecodeStream::spawn(Arc::clone(ctx), source_path, sub)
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
                    unsubscribe_matching(&mut subs, |s| s.monitor_id == monitor_id);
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

        pub fn reposition_host(&self, monitor_id: &str, x: i32, y: i32, width: u32, height: u32) {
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
            let fps = target_fps.clamp(1, 240);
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
                                sub.pacer.set_target_fps(fps);
                            }
                        }
                        stream.control.wake.notify_all();
                    }
                }
            }
        }

        pub fn update_speed(&self, monitor_id: &str, speed: f32) {
            let spd = speed.clamp(0.25, 4.0);
            if let Ok(inner) = self.inner.lock() {
                if let Some(entry) = inner.monitors.get(monitor_id) {
                    if let Some(stream) = inner.streams.get(&entry.stream_key) {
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
                                if sub.paused != paused {
                                    sub.pacer.reset();
                                }
                                sub.paused = paused;
                            }
                        }
                        stream.control.wake.notify_all();
                    }
                }
                // BUG-06: Only trim shared context when ALL monitors are paused.
                if paused && inner.monitors.values().all(|m| m.paused) {
                    if let Some(ctx) = inner.ctx.as_ref() {
                        ctx.trim();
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
                            if sub.paused != paused {
                                sub.pacer.reset();
                            }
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
                let (reader, w, h, _color_params, mf_path) =
                    open_hw_source_reader(&ctx, video_path)?;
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
                let mut desc = D3D11_TEXTURE2D_DESC::default();
                texture.GetDesc(&mut desc);
                let _srv = ctx.create_shared_nv12_surface(desc.Width, desc.Height)?;
                tracing::info!(
                    path = %mf_path,
                    width = w,
                    height = h,
                    subresource,
                    "Prototype NV12 GPU sample + SRV verified"
                );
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
        pub fn update_speed(&self, _monitor_id: &str, _speed: f32) {}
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
    fn exited_decoder_stream_is_never_reused() {
        assert!(should_evict_dead_stream(false));
        assert!(!should_evict_dead_stream(true));
    }

    #[test]
    fn stream_key_tracks_playback_speed_without_becoming_source_path() {
        let source_path = Path::new(r"C:\media\video.mp4");
        let normal_speed = make_stream_key(source_path, 1.0);
        let same_speed = make_stream_key(source_path, 1.0);
        let double_speed = make_stream_key(source_path, 2.0);

        assert_ne!(normal_speed, source_path);
        assert_eq!(normal_speed, same_speed);
        assert_ne!(normal_speed, double_speed);
    }

    #[cfg(windows)]
    #[test]
    fn color_params_handles_matrices_range_and_hdr() {
        let bt709_lim = win_impl::resolve_color_params(1, 2, 0).expect("BT.709 limited");
        assert_eq!(bt709_lim[0], 0.0);
        assert_eq!(bt709_lim[1], 0.0);

        let bt601_full = win_impl::resolve_color_params(2, 1, 0).expect("BT.601 full");
        assert_eq!(bt601_full[0], 1.0);
        assert_eq!(bt601_full[1], 1.0);

        let bt2020_lim = win_impl::resolve_color_params(4, 2, 0).expect("BT.2020 limited");
        assert_eq!(bt2020_lim[0], 2.0);
        assert_eq!(bt2020_lim[1], 0.0);

        assert!(
            win_impl::resolve_color_params(4, 2, 16).is_err(),
            "PQ HDR rejected"
        );
        assert!(
            win_impl::resolve_color_params(4, 2, 18).is_err(),
            "HLG HDR rejected"
        );
    }

    #[cfg(windows)]
    #[test]
    fn detects_dxgi_device_lost_errors() {
        assert!(win_impl::is_dxgi_device_lost_error(
            "SwapChain::Present: Err(0x887A0005)"
        ));
        assert!(win_impl::is_dxgi_device_lost_error(
            "DXGI_ERROR_DEVICE_RESET (0x887A0007)"
        ));
        assert!(!win_impl::is_dxgi_device_lost_error(
            "ReadSample: transient error"
        ));
    }

    #[test]
    fn probe_d3d11_video_hardware_decode_prototype() {
        #[cfg(windows)]
        {
            let Some(sample_os) = std::env::var_os("VISTARA_TEST_VIDEO") else {
                println!("Skipping hardware prototype probe: set VISTARA_TEST_VIDEO to run");
                return;
            };
            let sample = Path::new(&sample_os);
            if !sample.is_file() {
                println!("Skipping hardware prototype probe: VISTARA_TEST_VIDEO file not found");
                return;
            }
            let res = win_impl::run_hardware_prototype_probe(sample);
            match res {
                Ok((w, h, sub)) => {
                    println!(
                        "SUCCESS: Hardware NV12 GPU frame + SRV shader verified: {w}x{h} subresource={sub}"
                    );
                    assert!(w > 0 && h > 0);
                }
                Err(err) => {
                    panic!("Hardware prototype probe FAILED: {err}");
                }
            }
        }
    }
}
