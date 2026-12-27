use super::wide;
use mobsync_protocol::NotificationMode;
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use windows_sys::Win32::{
    Storage::FileSystem::{MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH},
    System::Registry::*,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    System,
    Dark,
    Light,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub schema: u32,
    pub dark: bool,
    pub theme: ThemeMode,
    pub follow_accent: bool,
    pub custom_accent: u32,
    pub gradient: u8,
    pub animations: bool,
    pub hardware_acceleration: bool,
    pub start_minimized: bool,
    pub minimize_to_tray: bool,
    pub close_to_tray: bool,
    pub clipboard_paused: bool,
    pub sensitive_filter: bool,
    pub remote_allowed: bool,
    pub discover_lan: bool,
    pub notification_mode: NotificationMode,
    pub desktop_notifications: bool,
    pub dismissal_sync: bool,
    pub excluded_apps: Vec<String>,
    pub mock: bool,
    pub downloads: PathBuf,
    pub skipped: Option<String>,
    pub postponed: Option<String>,
    pub postpone_until: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema: 1,
            dark: true,
            theme: ThemeMode::System,
            follow_accent: true,
            custom_accent: 0xe88c53,
            gradient: 5,
            animations: true,
            hardware_acceleration: false,
            start_minimized: true,
            minimize_to_tray: false,
            close_to_tray: true,
            clipboard_paused: false,
            sensitive_filter: true,
            remote_allowed: false,
            discover_lan: false,
            notification_mode: NotificationMode::default(),
            desktop_notifications: true,
            dismissal_sync: true,
            excluded_apps: Vec::new(),
            mock: false,
            downloads: std::env::var_os("USERPROFILE")
                .map(PathBuf::from)
                .unwrap_or_default()
                .join("Downloads"),
            skipped: None,
            postponed: None,
            postpone_until: 0,
        }
    }
}

pub fn root() -> io::Result<PathBuf> {
    let path = std::env::var_os("LOCALAPPDATA").ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "Local application data is unavailable",
        )
    })?;
    let path = PathBuf::from(path).join("MobSync");
    fs::create_dir_all(&path)?;
    Ok(path)
}

impl Settings {
    pub fn read(root: &Path) -> io::Result<Self> {
        let bytes = match fs::read(root.join("settings.json")) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(err) => return Err(err),
        };
        let mut value: serde_json::Value = serde_json::from_slice(&bytes)?;
        match value.get("schema").and_then(serde_json::Value::as_u64) {
            None | Some(0) => {
                let object = value.as_object_mut().ok_or(io::ErrorKind::InvalidData)?;
                object.insert("schema".into(), 1.into());
            }
            Some(1) => {}
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Unsupported settings schema",
                ))
            }
        }
        // A 0.1.0 selection was explicit; preserve it when the new field is absent.
        if value.get("theme").is_none() {
            if let Some(dark) = value.get("dark").and_then(serde_json::Value::as_bool) {
                value["theme"] = if dark { "dark" } else { "light" }.into();
            }
        }
        let mut settings: Self = serde_json::from_value(value)?;
        settings.gradient = settings.gradient.min(30);
        settings.custom_accent &= 0xffffff;
        Ok(settings)
    }

    pub fn save(&self, root: &Path) -> io::Result<()> {
        let temp = root.join("settings.new");
        let dest = root.join("settings.json");
        fs::write(&temp, serde_json::to_vec_pretty(self)?)?;
        let result = unsafe {
            MoveFileExW(
                wide(temp.as_os_str()).as_ptr(),
                wide(dest.as_os_str()).as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        if result == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

pub fn startup_enabled() -> bool {
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(RUN).as_ptr(),
            wide("MobSync").as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        ) == 0
    }
}

pub fn set_startup(enabled: bool) -> io::Result<()> {
    let mut key = std::ptr::null_mut();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            wide(RUN).as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut key,
        )
    };
    if status != 0 {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    let name = wide("MobSync");
    let result = if enabled {
        std::env::current_exe().map(|exe| {
            use std::os::windows::ffi::OsStringExt;
            let mut command = vec![b'"' as u16];
            let mut exe = wide(exe.as_os_str());
            exe.pop();
            command.extend(exe);
            command.extend(wide("\" --background"));
            let command = std::ffi::OsString::from_wide(&command[..command.len() - 1]);
            let command = wide(command);
            unsafe {
                RegSetValueExW(
                    key,
                    name.as_ptr(),
                    0,
                    REG_SZ,
                    command.as_ptr().cast(),
                    (command.len() * 2) as u32,
                )
            }
        })
    } else {
        Ok(unsafe { RegDeleteValueW(key, name.as_ptr()) })
    };
    unsafe {
        RegCloseKey(key);
    }
    match result? {
        0 | 2 => Ok(()),
        status => Err(io::Error::from_raw_os_error(status as i32)),
    }
}

pub fn system_dark() -> bool {
    let mut value = 1_u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize").as_ptr(),
            wide("AppsUseLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut value as *mut u32).cast(),
            &mut size,
        );
    }
    value == 0
}

#[derive(Default)]
struct Pending {
    latest: Option<Settings>,
    running: bool,
}

/// At most one writer and one queued snapshot. Writes stay ordered during rapid edits.
#[derive(Default)]
pub struct Saver {
    pending: std::sync::Arc<std::sync::Mutex<Pending>>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl Saver {
    pub fn submit(&mut self, root: PathBuf, window: usize, settings: Settings) {
        let mut state = self.pending.lock().unwrap();
        state.latest = Some(settings);
        if state.running {
            return;
        }
        state.running = true;
        drop(state);
        let pending = self.pending.clone();
        self.worker = Some(std::thread::spawn(move || loop {
            let next = {
                let mut state = pending.lock().unwrap();
                match state.latest.take() {
                    Some(next) => next,
                    None => {
                        state.running = false;
                        break;
                    }
                }
            };
            if next.save(&root).is_err() {
                unsafe {
                    super::PostMessageW(window as _, super::PREF_FAILED, 0, 0);
                }
            }
        }));
    }
}

impl Drop for Saver {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
