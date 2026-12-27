mod view;
use super::*;
use mobsync_protocol::NotificationMode;
use std::{collections::VecDeque, fs, path::PathBuf};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::{
        Controls::{Dialogs::*, SetScrollInfo, DRAWITEMSTRUCT, ODS_FOCUS, ODS_SELECTED},
        Input::KeyboardAndMouse::{GetFocus, SetFocus},
        Shell::{BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS, BROWSEINFOW},
    },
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
const DARK: u16 = 306;
const STARTUP: u16 = 307;
const CLOSE_TRAY: u16 = 308;
const MINIMIZE_TRAY: u16 = 309;
const REMOTE: u16 = 310;
const DISCOVER: u16 = 311;
const SENSITIVE: u16 = 312;
const MODE: u16 = 320;
const EXCLUSIONS: u16 = 330;
const DISMISS: u16 = 331;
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

const CATEGORIES: [&str; 10] = [
    "General",
    "Appearance",
    "Device & security",
    "Connectivity",
    "Clipboard",
    "Notifications",
    "File transfers",
    "Background",
    "Diagnostics",
    "Updates",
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
}

pub struct App {
    hwnd: HWND,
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
    dpi: i32,
    scroll: i32,
    height: i32,
    extent: i32,
    visual: view::Visual,
    edit: HWND,
    staged: VecDeque<PathBuf>,
    dismissed: bool,
    demo_transfer: DemoTransfer,
    status: String,
    progress: Option<u32>,
    update_status: String,
    latest: Option<String>,
    offer: Option<updater::Offer>,
    busy: bool,
    tx: mpsc::SyncSender<Work>,
    rx: mpsc::Receiver<Work>,
    transition: u8,
}

impl App {
    pub fn new(
        hwnd: HWND,
        icon: HICON,
        root: PathBuf,
        config: settings::Settings,
        identity: Option<String>,
    ) -> Self {
        let (tx, rx) = mpsc::sync_channel(1);
        Self {
            hwnd,
            tray: Tray {
                window: hwnd,
                icon,
                managed: false,
            },
            root,
            config,
            identity,
            discovery: None,
            clipboard: Default::default(),
            clipboard_listening: false,
            clipboard_seen: false,
            taskbar_created: unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) },
            page: OVERVIEW,
            category: 0,
            dpi: unsafe { GetDpiForWindow(hwnd).max(96) as i32 },
            scroll: 0,
            height: 0,
            extent: 0,
            visual: view::Visual::default(),
            edit: ptr::null_mut(),
            staged: VecDeque::new(),
            dismissed: false,
            demo_transfer: DemoTransfer::default(),
            status: String::new(),
            progress: None,
            update_status: "Ready to check GitHub Releases.".into(),
            latest: None,
            offer: None,
            busy: false,
            tx,
            rx,
            transition: 0,
        }
    }

    pub unsafe fn initialize(&mut self) -> bool {
        let tray = self.tray.add();
        self.sync_clipboard();
        self.sync_discovery();
        DragAcceptFiles(self.hwnd, 1);
        SetTimer(self.hwnd, 1, 5_000, None);
        SetTimer(self.hwnd, 2, 24 * 60 * 60 * 1_000, None);
        self.rebuild();
        tray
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
        if self.config.discover_lan && self.discovery.is_none() {
            match lan::Discovery::start() {
                Ok(discovery) => self.discovery = Some(discovery),
                Err(_) => self.status = "LAN browsing could not start.".into(),
            }
        } else if !self.config.discover_lan {
            self.discovery = None;
        }
    }

    fn set(&mut self, edit: impl FnOnce(&mut settings::Settings)) -> bool {
        let mut next = self.config.clone();
        edit(&mut next);
        match next.save(&self.root) {
            Ok(()) => {
                self.config = next;
                true
            }
            Err(_) => {
                self.status = "Windows could not save the change.".into();
                false
            }
        }
    }

    unsafe fn show(&self) {
        ShowWindow(self.hwnd, SW_RESTORE);
        SetForegroundWindow(self.hwnd);
        PostMessageW(self.hwnd, WM_SIZE, 0, 0);
    }

    unsafe fn go(&mut self, page: u16, category: usize) {
        self.page = page;
        self.category = category;
        self.scroll = 0;
        if IsWindowVisible(self.hwnd) != 0 && IsIconic(self.hwnd) == 0 {
            self.transition = 1;
            SetTimer(self.hwnd, 3, 20, None);
        }
    }

    unsafe fn bring_to(&mut self, page: u16, category: usize) {
        if IsWindowVisible(self.hwnd) == 0 || IsIconic(self.hwnd) != 0 {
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
            Work::Downloaded(Ok(directory)) => match updater::launch(&self.root, &directory) {
                Ok(()) => {
                    DestroyWindow(self.hwnd);
                }
                Err(_) => {
                    let _ = fs::remove_dir_all(directory);
                    self.update_status = "The verified installer could not be started.".into();
                }
            },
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
        SetForegroundWindow(self.hwnd);
        let id = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            point.x,
            point.y,
            0,
            self.hwnd,
            ptr::null(),
        );
        DestroyMenu(menu);
        PostMessageW(self.hwnd, WM_NULL, 0, 0);
        if id != 0 {
            PostMessageW(self.hwnd, WM_COMMAND, id as usize, 0);
        }
    }

    unsafe fn command(&mut self, id: u16) {
        self.status.clear();
        match id {
            OPEN => self.show(),
            EXIT => {
                if self.progress.is_some() {
                    self.status = "An update download is in progress.".into();
                } else {
                    DestroyWindow(self.hwnd);
                }
            }
            OVERVIEW..=SETTINGS => self.bring_to(id, 0),
            CATEGORY..=209 => self.go(SETTINGS, (id - CATEGORY) as usize),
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
                if self.set(|config| config.clipboard_paused = paused) {
                    self.sync_clipboard();
                }
            }
            MOCK => {
                self.set(|config| config.mock = !config.mock);
                self.dismissed = false;
            }
            CLEAR => self.staged.clear(),
            REMOVE_FIRST => {
                self.staged.pop_front();
            }
            DEMO_CANCEL if self.config.mock => self.demo_transfer = DemoTransfer::Canceled,
            DEMO_RETRY if self.config.mock => self.demo_transfer = DemoTransfer::Sending,
            DEMO_RESUME if self.config.mock => self.demo_transfer = DemoTransfer::Resumed,
            DOWNLOADS => {
                if let Some(path) = self.choose_folder("Select MobSync’s download folder") {
                    self.set(|config| config.downloads = path);
                }
            }
            DARK => {
                self.set(|config| config.dark = !config.dark);
            }
            STARTUP => {
                if settings::set_startup(!settings::startup_enabled()).is_err() {
                    self.status = "Windows could not change the startup entry.".into();
                }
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
                if self.set(|config| config.discover_lan = !config.discover_lan) {
                    self.sync_discovery();
                }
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
            EXCLUSIONS if !self.edit.is_null() => {
                let mut text = vec![0; 4097];
                let count = GetWindowTextW(self.edit, text.as_mut_ptr(), text.len() as i32);
                let text = String::from_utf16_lossy(&text[..count.max(0) as usize]);
                let mut apps: Vec<_> = text
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect();
                if apps.len() > 256
                    || apps.iter().any(|s| {
                        s.len() > 128
                            || !s
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                    })
                {
                    self.status = "Use comma-separated Android app IDs.".into();
                } else {
                    apps.sort_unstable();
                    apps.dedup();
                    self.set(|config| config.excluded_apps = apps);
                }
            }
            DISMISS => self.dismissed = true,
            CHECK => self.check(true),
            INSTALL => self.install(),
            POSTPONE | SKIP => {
                if let Some(version) = self.offer.as_ref().map(|offer| offer.version.clone()) {
                    if self.set(|config| {
                        if id == SKIP {
                            config.skipped = Some(version);
                            config.postponed = None;
                        } else {
                            config.postponed = Some(version);
                            config.postpone_until = now().saturating_add(24 * 60 * 60);
                            config.skipped = None;
                        }
                    }) {
                        self.update_status = if id == SKIP {
                            "This release was skipped."
                        } else {
                            "Installation postponed for 24 hours."
                        }
                        .into();
                    }
                }
            }
            _ => {}
        }
    }

    unsafe fn choose_files(&mut self) {
        let mut result: Vec<u16> = vec![0; 32_768];
        let mut picker: OPENFILENAMEW = std::mem::zeroed();
        picker.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        picker.hwndOwner = self.hwnd;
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
        info.hwndOwner = self.hwnd;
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

    pub unsafe fn message(&mut self, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match message {
            ACTIVATE => self.show(),
            TRAY => match l as u32 {
                WM_LBUTTONDBLCLK => self.show(),
                WM_CONTEXTMENU | WM_RBUTTONUP => self.tray_menu(),
                NIN_BALLOONUSERCLICK => {
                    self.bring_to(SETTINGS, 9);
                    self.rebuild();
                }
                _ => {}
            },
            WM_CLOSE => {
                if self.config.close_to_tray && self.tray.managed {
                    KillTimer(self.hwnd, 3);
                    self.transition = 0;
                    ShowWindow(self.hwnd, SW_HIDE);
                } else {
                    self.command(EXIT);
                }
            }
            WM_SIZE => {
                if w as u32 == SIZE_MINIMIZED {
                    KillTimer(self.hwnd, 3);
                    self.transition = 0;
                    if self.config.minimize_to_tray && self.tray.managed {
                        ShowWindow(self.hwnd, SW_HIDE);
                    }
                } else {
                    self.rebuild();
                }
            }
            WM_DPICHANGED => {
                self.dpi = (w & 0xffff) as i32;
                let suggested = &*(l as *const RECT);
                SetWindowPos(
                    self.hwnd,
                    ptr::null_mut(),
                    suggested.left,
                    suggested.top,
                    suggested.right - suggested.left,
                    suggested.bottom - suggested.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                self.rebuild();
            }
            WM_ERASEBKGND => return Some(1),
            WM_PAINT => self.paint(),
            WM_DRAWITEM => return Some(self.draw_button(&*(l as *const DRAWITEMSTRUCT)) as isize),
            WM_VSCROLL => {
                let command = (w & 0xffff) as i32;
                let mut info: SCROLLINFO = std::mem::zeroed();
                info.cbSize = std::mem::size_of::<SCROLLINFO>() as u32;
                info.fMask = SIF_TRACKPOS;
                GetScrollInfo(self.hwnd, SB_VERT, &mut info);
                self.scroll = match command {
                    SB_LINEUP => self.scroll - 48,
                    SB_LINEDOWN => self.scroll + 48,
                    SB_PAGEUP => self.scroll - self.height,
                    SB_PAGEDOWN => self.scroll + self.height,
                    SB_THUMBPOSITION | SB_THUMBTRACK => info.nTrackPos,
                    SB_TOP => 0,
                    SB_BOTTOM => self.extent,
                    _ => self.scroll,
                };
                self.rebuild();
            }
            WM_MOUSEWHEEL => {
                self.scroll -= ((w >> 16) as i16 as i32) * 48 / 120;
                self.rebuild();
            }
            WM_COMMAND if (w >> 16) == 0 => {
                self.command(w as u16);
                if IsWindow(self.hwnd) != 0 {
                    self.rebuild();
                }
            }
            WM_DROPFILES => {
                self.drop_files(w as HDROP);
                self.rebuild();
            }
            WM_CLIPBOARDUPDATE => {
                if self.clipboard_listening
                    && self
                        .clipboard
                        .observe(self.hwnd, self.config.sensitive_filter)
                    && !self.clipboard_seen
                {
                    self.clipboard_seen = true;
                    if IsWindowVisible(self.hwnd) != 0
                        && IsIconic(self.hwnd) == 0
                        && self.page == SETTINGS
                        && self.category == 4
                    {
                        self.rebuild();
                    }
                }
            }
            WM_TIMER if w == 1 || w == 2 => {
                if w == 1 {
                    KillTimer(self.hwnd, 1);
                }
                self.check(false);
                if IsWindowVisible(self.hwnd) != 0 && self.page == SETTINGS && self.category == 9 {
                    self.rebuild();
                }
            }
            WM_TIMER if w == 3 => {
                if self.transition >= 6
                    || IsWindowVisible(self.hwnd) == 0
                    || IsIconic(self.hwnd) != 0
                {
                    KillTimer(self.hwnd, 3);
                    self.transition = 0;
                } else {
                    self.transition += 1;
                }
                InvalidateRect(self.hwnd, ptr::null(), 0);
            }
            PROGRESS => {
                self.progress = Some(w as u32);
                if IsWindowVisible(self.hwnd) != 0
                    && IsIconic(self.hwnd) == 0
                    && self.page == SETTINGS
                    && self.category == 9
                {
                    self.rebuild();
                }
            }
            WORK => {
                self.work_done(w != 0);
                if IsWindow(self.hwnd) != 0
                    && IsWindowVisible(self.hwnd) != 0
                    && IsIconic(self.hwnd) == 0
                {
                    self.rebuild();
                }
            }
            _ if message == self.taskbar_created && message != 0 => {
                self.tray.add();
            }
            _ => return None,
        }
        Some(0)
    }
}

impl Drop for App {
    fn drop(&mut self) {
        if self.clipboard_listening {
            unsafe {
                RemoveClipboardFormatListener(self.hwnd);
            }
        }
    }
}
