mod clipboard;
mod frame;
mod identity;
mod lan;
mod settings;
mod ui;
mod updater;

use std::{cell::RefCell, ffi::OsStr, os::windows::ffi::OsStrExt, ptr, sync::mpsc};
use windows_sys::Win32::{
    Foundation::*,
    System::{DataExchange::*, LibraryLoader::*, Threading::*},
    UI::{HiDpi::GetDpiForWindow, Shell::*, WindowsAndMessaging::*},
};

const CLASS: &str = "MobSync.Desktop.01";
const TRAY: u32 = WM_APP + 1;
const WORK: u32 = WM_APP + 2;
const ACTIVATE: u32 = WM_APP + 3;
const PREF_FAILED: u32 = WM_APP + 6;
const PROGRESS: u32 = WM_APP + 4;

fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref()
        .encode_wide()
        .map(|c| if c == 0 { 0xfffd } else { c })
        .chain([0])
        .collect()
}

fn alert(message: &str) {
    unsafe {
        MessageBoxW(
            ptr::null_mut(),
            wide(message).as_ptr(),
            wide("MobSync").as_ptr(),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

pub fn run() {
    let root = match settings::root() {
        Ok(root) => root,
        Err(_) => {
            alert("MobSync could not open its local data directory.");
            return;
        }
    };
    let mut args = std::env::args_os().skip(1);
    let argument = args.next();
    if argument.as_deref() == Some(OsStr::new("--apply-update")) {
        if let Some(pid) = args.next().and_then(|arg| arg.to_str()?.parse().ok()) {
            if let Err(error) = updater::apply(&root, pid) {
                alert(&error);
            }
        }
        return;
    }
    unsafe {
        let mutex = CreateMutexW(ptr::null(), 0, wide("Local\\MobSync.Desktop.01").as_ptr());
        if mutex.is_null() {
            alert("MobSync could not create its instance lock.");
            return;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let existing = FindWindowW(wide(CLASS).as_ptr(), ptr::null());
            if !existing.is_null() {
                PostMessageW(existing, ACTIVATE, 0, 0);
            }
            CloseHandle(mutex);
            return;
        }
        if argument.as_deref() == Some(OsStr::new("--updated-by")) {
            if let Some(pid) = args.next().and_then(|arg| arg.to_str()?.parse().ok()) {
                updater::cleanup_after_helper(root.clone(), pid);
            }
        } else {
            updater::cleanup(&root);
        }
        let Ok(config) = settings::Settings::read(&root) else {
            alert("MobSync could not read settings.json. The existing settings were preserved.");
            CloseHandle(mutex);
            return;
        };
        let start_minimized = config.start_minimized;

        let instance = GetModuleHandleW(ptr::null());
        let resource = 1_usize as *const u16;
        let icon = LoadImageW(instance, resource, IMAGE_ICON, 256, 256, LR_SHARED) as HICON;
        let small_icon = LoadImageW(
            instance,
            resource,
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            LR_SHARED,
        ) as HICON;
        let mut class: WNDCLASSEXW = std::mem::zeroed();
        class.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
        class.lpfnWndProc = Some(window_proc);
        class.hInstance = instance;
        class.hIcon = icon;
        class.hIconSm = small_icon;
        class.hCursor = LoadCursorW(ptr::null_mut(), IDC_ARROW);
        let class_name = wide(CLASS);
        class.lpszClassName = class_name.as_ptr();
        if RegisterClassExW(&class) == 0 {
            CloseHandle(mutex);
            alert("MobSync could not register its window.");
            return;
        }
        let window = CreateWindowExW(
            0,
            class_name.as_ptr(),
            wide("MobSync").as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1024,
            745,
            ptr::null_mut(),
            ptr::null_mut(),
            instance,
            ptr::null(),
        );
        if window.is_null() {
            CloseHandle(mutex);
            alert("MobSync could not open its window.");
            return;
        }
        let state = Box::new(RefCell::new(ui::App::new(
            window, icon, small_icon, root, config,
        )));
        SetWindowLongPtrW(
            window,
            GWLP_USERDATA,
            (&*state as *const RefCell<ui::App>) as isize,
        );
        let background = argument.as_deref() == Some(OsStr::new("--background"));
        let dark = state.borrow().is_dark();
        frame::apply(window, dark);
        SetWindowPos(
            window,
            ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        let tray = state.borrow_mut().initialize(!background);
        if !background || !start_minimized {
            ShowWindow(window, SW_SHOW);
        } else if !tray {
            ShowWindow(window, SW_SHOWMINNOACTIVE);
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            if IsDialogMessageW(window, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        drop(state);
        CloseHandle(mutex);
    }
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, ScreenToClient, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    if message == WM_NCCALCSIZE {
        if w != 0 && IsZoomed(window) != 0 {
            let mut monitor: MONITORINFO = std::mem::zeroed();
            monitor.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(
                MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST),
                &mut monitor,
            ) != 0
            {
                (*(l as *mut NCCALCSIZE_PARAMS)).rgrc[0] = monitor.rcWork;
            }
        }
        return 0;
    }
    if message == WM_NCACTIVATE {
        // Let the compositor update activation without painting a stock caption.
        return DefWindowProcW(window, message, w, -1);
    }
    if message == WM_NCHITTEST {
        let mut p = POINT {
            x: (l as i16) as i32,
            y: ((l >> 16) as i16) as i32,
        };
        ScreenToClient(window, &mut p);
        let mut client = RECT::default();
        GetClientRect(window, &mut client);
        let dpi = GetDpiForWindow(window).max(96) as i32;
        let edge = 7 * dpi / 96;
        if IsZoomed(window) == 0 {
            let left = p.x < edge;
            let right = p.x >= client.right - edge;
            if p.y < edge {
                return (if left {
                    HTTOPLEFT
                } else if right {
                    HTTOPRIGHT
                } else {
                    HTTOP
                }) as isize;
            }
            if p.y >= client.bottom - edge {
                return (if left {
                    HTBOTTOMLEFT
                } else if right {
                    HTBOTTOMRIGHT
                } else {
                    HTBOTTOM
                }) as isize;
            }
            if left {
                return HTLEFT as isize;
            }
            if right {
                return HTRIGHT as isize;
            }
        }
        if p.y < 46 * dpi / 96 && p.x < client.right - 135 * dpi / 96 {
            return HTCAPTION as isize;
        }
        return HTCLIENT as isize;
    }
    if message == WM_DESTROY {
        PostQuitMessage(0);
        return 0;
    }
    if message == WM_GETMINMAXINFO {
        let info = &mut *(l as *mut MINMAXINFO);
        let dpi = GetDpiForWindow(window).max(96) as i32;
        info.ptMinTrackSize.x = 710 * dpi / 96;
        info.ptMinTrackSize.y = 490 * dpi / 96;
        return 0;
    }
    let state = GetWindowLongPtrW(window, GWLP_USERDATA) as *const RefCell<ui::App>;
    if let Some(state) = state.as_ref() {
        if let Ok(mut app) = state.try_borrow_mut() {
            if let Some(result) = app.message(message, w, l) {
                return result;
            }
        }
    }
    DefWindowProcW(window, message, w, l)
}

struct Tray {
    window: HWND,
    icon: HICON,
    small_icon: HICON,
    managed: bool,
}

impl Tray {
    unsafe fn data(&self) -> NOTIFYICONDATAW {
        let mut data: NOTIFYICONDATAW = std::mem::zeroed();
        data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = self.window;
        data.uID = 1;
        data
    }

    unsafe fn add(&mut self) -> bool {
        let mut data = self.data();
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = TRAY;
        data.hIcon = if self.small_icon.is_null() {
            self.icon
        } else {
            self.small_icon
        };
        let tooltip = wide("MobSync · No phone connected");
        data.szTip[..tooltip.len()].copy_from_slice(&tooltip);
        self.managed = Shell_NotifyIconW(NIM_ADD, &data) != 0;
        self.managed
    }

    unsafe fn notify(&self, title: &str, message: &str) {
        if !self.managed {
            return;
        }
        let mut data = self.data();
        data.uFlags = NIF_INFO;
        data.dwInfoFlags = NIIF_INFO;
        for (dest, value) in [
            (&mut data.szInfoTitle[..], title),
            (&mut data.szInfo[..], message),
        ] {
            let mut value = wide(value);
            value.truncate(dest.len() - 1);
            dest[..value.len()].copy_from_slice(&value);
        }
        Shell_NotifyIconW(NIM_MODIFY, &data);
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        if self.managed {
            unsafe {
                Shell_NotifyIconW(NIM_DELETE, &self.data());
            }
        }
    }
}
