mod drop_target;
mod presenter;
mod view;
use super::*;
use mobsync_protocol::NotificationMode;
use std::{collections::VecDeque, fs, path::PathBuf};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::{
        Controls::{Dialogs::*, DRAWITEMSTRUCT, ODS_FOCUS, ODS_SELECTED},
        Input::KeyboardAndMouse::{GetFocus, ReleaseCapture, SetCapture},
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
const THEME_MENU: u16 = 306;
const START_MIN: u16 = 313;
const FOLLOW_ACCENT: u16 = 314;
const CUSTOM_ACCENT: u16 = 315;
const ANIMATIONS: u16 = 316;
const HARDWARE_ACCELERATION: u16 = 363;
const WARM_LAYOUTS: u32 = WM_APP + 20;
const THEME_FIRST: u16 = 317;
const MODE_MENU: u16 = 324;
const APP_PREF: u16 = 325;
const DIAGNOSTICS: u16 = 356;
const REPOSITORY: u16 = 357;
const HISTORY: u16 = 358;
const CAP_MIN: u16 = 360;
const CAP_MAX: u16 = 361;
const CAP_CLOSE: u16 = 362;
const LOCAL_WORK: u32 = WM_APP + 15;
const DRAG_STATE: u32 = WM_APP + 16;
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
    layout: Option<std::rc::Rc<view::Layout>>,
    retained: view::Retained,
    splash: Option<view::Tween>,
    splash_buffer: Option<view::FrameStore>,
    splash_artwork: Option<view::SplashArtwork>,
    outgoing_frame: view::FrameStore,
    hardware_at_launch: bool,
    system_motion: bool,
    presenter: presenter::Presenter,
    direction: i32,
    indicator_origin: Option<(bool, i32)>,
    scroll_motion: Option<(i32, i32, view::Tween)>,
    scroll_drag: Option<i32>,
    outgoing: Option<(std::rc::Rc<view::Layout>, i32)>,
    pressed: Option<u16>,
    press_tracks: Vec<(u16, f32, bool, view::Tween)>,
    slider: HWND,
    drop_registered: bool,
    dragging: bool,
    frame: view::FrameStore,
    startup: bool,
    startup_busy: bool,
    saver: settings::Saver,
    system_dark: bool,
    system_accent: u32,
    old_theme: Option<view::Theme>,
    selector: Option<u16>,
    diagnostics: bool,
    history: bool,
    lan_status: String,
    lan_pending: bool,
    theme_pending: bool,
    local_tx: mpsc::Sender<LocalWork>,
    local_rx: mpsc::Receiver<LocalWork>,
    staged: VecDeque<PathBuf>,
    dismissed: [bool; 3],
    dismiss_animation: Option<(usize, view::Tween)>,
    demo_transfer: DemoTransfer,
    status: String,
    progress: Option<u32>,
    update_status: String,
    latest: Option<String>,
    offer: Option<updater::Offer>,
    busy: bool,
    tx: mpsc::SyncSender<Work>,
    rx: mpsc::Receiver<Work>,
    transition: Option<view::Tween>,
    page_motion: bool,
    prior_meters: [f32; 4],
    pointer: Option<u16>,
    hover_tracks: Vec<(u16, f32, bool, view::Tween)>,
    switching: Option<(u16, f32)>,
    prior_page: u16,
    prior_category: usize,
}

impl App {
    pub fn new(
        hwnd: HWND,
        icon: HICON,
        small_icon: HICON,
        root: PathBuf,
        config: settings::Settings,
    ) -> Self {
        let hardware_at_launch = config.hardware_acceleration;
        let (tx, rx) = mpsc::sync_channel(1);
        let (local_tx, local_rx) = mpsc::channel();
        Self {
            hwnd,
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
            dpi: unsafe { GetDpiForWindow(hwnd).max(96) as i32 },
            scroll: 0,
            height: 0,
            extent: 0,
            layout: None,
            retained: view::Retained::default(),
            splash: None,
            splash_buffer: None,
            splash_artwork: None,
            outgoing_frame: view::FrameStore::default(),
            hardware_at_launch,
            system_motion: Self::system_motion(),
            presenter: presenter::Presenter::new(hardware_at_launch),
            direction: 1,
            indicator_origin: None,
            scroll_motion: None,
            scroll_drag: None,
            outgoing: None,
            pressed: None,
            press_tracks: Vec::with_capacity(2),
            slider: ptr::null_mut(),
            drop_registered: false,
            dragging: false,
            frame: view::FrameStore::default(),
            startup: settings::startup_enabled(),
            startup_busy: false,
            saver: settings::Saver::default(),
            system_dark: settings::system_dark(),
            system_accent: view::windows_accent(),
            old_theme: None,
            selector: None,
            diagnostics: false,
            history: false,
            lan_status: "LAN discovery inactive.".into(),
            lan_pending: false,
            theme_pending: false,
            local_tx,
            local_rx,
            staged: VecDeque::new(),
            dismissed: [false; 3],
            dismiss_animation: None,
            demo_transfer: DemoTransfer::default(),
            status: String::new(),
            progress: None,
            update_status: "Ready to check GitHub Releases.".into(),
            latest: None,
            offer: None,
            busy: false,
            tx,
            rx,
            transition: None,
            page_motion: false,
            prior_meters: [0.0; 4],
            pointer: None,
            hover_tracks: Vec::with_capacity(3),
            switching: None,
            prior_page: OVERVIEW,
            prior_category: 0,
        }
    }

    pub unsafe fn initialize(&mut self, foreground: bool) -> bool {
        let root = self.root.clone();
        self.local(move || LocalWork::Identity(identity::load_or_create(&root).ok()));
        if foreground && self.motion_enabled() {
            self.splash = Some(view::Tween::new(2000));
            SetTimer(self.hwnd, 3, 16, None);
        }
        let tray = self.tray.add();
        self.sync_clipboard();
        self.sync_discovery();
        self.drop_registered = drop_target::register(self.hwnd);
        if !self.drop_registered {
            DragAcceptFiles(self.hwnd, 1);
        }
        SetTimer(self.hwnd, 1, 5_000, None);
        SetTimer(self.hwnd, 2, 24 * 60 * 60 * 1_000, None);
        self.rebuild();
        PostMessageW(self.hwnd, WARM_LAYOUTS, 0, 0);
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

    fn animation_value(&self) -> f32 {
        self.transition.as_ref().map_or(1.0, view::Tween::value)
    }

    fn hover_value(&self, id: u16) -> f32 {
        self.hover_tracks.iter().find(|track| track.0 == id).map_or(
            f32::from(self.pointer == Some(id)),
            |(_, from, on, tween)| from + (f32::from(*on) - from) * tween.value(),
        )
    }

    fn press_value(&self, id: u16, native: bool) -> f32 {
        if !self.motion_enabled() {
            return f32::from(native);
        }
        self.press_tracks.iter().find(|track| track.0 == id).map_or(
            f32::from(self.pressed == Some(id) || native),
            |(_, from, down, tween)| {
                if *down {
                    from + (1.0 - from) * tween.value()
                } else {
                    let phase = (tween.elapsed() / 205.0).min(1.0);
                    from * (1.0 - phase).powi(2) * (phase * 5.4).cos()
                }
            },
        )
    }

    unsafe fn move_scrollbar(&mut self, y: i32, offset: i32) {
        if let Some((track, thumb)) = self.scrollbar() {
            let travel = (track.bottom - track.top - (thumb.bottom - thumb.top)).max(1);
            let position = (y - offset - track.top).clamp(0, travel);
            self.scroll = position * (self.extent - self.height) / travel;
            self.position_controls();
            self.redraw();
            self.invalidate_controls();
        }
    }

    fn switch_value(&self, id: u16, on: bool) -> f32 {
        let end = f32::from(on);
        self.switching
            .filter(|(control, _)| *control == id)
            .map_or(end, |(_, from)| {
                from + (end - from) * self.animation_value()
            })
    }

    unsafe fn animate(&mut self, page_motion: bool) {
        self.prior_meters = self.meters();
        self.page_motion = page_motion;
        if self.motion_enabled() && IsWindowVisible(self.hwnd) != 0 && IsIconic(self.hwnd) == 0 {
            self.transition = Some(view::Tween::new(190));
            SetTimer(self.hwnd, 3, 16, None);
        } else {
            self.transition = None;
            self.old_theme = None;
            self.switching = None;
        }
    }

    pub(super) fn indicator_from(&self, id: u16, fallback: i32) -> i32 {
        if (CATEGORY..CATEGORY + 7).contains(&id) {
            return view::TITLE + 58 + self.prior_category as i32 * 40;
        }
        match self.prior_page {
            SETTINGS => self.height - 96,
            OVERVIEW..=NOTIFICATIONS => view::TITLE + 22 + (self.prior_page - OVERVIEW) as i32 * 43,
            _ => fallback,
        }
    }

    fn caption_close(&self) {
        unsafe {
            PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
        }
    }

    unsafe fn exit_window(&mut self) {
        if self.drop_registered {
            drop_target::unregister(self.hwnd);
            self.drop_registered = false;
        }
        DestroyWindow(self.hwnd);
    }

    unsafe fn scroll_to(&mut self, target: i32) {
        let target = target.clamp(0, (self.extent - self.height).max(0));
        if target == self.scroll {
            self.scroll_motion = None;
            return;
        }
        if self.motion_enabled() && IsWindowVisible(self.hwnd) != 0 && IsIconic(self.hwnd) == 0 {
            self.scroll_motion = Some((self.scroll, target, view::Tween::new(175)));
            SetTimer(self.hwnd, 3, 16, None);
        } else {
            self.scroll = target;
            self.position_controls();
            self.redraw();
            self.invalidate_controls();
        }
    }

    unsafe fn show(&self) {
        ShowWindow(self.hwnd, SW_RESTORE);
        SetForegroundWindow(self.hwnd);
        PostMessageW(self.hwnd, WM_SIZE, 0, 0);
    }

    unsafe fn go(&mut self, page: u16, category: usize) {
        if self.page != page || self.category != category {
            self.retain_page_scroll();
            let current = (self.page, self.category);
            self.direction = if (page, category) > current { 1 } else { -1 };
            let category_motion = self.page == SETTINGS && page == SETTINGS;
            let active = if category_motion {
                CATEGORY + self.category as u16
            } else {
                self.page
            };
            self.indicator_origin = self.current_indicator(active).map(|y| (category_motion, y));
            let outgoing = self.layout.clone().map(|layout| (layout, self.scroll));
            self.scroll_motion = None;
            self.prior_page = self.page;
            self.prior_category = self.category;
            self.selector = None;
            self.dismiss_animation = None;
            self.animate(true);
            self.outgoing = if self.transition.is_some() {
                outgoing
            } else {
                None
            };
            self.page = page;
            self.category = category;
            self.scroll = self.page_scroll(page, category);
            if page == SETTINGS && category == 6 {
                if let Some(discovery) = &self.discovery {
                    self.lan_status = format!(
                        "LAN discovery active · {} new hints",
                        discovery.drain_hints()
                    );
                }
            }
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
        let before = self.base_theme();
        let current_colors = self.colors();
        if id != THEME_MENU && id != MODE_MENU {
            self.selector = None;
        }
        let prior_switch = match id {
            START_MIN => Some(self.config.start_minimized),
            CLOSE_TRAY => Some(self.config.close_to_tray),
            MINIMIZE_TRAY => Some(self.config.minimize_to_tray),
            PAUSE => Some(!self.config.clipboard_paused),
            DISCOVER => Some(self.config.discover_lan),
            REMOTE => Some(self.config.remote_allowed),
            SENSITIVE => Some(self.config.sensitive_filter),
            FOLLOW_ACCENT => Some(self.config.follow_accent),
            MOCK => Some(self.config.mock),
            DESKTOP_ALERTS => Some(self.config.desktop_notifications),
            DISMISS_SYNC => Some(self.config.dismissal_sync),
            APP_PREF..=327 => Some(
                !self
                    .config
                    .excluded_apps
                    .iter()
                    .any(|a| a == view::APPS[(id - APP_PREF) as usize].3),
            ),
            _ => None,
        };
        if let Some(on) = prior_switch {
            self.switching = Some((id, self.switch_value(id, on)));
            self.animate(false);
        }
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
                self.animate(true);
            }
            CLEAR => self.staged.clear(),
            REMOVE_FIRST => {
                self.staged.pop_front();
            }
            DEMO_CANCEL if self.config.mock => {
                self.animate(false);
                self.demo_transfer = DemoTransfer::Canceled;
            }
            DEMO_RETRY if self.config.mock => {
                self.animate(false);
                self.demo_transfer = DemoTransfer::Sending;
            }
            DEMO_RESUME if self.config.mock => {
                self.animate(false);
                self.demo_transfer = DemoTransfer::Resumed;
            }
            DOWNLOADS => {
                if let Some(path) = self.choose_folder("Select MobSync’s download folder") {
                    self.set(|config| config.downloads = path);
                }
            }
            CAP_MIN => {
                PostMessageW(self.hwnd, WM_SYSCOMMAND, SC_MINIMIZE as usize, 0);
            }
            CAP_MAX => {
                let action = if IsZoomed(self.hwnd) != 0 {
                    SC_RESTORE
                } else {
                    SC_MAXIMIZE
                };
                PostMessageW(self.hwnd, WM_SYSCOMMAND, action as usize, 0);
            }
            CAP_CLOSE => self.caption_close(),
            HISTORY => {
                self.history = !self.history;
                self.animate(true);
            }
            DIAGNOSTICS => {
                self.diagnostics = !self.diagnostics;
                self.animate(true);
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
            THEME_MENU | MODE_MENU => {
                self.selector = if self.selector == Some(id) {
                    None
                } else {
                    Some(id)
                };
                self.animate(true);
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
                self.selector = None;
            }
            FOLLOW_ACCENT => {
                self.set(|config| config.follow_accent = !config.follow_accent);
            }
            CUSTOM_ACCENT => {
                let mut colors = [0; 16];
                let mut dialog: CHOOSECOLORW = std::mem::zeroed();
                dialog.lStructSize = std::mem::size_of::<CHOOSECOLORW>() as u32;
                dialog.hwndOwner = self.hwnd;
                dialog.rgbResult = self.config.custom_accent;
                dialog.lpCustColors = colors.as_mut_ptr();
                dialog.Flags = CC_FULLOPEN | CC_RGBINIT;
                if ChooseColorW(&mut dialog) != 0 {
                    self.set(|config| config.custom_accent = dialog.rgbResult);
                }
            }
            HARDWARE_ACCELERATION => {
                self.switching = Some((id, f32::from(self.config.hardware_acceleration)));
                self.set(|config| config.hardware_acceleration = !config.hardware_acceleration);
                self.animate(false);
            }
            ANIMATIONS => {
                self.set(|config| config.animations = !config.animations);
                self.animate(false);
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
                self.selector = None;
                self.animate(true);
            }
            APP_PREF..=327 if self.config.mock => {
                let pkg = view::APPS[(id - APP_PREF) as usize].3;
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
                if self.motion_enabled() {
                    self.dismiss_animation = Some((index, view::Tween::new(170)));
                    SetTimer(self.hwnd, 3, 16, None);
                }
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
        if before != self.base_theme() {
            frame::apply(self.hwnd, self.is_dark());
            self.old_theme = Some(current_colors);
            self.animate(false);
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

    unsafe fn drop_paths(&mut self, paths: *mut Vec<PathBuf>) {
        let paths = std::mem::take(&mut *paths);
        self.go(FILES, 0);
        for path in paths {
            self.add_path(path);
        }
    }

    pub unsafe fn message(&mut self, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match message {
            ACTIVATE => self.show(),
            TRAY => match l as u32 {
                WM_LBUTTONDBLCLK => self.show(),
                WM_CONTEXTMENU | WM_RBUTTONUP => self.tray_menu(),
                NIN_BALLOONUSERCLICK => {
                    self.bring_to(SETTINGS, 6);
                    self.rebuild();
                }
                _ => {}
            },
            WM_CLOSE => {
                if self.config.close_to_tray && self.tray.managed {
                    KillTimer(self.hwnd, 3);
                    self.transition = None;
                    self.splash = None;
                    self.splash_buffer = None;
                    self.splash_artwork = None;
                    self.scroll_motion = None;
                    self.outgoing = None;
                    self.indicator_origin = None;
                    self.pressed = None;
                    self.press_tracks.clear();
                    self.hover_tracks.clear();
                    self.dismiss_animation = None;
                    self.pointer = None;
                    self.old_theme = None;
                    self.switching = None;
                    ShowWindow(self.hwnd, SW_HIDE);
                } else {
                    self.command(EXIT);
                }
            }
            WM_SIZE => {
                if w as u32 == SIZE_MINIMIZED {
                    KillTimer(self.hwnd, 3);
                    self.transition = None;
                    self.splash = None;
                    self.splash_buffer = None;
                    self.splash_artwork = None;
                    self.scroll_motion = None;
                    self.outgoing = None;
                    self.indicator_origin = None;
                    self.pressed = None;
                    self.press_tracks.clear();
                    self.hover_tracks.clear();
                    self.dismiss_animation = None;
                    self.pointer = None;
                    self.old_theme = None;
                    self.switching = None;
                    if self.config.minimize_to_tray && self.tray.managed {
                        ShowWindow(self.hwnd, SW_HIDE);
                    }
                } else {
                    frame::apply(self.hwnd, self.is_dark());
                    self.rebuild();
                }
            }
            WM_ACTIVATE => {
                frame::appearance(self.hwnd, self.is_dark(), w & 0xffff != 0);
                return None;
            }
            WM_DWMCOMPOSITIONCHANGED => {
                frame::apply(self.hwnd, self.is_dark());
                self.presenter.retry(self.hardware_at_launch);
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
            WARM_LAYOUTS => self.warm_layouts(),
            WM_NOTIFY if l != 0 && !self.slider.is_null() => {
                use windows_sys::Win32::UI::Controls::*;
                let head = &*(l as *const NMHDR);
                if head.hwndFrom == self.slider && head.code == NM_CUSTOMDRAW {
                    let draw = &*(l as *const NMCUSTOMDRAW);
                    if draw.dwDrawStage == CDDS_PREPAINT {
                        self.draw_slider(draw);
                        return Some(CDRF_SKIPDEFAULT as isize);
                    }
                }
                return None;
            }
            WM_DRAWITEM => return Some(self.draw_button(&*(l as *const DRAWITEMSTRUCT)) as isize),
            WM_LBUTTONDOWN => {
                if self.splash.take().is_some() {
                    self.splash_buffer = None;
                    self.splash_artwork = None;
                    self.position_controls();
                    self.redraw();
                    self.invalidate_controls();
                    return Some(0);
                }
                if let Some((track, thumb)) = self.scrollbar() {
                    let point = POINT {
                        x: (l as i16) as i32,
                        y: ((l >> 16) as i16) as i32,
                    };
                    if PtInRect(&track, point) != 0 {
                        let offset = if PtInRect(&thumb, point) != 0 {
                            point.y - thumb.top
                        } else {
                            (thumb.bottom - thumb.top) / 2
                        };
                        self.scroll_drag = Some(offset);
                        self.scroll_motion = None;
                        SetCapture(self.hwnd);
                        self.move_scrollbar(point.y, offset);
                        return Some(0);
                    }
                }
                return None;
            }
            WM_MOUSEMOVE if self.scroll_drag.is_some() => {
                self.move_scrollbar(((l >> 16) as i16) as i32, self.scroll_drag.unwrap())
            }
            WM_LBUTTONUP if self.scroll_drag.take().is_some() => {
                ReleaseCapture();
                self.redraw();
            }
            WM_CAPTURECHANGED => {
                if self.scroll_drag.take().is_some() {
                    self.redraw();
                }
            }
            WM_MOUSEWHEEL => {
                let delta = -((w >> 16) as i16 as i32) * 62 / 120;
                let target = self
                    .scroll_motion
                    .as_ref()
                    .map_or(self.scroll, |(_, to, _)| *to)
                    + delta;
                self.scroll_to(target);
            }
            WM_KEYDOWN if w == 27 && self.splash.take().is_some() => {
                self.splash_buffer = None;
                self.position_controls();
                self.redraw();
                self.invalidate_controls();
            }
            WM_KEYDOWN => {
                use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
                    VK_END, VK_HOME, VK_NEXT, VK_PRIOR,
                };
                let target = match w as u16 {
                    VK_HOME => 0,
                    VK_END => self.extent,
                    VK_PRIOR => self.scroll - self.height + view::TITLE,
                    VK_NEXT => self.scroll + self.height - view::TITLE,
                    _ => return None,
                };
                self.scroll_to(target);
            }
            WM_COMMAND if (w >> 16) == 0 => {
                self.command(w as u16);
                if IsWindow(self.hwnd) != 0 {
                    self.rebuild();
                }
            }
            WM_DROPFILES => {
                if l != 0 {
                    unsafe {
                        self.drop_paths(w as *mut Vec<PathBuf>);
                    }
                } else {
                    self.drop_files(w as HDROP);
                }
                self.dragging = false;
                self.animate(true);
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
                if IsWindowVisible(self.hwnd) != 0 && self.page == SETTINGS && self.category == 6 {
                    self.rebuild();
                }
            }
            WM_TIMER if w == 3 => {
                let visible = IsWindowVisible(self.hwnd) != 0 && IsIconic(self.hwnd) == 0;
                let repaint = self.transition.is_some()
                    || self.dismiss_animation.is_some()
                    || self.splash.is_some()
                    || self.scroll_motion.is_some();
                let theme_changed = self.old_theme.is_some();
                if self.page_motion {
                    self.invalidate_control(self.page);
                    self.invalidate_control(self.prior_page);
                    if self.page == SETTINGS {
                        self.invalidate_control(CATEGORY + self.category as u16);
                        self.invalidate_control(CATEGORY + self.prior_category as u16);
                    }
                }
                if self.dismiss_animation.is_some() && visible {
                    self.position_controls();
                    self.invalidate_controls();
                }
                if let Some((id, _)) = self.switching {
                    self.invalidate_control(id);
                }
                if let Some((from, to, tween)) = &self.scroll_motion {
                    let value = if visible { tween.value() } else { 1.0 };
                    self.scroll = (*from as f32 + (*to - *from) as f32 * value).round() as i32;
                    if value >= 1.0 {
                        self.scroll_motion = None;
                    }
                    self.position_controls();
                    self.invalidate_controls();
                }
                for (id, _, _, _) in &self.press_tracks {
                    self.invalidate_control(*id);
                }
                self.press_tracks
                    .retain(|track| visible && track.3.value() < 1.0);
                for (id, _, _, _) in &self.hover_tracks {
                    self.invalidate_control(*id);
                }
                self.hover_tracks
                    .retain(|track| track.3.value() < 1.0 && visible);
                if self.animation_value() >= 1.0 || !visible {
                    self.transition = None;
                    self.page_motion = false;
                    self.outgoing = None;
                    self.indicator_origin = None;
                    self.prior_page = self.page;
                    self.prior_category = self.category;
                    self.old_theme = None;
                    self.switching = None;
                }
                if self
                    .dismiss_animation
                    .as_ref()
                    .is_some_and(|(_, tween)| tween.value() >= 1.0 || !visible)
                {
                    self.dismiss_animation = None;
                    self.rebuild();
                }
                if self
                    .splash
                    .as_ref()
                    .is_some_and(|tween| tween.elapsed() >= 2000.0 || !visible)
                {
                    self.splash = None;
                    self.splash_buffer = None;
                    self.splash_artwork = None;
                    self.position_controls();
                    self.invalidate_controls();
                }
                if self.transition.is_none()
                    && self.hover_tracks.is_empty()
                    && self.press_tracks.is_empty()
                    && self.dismiss_animation.is_none()
                    && self.splash.is_none()
                    && self.scroll_motion.is_none()
                {
                    KillTimer(self.hwnd, 3);
                }
                if repaint {
                    self.redraw();
                }
                if theme_changed {
                    self.invalidate_controls();
                }
            }
            view::PRESS => {
                let id = w as u16;
                let down = l != 0;
                if (self.pressed == Some(id)) != down {
                    let from = self.press_value(id, false);
                    self.pressed = if down { Some(id) } else { None };
                    self.press_tracks.retain(|track| track.0 != id);
                    if self.motion_enabled()
                        && IsWindowVisible(self.hwnd) != 0
                        && IsIconic(self.hwnd) == 0
                    {
                        self.press_tracks.push((
                            id,
                            from,
                            down,
                            view::Tween::new(if down { 95 } else { 205 }),
                        ));
                        SetTimer(self.hwnd, 3, 16, None);
                    }
                    self.invalidate_control(id);
                }
            }
            view::HOVER => {
                let id = w as u16;
                let on = l != 0;
                let changed = if on {
                    self.pointer != Some(id)
                } else {
                    self.pointer == Some(id)
                };
                if changed {
                    let old = self.hover_value(id);
                    if on {
                        self.pointer = Some(id);
                    } else {
                        self.pointer = None;
                    }
                    self.hover_tracks.retain(|track| track.0 != id);
                    if self.motion_enabled()
                        && IsWindowVisible(self.hwnd) != 0
                        && IsIconic(self.hwnd) == 0
                    {
                        self.hover_tracks.push((id, old, on, view::Tween::new(135)));
                        SetTimer(self.hwnd, 3, 16, None);
                    }
                    self.invalidate_control(id);
                }
            }
            DRAG_STATE => {
                let dragging = w != 0;
                if self.dragging != dragging {
                    self.dragging = dragging;
                    if dragging {
                        self.go(FILES, 0);
                    }
                    self.animate(false);
                    self.rebuild();
                }
            }
            WM_HSCROLL if l as HWND == self.slider && !self.slider.is_null() => {
                const TBM_GETPOS: u32 = WM_USER;
                let value = SendMessageW(self.slider, TBM_GETPOS, 0, 0).clamp(0, 30) as u8;
                if self.config.gradient != value {
                    let from = self.colors();
                    self.config.gradient = value;
                    self.old_theme = Some(from);
                    self.animate(false);
                    self.rebuild();
                }
                if (w & 0xffff) as i32 != SB_THUMBTRACK {
                    self.saver
                        .submit(self.root.clone(), self.hwnd as usize, self.config.clone());
                }
            }
            WM_DWMCOLORIZATIONCOLORCHANGED => {
                let from = self.base_theme();
                self.system_accent = view::windows_accent();
                if from != self.base_theme() {
                    self.old_theme = Some(from);
                    self.animate(false);
                    self.redraw();
                }
            }
            WM_SETTINGCHANGE | WM_THEMECHANGED => {
                self.system_motion = Self::system_motion();
                if !self.theme_pending {
                    self.theme_pending = true;
                    self.local(|| LocalWork::Theme(settings::system_dark()));
                }
            }
            PREF_FAILED => {
                self.status = "Windows couldn’t save the latest preference.".into();
                self.rebuild();
            }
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
                            let prior = self.base_theme();
                            self.system_dark = dark;
                            frame::apply(self.hwnd, self.is_dark());
                            self.theme_pending = false;
                            if prior != self.base_theme() {
                                self.old_theme = Some(prior);
                                self.animate(false);
                            }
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
                                        self.lan_status = "LAN discovery couldn’t start.".into();
                                        self.status = self.lan_status.clone();
                                    }
                                }
                            }
                        }
                    }
                }
                self.rebuild();
            }
            PROGRESS => {
                self.animate(false);
                self.progress = Some(w as u32);
                if IsWindowVisible(self.hwnd) != 0
                    && IsIconic(self.hwnd) == 0
                    && self.page == SETTINGS
                    && self.category == 6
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
        if self.drop_registered {
            unsafe {
                drop_target::unregister(self.hwnd);
            }
        }
        if self.clipboard_listening {
            unsafe {
                RemoveClipboardFormatListener(self.hwnd);
            }
        }
    }
}
