//! Numbers, sizes and dates the way the user's Windows region writes them.

use crate::util::secs_to_ft;
use std::sync::{PoisonError, RwLock};
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::Globalization::*;
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

#[derive(Clone)]
struct Region {
    thousand: String,
    decimal: String,
    /// 12,34,567 as in India.
    lakh: bool,
}
static REGION: RwLock<Option<Region>> = RwLock::new(None);

pub fn locale(what: u32) -> String {
    let mut b = [0u16; 32];
    let n = unsafe { GetLocaleInfoEx(None, what, Some(&mut b)) };
    String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize])
}
/// Call when the user changes the region in Windows.
pub fn reload() {
    let or = |s: String, d: &str| if s.is_empty() { d.to_string() } else { s };
    let r = Region { thousand: or(locale(LOCALE_STHOUSAND), " "), decimal: or(locale(LOCALE_SDECIMAL), "."), lakh: locale(LOCALE_SGROUPING).starts_with("3;2") };
    *REGION.write().unwrap_or_else(PoisonError::into_inner) = Some(r);
}
fn region() -> Region {
    if let Some(r) = &*REGION.read().unwrap_or_else(PoisonError::into_inner) {
        return r.clone();
    }
    reload();
    region()
}

/// 13804495 -> "13,804,495"
pub fn group(n: u64) -> String {
    let r = region();
    split(n, &r.thousand, r.lakh)
}
fn split(n: u64, sep: &str, lakh: bool) -> String {
    let s = n.to_string();
    let mut o = String::with_capacity(s.len() * 2);
    for (i, c) in s.chars().enumerate() {
        let left = s.len() - i;
        if i > 0 && if lakh && left > 3 { (left - 3) % 2 == 0 } else { left % 3 == 0 } {
            o.push_str(sep);
        }
        o.push(c);
    }
    o
}

pub fn human(n: u64) -> String {
    size(n, &region().decimal)
}
fn size(n: u64, dot: &str) -> String {
    if n < 1024 {
        return format!("{n} B");
    }
    let (mut v, mut u) = (n as f64 / 1024.0, 0);
    while v >= 1000.0 && u < 3 {
        v /= 1024.0;
        u += 1;
    }
    let s = if v < 10.0 { format!("{v:.2}") } else if v < 100.0 { format!("{v:.1}") } else { format!("{v:.0}") };
    format!("{} {}", s.replace('.', dot), ["KB", "MB", "GB", "TB"][u])
}

fn local(secs: u32) -> Option<SYSTEMTIME> {
    if secs == 0 {
        return None;
    }
    let t = secs_to_ft(secs);
    let ft = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
    let (mut u, mut l) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        FileTimeToSystemTime(&ft, &mut u).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &u, &mut l).ok()?;
    }
    Some(l)
}
/// Short date and time.
pub fn date(secs: u32) -> String {
    let Some(l) = local(secs) else { return String::new() };
    let (mut d, mut t) = ([0u16; 64], [0u16; 64]);
    let (a, b) = unsafe { (GetDateFormatEx(None, DATE_SHORTDATE, Some(&l), None, Some(&mut d), None), GetTimeFormatEx(None, TIME_NOSECONDS, Some(&l), None, Some(&mut t))) };
    let s = |b: &[u16], n: i32| String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize]);
    format!("{} {}", s(&d, a), s(&t, b))
}
/// The same everywhere, for saved lists.
pub fn iso(secs: u32) -> String {
    local(secs).map_or(String::new(), |l| format!("{}-{:02}-{:02} {:02}:{:02}", l.wYear, l.wMonth, l.wDay, l.wHour, l.wMinute))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers() {
        assert_eq!(split(13804495, ",", false), "13,804,495");
        assert_eq!(split(13804495, ",", true), "1,38,04,495");
        assert_eq!([split(999, ".", false), split(1000, ".", true), split(0, ",", false)], ["999", "1.000", "0"]);
        assert_eq!([size(0, "."), size(1536, ","), size(1023 * 1024, "."), size(5 << 30, ".")], ["0 B", "1,50 KB", "1.00 MB", "5.00 GB"]);
    }
    #[test]
    fn dates() {
        assert_eq!(date(0), "");
        let s = iso(crate::util::ft_to_secs(132_223_104_000_000_000)); // 2020-01-01 00:00 UTC
        assert!(s.starts_with("2019-12-31") || s.starts_with("2020-01-01"), "{s}");
        assert!(!date(crate::util::ft_to_secs(132_223_104_000_000_000)).is_empty());
    }
}
