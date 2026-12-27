use sha2::{Digest, Sha256};
use windows_sys::Win32::{
    Foundation::HWND,
    System::{
        DataExchange::*,
        Memory::{GlobalLock, GlobalSize, GlobalUnlock},
    },
};

#[derive(Default)]
pub struct Monitor {
    previous: Option<[u8; 32]>,
    applied_remote: Option<[u8; 32]>,
}

impl Monitor {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub unsafe fn observe(&mut self, window: HWND, filter: bool) -> bool {
        if OpenClipboard(window) == 0 {
            return false;
        }
        let next = read_fingerprint(filter);
        CloseClipboard();
        let Some(next) = next else {
            return false;
        };
        let duplicate = self.previous.replace(next) == Some(next);
        let echoed = self.applied_remote.take() == Some(next);
        !duplicate && !echoed
    }
}

unsafe fn read_fingerprint(filter: bool) -> Option<[u8; 32]> {
    if filter
        && [
            "ExcludeClipboardContentFromMonitorProcessing",
            "CanIncludeInClipboardHistory",
            "CanUploadToCloudClipboard",
        ]
        .into_iter()
        .any(|name| {
            let format = RegisterClipboardFormatW(super::wide(name).as_ptr());
            format != 0 && IsClipboardFormatAvailable(format) != 0
        })
    {
        return None;
    }
    let handle = GetClipboardData(13); // CF_UNICODETEXT
    if handle.is_null() {
        return None;
    }
    let size = GlobalSize(handle);
    if size == 0 || size > mobsync_protocol::MAX_CLIPBOARD * 2 + 2 {
        return None;
    }
    let ptr = GlobalLock(handle);
    if ptr.is_null() {
        return None;
    }
    let bytes = std::slice::from_raw_parts(ptr.cast::<u8>(), size);
    let mut text = bytes.chunks_exact(2);
    let length = text.by_ref().take_while(|pair| *pair != [0, 0]).count() * 2;
    let result =
        (length != 0 && length + 2 <= size).then(|| Sha256::digest(&bytes[..length]).into());
    GlobalUnlock(handle);
    result
}
