//! The few things that only Windows itself can do: its language, the clipboard shared with
//! other programs, and opening a web page or a text file.

use polyonga_core::Lang;

/// Clipboard texts above this size are left alone.
const MAX_TEXT: usize = 64 * 1024 * 1024;

/// Keeps the clipboard of the interface equal to the one of Windows.
#[derive(Default)]
pub struct Clipboard {
    seen: u32,
}

impl Clipboard {
    /// Text that another program copied since the last call.
    pub fn changed(&mut self) -> Option<String> {
        let number = native::clipboard_number();
        if number == self.seen {
            return None;
        }
        // Another program can hold it for a moment; the next frame tries again.
        let text = native::read_clipboard()?;
        self.seen = number;
        text
    }

    pub fn write(&mut self, text: &str) {
        if !native::write_clipboard(text) {
            polyonga_core::log::write("the clipboard is in use by another program");
        }
        self.seen = native::clipboard_number();
    }
}

/// Language for the first start.
pub fn language() -> Lang {
    native::language()
}

/// Date and time where the user is.
pub struct LocalTime {
    /// Year, month and day.
    pub date: [u16; 3],
    pub hour: u16,
    pub minute: u16,
}

pub fn local_time(unix: u64) -> LocalTime {
    native::local_time(unix)
}

/// Opens an `https` address in the browser of the user.
pub fn open_url(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("only secure web addresses can be opened".into());
    }
    if native::open(url) { Ok(()) } else { Err(format!("could not open {url}")) }
}

/// Opens a text file in the simple editor of the system.
pub fn edit_text(path: &std::path::Path) -> Result<(), String> {
    let program = if cfg!(windows) { "notepad.exe" } else { "xdg-open" };
    let result = std::process::Command::new(program).arg(path).spawn();
    result.map(drop).map_err(|e| format!("could not open {}: {e}", path.display()))
}

#[cfg(windows)]
mod native {
    use super::{LocalTime, MAX_TEXT};
    use polyonga_core::Lang;
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    type Handle = *mut c_void;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetClipboardSequenceNumber() -> u32;
        fn OpenClipboard(owner: Handle) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn GetClipboardData(format: u32) -> Handle;
        fn SetClipboardData(format: u32, data: Handle) -> Handle;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
        fn FileTimeToSystemTime(time: *const u64, utc: *mut [u16; 8]) -> i32;
        fn SystemTimeToTzSpecificLocalTime(zone: *const c_void, utc: *const [u16; 8], local: *mut [u16; 8]) -> i32;
        fn GlobalAlloc(flags: u32, bytes: usize) -> Handle;
        fn GlobalFree(memory: Handle) -> Handle;
        fn GlobalLock(memory: Handle) -> *mut c_void;
        fn GlobalUnlock(memory: Handle) -> i32;
        fn GlobalSize(memory: Handle) -> usize;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            window: Handle,
            verb: *const u16,
            file: *const u16,
            parameters: *const u16,
            folder: *const u16,
            show: i32,
        ) -> isize;
    }

    const UNICODE_TEXT: u32 = 13;
    const MOVEABLE: u32 = 2;
    const TURKISH: u16 = 0x1f;

    /// Closes the clipboard again, whatever happens in between.
    struct Open;

    impl Open {
        fn new() -> Option<Self> {
            // SAFETY: no owner window is needed; `drop` closes what was opened here.
            (unsafe { OpenClipboard(null_mut()) } != 0).then_some(Self)
        }
    }

    impl Drop for Open {
        fn drop(&mut self) {
            // SAFETY: this thread opened the clipboard in `new`.
            unsafe { CloseClipboard() };
        }
    }

    pub fn clipboard_number() -> u32 {
        // SAFETY: takes no arguments and has no requirements.
        unsafe { GetClipboardSequenceNumber() }
    }

    /// `None` while another program uses the clipboard, `Some(None)` when it holds no text.
    pub fn read_clipboard() -> Option<Option<String>> {
        let _open = Open::new()?;
        // SAFETY: the memory belongs to the clipboard and stays valid while it is open. It
        // is only read between lock and unlock, and never past its size.
        unsafe {
            let memory = GetClipboardData(UNICODE_TEXT);
            if memory.is_null() {
                return Some(None);
            }
            let bytes = GlobalSize(memory);
            let start = GlobalLock(memory).cast::<u16>();
            if start.is_null() {
                return Some(None);
            }
            let text = (bytes <= MAX_TEXT).then(|| {
                let units = std::slice::from_raw_parts(start, bytes / 2);
                let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
                String::from_utf16_lossy(&units[..end])
            });
            GlobalUnlock(memory);
            Some(text)
        }
    }

    pub fn write_clipboard(text: &str) -> bool {
        let units = wide(text);
        let Some(_open) = Open::new() else { return false };
        // SAFETY: the new memory is large enough for all units. It belongs to the clipboard
        // after SetClipboardData succeeded and is freed here otherwise.
        unsafe {
            let memory = GlobalAlloc(MOVEABLE, units.len() * 2);
            if memory.is_null() {
                return false;
            }
            let start = GlobalLock(memory).cast::<u16>();
            if start.is_null() {
                GlobalFree(memory);
                return false;
            }
            std::ptr::copy_nonoverlapping(units.as_ptr(), start, units.len());
            GlobalUnlock(memory);
            EmptyClipboard();
            if SetClipboardData(UNICODE_TEXT, memory).is_null() {
                GlobalFree(memory);
                return false;
            }
        }
        true
    }

    pub fn language() -> Lang {
        // SAFETY: takes no arguments and has no requirements.
        let id = unsafe { GetUserDefaultUILanguage() };
        // The lower ten bits are the language, the rest is the country.
        if id & 0x3ff == TURKISH { Lang::Tr } else { Lang::En }
    }

    pub fn local_time(unix: u64) -> LocalTime {
        // Windows counts steps of 100 ns since the year 1601.
        let time = (unix + 11_644_473_600) * 10_000_000;
        let (mut utc, mut local) = ([0; 8], [0; 8]);
        // SAFETY: FILETIME is 8 bytes and SYSTEMTIME eight 16-bit numbers; all pointers are
        // valid during the calls, and no zone means the current one.
        let is_known = unsafe {
            FileTimeToSystemTime(&time, &mut utc) != 0 && SystemTimeToTzSpecificLocalTime(null(), &utc, &mut local) != 0
        };
        let [year, month, _, day, hour, minute, ..] = if is_known { local } else { utc };
        LocalTime { date: [year, month, day], hour, minute }
    }

    pub fn open(url: &str) -> bool {
        let (verb, url) = (wide("open"), wide(url));
        // SAFETY: both texts end with zero and live until the call returns.
        unsafe { ShellExecuteW(null_mut(), verb.as_ptr(), url.as_ptr(), null(), null(), 1) > 32 }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }
}

/// Other systems keep copied text inside of the program.
#[cfg(not(windows))]
mod native {
    use super::LocalTime;
    use polyonga_core::Lang;

    /// Without the time zone, which the standard library does not know.
    pub fn local_time(unix: u64) -> LocalTime {
        let day = u16::try_from(unix / 86_400).unwrap_or(0);
        LocalTime { date: [0, 0, day], hour: (unix / 3600 % 24) as u16, minute: (unix / 60 % 60) as u16 }
    }

    pub fn clipboard_number() -> u32 {
        0
    }

    pub fn read_clipboard() -> Option<Option<String>> {
        Some(None)
    }

    pub fn write_clipboard(_text: &str) -> bool {
        true
    }

    pub fn language() -> Lang {
        let is_turkish = std::env::var("LANG").is_ok_and(|l| l.starts_with("tr"));
        if is_turkish { Lang::Tr } else { Lang::En }
    }

    pub fn open(url: &str) -> bool {
        let program = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        std::process::Command::new(program).arg(url).spawn().is_ok()
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::Clipboard;

    /// Replaces the clipboard, so it only runs when it is asked for.
    #[test]
    #[ignore = "changes the clipboard"]
    fn shares_texts() {
        let (mut one, mut other) = (Clipboard::default(), Clipboard::default());
        let text = "{\"name\": \"\u{11f}\u{15f}\u{131}\u{1f3e0}\"}\nline";
        one.write(text);
        assert_eq!(one.changed(), None, "its own text is no news");
        assert_eq!(other.changed().as_deref(), Some(text));
        assert_eq!(other.changed(), None);
        other.write("");
        assert_eq!(one.changed().as_deref(), Some(""));
    }

    #[test]
    fn only_opens_secure_pages() {
        assert!(super::open_url("file:///C:/Windows").is_err());
        assert!(super::open_url("calc.exe").is_err());
    }
}
