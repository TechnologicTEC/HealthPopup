//! The Win32 calls the app needs, each wrapped in a small safe function.

use std::time::Duration;
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, MonitorFromWindow,
};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetTickCount};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::Shell::{
    QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetCursorPos, GetForegroundWindow, GetWindowLongPtrW, HWND_TOPMOST, SPI_GETCLIENTAREAANIMATION,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos, SystemParametersInfoW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
};

/// `QUNS_APP`: a Windows Store app is running full screen (not in every windows-sys version).
const QUNS_APP: i32 = 7;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Time since the last keyboard or mouse input anywhere in the session.
pub fn idle_time() -> Duration {
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: `info` is a valid LASTINPUTINFO with cbSize set.
    if unsafe { GetLastInputInfo(&mut info) } == 0 {
        return Duration::ZERO;
    }
    // Both are 32-bit tick counts; wrapping_sub handles the 49.7-day rollover.
    let now = unsafe { GetTickCount() };
    Duration::from_millis(now.wrapping_sub(info.dwTime) as u64)
}

/// True while a full-screen app, game, video or presentation is running,
/// or while the session is locked.
pub fn quiet_now() -> bool {
    let mut state = 0;
    // SAFETY: plain out-parameter.
    if unsafe { SHQueryUserNotificationState(&mut state) } != 0 {
        return false;
    }
    matches!(
        state,
        QUNS_NOT_PRESENT | QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE | QUNS_APP
    )
}

/// The Windows "Animation effects" setting (Settings > Accessibility > Visual effects).
pub fn animations_enabled() -> bool {
    let mut on: i32 = 1;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes a BOOL to the pointer.
    let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&mut on as *mut i32).cast(), 0) };
    ok == 0 || on != 0
}

/// Local time as minutes after midnight.
pub fn local_minute_of_day() -> u32 {
    // SAFETY: GetLocalTime fills the struct.
    let t = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    t.wHour as u32 * 60 + t.wMinute as u32
}

/// The work area (screen minus taskbar) of the monitor in use, in physical pixels,
/// and that monitor's scale factor. "In use" is the monitor of the foreground
/// window, or the one under the mouse when there is none.
pub fn active_work_area() -> Option<(RECT, f32)> {
    // SAFETY: plain Win32 queries with valid out-pointers.
    unsafe {
        let fg = GetForegroundWindow();
        let monitor = if !fg.is_null() {
            MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST)
        } else {
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p);
            MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST)
        };
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return None;
        }
        let (mut dx, mut dy) = (96u32, 96u32);
        let scale = if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) == 0 {
            dx as f32 / 96.0
        } else {
            1.0
        };
        Some((info.rcWork, scale))
    }
}

const POPUP_EX_STYLE: u32 = WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;

/// Make a window a notification popup: it never takes focus (not even when
/// clicked), has no taskbar button and stays above other windows.
///
/// winit rewrites the extended style whenever its window state changes, so a
/// subclass keeps the no-activate bits in place and refuses mouse activation.
pub fn make_popup(hwnd: HWND) {
    use windows_sys::Win32::UI::Shell::SetWindowSubclass;
    // SAFETY: hwnd is a live window owned by this thread; the subclass proc is
    // a plain function and is removed by Windows when the window is destroyed.
    unsafe {
        SetWindowSubclass(hwnd, Some(popup_subclass), 0x4850, 0);
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | POPUP_EX_STYLE as isize);
        SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

unsafe extern "system" fn popup_subclass(
    hwnd: HWND,
    msg: u32,
    wparam: windows_sys::Win32::Foundation::WPARAM,
    lparam: windows_sys::Win32::Foundation::LPARAM,
    _id: usize,
    _data: usize,
) -> windows_sys::Win32::Foundation::LRESULT {
    use windows_sys::Win32::UI::Shell::DefSubclassProc;
    use windows_sys::Win32::UI::WindowsAndMessaging::{MA_NOACTIVATE, STYLESTRUCT, WM_MOUSEACTIVATE, WM_STYLECHANGING};
    match msg {
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as _,
        WM_STYLECHANGING if wparam as i32 == GWL_EXSTYLE => {
            // SAFETY: for WM_STYLECHANGING, lparam points to a STYLESTRUCT.
            let style = unsafe { &mut *(lparam as *mut STYLESTRUCT) };
            style.styleNew |= POPUP_EX_STYLE;
        }
        _ => {}
    }
    // SAFETY: forwarding the original message.
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "HealthPopup";

/// Add or remove the HKCU Run entry that starts the app with Windows.
pub fn set_autostart(on: bool) -> std::io::Result<()> {
    let key = wide(RUN_KEY);
    let name = wide(RUN_VALUE);
    // SAFETY: all strings are NUL-terminated UTF-16 that outlive the calls.
    let status = unsafe {
        if on {
            let exe = std::env::current_exe()?;
            let cmd = wide(&format!("\"{}\"", exe.display()));
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                cmd.as_ptr().cast(),
                (cmd.len() * 2) as u32,
            )
        } else {
            let s = RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr());
            if s == 2 { 0 } else { s } // ERROR_FILE_NOT_FOUND: already gone
        }
    };
    if status == 0 { Ok(()) } else { Err(std::io::Error::from_raw_os_error(status as i32)) }
}

/// Whether the Run entry exists.
pub fn autostart_enabled() -> bool {
    let key = wide(RUN_KEY);
    let name = wide(RUN_VALUE);
    let mut size = 0u32;
    // SAFETY: querying only the size.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        ) == 0
    }
}

const INSTANCE_MUTEX: &str = "Local\\HealthPopup.SingleInstance";
const OPEN_SETTINGS_EVENT: &str = "Local\\HealthPopup.OpenSettings";

/// Holds a named mutex so a second copy of the app can tell one is running.
pub struct SingleInstance(#[allow(dead_code)] HANDLE);

impl SingleInstance {
    /// Run `f` (on a waiting thread) each time another launch asks for Settings.
    pub fn on_open_settings(&self, f: impl Fn() + Send + 'static) {
        use windows_sys::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};
        let name = wide(OPEN_SETTINGS_EVENT);
        // SAFETY: valid name; auto-reset event owned by this process for its lifetime.
        let event = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };
        if event.is_null() {
            return;
        }
        let event = event as usize;
        // The thread sleeps in the kernel until signalled: no polling.
        let _ = std::thread::Builder::new().name("open-settings".into()).stack_size(64 * 1024).spawn(move || {
            loop {
                // SAFETY: the event handle stays open for the life of the process.
                if unsafe { WaitForSingleObject(event as HANDLE, INFINITE) } != 0 {
                    return;
                }
                f();
            }
        });
    }
}

/// Ask the running copy to open its Settings window.
pub fn signal_open_settings() {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{EVENT_MODIFY_STATE, OpenEventW, SetEvent};
    let name = wide(OPEN_SETTINGS_EVENT);
    // SAFETY: valid name; the handle is closed straight after.
    unsafe {
        let h = OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr());
        if !h.is_null() {
            SetEvent(h);
            CloseHandle(h);
        }
    }
}

/// None if another copy of the app is already running.
pub fn single_instance() -> Option<SingleInstance> {
    let name = wide(INSTANCE_MUTEX);
    // SAFETY: valid NUL-terminated name; the handle lives as long as the process needs it.
    unsafe {
        let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if h.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            return None;
        }
        Some(SingleInstance(h))
    }
}

/// Opt in to per-monitor DPI awareness before any window exists
/// (winit would do the same; doing it first makes the tray icon size right).
pub fn enable_per_monitor_dpi() {
    use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
    // SAFETY: no pointers; fails harmlessly if already set.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// The size of a small (tray) icon at the system DPI, in pixels.
pub fn small_icon_size() -> (u32, u32) {
    use windows_sys::Win32::UI::HiDpi::{GetDpiForSystem, GetSystemMetricsForDpi};
    use windows_sys::Win32::UI::WindowsAndMessaging::{SM_CXSMICON, SM_CYSMICON};
    // SAFETY: plain queries.
    unsafe {
        let dpi = GetDpiForSystem();
        (GetSystemMetricsForDpi(SM_CXSMICON, dpi) as u32, GetSystemMetricsForDpi(SM_CYSMICON, dpi) as u32)
    }
}

/// Bring a normal (non-popup) window to the front, e.g. the settings window
/// when it is opened from the tray.
pub fn bring_to_front(window: &slint::Window) {
    use slint::winit_030::{WinitWindowAccessor, winit};
    use windows_sys::Win32::UI::WindowsAndMessaging::SetForegroundWindow;
    window.with_winit_window(|w: &winit::window::Window| {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(h) = w.window_handle()
            && let RawWindowHandle::Win32(h) = h.as_raw()
        {
            // SAFETY: a live window of this thread.
            unsafe { SetForegroundWindow(h.hwnd.get() as _) };
        }
    });
}
