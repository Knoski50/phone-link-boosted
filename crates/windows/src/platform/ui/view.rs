use super::*;
use std::time::Instant;
use windows_sys::Win32::{
    Graphics::Dwm::DwmGetColorizationColor,
    UI::{
        Controls::WM_MOUSELEAVE,
        Shell::{DefSubclassProc, SetWindowSubclass},
    },
};

pub(super) const TITLE: i32 = 46;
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
    handle: HWND,
}
enum Item {
    Text(RECT, String, usize, Ink, bool),
    Surface(RECT, bool),
    Badge(RECT, String),
    Rule(RECT),
    Meter(RECT, u16, f32),
    Phone(RECT, bool),
    DropZone(RECT),
}

#[derive(Default)]
pub(super) struct Visual {
    items: Vec<Item>,
    actions: Vec<Action>,
    fonts: [HFONT; 5],
    font_dpi: i32,
    aside: i32,
    body: i32,
    slider_area: Option<RECT>,
    dismiss_region: Option<RECT>,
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

pub(super) struct FrameStore {
    dc: HDC,
    image: HBITMAP,
    previous: HGDIOBJ,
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
            size: (0, 0),
            gradient: [0; 128],
            gradient_key: None,
        }
    }
}

impl FrameStore {
    unsafe fn canvas(&mut self, screen: HDC, w: i32, h: i32) -> HDC {
        if self.size != (w, h) {
            self.release();
            self.dc = CreateCompatibleDC(screen);
            self.image = CreateCompatibleBitmap(screen, w, h);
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
    pub(super) fn value(&self) -> f32 {
        let t = (self.started.elapsed().as_secs_f32() * 1000.0 / self.milliseconds as f32).min(1.0);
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

struct Layout {
    v: Visual,
    x: i32,
    y: i32,
    w: i32,
}
impl Layout {
    fn text(&mut self, area: RECT, value: impl Into<String>, size: usize, ink: Ink, fixed: bool) {
        self.v
            .items
            .push(Item::Text(area, value.into(), size, ink, fixed));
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
            handle: ptr::null_mut(),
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

impl App {
    pub(super) fn px(&self, value: i32) -> i32 {
        value * self.dpi / 96
    }
    fn physical(&self, area: RECT, fixed: bool) -> RECT {
        let a = if fixed {
            area
        } else {
            shift(area, -self.scroll)
        };
        RECT {
            left: self.px(a.left),
            top: self.px(a.top),
            right: self.px(a.right),
            bottom: self.px(a.bottom),
        }
    }

    pub(super) fn base_theme(&self) -> Theme {
        let dark = match self.config.theme {
            settings::ThemeMode::System => self.system_dark,
            settings::ThemeMode::Dark => true,
            settings::ThemeMode::Light => false,
        };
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

    pub(super) unsafe fn rebuild(&mut self) {
        let mut client = RECT::default();
        GetClientRect(self.hwnd, &mut client);
        if client.right <= 0 || client.bottom <= 0 || IsIconic(self.hwnd) != 0 {
            return;
        }
        let width = client.right * 96 / self.dpi;
        self.height = client.bottom * 96 / self.dpi;
        let mut layout = self.layout(width, self.height);
        self.extent = layout.y;
        self.scroll = self.scroll.clamp(0, (self.extent - self.height).max(0));
        let scroll = SCROLLINFO {
            cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
            fMask: SIF_RANGE | SIF_PAGE | SIF_POS,
            nMin: 0,
            nMax: self.extent - TITLE - 1,
            nPage: (self.height - TITLE).max(0) as u32,
            nPos: self.scroll,
            nTrackPos: 0,
        };
        SetScrollInfo(self.hwnd, SB_VERT, &scroll, 1);
        let mut updated = RECT::default();
        GetClientRect(self.hwnd, &mut updated);
        if updated.right != client.right {
            PostMessageW(self.hwnd, WM_SIZE, 0, 0);
        }

        let instance = GetModuleHandleW(ptr::null());
        let focus = GetFocus();
        let focus_id = self
            .visual
            .actions
            .iter()
            .find(|a| a.handle == focus)
            .map(|a| a.id);
        if self.visual.font_dpi == self.dpi {
            std::mem::swap(&mut layout.v.fonts, &mut self.visual.fonts);
        } else {
            for (slot, (size, weight)) in [(13, 400), (15, 500), (19, 600), (31, 600), (19, 400)]
                .into_iter()
                .enumerate()
            {
                layout.v.fonts[slot] = CreateFontW(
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
                    0,
                    wide(if slot == 4 {
                        "Segoe UI Symbol"
                    } else {
                        "Segoe UI"
                    })
                    .as_ptr(),
                );
            }
        }
        layout.v.font_dpi = self.dpi;
        for a in &mut layout.v.actions {
            let area = self.physical(a.area, a.fixed);
            let visible = (a.fixed || area.top >= self.px(TITLE)) && area.bottom <= client.bottom;
            if let Some(old) = self
                .visual
                .actions
                .iter_mut()
                .find(|old| old.id == a.id && !old.handle.is_null())
            {
                a.handle = std::mem::replace(&mut old.handle, ptr::null_mut());
                if old.label != a.label {
                    SetWindowTextW(a.handle, wide(&a.label).as_ptr());
                }
            } else if visible {
                a.handle = CreateWindowExW(
                    0,
                    wide("BUTTON").as_ptr(),
                    wide(&a.label).as_ptr(),
                    WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32,
                    0,
                    0,
                    1,
                    1,
                    self.hwnd,
                    a.id as usize as HMENU,
                    instance,
                    ptr::null(),
                );
                if !a.handle.is_null() {
                    SetWindowSubclass(a.handle, Some(action_proc), 1, 0);
                }
            }
            if !a.handle.is_null() {
                SetWindowPos(
                    a.handle,
                    ptr::null_mut(),
                    area.left,
                    area.top,
                    area.right - area.left,
                    area.bottom - area.top,
                    SWP_NOZORDER
                        | SWP_NOACTIVATE
                        | if visible {
                            SWP_SHOWWINDOW
                        } else {
                            SWP_HIDEWINDOW
                        },
                );
                if visible && focus_id == Some(a.id) {
                    SetFocus(a.handle);
                }
            }
        }
        self.visual = layout.v;
        self.place_slider(instance, client.bottom);
        self.redraw();
    }

    unsafe fn place_slider(&mut self, instance: HINSTANCE, bottom: i32) {
        use windows_sys::Win32::UI::Controls::*;
        let position = self.visual.slider_area.map(|r| self.physical(r, false));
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
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }

    pub(super) unsafe fn redraw(&self) {
        if IsWindowVisible(self.hwnd) != 0 && IsIconic(self.hwnd) == 0 {
            RedrawWindow(
                self.hwnd,
                ptr::null(),
                ptr::null_mut(),
                RDW_INVALIDATE | RDW_ALLCHILDREN,
            );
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
        let t = self.colors();
        let dc = self.frame.canvas(screen, c.right, c.bottom);
        self.frame.background(dc, c, t);
        fill(
            dc,
            rect(0, 0, self.px(self.visual.aside), c.bottom),
            t.sidebar,
        );
        if self.visual.body > self.visual.aside {
            fill(
                dc,
                rect(
                    self.px(self.visual.aside),
                    self.px(TITLE),
                    self.px(self.visual.body - self.visual.aside),
                    c.bottom,
                ),
                mix(t.base, t.sidebar, 0.54),
            );
        }
        let clip = SaveDC(dc);
        IntersectClipRect(dc, 0, self.px(TITLE), c.right, c.bottom);
        let motion =
            (6.0 * (1.0 - self.animation_value())).round() as i32 * i32::from(self.page_motion);
        for item in &self.visual.items {
            if !matches!(item, Item::Text(_, _, _, _, true)) {
                self.draw_item(dc, item, t, motion, c.bottom);
            }
        }
        RestoreDC(dc, clip);
        fill(
            dc,
            rect(0, 0, c.right, self.px(TITLE)),
            mix(t.base, t.sidebar, 0.6),
        );
        fill(dc, rect(0, self.px(TITLE) - 1, c.right, 1), t.stroke);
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
        for item in &self.visual.items {
            if matches!(item, Item::Text(_, _, _, _, true)) {
                self.draw_item(dc, item, t, 0, c.bottom);
            }
        }
        for action in self.visual.actions.iter().filter(|a| a.active && a.fixed) {
            let a = self.physical(action.area, true);
            let from = self.indicator_from(action.id, action.area.top);
            let y = (from as f32 + (action.area.top - from) as f32 * self.animation_value()).round()
                as i32;
            let position = a.left - self.px(4);
            let marker = rect(position, self.px(y + 9), self.px(3).max(1), self.px(18));
            round(dc, marker, t.accent, t.accent, self.px(3));
        }
        if dc != screen {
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
            | Item::DropZone(a) => (*a, false),
        };
        let fading = self
            .visual
            .dismiss_region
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
            Item::Text(_, label, size, ink, _) => draw_text(
                dc,
                a,
                label,
                self.visual.fonts[*size],
                match ink {
                    Ink::Text => t.text,
                    Ink::Muted => t.muted,
                    Ink::Accent => t.accent,
                },
                DT_LEFT | DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS,
            ),
            Item::Surface(..) => round(dc, a, t.surface, t.surface, self.px(17)),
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
                    self.visual.fonts[1],
                    t.accent,
                    DT_SINGLELINE | DT_CENTER | DT_VCENTER | DT_END_ELLIPSIS,
                );
            }
            Item::Phone(_, connected_demo) => {
                round(dc, a, t.tint, t.tint, self.px(22));
                let device = rect(
                    a.left + self.px(26),
                    a.top + self.px(17),
                    self.px(45),
                    self.px(92),
                );
                round(dc, device, t.surface, t.accent, self.px(13));
                round(
                    dc,
                    rect(
                        device.left + self.px(16),
                        device.top + self.px(5),
                        self.px(14),
                        self.px(3),
                    ),
                    t.accent,
                    t.accent,
                    self.px(3),
                );
                draw_text(
                    dc,
                    device,
                    if *connected_demo { "▰" } else { "○" },
                    self.visual.fonts[4],
                    t.accent,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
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
        for item in &self.visual.items {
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
            .visual
            .actions
            .iter()
            .find(|a| a.handle == draw.hwndItem)
        else {
            return false;
        };
        let t = self.colors();
        let base = self.action_base(a, t);
        fill(draw.hDC, draw.rcItem, base);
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
            Style::Caption => mix(t.base, t.sidebar, 0.6),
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
        let base = self.action_base(a, t);
        let hot = if a.id == CAP_CLOSE {
            rgb(169, 45, 58)
        } else {
            t.raised
        };
        let selected = if a.active || matches!(a.style, Style::Primary) {
            t.tint
        } else if matches!(a.style, Style::Plain | Style::Choice) {
            t.surface
        } else {
            base
        };
        let color = if a.active || matches!(a.style, Style::Primary) {
            t.accent
        } else {
            t.text
        };
        let fill_color = mix(selected, hot, if pressed { 0.9 } else { hover * 0.8 });
        if let Style::Switch(on) = a.style {
            let y = area.top + (area.bottom - area.top - self.px(20)) / 2;
            let track = rect(area.left + self.px(4), y, self.px(43), self.px(20));
            let value = self.switch_value(a.id, on);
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
                self.visual.fonts[4],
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
                self.visual.fonts[1],
                color,
                DT_VCENTER
                    | DT_SINGLELINE
                    | DT_END_ELLIPSIS
                    | if nav { DT_LEFT } else { DT_CENTER },
            );
        }
    }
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
unsafe fn draw_text(dc: HDC, mut a: RECT, text: &str, font: HFONT, color: Color, flags: u32) {
    let old = SelectObject(dc, font);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, color);
    let text = wide(text);
    DrawTextW(dc, text.as_ptr(), -1, &mut a, flags | DT_NOPREFIX);
    if !old.is_null() {
        SelectObject(dc, old);
    }
}
