//! Search syntax, close to what users of Everything know:
//!   words with spaces between = AND     a|b = OR     !a = NOT     "with spaces"     * ? wildcards
//!   with \ or / = search in the whole path     d: = only on drive D
//!   ext:jpg;png  size:>10mb  size:1mb..5mb  dm:today  dm:>2026-12-01  path:abc  file:  folder:
//!   pic: video: audio: doc: zip: exe:

use crate::fold::*;
use crate::index::Index;
use crate::simd::{self, Needle};
use crate::util::ft_to_secs;
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_IDATE, LOCALE_RETURN_NUMBER};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Time::{SystemTimeToFileTime, TzSpecificLocalTimeToSystemTime};

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Opts {
    pub case: bool,
    pub marks: bool,
}

pub struct Sub {
    pub n: Needle,
    /// Also compared with the original name (match case) or with the one that keeps accents.
    exact: Option<Vec<u8>>,
    marks: Option<Vec<u8>>,
}

pub struct Wild {
    pub pat: Vec<u8>,
    /// Longest literal piece of the pattern, for fast filtering. Has \0 at the start or end if it is tied to
    /// the start or end of the name.
    pub lit: Option<Needle>,
    /// A match of `lit` is enough.
    pub lit_only: bool,
}

pub struct PathPat {
    /// Split at `\`, folded.
    pub comps: Vec<Vec<u8>>,
    pub whole: Needle,
    pub one: Option<Sub>,
}

pub enum Term {
    Sub(Sub),
    Wild(Wild),
    Ext(Vec<Vec<u8>>),
    Path(PathPat),
    Size(u64, u64),
    Date(u32, u32),
    Dir(bool),
    All(Vec<Term>),
}

pub struct Alt {
    pub neg: bool,
    pub term: Term,
}

#[derive(Default)]
pub struct Query {
    /// All groups must match; within a group, any one.
    pub groups: Vec<Vec<Alt>>,
    /// The pieces to highlight in the name column.
    pub marks: Vec<Vec<u8>>,
}

pub const PIC: &str = "jpg;jpeg;png;gif;bmp;webp;heic;avif;svg;ico;tif;tiff;psd;ai;raw;cr2;nef;arw;dng;jfif;tga;dds";
pub const VIDEO: &str = "mp4;mkv;avi;mov;wmv;flv;webm;m4v;mpg;mpeg;ts;m2ts;3gp;vob;ogv;rmvb;srt";
pub const AUDIO: &str = "mp3;wav;flac;m4a;aac;ogg;opus;wma;mid;midi;ape;aiff;amr";
pub const DOC: &str = "doc;docx;xls;xlsx;ppt;pptx;pdf;txt;md;csv;rtf;odt;ods;odp;epub;xlsm;html;htm;log";
pub const ZIP: &str = "zip;rar;7z;tar;gz;bz2;xz;zst;iso;cab;tgz;jar;apk;lz4";
pub const EXE: &str = "exe;msi;bat;cmd;ps1;com;scr;lnk;msix;appx";

impl Term {
    /// Depends on the name only, not on place or size.
    pub fn by_name(&self) -> bool {
        matches!(self, Term::Sub(_) | Term::Wild(_) | Term::Ext(_))
    }
    pub fn name_match(&self, name: &[u8], tmp: &mut Vec<u8>) -> bool {
        match self {
            Term::Sub(s) => s.name_match(name, tmp),
            Term::Wild(w) => {
                tmp.clear();
                fold_into(name, tmp);
                glob(&w.pat, tmp)
            }
            Term::Ext(list) => match name.iter().rposition(|c| *c == b'.') {
                Some(i) => list.iter().any(|e| name[i + 1..].eq_ignore_ascii_case(e)),
                None => false,
            },
            _ => false,
        }
    }
}

impl Sub {
    fn new(text: &str, o: Opts, hist: &[u32; 256]) -> Option<Sub> {
        Some(Sub {
            n: Needle::new(&fold(text.as_bytes()), hist)?,
            exact: o.case.then(|| text.as_bytes().to_vec()),
            marks: o.marks.then(|| lower_nfc(text.as_bytes())),
        })
    }
    pub fn name_match(&self, name: &[u8], tmp: &mut Vec<u8>) -> bool {
        let hit = if name.is_ascii() {
            self.n.find(name).is_some()
        } else {
            tmp.clear();
            fold_into(name, tmp);
            self.n.find(tmp).is_some()
        };
        hit && self.verify(name)
    }
    pub fn needs_verify(&self) -> bool {
        self.exact.is_some() || self.marks.is_some()
    }
    pub fn verify(&self, name: &[u8]) -> bool {
        let has = |h: &[u8], n: &[u8]| h.windows(n.len()).any(|w| w == n);
        self.exact.as_ref().is_none_or(|e| has(name, e)) && self.marks.as_ref().is_none_or(|m| has(&lower_nfc(name), m))
    }
}

/// `*` = anything, `?` = exactly one character. Matches the whole name.
pub fn glob(p: &[u8], s: &[u8]) -> bool {
    let (mut i, mut j, mut star) = (0, 0, None);
    while j < s.len() {
        if i < p.len() && p[i] == b'*' {
            star = Some((i, j));
            i += 1;
        } else if i < p.len() && p[i] == b'?' {
            i += 1;
            j += char_len(s, j);
        } else if i < p.len() && p[i] == s[j] {
            i += 1;
            j += 1;
        } else if let Some((si, sj)) = star {
            i = si + 1;
            j = sj + 1;
            star = Some((si, j));
        } else {
            return false;
        }
    }
    p[i..].iter().all(|c| *c == b'*')
}

fn wild(text: &str, hist: &[u32; 256]) -> Wild {
    let pat = fold(text.as_bytes());
    let mut z = vec![0u8];
    z.extend_from_slice(&pat);
    z.push(0);
    let lit = z.split(|c| *c == b'*' || *c == b'?').max_by_key(|s| s.iter().filter(|c| **c != 0).count()).unwrap();
    let stars = pat.iter().filter(|c| **c == b'*').count();
    let lit_only = !pat.contains(&b'?') && z.len() == lit.len() + stars;
    let lit = if lit.iter().all(|c| *c == 0) { None } else { Needle::new(lit, hist) };
    Wild { pat, lit_only: lit_only && lit.is_some(), lit }
}

struct Tok {
    neg: bool,
    text: String,
    /// Number of bytes before the first quote (the part that may be a "function:").
    free: usize,
    quoted: bool,
    /// How many "function:" have been taken off the front.
    depth: u8,
}

fn tokens(s: &str) -> Vec<Option<Tok>> {
    let mut out = Vec::new();
    let new = || Tok { neg: false, text: String::new(), free: 0, quoted: false, depth: 0 };
    let mut cur = new();
    let mut inq = false;
    let mut flush = |cur: &mut Tok| {
        let t = std::mem::replace(cur, new());
        if !t.text.is_empty() {
            out.push(Some(t));
        }
    };
    let mut ors = Vec::new();
    let mut count = 0usize;
    for c in s.chars() {
        match c {
            '"' => {
                if !cur.quoted {
                    cur.free = cur.text.len();
                }
                cur.quoted = true;
                inq = !inq;
            }
            // The last one is the space of Chinese and Japanese keyboards.
            c if c.is_whitespace() && !inq => {
                count += !cur.text.is_empty() as usize;
                flush(&mut cur);
            }
            '|' if !inq => {
                count += !cur.text.is_empty() as usize;
                flush(&mut cur);
                ors.push(count);
            }
            '!' if !inq && cur.text.is_empty() && !cur.quoted => cur.neg = true,
            _ => cur.text.push(c),
        }
    }
    count += !cur.text.is_empty() as usize;
    flush(&mut cur);
    let _ = count;
    // Put the ORs (None) in their places.
    for i in ors.into_iter().rev() {
        out.insert(i, None);
    }
    for t in out.iter_mut().flatten() {
        if !t.quoted {
            t.free = t.text.len();
        }
    }
    out
}

impl Query {
    pub fn parse(s: &str, o: Opts, hist: &[u32; 256]) -> Query {
        let mut q = Query::default();
        let mut joined = false; // the next item joins the previous group with OR
        for t in tokens(s) {
            let Some(t) = t else {
                joined = !q.groups.is_empty();
                continue;
            };
            let mut terms = term(&t, o, hist, &mut q.marks);
            if terms.is_empty() {
                continue;
            }
            if terms.len() > 1 && !joined && !t.neg {
                q.groups.extend(terms.into_iter().map(|term| vec![Alt { neg: false, term }]));
                continue;
            }
            let term = if terms.len() == 1 { terms.pop().unwrap() } else { Term::All(terms) };
            let a = Alt { neg: t.neg, term };
            if joined {
                q.groups.last_mut().unwrap().push(a);
            } else {
                q.groups.push(vec![a]);
            }
            joined = false;
        }
        q
    }

    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    /// Checks a single entry, slowly but without any preparation. Used to tell whether a change concerns
    /// the results on screen.
    pub fn matches(&self, x: &Index, id: u32, tmp: &mut Vec<u8>) -> bool {
        self.groups.iter().all(|g| g.iter().any(|a| slow(&a.term, x, id, tmp) != a.neg))
    }
}

fn slow(t: &Term, x: &Index, id: u32, tmp: &mut Vec<u8>) -> bool {
    match t {
        Term::Path(p) => p.whole.find(&fold(&x.full_path(id))).is_some(),
        Term::Size(a, b) => !x.is_dir(id) && (*a..=*b).contains(&x.size(id)),
        Term::Date(a, b) => (*a..=*b).contains(&x.mtime(id)),
        Term::Dir(d) => x.is_dir(id) == *d,
        Term::All(v) => v.iter().all(|t| slow(t, x, id, tmp)),
        t => t.name_match(x.name(id), tmp),
    }
}

fn exts(s: &str) -> Term {
    let v = s.split([';', ',']).map(|e| e.trim().trim_start_matches('.').to_lowercase().into_bytes());
    Term::Ext(v.filter(|e| !e.is_empty()).collect())
}

fn term(t: &Tok, o: Opts, hist: &[u32; 256], marks: &mut Vec<Vec<u8>>) -> Vec<Term> {
    let text = &t.text;
    if t.depth > 8 {
        return vec![Term::Ext(vec![])]; // matches nothing; a pasted "a:a:a:..." must not use up the stack
    }
    if let Some(i) = text[..t.free].find(':').filter(|i| *i > 1) {
        let arg = &text[i + 1..];
        let rest = |marks: &mut Vec<Vec<u8>>| {
            let r = Tok { neg: false, text: arg.to_string(), free: t.free - i - 1, quoted: t.quoted, depth: t.depth + 1 };
            if arg.is_empty() { vec![] } else { term(&r, o, hist, marks) }
        };
        let with = |first: Vec<Term>, mut more: Vec<Term>| {
            let mut v = first;
            v.append(&mut more);
            v
        };
        let kind = |list: &str, marks: &mut Vec<Vec<u8>>| with(vec![exts(list), Term::Dir(false)], rest(marks));
        match text[..i].to_ascii_lowercase().as_str() {
            "ext" => {
                let e = exts(arg);
                let empty = matches!(&e, Term::Ext(v) if v.is_empty());
                return if empty { vec![] } else { vec![e, Term::Dir(false)] };
            }
            "size" => return size_range(arg).map(|(a, b)| Term::Size(a, b)).into_iter().collect(),
            "dm" | "date" | "datemodified" => return date_range(arg).map(|(a, b)| Term::Date(a, b)).into_iter().collect(),
            "file" | "files" => return with(vec![Term::Dir(false)], rest(marks)),
            "folder" | "folders" => return with(vec![Term::Dir(true)], rest(marks)),
            "path" => return path(arg, hist).into_iter().collect(),
            "pic" => return kind(PIC, marks),
            "video" => return kind(VIDEO, marks),
            "audio" => return kind(AUDIO, marks),
            "doc" => return kind(DOC, marks),
            "zip" => return kind(ZIP, marks),
            "exe" => return kind(EXE, marks),
            _ => {}
        }
    }
    let b = text.as_bytes();
    let drive = b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic();
    if drive && b.len() > 2 && b[2] != b'\\' && b[2] != b'/' {
        // "d:abc" = on drive D, with abc in the name
        let mut v: Vec<Term> = path(&format!("{}\\", &text[..2]), hist).into_iter().collect();
        let r = Tok { neg: false, text: text[2..].into(), free: t.free.saturating_sub(2), quoted: t.quoted, depth: t.depth + 1 };
        v.extend(term(&r, o, hist, marks));
        return v;
    }
    if drive && b.len() == 2 {
        return path(&format!("{text}\\"), hist).into_iter().collect();
    }
    let star = !t.quoted && text.contains(['*', '?']);
    if text.contains(['\\', '/']) {
        let s = text.replace('/', "\\");
        if !star {
            if let Some(last) = s.rsplit('\\').next().filter(|l| !l.is_empty()) {
                marks.push(fold(last.as_bytes()));
            }
            return path(&s, hist).into_iter().collect();
        }
        // With wildcards: the folder part becomes pieces that must occur, the name part is matched as a pattern.
        let (dir, name) = s.split_at(s.rfind('\\').unwrap() + 1);
        let mut v: Vec<Term> =
            dir.split(['*', '?']).filter(|p| !p.trim_matches('\\').is_empty()).filter_map(|p| path(p, hist)).collect();
        if !name.is_empty() && name != "*" {
            v.push(Term::Wild(wild(name, hist)));
        }
        return v;
    }
    if star {
        for p in text.split(['*', '?']).filter(|p| !p.is_empty()) {
            marks.push(fold(p.as_bytes()));
        }
        return vec![Term::Wild(wild(text, hist))];
    }
    match Sub::new(text, o, hist) {
        Some(s) => {
            if !t.neg {
                marks.push(s.n.bytes().to_vec());
            }
            vec![Term::Sub(s)]
        }
        // Only combining marks: as if nothing was typed. Too long: no file can match.
        None if fold(text.as_bytes()).is_empty() => vec![],
        None => vec![Term::Ext(vec![])],
    }
}

fn path(s: &str, hist: &[u32; 256]) -> Option<Term> {
    let f = fold(s.replace('/', "\\").as_bytes());
    let mut comps: Vec<Vec<u8>> = f.split(|c| *c == b'\\').map(|c| c.to_vec()).collect();
    if comps.len() > 32 {
        comps.drain(..comps.len() - 32);
    }
    // Longer than any name can be, so nothing matches.
    if comps.iter().any(|c| c.len() > simd::MAX - 2) {
        return Some(Term::Ext(vec![]));
    }
    let one = if comps.len() == 1 { Some(Sub::new(s, Opts::default(), hist)?) } else { None };
    Some(Term::Path(PathPat { whole: Needle::any(&f, hist)?, comps, one }))
}

// ---------------------------------------------------------------- sizes and dates

/// Turns "a..b", ">x", ">=x", "<x", "<=x", "x" into a closed range. `f` gives the [first, last] of one value.
fn range<T: Copy + PartialOrd>(s: &str, min: T, max: T, dec: fn(T) -> T, inc: fn(T) -> T, f: &dyn Fn(&str) -> Option<(T, T)>) -> Option<(T, T)> {
    if let Some((a, b)) = s.split_once("..") {
        let a = if a.is_empty() { min } else { f(a)?.0 };
        let b = if b.is_empty() { max } else { f(b)?.1 };
        return Some((a, b));
    }
    for (op, n) in [(">=", 2), ("<=", 2), (">", 1), ("<", 1)] {
        if let Some(r) = s.strip_prefix(op) {
            let (a, b) = f(r)?;
            return Some(match (op.as_bytes()[0], n) {
                (b'>', 2) => (a, max),
                (b'<', 2) => (min, b),
                (b'>', _) => (inc(b), max),
                _ => (min, dec(a)),
            });
        }
    }
    f(s)
}

fn size_range(s: &str) -> Option<(u64, u64)> {
    let one = |s: &str| {
        let s = s.trim().to_ascii_lowercase();
        let i = s.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).unwrap_or(s.len());
        let v: f64 = s[..i].replace(',', ".").parse().ok()?;
        let u = match s[i..].trim_end_matches('b') {
            "" => 1.0,
            "k" => 1024.0,
            "m" => 1048576.0,
            "g" => 1073741824.0,
            "t" => 1099511627776.0,
            _ => return None,
        };
        let a = (v * u) as u64;
        Some((a, a))
    };
    // A plain "size:5mb": allow half a unit of error, or hardly anything would match.
    if !s.starts_with(['<', '>']) && !s.contains("..") {
        let (a, _) = one(s)?;
        let slack = if a >= 1 << 30 { 50 << 20 } else if a >= 1 << 20 { 512 << 10 } else if a >= 1024 { 512 } else { 0 };
        return Some((a.saturating_sub(slack), a.saturating_add(slack)));
    }
    range(s, 0, u64::MAX, |x| x.saturating_sub(1), |x| x.saturating_add(1), &one)
}

/// Local date at 0:00 -> seconds since 1980.
fn day(y: i32, m: i32, d: i32) -> Option<u32> {
    let (y, m) = (y + (m - 1).div_euclid(12), (m - 1).rem_euclid(12) + 1);
    let st = SYSTEMTIME { wYear: y.clamp(1980, 2047) as u16, wMonth: m as u16, wDay: 1, ..Default::default() };
    let (mut utc, mut ft) = (SYSTEMTIME::default(), FILETIME::default());
    unsafe {
        TzSpecificLocalTimeToSystemTime(None, &st, &mut utc).ok()?;
        SystemTimeToFileTime(&utc, &mut ft).ok()?;
    }
    let base = ft_to_secs((ft.dwHighDateTime as u64) << 32 | ft.dwLowDateTime as u64);
    // Days are added as seconds, so "today - 7" needs no care at the start of a month.
    Some((base as i64 + (d as i64 - 1) * 86400).max(0) as u32)
}

/// Whether the user's region writes 12/31/2026 and not 31/12/2026.
fn month_first() -> bool {
    let mut v = [0u16; 2];
    unsafe { GetLocaleInfoEx(None, LOCALE_IDATE | LOCALE_RETURN_NUMBER, Some(&mut v)) > 0 && v[0] == 0 }
}

fn date_range(s: &str) -> Option<(u32, u32)> {
    let now = unsafe { GetLocalTime() };
    let (y, m, d, wd) = (now.wYear as i32, now.wMonth as i32, now.wDay as i32, now.wDayOfWeek as i32);
    let monday = d - (wd + 6) % 7;
    let one = |s: &str| -> Option<(u32, u32)> {
        let s = s.trim().to_lowercase();
        let (a, b) = match s.as_str() {
            "today" | "homnay" => (day(y, m, d)?, day(y, m, d + 1)?),
            "yesterday" | "homqua" => (day(y, m, d - 1)?, day(y, m, d)?),
            "thisweek" | "tuannay" => (day(y, m, monday)?, day(y, m, monday + 7)?),
            "lastweek" | "tuantruoc" => (day(y, m, monday - 7)?, day(y, m, monday)?),
            "thismonth" | "thangnay" => (day(y, m, 1)?, day(y, m + 1, 1)?),
            "lastmonth" | "thangtruoc" => (day(y, m - 1, 1)?, day(y, m, 1)?),
            "thisyear" | "namnay" => (day(y, 1, 1)?, day(y + 1, 1, 1)?),
            "lastyear" | "namtruoc" => (day(y - 1, 1, 1)?, day(y, 1, 1)?),
            _ => {
                if let Some(n) = s.strip_suffix('d').and_then(|n| n.parse::<i32>().ok()).filter(|n| (1..10000).contains(n)) {
                    (day(y, m, d - n + 1)?, day(y, m, d + 1)?) // 7d = the last 7 days
                } else {
                    let p: Vec<i32> = s.split(['-', '/', '.']).map(|x| x.parse().ok()).collect::<Option<_>>()?;
                    let ok = |y: i32, m: i32, d: i32| (1901..10000).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d);
                    let one = |y, m, d| Some((day(y, m, d)?, day(y, m, d + 1)?));
                    match p[..] {
                        [y] if ok(y, 1, 1) => (day(y, 1, 1)?, day(y + 1, 1, 1)?),
                        [y, m] | [m, y] if ok(y, m, 1) => (day(y, m, 1)?, day(y, m + 1, 1)?),
                        [y, m, d] if ok(y, m, d) => one(y, m, d)?,
                        // As the region writes it, or the other way round if only that is a date.
                        [m, d, y] if ok(y, m, d) && (month_first() || !ok(y, d, m)) => one(y, m, d)?,
                        [d, m, y] if ok(y, m, d) => one(y, m, d)?,
                        _ => return None,
                    }
                }
            }
        };
        Some((a, b.saturating_sub(1)))
    };
    range(s, 0, u32::MAX, |x| x.saturating_sub(1), |x| x.saturating_add(1), &one)
}

#[cfg(test)]
mod tests {
    use super::*;
    const H: [u32; 256] = [1; 256];
    fn hit(q: &str, name: &str) -> bool {
        hit_o(q, name, Opts::default())
    }
    fn hit_o(q: &str, name: &str, o: Opts) -> bool {
        let q = Query::parse(q, o, &H);
        let mut t = vec![];
        q.groups.iter().all(|g| g.iter().any(|a| a.term.name_match(name.as_bytes(), &mut t) != a.neg))
    }
    #[test]
    fn syntax() {
        assert!(hit("tai lieu", "Tài_Liệu mật.docx"));
        assert!(hit("TÀI", "tai.txt"));
        assert!(!hit("tai !mat", "tài mật"));
        assert!(hit("jpg|png anh", "ảnh.PNG"));
        assert!(hit("jpg | png anh", "ảnh.PNG"));
        assert!(!hit("jpg|png anh", "ảnh.gif"));
        assert!(hit("\"a b\"", "xa by"));
        assert!(!hit("\"a b\"", "a_b"));
        assert!(hit("*.rs", "main.rs") && !hit("*.rs", "main.rsx"));
        assert!(hit("m?in*", "main.rs") && !hit("m?in", "main.rs"));
        assert!(hit("ảnh?.png", "anhố.png"));
        assert!(hit("\"a*b\"", "xa*b") && !hit("\"a*b\"", "axb"));
        assert!(hit("abc |", "abc") && !hit("abc |", "x"));
        assert!(hit("", "x") && hit("!", "x") && hit("|", "x") && hit("size:", "x"));
        let (c, m) = (Opts { case: true, marks: false }, Opts { case: false, marks: true });
        assert!(hit_o("Main", "Main.rs", c) && !hit_o("main", "Main.rs", c));
        assert!(hit_o("TÀI", "tài", m) && !hit_o("tai", "tài", m) && !hit_o("tài", "tai", m));
    }
    #[test]
    fn globs() {
        for (p, s, r) in [("*", "", true), ("a*b*c", "aXbYc", true), ("a*b*c", "aXbY", false), ("**a", "a", true), ("?", "", false)] {
            assert_eq!(glob(p.as_bytes(), s.as_bytes()), r, "{p} {s}");
        }
    }
    #[test]
    fn ranges() {
        assert_eq!(size_range(">10mb"), Some(((10 << 20) + 1, u64::MAX)));
        assert_eq!(size_range("<=1k"), Some((0, 1024)));
        assert_eq!(size_range("1mb..2mb"), Some((1 << 20, 2 << 20)));
        assert_eq!(size_range("1.5gb..").unwrap().0, 3 << 29);
        assert_eq!(size_range("abc"), None);
        let (a, b) = date_range("2026-12").unwrap();
        assert_eq!(b - a + 1, 31 * 86400);
        for s in ["31/12/2026", "12/31/2026", "31.12.2026", "2026/12/31"] {
            assert_eq!(date_range(s), date_range("2026-12-31"), "{s}");
        }
        assert_eq!(date_range("12/2026"), date_range("2026-12"));
        for s in ["2026-13", "0/12/2026", "13/13/2026", "2026-1-2147483647", "2147483647", "1-2-3-4", "-"] {
            assert_eq!(date_range(s), None, "{s}");
        }
        assert_eq!(size_range("99999999999tb").unwrap().1, u64::MAX);
        let w = date_range("7d").unwrap();
        assert_eq!(w.1 - w.0 + 1, 7 * 86400);
        assert!(date_range(">2026-12-31").unwrap().0 > b);
        assert_eq!(date_range("x"), None);
    }
    /// A pasted path longer than any name must not turn into "no condition", which would show every file.
    #[test]
    fn long_text() {
        let long = "x".repeat(5000);
        for q in [long.clone(), format!("C:\\{long}"), format!("path:{long}"), format!("*{long}"), "c:".repeat(5000), "file:".repeat(3000)] {
            let q = Query::parse(&q, Opts::default(), &H);
            assert!(!q.is_empty());
        }
        let deep = format!("C:\\{}", "folder\\".repeat(200));
        let q = Query::parse(&deep, Opts::default(), &H);
        assert!(matches!(&q.groups[0][0].term, Term::Path(p) if p.whole.find(deep.to_lowercase().as_bytes()) == Some(0)));
        // The longest name that NTFS allows.
        let name = "ế".repeat(255);
        assert!(hit(&name, &name) && hit(&format!("{name}*"), &name));
        assert!(hit("a\u{3000}b", "b a"));
    }
    #[test]
    fn junk_never_panics() {
        let parts = ["a", "ế", "\u{301}", ":", "c:", "file:", "!", "|", "\"", " ", "\\", "/", "*", "?", "..", ">", "<=", "size:", "dm:", "path:", "ext:", "9", "9999999999", "-", "tb", "d", ".", "日", "😀"];
        let (mut x, mut tmp) = (2463534242u64, vec![]);
        for _ in 0..60_000 {
            let mut s = String::new();
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let mut r = x;
            for _ in 0..1 + x % 9 {
                s += parts[(r >> 8) as usize % parts.len()];
                r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407).rotate_left(23);
            }
            let o = Opts { case: x & 256 != 0, marks: x & 512 != 0 };
            let q = Query::parse(&s, o, &H);
            q.groups.iter().flatten().for_each(|a| _ = a.term.name_match("Aế日9.d".as_bytes(), &mut tmp));
        }
    }
}
