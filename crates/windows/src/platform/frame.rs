use super::*;
use windows_sys::Win32::{Graphics::Dwm::*, UI::Controls::MARGINS};

unsafe fn attribute<T>(window: HWND, id: i32, value: &T) {
    DwmSetWindowAttribute(
        window,
        id as u32,
        (value as *const T).cast(),
        std::mem::size_of::<T>() as u32,
    );
}

/// Keep the native resizable window and let DWM supply elevation and corners.
pub unsafe fn apply(window: HWND, dark: bool) {
    attribute(window, DWMWA_NCRENDERING_POLICY, &DWMNCRP_ENABLED);
    attribute(window, DWMWA_USE_IMMERSIVE_DARK_MODE, &(dark as i32));
    attribute(window, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND);
    appearance(window, dark, GetForegroundWindow() == window);
    let margins = MARGINS {
        cxLeftWidth: 0,
        cxRightWidth: 0,
        cyTopHeight: 0,
        cyBottomHeight: i32::from(IsZoomed(window) == 0),
    };
    DwmExtendFrameIntoClientArea(window, &margins);
}

/// The compositor owns the physical edge, including its active and inactive colors.
pub unsafe fn appearance(window: HWND, dark: bool, active: bool) {
    let color: u32 = match (dark, active) {
        (true, true) => 0x002a2725,
        (true, false) => 0x00232120,
        (false, true) => 0x00e6e3e1,
        (false, false) => 0x00eeeae8,
    };
    attribute(window, DWMWA_BORDER_COLOR, &color);
}
