//! Shared helpers: RAII handles, errors, UTF-16/WTF-8 strings, time.

use std::io;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, ERROR_NOT_ENOUGH_MEMORY, HANDLE, INVALID_HANDLE_VALUE, WIN32_ERROR};

pub struct Handle(pub HANDLE);
unsafe impl Send for Handle {}
unsafe impl Sync for Handle {}
impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_invalid() && self.0 != INVALID_HANDLE_VALUE {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// An error that Windows itself can describe, in the user's language.
pub fn os(e: WIN32_ERROR) -> io::Error {
    io::Error::from_raw_os_error(e.0 as i32)
}
/// HRESULTs of the form 0x8007xxxx turn back into the original Win32 code; others keep their own value.
pub fn win<T>(r: windows::core::Result<T>) -> io::Result<T> {
    r.map_err(|e| {
        let c = e.code().0;
        io::Error::from_raw_os_error(if c as u32 >> 16 == 0x8007 { c & 0xFFFF } else { c })
    })
}

/// Makes room for `n` more items. The big tables use this (and `filled`, `listed`) so that running out of
/// memory is an ordinary error: a 32-bit process runs out of addresses long before the PC runs out of RAM.
pub fn room<T>(v: &mut Vec<T>, n: usize) -> io::Result<()> {
    v.try_reserve(n).map_err(|_| os(ERROR_NOT_ENOUGH_MEMORY))
}
pub fn filled<T: Clone>(x: T, n: usize) -> io::Result<Vec<T>> {
    listed(std::iter::repeat_n(x, n))
}
pub fn listed<T>(it: impl ExactSizeIterator<Item = T>) -> io::Result<Vec<T>> {
    let mut v = Vec::new();
    v.try_reserve_exact(it.len()).map_err(|_| os(ERROR_NOT_ENOUGH_MEMORY))?;
    v.extend(it);
    Ok(v)
}

/// The folder of Windows itself. Asks Windows and not the environment, because the elevated process uses this too.
pub fn windows_dir() -> String {
    let mut b = [0u16; 260];
    let n = unsafe { windows::Win32::System::SystemInformation::GetSystemWindowsDirectoryW(Some(&mut b)) } as usize;
    String::from_utf16_lossy(b.get(..n).unwrap_or(&[]))
}
/// The letter of the drive with Windows on it.
pub fn system_drive() -> u8 {
    windows_dir().bytes().next().unwrap_or(b'C').to_ascii_uppercase()
}

/// Zero-terminated UTF-16 that stays alive long enough to hand to an API.
pub struct WStr(pub Vec<u16>);
impl WStr {
    pub fn new(s: &str) -> Self {
        WStr(s.encode_utf16().chain(std::iter::once(0)).collect())
    }
    pub fn p(&self) -> PCWSTR {
        PCWSTR(self.0.as_ptr())
    }
}

/// UTF-16 (may hold lone surrogates, NTFS allows them) -> WTF-8.
pub fn wtf8_push(out: &mut Vec<u8>, w: &[u16]) {
    let mut i = 0;
    while i < w.len() {
        let c = w[i] as u32;
        i += 1;
        if c < 0x80 {
            out.push(c as u8);
        } else if c < 0x800 {
            out.extend_from_slice(&[0xC0 | (c >> 6) as u8, 0x80 | (c & 63) as u8]);
        } else if (0xD800..0xDC00).contains(&c) && i < w.len() && (0xDC00..0xE000).contains(&(w[i] as u32)) {
            let v = 0x10000 + ((c - 0xD800) << 10) + (w[i] as u32 - 0xDC00);
            i += 1;
            out.extend_from_slice(&[
                0xF0 | (v >> 18) as u8,
                0x80 | (v >> 12 & 63) as u8,
                0x80 | (v >> 6 & 63) as u8,
                0x80 | (v & 63) as u8,
            ]);
        } else {
            out.extend_from_slice(&[0xE0 | (c >> 12) as u8, 0x80 | (c >> 6 & 63) as u8, 0x80 | (c & 63) as u8]);
        }
    }
}

/// Decodes the WTF-8 character at `i` as (code point, byte count). Broken data gives U+FFFD and 1 byte.
#[inline]
pub fn wtf8_char(b: &[u8], i: usize) -> (u32, usize) {
    let g = |k: usize| b.get(i + k).map_or(0, |x| (*x & 63) as u32);
    let c = b[i] as u32;
    if c < 0x80 {
        (c, 1)
    } else if c < 0xC0 {
        (0xFFFD, 1)
    } else if c < 0xE0 {
        ((c & 31) << 6 | g(1), 2)
    } else if c < 0xF0 {
        ((c & 15) << 12 | g(1) << 6 | g(2), 3)
    } else {
        ((c & 7) << 18 | g(1) << 12 | g(2) << 6 | g(3), 4)
    }
}

pub fn wtf8_to_wide(b: &[u8], out: &mut Vec<u16>) {
    let mut i = 0;
    while i < b.len() {
        let (c, n) = wtf8_char(b, i);
        i += n;
        if c < 0x10000 {
            out.push(c as u16);
        } else {
            let v = c - 0x10000;
            out.push(0xD800 + (v >> 10 & 0x3FF) as u16);
            out.push(0xDC00 + (v & 0x3FF) as u16);
        }
    }
}

/// Seconds from 1601 (FILETIME) to 1980-01-01.
const EPOCH_1980: u64 = 11_960_006_400;
/// FILETIME -> seconds since 1980 (31 bits, enough until 2048).
pub fn ft_to_secs(ft: u64) -> u32 {
    (ft / 10_000_000).saturating_sub(EPOCH_1980).min(0x7FFF_FFFF) as u32
}
pub fn secs_to_ft(s: u32) -> u64 {
    (s as u64 + EPOCH_1980) * 10_000_000
}

/// Background work (reading drives, building the index) gives way to whatever the user is running.
pub fn calm() {
    use windows::Win32::System::Threading::*;
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST);
    }
}
/// Back to normal, for the short moments when the window may be waiting for this thread.
pub fn uncalm() {
    use windows::Win32::System::Threading::*;
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_NORMAL);
    }
}
