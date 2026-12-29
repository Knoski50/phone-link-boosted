mod drop_target;
mod model;
use slint::ComponentHandle;
slint::include_modules!();
use super::*;
use mobsync_protocol::NotificationMode;
use std::{collections::VecDeque, fs, path::PathBuf};
use windows_sys::Win32::UI::{
    Controls::Dialogs::*,
    Shell::{BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS, BROWSEINFOW},
};

const OVERVIEW: u16 = 100;
const FILES: u16 = 101;
const NOTIFICATIONS: u16 = 102;
const SETTINGS: u16 = 103;
const CATEGORY: u16 = 200;
const SEND: u16 = 300;
const SEND_FOLDER: u16 = 301;
const PAUSE: u16 = 302;
const MOCK: u16 = 303;
const CLEAR: u16 = 304;
const DOWNLOADS: u16 = 305;
const START_MIN: u16 = 313;
const FOLLOW_ACCENT: u16 = 314;
const CUSTOM_ACCENT: u16 = 315;
const ANIMATIONS: u16 = 316;
const HARDWARE_ACCELERATION: u16 = 363;
const RAIL_DEVICE: u16 = 364;
const RAIL_SEND: u16 = 365;
const RAIL_PAUSE: u16 = 366;
const THEME_FIRST: u16 = 317;
const APP_PREF: u16 = 325;
const DIAGNOSTICS: u16 = 356;
const REPOSITORY: u16 = 357;
const HISTORY: u16 = 358;
const CAP_MIN: u16 = 360;
const CAP_MAX: u16 = 361;
const CAP_CLOSE: u16 = 362;
const LOCAL_WORK: u32 = WM_APP + 15;
const DRAG_STATE: u32 = WM_APP + 16;
pub(super) const GRADIENT_CHANGED: u32 = WM_APP + 21;
const STARTUP: u16 = 307;
const CLOSE_TRAY: u16 = 308;
const MINIMIZE_TRAY: u16 = 309;
const REMOTE: u16 = 310;
const DISCOVER: u16 = 311;
const SENSITIVE: u16 = 312;
const MODE: u16 = 320;
const DISMISS: u16 = 331;
const DESKTOP_ALERTS: u16 = 334;
const DISMISS_SYNC: u16 = 335;
const CHECK: u16 = 340;
const INSTALL: u16 = 341;
const POSTPONE: u16 = 342;
const SKIP: u16 = 343;
const OPEN: u16 = 350;
const EXIT: u16 = 351;
const REMOVE_FIRST: u16 = 352;
const DEMO_CANCEL: u16 = 353;
const DEMO_RETRY: u16 = 354;
const DEMO_RESUME: u16 = 355;

#[derive(Default)]
enum DemoTransfer {
    #[default]
    Sending,
    Canceled,
    Resumed,
}

const CATEGORIES: [&str; 7] = [
    "General",
    "Appearance",
    "My device",
    "Connectivity",
    "Features",
    "Notifications",
    "About & updates",
];

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

enum Work {
    Checked(Result<Option<updater::Offer>, String>),
    Downloaded(Result<PathBuf, String>),
    Launched(bool),
}

enum LocalWork {
    Identity(Option<String>),
    Startup(bool, bool),
    Theme(bool),
    Discovery(Result<lan::Discovery, mdns_sd::Error>),
}

pub struct App {
    hwnd: HWND,
    native: HWND,
    ui: Desktop,
    tray: Tray,
    root: PathBuf,
    config: settings::Settings,
    identity: Option<String>,
    discovery: Option<lan::Discovery>,
    clipboard: clipboard::Monitor,
    clipboard_listening: bool,
    clipboard_seen: bool,
    taskbar_created: u32,
    page: u16,
    category: usize,
    hardware_at_launch: bool,
    frame_dark: std::cell::Cell<Option<bool>>,
    preference_rows: std::rc::Rc<slint::VecModel<Preference>>,
    notification_rows: std::rc::Rc<slint::VecModel<MessageRow>>,
    system_motion: bool,
    drop_registered: bool,
    dragging: bool,
    startup: bool,
    startup_busy: bool,
    saver: settings::Saver,
    system_dark: bool,
    system_accent: u32,
    diagnostics: bool,
    history: bool,
    lan_status: String,
    lan_pending: bool,
    theme_pending: bool,
    local_tx: mpsc::Sender<LocalWork>,
    local_rx: mpsc::Receiver<LocalWork>,
    staged: VecDeque<PathBuf>,
    dismissed: [bool; 3],
    demo_transfer: DemoTransfer,
    status: String,
    progress: Option<u32>,
    update_status: String,
    latest: Option<String>,
    offer: Option<updater::Offer>,
    busy: bool,
    tx: mpsc::SyncSender<Work>,
    rx: mpsc::Receiver<Work>,
}

impl App {
    pub fn new(
        hwnd: HWND,
        ui: Desktop,
        icon: HICON,
        small_icon: HICON,
        root: PathBuf,
        config: settings::Settings,
    ) -> Self {
        let hardware_at_launch = config.hardware_acceleration;
        let preference_rows = std::rc::Rc::new(slint::VecModel::default());
        ui.set_preferences(preference_rows.clone().into());
        let notification_rows = std::rc::Rc::new(slint::VecModel::default());
        ui.set_notifications(notification_rows.clone().into());
        let (tx, rx) = mpsc::sync_channel(1);
        let (local_tx, local_rx) = mpsc::channel();
        Self {
            hwnd,
            native: ptr::null_mut(),
            ui,
            tray: Tray {
                window: hwnd,
                icon,
                small_icon,
                managed: false,
            },
            root,
            config,
            identity: None,
            discovery: None,
            clipboard: Default::default(),
            clipboard_listening: false,
            clipboard_seen: false,
            taskbar_created: unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) },
            page: OVERVIEW,
            category: 0,
            hardware_at_launch,
            frame_dark: std::cell::Cell::new(None),
            preference_rows,
            notification_rows,
            system_motion: Self::system_motion(),
            drop_registered: false,
            dragging: false,
            startup: settings::startup_enabled(),
            startup_busy: false,
            saver: settings::Saver::default(),
            system_dark: settings::system_dark(),
            system_accent: model::windows_accent(),
            diagnostics: false,
            history: false,
            lan_status: "LAN discovery inactive.".into(),
            lan_pending: false,
            theme_pending: false,
            local_tx,
            local_rx,
            staged: VecDeque::new(),
            dismissed: [false; 3],
            demo_transfer: DemoTransfer::default(),
            status: String::new(),
            progress: None,
            update_status: "Ready to check GitHub Releases.".into(),
            latest: None,
            offer: None,
            busy: false,
            tx,
            rx,
        }
    }

    pub unsafe fn initialize(&mut self, foreground: bool) -> bool {
        if foreground && self.motion_enabled() {
            self.ui.set_splash(true);
        }
        let root = self.root.clone();
        self.local(move || LocalWork::Identity(identity::load_or_create(&root).ok()));
        let tray = self.tray.add();
        self.sync_clipboard();
        self.sync_discovery();
        SetTimer(self.hwnd, 1, 5_000, None);
        SetTimer(self.hwnd, 2, 24 * 60 * 60 * 1_000, None);
        self.refresh();
        tray
    }

    pub fn native_hwnd(&self) -> HWND {
        self.native
    }

    pub unsafe fn attach_native(&mut self, native: HWND) {
        self.native = native;
        // Replace Winit's drop target with MobSync's bounded file path queue.
        windows_sys::Win32::System::Ole::RevokeDragDrop(native);
        self.drop_registered = drop_target::register(native, self.hwnd);
        if !self.drop_registered {
            DragAcceptFiles(native, 1);
        }
    }

    fn sync_clipboard(&mut self) {
        if self.config.clipboard_paused {
            if self.clipboard_listening {
                unsafe {
                    RemoveClipboardFormatListener(self.hwnd);
                }
            }
            self.clipboard_listening = false;
            self.clipboard.reset();
        } else if !self.clipboard_listening {
            self.clipboard_listening = unsafe { AddClipboardFormatListener(self.hwnd) != 0 };
        }
    }

    fn sync_discovery(&mut self) {
        if !self.config.discover_lan {
            if let Some(discovery) = self.discovery.take() {
                std::thread::spawn(move || drop(discovery));
            }
            self.lan_status = "LAN discovery inactive.".into();
        } else if self.discovery.is_none() && !self.lan_pending {
            self.lan_pending = true;
            self.lan_status = "Starting LAN discovery…".into();
            self.local(move || LocalWork::Discovery(lan::Discovery::start()));
        }
    }

    fn local(&self, job: impl FnOnce() -> LocalWork + Send + 'static) {
        let tx = self.local_tx.clone();
        let window = self.hwnd as usize;
        std::thread::spawn(move || {
            if tx.send(job()).is_ok() {
                unsafe {
                    PostMessageW(window as HWND, LOCAL_WORK, 0, 0);
                }
            }
        });
    }

    fn set(&mut self, edit: impl FnOnce(&mut settings::Settings)) {
        edit(&mut self.config);
        self.saver
            .submit(self.root.clone(), self.hwnd as usize, self.config.clone());
    }

    fn system_motion() -> bool {
        let mut allowed = 1_i32;
        unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                (&mut allowed as *mut i32).cast(),
                0,
            );
        }
        allowed != 0
    }

    fn motion_enabled(&self) -> bool {
        self.config.animations && self.system_motion
    }

    unsafe fn exit_window(&mut self) {
        let _ = slint::quit_event_loop();
    }

    unsafe fn show(&self) {
        let _ = self.ui.show();
        if self.native.is_null() {
            return;
        }
        if IsIconic(self.native) != 0 {
            ShowWindow(self.native, SW_RESTORE);
        }
        SetForegroundWindow(self.native);
    }

    unsafe fn go(&mut self, page: u16, category: usize) {
        self.page = page;
        self.category = category;
        if page == SETTINGS && category == 6 {
            if let Some(discovery) = &self.discovery {
                self.lan_status = format!(
                    "LAN discovery active · {} new hints",
                    discovery.drain_hints()
                );
            }
        }
    }

    unsafe fn bring_to(&mut self, page: u16, category: usize) {
        if IsWindowVisible(self.native) == 0 || IsIconic(self.native) != 0 {
            self.show();
        }
        self.go(page, category);
    }

    unsafe fn check(&mut self, manual: bool) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.update_status = "Checking GitHub Releases…".into();
        let tx = self.tx.clone();
        let hwnd = self.hwnd as usize;
        std::thread::spawn(move || {
            if tx.send(Work::Checked(updater::check())).is_ok() {
                PostMessageW(hwnd as HWND, WORK, manual as usize, 0);
            }
        });
    }

    unsafe fn install(&mut self) {
        if self.busy {
            return;
        }
        let Some(offer) = self.offer.clone() else {
            return;
        };
        if std::env::current_exe().ok().as_deref() != Some(&updater::installed_exe(&self.root)) {
            self.update_status =
                "Install the Windows setup package to enable in-app installation.".into();
            return;
        }
        self.busy = true;
        self.progress = Some(0);
        self.update_status = "Downloading and verifying installer…".into();
        let root = self.root.clone();
        let tx = self.tx.clone();
        let hwnd = self.hwnd as usize;
        std::thread::spawn(move || {
            let result = updater::download(&root, offer, |percent| {
                if percent % 5 == 0 {
                    PostMessageW(hwnd as HWND, PROGRESS, percent as usize, 0);
                }
            });
            if tx.send(Work::Downloaded(result)).is_ok() {
                PostMessageW(hwnd as HWND, WORK, 0, 0);
            }
        });
    }

    unsafe fn work_done(&mut self, manual: bool) {
        let Ok(work) = self.rx.try_recv() else {
            return;
        };
        self.busy = false;
        match work {
            Work::Checked(Ok(Some(offer))) => {
                self.latest = Some(offer.version.clone());
                let skipped = self.config.skipped.as_deref() == Some(&offer.version);
                let is_postponed_version = self.config.postponed.as_deref() == Some(&offer.version);
                let postponed = is_postponed_version && now() < self.config.postpone_until;
                let newly_found = self
                    .offer
                    .as_ref()
                    .is_none_or(|previous| previous.version != offer.version);
                self.update_status = if skipped {
                    "This release was skipped."
                } else if postponed {
                    "Installation postponed for 24 hours."
                } else {
                    "A verified release is available."
                }
                .into();
                if (newly_found || is_postponed_version) && !skipped && !postponed && !manual {
                    self.tray.notify(
                        "MobSync update available",
                        &format!("Version {} is ready to review in Settings.", offer.version),
                    );
                }
                self.offer = Some(offer);
            }
            Work::Checked(Ok(None)) => {
                self.latest = Some(updater::CURRENT.into());
                self.offer = None;
                self.update_status = "You’re up to date.".into();
            }
            Work::Checked(Err(message)) => self.update_status = message,
            Work::Downloaded(Ok(directory)) => {
                self.busy = true;
                self.update_status = "Opening the verified installer…".into();
                let root = self.root.clone();
                let tx = self.tx.clone();
                let window = self.hwnd as usize;
                std::thread::spawn(move || {
                    let launched = updater::launch(&root, &directory).is_ok();
                    if !launched {
                        let _ = fs::remove_dir_all(directory);
                    }
                    if tx.send(Work::Launched(launched)).is_ok() {
                        PostMessageW(window as HWND, WORK, 0, 0);
                    }
                });
                return;
            }
            Work::Launched(true) => self.exit_window(),
            Work::Launched(false) => {
                self.update_status = "The verified installer could not be started.".into()
            }
            Work::Downloaded(Err(message)) => self.update_status = message,
        }
        self.progress = None;
    }

    unsafe fn tray_menu(&mut self) {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let pause = if self.config.clipboard_paused {
            "Resume clipboard monitoring"
        } else {
            "Pause clipboard monitoring"
        };
        for (id, label, flags) in [
            (0, "No phone connected", MF_GRAYED),
            (OPEN, "Open MobSync", 0),
            (SEND, "Send files…", 0),
            (PAUSE, pause, 0),
            (
                REMOTE,
                "Remote connectivity preference",
                if self.config.remote_allowed {
                    MF_CHECKED
                } else {
                    0
                },
            ),
            (SETTINGS, "Settings", 0),
            (EXIT, "Exit", 0),
        ] {
            AppendMenuW(menu, MF_STRING | flags, id as usize, wide(label).as_ptr());
        }
        let mut point: POINT = std::mem::zeroed();
        GetCursorPos(&mut point);
        let owner = if self.native.is_null() {
            self.hwnd
        } else {
            self.native
        };
        SetForegroundWindow(owner);
        let id = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            point.x,
            point.y,
            0,
            owner,
            ptr::null(),
        );
        DestroyMenu(menu);
        PostMessageW(self.hwnd, WM_NULL, 0, 0);
        if id != 0 {
            PostMessageW(self.hwnd, WM_COMMAND, id as usize, 0);
        }
    }

    unsafe fn command(&mut self, id: u16) {
        let id = match id {
            RAIL_DEVICE => CATEGORY + 2,
            RAIL_SEND => SEND,
            RAIL_PAUSE => PAUSE,
            _ => id,
        };
        self.status.clear();
        match id {
            OPEN => self.show(),
            EXIT => {
                if self.progress.is_some() {
                    self.status = "An update download is in progress.".into();
                } else {
                    self.exit_window();
                }
            }
            OVERVIEW..=SETTINGS => self.bring_to(id, 0),
            CATEGORY..=206 => self.go(SETTINGS, (id - CATEGORY) as usize),
            SEND => {
                self.bring_to(FILES, 0);
                self.choose_files();
            }
            SEND_FOLDER => {
                if let Some(path) = self.choose_folder("Select a folder to stage") {
                    self.add_path(path);
                }
            }
            PAUSE => {
                let paused = !self.config.clipboard_paused;
                self.set(|config| config.clipboard_paused = paused);
                self.sync_clipboard();
            }
            MOCK => {
                self.set(|config| config.mock = !config.mock);
                self.dismissed = [false; 3];
            }
            CLEAR => self.staged.clear(),
            REMOVE_FIRST => {
                self.staged.pop_front();
            }
            DEMO_CANCEL if self.config.mock => {
                self.demo_transfer = DemoTransfer::Canceled;
            }
            DEMO_RETRY if self.config.mock => {
                self.demo_transfer = DemoTransfer::Sending;
            }
            DEMO_RESUME if self.config.mock => {
                self.demo_transfer = DemoTransfer::Resumed;
            }
            DOWNLOADS => {
                if let Some(path) = self.choose_folder("Select MobSync’s download folder") {
                    self.set(|config| config.downloads = path);
                }
            }
            CAP_MIN if !self.native.is_null() => {
                PostMessageW(self.native, WM_SYSCOMMAND, SC_MINIMIZE as usize, 0);
            }
            CAP_MAX if !self.native.is_null() => {
                let action = if IsZoomed(self.native) != 0 {
                    SC_RESTORE
                } else {
                    SC_MAXIMIZE
                };
                PostMessageW(self.native, WM_SYSCOMMAND, action as usize, 0);
            }
            CAP_CLOSE => self.close(),
            HISTORY => {
                self.history = !self.history;
            }
            DIAGNOSTICS => {
                self.diagnostics = !self.diagnostics;
            }
            REPOSITORY => {
                std::thread::spawn(|| unsafe {
                    ShellExecuteW(
                        ptr::null_mut(),
                        wide("open").as_ptr(),
                        wide("https://github.com/Knoski50/phone-link-boosted").as_ptr(),
                        ptr::null(),
                        ptr::null(),
                        SW_SHOWNORMAL,
                    );
                });
            }
            THEME_FIRST..=319 => {
                let theme = [
                    settings::ThemeMode::System,
                    settings::ThemeMode::Dark,
                    settings::ThemeMode::Light,
                ][(id - THEME_FIRST) as usize];
                self.set(|config| {
                    config.theme = theme;
                    config.dark = theme == settings::ThemeMode::Dark;
                });
            }
            FOLLOW_ACCENT => {
                self.set(|config| config.follow_accent = !config.follow_accent);
            }
            CUSTOM_ACCENT => {
                let mut colors = [0; 16];
                let mut dialog: CHOOSECOLORW = std::mem::zeroed();
                dialog.lStructSize = std::mem::size_of::<CHOOSECOLORW>() as u32;
                dialog.hwndOwner = self.native;
                dialog.rgbResult = self.config.custom_accent;
                dialog.lpCustColors = colors.as_mut_ptr();
                dialog.Flags = CC_FULLOPEN | CC_RGBINIT;
                if ChooseColorW(&mut dialog) != 0 {
                    self.set(|config| config.custom_accent = dialog.rgbResult);
                }
            }
            HARDWARE_ACCELERATION => {
                self.set(|config| config.hardware_acceleration = !config.hardware_acceleration);
            }
            ANIMATIONS => {
                self.set(|config| config.animations = !config.animations);
            }
            START_MIN => {
                self.set(|config| config.start_minimized = !config.start_minimized);
            }
            STARTUP if !self.startup_busy => {
                self.startup_busy = true;
                let requested = !self.startup;
                self.local(move || {
                    LocalWork::Startup(requested, settings::set_startup(requested).is_ok())
                });
            }
            CLOSE_TRAY => {
                self.set(|config| config.close_to_tray = !config.close_to_tray);
            }
            MINIMIZE_TRAY => {
                self.set(|config| config.minimize_to_tray = !config.minimize_to_tray);
            }
            REMOTE => {
                self.set(|config| config.remote_allowed = !config.remote_allowed);
            }
            DISCOVER => {
                self.set(|config| config.discover_lan = !config.discover_lan);
                self.sync_discovery();
            }
            SENSITIVE => {
                self.set(|config| config.sensitive_filter = !config.sensitive_filter);
            }
            MODE..=323 => {
                let mode = [
                    NotificationMode::Disabled,
                    NotificationMode::IconsOnly,
                    NotificationMode::AppAndTitle,
                    NotificationMode::Full,
                ][(id - MODE) as usize];
                self.set(|config| config.notification_mode = mode);
            }
            APP_PREF..=327 if self.config.mock => {
                let pkg = model::APPS[(id - APP_PREF) as usize].3;
                self.set(|config| {
                    if config.excluded_apps.iter().any(|p| p == pkg) {
                        config.excluded_apps.retain(|p| p != pkg);
                    } else if config.excluded_apps.len() < 256 {
                        config.excluded_apps.push(pkg.into());
                    }
                });
            }
            DESKTOP_ALERTS => {
                self.set(|config| config.desktop_notifications = !config.desktop_notifications);
            }
            DISMISS_SYNC => {
                self.set(|config| config.dismissal_sync = !config.dismissal_sync);
            }
            DISMISS..=333 => {
                let index = (id - DISMISS) as usize;
                self.dismissed[index] = true;
            }
            CHECK => self.check(true),
            INSTALL => self.install(),
            POSTPONE | SKIP => {
                if let Some(version) = self.offer.as_ref().map(|offer| offer.version.clone()) {
                    self.set(|config| {
                        if id == SKIP {
                            config.skipped = Some(version);
                            config.postponed = None;
                        } else {
                            config.postponed = Some(version);
                            config.postpone_until = now().saturating_add(24 * 60 * 60);
                            config.skipped = None;
                        }
                    });
                    self.update_status = if id == SKIP {
                        "This release was skipped."
                    } else {
                        "Installation postponed for 24 hours."
                    }
                    .into();
                }
            }
            _ => {}
        }
    }

    unsafe fn choose_files(&mut self) {
        let mut result: Vec<u16> = vec![0; 32_768];
        let mut picker: OPENFILENAMEW = std::mem::zeroed();
        picker.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        picker.hwndOwner = self.native;
        picker.lpstrFile = result.as_mut_ptr();
        picker.nMaxFile = result.len() as u32;
        picker.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_ALLOWMULTISELECT | OFN_NOCHANGEDIR;
        if GetOpenFileNameW(&mut picker) == 0 {
            return;
        }
        use std::os::windows::ffi::OsStringExt;
        let mut entries = result
            .split(|c| *c == 0)
            .take_while(|s| !s.is_empty())
            .map(|s| PathBuf::from(std::ffi::OsString::from_wide(s)));
        if let Some(first) = entries.next() {
            let mut entries = entries.peekable();
            if entries.peek().is_none() {
                self.add_path(first);
            } else {
                for entry in entries.take(64) {
                    self.add_path(first.join(entry));
                }
            }
        }
    }

    unsafe fn choose_folder(&self, title: &str) -> Option<PathBuf> {
        use windows_sys::Win32::System::Com::{
            CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
        };
        if CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED as u32) < 0 {
            return None;
        }
        let title = wide(title);
        let mut info: BROWSEINFOW = std::mem::zeroed();
        info.hwndOwner = self.native;
        info.lpszTitle = title.as_ptr();
        info.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE;
        let item = SHBrowseForFolderW(&info);
        let mut path = [0; 260];
        let found = !item.is_null() && SHGetPathFromIDListW(item, path.as_mut_ptr()) != 0;
        if !item.is_null() {
            CoTaskMemFree(item.cast());
        }
        CoUninitialize();
        use std::os::windows::ffi::OsStringExt;
        found.then(|| {
            PathBuf::from(std::ffi::OsString::from_wide(
                path.split(|c| *c == 0).next().unwrap_or_default(),
            ))
        })
    }

    fn add_path(&mut self, path: PathBuf) {
        if self.staged.len() == 64 {
            self.status = "Review queue is limited to 64 items.".into();
        } else if !self.staged.contains(&path) {
            self.staged.push_back(path);
        }
    }

    unsafe fn drop_files(&mut self, drop: HDROP) {
        self.go(FILES, 0);
        let count = DragQueryFileW(drop, u32::MAX, ptr::null_mut(), 0);
        for index in 0..count.min(64) {
            let len = DragQueryFileW(drop, index, ptr::null_mut(), 0);
            let mut buffer = vec![0; len as usize + 1];
            if DragQueryFileW(drop, index, buffer.as_mut_ptr(), buffer.len() as u32) != 0 {
                use std::os::windows::ffi::OsStringExt;
                self.add_path(PathBuf::from(std::ffi::OsString::from_wide(
                    &buffer[..len as usize],
                )));
            }
        }
        DragFinish(drop);
    }

    unsafe fn drop_paths(&mut self, paths: *mut Vec<PathBuf>) {
        let paths = std::mem::take(&mut *paths);
        self.go(FILES, 0);
        for path in paths {
            self.add_path(path);
        }
    }

    unsafe fn close(&mut self) {
        if self.config.close_to_tray && self.tray.managed {
            self.ui.set_splash(false);
            let _ = self.ui.hide();
        } else {
            self.command(EXIT);
        }
    }

    pub unsafe fn message(&mut self, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match message {
            ACTIVATE => self.show(),
            TRAY => match l as u32 {
                WM_LBUTTONDBLCLK => self.show(),
                WM_CONTEXTMENU | WM_RBUTTONUP => self.tray_menu(),
                NIN_BALLOONUSERCLICK => self.bring_to(SETTINGS, 6),
                _ => {}
            },
            WM_CLOSE => self.close(),
            WM_SIZE if w as u32 == SIZE_MINIMIZED => {
                if self.config.minimize_to_tray && self.tray.managed {
                    let _ = self.ui.hide();
                }
            }
            WM_COMMAND if (w >> 16) == 0 => self.command(w as u16),
            WM_DROPFILES => {
                if l != 0 {
                    self.drop_paths(w as *mut Vec<PathBuf>);
                } else {
                    self.drop_files(w as HDROP);
                }
                self.dragging = false;
            }
            DRAG_STATE => {
                self.dragging = w != 0;
                if self.dragging {
                    self.go(FILES, 0);
                }
            }
            GRADIENT_CHANGED => {
                self.set(|config| config.gradient = w.min(30) as u8);
            }
            WM_CLIPBOARDUPDATE => {
                if !self.clipboard_listening
                    || !self
                        .clipboard
                        .observe(self.hwnd, self.config.sensitive_filter)
                    || self.clipboard_seen
                {
                    return Some(0);
                }
                self.clipboard_seen = true;
            }
            WM_TIMER if w == 1 || w == 2 => {
                if w == 1 {
                    KillTimer(self.hwnd, 1);
                }
                self.check(false);
            }
            WM_ACTIVATE => {
                frame::appearance(self.native, self.is_dark(), w & 0xffff != 0);
                return Some(0);
            }
            WM_DWMCOMPOSITIONCHANGED => {
                frame::apply(self.native, self.is_dark());
                return Some(0);
            }
            WM_DWMCOLORIZATIONCOLORCHANGED => {
                self.system_accent = model::windows_accent();
            }
            WM_SETTINGCHANGE | WM_THEMECHANGED => {
                self.system_motion = Self::system_motion();
                if !self.theme_pending {
                    self.theme_pending = true;
                    self.local(|| LocalWork::Theme(settings::system_dark()));
                }
            }
            PREF_FAILED => self.status = "Windows couldn’t save the latest preference.".into(),
            LOCAL_WORK => {
                while let Ok(work) = self.local_rx.try_recv() {
                    match work {
                        LocalWork::Identity(identity) => self.identity = identity,
                        LocalWork::Startup(enabled, ok) => {
                            self.startup_busy = false;
                            if ok {
                                self.startup = enabled;
                            } else {
                                self.status = "Windows couldn’t change launch at startup.".into();
                            }
                        }
                        LocalWork::Theme(dark) => {
                            self.system_dark = dark;
                            self.theme_pending = false;
                        }
                        LocalWork::Discovery(result) => {
                            self.lan_pending = false;
                            if self.config.discover_lan {
                                match result {
                                    Ok(discovery) => {
                                        self.discovery = Some(discovery);
                                        self.lan_status = "LAN discovery active.".into();
                                    }
                                    Err(_) => {
                                        self.lan_status = "LAN discovery couldn’t start.".into()
                                    }
                                }
                            }
                        }
                    }
                }
            }
            PROGRESS => self.progress = Some(w as u32),
            WORK => self.work_done(w != 0),
            _ if message == self.taskbar_created && message != 0 => {
                self.tray.add();
            }
            _ => return None,
        }
        self.refresh();
        Some(0)
    }
}

impl Drop for App {
    fn drop(&mut self) {
        unsafe {
            if self.drop_registered {
                drop_target::unregister(self.native);
            }
            if self.clipboard_listening {
                RemoveClipboardFormatListener(self.hwnd);
            }
        }
    }
}
