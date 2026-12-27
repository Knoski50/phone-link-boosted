use super::*;
use std::ffi::c_void;

unsafe extern "C" {
    fn mobsync_presenter_create() -> *mut c_void;
    fn mobsync_presenter_destroy(handle: *mut c_void);
    fn mobsync_presenter_draw(
        handle: *mut c_void,
        dc: HDC,
        dirty: *const RECT,
        pixels: *const u8,
        width: u32,
        height: u32,
        stride: u32,
    ) -> i32;
}

pub(super) struct Presenter {
    requested: bool,
    handle: *mut c_void,
}
impl Presenter {
    pub(super) fn new(requested: bool) -> Self {
        Self {
            requested,
            handle: ptr::null_mut(),
        }
    }

    pub(super) fn retry(&mut self, requested: bool) {
        self.requested = requested;
    }

    pub(super) unsafe fn draw(
        &mut self,
        dc: HDC,
        rect: &RECT,
        pixels: *const u8,
        size: (i32, i32),
    ) -> bool {
        if !self.requested
            || pixels.is_null()
            || rect.right <= rect.left
            || rect.bottom <= rect.top
            || rect.left < 0
            || rect.top < 0
            || rect.right > size.0
            || rect.bottom > size.1
        {
            return false;
        }
        if self.handle.is_null() {
            self.handle = mobsync_presenter_create();
        }
        GdiFlush();
        let ok = !self.handle.is_null()
            && mobsync_presenter_draw(
                self.handle,
                dc,
                rect,
                pixels,
                size.0 as u32,
                size.1 as u32,
                (size.0 * 4) as u32,
            ) != 0;
        if !ok {
            self.requested = false;
        }
        ok
    }
}
impl Drop for Presenter {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                mobsync_presenter_destroy(self.handle);
            }
        }
    }
}
