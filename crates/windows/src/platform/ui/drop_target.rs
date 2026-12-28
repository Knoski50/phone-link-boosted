use super::*;
use std::{ffi::c_void, os::windows::ffi::OsStringExt};
use windows_sys::{
    core::GUID,
    Win32::System::{
        Com::{DVASPECT_CONTENT, FORMATETC, STGMEDIUM, TYMED_HGLOBAL},
        Ole::{OleInitialize, OleUninitialize, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop},
    },
};

const COPY: u32 = 1;
const IID_UNKNOWN: GUID = GUID::from_u128(0x00000000_0000_0000_c000_000000000046);
const IID_TARGET: GUID = GUID::from_u128(0x00000122_0000_0000_c000_000000000046);

#[repr(C)]
struct Target {
    table: *const Table,
    refs: std::cell::Cell<u32>,
    hwnd: HWND,
    accepts: bool,
}

#[repr(C)]
struct Table {
    query: unsafe extern "system" fn(*mut Target, *const GUID, *mut *mut c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut Target) -> u32,
    release: unsafe extern "system" fn(*mut Target) -> u32,
    enter: unsafe extern "system" fn(*mut Target, *mut c_void, u32, POINT, *mut u32) -> i32,
    over: unsafe extern "system" fn(*mut Target, u32, POINT, *mut u32) -> i32,
    leave: unsafe extern "system" fn(*mut Target) -> i32,
    drop: unsafe extern "system" fn(*mut Target, *mut c_void, u32, POINT, *mut u32) -> i32,
}

static TABLE: Table = Table {
    query,
    add_ref,
    release,
    enter,
    over,
    leave,
    drop,
};

unsafe extern "system" fn query(this: *mut Target, iid: *const GUID, out: *mut *mut c_void) -> i32 {
    if out.is_null() || iid.is_null() {
        return 0x80004003u32 as i32;
    }
    let iid = &*iid;
    let matches = |expected: &GUID| {
        iid.data1 == expected.data1
            && iid.data2 == expected.data2
            && iid.data3 == expected.data3
            && iid.data4 == expected.data4
    };
    if matches(&IID_UNKNOWN) || matches(&IID_TARGET) {
        *out = this.cast();
        add_ref(this);
        0
    } else {
        *out = ptr::null_mut();
        0x80004002u32 as i32
    }
}
unsafe extern "system" fn add_ref(this: *mut Target) -> u32 {
    let refs = &(*this).refs;
    let count = refs.get() + 1;
    refs.set(count);
    count
}
unsafe extern "system" fn release(this: *mut Target) -> u32 {
    let refs = &(*this).refs;
    let count = refs.get() - 1;
    refs.set(count);
    if count == 0 {
        drop_box(this);
    }
    count
}
unsafe fn drop_box(this: *mut Target) {
    std::mem::drop(Box::from_raw(this));
}

fn format() -> FORMATETC {
    FORMATETC {
        cfFormat: 15,
        ptd: ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT,
        lindex: -1,
        tymed: TYMED_HGLOBAL as u32,
    }
}
unsafe fn method(object: *mut c_void, index: usize) -> *const c_void {
    let table = *(object as *const *const *const c_void);
    *table.add(index)
}
unsafe extern "system" fn enter(
    this: *mut Target,
    data: *mut c_void,
    _: u32,
    _: POINT,
    effect: *mut u32,
) -> i32 {
    if data.is_null() || effect.is_null() {
        return 0x80004003u32 as i32;
    }
    let query: unsafe extern "system" fn(*mut c_void, *const FORMATETC) -> i32 =
        std::mem::transmute(method(data, 5));
    (*this).accepts = query(data, &format()) == 0 && (*effect & COPY) != 0;
    *effect = if (*this).accepts { COPY } else { 0 };
    PostMessageW((*this).hwnd, DRAG_STATE, usize::from((*this).accepts), 0);
    0
}
unsafe extern "system" fn over(this: *mut Target, _: u32, _: POINT, effect: *mut u32) -> i32 {
    *effect &= if (*this).accepts { COPY } else { 0 };
    0
}
unsafe extern "system" fn leave(this: *mut Target) -> i32 {
    (*this).accepts = false;
    PostMessageW((*this).hwnd, DRAG_STATE, 0, 0);
    0
}
unsafe extern "system" fn drop(
    this: *mut Target,
    data: *mut c_void,
    _: u32,
    _: POINT,
    effect: *mut u32,
) -> i32 {
    if data.is_null() || effect.is_null() {
        return 0x80004003u32 as i32;
    }
    let accepted = (*this).accepts && (*effect & COPY) != 0;
    leave(this);
    *effect = 0;
    if !accepted {
        return 0;
    }
    let get: unsafe extern "system" fn(*mut c_void, *const FORMATETC, *mut STGMEDIUM) -> i32 =
        std::mem::transmute(method(data, 3));
    let mut medium: STGMEDIUM = std::mem::zeroed();
    if get(data, &format(), &mut medium) < 0 {
        return 0;
    }
    let mut paths = Vec::new();
    if medium.tymed == TYMED_HGLOBAL as u32 {
        let drop = medium.u.hGlobal as HDROP;
        let count = DragQueryFileW(drop, u32::MAX, ptr::null_mut(), 0);
        for index in 0..count.min(64) {
            let len = DragQueryFileW(drop, index, ptr::null_mut(), 0).min(32_767);
            let mut buffer = vec![0; len as usize + 1];
            let size = DragQueryFileW(drop, index, buffer.as_mut_ptr(), buffer.len() as u32);
            if size > 0 && size <= len {
                paths.push(PathBuf::from(std::ffi::OsString::from_wide(
                    &buffer[..size as usize],
                )));
            }
        }
    }
    ReleaseStgMedium(&mut medium);
    if !paths.is_empty() {
        // Synchronous delivery keeps the bounded path vector owned by this call.
        SendMessageW(
            (*this).hwnd,
            WM_DROPFILES,
            (&mut paths as *mut Vec<PathBuf>) as usize,
            1,
        );
        if paths.is_empty() {
            *effect = COPY;
        }
    }
    0
}

pub(super) unsafe fn register(hwnd: HWND, controller: HWND) -> bool {
    if OleInitialize(ptr::null()) < 0 {
        return false;
    }
    let target = Box::into_raw(Box::new(Target {
        table: &TABLE,
        refs: std::cell::Cell::new(1),
        hwnd: controller,
        accepts: false,
    }));
    let status = RegisterDragDrop(hwnd, target.cast());
    release(target);
    if status < 0 {
        OleUninitialize();
        false
    } else {
        true
    }
}

pub(super) unsafe fn unregister(hwnd: HWND) {
    RevokeDragDrop(hwnd);
    OleUninitialize();
}
