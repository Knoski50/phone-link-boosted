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

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub schema: u32,
    pub dark: bool,
    pub minimize_to_tray: bool,
    pub close_to_tray: bool,
    pub clipboard_paused: bool,
    pub sensitive_filter: bool,
    pub remote_allowed: bool,
    pub discover_lan: bool,
    pub notification_mode: NotificationMode,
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
            minimize_to_tray: false,
            close_to_tray: true,
            clipboard_paused: false,
            sensitive_filter: true,
            remote_allowed: false,
            discover_lan: false,
            notification_mode: NotificationMode::default(),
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
        Ok(serde_json::from_value(value)?)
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
