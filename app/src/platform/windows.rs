//! Windows: a hidden top-level window receives WM_POWERBROADCAST (sleep/resume,
//! monitor state via GUID_CONSOLE_DISPLAY_STATE) and WM_QUERYENDSESSION /
//! WM_ENDSESSION (shutdown, restart, logoff). Message-only windows do not get
//! these broadcasts, so it has to be a real (never shown) window.

use std::sync::OnceLock;

use windows_sys::{
    Win32::{
        Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM},
        System::{
            LibraryLoader::GetModuleHandleW,
            Power::{POWERBROADCAST_SETTING, RegisterPowerSettingNotification},
        },
        UI::WindowsAndMessaging::{
            CreateWindowExW, DEVICE_NOTIFY_WINDOW_HANDLE, DefWindowProcW, DispatchMessageW, GetMessageW, MSG,
            PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND, PBT_APMSUSPEND, PBT_POWERSETTINGCHANGE, RegisterClassW,
            TranslateMessage, WM_ENDSESSION, WM_POWERBROADCAST, WM_QUERYENDSESSION, WNDCLASSW, WS_OVERLAPPED,
        },
    },
    core::GUID,
};

use super::{Handler, PowerEvent};

static HANDLER: OnceLock<Handler> = OnceLock::new();

// 6FE69556-704A-47A0-8F24-C28D936FDA47
const GUID_CONSOLE_DISPLAY_STATE: GUID = GUID::from_u128(0x6fe69556_704a_47a0_8f24_c28d936fda47);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn emit(e: PowerEvent) {
    if let Some(h) = HANDLER.get() {
        h(e);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_POWERBROADCAST => {
            match wparam as u32 {
                PBT_APMSUSPEND => emit(PowerEvent::Suspend),
                PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND => emit(PowerEvent::Resume),
                PBT_POWERSETTINGCHANGE => {
                    let setting = unsafe { &*(lparam as *const POWERBROADCAST_SETTING) };
                    let same = |a: &GUID, b: &GUID| {
                        a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
                    };
                    if same(&setting.PowerSetting, &GUID_CONSOLE_DISPLAY_STATE) && setting.DataLength >= 4 {
                        // 0 = off, 1 = on, 2 = dimmed
                        let state = unsafe { *(setting.Data.as_ptr() as *const u32) };
                        emit(if state == 0 { PowerEvent::MonitorOff } else { PowerEvent::MonitorOn });
                    }
                }
                _ => {}
            }
            1
        }
        WM_QUERYENDSESSION => 1,
        WM_ENDSESSION => {
            if wparam != 0 {
                emit(PowerEvent::Shutdown);
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub fn spawn(handler: Handler) {
    if HANDLER.set(handler).is_err() {
        return;
    }
    std::thread::Builder::new()
        .name("power".into())
        .spawn(|| unsafe {
            let instance = GetModuleHandleW(std::ptr::null());
            let class = wide("RustyBuddyPowerWatcher");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wndproc),
                hInstance: instance,
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&wc);
            let title = wide("Rusty Buddy power watcher");
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                title.as_ptr(),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                instance,
                std::ptr::null(),
            );
            if hwnd.is_null() {
                log::warn!("power watcher window could not be created");
                return;
            }
            RegisterPowerSettingNotification(hwnd as HANDLE, &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        })
        .expect("spawn power thread");
}
