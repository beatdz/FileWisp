//! Interface text. Every language is a plain `lang/<tag>.txt` file built into the program.

use std::sync::atomic::{AtomicPtr, Ordering::*};
use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};

macro_rules! keys {
    ($($k:ident)*) => {
        /// One entry per line of `lang/en.txt`, in the same order.
        #[allow(non_camel_case_types)]
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum K { $($k),* }
        pub const KEYS: &[&str] = &[$(stringify!($k)),*];
    };
}
keys! {
    search_hint f_all f_folder f_pic f_video f_audio f_doc f_zip f_exe c_name c_path c_size c_date items
    selected scanning building starting nothing old_data no_access skipped saved m_reveal m_copy_path
    m_hide_folder m_export m_exclude m_rescan m_case m_marks m_auto m_light m_dark m_settings m_advanced
    m_startup m_tray m_hotkey m_help m_about m_install m_uninstall m_exit m_show b_ok b_cancel b_save
    b_close b_add b_exit b_hide b_open b_update b_uninstall b_install b_once t_menu t_min t_max t_restore
    t_clear exclude_text lang_auto lang_find perm_title perm_text perm_install perm_once exit_title exit_text
    update_title update_text still_running un_title un_text un_done many_title e_name e_hotkey e_install e_uninstall
    e_export e_service e_drives e_lost e_rebuilt e_many e_unknown about_text about_count about_data about_author about_source about_license about_credits about_idea about_ai about_trans about_report h_all
    h_accent h_phrase h_or h_not h_wild h_drive h_path h_ext h_size h_date h_kind h_type k_open k_rename
    k_delete k_esc x_type x_file x_folder x_size svc_text
}

pub struct Lang {
    /// BCP 47 tag, also the file name.
    pub tag: &'static str,
    /// The name its own speakers use.
    pub name: &'static str,
    /// Comma separated words to find it by, the English name first.
    pub search: &'static str,
    text: &'static str,
}

include!(concat!(env!("OUT_DIR"), "/langs.rs"));

struct Table {
    lang: &'static Lang,
    text: Vec<&'static str>,
}
static NOW: AtomicPtr<Table> = AtomicPtr::new(std::ptr::null_mut());

fn lines(t: &'static str) -> impl Iterator<Item = (&'static str, &'static str)> {
    t.trim_start_matches('\u{feff}').lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim()))
}
fn english() -> &'static Lang {
    LANGS.iter().find(|l| l.tag == "en").unwrap_or(&LANGS[0])
}
fn table() -> &'static Table {
    let p = NOW.load(Acquire);
    if p.is_null() {
        set("");
        return table();
    }
    unsafe { &*p }
}

/// Switches language. An empty or unknown tag follows Windows.
pub fn set(tag: &str) {
    let lang = LANGS.iter().find(|l| l.tag == tag).unwrap_or_else(|| pick(&preferred()));
    let mut text = vec![""; KEYS.len()];
    for l in [english(), lang] {
        for (k, v) in lines(l.text).filter(|x| !x.1.is_empty()) {
            if let Some(i) = KEYS.iter().position(|n| *n == k) {
                text[i] = v;
            }
        }
    }
    // Callers hold `&'static str`s, so an old table is never freed. It is a few KB, and only on a switch.
    NOW.store(Box::into_raw(Box::new(Table { lang, text })), Release);
}
pub fn now() -> &'static Lang {
    table().lang
}
pub fn t(k: K) -> &'static str {
    table().text[k as usize]
}
/// Same as `t`, with {0}, {1}… replaced.
pub fn tf(k: K, a: &[&str]) -> String {
    let mut s = t(k).to_string();
    for (i, v) in a.iter().enumerate() {
        s = s.replace(&format!("{{{i}}}"), v);
    }
    s
}

impl Lang {
    pub fn rtl(&self) -> bool {
        matches!(self.tag.split('-').next(), Some("ar" | "he" | "fa" | "ur" | "ug" | "ps" | "ckb" | "sd"))
    }
}

/// The languages chosen in Windows, best first.
fn preferred() -> Vec<String> {
    let (mut n, mut len) = (0, 0);
    unsafe {
        let _ = GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut n, None, &mut len);
        let mut b = vec![0u16; len as usize + 1];
        if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut n, Some(windows::core::PWSTR(b.as_mut_ptr())), &mut len).is_err() {
            return vec![];
        }
        b.split(|c| *c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
    }
}
fn pick(want: &[String]) -> &'static Lang {
    for w in want {
        let w = w.to_ascii_lowercase();
        // Windows names these by region, our files by script or common form.
        let alias = match &w[..] {
            "zh-tw" | "zh-hk" | "zh-mo" => "zh-hant",
            x if x.starts_with("zh-hant") => "zh-hant",
            x if x.starts_with("zh") => "zh-hans",
            x if x.starts_with("sr-latn") || x == "sr-latn" => "sr-latn",
            x if x.starts_with("sr") => "sr",
            "no" | "nb-no" => "nb",
            x if x.starts_with("pt") && x != "pt-br" && x != "pt" => "pt-pt",
            x if x.starts_with("pt") => "pt-br",
            x if x.starts_with("ku-arab") => "ckb",
            x if x.starts_with("tl") => "fil",
            x if x.starts_with("iw") => "he",
            x => x,
        };
        let base = alias.split('-').next().unwrap_or("");
        for c in [alias, base] {
            if let Some(l) = LANGS.iter().find(|l| l.tag.eq_ignore_ascii_case(c)) {
                return l;
            }
        }
    }
    english()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_language_is_complete() {
        fn holes(s: &str) -> Vec<&str> {
            let mut v: Vec<&str> = s.match_indices('{').filter_map(|(i, _)| s.get(i..i + 3)).collect();
            v.sort();
            v
        }
        let en: Vec<_> = lines(english().text).collect();
        assert_eq!(en.iter().map(|x| x.0).collect::<Vec<_>>(), KEYS, "lang/en.txt and the key list differ");
        let mut bad = vec![];
        for l in LANGS {
            let got: Vec<_> = lines(l.text).collect();
            for (k, v) in &en {
                match got.iter().filter(|x| x.0 == *k).collect::<Vec<_>>()[..] {
                    [x] if x.1.is_empty() => bad.push(format!("{}: {k} is empty", l.tag)),
                    [x] if holes(x.1) != holes(v) => bad.push(format!("{}: {k} has different placeholders", l.tag)),
                    [_] => {}
                    [] => bad.push(format!("{}: {k} is missing", l.tag)),
                    _ => bad.push(format!("{}: {k} appears twice", l.tag)),
                }
            }
            bad.extend(got.iter().filter(|x| !KEYS.contains(&x.0)).map(|x| format!("{}: unknown key {}", l.tag, x.0)));
            if l.name.is_empty() || l.search.is_empty() {
                bad.push(format!("{}: the `# name:` or `# search:` line is missing", l.tag));
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
    #[test]
    fn picking() {
        let p = |s: &str| pick(&[s.to_string()]).tag;
        assert_eq!([p("en-GB"), p("vi-VN"), p("xx-YY")], ["en", "vi", "en"]);
        assert_eq!(pick(&["xx".into(), "vi".into()]).tag, "vi");
    }
}
