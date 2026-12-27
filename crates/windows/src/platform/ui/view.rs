use super::*;

#[derive(Clone, Copy)]
struct Theme {
    bg: u32,
    sidebar: u32,
    panel: u32,
    border: u32,
    text: u32,
    muted: u32,
    accent: u32,
    selected: u32,
}
const fn rgb(r: u32, g: u32, b: u32) -> u32 {
    r | (g << 8) | (b << 16)
}
fn theme(dark: bool) -> Theme {
    if dark {
        Theme {
            bg: rgb(15, 21, 33),
            sidebar: rgb(19, 27, 42),
            panel: rgb(23, 33, 50),
            border: rgb(42, 57, 80),
            text: rgb(242, 247, 255),
            muted: rgb(163, 181, 207),
            accent: rgb(126, 175, 255),
            selected: rgb(36, 59, 97),
        }
    } else {
        Theme {
            bg: rgb(244, 247, 252),
            sidebar: rgb(233, 240, 251),
            panel: rgb(255, 255, 255),
            border: rgb(204, 216, 235),
            text: rgb(22, 38, 64),
            muted: rgb(76, 94, 123),
            accent: rgb(29, 91, 207),
            selected: rgb(215, 230, 255),
        }
    }
}

const SIDEBAR: i32 = 176;

struct Label {
    rect: RECT,
    value: String,
    size: usize,
    color: u32,
    nav: bool,
}
struct Panel {
    rect: RECT,
    nav: bool,
}
struct Action {
    rect: RECT,
    id: u16,
    text: String,
    primary: bool,
    active: bool,
    nav: bool,
    handle: HWND,
}

#[derive(Default)]
pub(super) struct Visual {
    fonts: [HFONT; 4],
    labels: Vec<Label>,
    panels: Vec<Panel>,
    actions: Vec<Action>,
    edit: Option<RECT>,
}

impl Drop for Visual {
    fn drop(&mut self) {
        unsafe {
            for action in &self.actions {
                if !action.handle.is_null() {
                    DestroyWindow(action.handle);
                }
            }
            for &font in &self.fonts {
                if !font.is_null() {
                    DeleteObject(font);
                }
            }
        }
    }
}

fn rect(x: i32, y: i32, width: i32, height: i32) -> RECT {
    RECT {
        left: x,
        top: y,
        right: x + width,
        bottom: y + height,
    }
}

struct Layout {
    visual: Visual,
    theme: Theme,
    x: i32,
    w: i32,
    y: i32,
}

impl Layout {
    fn label(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        value: impl Into<String>,
        size: usize,
        color: u32,
        nav: bool,
    ) {
        self.visual.labels.push(Label {
            rect: rect(x, y, w, h),
            value: value.into(),
            size,
            color,
            nav,
        });
    }

    fn line(&mut self, value: impl Into<String>, size: usize, color: u32, height: i32) {
        self.label(self.x, self.y, self.w, height, value, size, color, false);
        self.y += height;
    }

    fn heading(&mut self, section: &str, title: &str, subtitle: &str) {
        self.line(section, 0, self.theme.accent, 24);
        self.line(title, 3, self.theme.text, 45);
        self.line(subtitle, 1, self.theme.muted, 35);
    }

    fn panel(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.visual.panels.push(Panel {
            rect: rect(x, y, w, h),
            nav: false,
        });
    }

    fn button(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        id: u16,
        text: impl Into<String>,
        primary: bool,
        active: bool,
        nav: bool,
    ) {
        self.visual.actions.push(Action {
            rect: rect(x, y, width, 36),
            id,
            text: text.into(),
            primary,
            active,
            nav,
            handle: ptr::null_mut(),
        });
    }

    fn tabs(&mut self, names: &[&str], columns: i32, base: u16, selected: usize) {
        let width = (self.w - 8 * (columns - 1)) / columns;
        for (i, name) in names.iter().enumerate() {
            self.button(
                self.x + (width + 8) * (i as i32 % columns),
                self.y + 43 * (i as i32 / columns),
                width,
                base + i as u16,
                *name,
                false,
                selected == i,
                false,
            );
        }
        self.y += 43 * ((names.len() as i32 + columns - 1) / columns) + 14;
    }

    fn setting(&mut self, title: &str, detail: &str, id: u16, action: &str, enabled: bool) {
        let x = self.x;
        let y = self.y;
        let w = self.w;
        self.panel(x, y, w, 77);
        self.label(
            x + 16,
            y + 12,
            w - 175,
            25,
            title,
            2,
            self.theme.text,
            false,
        );
        self.label(
            x + 16,
            y + 37,
            w - 175,
            34,
            detail,
            0,
            self.theme.muted,
            false,
        );
        self.button(x + w - 142, y + 20, 126, id, action, false, enabled, false);
        self.y += 86;
    }

    fn toggle(&mut self, title: &str, detail: &str, id: u16, active: bool) {
        self.setting(title, detail, id, if active { "On" } else { "Off" }, active);
    }

    fn metric(&mut self, x: i32, width: i32, title: &str, value: &str, detail: &str) {
        self.panel(x, self.y, width, 102);
        self.label(
            x + 13,
            self.y + 11,
            width - 24,
            23,
            title,
            0,
            self.theme.muted,
            false,
        );
        self.label(
            x + 13,
            self.y + 34,
            width - 24,
            32,
            value,
            2,
            self.theme.text,
            false,
        );
        self.label(
            x + 13,
            self.y + 69,
            width - 24,
            31,
            detail,
            0,
            self.theme.muted,
            false,
        );
    }
}

// Deliberately disconnected fixture. No production status is populated by this data.
mod preview {
    pub const PHONE: &str = "Studio phone";
    pub const MODEL: &str = "Example Android · LAN · Wi-Fi";
    pub const BATTERY: &str = "80%";
    pub const STORAGE: &str = "42 GB";
    pub const SYNC: &str = "Example · 09:42";
    pub const APPS: [(&str, &str, &str, &str); 3] = [
        ("M", "Messages", "New conversation", "com.example.messages"),
        ("C", "Calendar", "Design review", "com.example.calendar"),
        ("N", "Notes", "Shared note", "com.example.notes"),
    ];
}

impl App {
    fn make_layout(&self, width: i32, height: i32) -> Layout {
        let theme = theme(self.config.dark);
        let mut lay = Layout {
            visual: Visual::default(),
            theme,
            x: SIDEBAR + 24,
            w: (width - SIDEBAR - 48).max(415),
            y: 26,
        };
        lay.label(57, 25, 113, 32, "MobSync", 2, theme.text, true);
        lay.label(
            19,
            62,
            150,
            43,
            "Two devices. One connection.",
            0,
            theme.muted,
            true,
        );
        for (i, label) in ["Overview", "Files", "Notifications", "Settings"]
            .iter()
            .enumerate()
        {
            let id = OVERVIEW + i as u16;
            lay.button(
                13,
                116 + i as i32 * 47,
                150,
                id,
                *label,
                false,
                id == self.page,
                true,
            );
        }
        lay.label(
            18,
            height - 76,
            150,
            23,
            "●  Disconnected",
            0,
            theme.muted,
            true,
        );
        lay.label(
            18,
            height - 46,
            150,
            23,
            format!("Windows · v{}", updater::CURRENT),
            0,
            theme.muted,
            true,
        );
        match self.page {
            OVERVIEW => self.overview(&mut lay),
            FILES => self.files(&mut lay),
            NOTIFICATIONS => self.notifications(&mut lay),
            _ => self.settings_view(&mut lay),
        }
        if !self.status.is_empty() {
            lay.y += 8;
            lay.line(&self.status, 1, theme.accent, 45);
        }
        lay.y += 18;
        lay
    }

    fn overview(&self, lay: &mut Layout) {
        let t = lay.theme;
        lay.heading(
            "DEVICE OVERVIEW",
            "Overview",
            "Your phone and PC at a glance.",
        );
        let x = lay.x;
        let y = lay.y;
        let w = lay.w;
        lay.panel(x, y, w, 101);
        lay.label(
            x + 16,
            y + 12,
            w - 36,
            20,
            if self.config.mock {
                "DEMO DEVICE  ·  NO REAL CONNECTION"
            } else {
                "DISCONNECTED"
            },
            0,
            t.accent,
            false,
        );
        lay.label(
            x + 16,
            y + 34,
            w - 36,
            30,
            if self.config.mock {
                preview::PHONE
            } else {
                "No phone connected"
            },
            2,
            t.text,
            false,
        );
        lay.label(
            x + 16,
            y + 66,
            w - 36,
            27,
            if self.config.mock {
                preview::MODEL
            } else {
                "Secure Android pairing arrives in v0.2.0."
            },
            1,
            t.muted,
            false,
        );
        lay.y += 114;
        let metric_width = (w - 20) / 3;
        let mock = self.config.mock;
        lay.metric(
            x,
            metric_width,
            "Battery",
            if mock { preview::BATTERY } else { "—" },
            if mock {
                "Charging · demo"
            } else {
                "Awaiting phone"
            },
        );
        lay.metric(
            x + metric_width + 10,
            metric_width,
            "Available storage",
            if mock { preview::STORAGE } else { "—" },
            if mock {
                "Demo capacity"
            } else {
                "Awaiting phone"
            },
        );
        lay.metric(
            x + 2 * (metric_width + 10),
            metric_width,
            "Last sync",
            if mock { preview::SYNC } else { "—" },
            if mock {
                "Stale demo value"
            } else {
                "No sync recorded"
            },
        );
        lay.y += 120;
        lay.button(x, lay.y, 130, SEND, "Quick send", true, false, false);
        lay.button(
            x + 140,
            lay.y,
            169,
            PAUSE,
            if self.config.clipboard_paused {
                "Resume clipboard"
            } else {
                "Pause clipboard"
            },
            false,
            false,
            false,
        );
        lay.y += 50;
        lay.line("Active notifications", 2, t.text, 29);
        let apps = self.visible_apps();
        if apps.is_empty() {
            lay.line("No active notifications.", 1, t.muted, 32);
        } else {
            let width = (w - 16) / 3;
            for (i, (glyph, app, _, _)) in apps.iter().enumerate() {
                let x = x + i as i32 * (width + 8);
                lay.panel(x, lay.y, width, 38);
                lay.label(
                    x + 8,
                    lay.y + 10,
                    width - 16,
                    24,
                    format!("{glyph}   {app} · 1"),
                    0,
                    t.text,
                    false,
                );
            }
            lay.y += 50;
        }
        lay.line("Recent transfers", 2, t.text, 29);
        lay.line(
            if mock {
                "Demo · Studio brief.pdf · Sent"
            } else {
                "No completed transfers."
            },
            1,
            t.muted,
            30,
        );
    }

    fn files(&self, lay: &mut Layout) {
        let t = lay.theme;
        lay.heading(
            "FILE TRANSFERS",
            "Files",
            "Stage files and folders locally for review.",
        );
        lay.panel(lay.x, lay.y, lay.w, 134);
        lay.label(
            lay.x + 17,
            lay.y + 14,
            lay.w - 34,
            30,
            "Drop files or folders here",
            2,
            t.text,
            false,
        );
        lay.label(
            lay.x + 17,
            lay.y + 45,
            lay.w - 34,
            35,
            "Live transfers become available after secure pairing and transfer support.",
            1,
            t.muted,
            false,
        );
        lay.button(
            lay.x + 17,
            lay.y + 84,
            119,
            SEND,
            "Select files",
            true,
            false,
            false,
        );
        lay.button(
            lay.x + 145,
            lay.y + 84,
            132,
            SEND_FOLDER,
            "Select folder",
            false,
            false,
            false,
        );
        lay.y += 148;
        lay.line(
            format!("Outgoing queue  ·  {}", self.staged.len()),
            2,
            t.text,
            31,
        );
        if self.staged.is_empty() {
            lay.line("No items staged.", 1, t.muted, 30);
        }
        for path in &self.staged {
            let name = path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy();
            lay.line(format!("{name}  ·  Staged locally"), 1, t.muted, 28);
        }
        if !self.staged.is_empty() {
            lay.button(
                lay.x,
                lay.y,
                132,
                REMOVE_FIRST,
                "Remove first",
                false,
                false,
                false,
            );
            lay.button(
                lay.x + 142,
                lay.y,
                120,
                CLEAR,
                "Clear queue",
                false,
                false,
                false,
            );
            lay.y += 49;
        }
        if self.config.mock {
            let (detail, cancel) = match self.demo_transfer {
                DemoTransfer::Sending => ("42% · 3.8 MB/s · About 12 seconds", true),
                DemoTransfer::Canceled => ("Canceled · 42% saved", false),
                DemoTransfer::Resumed => ("68% · 4.1 MB/s · About 6 seconds", true),
            };
            lay.line("Demo outgoing · Studio photos.zip", 2, t.accent, 29);
            lay.line(detail, 1, t.muted, 32);
            if cancel {
                lay.button(
                    lay.x,
                    lay.y,
                    122,
                    DEMO_CANCEL,
                    "Cancel demo",
                    false,
                    false,
                    false,
                );
            } else {
                lay.button(
                    lay.x,
                    lay.y,
                    122,
                    DEMO_RETRY,
                    "Retry demo",
                    false,
                    false,
                    false,
                );
                lay.button(
                    lay.x + 132,
                    lay.y,
                    132,
                    DEMO_RESUME,
                    "Resume demo",
                    false,
                    false,
                    false,
                );
            }
            lay.y += 48;
        }
        lay.line("Incoming queue", 2, t.text, 29);
        lay.line(
            if self.config.mock {
                "Demo · Reference.png · Waiting for approval"
            } else {
                "No incoming transfers."
            },
            1,
            t.muted,
            31,
        );
        lay.line("Transfer history", 2, t.text, 29);
        lay.line(
            if self.config.mock {
                "Demo · Studio brief.pdf · 2.4 MB · Sent"
            } else {
                "No completed transfers."
            },
            1,
            t.muted,
            32,
        );
        lay.setting(
            "Download location",
            &self.config.downloads.to_string_lossy(),
            DOWNLOADS,
            "Browse…",
            false,
        );
    }

    fn visible_apps(&self) -> Vec<(&'static str, &'static str, &'static str, &'static str)> {
        if !self.config.mock
            || self.dismissed
            || self.config.notification_mode == NotificationMode::Disabled
        {
            return Vec::new();
        }
        preview::APPS
            .into_iter()
            .filter(|(_, _, _, id)| !self.config.excluded_apps.iter().any(|app| app == id))
            .collect()
    }

    fn notification_options(&self, lay: &mut Layout) {
        let t = lay.theme;
        let mode = match self.config.notification_mode {
            NotificationMode::Disabled => 0,
            NotificationMode::IconsOnly => 1,
            NotificationMode::AppAndTitle => 2,
            NotificationMode::Full => 3,
        };
        lay.tabs(
            &["Disabled", "Icons only", "App & title", "Full mirroring"],
            2,
            MODE,
            mode,
        );
        lay.line(
            [
                "Notification delivery is disabled.",
                "Only app identifiers and counts are allowed.",
                "Android must remove message bodies before sending.",
                "Full content and Windows pop-ups require Android support.",
            ][mode],
            1,
            t.muted,
            40,
        );
        lay.line("Exclude apps by Android package ID", 2, t.text, 29);
        lay.line(
            "Separate app IDs with commas. Use this for sensitive apps.",
            0,
            t.muted,
            24,
        );
        lay.visual.edit = Some(rect(lay.x, lay.y + 4, lay.w - 135, 31));
        lay.button(
            lay.x + lay.w - 124,
            lay.y,
            124,
            EXCLUSIONS,
            "Save exclusions",
            false,
            false,
            false,
        );
        lay.y += 52;
    }

    fn notifications(&self, lay: &mut Layout) {
        let t = lay.theme;
        lay.heading(
            "NOTIFICATION PRIVACY",
            "Notifications",
            "Choose how much information Android may share.",
        );
        self.notification_options(lay);
        let apps = self.visible_apps();
        if apps.is_empty() {
            lay.line("No active notifications.", 1, t.muted, 32);
            return;
        }
        lay.line("Demo notifications", 2, t.accent, 30);
        for (glyph, app, title, _) in apps {
            lay.panel(lay.x, lay.y, lay.w, 61);
            let name = if self.config.notification_mode == NotificationMode::IconsOnly {
                format!("{glyph}  ·  1")
            } else {
                format!("{glyph}    {app}  ·  {title}")
            };
            lay.label(
                lay.x + 15,
                lay.y + 9,
                lay.w - 30,
                25,
                name,
                2,
                t.text,
                false,
            );
            if self.config.notification_mode == NotificationMode::Full {
                lay.label(
                    lay.x + 15,
                    lay.y + 35,
                    lay.w - 30,
                    22,
                    "Example message body",
                    0,
                    t.muted,
                    false,
                );
            }
            lay.y += 69;
        }
        lay.button(
            lay.x,
            lay.y,
            161,
            DISMISS,
            "Dismiss demo items",
            false,
            false,
            false,
        );
        lay.y += 46;
    }

    fn settings_view(&self, lay: &mut Layout) {
        let t = lay.theme;
        lay.heading("PREFERENCES", "Settings", "Manage MobSync on this PC.");
        lay.tabs(&CATEGORIES, 3, CATEGORY, self.category);
        lay.line(CATEGORIES[self.category], 2, t.text, 31);
        match self.category {
            0 => lay.toggle(
                "Demo device",
                "Preview sample data. The connection stays disconnected.",
                MOCK,
                self.config.mock,
            ),
            1 => lay.setting(
                "Color theme",
                "Choose the appearance for this window.",
                DARK,
                if self.config.dark { "Dark" } else { "Light" },
                self.config.dark,
            ),
            2 => {
                let identity = self
                    .identity
                    .as_ref()
                    .map(|value| format!("Public identity: {value}"))
                    .unwrap_or_else(|| "Local identity unavailable.".into());
                lay.line(identity, 1, t.muted, 53);
                lay.line("Private key material is protected by Windows DPAPI. Pairing and device replacement arrive in v0.2.0.", 1, t.muted, 54);
            }
            3 => {
                lay.toggle(
                    "LAN discovery",
                    "Browse for MobSync mDNS services on this network.",
                    DISCOVER,
                    self.config.discover_lan,
                );
                lay.toggle(
                    "Remote connectivity",
                    "Save a preference for the future P2P transport.",
                    REMOTE,
                    self.config.remote_allowed,
                );
                lay.line("Route priority: LAN → Internet P2P → Relay", 1, t.muted, 34);
            }
            4 => {
                lay.toggle(
                    "Clipboard monitoring",
                    "Observe Windows clipboard change events locally.",
                    PAUSE,
                    !self.config.clipboard_paused,
                );
                lay.toggle(
                    "Sensitive content filter",
                    "Honor Windows clipboard privacy markers.",
                    SENSITIVE,
                    self.config.sensitive_filter,
                );
                lay.line(
                    if self.clipboard_seen {
                        "A local text change was detected during this session."
                    } else {
                        "No local text changes detected during this session."
                    },
                    1,
                    t.muted,
                    39,
                );
            }
            5 => self.notification_options(lay),
            6 => lay.setting(
                "Download location",
                &self.config.downloads.to_string_lossy(),
                DOWNLOADS,
                "Browse…",
                false,
            ),
            7 => {
                lay.toggle(
                    "Start with Windows",
                    "Launch MobSync in the tray when you sign in.",
                    STARTUP,
                    settings::startup_enabled(),
                );
                lay.toggle(
                    "Close to tray",
                    "Use the tray to keep MobSync available after closing the window.",
                    CLOSE_TRAY,
                    self.config.close_to_tray,
                );
                lay.toggle(
                    "Minimize to tray",
                    "Hide MobSync from the taskbar when minimized.",
                    MINIMIZE_TRAY,
                    self.config.minimize_to_tray,
                );
            }
            8 => {
                lay.line(
                    format!(
                        "Desktop version {}  ·  Protocol v{}",
                        updater::CURRENT,
                        mobsync_protocol::VERSION
                    ),
                    1,
                    t.muted,
                    30,
                );
                let hints = self
                    .discovery
                    .as_ref()
                    .map(|discover| {
                        format!(
                            "{} untrusted discovery event(s) since last review.",
                            discover.drain_hints()
                        )
                    })
                    .unwrap_or_else(|| "LAN discovery inactive.".into());
                lay.line(hints, 1, t.muted, 35);
                lay.line(
                    if self.clipboard_listening {
                        "Windows clipboard listener active."
                    } else {
                        "Windows clipboard listener inactive."
                    },
                    1,
                    t.muted,
                    35,
                );
                lay.line("No phone authenticated.", 1, t.muted, 35);
            }
            _ => self.updates(lay),
        }
    }

    fn updates(&self, lay: &mut Layout) {
        let t = lay.theme;
        lay.line(
            format!(
                "Installed  {}     Latest  {}",
                updater::CURRENT,
                self.latest.as_deref().unwrap_or("—")
            ),
            1,
            t.text,
            29,
        );
        lay.line(&self.update_status, 1, t.muted, 44);
        if let Some(progress) = self.progress {
            lay.line(format!("Download progress  {progress}%"), 1, t.accent, 28);
        }
        if !self.busy {
            lay.button(
                lay.x,
                lay.y,
                144,
                CHECK,
                "Check for updates",
                true,
                false,
                false,
            );
            lay.y += 50;
        }
        if let Some(offer) = &self.offer {
            lay.line(format!("Release notes · {}", offer.version), 2, t.text, 30);
            let total = offer
                .notes
                .lines()
                .map(|line| 1 + line.chars().count() / (lay.w as usize / 11).max(1))
                .sum::<usize>();
            lay.line(&offer.notes, 1, t.muted, (23 * total as i32 + 14).max(42));
            if !self.busy {
                lay.button(
                    lay.x,
                    lay.y,
                    123,
                    INSTALL,
                    "Install update",
                    true,
                    false,
                    false,
                );
                lay.button(
                    lay.x + 131,
                    lay.y,
                    110,
                    POSTPONE,
                    "Postpone",
                    false,
                    false,
                    false,
                );
                lay.button(
                    lay.x + 249,
                    lay.y,
                    129,
                    SKIP,
                    "Skip this release",
                    false,
                    false,
                    false,
                );
                lay.y += 48;
            }
        }
    }

    fn px(&self, value: i32) -> i32 {
        value * self.dpi / 96
    }

    fn pixels(&self, logical: RECT, nav: bool) -> RECT {
        let scroll = if nav { 0 } else { self.scroll };
        RECT {
            left: self.px(logical.left),
            top: self.px(logical.top - scroll),
            right: self.px(logical.right),
            bottom: self.px(logical.bottom - scroll),
        }
    }

    pub(super) unsafe fn rebuild(&mut self) {
        let mut client = RECT::default();
        GetClientRect(self.hwnd, &mut client);
        if client.right == 0 || client.bottom == 0 || IsIconic(self.hwnd) != 0 {
            return;
        }
        let width = client.right * 96 / self.dpi;
        self.height = client.bottom * 96 / self.dpi;
        let mut layout = self.make_layout(width, self.height);
        self.extent = layout.y;
        self.scroll = self.scroll.clamp(0, (self.extent - self.height).max(0));
        let mut scroll: SCROLLINFO = std::mem::zeroed();
        scroll.cbSize = std::mem::size_of::<SCROLLINFO>() as u32;
        scroll.fMask = SIF_RANGE | SIF_PAGE | SIF_POS;
        scroll.nMax = self.extent - 1;
        scroll.nPage = self.height as u32;
        scroll.nPos = self.scroll;
        SetScrollInfo(self.hwnd, SB_VERT, &scroll, 1);
        let saved_focus = GetFocus();
        let focus_id = self
            .visual
            .actions
            .iter()
            .find(|action| action.handle == saved_focus)
            .map(|a| a.id);
        let instance = GetModuleHandleW(ptr::null());
        if !self.edit.is_null() {
            DestroyWindow(self.edit);
            self.edit = ptr::null_mut();
        }
        self.visual = Visual::default();
        for (index, (size, weight)) in [(13, 400), (15, 400), (20, 600), (34, 600)]
            .into_iter()
            .enumerate()
        {
            layout.visual.fonts[index] = CreateFontW(
                -self.px(size),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32,
                (DEFAULT_PITCH | FF_DONTCARE) as u32,
                wide("Segoe UI").as_ptr(),
            );
        }
        for action in &mut layout.visual.actions {
            let area = self.pixels(action.rect, action.nav);
            if area.bottom <= 0 || area.top >= client.bottom {
                continue;
            }
            action.handle = CreateWindowExW(
                0,
                wide("BUTTON").as_ptr(),
                wide(&action.text).as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
                area.left,
                area.top,
                area.right - area.left,
                area.bottom - area.top,
                self.hwnd,
                action.id as usize as HMENU,
                instance,
                ptr::null(),
            );
            if focus_id == Some(action.id) {
                SetFocus(action.handle);
            }
        }
        if let Some(edit) = layout.visual.edit {
            let area = self.pixels(edit, false);
            if area.bottom > 0 && area.top < client.bottom {
                self.edit = CreateWindowExW(
                    WS_EX_CLIENTEDGE,
                    wide("EDIT").as_ptr(),
                    wide(self.config.excluded_apps.join(", ")).as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32,
                    area.left,
                    area.top,
                    area.right - area.left,
                    area.bottom - area.top,
                    self.hwnd,
                    900_usize as HMENU,
                    instance,
                    ptr::null(),
                );
                SendMessageW(self.edit, WM_SETFONT, layout.visual.fonts[1] as usize, 0);
                SendMessageW(self.edit, 0x00C5, 4096, 0); // EM_SETLIMITTEXT
            }
        }
        self.visual = layout.visual;
        InvalidateRect(self.hwnd, ptr::null(), 0);
    }

    pub(super) unsafe fn paint(&self) {
        let mut paint: PAINTSTRUCT = std::mem::zeroed();
        let screen = BeginPaint(self.hwnd, &mut paint);
        let mut client = RECT::default();
        GetClientRect(self.hwnd, &mut client);
        if client.right <= 0 || client.bottom <= 0 {
            EndPaint(self.hwnd, &paint);
            return;
        }
        let buffer = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, client.right, client.bottom);
        let use_buffer = !buffer.is_null() && !bitmap.is_null();
        let dc = if use_buffer { buffer } else { screen };
        let previous = if use_buffer {
            SelectObject(dc, bitmap)
        } else {
            ptr::null_mut()
        };
        let t = theme(self.config.dark);
        fill(dc, client, t.bg);
        fill(dc, rect(0, 0, self.px(SIDEBAR), client.bottom), t.sidebar);
        for panel in &self.visual.panels {
            let area = self.pixels(panel.rect, panel.nav);
            if area.bottom >= 0 && area.top < client.bottom {
                round(dc, area, t.panel, t.border, self.px(14));
            }
        }
        let icon = self.px(30);
        DrawIconEx(
            dc,
            self.px(18),
            self.px(24),
            self.tray.icon,
            icon,
            icon,
            0,
            ptr::null_mut(),
            DI_NORMAL,
        );
        let accent = if self.transition == 0 {
            43
        } else {
            (self.transition as i32 * 7).min(43)
        };
        fill(
            dc,
            rect(
                self.px(SIDEBAR + 24),
                self.px(19 - self.scroll),
                self.px(accent),
                self.px(2),
            ),
            t.accent,
        );
        for label in &self.visual.labels {
            let area = self.pixels(label.rect, label.nav);
            if area.bottom >= 0 && area.top < client.bottom {
                draw_text(
                    dc,
                    area,
                    &label.value,
                    self.visual.fonts[label.size],
                    label.color,
                    DT_LEFT | DT_WORDBREAK | DT_EDITCONTROL,
                );
            }
        }
        if use_buffer {
            BitBlt(screen, 0, 0, client.right, client.bottom, dc, 0, 0, SRCCOPY);
            SelectObject(dc, previous);
        }
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        if !buffer.is_null() {
            DeleteDC(buffer);
        }
        EndPaint(self.hwnd, &paint);
    }

    pub(super) unsafe fn draw_button(&self, draw: &DRAWITEMSTRUCT) -> bool {
        let Some(action) = self
            .visual
            .actions
            .iter()
            .find(|action| action.handle == draw.hwndItem)
        else {
            return false;
        };
        let t = theme(self.config.dark);
        let dc = draw.hDC;
        let pressed = draw.itemState & ODS_SELECTED != 0;
        let selected = action.active || pressed;
        let background = if action.primary && !pressed {
            rgb(35, 94, 222)
        } else if selected {
            t.selected
        } else if action.nav {
            t.sidebar
        } else {
            t.panel
        };
        let color = if action.primary && !pressed {
            rgb(255, 255, 255)
        } else if selected {
            t.accent
        } else {
            t.text
        };
        let outline = if draw.itemState & ODS_FOCUS != 0 || selected {
            t.accent
        } else if action.nav {
            t.sidebar
        } else {
            t.border
        };
        fill(dc, draw.rcItem, if action.nav { t.sidebar } else { t.bg });
        round(dc, draw.rcItem, background, outline, self.px(11));
        let mut area = draw.rcItem;
        if action.nav {
            area.left += self.px(15);
        }
        draw_text(
            dc,
            area,
            &action.text,
            self.visual.fonts[1],
            color,
            DT_SINGLELINE
                | DT_VCENTER
                | DT_END_ELLIPSIS
                | if action.nav { DT_LEFT } else { DT_CENTER },
        );
        true
    }
}

unsafe fn fill(dc: HDC, rect: RECT, color: u32) {
    let brush = CreateSolidBrush(color);
    FillRect(dc, &rect, brush);
    DeleteObject(brush);
}

unsafe fn round(dc: HDC, rect: RECT, fill_color: u32, border: u32, radius: i32) {
    let brush = CreateSolidBrush(fill_color);
    let pen = CreatePen(PS_SOLID, 1, border);
    let old_brush = SelectObject(dc, brush);
    let old_pen = SelectObject(dc, pen);
    RoundRect(
        dc,
        rect.left,
        rect.top,
        rect.right,
        rect.bottom,
        radius,
        radius,
    );
    SelectObject(dc, old_brush);
    SelectObject(dc, old_pen);
    DeleteObject(brush);
    DeleteObject(pen);
}

unsafe fn draw_text(dc: HDC, mut rect: RECT, text: &str, font: HFONT, color: u32, flags: u32) {
    let old = SelectObject(dc, font);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, color);
    let mut text = wide(text);
    DrawTextW(dc, text.as_mut_ptr(), -1, &mut rect, flags | DT_NOPREFIX);
    if !old.is_null() {
        SelectObject(dc, old);
    }
}
