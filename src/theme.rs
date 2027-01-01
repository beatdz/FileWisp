//! Colours, fonts and the rounded, borderless window frame shared by every window.

use crate::canvas::Rgba;
use crate::lang;
use crate::util::WStr;
use std::ffi::c_void;
use windows::core::{s, w, BOOL, PCSTR, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Mode {
    #[default]
    Auto,
    Light,
    Dark,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Theme {
    pub dark: bool,
    /// Top area, menus and dialogs.
    pub bar: Rgba,
    /// Behind the results.
    pub list: Rgba,
    /// Text fields.
    pub field: Rgba,
    pub text: Rgba,
    pub dim: Rgba,
    pub line: Rgba,
    pub hover: Rgba,
    pub sel: Rgba,
    /// Selection while the keyboard is in the search box.
    pub sel_idle: Rgba,
    pub accent: Rgba,
    pub on_accent: Rgba,
    /// Behind the matching part of a name.
    pub mark: Rgba,
    pub danger: Rgba,
}

const LIGHT: Theme = Theme {
    dark: false,
    bar: Rgba::rgb(0xF3F4F8),
    list: Rgba::rgb(0xFFFFFF),
    field: Rgba::rgb(0xFFFFFF),
    text: Rgba::rgb(0x1B1E27),
    dim: Rgba::rgb(0x646B7D),
    line: Rgba(0x1A1B2540),
    hover: Rgba(0x0D1B2540),
    sel: Rgba(0x2E3D6BF5),
    sel_idle: Rgba(0x1A3D6BF5),
    accent: Rgba::rgb(0x3D6BF5),
    on_accent: Rgba::rgb(0xFFFFFF),
    mark: Rgba(0x263D6BF5),
    danger: Rgba::rgb(0xD93B41),
};
const DARK: Theme = Theme {
    dark: true,
    bar: Rgba::rgb(0x1C1F29),
    list: Rgba::rgb(0x151821),
    field: Rgba::rgb(0x12141B),
    text: Rgba::rgb(0xE8EAF2),
    dim: Rgba::rgb(0x979EB2),
    line: Rgba(0x1FC8D2FF),
    hover: Rgba(0x12C8D2FF),
    sel: Rgba(0x4D7C9BFF),
    sel_idle: Rgba(0x2E7C9BFF),
    accent: Rgba::rgb(0x8AA6FF),
    on_accent: Rgba::rgb(0x10131C),
    mark: Rgba(0x388AA6FF),
    danger: Rgba::rgb(0xE5565B),
};

impl Theme {
    pub fn pick(mode: Mode) -> Theme {
        if high_contrast() {
            return contrast();
        }
        match mode {
            Mode::Light => LIGHT,
            Mode::Dark => DARK,
            Mode::Auto if windows_is_dark() => DARK,
            Mode::Auto => LIGHT,
        }
    }
}

fn high_contrast() -> bool {
    let mut h = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETHIGHCONTRAST, h.cbSize, Some(&mut h as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
    h.dwFlags.0 & HCF_HIGHCONTRASTON.0 != 0
}
/// High contrast: only the colours the user picked in Windows.
fn contrast() -> Theme {
    let c = |i| Rgba::from_gdi(unsafe { GetSysColor(i) });
    let (back, text, hot) = (c(COLOR_WINDOW), c(COLOR_WINDOWTEXT), c(COLOR_HIGHLIGHT));
    let lum = (back.0 >> 16 & 0xFF) + (back.0 >> 8 & 0xFF) + (back.0 & 0xFF);
    Theme {
        dark: lum < 384,
        bar: back,
        list: back,
        field: back,
        text,
        dim: text,
        line: text,
        hover: hot.a(0.35),
        sel: hot.a(0.6),
        sel_idle: hot.a(0.45),
        accent: hot,
        on_accent: c(COLOR_HIGHLIGHTTEXT),
        mark: hot.a(0.5),
        danger: hot,
    }
}
fn windows_is_dark() -> bool {
    let (mut v, mut n) = (1u32, 4u32);
    unsafe {
        let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let _ = RegGetValueW(HKEY_CURRENT_USER, key, w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as *mut _), Some(&mut n));
    }
    v == 0
}

/// Windows animations are switched off in Settings: jump instead of gliding.
pub fn calm_motion() -> bool {
    let mut on = BOOL(1);
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
    !on.as_bool()
}

fn call(dll: PCWSTR, name: PCSTR) -> Option<unsafe extern "system" fn() -> isize> {
    unsafe { GetProcAddress(GetModuleHandleW(dll).ok()?, name) }
}
/// The real build number; GetVersion lies to programs without a matching manifest.
pub fn build() -> u32 {
    use std::sync::OnceLock;
    static B: OnceLock<u32> = OnceLock::new();
    *B.get_or_init(|| {
        let (mut a, mut b, mut c) = (0u32, 0u32, 0u32);
        if let Some(f) = call(w!("ntdll.dll"), s!("RtlGetNtVersionNumbers")) {
            unsafe {
                let f: unsafe extern "system" fn(*mut u32, *mut u32, *mut u32) = std::mem::transmute(f);
                f(&mut a, &mut b, &mut c);
            }
        }
        c & 0xFFFF
    })
}
fn win11() -> bool {
    build() >= 22000
}

/// Dark or light Explorer menus. These two uxtheme functions have no names but have been stable since 1903.
pub fn menus(t: &Theme) {
    if build() < 18362 {
        return;
    }
    unsafe {
        if let Some(f) = call(w!("uxtheme.dll"), PCSTR(135 as *const u8)) {
            let f: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(f);
            f(if t.dark { 2 } else { 3 }); // ForceDark, ForceLight
        }
        if let Some(f) = call(w!("uxtheme.dll"), PCSTR(136 as *const u8)) {
            let f: unsafe extern "system" fn() = std::mem::transmute(f);
            f();
        }
    }
}

/// Corner radius to paint, at 96 dpi. Windows 11 rounds windows by itself.
pub fn corner() -> f32 {
    if win11() { 0.0 } else { 12.0 }
}

/// Call once after creating a window whose WM_NCCALCSIZE makes the whole window client area.
pub fn frame(h: HWND) {
    unsafe {
        if win11() {
            let round = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as *const c_void, 4);
        } else {
            // An empty blur region blurs nothing but makes DWM honour our alpha channel: smooth corners on Windows 10.
            let rgn = CreateRectRgn(0, 0, -1, -1);
            let b = DWM_BLURBEHIND { dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION, fEnable: true.into(), hRgnBlur: rgn, ..Default::default() };
            let _ = DwmEnableBlurBehindWindow(h, &b);
            let _ = DeleteObject(rgn.into());
        }
        // One pixel of real frame is what brings back the system drop shadow.
        let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cyTopHeight: 1, ..Default::default() });
        let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER);
    }
}
pub fn paint_frame(h: HWND, t: &Theme) {
    let on = BOOL(t.dark as i32);
    unsafe {
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &on as *const _ as *const c_void, 4);
    }
}

/// Makes a child control opaque: GDI controls write alpha 0, which would show as holes in our window.
pub fn solid_child(h: HWND) {
    unsafe {
        SetWindowLongW(h, GWL_EXSTYLE, GetWindowLongW(h, GWL_EXSTYLE) | WS_EX_LAYERED.0 as i32);
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
    }
}

pub struct Fonts {
    pub ui: HFONT,
    pub small: HFONT,
    pub bold: HFONT,
    pub title: HFONT,
    pub input: HFONT,
    pub icon: HFONT,
    pub icon_small: HFONT,
    pub tiny: HFONT,
    pub big: HFONT,
    pub mid: HFONT,
    pub chip: HFONT,
}
impl Drop for Fonts {
    fn drop(&mut self) {
        for f in [self.ui, self.small, self.bold, self.title, self.input, self.icon, self.icon_small, self.tiny, self.big, self.mid, self.chip] {
            unsafe {
                let _ = DeleteObject(f.into());
            }
        }
    }
}
impl Fonts {
    pub fn new(dpi: i32) -> Fonts {
        let face = face();
        let icons = if has("Segoe Fluent Icons") { "Segoe Fluent Icons" } else { "Segoe MDL2 Assets" };
        let f = |px: i32, weight: i32, face: &str, q: FONT_QUALITY| make(-(px * dpi + 48) / 96, weight, face, q);
        Fonts {
            ui: f(13, 400, face, DEFAULT_QUALITY),
            small: f(12, 400, face, DEFAULT_QUALITY),
            bold: f(13, 600, face, DEFAULT_QUALITY),
            title: f(18, 600, face, DEFAULT_QUALITY),
            input: f(15, 400, input_face(), DEFAULT_QUALITY),
            icon: f(14, 400, icons, ANTIALIASED_QUALITY),
            icon_small: f(10, 400, icons, ANTIALIASED_QUALITY),
            tiny: f(8, 400, icons, ANTIALIASED_QUALITY),
            big: f(28, 400, icons, ANTIALIASED_QUALITY),
            mid: f(20, 400, icons, ANTIALIASED_QUALITY),
            chip: f(17, 400, icons, ANTIALIASED_QUALITY),
        }
    }
}
fn make(h: i32, weight: i32, face: &str, q: FONT_QUALITY) -> HFONT {
    unsafe { CreateFontW(h, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, q, 0, WStr::new(face).p()) }
}
fn has(face: &str) -> bool {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let f = make(-12, 400, face, DEFAULT_QUALITY);
        let old = SelectObject(dc, f.into());
        let mut b = [0u16; 64];
        let n = GetTextFaceW(dc, Some(&mut b)).max(1) as usize;
        SelectObject(dc, old);
        let _ = DeleteObject(f.into());
        let _ = DeleteDC(dc);
        String::from_utf16_lossy(&b[..n.min(64)]).trim_end_matches('\0').eq_ignore_ascii_case(face)
    }
}
/// Scripts that Segoe UI lacks get the Windows font designed for them.
/// Any language can be typed, whatever the interface speaks, and Windows fills in for letters that Segoe UI lacks.
/// Only Chinese, Japanese and Korean need their own font: they share characters but not their shapes.
fn input_face() -> &'static str {
    match lang::now().tag.split('-').next() {
        Some("ja" | "ko" | "zh") => face(),
        _ => "Segoe UI",
    }
}
fn face() -> &'static str {
    let tag = lang::now().tag;
    let want: &[&str] = match tag.split('-').next().unwrap_or("") {
        "ja" => &["Yu Gothic UI", "Meiryo UI"],
        "ko" => &["Malgun Gothic"],
        "zh" if tag.ends_with("Hant") => &["Microsoft JhengHei UI"],
        "zh" => &["Microsoft YaHei UI"],
        "th" | "lo" | "km" => &["Leelawadee UI"],
        "my" => &["Myanmar Text"],
        "am" => &["Ebrima"],
        "hi" | "bn" | "ta" | "te" | "kn" | "ml" | "mr" | "gu" | "pa" | "ne" | "si" | "or" | "as" => &["Nirmala UI"],
        _ => &["Segoe UI Variable Text"],
    };
    want.iter().copied().find(|f| has(f)).unwrap_or("Segoe UI")
}

/// Glyphs of the Windows icon font.
pub mod glyph {
    pub const SEARCH: &str = "\u{E721}";
    pub const CLEAR: &str = "\u{E711}";
    pub const MORE: &str = "\u{E712}";
    pub const MIN: &str = "\u{E921}";
    pub const MAX: &str = "\u{E922}";
    pub const RESTORE: &str = "\u{E923}";
    pub const CLOSE: &str = "\u{E8BB}";
    pub const UP: &str = "\u{E70E}";
    pub const DOWN: &str = "\u{E70D}";
    pub const CHECK: &str = "\u{E73E}";
    pub const ALL: &str = "\u{E8A9}";
    pub const FOLDER: &str = "\u{ED25}";
    pub const PICTURE: &str = "\u{EB9F}";
    pub const VIDEO: &str = "\u{E714}";
    pub const AUDIO: &str = "\u{EC4F}";
    pub const DOCUMENT: &str = "\u{E7C3}";
    pub const ARCHIVE: &str = "\u{E7B8}";
    pub const PROGRAM: &str = "\u{E737}";
    pub const SCREEN: &str = "\u{E7F4}";
    pub const SUN: &str = "\u{E706}";
    pub const MOON: &str = "\u{E708}";
    pub const TIP: &str = "\u{E82F}";
    pub const SAVE: &str = "\u{E74E}";
    pub const SETTINGS: &str = "\u{E713}";
    pub const ABOUT: &str = "\u{E946}";
    pub const POWER: &str = "\u{E7E8}";
    pub const EYE: &str = "\u{E890}";
    pub const REFRESH: &str = "\u{E72C}";
    pub const INSTALL: &str = "\u{E896}";
    pub const DELETE: &str = "\u{E74D}";
    pub const TOOLS: &str = "\u{E90F}";
    pub const CLOCK: &str = "\u{E823}";
    pub const PLAY: &str = "\u{E768}";
    pub const REPORT: &str = "\u{E8BD}";
    pub const SHIELD: &str = "\u{EA18}";
    pub const GLOBE: &str = "\u{E774}";
}
