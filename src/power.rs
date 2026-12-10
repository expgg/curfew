use std::sync::atomic::{AtomicBool, Ordering};

use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, LUID},
        Security::{
            AdjustTokenPrivileges, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED,
            SE_SHUTDOWN_NAME, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
        },
        System::{
            Shutdown::{
                EWX_FORCEIFHUNG, EWX_POWEROFF, ExitWindowsEx, SHTDN_REASON_FLAG_PLANNED,
                SHTDN_REASON_MAJOR_APPLICATION, SHTDN_REASON_MINOR_OTHER,
            },
            Threading::{CreateMutexW, GetCurrentProcess, OpenProcessToken},
        },
        UI::WindowsAndMessaging::{
            FindWindowW, SW_RESTORE, SetForegroundWindow, ShowWindow,
        },
    },
    core::{PCWSTR, w},
};

static SHUTDOWN_DISPATCHED: AtomicBool = AtomicBool::new(false);

/// Holds the process-wide single-instance mutex for the lifetime of the app.
pub struct InstanceGuard(#[allow(dead_code)] HANDLE);

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Ensures only one CURFEW instance runs. If another instance is already open,
/// restores and focuses its window and returns `None`.
pub fn acquire_single_instance(window_title: &str) -> Option<InstanceGuard> {
    unsafe {
        let mutex_name = w!("Local\\CurfewS01SingleInstanceMutex");
        let handle = match CreateMutexW(None, false, mutex_name) {
            Ok(h) => h,
            Err(_) => return None,
        };

        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(handle);
            focus_existing_window(window_title);
            return None;
        }

        Some(InstanceGuard(handle))
    }
}

fn focus_existing_window(title: &str) {
    let mut wide: Vec<u16> = title.encode_utf16().collect();
    wide.push(0);
    unsafe {
        if let Ok(hwnd) = FindWindowW(PCWSTR::null(), PCWSTR(wide.as_ptr()))
            && !hwnd.is_invalid()
        {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

/// Resets the single-fire shutdown guard when the user aborts or arms a new timer.
pub fn reset_dispatch_guard() {
    SHUTDOWN_DISPATCHED.store(false, Ordering::SeqCst);
}

fn enable_shutdown_privilege() -> Result<(), String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        )
        .map_err(|e| format!("OpenProcessToken failed: {e}"))?;

        let mut luid = LUID::default();
        let lookup_res = LookupPrivilegeValueW(PCWSTR::null(), SE_SHUTDOWN_NAME, &mut luid);
        if let Err(e) = lookup_res {
            let _ = CloseHandle(token);
            return Err(format!("LookupPrivilegeValueW failed: {e}"));
        }

        let mut tp = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            ..Default::default()
        };
        tp.Privileges[0].Luid = luid;
        tp.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;

        let adj_res = AdjustTokenPrivileges(token, false, Some(&tp), 0, None, None);
        let _ = CloseHandle(token);
        adj_res.map_err(|e| format!("AdjustTokenPrivileges failed: {e}"))?;
        Ok(())
    }
}

/// Executes a native Windows power-off sequence (at most once per armed cycle).
pub fn trigger_shutdown(dry_run: bool) -> Result<(), String> {
    if SHUTDOWN_DISPATCHED.swap(true, Ordering::SeqCst) {
        return Ok(());
    }

    if dry_run {
        eprintln!("[CURFEW DRY-RUN] Shutdown sequence triggered (OS power-off skipped).");
        return Ok(());
    }

    enable_shutdown_privilege()?;

    unsafe {
        ExitWindowsEx(
            EWX_POWEROFF | EWX_FORCEIFHUNG,
            SHTDN_REASON_MAJOR_APPLICATION | SHTDN_REASON_MINOR_OTHER | SHTDN_REASON_FLAG_PLANNED,
        )
        .map_err(|e| format!("ExitWindowsEx failed: {e}"))?;
    }

    Ok(())
}
