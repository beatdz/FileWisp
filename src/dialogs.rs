//! The questions and small windows of the program, built on `boxes`.

use crate::boxes::{ask, window_text, Card, Item, Line, Reply, Sign, Spec, CANCEL};
use crate::format::group;
use crate::lang::{self, t, tf, K, LANGS};
use crate::setup::VERSION;
use crate::theme::{glyph, Mode};
use crate::util::*;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SetWindowTextW;

/// Never translated, so that whoever ends up in a language they cannot read finds the way back.
pub const LANGUAGE: &str = "Language";
const REPO: &str = env!("CARGO_PKG_REPOSITORY");
const AUTHOR: &str = env!("CARGO_PKG_AUTHORS");

fn b(id: i32, k: K) -> (i32, String) {
    (id, t(k).into())
}
fn card(id: i32, sign: Sign, name: &str, note: &str) -> Card {
    Card { id, sign, name: name.into(), note: note.into() }
}
/// A menu label used as a window title.
fn title(k: K) -> String {
    t(k).trim_end_matches(['…', '.', ' ']).into()
}

pub fn tell(owner: Option<HWND>, mode: Mode, text: &str) {
    ask(owner, mode, Spec { text: text.into(), buttons: vec![b(1, K::b_ok)], ..Default::default() });
}
pub fn yes(owner: Option<HWND>, mode: Mode, head: String, text: String, ok: K) -> bool {
    ask(owner, mode, Spec { title: head, text, buttons: vec![b(1, ok), b(CANCEL, K::b_cancel)], ..Default::default() }).id == 1
}

/// Names what is about to go to the Recycle Bin. One wrong key must not be enough to move a whole list of results.
pub fn delete(owner: HWND, mode: Mode, paths: &[Vec<u16>]) -> bool {
    let mut v: Vec<String> = paths.iter().take(5).map(|p| String::from_utf16_lossy(&p[..p.len() - 1])).collect();
    if paths.len() > 5 {
        v.push("…".into());
    }
    if paths.len() > 1 {
        v.insert(0, tf(K::items, &[&group(paths.len() as u64)]));
    }
    yes(Some(owner), mode, t(K::k_delete).into(), v.join("\n"), K::b_ok)
}

pub enum Leave {
    Stay,
    Hide,
    Exit,
}
/// Asked before really exiting, so that one wrong click doesn't stop the program.
pub fn leave(owner: Option<HWND>, mode: Mode) -> Leave {
    let s = Spec {
        title: t(K::exit_title).into(),
        text: t(K::exit_text).into(),
        cards: vec![card(1, Sign::Icon(glyph::CLOCK), t(K::b_hide), ""), card(2, Sign::Icon(glyph::POWER), t(K::b_exit), "")],
        buttons: vec![b(CANCEL, K::b_cancel)],
        width: 380,
        ..Default::default()
    };
    match ask(owner, mode, s).id {
        1 => Leave::Hide,
        2 => Leave::Exit,
        _ => Leave::Stay,
    }
}

/// 1: install, 2: run once. The check box means start with Windows.
pub fn permission(owner: HWND, mode: Mode) -> Reply {
    let s = Spec {
        title: t(K::perm_title).into(),
        text: t(K::perm_text).into(),
        cards: vec![card(1, Sign::Icon(glyph::INSTALL), t(K::b_install), t(K::perm_install)), card(2, Sign::Icon(glyph::PLAY), t(K::b_once), t(K::perm_once))],
        checks: vec![(t(K::m_startup).into(), true)],
        buttons: vec![b(CANCEL, K::b_cancel)],
        width: 440,
        ..Default::default()
    };
    ask(Some(owner), mode, s)
}

/// The very first window: two common choices and the full list. Returns the chosen tag.
pub fn welcome(mode: Mode) -> Option<String> {
    loop {
        // Nobody can be expected to read the current language yet, so this window speaks two.
        let s = Spec {
            title: "Choose your language".into(),
            brand: "Chọn ngôn ngữ của bạn".into(),
            cards: vec![card(1, Sign::Vietnam, "Tiếng Việt", "Vietnamese"), card(2, Sign::Britain, "English", "Tiếng Anh"), card(3, Sign::Icon(glyph::GLOBE), "Other languages", "Ngôn ngữ khác")],
            ..Default::default()
        };
        match ask(None, mode, s).id {
            1 => return Some("vi".into()),
            2 => return Some("en".into()),
            3 => {
                if let Some(tag) = language(None, mode, lang::now().tag) {
                    return Some(tag);
                }
            }
            _ => return None,
        }
    }
}

/// Returns the chosen tag, empty for "same as Windows".
pub fn language(owner: Option<HWND>, mode: Mode, now: &str) -> Option<String> {
    let mut lines = vec![Line { text: t(K::lang_auto).into(), note: String::new(), words: format!("{}, Windows", t(K::lang_auto)) }];
    lines.extend(LANGS.iter().map(|l| {
        let note = l.search.split(',').next().filter(|n| *n != l.name).unwrap_or("").to_string();
        Line { text: l.name.into(), note, words: format!("{}, {}, {}", l.name, l.search, l.tag) }
    }));
    let at = LANGS.iter().position(|l| l.tag == now).map_or(0, |i| i + 1);
    let s = Spec { title: LANGUAGE.into(), list: Some((lines, at)), find: t(K::lang_find).into(), buttons: vec![b(1, K::b_ok), b(CANCEL, K::b_cancel)], width: 400, ..Default::default() };
    let r = ask(owner, mode, s);
    (r.id == 1).then(|| r.pick.checked_sub(1).map_or(String::new(), |i| LANGS[i].tag.into()))
}

/// Switches on top, further windows below. `id` is 1 for OK or the id of the chosen tile.
pub fn settings(owner: HWND, mode: Mode, name: K, checks: Vec<(String, bool)>, tiles: Vec<Item>) -> Reply {
    ask(Some(owner), mode, Spec { title: title(name), checks, tiles, buttons: vec![b(1, K::b_ok), b(CANCEL, K::b_cancel)], width: 420, ..Default::default() })
}

pub fn exclude(owner: HWND, mode: Mode, list: &[String]) -> Option<Vec<String>> {
    let s = Spec {
        title: title(K::m_exclude),
        text: t(K::exclude_text).into(),
        field: Some(list.iter().map(|l| format!("{l}\r\n")).collect()),
        side: Some((t(K::b_add).into(), add_folder)),
        buttons: vec![b(1, K::b_save), b(CANCEL, K::b_cancel)],
        width: 500,
        ..Default::default()
    };
    let r = ask(Some(owner), mode, s);
    (r.id == 1).then(|| clean(&r.text))
}
fn add_folder(dialog: HWND, field: HWND) {
    if let Some(p) = pick_folder(dialog) {
        let mut s = window_text(field).trim_end().to_string();
        if !s.is_empty() {
            s += "\r\n";
        }
        unsafe {
            let _ = SetWindowTextW(field, WStr::new(&(s + &p + "\r\n")).p());
        }
    }
}

/// A few everyday examples first; the complete list is behind "Advanced".
pub fn help(owner: HWND, mode: Mode) {
    const EASY: &[(&str, K)] = &[
        ("report 2026", K::h_all),
        ("resume", K::h_accent),
        ("jpg|png", K::h_or),
        ("d:", K::h_drive),
        ("", K::f_all),
        ("Enter", K::k_open),
        ("F2", K::k_rename),
        ("Del", K::k_delete),
        ("Esc", K::k_esc),
    ];
    const ALL: &[(&str, K)] = &[
        ("\"new year\"", K::h_phrase),
        ("!tmp", K::h_not),
        ("*.mp4   img?.png", K::h_wild),
        ("downloads\\music", K::h_path),
        ("ext:doc;docx", K::h_ext),
        ("size:>100mb   size:1mb..5mb", K::h_size),
        ("dm:today   dm:7d", K::h_date),
        ("file:   folder:", K::h_kind),
        ("pic: video: audio: doc: zip: exe:", K::h_type),
        ("", K::f_all),
        ("Ctrl+Enter", K::m_reveal),
        ("Ctrl+Shift+C", K::m_copy_path),
        ("Ctrl+S", K::m_export),
    ];
    let show = |name: K, v: &[(&str, K)], tiles: Vec<Item>| {
        let table = v.iter().map(|(a, k)| if a.is_empty() { Default::default() } else { (a.to_string(), t(*k).trim_end_matches('…').to_string()) }).collect();
        ask(Some(owner), mode, Spec { title: title(name), table, side: None, tiles, buttons: vec![b(1, K::b_close)], width: 400, ..Default::default() }).id
    };
    if show(K::m_help, EASY, vec![Item::new(2, glyph::TOOLS, t(K::m_advanced))]) == 2 {
        show(K::m_advanced, ALL, vec![]);
    }
}

/// Returns the address to open when the user picked one of the links.
pub fn about(owner: HWND, mode: Mode, count: usize, data: &std::path::Path) -> Option<&'static str> {
    let row = |k: K, v: &str| (t(k).to_string(), v.to_string());
    let s = Spec {
        title: "FileWisp".into(),
        brand: VERSION.into(),
        text: format!("{}\n{}\n{}", t(K::about_text), t(K::about_idea), t(K::about_ai)),
        table: vec![
            row(K::about_author, AUTHOR),
            row(K::about_source, REPO.trim_start_matches("https://")),
            row(K::about_license, "MIT / Unlicense"),
            row(K::about_credits, "Everything (voidtools) · Claude (Anthropic) · Rust · windows-rs · Unicode"),
        ],
        note: format!("{}\n{}\n{}", t(K::about_trans), tf(K::about_count, &[&group(count as u64)]), tf(K::about_data, &[&data.display().to_string()])),
        tiles: vec![Item::new(2, glyph::GLOBE, "GitHub"), Item::new(3, glyph::REPORT, t(K::about_report))],
        buttons: vec![b(1, K::b_close)],
        width: 500,
        ..Default::default()
    };
    match ask(Some(owner), mode, s).id {
        2 => Some(REPO),
        3 => Some(concat!(env!("CARGO_PKG_REPOSITORY"), "/issues")),
        _ => None,
    }
}

/// Drops empty lines, quotes, trailing slashes and repeats.
pub fn clean(t: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for l in t.lines() {
        let l = l.trim().trim_matches('"').replace('/', "\\");
        let l = l.trim_end_matches('\\').trim();
        if !l.is_empty() && !v.iter().any(|x| x.to_lowercase() == l.to_lowercase()) {
            v.push(l.into());
        }
    }
    v
}

fn pick_folder(owner: HWND) -> Option<String> {
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        d.Show(Some(owner)).ok()?;
        let p = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = String::from_utf16_lossy(p.as_wide());
        CoTaskMemFree(Some(p.0 as *const _));
        Some(s)
    }
}

/// Windows itself asks before replacing an existing file.
pub fn save_as(owner: HWND) -> Option<std::path::PathBuf> {
    let mut b = [0u16; 4096];
    b.iter_mut().zip("FileWisp.csv".encode_utf16()).for_each(|(a, c)| *a = c);
    let filter: Vec<u16> = "CSV\0*.csv\0TXT\0*.txt\0\0".encode_utf16().collect();
    let mut o = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        nFilterIndex: 1,
        lpstrFile: PWSTR(b.as_mut_ptr()),
        nMaxFile: b.len() as u32,
        lpstrDefExt: w!("csv"),
        Flags: OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY,
        ..Default::default()
    };
    unsafe { GetSaveFileNameW(&mut o) }.as_bool().then(|| {
        let n = b.iter().position(|c| *c == 0).unwrap_or(b.len());
        String::from_utf16_lossy(&b[..n]).into()
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn clean() {
        assert_eq!(super::clean("  C:\\Windows\\ \r\n\r\n\"d:/Tạm\"\nc:\\windows\nE:\n"), ["C:\\Windows", "d:\\Tạm", "E:"]);
    }
}
