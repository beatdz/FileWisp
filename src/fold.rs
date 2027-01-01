//! Folding: drops case, accents and other differences in how the same letter can be typed, so that "resume" finds
//! "Résumé", "ελλαδα" finds "ΕΛΛΆΔΑ" and "ｶﾞｲﾄﾞ" finds "ガイド". Works one character at a time, so the folded text of
//! a name is the folded text of its pieces put together.

#[path = "fold_table.rs"]
mod table;
use crate::util::wtf8_char;
use std::cmp::Ordering;

#[inline]
fn fold_cp(c: u32, out: &mut Vec<u8>) {
    match c {
        0..=0x7F => out.push((c as u8).to_ascii_lowercase()),
        // Hangul syllables fall apart into letters, so a syllable matches while it is still being typed.
        0xAC00..=0xD7A3 => {
            let s = c - 0xAC00;
            push_cp(out, 0x1100 + s / 588);
            push_cp(out, 0x1161 + s % 588 / 28);
            if s % 28 > 0 {
                push_cp(out, 0x11A7 + s % 28);
            }
        }
        0..=0x1FFFF => match table::PAGES[table::INDEX[(c >> 8) as usize] as usize][(c & 255) as usize] {
            0 => push_cp(out, lower_cp(c)),
            1 => {}
            x if x >= 0xE000 => table::LONG[(x - 0xE000) as usize].iter().for_each(|x| push_cp(out, *x as u32)),
            x => push_cp(out, x as u32),
        },
        _ => push_cp(out, c),
    }
}

/// Length of the folded character at `j`: a Hangul syllable or a voiced Kana counts as one.
pub fn char_len(s: &[u8], j: usize) -> usize {
    let mut n = wtf8_char(s, j).1;
    while j + n < s.len() {
        let (c, m) = wtf8_char(s, j + n);
        if !matches!(c, 0x1160..=0x11FF | 0x3099 | 0x309A) {
            break;
        }
        n += m;
    }
    n
}

fn lower_cp(c: u32) -> u32 {
    char::from_u32(c).and_then(|ch| ch.to_lowercase().next()).map_or(c, |l| l as u32)
}

pub fn push_cp(out: &mut Vec<u8>, c: u32) {
    if c < 0x80 {
        out.push(c as u8);
    } else if c < 0x800 {
        out.extend_from_slice(&[0xC0 | (c >> 6) as u8, 0x80 | (c & 63) as u8]);
    } else if c < 0x10000 {
        out.extend_from_slice(&[0xE0 | (c >> 12) as u8, 0x80 | (c >> 6 & 63) as u8, 0x80 | (c & 63) as u8]);
    } else {
        let t = |s: u32| 0x80 | (c >> s & 63) as u8;
        out.extend_from_slice(&[0xF0 | (c >> 18) as u8, t(12), t(6), t(0)]);
    }
}

pub fn fold_into(name: &[u8], out: &mut Vec<u8>) {
    let mut i = 0;
    while i < name.len() {
        let (c, n) = wtf8_char(name, i);
        i += n;
        fold_cp(c, out);
    }
}

pub fn fold(name: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(name.len());
    fold_into(name, &mut v);
    v
}

/// First 8 bytes after folding, big-endian: comparing the numbers gives the name order.
pub fn key8(name: &[u8]) -> u64 {
    let mut k = [0u8; 8];
    let head = &name[..name.len().min(8)];
    if head.is_ascii() {
        for (d, s) in k.iter_mut().zip(head) {
            *d = s.to_ascii_lowercase();
        }
    } else {
        // Folding can drop characters, so look further than the first 8 original bytes.
        let f = fold(name);
        let n = f.len().min(8);
        k[..n].copy_from_slice(&f[..n]);
    }
    u64::from_be_bytes(k)
}

/// Compares two names folded, ignoring the originals.
pub fn cmp_fold(a: &[u8], b: &[u8]) -> Ordering {
    let n = a.len().min(b.len());
    for i in 0..n {
        let (x, y) = (a[i], b[i]);
        if (x | y) >= 0x80 {
            return fold(&a[i..]).cmp(&fold(&b[i..]));
        }
        let (x, y) = (x.to_ascii_lowercase(), y.to_ascii_lowercase());
        if x != y {
            return x.cmp(&y);
        }
    }
    let (ra, rb) = (&a[n..], &b[n..]);
    if ra.is_ascii() && rb.is_ascii() {
        ra.len().cmp(&rb.len())
    } else {
        fold(ra).cmp(&fold(rb))
    }
}

/// Name order in the index: folded first, ties by the original.
pub fn cmp_names(a: &[u8], b: &[u8]) -> Ordering {
    cmp_fold(a, b).then_with(|| a.cmp(b))
}

/// Lowercase but with accents kept and composed (NFC). Used when "Match accents" is on.
pub fn lower_nfc(name: &[u8]) -> Vec<u8> {
    let src = nfc(name);
    let mut out = Vec::with_capacity(src.len());
    let mut i = 0;
    while i < src.len() {
        let (c, n) = wtf8_char(&src, i);
        i += n;
        push_cp(&mut out, lower_cp(c));
    }
    out
}

fn nfc(name: &[u8]) -> Vec<u8> {
    use windows::Win32::Globalization::{NormalizationC, NormalizeString};
    if name.is_ascii() {
        return name.to_vec();
    }
    let mut w = Vec::new();
    crate::util::wtf8_to_wide(name, &mut w);
    let mut o = vec![0u16; w.len() * 3 + 16];
    let n = unsafe { NormalizeString(NormalizationC, &w, Some(&mut o)) };
    if n <= 0 {
        return name.to_vec();
    }
    let mut v = Vec::new();
    crate::util::wtf8_push(&mut v, &o[..n as usize]);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vietnamese() {
        assert_eq!(fold("TÀI LIỆU Đường ưỡn".as_bytes()), b"tai lieu duong uon");
        assert_eq!(fold("Ta\u{300}i lie\u{323}\u{302}u".as_bytes()), b"tai lieu"); // NFD, as macOS writes it
        assert_eq!(lower_nfc("Ta\u{300}i".as_bytes()), "tài".as_bytes());
        assert_eq!(cmp_fold("Tài".as_bytes(), b"tai"), Ordering::Equal);
        assert_eq!(cmp_fold("Ta\u{300}i".as_bytes(), b"TAI"), Ordering::Equal);
        assert_eq!(cmp_fold(b"tai", "Ta\u{300}ij".as_bytes()), Ordering::Less);
        assert_eq!(cmp_fold(b"a", "a\u{300}".as_bytes()), Ordering::Equal);
        assert_eq!(key8("Ta\u{300}i lie\u{323}\u{302}u".as_bytes()), key8(b"tai lieu"));
    }
    /// Each pair is the same text typed or stored in two ways.
    #[test]
    fn all_scripts() {
        let nfd = |s: &str| {
            use windows::Win32::Globalization::{NormalizationD, NormalizeString};
            let (w, mut o) = (s.encode_utf16().collect::<Vec<_>>(), vec![0u16; 200]);
            let n = unsafe { NormalizeString(NormalizationD, &w, Some(&mut o)) };
            String::from_utf16(&o[..n as usize]).unwrap()
        };
        for (a, b) in [
            ("ΕΛΛΆΔΑ Οδός", "ελλαδα οδοσ"),
            ("Ёлка Йогурт їжак", "елка иогурт іжак"),
            ("Straße Ærø Œuvre Łódź İstanbul ılık", "strasse aero oeuvre lodz istanbul ilik"),
            ("مُحَمَّد إلى أحمد", "محمد الي احمد"),
            ("کتابی", "كتابي"),
            ("تقریر ۱۴۰۳ ٢٠٢٧", "تقرير 1403 2027"),
            ("שָׁלוֹם", "שלום"),
            ("क़लम २०२७", "कलम 2027"),
            ("বাড়ি", "বাডি"),
            ("ガイド ﾃﾞｰﾀ", "がいど でーた"),
            ("ＡＢＣ１２３\u{3000}ｘ", "abc123 x"),
            ("𝐅𝐫𝐞𝐞 ﬁle", "free file"),
            ("Screenshot 10.30\u{202F}AM it’s", "screenshot 10.30 am it's"),
            ("می\u{200C}خواهم", "ميخواهم"),
        ] {
            assert_eq!(String::from_utf8(fold(a.as_bytes())), String::from_utf8(fold(b.as_bytes())), "{a}");
            assert_eq!(fold(a.as_bytes()), fold(nfd(a).as_bytes()), "{a} as macOS writes it");
        }
        let has = |a: &str, b: &str| fold(a.as_bytes()).windows(fold(b.as_bytes()).len()).any(|w| w == fold(b.as_bytes()));
        assert!(has("한국어 문서", "한국") && has("한국어", "하") && has("한국어", "ㅎ") && has(&nfd("한국어 문서"), "문서"));
        // Different letters stay different.
        assert!(!has("かき", "がき") && !has("เอกสาร", "เอกสำร") && !has("कि", "की") && !has("中国", "中國"));
        // Folding twice changes nothing: the query and the names meet in one form.
        for c in (0x80..0x20000).filter_map(char::from_u32) {
            let f = fold(c.to_string().as_bytes());
            assert_eq!(fold(&f), f, "U+{:04X}", c as u32);
            assert!(f.len() <= 9 * c.len_utf16(), "U+{:04X}", c as u32); // simd::MAX counts on this
        }
    }
}
