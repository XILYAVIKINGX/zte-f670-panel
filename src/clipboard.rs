// Чтение текста из буфера обмена Windows (для пункта «Вставить» в меню поля).

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;

    #[link(name = "user32")]
    extern "system" {
        fn OpenClipboard(hwnd: *mut c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn GetClipboardData(format: u32) -> *mut c_void;
        fn IsClipboardFormatAvailable(format: u32) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalLock(h: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(h: *mut c_void) -> i32;
    }

    pub fn read() -> Option<String> {
        const CF_UNICODETEXT: u32 = 13;
        unsafe {
            if IsClipboardFormatAvailable(CF_UNICODETEXT) == 0 {
                return None;
            }
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return None;
            }
            let mut out: Option<String> = None;
            let h = GetClipboardData(CF_UNICODETEXT);
            if !h.is_null() {
                let p = GlobalLock(h) as *const u16;
                if !p.is_null() {
                    let mut len = 0usize;
                    while len < 1_000_000 && *p.add(len) != 0 {
                        len += 1;
                    }
                    let slice = std::slice::from_raw_parts(p, len);
                    out = Some(String::from_utf16_lossy(slice));
                    GlobalUnlock(h);
                }
            }
            CloseClipboard();
            if let Some(ref s) = out {
                if s.is_empty() {
                    return None;
                }
            }
            out
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn read() -> Option<String> {
        None
    }
}

pub fn read() -> Option<String> {
    imp::read()
}
