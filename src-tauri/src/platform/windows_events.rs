use super::SystemEvent;
use crate::error::{VistaraError, VistaraResult};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc as std_mpsc;
use std::thread::{self, JoinHandle};
use tokio::sync::mpsc::UnboundedReceiver;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::RemoteDesktop::{
    WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WTS_SESSION_LOCK: u32 = 0x7;
const WTS_SESSION_UNLOCK: u32 = 0x8;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
struct WindowState {
    tx: tokio::sync::mpsc::UnboundedSender<SystemEvent>,
}

pub struct WindowsEventListener {
    hwnd: isize,
    thread: Option<JoinHandle<()>>,
}
impl WindowsEventListener {
    pub fn hwnd(&self) -> isize {
        self.hwnd
    }
    pub fn shutdown(&mut self) {
        if self.hwnd != 0 {
            unsafe {
                PostMessageW(self.hwnd as HWND, WM_CLOSE, 0, 0);
            }
            self.hwnd = 0;
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
impl Drop for WindowsEventListener {
    fn drop(&mut self) {
        self.shutdown();
    }
}

pub fn spawn() -> VistaraResult<(UnboundedReceiver<SystemEvent>, WindowsEventListener)> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let (ready_tx, ready_rx) = std_mpsc::channel();
    let thread = thread::Builder::new()
        .name("vistara-system-events".into())
        .spawn(move || unsafe { run(tx, ready_tx) })?;
    match ready_rx.recv() {
        Ok(Ok(hwnd)) => Ok((
            rx,
            WindowsEventListener {
                hwnd,
                thread: Some(thread),
            },
        )),
        Ok(Err(message)) => {
            let _ = thread.join();
            Err(VistaraError::Platform(message))
        }
        Err(error) => {
            let _ = thread.join();
            Err(VistaraError::Platform(format!(
                "Windows event thread failed: {error}"
            )))
        }
    }
}

unsafe fn run(
    tx: tokio::sync::mpsc::UnboundedSender<SystemEvent>,
    ready: std_mpsc::Sender<Result<isize, String>>,
) {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let name: Vec<u16> = format!("VistaraSystemEvents_{}_{}", std::process::id(), id)
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let instance = GetModuleHandleW(std::ptr::null());
    if instance.is_null() {
        let _ = ready.send(Err("GetModuleHandleW failed".into()));
        return;
    }
    let class = WNDCLASSW {
        style: 0,
        lpfnWndProc: Some(wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance,
        hIcon: std::ptr::null_mut(),
        hCursor: std::ptr::null_mut(),
        hbrBackground: std::ptr::null_mut(),
        lpszMenuName: std::ptr::null(),
        lpszClassName: name.as_ptr(),
    };
    if RegisterClassW(&class) == 0 {
        let _ = ready.send(Err("RegisterClassW failed".into()));
        return;
    }
    let state = Box::new(WindowState { tx });
    let hwnd = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        name.as_ptr(),
        name.as_ptr(),
        WS_POPUP,
        0,
        0,
        0,
        0,
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        instance,
        Box::into_raw(state) as *const _,
    );
    if hwnd.is_null() {
        UnregisterClassW(name.as_ptr(), instance);
        let _ = ready.send(Err("CreateWindowExW failed".into()));
        return;
    }
    let _ = RegisterWindowMessageW(
        "TaskbarCreated\0"
            .encode_utf16()
            .collect::<Vec<_>>()
            .as_ptr(),
    );
    let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
    let _ = ready.send(Ok(hwnd as isize));
    let mut msg = std::mem::zeroed::<MSG>();
    while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    UnregisterClassW(name.as_ptr(), instance);
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_NCCREATE {
        let create = &*(lparam as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowState;
    if !ptr.is_null() {
        let tx = &(*ptr).tx;
        let taskbar = RegisterWindowMessageW(
            "TaskbarCreated\0"
                .encode_utf16()
                .collect::<Vec<_>>()
                .as_ptr(),
        );
        match message {
            WM_DISPLAYCHANGE => {
                let _ = tx.send(SystemEvent::DisplayChanged);
            }
            WM_WTSSESSION_CHANGE if wparam as u32 == WTS_SESSION_LOCK => {
                let _ = tx.send(SystemEvent::SessionLocked);
            }
            WM_WTSSESSION_CHANGE if wparam as u32 == WTS_SESSION_UNLOCK => {
                let _ = tx.send(SystemEvent::SessionUnlocked);
            }
            WM_POWERBROADCAST if wparam as u32 == PBT_APMSUSPEND => {
                let _ = tx.send(SystemEvent::PowerSuspended);
            }
            WM_POWERBROADCAST
                if wparam as u32 == PBT_APMRESUMEAUTOMATIC
                    || wparam as u32 == PBT_APMRESUMESUSPEND =>
            {
                let _ = tx.send(SystemEvent::PowerResumed);
            }
            WM_POWERBROADCAST if wparam as u32 == PBT_APMPOWERSTATUSCHANGE => {
                let _ = tx.send(SystemEvent::PowerStatusChanged);
            }
            _ if taskbar != 0 && message == taskbar => {
                let _ = tx.send(SystemEvent::ExplorerRestarted);
            }
            WM_DESTROY => {
                WTSUnRegisterSessionNotification(hwnd);
                PostQuitMessage(0);
            }
            WM_NCDESTROY => {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ptr));
            }
            _ => {}
        }
    }
    if message == WM_CLOSE {
        DestroyWindow(hwnd);
        return 0;
    }
    DefWindowProcW(hwnd, message, wparam, lparam)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn listener_lifecycle_and_synthetic_events() {
        let Ok((mut rx, mut listener)) = spawn() else {
            return;
        };
        unsafe {
            PostMessageW(listener.hwnd() as HWND, WM_DISPLAYCHANGE, 0, 0);
            PostMessageW(
                listener.hwnd() as HWND,
                WM_WTSSESSION_CHANGE,
                WTS_SESSION_LOCK as usize,
                0,
            );
            PostMessageW(
                listener.hwnd() as HWND,
                WM_WTSSESSION_CHANGE,
                WTS_SESSION_UNLOCK as usize,
                0,
            );
        }
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        rt.block_on(async {
            let mut events = Vec::new();
            for _ in 0..3 {
                if let Ok(Some(event)) =
                    tokio::time::timeout(std::time::Duration::from_secs(2), rx.recv()).await
                {
                    events.push(event);
                }
            }
            assert!(events.contains(&SystemEvent::DisplayChanged));
            assert!(events.contains(&SystemEvent::SessionLocked));
            assert!(events.contains(&SystemEvent::SessionUnlocked));
        });
        listener.shutdown();
        assert!(listener.thread.is_none());
    }
}
