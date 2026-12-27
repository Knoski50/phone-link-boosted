use super::*;
use std::{
    collections::BTreeMap,
    hash::{Hash, Hasher},
    rc::Rc,
    time::Instant,
};
use windows_sys::Win32::{
    Graphics::Dwm::DwmGetColorizationColor,
    UI::{
        Controls::WM_MOUSELEAVE,
        Shell::{DefSubclassProc, SetWindowSubclass},
    },
};

pub(super) const TITLE: i32 = 46;
pub(super) const PRESS: u32 = WM_APP + 19;
pub(super) const HOVER: u32 = WM_APP + 18;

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
pub(super) struct Theme {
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

impl Theme {
    pub(super) fn blend(self, end: Self, progress: f32) -> Self {
        let lerp = |a, b| mix(a, b, progress);
        Self {
            base: lerp(self.base, end.base),
            wash: lerp(self.wash, end.wash),
            sidebar: lerp(self.sidebar, end.sidebar),
            surface: lerp(self.surface, end.surface),
            raised: lerp(self.raised, end.raised),
            stroke: lerp(self.stroke, end.stroke),
            text: lerp(self.text, end.text),
            muted: lerp(self.muted, end.muted),
            accent: lerp(self.accent, end.accent),
            tint: lerp(self.tint, end.tint),
        }
    }
}

pub(super) fn palette(dark: bool, accent: Color, gradient: u8) -> Theme {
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
    Theme {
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

#[derive(Clone, Copy)]
enum Ink {
    Text,
    Muted,
    Accent,
}
#[derive(Clone, Copy)]
enum Style {
    Nav,
    Category,
    Caption,
    Plain,
    Primary,
    Tile(bool),
    Switch(bool),
    Choice,
}

struct Action {
    area: RECT,
    id: u16,
    label: String,
    icon: &'static str,
    fixed: bool,
    active: bool,
    style: Style,
}
enum Item {
    Text(RECT, Vec<u16>, usize, Ink, bool),
    Surface(RECT, bool),
    Badge(RECT, String),
    Rule(RECT),
    Meter(RECT, u16, f32),
    Phone(RECT, bool),
    DropZone(RECT),
    Brand(RECT),
}

#[derive(Default)]
pub(super) struct Visual {
    items: Vec<Item>,
    actions: Vec<Action>,
    aside: i32,
    body: i32,
    slider_area: Option<RECT>,
    dismiss_region: Option<RECT>,
}

#[derive(Default)]
pub(super) struct Retained {
    layouts: BTreeMap<(u16, usize), (u64, Rc<Layout>)>,
    controls: BTreeMap<u16, NativeButton>,
    scroll: BTreeMap<(u16, usize), i32>,
    fonts: [HFONT; 5],
    font_dpi: i32,
    tooltip: HWND,
}
struct NativeButton {
    hwnd: HWND,
    area: RECT,
    label: String,
    visible: bool,
    _tooltip_text: Option<Vec<u16>>,
}

impl Drop for Retained {
    fn drop(&mut self) {
        if !self.tooltip.is_null() && unsafe { IsWindow(self.tooltip) } != 0 {
            unsafe {
                DestroyWindow(self.tooltip);
            }
        }
        for font in self.fonts {
            if !font.is_null() {
                unsafe {
                    DeleteObject(font);
                }
            }
        }
    }
}

pub(super) struct FrameStore {
    dc: HDC,
    image: HBITMAP,
    previous: HGDIOBJ,
    pixels: *mut u8,
    size: (i32, i32),
    gradient: [u32; 128],
    gradient_key: Option<(Color, Color)>,
}

impl Default for FrameStore {
    fn default() -> Self {
        Self {
            dc: ptr::null_mut(),
            image: ptr::null_mut(),
            previous: ptr::null_mut(),
            pixels: ptr::null_mut(),
            size: (0, 0),
            gradient: [0; 128],
            gradient_key: None,
        }
    }
}

impl FrameStore {
    unsafe fn canvas(&mut self, screen: HDC, w: i32, h: i32) -> HDC {
        if self.size.0 < w || self.size.1 < h {
            let w = (((w + 63) / 64) * 64).max(self.size.0);
            let h = (((h + 63) / 64) * 64).max(self.size.1);
            self.release();
            self.dc = CreateCompatibleDC(screen);
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = w;
            info.bmiHeader.biHeight = -h;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            self.image = CreateDIBSection(
                screen,
                &info,
                DIB_RGB_COLORS,
                (&mut self.pixels as *mut *mut u8).cast(),
                ptr::null_mut(),
                0,
            );
            if !self.dc.is_null() && !self.image.is_null() {
                self.previous = SelectObject(self.dc, self.image);
                self.size = (w, h);
            } else {
                self.release();
            }
        }
        if self.dc.is_null() {
            screen
        } else {
            self.dc
        }
    }

    unsafe fn release(&mut self) {
        if !self.dc.is_null() {
            if !self.previous.is_null() {
                SelectObject(self.dc, self.previous);
            }
            DeleteDC(self.dc);
        }
        if !self.image.is_null() {
            DeleteObject(self.image);
        }
        self.dc = ptr::null_mut();
        self.image = ptr::null_mut();
        self.previous = ptr::null_mut();
        self.size = (0, 0);
        self.pixels = ptr::null_mut();
    }

    unsafe fn background(&mut self, dc: HDC, area: RECT, theme: Theme) {
        if theme.wash == theme.base {
            fill(dc, area, theme.base);
            return;
        }
        if self.gradient_key != Some((theme.wash, theme.base)) {
            self.gradient_key = Some((theme.wash, theme.base));
            for (index, pixel) in self.gradient.iter_mut().enumerate() {
                let color = mix(theme.wash, theme.base, index as f32 / 127.0);
                *pixel = ((color & 255) << 16) | (color & 0xff00) | (color >> 16);
            }
        }
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = 1;
        info.bmiHeader.biHeight = -128;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        StretchDIBits(
            dc,
            0,
            0,
            area.right,
            area.bottom,
            0,
            0,
            1,
            128,
            self.gradient.as_ptr().cast(),
            &info,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
    }
}

impl Drop for FrameStore {
    fn drop(&mut self) {
        unsafe {
            self.release();
        }
    }
}

pub(super) struct Tween {
    started: Instant,
    milliseconds: u64,
}
impl Tween {
    pub(super) fn new(milliseconds: u64) -> Self {
        Self {
            started: Instant::now(),
            milliseconds,
        }
    }
    pub(super) fn elapsed(&self) -> f32 {
        self.started.elapsed().as_secs_f32() * 1000.0
    }
    pub(super) fn value(&self) -> f32 {
        let t = (self.elapsed() / self.milliseconds as f32).min(1.0);
        1.0 - (1.0 - t).powi(3)
    }
}

fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
fn shift(mut area: RECT, y: i32) -> RECT {
    area.top += y;
    area.bottom += y;
    area
}

pub(super) struct Layout {
    pub(super) v: Visual,
    width: i32,
    x: i32,
    y: i32,
    w: i32,
}
impl Layout {
    fn text(&mut self, area: RECT, value: impl Into<String>, size: usize, ink: Ink, fixed: bool) {
        self.v.items.push(Item::Text(
            area,
            wide(Into::<String>::into(value)),
            size,
            ink,
            fixed,
        ));
    }
    fn line(&mut self, value: impl Into<String>, size: usize, ink: Ink, h: i32) {
        self.text(rect(self.x, self.y, self.w, h), value, size, ink, false);
        self.y += h;
    }
    fn surface(&mut self, area: RECT) {
        self.v.items.push(Item::Surface(area, false));
    }
    fn button(
        &mut self,
        area: RECT,
        id: u16,
        label: impl Into<String>,
        icon: &'static str,
        style: Style,
        fixed: bool,
        active: bool,
    ) {
        self.v.actions.push(Action {
            area,
            id,
            label: label.into(),
            icon,
            fixed,
            active,
            style,
        });
    }
    fn action(&mut self, x: i32, y: i32, w: i32, id: u16, label: &str, primary: bool) {
        self.button(
            rect(x, y, w, 33),
            id,
            label,
            "",
            if primary {
                Style::Primary
            } else {
                Style::Plain
            },
            false,
            false,
        );
    }
    fn rule(&mut self) {
        self.v
            .items
            .push(Item::Rule(rect(self.x, self.y, self.w, 1)));
    }
    fn section(&mut self, name: &str) {
        self.y += 12;
        self.line(name, 2, Ink::Text, 31);
    }
    fn row(&mut self, label: &str, detail: &str, id: u16, value: &str, style: Style) {
        let control = match style {
            Style::Switch(_) => 52,
            Style::Choice => 140,
            _ => 124,
        };
        self.text(
            rect(self.x, self.y + 9, self.w - control - 15, 23),
            label,
            1,
            Ink::Text,
            false,
        );
        if !detail.is_empty() {
            self.text(
                rect(self.x, self.y + 32, self.w - control - 15, 34),
                detail,
                0,
                Ink::Muted,
                false,
            );
        }
        self.button(
            rect(self.x + self.w - control, self.y + 9, control, 33),
            id,
            value,
            "",
            style,
            false,
            false,
        );
        self.y += if detail.is_empty() { 49 } else { 64 };
        self.rule();
    }
    fn toggle(&mut self, label: &str, detail: &str, id: u16, on: bool) {
        self.row(
            label,
            detail,
            id,
            &format!("{label}, {}", if on { "on" } else { "off" }),
            Style::Switch(on),
        );
    }
    fn meter(&mut self, area: RECT, id: u16, fraction: f32) {
        self.v.items.push(Item::Meter(area, id, fraction));
    }
}

mod pages;
mod splash;
pub(super) use splash::Artwork as SplashArtwork;

impl App {
    pub(super) fn px(&self, value: i32) -> i32 {
        value * self.dpi / 96
    }
    fn collapse_offset(&self, top: i32) -> i32 {
        let Some((_, tween)) = &self.dismiss_animation else {
            return 0;
        };
        let Some(row) = self
            .layout
            .as_ref()
            .and_then(|layout| layout.v.dismiss_region)
        else {
            return 0;
        };
        if top < row.bottom {
            return 0;
        }
        -(((row.bottom - row.top + 9) as f32) * tween.value()).round() as i32
    }

    fn physical(&self, area: RECT, fixed: bool) -> RECT {
        let a = if fixed {
            area
        } else {
            shift(area, -self.scroll + self.collapse_offset(area.top))
        };
        RECT {
            left: self.px(a.left),
            top: self.px(a.top),
            right: self.px(a.right),
            bottom: self.px(a.bottom),
        }
    }

    pub fn is_dark(&self) -> bool {
        match self.config.theme {
            settings::ThemeMode::System => self.system_dark,
            settings::ThemeMode::Dark => true,
            settings::ThemeMode::Light => false,
        }
    }

    pub(super) fn base_theme(&self) -> Theme {
        let dark = self.is_dark();
        palette(
            dark,
            if self.config.follow_accent {
                self.system_accent
            } else {
                self.config.custom_accent
            },
            self.config.gradient,
        )
    }
    pub(super) fn colors(&self) -> Theme {
        self.old_theme.map_or(self.base_theme(), |previous| {
            previous.blend(self.base_theme(), self.animation_value())
        })
    }

    fn indicator_position(&self, id: u16, target: i32) -> i32 {
        let category = (CATEGORY..CATEGORY + 7).contains(&id);
        let origin = self
            .indicator_origin
            .filter(|(kind, _)| *kind == category)
            .map_or_else(|| self.indicator_from(id, target), |(_, y)| y);
        (origin as f32 + (target - origin) as f32 * self.animation_value()).round() as i32
    }

    pub(super) fn current_indicator(&self, id: u16) -> Option<i32> {
        let action = self
            .layout
            .as_ref()?
            .v
            .actions
            .iter()
            .find(|action| action.id == id && action.active)?;
        Some(self.indicator_position(id, action.area.top))
    }

    pub(super) fn warm_layouts(&mut self) {
        let Some(active) = self.layout.clone() else {
            return;
        };
        let current = (self.page, self.category);
        let routes = [(OVERVIEW, 0), (FILES, 0), (NOTIFICATIONS, 0)]
            .into_iter()
            .chain((0..CATEGORIES.len()).map(|category| (SETTINGS, category)));
        for route in routes {
            if self.retained.layouts.contains_key(&route) {
                continue;
            }
            (self.page, self.category) = route;
            let stamp = self.layout_stamp(active.width, self.height);
            let layout = Rc::new(self.layout(active.width, self.height));
            self.retained.layouts.insert(route, (stamp, layout));
        }
        (self.page, self.category) = current;
    }

    fn layout_stamp(&self, width: i32, height: i32) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (width, height).hash(&mut h);
        self.status.hash(&mut h);
        let c = &self.config;
        match (self.page, self.category) {
            (OVERVIEW, _) => {
                c.clipboard_paused.hash(&mut h);
                self.notification_stamp(&mut h);
            }
            (FILES, _) => {
                (self.dragging, self.history, c.mock).hash(&mut h);
                self.staged.hash(&mut h);
                std::mem::discriminant(&self.demo_transfer).hash(&mut h);
            }
            (NOTIFICATIONS, _) => {
                self.notification_stamp(&mut h);
                self.dismiss_animation
                    .as_ref()
                    .map(|(id, _)| *id)
                    .hash(&mut h);
            }
            (SETTINGS, 0) => (
                self.startup,
                c.start_minimized,
                c.minimize_to_tray,
                c.close_to_tray,
            )
                .hash(&mut h),
            (SETTINGS, 1) => {
                (
                    self.selector,
                    c.follow_accent,
                    c.custom_accent,
                    c.gradient,
                    c.animations,
                    c.hardware_acceleration,
                )
                    .hash(&mut h);
                std::mem::discriminant(&c.theme).hash(&mut h);
            }
            (SETTINGS, 2) => c.mock.hash(&mut h),
            (SETTINGS, 3) => (c.discover_lan, c.remote_allowed).hash(&mut h),
            (SETTINGS, 4) => (c.clipboard_paused, c.sensitive_filter, &c.downloads).hash(&mut h),
            (SETTINGS, 5) => {
                (self.selector, c.desktop_notifications, c.dismissal_sync).hash(&mut h);
                self.notification_stamp(&mut h);
            }
            _ => {
                (
                    self.busy,
                    self.progress,
                    self.diagnostics,
                    self.clipboard_seen,
                    self.identity.is_some(),
                    c.mock,
                )
                    .hash(&mut h);
                (&self.latest, &self.update_status, &self.lan_status).hash(&mut h);
                if let Some(offer) = &self.offer {
                    (&offer.version, &offer.notes).hash(&mut h);
                }
            }
        }
        h.finish()
    }

    fn notification_stamp(&self, h: &mut impl Hasher) {
        (self.config.mock, self.dismissed, &self.config.excluded_apps).hash(h);
        std::mem::discriminant(&self.config.notification_mode).hash(h);
    }

    pub(super) fn retain_page_scroll(&mut self) {
        self.retained
            .scroll
            .insert((self.page, self.category), self.scroll);
    }

    pub(super) fn page_scroll(&self, page: u16, category: usize) -> i32 {
        self.retained
            .scroll
            .get(&(page, category))
            .copied()
            .unwrap_or(0)
    }

    pub(super) unsafe fn rebuild(&mut self) {
        let mut client = RECT::default();
        GetClientRect(self.hwnd, &mut client);
        if client.right <= 0 || client.bottom <= 0 || IsIconic(self.hwnd) != 0 {
            return;
        }
        let width = client.right * 96 / self.dpi;
        self.height = client.bottom * 96 / self.dpi;
        let key = (self.page, self.category);
        let stamp = self.layout_stamp(width, self.height);
        let existing = self
            .retained
            .layouts
            .get(&key)
            .filter(|(cached, _)| *cached == stamp);
        self.layout = Some(if let Some((_, layout)) = existing {
            layout.clone()
        } else {
            let layout = Rc::new(self.layout(width, self.height));
            self.retained.layouts.insert(key, (stamp, layout.clone()));
            layout
        });
        self.extent = self.layout.as_ref().unwrap().y;
        self.scroll = self.scroll.clamp(0, (self.extent - self.height).max(0));
        if self.retained.font_dpi != self.dpi {
            for (slot, (size, weight)) in [(13, 400), (15, 550), (20, 600), (34, 650), (20, 400)]
                .into_iter()
                .enumerate()
            {
                let font = &mut self.retained.fonts[slot];
                if !font.is_null() {
                    DeleteObject(*font);
                }
                *font = CreateFontW(
                    -size * self.dpi / 96,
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
                    0,
                    wide(if slot == 4 {
                        "Segoe UI Symbol"
                    } else {
                        "Segoe UI Variable Text"
                    })
                    .as_ptr(),
                );
            }
            self.retained.font_dpi = self.dpi;
        }
        self.position_controls();
        self.redraw();
        self.invalidate_controls();
    }

    unsafe fn ensure_tooltip(&mut self, instance: HINSTANCE) {
        use windows_sys::Win32::UI::Controls::*;
        if self.retained.tooltip.is_null() {
            let classes = INITCOMMONCONTROLSEX {
                dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_WIN95_CLASSES,
            };
            InitCommonControlsEx(&classes);
            self.retained.tooltip = CreateWindowExW(
                WS_EX_TOPMOST,
                TOOLTIPS_CLASSW,
                ptr::null(),
                WS_POPUP | TTS_NOPREFIX,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                self.hwnd,
                ptr::null_mut(),
                instance,
                ptr::null(),
            );
        }
    }

    pub(super) unsafe fn position_controls(&mut self) {
        let Some(layout) = self.layout.clone() else {
            return;
        };
        let mut client = RECT::default();
        GetClientRect(self.hwnd, &mut client);
        let instance = GetModuleHandleW(ptr::null());
        self.ensure_tooltip(instance);
        let tooltip = self.retained.tooltip;
        let owner = self.hwnd;
        let splash = self.splash.is_some();
        for (id, control) in &mut self.retained.controls {
            if control.visible
                && ((splash && !(CAP_MIN..=CAP_CLOSE).contains(id))
                    || !layout.v.actions.iter().any(|action| action.id == *id))
            {
                SetWindowPos(
                    control.hwnd,
                    ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE
                        | SWP_NOSIZE
                        | SWP_NOZORDER
                        | SWP_NOACTIVATE
                        | SWP_NOREDRAW
                        | SWP_HIDEWINDOW,
                );
                control.visible = false;
            }
        }
        for action in &layout.v.actions {
            let area = self.physical(action.area, action.fixed);
            let visible = (!splash || matches!(action.style, Style::Caption))
                && (action.fixed || area.top >= self.px(TITLE))
                && area.bottom <= client.bottom;
            if !visible && !self.retained.controls.contains_key(&action.id) {
                continue;
            }
            let control = self.retained.controls.entry(action.id).or_insert_with(|| {
                let hwnd = CreateWindowExW(
                    0,
                    wide("BUTTON").as_ptr(),
                    wide(&action.label).as_ptr(),
                    WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32,
                    0,
                    0,
                    1,
                    1,
                    self.hwnd,
                    action.id as usize as HMENU,
                    instance,
                    ptr::null(),
                );
                if !hwnd.is_null() {
                    SetWindowSubclass(hwnd, Some(action_proc), 1, 0);
                }
                let tooltip_text = if !tooltip.is_null()
                    && !hwnd.is_null()
                    && matches!(action.style, Style::Nav | Style::Caption)
                {
                    Some(add_tooltip(tooltip, owner, hwnd, &action.label))
                } else {
                    None
                };
                NativeButton {
                    hwnd,
                    area: RECT::default(),
                    label: action.label.clone(),
                    visible: false,
                    _tooltip_text: tooltip_text,
                }
            });
            if control.hwnd.is_null() {
                continue;
            }
            if control.label != action.label {
                SetWindowTextW(control.hwnd, wide(&action.label).as_ptr());
                control.label.clone_from(&action.label);
            }
            let old = control.area;
            if (old.left, old.top, old.right, old.bottom)
                != (area.left, area.top, area.right, area.bottom)
                || control.visible != visible
            {
                SetWindowPos(
                    control.hwnd,
                    ptr::null_mut(),
                    area.left,
                    area.top,
                    area.right - area.left,
                    area.bottom - area.top,
                    SWP_NOACTIVATE
                        | SWP_NOZORDER
                        | SWP_NOREDRAW
                        | if visible {
                            SWP_SHOWWINDOW
                        } else {
                            SWP_HIDEWINDOW
                        },
                );
                control.area = area;
                control.visible = visible;
            }
        }
        self.place_slider(instance, client.bottom);
    }

    pub(super) unsafe fn invalidate_controls(&self) {
        for control in self
            .retained
            .controls
            .values()
            .filter(|control| control.visible)
        {
            InvalidateRect(control.hwnd, ptr::null(), 0);
        }
        if !self.slider.is_null() && IsWindowVisible(self.slider) != 0 {
            InvalidateRect(self.slider, ptr::null(), 0);
        }
    }

    pub(super) unsafe fn invalidate_control(&self, id: u16) {
        if let Some(control) = self
            .retained
            .controls
            .get(&id)
            .filter(|control| control.visible)
        {
            InvalidateRect(control.hwnd, ptr::null(), 0);
        }
    }

    unsafe fn place_slider(&mut self, instance: HINSTANCE, bottom: i32) {
        use windows_sys::Win32::UI::Controls::*;
        let position = self
            .layout
            .as_ref()
            .and_then(|layout| layout.v.slider_area)
            .filter(|_| self.splash.is_none())
            .map(|r| self.physical(r, false));
        let Some(r) = position.filter(|r| r.top >= self.px(TITLE) && r.bottom <= bottom) else {
            if !self.slider.is_null() {
                ShowWindow(self.slider, SW_HIDE);
            }
            return;
        };
        if self.slider.is_null() {
            let classes = INITCOMMONCONTROLSEX {
                dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_BAR_CLASSES,
            };
            InitCommonControlsEx(&classes);
            self.slider = CreateWindowExW(
                0,
                TRACKBAR_CLASSW,
                wide("Gradient intensity").as_ptr(),
                WS_CHILD | WS_TABSTOP | TBS_NOTICKS,
                0,
                0,
                1,
                1,
                self.hwnd,
                0x510 as HMENU,
                instance,
                ptr::null(),
            );
            SendMessageW(self.slider, TBM_SETRANGEMAX, 0, 30);
            SendMessageW(self.slider, TBM_SETPAGESIZE, 0, 5);
        }
        SendMessageW(self.slider, TBM_SETPOS, 1, self.config.gradient as LPARAM);
        SetWindowPos(
            self.slider,
            ptr::null_mut(),
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOREDRAW | SWP_SHOWWINDOW,
        );
    }

    pub(super) unsafe fn redraw(&self) {
        if IsWindowVisible(self.hwnd) != 0 && IsIconic(self.hwnd) == 0 {
            RedrawWindow(
                self.hwnd,
                ptr::null(),
                ptr::null_mut(),
                RDW_INVALIDATE | RDW_NOCHILDREN,
            );
        }
    }

    pub(super) fn scrollbar(&self) -> Option<(RECT, RECT)> {
        if self.extent <= self.height {
            return None;
        }
        let layout = self.layout.as_ref()?;
        let width = layout.width;
        let top = TITLE + 10;
        let available = (self.height - top - 10).max(1);
        let size = (available * self.height / self.extent)
            .clamp(1, available)
            .max(29.min(available));
        let travel = available - size;
        let offset = travel * self.scroll / (self.extent - self.height);
        Some((
            self.physical(rect(width - 22, top, 14, available), true),
            self.physical(rect(width - 14, top + offset, 4, size), true),
        ))
    }

    unsafe fn paint_scrollbar(&self, dc: HDC, t: Theme) {
        if let Some((_, thumb)) = self.scrollbar() {
            let tone = mix(
                t.raised,
                t.muted,
                if self.scroll_drag.is_some() {
                    0.8
                } else {
                    0.35
                },
            );
            round(dc, thumb, tone, tone, self.px(4));
        }
    }

    pub(super) unsafe fn paint(&mut self) {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let screen = BeginPaint(self.hwnd, &mut ps);
        let mut c = RECT::default();
        GetClientRect(self.hwnd, &mut c);
        if c.right <= 0 || c.bottom <= 0 {
            EndPaint(self.hwnd, &ps);
            return;
        }
        let Some(layout) = self.layout.clone() else {
            EndPaint(self.hwnd, &ps);
            return;
        };
        let visual = &layout.v;
        let t = self.colors();
        let dc = self.frame.canvas(screen, c.right, c.bottom);
        self.frame.background(dc, c, t);
        fill(
            dc,
            rect(
                0,
                self.px(TITLE),
                self.px(visual.aside),
                c.bottom - self.px(TITLE),
            ),
            t.sidebar,
        );
        if visual.body > visual.aside {
            fill(
                dc,
                rect(
                    self.px(visual.aside),
                    self.px(TITLE),
                    self.px(visual.body - visual.aside),
                    c.bottom,
                ),
                mix(t.base, t.sidebar, 0.54),
            );
        }
        let clip = SaveDC(dc);
        if clip != 0 {
            IntersectClipRect(dc, 0, self.px(TITLE), c.right, c.bottom);
        }
        let progress = self.animation_value();
        let mut group = 0;
        for item in &visual.items {
            if matches!(item, Item::Text(_, _, _, _, true)) {
                continue;
            }
            if matches!(item, Item::Surface(..) | Item::DropZone(_)) {
                group = (group + 1).min(4);
            }
            let delay = group as f32 * 0.045;
            let enter = ((progress - delay) / (1.0 - delay)).clamp(0.0, 1.0);
            let motion =
                ((1.0 - enter) * 20.0) as i32 * self.direction * i32::from(self.page_motion);
            self.draw_item(dc, item, t, motion, c.bottom);
        }
        if let Some((outgoing, scroll)) = self.outgoing.clone().filter(|_| progress < 1.0) {
            let old_dc = self.outgoing_frame.canvas(screen, c.right, c.bottom);
            if old_dc != screen {
                self.outgoing_frame.background(old_dc, c, t);
                let saved = SaveDC(old_dc);
                let left = self.px(outgoing.v.body.min(visual.body));
                let top = self.px(TITLE);
                if saved != 0 {
                    IntersectClipRect(old_dc, left, top, c.right, c.bottom);
                    for item in &outgoing.v.items {
                        if !matches!(item, Item::Text(_, _, _, _, true)) {
                            self.draw_item(
                                old_dc,
                                item,
                                t,
                                self.scroll - scroll - (progress * 15.0) as i32 * self.direction,
                                c.bottom,
                            );
                        }
                    }
                    RestoreDC(old_dc, saved);
                    let width = c.right - left;
                    let height = c.bottom - top;
                    if width > 0 && height > 0 {
                        AlphaBlend(
                            dc,
                            left,
                            top,
                            width,
                            height,
                            old_dc,
                            left,
                            top,
                            width,
                            height,
                            BLENDFUNCTION {
                                BlendOp: 0,
                                BlendFlags: 0,
                                SourceConstantAlpha: ((1.0 - progress) * 255.0) as u8,
                                AlphaFormat: 0,
                            },
                        );
                    }
                }
            }
        }
        if clip != 0 {
            RestoreDC(dc, clip);
        }
        DrawIconEx(
            dc,
            self.px(17),
            self.px(11),
            self.tray.icon,
            self.px(24),
            self.px(24),
            0,
            ptr::null_mut(),
            DI_NORMAL,
        );
        for item in &visual.items {
            if matches!(item, Item::Text(_, _, _, _, true)) {
                self.draw_item(dc, item, t, 0, c.bottom);
            }
        }
        for action in visual.actions.iter().filter(|a| a.active && a.fixed) {
            let a = self.physical(action.area, true);
            let y = self.indicator_position(action.id, action.area.top);
            let position = a.left - self.px(4);
            let marker = rect(position, self.px(y + 9), self.px(3).max(1), self.px(18));
            round(dc, marker, t.accent, t.accent, self.px(3));
        }
        self.paint_scrollbar(dc, t);
        if let Some(ms) = self.splash.as_ref().map(Tween::elapsed) {
            let scale = self.dpi as f32 / 96.0;
            if self.splash_artwork.is_none() {
                self.splash_artwork = SplashArtwork::new(screen);
            }
            if ms < 1750.0 {
                self.frame.background(dc, c, t);
                if let Some(art) = self.splash_artwork.as_mut() {
                    art.draw(dc, c, t, scale, ms, self.retained.fonts[3]);
                }
            } else {
                let buffer = self.splash_buffer.get_or_insert_with(FrameStore::default);
                let layer = buffer.canvas(screen, c.right, c.bottom);
                if layer != screen {
                    buffer.background(layer, c, t);
                    if let Some(art) = self.splash_artwork.as_mut() {
                        art.draw(layer, c, t, scale, ms, self.retained.fonts[3]);
                    }
                    AlphaBlend(
                        dc,
                        0,
                        0,
                        c.right,
                        c.bottom,
                        layer,
                        0,
                        0,
                        c.right,
                        c.bottom,
                        BLENDFUNCTION {
                            BlendOp: 0,
                            BlendFlags: 0,
                            SourceConstantAlpha: (255.0
                                * (1.0 - ((ms - 1750.0) / 250.0).clamp(0.0, 1.0)))
                                as u8,
                            AlphaFormat: 0,
                        },
                    );
                }
            }
        }
        if dc != screen
            && !self
                .presenter
                .draw(screen, &ps.rcPaint, self.frame.pixels, self.frame.size)
        {
            BitBlt(
                screen,
                ps.rcPaint.left,
                ps.rcPaint.top,
                ps.rcPaint.right - ps.rcPaint.left,
                ps.rcPaint.bottom - ps.rcPaint.top,
                dc,
                ps.rcPaint.left,
                ps.rcPaint.top,
                SRCCOPY,
            );
        }
        EndPaint(self.hwnd, &ps);
    }

    unsafe fn draw_item(&self, dc: HDC, item: &Item, t: Theme, motion: i32, bottom: i32) {
        let (area, fixed) = match item {
            Item::Text(a, _, _, _, f) | Item::Surface(a, f) => (*a, *f),
            Item::Badge(a, _)
            | Item::Rule(a)
            | Item::Meter(a, _, _)
            | Item::Phone(a, _)
            | Item::DropZone(a)
            | Item::Brand(a) => (*a, false),
        };
        let fading = self
            .layout
            .as_ref()
            .and_then(|layout| layout.v.dismiss_region)
            .is_some_and(|r| !fixed && area.top >= r.top && area.top < r.bottom);
        let fade = if fading {
            self.dismiss_animation
                .as_ref()
                .map_or(0.0, |(_, tween)| tween.value())
        } else {
            0.0
        };
        let mut t = t;
        if fading {
            t.text = mix(t.text, t.base, fade);
            t.muted = mix(t.muted, t.base, fade);
            t.surface = mix(t.surface, t.base, fade);
            t.tint = mix(t.tint, t.base, fade);
            t.accent = mix(t.accent, t.base, fade);
        }
        let a = self.physical(shift(area, motion - (fade * 6.0) as i32), fixed);
        if a.bottom < self.px(TITLE) && !fixed || a.top > bottom {
            return;
        }
        match item {
            Item::Text(_, label, size, ink, _) => draw_wide(
                dc,
                a,
                label,
                self.retained.fonts[*size],
                match ink {
                    Ink::Text => t.text,
                    Ink::Muted => t.muted,
                    Ink::Accent => t.accent,
                },
                DT_LEFT | DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS,
            ),
            Item::Surface(..) => {
                round(
                    dc,
                    shift(a, self.px(3)),
                    mix(t.base, t.stroke, 0.56),
                    mix(t.base, t.stroke, 0.56),
                    self.px(23),
                );
                rounded_gradient(dc, a, mix(t.surface, t.tint, 0.22), t.surface, self.px(23));
            }
            Item::Brand(_) => {
                DrawIconEx(
                    dc,
                    a.left,
                    a.top,
                    self.tray.icon,
                    a.right - a.left,
                    a.bottom - a.top,
                    0,
                    ptr::null_mut(),
                    DI_NORMAL,
                );
            }
            Item::DropZone(_) => {
                let intensity = if self.dragging {
                    self.animation_value()
                } else {
                    0.0
                };
                round(
                    dc,
                    a,
                    mix(t.surface, t.tint, intensity),
                    mix(t.stroke, t.accent, intensity),
                    self.px(17),
                );
            }

            Item::Rule(_) => fill(dc, a, t.stroke),
            Item::Badge(_, label) => {
                round(dc, a, t.tint, t.tint, self.px(12));
                draw_text(
                    dc,
                    a,
                    label,
                    self.retained.fonts[1],
                    t.accent,
                    DT_SINGLELINE | DT_CENTER | DT_VCENTER | DT_END_ELLIPSIS,
                );
            }
            Item::Phone(_, connected_demo) => {
                rounded_gradient(dc, a, mix(t.tint, t.surface, 0.16), t.tint, self.px(28));
                let width = self.px(63);
                let height = self.px(123);
                let x = (a.left + a.right - width) / 2;
                let y = (a.top + a.bottom - height) / 2;
                let device = rect(x, y, width, height);
                let shade = mix(t.tint, t.stroke, 0.63);
                round(dc, shift(device, self.px(6)), shade, shade, self.px(19));
                round(
                    dc,
                    device,
                    t.raised,
                    mix(t.accent, t.raised, 0.46),
                    self.px(19),
                );
                rounded_gradient(
                    dc,
                    inset(device, self.px(4)),
                    mix(t.surface, t.tint, 0.4),
                    t.surface,
                    self.px(14),
                );
                let earpiece = rect(x + self.px(23), y + self.px(10), self.px(17), self.px(4));
                round(dc, earpiece, t.raised, t.raised, self.px(4));
                let badge = rect(x + self.px(15), y + self.px(43), self.px(33), self.px(33));
                round(dc, badge, t.tint, t.tint, self.px(14));
                draw_text(
                    dc,
                    badge,
                    if *connected_demo { "▰" } else { "↔" },
                    self.retained.fonts[4],
                    t.accent,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
                let home = rect(x + self.px(22), y + self.px(108), self.px(19), self.px(3));
                round(dc, home, t.muted, t.muted, self.px(3));
            }
            Item::Meter(_, id, target) => {
                round(dc, a, t.raised, t.raised, self.px(8));
                let amount = self.meter_value(*id, *target);
                if amount > 0.0 {
                    let mut filled = a;
                    filled.right = a.left + ((a.right - a.left) as f32 * amount) as i32;
                    round(dc, filled, t.accent, t.accent, self.px(8));
                }
            }
        }
    }

    pub(super) fn meters(&self) -> [f32; 4] {
        let mut values = [0.0; 4];
        let Some(layout) = &self.layout else {
            return values;
        };
        for item in &layout.v.items {
            if let Item::Meter(_, id, value) = item {
                values[*id as usize] = self.meter_value(*id, *value);
            }
        }
        values
    }

    fn meter_value(&self, id: u16, target: f32) -> f32 {
        let prior = self.prior_meters[id as usize];
        prior + (target - prior) * self.animation_value()
    }

    pub(super) unsafe fn draw_slider(&self, draw: &windows_sys::Win32::UI::Controls::NMCUSTOMDRAW) {
        let t = self.colors();
        let mut area = RECT::default();
        GetClientRect(self.slider, &mut area);
        fill(draw.hdc, area, t.base);
        let padding = self.px(10);
        let y = area.bottom / 2;
        let width = (area.right - 2 * padding).max(1);
        let filled = width * i32::from(self.config.gradient) / 30;
        let track = rect(padding, y - self.px(2), width, self.px(4));
        round(draw.hdc, track, t.raised, t.raised, self.px(4));
        round(
            draw.hdc,
            rect(padding, track.top, filled, self.px(4)),
            t.accent,
            t.accent,
            self.px(4),
        );
        let thumb = rect(
            padding + filled - self.px(6),
            y - self.px(6),
            self.px(12),
            self.px(12),
        );
        round(
            draw.hdc,
            thumb,
            t.accent,
            if GetFocus() == self.slider {
                t.text
            } else {
                t.accent
            },
            self.px(12),
        );
    }

    pub(super) unsafe fn draw_button(&self, draw: &DRAWITEMSTRUCT) -> bool {
        let Some(a) = self
            .layout
            .as_ref()
            .and_then(|layout| layout.v.actions.iter().find(|a| a.id as u32 == draw.CtlID))
        else {
            return false;
        };
        let t = self.colors();
        let base = self.action_base(a, t);
        let control = self.retained.controls.get(&a.id);
        let height = self.px(self.height).max(1) as f32;
        let (top, bottom) = control.map_or((0, 0), |c| (c.area.top, c.area.bottom));
        if matches!(a.style, Style::Nav | Style::Category) {
            fill(draw.hDC, draw.rcItem, base);
        } else {
            let start = mix(t.wash, t.base, (top as f32 / height).clamp(0.0, 1.0));
            let end = mix(t.wash, t.base, (bottom as f32 / height).clamp(0.0, 1.0));
            rounded_gradient(draw.hDC, draw.rcItem, start, end, 0);
        }
        self.draw_action(
            draw.hDC,
            a,
            draw.rcItem,
            t,
            draw.itemState & ODS_FOCUS != 0,
            draw.itemState & ODS_SELECTED != 0,
        );
        true
    }
    fn action_base(&self, a: &Action, t: Theme) -> Color {
        match a.style {
            Style::Nav => t.sidebar,
            Style::Category => mix(t.base, t.sidebar, 0.54),
            Style::Caption => t.wash,
            _ => t.base,
        }
    }
    unsafe fn draw_action(
        &self,
        dc: HDC,
        a: &Action,
        area: RECT,
        t: Theme,
        focused: bool,
        pressed: bool,
    ) {
        let hover = self.hover_value(a.id);
        let pressure = self.press_value(a.id, pressed);
        let base = self.action_base(a, t);
        let hot = if a.id == CAP_CLOSE {
            rgb(169, 45, 58)
        } else {
            t.raised
        };
        let primary = matches!(a.style, Style::Primary | Style::Tile(true));
        let tile = matches!(a.style, Style::Tile(_));
        let selection = if a.active && matches!(a.style, Style::Nav | Style::Category) {
            self.animation_value()
        } else {
            1.0
        };
        let selected = if a.active || primary {
            mix(base, t.tint, selection)
        } else if matches!(a.style, Style::Plain | Style::Choice | Style::Tile(false)) {
            t.surface
        } else {
            base
        };
        let mut color = if a.active || primary {
            t.accent
        } else {
            t.text
        };
        let fill_color = mix(
            selected,
            hot,
            (pressure.max(0.0) * 0.55 + hover * 0.38).min(1.0),
        );
        if matches!(a.style, Style::Caption) {
            let intensity = (pressure.max(0.0) * 0.62 + hover * 0.76).min(1.0);
            if intensity > 0.01 || focused {
                let box_area = inset(area, self.px(4));
                let tint = mix(base, hot, intensity);
                round(
                    dc,
                    box_area,
                    tint,
                    if focused { t.accent } else { tint },
                    self.px(12),
                );
            }
            if a.id == CAP_CLOSE && intensity > 0.6 {
                color = rgb(255, 255, 255);
            }
            caption_glyph(
                dc,
                area,
                color,
                a.id,
                IsZoomed(self.hwnd) != 0,
                self.px(1).max(1),
                self.px(10),
            );
            return;
        }
        if tile {
            let lift = (hover * 2.0 - pressure * 3.4).round() as i32;
            let body = shift(
                inset(area, self.px(3 + pressure.max(0.0).round() as i32)),
                self.px(-lift),
            );
            let shade = mix(t.base, t.stroke, if primary { 0.78 } else { 0.54 });
            round(
                dc,
                shift(body, self.px(3 + lift.max(0))),
                shade,
                shade,
                self.px(17),
            );
            if focused {
                round(dc, body, t.accent, t.accent, self.px(17));
            }
            let body = if focused { inset(body, 1) } else { body };
            let top = mix(
                fill_color,
                t.accent,
                if primary {
                    0.16 + hover * 0.10
                } else {
                    0.04 + hover * 0.06
                },
            );
            rounded_gradient(dc, body, top, fill_color, self.px(17));
            let side = self.px(35);
            let icon = rect(
                body.left + self.px(13),
                body.top + (body.bottom - body.top - side) / 2,
                side,
                side,
            );
            let chip = mix(top, t.tint, 0.48);
            round(dc, icon, chip, chip, self.px(12));
            draw_text(
                dc,
                icon,
                a.icon,
                self.retained.fonts[4],
                color,
                DT_VCENTER | DT_CENTER | DT_SINGLELINE,
            );
            let mut label = body;
            label.left = icon.right + self.px(11);
            label.right -= self.px(10);
            draw_text(
                dc,
                label,
                &a.label,
                self.retained.fonts[2],
                color,
                DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            return;
        }
        if let Style::Switch(on) = a.style {
            let y = area.top + (area.bottom - area.top - self.px(20)) / 2;
            let track = rect(area.left + self.px(4), y, self.px(43), self.px(20));
            let value = self.switch_value(a.id, on).clamp(0.0, 1.0);
            let tone = mix(t.raised, t.accent, value);
            round(
                dc,
                track,
                tone,
                if focused { t.accent } else { tone },
                self.px(20),
            );
            let x = track.left + self.px(3) + (self.px(23) as f32 * value).round() as i32;
            let knob = rect(x, y + self.px(3), self.px(14), self.px(14));
            round(
                dc,
                knob,
                mix(t.muted, t.base, value),
                mix(t.muted, t.base, value),
                self.px(14),
            );
            return;
        }
        round(
            dc,
            area,
            fill_color,
            if focused { t.accent } else { fill_color },
            self.px(10),
        );
        let nav = matches!(a.style, Style::Nav | Style::Category);
        let compact = matches!(a.style, Style::Nav) && (a.area.right - a.area.left) < 70;
        let mut text_area = area;
        if !a.icon.is_empty() {
            let mut icon = area;
            if a.active && self.page_motion {
                let p = self.animation_value();
                icon = shift(
                    icon,
                    -self.px((p * std::f32::consts::PI).sin().mul_add(3.0, 0.0).round() as i32),
                );
            }
            if nav && !compact {
                icon.left += self.px(9);
                icon.right = icon.left + self.px(24);
            }
            draw_text(
                dc,
                icon,
                if a.id == CAP_MAX && IsZoomed(self.hwnd) != 0 {
                    "❐"
                } else {
                    a.icon
                },
                self.retained.fonts[4],
                if a.id == CAP_CLOSE && hover > 0.5 {
                    rgb(255, 255, 255)
                } else {
                    color
                },
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            text_area.left += self.px(40);
        } else if nav {
            text_area.left += self.px(12);
        }
        if !matches!(a.style, Style::Caption) && !compact {
            let text = if matches!(a.style, Style::Choice) {
                format!("{}   ⌄", a.label)
            } else {
                a.label.clone()
            };
            draw_text(
                dc,
                text_area,
                &text,
                self.retained.fonts[1],
                color,
                DT_VCENTER
                    | DT_SINGLELINE
                    | DT_END_ELLIPSIS
                    | if nav { DT_LEFT } else { DT_CENTER },
            );
        }
    }
}

unsafe fn add_tooltip(tooltip: HWND, owner: HWND, control: HWND, label: &str) -> Vec<u16> {
    use windows_sys::Win32::UI::Controls::*;
    let mut text = wide(label);
    let mut info: TTTOOLINFOW = std::mem::zeroed();
    info.cbSize = std::mem::size_of::<TTTOOLINFOW>() as u32;
    info.uFlags = TTF_IDISHWND | TTF_SUBCLASS;
    info.hwnd = owner;
    info.uId = control as usize;
    info.lpszText = text.as_mut_ptr();
    SendMessageW(
        tooltip,
        TTM_ADDTOOLW,
        0,
        &info as *const TTTOOLINFOW as LPARAM,
    );
    text
}

unsafe extern "system" fn action_proc(
    window: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if message == WM_MOUSEMOVE {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
        };
        let mut track = TRACKMOUSEEVENT {
            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: window,
            dwHoverTime: 0,
        };
        TrackMouseEvent(&mut track);
        PostMessageW(GetParent(window), HOVER, GetDlgCtrlID(window) as usize, 1);
    } else if message == WM_MOUSELEAVE {
        PostMessageW(GetParent(window), HOVER, GetDlgCtrlID(window) as usize, 0);
    }
    if matches!(
        message,
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_CAPTURECHANGED | WM_KILLFOCUS
    ) || matches!(message, WM_KEYDOWN | WM_KEYUP)
        && matches!(w, 13 | 32)
        && (l & (1 << 30) == 0 || message == WM_KEYUP)
    {
        let down = matches!(message, WM_LBUTTONDOWN | WM_KEYDOWN);
        PostMessageW(
            GetParent(window),
            PRESS,
            GetDlgCtrlID(window) as usize,
            usize::from(down) as isize,
        );
    }
    if message == WM_KEYDOWN && matches!(w, 0x21 | 0x22) {
        PostMessageW(GetParent(window), message, w, l);
        return 0;
    }
    DefSubclassProc(window, message, w, l)
}

unsafe fn fill(dc: HDC, a: RECT, color: Color) {
    let brush = CreateSolidBrush(color);
    FillRect(dc, &a, brush);
    DeleteObject(brush);
}
unsafe fn round(dc: HDC, a: RECT, body: Color, border: Color, radius: i32) {
    if a.right <= a.left || a.bottom <= a.top {
        return;
    }
    let brush = CreateSolidBrush(body);
    let pen = CreatePen(PS_SOLID, 1, border);
    let old_brush = SelectObject(dc, brush);
    let old_pen = SelectObject(dc, pen);
    RoundRect(dc, a.left, a.top, a.right, a.bottom, radius, radius);
    SelectObject(dc, old_brush);
    SelectObject(dc, old_pen);
    DeleteObject(brush);
    DeleteObject(pen);
}
fn inset(mut area: RECT, pixels: i32) -> RECT {
    area.left += pixels;
    area.top += pixels;
    area.right -= pixels;
    area.bottom -= pixels;
    area
}

unsafe fn caption_glyph(
    dc: HDC,
    area: RECT,
    color: Color,
    id: u16,
    zoomed: bool,
    stroke: i32,
    side: i32,
) {
    let x = (area.left + area.right - side) / 2;
    let y = (area.top + area.bottom - side) / 2;
    let pen = CreatePen(PS_SOLID, stroke, color);
    let old = SelectObject(dc, pen);
    let line = |x1, y1, x2, y2| {
        MoveToEx(dc, x1, y1, ptr::null_mut());
        LineTo(dc, x2, y2);
    };
    if id == CAP_MIN {
        line(x, y + side - 2, x + side, y + side - 2);
    } else if id == CAP_CLOSE {
        line(x, y, x + side, y + side);
        line(x + side, y, x, y + side);
    } else {
        let brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
        if zoomed {
            let shift = (side / 3).max(2);
            line(x + shift, y, x + side, y);
            line(x + side, y, x + side, y + side - shift);
            Rectangle(dc, x, y + shift, x + side - shift + 1, y + side + 1);
        } else {
            Rectangle(dc, x, y, x + side + 1, y + side + 1);
        }
        SelectObject(dc, brush);
    }
    SelectObject(dc, old);
    DeleteObject(pen);
}

unsafe fn rounded_gradient(dc: HDC, area: RECT, top: Color, bottom: Color, radius: i32) {
    if area.right <= area.left || area.bottom <= area.top {
        return;
    }
    let region = if radius > 0 {
        CreateRoundRectRgn(area.left, area.top, area.right, area.bottom, radius, radius)
    } else {
        CreateRectRgn(area.left, area.top, area.right, area.bottom)
    };
    if region.is_null() {
        fill(dc, area, bottom);
        return;
    }
    let state = SaveDC(dc);
    if state != 0 {
        ExtSelectClipRgn(dc, region, RGN_AND);
        let vertex = |x, y, color: u32| TRIVERTEX {
            x,
            y,
            Red: ((color & 255) << 8) as u16,
            Green: (color & 0xff00) as u16,
            Blue: ((color >> 16) << 8) as u16,
            Alpha: 0,
        };
        let vertices = [
            vertex(area.left, area.top, top),
            vertex(area.right, area.bottom, bottom),
        ];
        let mesh = GRADIENT_RECT {
            UpperLeft: 0,
            LowerRight: 1,
        };
        GdiGradientFill(
            dc,
            vertices.as_ptr(),
            2,
            (&mesh as *const GRADIENT_RECT).cast(),
            1,
            GRADIENT_FILL_RECT_V,
        );
        RestoreDC(dc, state);
    } else {
        fill(dc, area, bottom);
    }
    DeleteObject(region);
}

unsafe fn draw_text(dc: HDC, a: RECT, text: &str, font: HFONT, color: Color, flags: u32) {
    draw_wide(dc, a, &wide(text), font, color, flags);
}
unsafe fn draw_wide(dc: HDC, mut a: RECT, text: &[u16], font: HFONT, color: Color, flags: u32) {
    let old = SelectObject(dc, font);
    let mode = SetBkMode(dc, TRANSPARENT as i32);
    let previous_color = SetTextColor(dc, color);
    DrawTextW(dc, text.as_ptr(), -1, &mut a, flags | DT_NOPREFIX);
    SetBkMode(dc, mode);
    SetTextColor(dc, previous_color);
    if !old.is_null() {
        SelectObject(dc, old);
    }
}
