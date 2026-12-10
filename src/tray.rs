use std::mem::size_of;
use std::sync::{Mutex, OnceLock};
use std::thread;

use tao::event_loop::EventLoopProxy;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
                Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
                DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, HICON, HWND_MESSAGE,
                IDI_APPLICATION, LoadIconW, MF_SEPARATOR, MF_STRING, MSG, PostMessageW,
                RegisterClassW, SetForegroundWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
                TPM_NONOTIFY, TPM_RETURNCMD, TrackPopupMenu, TranslateMessage, WM_APP,
                WM_COMMAND, WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WNDCLASSW,
                WINDOW_EX_STYLE, WINDOW_STYLE,
            },
        },
    },
    core::{PCWSTR, w},
};

use crate::ipc::UserEvent;

const WM_TRAY_CALLBACK: u32 = WM_APP + 1;
const WM_TRAY_UPDATE_TIP: u32 = WM_APP + 2;
const WM_TRAY_QUIT: u32 = WM_APP + 3;

const ID_TRAY_SHOW: usize = 1001;
const ID_TRAY_ADD_10M: usize = 1002;
const ID_TRAY_ABORT: usize = 1003;
const ID_TRAY_QUIT: usize = 1004;

static TRAY_PROXY: OnceLock<EventLoopProxy<UserEvent>> = OnceLock::new();
static PENDING_TIP: Mutex<String> = Mutex::new(String::new());

pub struct TrayHandle {
    hwnd_raw: isize,
}

impl TrayHandle {
    pub fn spawn(proxy: EventLoopProxy<UserEvent>) -> Self {
        let _ = TRAY_PROXY.set(proxy);
        let (tx, rx) = std::sync::mpsc::channel::<isize>();

        thread::spawn(move || unsafe {
            let hinstance = GetModuleHandleW(PCWSTR::null()).unwrap_or_default();
            let class_name = w!("CurfewTrayWindowClass");

            let wc = WNDCLASSW {
                lpfnWndProc: Some(tray_wnd_proc),
                hInstance: hinstance.into(),
                lpszClassName: class_name,
                ..Default::default()
            };
            RegisterClassW(&wc);

            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class_name,
                w!("CurfewTray"),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                Some(hinstance.into()),
                None,
            )
            .unwrap_or_default();

            let icon = load_app_icon(hinstance.into());
            let mut nid = make_nid(hwnd, icon);
            set_tip_chars(&mut nid.szTip, "CURFEW // STANDBY");
            let _ = Shell_NotifyIconW(NIM_ADD, &nid);

            let _ = tx.send(hwnd.0 as isize);

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        });

        let hwnd_raw = rx.recv().unwrap_or(0);
        Self { hwnd_raw }
    }

    pub fn update_tooltip(&self, tip: &str) {
        if self.hwnd_raw == 0 {
            return;
        }
        if let Ok(mut guard) = PENDING_TIP.lock() {
            *guard = tip.to_string();
        }
        unsafe {
            let _ = PostMessageW(
                Some(HWND(self.hwnd_raw as *mut _)),
                WM_TRAY_UPDATE_TIP,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
}

impl Drop for TrayHandle {
    fn drop(&mut self) {
        if self.hwnd_raw != 0 {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(self.hwnd_raw as *mut _)),
                    WM_TRAY_QUIT,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }
}

unsafe fn load_app_icon(hinstance: windows::Win32::Foundation::HINSTANCE) -> HICON {
    // Load the primary resource icon embedded by winres (Win32 MAKEINTRESOURCEW(1))
    #[allow(clippy::manual_dangling_ptr)]
    let res_id = PCWSTR(1usize as *const u16);
    unsafe {
        LoadIconW(Some(hinstance), res_id)
            .or_else(|_| LoadIconW(None, IDI_APPLICATION))
            .unwrap_or_default()
    }
}

fn make_nid(hwnd: HWND, icon: HICON) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY_CALLBACK,
        hIcon: icon,
        ..Default::default()
    }
}

fn set_tip_chars(buf: &mut [u16; 128], text: &str) {
    buf.fill(0);
    for (i, ch) in text.encode_utf16().take(127).enumerate() {
        buf[i] = ch;
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TRAY_CALLBACK => {
            let event_id = (lparam.0 & 0xFFFF) as u32;
            match event_id {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                    if let Some(proxy) = TRAY_PROXY.get() {
                        let _ = proxy.send_event(UserEvent::ShowWindow);
                    }
                }
                WM_RBUTTONUP => unsafe {
                    show_context_menu(hwnd);
                },
                _ => {}
            }
            LRESULT(0)
        }
        WM_TRAY_UPDATE_TIP => unsafe {
            let hinstance = GetModuleHandleW(PCWSTR::null()).unwrap_or_default();
            let icon = load_app_icon(hinstance.into());
            let mut nid = make_nid(hwnd, icon);
            nid.uFlags = NIF_TIP;
            if let Ok(guard) = PENDING_TIP.lock() {
                set_tip_chars(&mut nid.szTip, &guard);
            }
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
            LRESULT(0)
        },
        WM_TRAY_QUIT => unsafe {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        },
        WM_COMMAND => {
            let cmd = wparam.0 & 0xFFFF;
            if let Some(proxy) = TRAY_PROXY.get() {
                match cmd {
                    ID_TRAY_SHOW => {
                        let _ = proxy.send_event(UserEvent::ShowWindow);
                    }
                    ID_TRAY_ADD_10M => {
                        let _ = proxy.send_event(UserEvent::TrayAddTenMin);
                    }
                    ID_TRAY_ABORT => {
                        let _ = proxy.send_event(UserEvent::TrayAbort);
                    }
                    ID_TRAY_QUIT => {
                        let _ = proxy.send_event(UserEvent::Quit);
                    }
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => unsafe {
            windows::Win32::UI::WindowsAndMessaging::PostQuitMessage(0);
            LRESULT(0)
        },
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe fn show_context_menu(hwnd: HWND) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let _ = AppendMenuW(menu, MF_STRING, ID_TRAY_SHOW, w!("Show Curfew"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, ID_TRAY_ADD_10M, w!("Add +10 Minutes"));
        let _ = AppendMenuW(menu, MF_STRING, ID_TRAY_ABORT, w!("Abort Timer"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, ID_TRAY_QUIT, w!("Quit Curfew"));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);

        let selected = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_LEFTALIGN | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            Some(0),
            hwnd,
            None,
        );

        let _ = DestroyMenu(menu);

        if selected.0 != 0
            && let Some(proxy) = TRAY_PROXY.get()
        {
            match selected.0 as usize {
                ID_TRAY_SHOW => {
                    let _ = proxy.send_event(UserEvent::ShowWindow);
                }
                ID_TRAY_ADD_10M => {
                    let _ = proxy.send_event(UserEvent::TrayAddTenMin);
                }
                ID_TRAY_ABORT => {
                    let _ = proxy.send_event(UserEvent::TrayAbort);
                }
                ID_TRAY_QUIT => {
                    let _ = proxy.send_event(UserEvent::Quit);
                }
                _ => {}
            }
        }
    }
}
