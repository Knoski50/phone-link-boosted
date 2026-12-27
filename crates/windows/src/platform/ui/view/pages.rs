use super::*;

impl App {
    pub(super) fn layout(&self, width: i32, height: i32) -> Layout {
        let narrow = width < 820;
        let aside = if narrow { 64 } else { 168 };
        let category = if self.page == SETTINGS {
            if narrow {
                146
            } else {
                172
            }
        } else {
            0
        };
        let body = aside + category;
        let w = (width - body - 48).clamp(280, 1000);
        let mut visual = Visual::default();
        visual.aside = aside;
        visual.body = body;
        let mut l = Layout {
            v: visual,
            width,
            x: body + 24 + (width - body - 48 - w).max(0) / 2,
            y: TITLE + 24,
            w,
        };
        l.text(rect(49, 14, 115, 25), "MobSync", 2, Ink::Text, true);
        for (i, (id, title, icon)) in [
            (CAP_MIN, "Minimize", "−"),
            (CAP_MAX, "Maximize or restore", "□"),
            (CAP_CLOSE, "Close", "×"),
        ]
        .into_iter()
        .enumerate()
        {
            l.button(
                rect(width - 135 + i as i32 * 45, 0, 45, TITLE),
                id,
                title,
                icon,
                Style::Caption,
                true,
                false,
            );
        }
        for (i, (id, title, icon)) in [
            (OVERVIEW, "Overview", "⌂"),
            (FILES, "Files", "▱"),
            (NOTIFICATIONS, "Notifications", "♧"),
            (SETTINGS, "Settings", "⚙"),
        ]
        .into_iter()
        .enumerate()
        {
            let y = if id == SETTINGS {
                height - 96
            } else {
                TITLE + 22 + i as i32 * 43
            };
            l.button(
                rect(9, y, aside - 18, 38),
                id,
                title,
                icon,
                Style::Nav,
                true,
                id == self.page,
            );
        }
        l.text(
            rect(if narrow { 23 } else { 20 }, height - 38, aside - 20, 23),
            if narrow { "○" } else { "○   Disconnected" },
            0,
            Ink::Muted,
            true,
        );
        if self.page == SETTINGS {
            l.text(
                rect(aside + 15, TITLE + 22, category - 28, 31),
                "Settings",
                2,
                Ink::Text,
                true,
            );
            for (i, title) in CATEGORIES.into_iter().enumerate() {
                l.button(
                    rect(aside + 8, TITLE + 58 + i as i32 * 40, category - 16, 35),
                    CATEGORY + i as u16,
                    title,
                    "",
                    Style::Category,
                    true,
                    i == self.category,
                );
            }
        }
        match self.page {
            OVERVIEW => self.overview(&mut l),
            FILES => self.files(&mut l),
            NOTIFICATIONS => self.notifications(&mut l),
            _ => self.preferences(&mut l),
        }
        if !self.status.is_empty() {
            l.y += 14;
            l.line(&self.status, 1, Ink::Accent, 44);
        }
        l.y += 18;
        l
    }

    fn overview(&self, l: &mut Layout) {
        let (x, w) = (l.x, l.w);
        let mock = self.config.mock;
        l.line("Overview", 3, Ink::Text, 47);
        let y = l.y;
        let graphic = (w / 3).clamp(118, 197);
        let left = x + graphic + 27;
        let room = w - graphic - 43;
        l.surface(rect(x, y, w, 202));
        l.v.items
            .push(Item::Phone(rect(x + 15, y + 17, graphic, 168), mock));
        l.text(
            rect(left, y + 20, room, 23),
            if mock {
                "DEMO DEVICE  ·  DISCONNECTED"
            } else {
                "DISCONNECTED"
            },
            0,
            Ink::Accent,
            false,
        );
        l.text(
            rect(left, y + 47, room, 42),
            if mock {
                "Studio phone"
            } else {
                "No phone connected"
            },
            3,
            Ink::Text,
            false,
        );
        l.text(
            rect(left, y + 92, room, 43),
            if mock {
                "Example Android  ·  LAN  ·  Wi-Fi"
            } else {
                "Connect an Android phone when pairing becomes available."
            },
            1,
            Ink::Muted,
            false,
        );
        if mock {
            l.text(
                rect(left, y + 123, room, 23),
                "80% · Charging",
                1,
                Ink::Text,
                false,
            );
            l.meter(rect(left, y + 151, room, 8), 1, 0.8);
            l.text(
                rect(left, y + 169, room, 26),
                "42 GB free  ·  Last sync 09:42 (demo)",
                0,
                Ink::Muted,
                false,
            );
        } else {
            l.action(left, y + 146, 118, CATEGORY + 2, "My device", false);
        }
        l.y += 217;
        let half = (w - 10) / 2;
        l.button(
            rect(x, l.y, half, 62),
            SEND,
            "Send files",
            "⇧",
            Style::Tile(true),
            false,
            false,
        );
        l.button(
            rect(x + half + 10, l.y, w - half - 10, 62),
            PAUSE,
            if self.config.clipboard_paused {
                "Resume clipboard"
            } else {
                "Pause clipboard"
            },
            "▤",
            Style::Tile(false),
            false,
            false,
        );
        l.y += 71;
        l.section("Active notifications");
        let apps = self.visible_apps();
        if apps.is_empty() {
            l.line("No active notifications", 1, Ink::Muted, 34);
        }
        for (i, (_, glyph, name, _, _)) in apps.iter().enumerate() {
            let tile = (w - 16) / 3;
            l.v.items.push(Item::Badge(
                rect(x + i as i32 * (tile + 8), l.y, tile, 34),
                if self.config.notification_mode == NotificationMode::IconsOnly {
                    format!("{glyph}   1")
                } else {
                    format!("{glyph}   {name}  1")
                },
            ));
        }
        if !apps.is_empty() {
            l.y += 41;
        }
        l.section("Recent transfers");
        l.line(
            if mock {
                "▤   Studio brief.pdf   ·   Sent   ·   Demo"
            } else {
                "No transfers yet"
            },
            1,
            Ink::Muted,
            30,
        );
    }

    fn files(&self, l: &mut Layout) {
        let (x, w, y) = (l.x, l.w, l.y);
        l.line("Files", 3, Ink::Text, 47);
        let y = y + 47;
        l.v.items.push(Item::DropZone(rect(x, y, w, 119)));
        l.v.items
            .push(Item::Badge(rect(x + 18, y + 18, 43, 42), "⇧".into()));
        l.text(
            rect(x + 75, y + 17, w - 90, 28),
            if self.dragging {
                "Drop to add to the queue"
            } else {
                "Drop files or folders here"
            },
            2,
            Ink::Text,
            false,
        );
        l.text(
            rect(x + 75, y + 49, w - 90, 22),
            "Items are staged on this PC until transfer support is available.",
            0,
            Ink::Muted,
            false,
        );
        l.action(x + 75, y + 77, 113, SEND, "Choose files", true);
        l.action(x + 196, y + 77, 123, SEND_FOLDER, "Choose folder", false);
        l.y += 141;
        l.line("Transfers", 2, Ink::Text, 34);
        if self.staged.is_empty() && !self.config.mock {
            l.line("Your transfer queue is empty.", 1, Ink::Muted, 41);
        }
        for path in &self.staged {
            let name = path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy();
            let glyph = match path
                .extension()
                .and_then(|ext| ext.to_str())
                .map(str::to_ascii_lowercase)
                .as_deref()
            {
                Some("png" | "jpg" | "jpeg" | "webp") => "▧",
                Some("zip" | "7z" | "rar") => "▣",
                _ => "▤",
            };
            l.line(
                format!("{glyph}   ↑   {name}   ·   Staged"),
                1,
                Ink::Text,
                29,
            );
        }
        if !self.staged.is_empty() {
            l.action(x, l.y, 120, REMOVE_FIRST, "Remove first", false);
            l.action(x + 128, l.y, 105, CLEAR, "Clear queue", false);
            l.y += 48;
        }
        if self.config.mock {
            let (percent, detail) = match self.demo_transfer {
                DemoTransfer::Sending => (42, "3.8 MB/s · About 12 seconds"),
                DemoTransfer::Canceled => (42, "Canceled · Progress saved"),
                DemoTransfer::Resumed => (68, "4.1 MB/s · About 6 seconds"),
            };
            l.surface(rect(x, l.y, w, 116));
            l.text(
                rect(x + 14, l.y + 10, w - 28, 26),
                "▣   ↑   Studio photos.zip  ·  Demo",
                1,
                Ink::Text,
                false,
            );
            l.text(
                rect(x + 14, l.y + 35, w - 28, 22),
                format!("{percent}% · {detail}"),
                0,
                Ink::Muted,
                false,
            );
            l.meter(rect(x + 14, l.y + 57, w - 28, 6), 2, percent as f32 / 100.0);
            if matches!(self.demo_transfer, DemoTransfer::Canceled) {
                l.action(x + 14, l.y + 72, 94, DEMO_RETRY, "Retry", false);
                l.action(x + 116, l.y + 72, 94, DEMO_RESUME, "Resume", false);
            } else {
                l.action(x + 14, l.y + 72, 94, DEMO_CANCEL, "Cancel", false);
            }
            l.y += 124;
            l.line(
                "▧   ↓   Reference.png   ·   Awaiting approval   ·   Demo",
                1,
                Ink::Muted,
                32,
            );
        }
        l.action(
            x,
            l.y,
            135,
            HISTORY,
            if self.history {
                "Hide history"
            } else {
                "Transfer history"
            },
            false,
        );
        l.y += 43;
        if self.history {
            l.line(
                if self.config.mock {
                    "▤   Studio brief.pdf   ·   2.4 MB   ·   Sent   ·   Demo"
                } else {
                    "No completed transfers"
                },
                1,
                Ink::Muted,
                32,
            );
        }
    }

    fn visible_apps(
        &self,
    ) -> Vec<(
        usize,
        &'static str,
        &'static str,
        &'static str,
        &'static str,
    )> {
        if !self.config.mock || self.config.notification_mode == NotificationMode::Disabled {
            return Vec::new();
        }
        APPS.into_iter()
            .enumerate()
            .filter(|(i, (_, _, _, pkg))| {
                !self.dismissed[*i] && !self.config.excluded_apps.iter().any(|id| id == pkg)
            })
            .map(|(i, (glyph, name, title, pkg))| (i, glyph, name, title, pkg))
            .collect()
    }

    fn notifications(&self, l: &mut Layout) {
        l.line("Notifications", 3, Ink::Text, 47);
        let mut apps = self.visible_apps();
        let count = apps.len();
        if let Some((index, _)) = &self.dismiss_animation {
            let (glyph, name, title, pkg) = APPS[*index];
            let position = apps.partition_point(|entry| entry.0 < *index);
            apps.insert(position, (*index, glyph, name, title, pkg));
        }
        l.line(
            format!(
                "{} active{}",
                count,
                if self.config.mock { "  ·  Demo" } else { "" }
            ),
            1,
            Ink::Muted,
            34,
        );
        if apps.is_empty() {
            l.surface(rect(l.x, l.y, l.w, 118));
            l.v.items
                .push(Item::Badge(rect(l.x + 17, l.y + 18, 44, 44), "♧".into()));
            l.text(
                rect(l.x + 76, l.y + 20, l.w - 92, 28),
                "You’re all caught up",
                2,
                Ink::Text,
                false,
            );
            l.text(
                rect(l.x + 76, l.y + 53, l.w - 92, 48),
                if self.config.notification_mode == NotificationMode::Disabled {
                    "Mirroring is disabled in Settings."
                } else {
                    "Phone notifications will appear here when mirroring is available."
                },
                1,
                Ink::Muted,
                false,
            );
            l.y += 130;
        }
        for (i, glyph, name, title, _) in apps {
            let icons = self.config.notification_mode == NotificationMode::IconsOnly;
            let full = self.config.notification_mode == NotificationMode::Full;
            l.surface(rect(l.x, l.y, l.w, if full { 84 } else { 66 }));
            l.v.items
                .push(Item::Badge(rect(l.x + 12, l.y + 13, 41, 40), glyph.into()));
            l.text(
                rect(l.x + 66, l.y + 10, l.w - 171, 24),
                if icons {
                    "1 active".into()
                } else {
                    format!("{name}  ·  1")
                },
                1,
                Ink::Text,
                false,
            );
            if !icons {
                l.text(
                    rect(l.x + 66, l.y + 35, l.w - 171, 20),
                    title,
                    0,
                    Ink::Muted,
                    false,
                );
            }
            if full {
                l.text(
                    rect(l.x + 66, l.y + 55, l.w - 171, 22),
                    "Example message body",
                    0,
                    Ink::Muted,
                    false,
                );
            }
            if self
                .dismiss_animation
                .as_ref()
                .is_some_and(|(index, _)| *index == i)
            {
                l.v.dismiss_region = Some(rect(l.x, l.y, l.w, if full { 84 } else { 66 }));
            } else {
                l.action(
                    l.x + l.w - 90,
                    l.y + 15,
                    78,
                    DISMISS + i as u16,
                    "Dismiss",
                    false,
                );
            }
            l.y += if full { 93 } else { 75 };
        }
    }

    fn preferences(&self, l: &mut Layout) {
        l.line(CATEGORIES[self.category], 3, Ink::Text, 50);
        match self.category {
            0 => {
                l.toggle(
                    "Launch at Windows startup",
                    "Open MobSync when you sign in.",
                    STARTUP,
                    self.startup,
                );
                l.toggle(
                    "Start minimized",
                    "Keep the window out of the way at sign-in.",
                    START_MIN,
                    self.config.start_minimized,
                );
                l.toggle(
                    "Minimize to tray",
                    "Hide the taskbar button when minimized.",
                    MINIMIZE_TRAY,
                    self.config.minimize_to_tray,
                );
                l.toggle(
                    "Close to tray",
                    "Keep MobSync running when you close the window.",
                    CLOSE_TRAY,
                    self.config.close_to_tray,
                );
            }
            1 => {
                let theme = match self.config.theme {
                    settings::ThemeMode::System => "System",
                    settings::ThemeMode::Dark => "Dark",
                    settings::ThemeMode::Light => "Light",
                };
                l.row("App theme", "", THEME_MENU, theme, Style::Choice);
                if self.selector == Some(THEME_MENU) {
                    for (i, title) in ["System", "Dark", "Light"].into_iter().enumerate() {
                        l.action(
                            l.x + l.w - 140,
                            l.y + 4,
                            140,
                            THEME_FIRST + i as u16,
                            title,
                            title == theme,
                        );
                        l.y += 37;
                    }
                }
                l.toggle(
                    "Follow Windows accent",
                    "Use the color selected in Windows personalization.",
                    FOLLOW_ACCENT,
                    self.config.follow_accent,
                );
                if !self.config.follow_accent {
                    let color = self.config.custom_accent;
                    l.row(
                        "Custom accent",
                        "",
                        CUSTOM_ACCENT,
                        &format!(
                            "#{:02X}{:02X}{:02X}",
                            color & 255,
                            (color >> 8) & 255,
                            color >> 16
                        ),
                        Style::Choice,
                    );
                }
                l.text(
                    rect(l.x, l.y + 12, l.w - 150, 26),
                    format!("Background gradient · {}%", self.config.gradient),
                    1,
                    Ink::Text,
                    false,
                );
                l.text(
                    rect(l.x, l.y + 35, l.w - 150, 31),
                    "Set to 0% to disable.",
                    0,
                    Ink::Muted,
                    false,
                );
                l.v.slider_area = Some(rect(l.x + l.w - 143, l.y + 11, 143, 35));
                l.y += 63;
                l.rule();
                l.toggle(
                    "Interface animations",
                    "Use brief transitions and interaction feedback.",
                    ANIMATIONS,
                    self.config.animations,
                );
                l.toggle(
                    "Hardware acceleration",
                    if self.config.hardware_acceleration != self.hardware_at_launch {
                        "Restart MobSync to apply the change."
                    } else if self.config.hardware_acceleration {
                        "Uses Direct2D presentation when supported. Restart to change modes."
                    } else {
                        "Software rendering. Restart to change modes."
                    },
                    HARDWARE_ACCELERATION,
                    self.config.hardware_acceleration,
                );
            }
            2 => {
                l.section(if self.config.mock {
                    "Demo phone · Disconnected"
                } else {
                    "No paired phone"
                });
                l.line(
                    if self.config.mock {
                        "Studio phone · Example Android"
                    } else {
                        "Pairing will become available with the Android companion."
                    },
                    1,
                    Ink::Muted,
                    46,
                );
                l.section("Device lock");
                l.line("MobSync is designed for one authorized phone. Replacement and revocation will be available after pairing is supported.",1,Ink::Muted,66);
            }
            3 => {
                l.toggle(
                    "LAN discovery",
                    "Look for MobSync devices on the local network.",
                    DISCOVER,
                    self.config.discover_lan,
                );
                l.toggle(
                    "Internet connectivity",
                    "Save a preference for a future connection over the internet.",
                    REMOTE,
                    self.config.remote_allowed,
                );
                l.section("Connection preference");
                l.line(
                    "Prefer the local network when available.",
                    1,
                    Ink::Muted,
                    38,
                );
            }
            4 => {
                l.section("Clipboard");
                l.toggle(
                    "Clipboard monitoring",
                    "Watch this PC’s clipboard for changes. Phone sync is planned.",
                    PAUSE,
                    !self.config.clipboard_paused,
                );
                l.toggle(
                    "Filter sensitive content",
                    "Respect Windows clipboard privacy markers.",
                    SENSITIVE,
                    self.config.sensitive_filter,
                );
                l.section("File transfers");
                l.row(
                    "Download location",
                    &self.config.downloads.to_string_lossy(),
                    DOWNLOADS,
                    "Browse…",
                    Style::Plain,
                );
                l.section("Battery and device awareness");
                l.line("Battery, storage and device status will appear after phone pairing is available.",1,Ink::Muted,55);
            }
            5 => self.notification_preferences(l),
            _ => self.updates(l),
        }
    }

    fn notification_preferences(&self, l: &mut Layout) {
        let (options, selected) = (
            ["Disabled", "Icons only", "App & title", "Full mirroring"],
            match self.config.notification_mode {
                NotificationMode::Disabled => 0,
                NotificationMode::IconsOnly => 1,
                NotificationMode::AppAndTitle => 2,
                NotificationMode::Full => 3,
            },
        );
        l.row(
            "Mirroring mode",
            if selected == 2 {
                "Android will omit message bodies before sharing notifications."
            } else {
                ""
            },
            MODE_MENU,
            options[selected],
            Style::Choice,
        );
        if self.selector == Some(MODE_MENU) {
            for (i, label) in options.into_iter().enumerate() {
                l.action(
                    l.x + l.w - 140,
                    l.y + 4,
                    140,
                    MODE + i as u16,
                    label,
                    i == selected,
                );
                l.y += 37;
            }
        }
        l.section("App preferences");
        if self.config.mock {
            l.line(
                "Demo apps · Turn off sensitive apps to exclude them.",
                0,
                Ink::Muted,
                29,
            );
            for (i, (icon, name, _, id)) in APPS.into_iter().enumerate() {
                l.toggle(
                    &format!("{icon}   {name}"),
                    "",
                    APP_PREF + i as u16,
                    !self.config.excluded_apps.iter().any(|app| app == id),
                );
            }
        } else {
            l.line(
                "App names, search and exclusions will be available after pairing.",
                1,
                Ink::Muted,
                49,
            );
        }
        l.section("Desktop notifications");
        l.toggle(
            "Show Windows alerts",
            "Preference for full mirroring when a phone is paired.",
            DESKTOP_ALERTS,
            self.config.desktop_notifications,
        );
        l.toggle(
            "Sync dismissals",
            "Preference for dismissal sync when phone support is available.",
            DISMISS_SYNC,
            self.config.dismissal_sync,
        );
    }

    fn updates(&self, l: &mut Layout) {
        l.v.items.push(Item::Brand(rect(l.x, l.y, 54, 54)));
        l.text(
            rect(l.x + 66, l.y + 13, l.w - 66, 30),
            format!("MobSync {}", updater::CURRENT),
            2,
            Ink::Text,
            false,
        );
        l.y += 60;
        l.line(
            format!("Latest version: {}", self.latest.as_deref().unwrap_or("—")),
            1,
            Ink::Muted,
            27,
        );
        l.line(&self.update_status, 1, Ink::Muted, 43);
        if let Some(progress) = self.progress {
            l.meter(rect(l.x, l.y, l.w, 7), 3, progress as f32 / 100.0);
            l.y += 14;
            l.line(format!("Downloading · {progress}%"), 1, Ink::Text, 32);
        }
        if !self.busy {
            l.action(l.x, l.y, 142, CHECK, "Check for updates", true);
            l.y += 45;
        }
        if let Some(offer) = &self.offer {
            l.section("Release notes");
            let lines = offer
                .notes
                .lines()
                .map(|line| 1 + line.chars().count() / (l.w as usize / 10).max(1))
                .sum::<usize>();
            l.line(
                &offer.notes,
                1,
                Ink::Muted,
                (lines as i32 * 21 + 16).max(38),
            );
            if !self.busy {
                l.action(l.x, l.y, 107, INSTALL, "Install update", true);
                l.action(l.x + 114, l.y, 89, POSTPONE, "Postpone", false);
                l.action(l.x + 210, l.y, 97, SKIP, "Skip release", false);
                l.y += 47;
            }
        }
        l.action(l.x, l.y, 145, REPOSITORY, "GitHub repository ↗", false);
        l.y += 45;
        l.action(
            l.x,
            l.y,
            120,
            DIAGNOSTICS,
            if self.diagnostics {
                "Hide diagnostics"
            } else {
                "Diagnostics"
            },
            false,
        );
        l.y += 47;
        if self.diagnostics {
            l.line(
                format!(
                    "Protocol v{} · {}",
                    mobsync_protocol::VERSION,
                    if self.identity.is_some() {
                        "Local identity available"
                    } else {
                        "Local identity unavailable"
                    }
                ),
                1,
                Ink::Muted,
                31,
            );
            l.line(
                if self.clipboard_seen {
                    "A local clipboard change was detected."
                } else {
                    "No local clipboard changes detected."
                },
                1,
                Ink::Muted,
                33,
            );
            l.line(&self.lan_status, 1, Ink::Muted, 35);
            l.toggle(
                "Demo device",
                "Show labeled sample data without connecting a phone.",
                MOCK,
                self.config.mock,
            );
        }
    }
}
