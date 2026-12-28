use super::*;
use slint::{Color as UiColor, Model, ModelRc, SharedString, VecModel};
use windows_sys::Win32::Graphics::Dwm::DwmGetColorizationColor;

type Color = u32;
const fn rgb(r: u32, g: u32, b: u32) -> Color {
    r | g << 8 | b << 16
}
fn mix(a: Color, b: Color, amount: f32) -> Color {
    let channel = |shift: u32| {
        let x = ((a >> shift) & 255) as f32;
        let y = ((b >> shift) & 255) as f32;
        (x + (y - x) * amount).round() as u32
    };
    rgb(channel(0), channel(8), channel(16))
}

pub(super) fn windows_accent() -> Color {
    let (mut argb, mut opaque) = (0, 0);
    if unsafe { DwmGetColorizationColor(&mut argb, &mut opaque) } >= 0 {
        rgb((argb >> 16) & 255, (argb >> 8) & 255, argb & 255)
    } else {
        rgb(88, 151, 241)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Palette {
    base: Color,
    wash: Color,
    sidebar: Color,
    surface: Color,
    raised: Color,
    stroke: Color,
    text: Color,
    muted: Color,
    accent: Color,
    tint: Color,
}

pub(super) fn palette(dark: bool, accent: Color, gradient: u8) -> Palette {
    let base = if dark {
        rgb(20, 22, 28)
    } else {
        rgb(246, 247, 250)
    };
    let muted = if dark {
        rgb(171, 177, 191)
    } else {
        rgb(82, 90, 107)
    };
    let readable = if dark {
        mix(accent, rgb(235, 244, 255), 0.68)
    } else {
        mix(accent, rgb(11, 23, 44), 0.78)
    };
    let strength = gradient as f32 / 100.0;
    Palette {
        base,
        wash: mix(base, accent, strength),
        sidebar: mix(
            if dark {
                rgb(24, 27, 34)
            } else {
                rgb(235, 238, 245)
            },
            accent,
            strength * 0.5,
        ),
        surface: if dark {
            rgb(29, 32, 41)
        } else {
            rgb(255, 255, 255)
        },
        raised: if dark {
            rgb(39, 43, 54)
        } else {
            rgb(232, 236, 244)
        },
        stroke: if dark {
            rgb(47, 51, 62)
        } else {
            rgb(211, 217, 228)
        },
        text: if dark {
            rgb(242, 245, 252)
        } else {
            rgb(24, 31, 45)
        },
        muted,
        accent: readable,
        tint: mix(base, accent, if dark { 0.18 } else { 0.2 }),
    }
}

pub(super) const APPS: [(&str, &str, &str, &str); 3] = [
    ("✉", "Messages", "New conversation", "com.example.messages"),
    (
        "▦",
        "Calendar",
        "Design review tomorrow",
        "com.example.calendar",
    ),
    ("▤", "Notes", "Shared note", "com.example.notes"),
];

fn color(value: Color) -> UiColor {
    UiColor::from_rgb_u8(value as u8, (value >> 8) as u8, (value >> 16) as u8)
}
fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items))
}
fn row(title: &str, detail: impl Into<SharedString>, kind: i32, command: u16) -> Preference {
    Preference {
        title: title.into(),
        detail: detail.into(),
        kind,
        command: i32::from(command),
        ..Default::default()
    }
}
fn toggle(title: &str, detail: &str, id: u16, on: bool) -> Preference {
    Preference {
        checked: on,
        ..row(title, detail, 1, id)
    }
}
fn list(title: &str, detail: &str, id: u16, index: i32, options: &[&str]) -> Preference {
    Preference {
        index,
        options: model(options.iter().map(|x| (*x).into()).collect()),
        ..row(title, detail, 3, id)
    }
}

impl App {
    pub(in crate::platform) fn is_dark(&self) -> bool {
        match self.config.theme {
            settings::ThemeMode::System => self.system_dark,
            settings::ThemeMode::Dark => true,
            settings::ThemeMode::Light => false,
        }
    }

    pub(super) fn refresh(&self) {
        let ui = &self.ui;
        let c = &self.config;
        let dark = self.is_dark();
        let theme = palette(
            dark,
            if c.follow_accent {
                self.system_accent
            } else {
                c.custom_accent
            },
            c.gradient,
        );
        let p = ui.global::<Theme>();
        p.set_motion(self.motion_enabled());
        p.set_base(color(theme.base));
        p.set_wash(color(theme.wash));
        p.set_sidebar(color(theme.sidebar));
        p.set_surface(color(theme.surface));
        p.set_raised(color(theme.raised));
        p.set_stroke(color(theme.stroke));
        p.set_text(color(theme.text));
        p.set_muted(color(theme.muted));
        p.set_accent(color(theme.accent));
        p.set_tint(color(theme.tint));
        let page = i32::from(self.page - OVERVIEW);
        let category = self.category as i32;
        if ui.get_page() != page || ui.get_category() != category {
            ui.set_page(page);
            ui.set_category(category);
        }
        ui.set_mock(c.mock);
        ui.set_paused(c.clipboard_paused);
        ui.set_dragging(self.dragging);
        ui.set_history(self.history);
        ui.set_busy(self.busy);
        ui.set_offer(self.offer.is_some());
        ui.set_gradient(c.gradient.into());
        ui.set_update_progress(self.progress.map_or(-1.0, |p| p as f32 / 100.0));
        let (progress, detail) = match self.demo_transfer {
            DemoTransfer::Sending => (0.42, "42% · 3.8 MB/s · About 12 seconds"),
            DemoTransfer::Canceled => (0.42, "Canceled · Progress saved"),
            DemoTransfer::Resumed => (0.68, "68% · 4.1 MB/s · About 6 seconds"),
        };
        ui.set_transfer_progress(progress);
        ui.set_transfer_detail(detail.into());
        ui.set_transfer_canceled(matches!(self.demo_transfer, DemoTransfer::Canceled));
        ui.set_status(self.status.as_str().into());
        ui.set_version_label(format!("MobSync {}", updater::CURRENT).into());
        ui.set_update_status(self.update_status.as_str().into());
        ui.set_latest_version(self.latest.as_deref().unwrap_or("—").into());
        ui.set_release_notes(
            self.offer
                .as_ref()
                .map_or("", |offer| offer.notes.as_str())
                .into(),
        );
        ui.set_staged(model(
            self.staged
                .iter()
                .map(|p| {
                    format!(
                        "↑   {}   ·   Staged",
                        p.file_name().unwrap_or(p.as_os_str()).to_string_lossy()
                    )
                    .into()
                })
                .collect(),
        ));
        let notifications: Vec<_> = APPS
            .iter()
            .enumerate()
            .filter(|(_, (_, _, _, id))| {
                c.mock
                    && c.notification_mode != NotificationMode::Disabled
                    && !c.excluded_apps.iter().any(|p| p == id)
            })
            .map(|(i, (glyph, name, title, _))| {
                let title_line = if c.notification_mode == NotificationMode::IconsOnly {
                    format!("{glyph}   1 active")
                } else {
                    format!("{glyph}   {name}   ·   1")
                };
                let detail = match c.notification_mode {
                    NotificationMode::Full => format!("{title}\nExample message body"),
                    NotificationMode::AppAndTitle => title.to_string(),
                    _ => String::new(),
                };
                MessageRow {
                    title: title_line.into(),
                    detail: detail.into(),
                    command: i32::from(DISMISS) + i as i32,
                    dismissed: self.dismissed[i],
                }
            })
            .collect();
        ui.set_active_notifications(
            notifications.iter().filter(|row| !row.dismissed).count() as i32
        );
        if self.notification_rows.row_count() != notifications.len()
            || notifications.iter().enumerate().any(|(index, row)| {
                self.notification_rows
                    .row_data(index)
                    .is_none_or(|old| old.command != row.command)
            })
        {
            self.notification_rows.set_vec(notifications);
        } else {
            for (index, row) in notifications.into_iter().enumerate() {
                if self.notification_rows.row_data(index).is_some_and(|old| {
                    old.dismissed != row.dismissed
                        || old.title != row.title
                        || old.detail != row.detail
                }) {
                    self.notification_rows.set_row_data(index, row);
                }
            }
        }
        let next = self.preferences();
        if self.preference_rows.row_count() != next.len()
            || next.iter().enumerate().any(|(index, row)| {
                self.preference_rows
                    .row_data(index)
                    .is_none_or(|old| old.title != row.title || old.command != row.command)
            })
        {
            self.preference_rows.set_vec(next);
        } else {
            for (index, row) in next.into_iter().enumerate() {
                if self.preference_rows.row_data(index).is_some_and(|old| {
                    old.checked != row.checked || old.detail != row.detail || old.index != row.index
                }) {
                    self.preference_rows.set_row_data(index, row);
                }
            }
        }
        if !self.native.is_null() && self.frame_dark.replace(Some(dark)) != Some(dark) {
            unsafe {
                frame::apply(self.native, dark);
            }
        }
    }

    fn preferences(&self) -> Vec<Preference> {
        let c = &self.config;
        match self.category {
            0 => vec![
                toggle(
                    "Launch at Windows startup",
                    "Open MobSync when you sign in.",
                    STARTUP,
                    self.startup,
                ),
                toggle(
                    "Start minimized",
                    "Keep the window out of the way at sign-in.",
                    START_MIN,
                    c.start_minimized,
                ),
                toggle(
                    "Minimize to tray",
                    "Hide the taskbar button when minimized.",
                    MINIMIZE_TRAY,
                    c.minimize_to_tray,
                ),
                toggle(
                    "Close to tray",
                    "Keep MobSync running when you close the window.",
                    CLOSE_TRAY,
                    c.close_to_tray,
                ),
            ],
            1 => vec![
                list(
                    "App theme",
                    "",
                    THEME_FIRST,
                    match c.theme {
                        settings::ThemeMode::System => 0,
                        settings::ThemeMode::Dark => 1,
                        settings::ThemeMode::Light => 2,
                    },
                    &["System", "Dark", "Light"],
                ),
                toggle(
                    "Follow Windows accent",
                    "Use the color selected in Windows personalization.",
                    FOLLOW_ACCENT,
                    c.follow_accent,
                ),
                row(
                    "Custom accent",
                    "Choose a color for the manual accent setting.",
                    2,
                    CUSTOM_ACCENT,
                ),
                row(
                    "Background gradient",
                    format!("{}% · Set to 0% to disable.", c.gradient),
                    4,
                    0,
                ),
                toggle(
                    "Interface animations",
                    "Use brief transitions and interaction feedback.",
                    ANIMATIONS,
                    c.animations,
                ),
                toggle(
                    "Hardware acceleration",
                    if c.hardware_acceleration != self.hardware_at_launch {
                        "Restart MobSync to apply the change."
                    } else {
                        "Slint FemtoVG or software rendering. Restart to change modes."
                    },
                    HARDWARE_ACCELERATION,
                    c.hardware_acceleration,
                ),
            ],
            2 => vec![
                row(
                    if c.mock {
                        "Demo phone · Disconnected"
                    } else {
                        "No paired phone"
                    },
                    if c.mock {
                        "Studio phone · Example Android"
                    } else {
                        "Pairing will become available with the Android companion."
                    },
                    0,
                    0,
                ),
                row(
                    "Device lock",
                    "MobSync is designed for one authorized phone.",
                    0,
                    0,
                ),
            ],
            3 => vec![
                toggle(
                    "LAN discovery",
                    "Look for MobSync devices on the local network.",
                    DISCOVER,
                    c.discover_lan,
                ),
                toggle(
                    "Internet connectivity",
                    "Save a preference for a future internet connection.",
                    REMOTE,
                    c.remote_allowed,
                ),
                row(
                    "Connection preference",
                    "Prefer the local network when available.",
                    0,
                    0,
                ),
            ],
            4 => vec![
                toggle(
                    "Clipboard monitoring",
                    "Observe clipboard changes on this PC.",
                    PAUSE,
                    !c.clipboard_paused,
                ),
                toggle(
                    "Filter sensitive content",
                    "Respect Windows clipboard privacy markers.",
                    SENSITIVE,
                    c.sensitive_filter,
                ),
                row(
                    "Download location",
                    c.downloads.to_string_lossy().as_ref(),
                    2,
                    DOWNLOADS,
                ),
                row(
                    "Battery and device awareness",
                    "Battery, storage and device status require phone pairing.",
                    0,
                    0,
                ),
            ],
            5 => {
                let mut rows = vec![list(
                    "Mirroring mode",
                    "App & title excludes notification bodies.",
                    MODE,
                    match c.notification_mode {
                        NotificationMode::Disabled => 0,
                        NotificationMode::IconsOnly => 1,
                        NotificationMode::AppAndTitle => 2,
                        NotificationMode::Full => 3,
                    },
                    &["Disabled", "Icons only", "App & title", "Full mirroring"],
                )];
                if c.mock {
                    rows.extend(APPS.iter().enumerate().map(|(i, (_, name, _, id))| {
                        toggle(
                            name,
                            "Demo app",
                            APP_PREF + i as u16,
                            !c.excluded_apps.iter().any(|app| app == id),
                        )
                    }));
                } else {
                    rows.push(row(
                        "App preferences",
                        "App names and exclusions will be available after pairing.",
                        0,
                        0,
                    ));
                }
                rows.push(toggle(
                    "Show Windows alerts",
                    "Preference for full mirroring when a phone is paired.",
                    DESKTOP_ALERTS,
                    c.desktop_notifications,
                ));
                rows.push(toggle(
                    "Sync dismissals",
                    "Preference for dismissal sync when supported.",
                    DISMISS_SYNC,
                    c.dismissal_sync,
                ));
                rows
            }
            _ => {
                let mut rows = vec![
                    row("GitHub repository", "", 2, REPOSITORY),
                    row(
                        "Powered by Slint",
                        "Declarative interface and rendering.",
                        0,
                        0,
                    ),
                    row(
                        if self.diagnostics {
                            "Hide diagnostics"
                        } else {
                            "Diagnostics"
                        },
                        "",
                        2,
                        DIAGNOSTICS,
                    ),
                ];
                if self.diagnostics {
                    rows.push(row(
                        "Local services",
                        format!(
                            "Protocol v{} · {} · {} · {}",
                            mobsync_protocol::VERSION,
                            if self.identity.is_some() {
                                "Identity available"
                            } else {
                                "Identity unavailable"
                            },
                            if self.clipboard_seen {
                                "Clipboard change detected"
                            } else {
                                "No clipboard changes"
                            },
                            self.lan_status
                        ),
                        0,
                        0,
                    ));
                    rows.push(toggle(
                        "Demo device",
                        "Show labeled sample data without connecting a phone.",
                        MOCK,
                        c.mock,
                    ));
                }
                rows
            }
        }
    }
}
