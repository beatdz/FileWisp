//! Our own message boxes, dialogs and menus: same colours, same rounded frame as the main window.

use crate::canvas::*;
use crate::lang;
use crate::list::Scroll;
use crate::theme::{self, glyph, Fonts, Mode, Theme};
use crate::util::WStr;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{SetWindowTheme, EM_SETSEL, WM_MOUSELEAVE};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CANCEL: i32 = 0;

/// What a dialog contains. Everything except the title is optional.
#[derive(Default)]
pub struct Spec {
    pub title: String,
    /// Shows the app icon beside the title, with this line under it.
    pub brand: String,
    pub text: String,
    /// Smaller, dimmer text under the main one.
    pub note: String,
    /// Two aligned columns; an empty pair leaves a gap.
    pub table: Vec<(String, String)>,
    /// A multi-line text field.
    pub field: Option<String>,
    /// A list to pick one line from, and the line picked at first.
    pub list: Option<(Vec<Line>, usize)>,
    /// Hint of the search box above the list.
    pub find: String,
    /// Big choices side by side; picking one answers at once.
    pub cards: Vec<Card>,
    pub checks: Vec<(String, bool)>,
    /// Smaller choices below the switches; picking one answers at once.
    pub tiles: Vec<Item>,
    /// (id, label). The first one is the default and stands out.
    pub buttons: Vec<(i32, String)>,
    /// A button at the other side that works without closing the dialog.
    pub side: Option<(String, fn(HWND, HWND))>,
    pub width: i32,
}
#[derive(Default)]
pub struct Line {
    pub text: String,
    /// Shown dimmed at the other end.
    pub note: String,
    /// Everything the search box looks at.
    pub words: String,
}
pub struct Card {
    pub id: i32,
    pub sign: Sign,
    pub name: String,
    pub note: String,
}
#[derive(Clone, Copy)]
pub enum Sign {
    Vietnam,
    Britain,
    Icon(&'static str),
}
#[derive(Default, Debug)]
pub struct Reply {
    pub id: i32,
    pub checks: Vec<bool>,
    pub text: String,
    pub pick: usize,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    Button(usize),
    Side,
    Check(usize),
    Tile(usize),
    Card(usize),
    Row(usize),
}

struct Dlg {
    hwnd: Cell<HWND>,
    spec: Spec,
    look: Theme,
    fonts: Fonts,
    dpi: i32,
    rtl: bool,
    size: Cell<(i32, i32)>,
    parts: RefCell<Vec<(Part, RECT, f32)>>,
    text: Cell<[RECT; 4]>, // title, text, note, table
    table_at: Cell<(i32, i32)>,
    field: Cell<RECT>,
    list: Cell<RECT>,
    edit: Cell<HWND>,
    brush: HBRUSH,
    hot: Cell<Option<Part>>,
    focus: Cell<Option<Part>>,
    /// Show the focus ring only once the keyboard has been used.
    keys: Cell<bool>,
    checks: RefCell<Vec<bool>>,
    /// Lines that match the search box, and the picked one among all lines.
    shown: RefCell<Vec<usize>>,
    pick: Cell<usize>,
    scroll: Cell<Scroll>,
    done: Cell<Option<i32>>,
}
impl Drop for Dlg {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.brush.into());
        }
    }
}

thread_local! {
    static OPEN: RefCell<Vec<(isize, Rc<Dlg>)>> = const { RefCell::new(Vec::new()) };
    static MENU: RefCell<Option<Rc<Menu>>> = const { RefCell::new(None) };
}

pub(crate) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
pub(crate) fn start(rtl: bool) -> DRAW_TEXT_FORMAT {
    if rtl { DT_RIGHT | DT_RTLREADING } else { DT_LEFT }
}
pub(crate) fn end(rtl: bool) -> DRAW_TEXT_FORMAT {
    if rtl { DT_LEFT | DT_RTLREADING } else { DT_RIGHT }
}
pub(crate) fn flip(r: RECT, w: i32, rtl: bool) -> RECT {
    if rtl { RECT { left: w - r.right, right: w - r.left, ..r } } else { r }
}
pub(crate) fn measure(font: HFONT, s: &str, w: i32, wrap: bool) -> (i32, i32) {
    if s.is_empty() {
        return (0, 0);
    }
    unsafe {
        let dc = CreateCompatibleDC(None);
        let old = SelectObject(dc, font.into());
        let mut r = rect(0, 0, w, 0);
        DrawTextW(dc, &mut wide(s), &mut r, DT_CALCRECT | DT_NOPREFIX | if wrap { DT_WORDBREAK } else { DT_SINGLELINE });
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        (r.right, r.bottom)
    }
}
/// Round button with a label. `glow` is the hover fade, 0..1.
fn button(c: &mut Canvas, f: &Fonts, t: &Theme, r: RECT, label: &str, first: bool, glow: f32, down: bool) {
    let rad = (r.bottom - r.top) as f32 / 2.0;
    if first {
        c.round(r, rad, t.accent);
        c.round(r, rad, if t.dark { Rgba::rgb(0xFFFFFF) } else { Rgba::rgb(0) }.a(0.10 * glow + if down { 0.10 } else { 0.0 }));
        c.line(f.bold, label, r, DT_CENTER, t.on_accent);
    } else {
        c.round(r, rad, t.hover);
        c.round(r, rad, t.hover.a(glow + if down { 0.8 } else { 0.0 }));
        c.line(f.ui, label, r, DT_CENTER, t.text);
    }
}

fn monitor(at: POINT) -> RECT {
    unsafe {
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST), &mut m);
        m.rcWork
    }
}
fn class(name: PCWSTR, f: WNDPROC) -> HINSTANCE {
    unsafe {
        let inst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: f,
            hInstance: inst,
            hIcon: LoadIconW(Some(inst), PCWSTR(1 as *const u16)).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: name,
            ..Default::default()
        });
        inst
    }
}

/// Shows a dialog and waits for the answer. Closing it any other way answers `CANCEL`.
pub fn ask(owner: Option<HWND>, mode: Mode, spec: Spec) -> Reply {
    unsafe {
        let inst = class(w!("FileWispBox"), Some(dlg_proc));
        let owner = owner.filter(|o| IsWindow(Some(*o)).as_bool() && IsWindowVisible(*o).as_bool());
        let dpi = owner.map_or_else(|| GetDpiForWindow(GetDesktopWindow()), |o| GetDpiForWindow(o)).max(96) as i32;
        let look = Theme::pick(mode);
        let d = Rc::new(Dlg {
            hwnd: Cell::new(HWND::default()),
            look,
            fonts: Fonts::new(dpi),
            dpi,
            rtl: lang::now().rtl(),
            size: Cell::new((0, 0)),
            parts: Default::default(),
            text: Default::default(),
            table_at: Cell::new((0, 0)),
            field: Default::default(),
            list: Default::default(),
            edit: Cell::new(HWND::default()),
            brush: CreateSolidBrush(look.field.gdi()),
            hot: Cell::new(None),
            focus: Cell::new(None),
            keys: Cell::new(false),
            checks: RefCell::new(spec.checks.iter().map(|c| c.1).collect()),
            shown: RefCell::new((0..spec.list.as_ref().map_or(0, |l| l.0.len())).collect()),
            pick: Cell::new(spec.list.as_ref().map_or(0, |l| l.1)),
            scroll: Default::default(),
            done: Cell::new(None),
            spec,
        });
        d.layout();
        let (w, h) = d.size.get();
        let mut o = RECT::default();
        match owner {
            Some(x) => {
                let _ = GetWindowRect(x, &mut o);
            }
            None => {
                let mut p = POINT::default();
                let _ = GetCursorPos(&mut p);
                o = monitor(p);
            }
        }
        let mid = POINT { x: (o.left + o.right) / 2, y: (o.top + o.bottom) / 2 };
        let m = monitor(mid);
        let x = (mid.x - w / 2).min(m.right - w).max(m.left);
        let y = (mid.y - h / 2).min(m.bottom - h).max(m.top);
        let style = WS_POPUP | WS_CAPTION | WS_THICKFRAME | WS_SYSMENU | WS_CLIPCHILDREN;
        let title = WStr::new(if d.spec.title.is_empty() { "FileWisp" } else { &d.spec.title });
        let Ok(hwnd) = CreateWindowExW(WS_EX_DLGMODALFRAME, w!("FileWispBox"), title.p(), style, x, y, w, h, owner, None, Some(inst), None) else {
            return Reply::default();
        };
        d.hwnd.set(hwnd);
        OPEN.with(|o| o.borrow_mut().push((hwnd.0 as isize, d.clone())));
        theme::frame(hwnd);
        theme::paint_frame(hwnd, &d.look);
        d.make_field(inst);
        if let Some(l) = d.spec.list.as_ref().map(|_| d.list.get()) {
            let mut s = Scroll::default();
            s.to((d.pick.get() as i32 * d.row() - (l.bottom - l.top) / 2) as f64, d.most(), false);
            d.scroll.set(s);
        }
        if let Some(o) = owner {
            let _ = EnableWindow(o, false);
        }
        let _ = SetWindowPos(hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(Some(if d.edit.get().is_invalid() { hwnd } else { d.edit.get() }));
        d.run();
        // Enable the owner before closing, otherwise Windows activates some other program.
        if let Some(o) = owner {
            let _ = EnableWindow(o, true);
        }
        let text = if d.spec.field.is_some() { window_text(d.edit.get()) } else { String::new() };
        let _ = DestroyWindow(hwnd);
        OPEN.with(|o| o.borrow_mut().retain(|x| x.0 != hwnd.0 as isize));
        if let Some(o) = owner {
            let _ = SetForegroundWindow(o);
        }
        Reply { id: d.done.get().unwrap_or(CANCEL), checks: d.checks.take(), text, pick: d.pick.get() }
    }
}

pub fn window_text(h: HWND) -> String {
    unsafe {
        let mut b = vec![0u16; GetWindowTextLengthW(h).max(0) as usize + 1];
        let n = GetWindowTextW(h, &mut b) as usize;
        String::from_utf16_lossy(&b[..n])
    }
}

impl Dlg {
    fn px(&self, v: i32) -> i32 {
        v * self.dpi / 96
    }
    fn row(&self) -> i32 {
        self.px(30)
    }
    fn most(&self) -> f64 {
        let l = self.list.get();
        let n = self.shown.borrow().len() as i32;
        (n * self.row() + self.px(12) - (l.bottom - l.top)).max(0) as f64
    }

    fn layout(&self) {
        let (s, f, px) = (&self.spec, &self.fonts, |v| self.px(v));
        let pad = px(24);
        let wide_of = |t: &str| measure(f.bold, t, 9999, false).0;
        let bw: Vec<i32> = s.buttons.iter().map(|b| (wide_of(&b.1) + px(36)).max(px(88))).collect();
        let side = s.side.as_ref().map_or(0, |b| wide_of(&b.0) + px(36));
        // Long translations widen the dialog instead of being cut off.
        let row: i32 = bw.iter().sum::<i32>() + px(8) * (bw.len() as i32 - 1).max(0) + if side > 0 { side + px(24) } else { 0 };
        let (mut c1, mut c2) = (0, 0);
        for (a, b) in &s.table {
            c1 = c1.max(measure(f.ui, a, 9999, false).0);
            c2 = c2.max(measure(f.ui, b, 9999, false).0);
        }
        let (gap, mut cw, mut ch) = (px(10), 0, 0);
        for c in &s.cards {
            cw = cw.max(px(150)).max(wide_of(&c.name) + px(28));
        }
        let n = s.cards.len() as i32;
        let inner = px(s.width.max(340)).max(row + 2 * pad).max(c1 + c2 + px(28) + 2 * pad).max(n * cw + (n - 1).max(0) * gap + 2 * pad) - 2 * pad;
        for c in &s.cards {
            let note = if c.note.is_empty() { 0 } else { measure(f.small, &c.note, (inner - (n - 1) * gap) / n - px(24), true).1 + px(2) };
            ch = ch.max(px(122) + note);
        }
        let w = inner + 2 * pad;
        let m = |r: RECT| flip(r, w, self.rtl);
        let mut y = px(22);
        let (mut at, mut last) = ([RECT::default(); 4], 0);
        let mut block = |i: usize, font, t: &str, gap: i32| {
            if !t.is_empty() {
                let h = measure(font, t, inner, true).1;
                at[i] = m(rect(pad, y, inner, h));
                last = y + h;
                y += h + gap;
            }
        };
        if s.brand.is_empty() {
            block(0, f.title, &s.title, px(10));
        } else {
            let side = px(48);
            at[0] = m(rect(pad + side + px(14), y + px(1), inner - side - px(14), side));
            last = y + side;
            y += side + px(16);
        }
        let mut block = |i: usize, font, t: &str, gap: i32| {
            if !t.is_empty() {
                let h = measure(font, t, inner, true).1;
                at[i] = m(rect(pad, y, inner, h));
                last = y + h;
                y += h + gap;
            }
        };
        block(1, f.ui, &s.text, px(12));
        block(2, f.small, &s.note, px(14));
        if !s.table.is_empty() {
            let line = measure(f.ui, "Ág", 99, false).1 + px(5);
            let h: i32 = s.table.iter().map(|r| if r.0.is_empty() { line / 2 } else { line }).sum();
            at[3] = m(rect(pad, y, inner, h));
            self.table_at.set((c1 + px(28), line));
            y += h + px(14);
        }
        self.text.set(at);
        if s.field.is_some() {
            self.field.set(m(rect(pad, y, inner, px(168))));
            y += px(168) + px(16);
        }
        if s.list.is_some() {
            if !s.find.is_empty() {
                self.field.set(m(rect(pad, y, inner, px(34))));
                y += px(34) + px(8);
            }
            self.list.set(m(rect(pad, y, inner, px(312))));
            y += px(312) + px(16);
        }
        let mut parts = vec![];
        for i in 0..s.cards.len() {
            let w = (inner - (n - 1) * gap) / n;
            parts.push((Part::Card(i), m(rect(pad + i as i32 * (w + gap), y + px(4), w, ch)), 0.0));
        }
        if ch > 0 {
            last = y + px(4) + ch;
            y = last + px(18);
        }
        for (i, (t, _)) in s.checks.iter().enumerate() {
            let h = measure(f.ui, t, inner - px(30), true).1.max(px(20));
            parts.push((Part::Check(i), m(rect(pad, y, inner, h)), 0.0));
            last = y + h;
            y += h + px(12);
        }
        if !s.tiles.is_empty() {
            y += if s.checks.is_empty() { 0 } else { px(6) };
            let (n, gap) = (s.tiles.len() as i32, px(8));
            let w = (inner - (n - 1) * gap) / n;
            let h = tile_h(f, &s.tiles, w, self.dpi);
            for i in 0..n {
                parts.push((Part::Tile(i as usize), m(rect(pad + i * (w + gap), y, w, h)), 0.0));
            }
            last = y + h;
            y += h;
        }
        // The gaps above belong to text that may or may not be there; the button row always gets the same one.
        y = y.max(last + px(22));
        let mut x = w - pad;
        for (i, b) in bw.iter().enumerate() {
            x -= b;
            parts.push((Part::Button(i), m(rect(x, y, *b, px(32))), 0.0));
            x -= px(8);
        }
        if side > 0 {
            parts.push((Part::Side, m(rect(pad, y, side, px(32))), 0.0));
        }
        *self.parts.borrow_mut() = parts;
        self.size.set((w, if s.buttons.is_empty() { last + pad } else { y + px(32) + px(20) }));
    }

    fn make_field(&self, inst: HINSTANCE) {
        let (find, r, p) = (self.spec.field.is_none(), self.field.get(), self.px(10));
        if r.left == r.right {
            return;
        }
        let text = self.spec.field.as_deref().unwrap_or("");
        unsafe {
            let (mut style, mut at) = (ES_AUTOHSCROLL, RECT { left: r.left + p, top: r.top + p, right: r.right - p, bottom: r.bottom - p });
            if find {
                let h = measure(self.fonts.ui, "Ág", 99, false).1;
                let y = (r.top + r.bottom - h) / 2;
                let side = self.px(34);
                at = RECT { left: r.left + if self.rtl { p } else { side }, right: r.right - if self.rtl { side } else { p }, top: y, bottom: y + h };
                style |= if self.rtl { ES_RIGHT } else { 0 };
            } else {
                style |= ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN;
            }
            let style = WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style as u32);
            let (w, h) = (at.right - at.left, at.bottom - at.top);
            let e = CreateWindowExW(WINDOW_EX_STYLE(0), w!("EDIT"), WStr::new(text).p(), style, at.left, at.top, w, h, Some(self.hwnd.get()), None, Some(inst), None).unwrap_or_default();
            theme::solid_child(e);
            let _ = SetWindowTheme(e, if self.look.dark { w!("DarkMode_Explorer") } else { w!("Explorer") }, None);
            SendMessageW(e, WM_SETFONT, Some(WPARAM(self.fonts.ui.0 as usize)), None);
            let n = GetWindowTextLengthW(e);
            SendMessageW(e, EM_SETSEL, Some(WPARAM(n as usize)), Some(LPARAM(n as isize)));
            if find {
                let _ = SetWindowSubclass(e, Some(find_proc), 1, 0);
            }
            self.edit.set(e);
        }
    }
    /// Keeps the lines that contain every typed word, ignoring case and accents.
    fn filter(&self) {
        let Some((lines, _)) = &self.spec.list else { return };
        let typed = crate::fold::fold(window_text(self.edit.get()).as_bytes());
        let words: Vec<&[u8]> = typed.split(|c| *c == b' ').filter(|w| !w.is_empty()).collect();
        let hit = |l: &Line| {
            let all = crate::fold::fold(l.words.as_bytes());
            words.iter().all(|w| all.windows(w.len()).any(|x| x == *w))
        };
        let v: Vec<usize> = (0..lines.len()).filter(|i| hit(&lines[*i])).collect();
        if !words.is_empty() && !v.is_empty() {
            // A line that starts with the typed text is the likeliest one.
            let best = v.iter().find(|i| crate::fold::fold(lines[**i].words.as_bytes()).starts_with(&typed)).unwrap_or(&v[0]);
            self.pick.set(*best);
        }
        *self.shown.borrow_mut() = v;
        let at = self.place().unwrap_or(0);
        self.choose(at);
    }
    /// Where the picked line stands among the visible ones.
    fn place(&self) -> Option<usize> {
        self.shown.borrow().iter().position(|i| *i == self.pick.get())
    }

    fn run(&self) {
        let mut then = Instant::now();
        unsafe {
            let mut m = MSG::default();
            while self.done.get().is_none() {
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_QUIT {
                        // The program is closing: hand the message on to the outer loop.
                        PostQuitMessage(m.wParam.0 as i32);
                        self.done.set(Some(CANCEL));
                        return;
                    }
                    if m.message == WM_KEYDOWN && (m.hwnd == self.hwnd.get() || m.hwnd == self.edit.get()) && self.key(VIRTUAL_KEY(m.wParam.0 as u16), m.hwnd == self.edit.get()) {
                        continue;
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                    if self.done.get().is_some() {
                        return;
                    }
                }
                let dt = then.elapsed().as_secs_f64().min(0.05);
                then = Instant::now();
                if self.step(dt) {
                    let _ = InvalidateRect(Some(self.hwnd.get()), None, false);
                    let _ = UpdateWindow(self.hwnd.get());
                    let _ = DwmFlush();
                } else {
                    let _ = WaitMessage();
                    then = Instant::now();
                }
            }
        }
    }
    fn step(&self, dt: f64) -> bool {
        let mut s = self.scroll.get();
        let mut on = s.step(dt);
        self.scroll.set(s);
        for (p, _, v) in self.parts.borrow_mut().iter_mut() {
            on |= fade(v, self.hot.get() == Some(*p), dt);
        }
        on
    }

    /// Everything Tab can stop at, in order.
    fn stops(&self) -> Vec<Option<Part>> {
        let p = self.parts.borrow();
        let mut v = vec![];
        if self.spec.field.is_some() || self.spec.list.is_some() {
            v.push(None);
        }
        v.extend(p.iter().filter(|x| !matches!(x.0, Part::Button(_))).map(|x| Some(x.0)));
        v.extend(p.iter().filter(|x| matches!(x.0, Part::Button(_))).map(|x| Some(x.0)));
        v
    }
    fn key(&self, k: VIRTUAL_KEY, in_edit: bool) -> bool {
        let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
        let list = self.spec.list.is_some() && self.focus.get().is_none();
        let k = match k {
            VK_LEFT if !self.spec.cards.is_empty() => if self.rtl { VK_TAB } else { VK_BACK },
            VK_RIGHT if !self.spec.cards.is_empty() => if self.rtl { VK_BACK } else { VK_TAB },
            k => k,
        };
        let back = shift || (k == VK_BACK && !in_edit);
        match k {
            VK_BACK if in_edit || self.spec.cards.is_empty() => return false,
            VK_ESCAPE => self.done.set(Some(CANCEL)),
            VK_TAB | VK_BACK => {
                let v = self.stops();
                let at = v.iter().position(|x| *x == self.focus.get()).map_or(if back { 0 } else { v.len() - 1 }, |i| i);
                self.focus.set(v[(at + if back { v.len() - 1 } else { 1 }) % v.len()]);
                self.keys.set(true);
                unsafe {
                    let _ = SetFocus(Some(if self.focus.get().is_none() && !self.edit.get().is_invalid() { self.edit.get() } else { self.hwnd.get() }));
                }
            }
            _ if in_edit && self.spec.field.is_some() => return false,
            VK_HOME | VK_END | VK_SPACE if in_edit => return false,
            VK_RETURN => match self.focus.get().filter(|p| !matches!(p, Part::Check(_))) {
                Some(p) => self.press(p),
                None if !self.spec.cards.is_empty() => self.press(Part::Card(0)),
                None => self.press(Part::Button(0)),
            },
            VK_SPACE if self.focus.get().is_some() => self.press(self.focus.get().unwrap_or(Part::Side)),
            VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT | VK_HOME | VK_END if list => {
                let n = self.shown.borrow().len() as i32;
                let i = self.place().map_or(-1, |i| i as i32);
                let to = match k {
                    VK_UP => i - 1,
                    VK_DOWN => i + 1,
                    VK_PRIOR => i - 9,
                    VK_NEXT => i + 9,
                    VK_HOME => 0,
                    _ => n,
                };
                self.choose(to.clamp(0, (n - 1).max(0)) as usize);
            }
            _ => return false,
        }
        self.redraw();
        true
    }
    /// Picks the visible line `i` and scrolls to it.
    fn choose(&self, i: usize) {
        if let Some(line) = self.shown.borrow().get(i) {
            self.pick.set(*line);
        }
        let (mut s, l, row) = (self.scroll.get(), self.list.get(), self.row());
        let (top, h) = (i as i32 * row, l.bottom - l.top - self.px(12));
        let t = s.target.min(top as f64).max((top + row - h) as f64);
        s.to(t, self.most(), !theme::calm_motion());
        self.scroll.set(s);
        self.redraw();
    }
    fn press(&self, p: Part) {
        match p {
            // Nothing to confirm when the search finds no line.
            Part::Button(0) if self.spec.list.is_some() && self.shown.borrow().is_empty() => {}
            Part::Button(i) => self.done.set(self.spec.buttons.get(i).map(|b| b.0)),
            Part::Tile(i) => self.done.set(self.spec.tiles.get(i).map(|b| b.id as i32)),
            Part::Card(i) => self.done.set(self.spec.cards.get(i).map(|b| b.id)),
            Part::Check(i) => {
                if let Some(c) = self.checks.borrow_mut().get_mut(i) {
                    *c = !*c;
                }
            }
            Part::Side => {
                if let Some(b) = &self.spec.side {
                    (b.1)(self.hwnd.get(), self.edit.get());
                }
            }
            Part::Row(i) => self.choose(i),
        }
        self.redraw();
    }
    fn redraw(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd.get()), None, false);
        }
    }
    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        if self.spec.list.is_some() && inside(&self.list.get(), x, y) {
            let i = (y - self.list.get().top - self.px(6)) as f64 + self.scroll.get().pos;
            let i = (i / self.row() as f64).floor();
            return (i >= 0.0 && (i as usize) < self.shown.borrow().len()).then_some(Part::Row(i as usize));
        }
        self.parts.borrow().iter().find(|p| inside(&p.1, x, y)).map(|p| p.0)
    }

    fn paint(&self, dc: HDC) {
        let (w, h) = self.size.get();
        let Some(mut c) = Canvas::new(w, h) else { return };
        let (t, f, s, px) = (&self.look, &self.fonts, &self.spec, |v| self.px(v));
        c.clear(rect(0, 0, w, h), t.bar);
        let at = self.text.get();
        let go = start(self.rtl);
        c.text(f.title, &wide(&s.title), at[0], go | DT_WORDBREAK, t.text);
        if !s.brand.is_empty() {
            let side = px(48);
            app_icon(&c, if self.rtl { at[0].right + px(14) } else { at[0].left - px(14) - side }, at[0].top - px(1), side);
            c.text(f.ui, &wide(&s.brand), RECT { top: at[0].top + px(27), ..at[0] }, go, t.dim);
        }
        c.text(f.ui, &wide(&s.text), at[1], go | DT_WORDBREAK, t.text);
        c.text(f.small, &wide(&s.note), at[2], go | DT_WORDBREAK, t.dim);
        let (col, line) = self.table_at.get();
        let mut y = at[3].top;
        for (a, b) in &s.table {
            let pad = if self.rtl { w - at[3].right } else { at[3].left };
            // Examples and shortcuts are always typed left to right.
            c.line(f.ui, a, flip(rect(pad, y, col, line), w, self.rtl), if self.rtl { DT_RIGHT } else { DT_LEFT }, t.accent);
            c.line(f.ui, b, flip(rect(pad + col, y, at[3].right - at[3].left - col, line), w, self.rtl), go, t.text);
            y += if a.is_empty() { line / 2 } else { line };
        }
        let rad = px(10) as f32;
        let r = self.field.get();
        if s.field.is_some() {
            c.round(r, rad, t.field);
            c.ring(r, rad, px(1) as f32, t.line);
        } else if r.left < r.right {
            let (rad, side) = ((r.bottom - r.top) as f32 / 2.0, px(34));
            c.round(r, rad, t.field);
            c.ring(r, rad, px(3) as f32 / 2.0, t.accent.a(0.75));
            let icon = if self.rtl { RECT { left: r.right - side, ..r } } else { RECT { right: r.left + side, ..r } };
            c.line(f.icon, glyph::SEARCH, icon, DT_CENTER, t.accent);
        }
        if let Some((rows, _)) = &s.list {
            let l = self.list.get();
            c.round(l, rad, t.field);
            let (row, pos) = (self.row(), self.scroll.get().pos.round() as i32);
            c.clip(RECT { left: l.left, top: l.top + 1, right: l.right, bottom: l.bottom - 1 });
            let shown = self.shown.borrow();
            if shown.is_empty() {
                c.line(f.ui, lang::t(lang::K::nothing), l, DT_CENTER, t.dim);
            }
            for (i, line) in shown.iter().enumerate() {
                let r = rect(l.left + px(6), l.top + px(6) + i as i32 * row - pos, l.right - l.left - px(12), row);
                if r.bottom < l.top || r.top > l.bottom {
                    continue;
                }
                if *line == self.pick.get() {
                    c.round(r, px(7) as f32, t.sel);
                } else if self.hot.get() == Some(Part::Row(i)) {
                    c.round(r, px(7) as f32, t.hover);
                }
                let r = RECT { left: r.left + px(12), right: r.right - px(12), ..r };
                let (a, b) = if self.rtl { (DT_RIGHT, DT_LEFT) } else { (DT_LEFT, DT_RIGHT) };
                c.line(f.ui, &rows[*line].text, r, a, t.text);
                c.line(f.small, &rows[*line].note, r, b, t.dim);
            }
            c.clip(rect(0, 0, w, h));
            let most = self.most();
            if most > 0.0 {
                let (track, all) = ((l.bottom - l.top - px(12)) as f64, most + (l.bottom - l.top) as f64);
                let th = (track * (l.bottom - l.top) as f64 / all).max(px(24) as f64);
                let y = l.top + px(6) + ((track - th) * self.scroll.get().pos / most) as i32;
                let x = if self.rtl { l.left + px(3) } else { l.right - px(6) };
                c.round(rect(x, y, px(3), th as i32), px(2) as f32, t.dim.a(0.5));
            }
            c.ring(l, rad, px(1) as f32, t.line);
        }
        let ring = |c: &mut Canvas, p: Part, r: RECT, rad: f32| {
            if self.keys.get() && self.focus.get() == Some(p) {
                let o = px(3);
                c.ring(RECT { left: r.left - o, top: r.top - o, right: r.right + o, bottom: r.bottom + o }, rad + o as f32, px(2) as f32, t.accent);
            }
        };
        for (p, r, glow) in self.parts.borrow().iter() {
            let down = self.hot.get() == Some(*p) && unsafe { GetKeyState(VK_LBUTTON.0 as i32) } < 0;
            match p {
                Part::Button(i) => {
                    button(&mut c, f, t, *r, &s.buttons[*i].1, *i == 0 && s.cards.is_empty(), *glow, down);
                    ring(&mut c, *p, *r, px(16) as f32);
                }
                Part::Side => {
                    button(&mut c, f, t, *r, s.side.as_ref().map_or("", |b| &b.0), false, *glow, down);
                    ring(&mut c, *p, *r, px(16) as f32);
                }
                Part::Tile(i) => {
                    c.round(*r, px(10) as f32, t.hover.a(0.7));
                    tile(&mut c, f, t, self.dpi, *r, &s.tiles[*i], *glow, down);
                    ring(&mut c, *p, *r, px(10) as f32);
                }
                Part::Card(i) => {
                    let (card, rad) = (&s.cards[*i], px(14) as f32);
                    c.round(*r, rad, t.field);
                    c.round(*r, rad, t.accent.a(0.10 * *glow + if down { 0.08 } else { 0.0 }));
                    c.ring(*r, rad, 1.0, t.line);
                    c.ring(*r, rad, px(3) as f32 / 2.0, t.accent.a(*glow));
                    ring(&mut c, *p, *r, rad);
                    let (mid, size) = ((r.left + r.right) / 2, px(56));
                    sign(&mut c, card.sign, rect(mid - size / 2, r.top + px(18), size, size), f, t);
                    c.line(f.bold, &card.name, RECT { top: r.top + px(82), bottom: r.top + px(104), ..*r }, DT_CENTER, t.text);
                    let note = RECT { left: r.left + px(12), top: r.top + px(106), right: r.right - px(12), bottom: r.bottom };
                    c.text(f.small, &wide(&card.note), note, DT_CENTER | DT_WORDBREAK | go & DT_RTLREADING, t.dim);
                }
                Part::Check(i) => {
                    let b = rect(0, r.top + (r.bottom - r.top - px(20)) / 2, px(20), px(20));
                    let b = if self.rtl { RECT { left: r.right - px(20), right: r.right, ..b } } else { RECT { left: r.left, right: r.left + px(20), ..b } };
                    if self.checks.borrow()[*i] {
                        c.round(b, px(6) as f32, t.accent);
                        c.line(f.icon, glyph::CHECK, b, DT_CENTER, t.on_accent);
                    } else {
                        c.round(b, px(6) as f32, t.hover.a(*glow));
                        c.ring(b, px(6) as f32, px(1).max(1) as f32, t.dim);
                    }
                    ring(&mut c, *p, b, px(6) as f32);
                    let l = if self.rtl { RECT { right: r.right - px(30), ..*r } } else { RECT { left: r.left + px(30), ..*r } };
                    let text = &s.checks[*i].0;
                    let th = measure(f.ui, text, l.right - l.left, true).1;
                    let l = RECT { top: l.top + (l.bottom - l.top - th) / 2, ..l };
                    c.text(f.ui, &wide(text), l, go | DT_WORDBREAK, t.text);
                }
                Part::Row(_) => {}
            }
        }
        c.finish(theme::corner() * self.dpi as f32 / 96.0, (theme::corner() > 0.0).then_some(t.line));
        c.show(dc, rect(0, 0, w, h));
    }
}

/// An icon with a small caption under it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn tile(c: &mut Canvas, f: &Fonts, t: &Theme, dpi: i32, r: RECT, it: &Item, glow: f32, down: bool) {
    let px = |v: i32| v * dpi / 96;
    let (rad, on) = (px(10) as f32, it.tick == Tick::On);
    if on {
        c.round(r, rad, t.mark.a(0.75));
    }
    c.round(r, rad, t.hover.a(glow + if down { 0.7 } else { 0.0 }));
    c.line(f.mid, it.glyph, RECT { top: r.top + px(10), bottom: r.top + px(34), ..r }, DT_CENTER, if on { t.accent } else { t.text });
    let label = RECT { left: r.left + px(5), top: r.top + px(39), right: r.right - px(5), bottom: r.bottom };
    c.text(f.small, &wide(&it.text), label, DT_CENTER | DT_WORDBREAK | DT_END_ELLIPSIS | start(lang::now().rtl()) & DT_RTLREADING, if on { t.accent } else { t.text });
}
/// Height that fits the longest caption in tiles of width `w`.
fn tile_h(f: &Fonts, v: &[Item], w: i32, dpi: i32) -> i32 {
    let px = |v: i32| v * dpi / 96;
    px(48) + v.iter().map(|i| measure(f.small, &i.text, w - px(10), true).1).max().unwrap_or(0)
}

/// The program's own icon at any size.
pub(crate) fn app_icon(c: &Canvas, x: i32, y: i32, size: i32) {
    unsafe {
        let inst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        if let Ok(h) = LoadImageW(Some(inst), PCWSTR(1 as *const u16), IMAGE_ICON, size, size, LR_DEFAULTCOLOR) {
            let _ = DrawIconEx(c.dc, x, y, HICON(h.0), size, size, 0, None, DI_NORMAL);
            let _ = DestroyIcon(HICON(h.0));
        }
    }
}

/// The round pictures on the language cards.
fn sign(c: &mut Canvas, s: Sign, r: RECT, f: &Fonts, t: &Theme) {
    const RED: u32 = 0xC8102E;
    match s {
        Sign::Vietnam => c.disc(r, |x, y| {
            // Inside a five-pointed star: fold the angle into one half of a point, then compare with its edge.
            let (len, step) = (x.hypot(y + 0.03), std::f32::consts::TAU / 5.0);
            let a = ((x.atan2(-y - 0.03) + step * 5.5).rem_euclid(step) - step / 2.0).abs();
            let (px, py) = (len * a.cos(), len * a.sin());
            let (tip, notch) = (0.62f32, 0.62 * 0.381_966);
            let (nx, ny) = (notch * (step / 2.0).cos(), notch * (step / 2.0).sin());
            if (px - tip) * ny - py * (nx - tip) < 0.0 { 0xFFE03A } else { 0xDA251D }
        }),
        Sign::Britain => c.disc(r, |x, y| {
            let (ex, ey) = (x.signum() * 0.707, y.signum() * 0.707);
            let side = y * ex - x * ey;
            let cross = x.abs().min(y.abs());
            match () {
                _ if cross < 0.19 => RED,
                _ if cross < 0.32 => 0xFFFFFF,
                _ if side < 0.0 && side > -0.13 => RED,
                _ if side.abs() < 0.20 => 0xFFFFFF,
                _ => 0x012169,
            }
        }),
        Sign::Icon(g) => {
            c.round(r, (r.right - r.left) as f32 / 2.0, t.accent);
            c.line(f.big, g, r, DT_CENTER, t.on_accent);
        }
    }
}

/// Draws the hint of an empty text box; the system's own ignores our colours.
pub(crate) unsafe fn hint(h: HWND, font: HFONT, c: Rgba, text: &str) {
    if GetWindowTextLengthW(h) != 0 {
        return;
    }
    let (dc, mut r) = (GetDC(Some(h)), RECT::default());
    let _ = GetClientRect(h, &mut r);
    let old = SelectObject(dc, font.into());
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, c.gdi());
    DrawTextW(dc, &mut wide(text), &mut r, start(lang::now().rtl()) | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
    SelectObject(dc, old);
    ReleaseDC(Some(h), dc);
}
unsafe extern "system" fn find_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    let Some(d) = GetParent(h).ok().and_then(dialog) else { return DefSubclassProc(h, msg, wp, lp) };
    match msg {
        WM_PAINT => {
            let r = DefSubclassProc(h, msg, wp, lp);
            hint(h, d.fonts.ui, d.look.dim, &d.spec.find);
            return r;
        }
        WM_MOUSEWHEEL => return SendMessageW(d.hwnd.get(), msg, Some(wp), Some(lp)),
        WM_CHAR if matches!(wp.0, 9 | 10 | 13 | 27) => return LRESULT(0),
        _ => {}
    }
    DefSubclassProc(h, msg, wp, lp)
}
fn dialog(h: HWND) -> Option<Rc<Dlg>> {
    OPEN.with(|o| o.borrow().iter().find(|x| x.0 == h.0 as isize).map(|x| x.1.clone()))
}

/// Moves a hover value towards 0 or 1. Returns true while it is still changing.
pub(crate) fn fade(v: &mut f32, on: bool, dt: f64) -> bool {
    let (to, was) = (on as i32 as f32, *v);
    let d = dt as f32 / 0.11;
    *v = if to > was { (was + d).min(to) } else { (was - d).max(to) };
    *v != to
}
pub(crate) fn track_leave(h: HWND) {
    unsafe {
        let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
    }
}
pub(crate) fn xy(l: LPARAM) -> (i32, i32) {
    (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32)
}

unsafe extern "system" fn dlg_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let d = dialog(h);
    match msg {
        WM_NCCALCSIZE if wp.0 != 0 => return LRESULT(0),
        WM_NCACTIVATE => return DefWindowProcW(h, msg, wp, LPARAM(-1)),
        WM_ERASEBKGND => return LRESULT(1),
        _ => {}
    }
    let Some(d) = d else { return DefWindowProcW(h, msg, wp, lp) };
    match msg {
        WM_NCHITTEST => {
            let (x, y) = xy(lp);
            let mut p = POINT { x, y };
            let _ = ScreenToClient(h, &mut p);
            // Empty space at the top drags the dialog.
            let free = p.y < d.text.get()[0].bottom && d.hit(p.x, p.y).is_none();
            return LRESULT(if free { HTCAPTION } else { HTCLIENT } as isize);
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            d.paint(BeginPaint(h, &mut ps));
            let _ = EndPaint(h, &ps);
        }
        WM_CTLCOLOREDIT => {
            let dc = HDC(wp.0 as *mut _);
            SetTextColor(dc, d.look.text.gdi());
            SetBkColor(dc, d.look.field.gdi());
            return LRESULT(d.brush.0 as isize);
        }
        WM_COMMAND if (wp.0 >> 16) as u32 == EN_CHANGE && !d.edit.get().is_invalid() && d.spec.field.is_none() => {
            let _ = InvalidateRect(Some(d.edit.get()), None, true);
            d.filter();
        }
        WM_LBUTTONDBLCLK if matches!(d.hot.get(), Some(Part::Row(_))) => d.press(Part::Button(0)),
        WM_MOUSEMOVE => {
            track_leave(h);
            let (x, y) = xy(lp);
            let p = d.hit(x, y);
            if d.hot.replace(p) != p {
                d.redraw();
            }
        }
        WM_MOUSELEAVE => {
            d.hot.set(None);
            d.redraw();
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            SetCapture(h);
            d.keys.set(false);
            if let Some(Part::Row(i)) = d.hot.get() {
                d.choose(i);
            }
            d.redraw();
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            let (x, y) = xy(lp);
            if let Some(p) = d.hit(x, y).filter(|p| !matches!(p, Part::Row(_)) && d.hot.get() == Some(*p)) {
                d.press(p);
            }
            d.redraw();
        }
        WM_MOUSEWHEEL => {
            let mut s = d.scroll.get();
            s.to(s.target - (wp.0 >> 16) as i16 as f64 / 120.0 * 3.0 * d.row() as f64, d.most(), !theme::calm_motion());
            d.scroll.set(s);
            d.redraw();
        }
        WM_CLOSE => d.done.set(Some(CANCEL)),
        _ => return DefWindowProcW(h, msg, wp, lp),
    }
    LRESULT(0)
}

// ---------------------------------------------------------------- menus

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Tick {
    #[default]
    None,
    Off,
    On,
}
#[derive(Clone, Default, Debug)]
pub struct Item {
    /// 0 draws a separator.
    pub id: u16,
    pub glyph: &'static str,
    pub text: String,
    pub key: &'static str,
    pub tick: Tick,
}
impl Item {
    pub fn new(id: u16, glyph: &'static str, text: &str) -> Item {
        // "…" says that a window follows; under an icon it is only noise.
        Item { id, glyph, text: text.trim_end_matches('…').trim_end().into(), key: "", tick: Tick::None }
    }
    pub fn on(self, on: bool) -> Item {
        Item { tick: if on { Tick::On } else { Tick::Off }, ..self }
    }
}

struct Menu {
    hwnd: Cell<HWND>,
    items: Vec<Item>,
    rows: Vec<RECT>,
    /// Tiles per line, 0 for a plain list.
    cols: i32,
    look: Theme,
    fonts: Fonts,
    dpi: i32,
    size: (i32, i32),
    hot: Cell<Option<usize>>,
    done: Cell<Option<u16>>,
}

/// Shows a menu with its corner at `at` and waits. Returns the chosen id, or 0.
/// `hang_left`: `at` is the right edge, for buttons at the right end of a bar.
/// `cols`: show icons with captions, this many per line.
pub fn menu(owner: HWND, mode: Mode, dpi: i32, items: Vec<Item>, cols: i32, at: POINT, hang_left: bool) -> u16 {
    unsafe {
        let inst = class(w!("FileWispMenu"), Some(menu_proc));
        let fonts = Fonts::new(dpi);
        let px = |v: i32| v * dpi / 96;
        let text = items.iter().map(|i| measure(fonts.ui, &i.text, 9999, false).0).max().unwrap_or(0);
        let keys = items.iter().map(|i| measure(fonts.small, i.key, 9999, false).0).max().unwrap_or(0);
        let mut w = px(40) + text + if keys > 0 { px(28) + keys } else { 0 } + px(20);
        let mut y = px(6);
        let rows: Vec<RECT> = if cols > 0 {
            // Captions on one line if that does not make the tiles too wide, otherwise on two.
            let line = measure(fonts.small, "Ág", 99, false).1;
            let word = |t: i32| items.iter().all(|i| i.text.split(' ').all(|x| measure(fonts.small, x, 9999, false).0 <= t - px(10)));
            let fits = |t: i32, n: i32| tile_h(&fonts, &items, t, dpi) <= px(48) + n * line + 2 && word(t);
            let t = (88..=124).step_by(4).map(px).find(|t| fits(*t, 1)).or_else(|| (88..168).step_by(8).map(px).find(|t| fits(*t, 2))).unwrap_or(px(168));
            let (h, edge) = (tile_h(&fonts, &items, t, dpi), px(8));
            w = cols * t + (cols - 1) * px(4) + 2 * edge;
            let v: Vec<RECT> = (0..items.len() as i32).map(|i| flip(rect(edge + i % cols * (t + px(4)), edge + i / cols * (h + px(4)), t, h), w, lang::now().rtl())).collect();
            y = v.last().map_or(0, |r| r.bottom) + px(2);
            v
        } else {
            items
                .iter()
                .map(|i| {
                    let h = if i.id == 0 { px(9) } else { px(30) };
                    y += h;
                    rect(px(6), y - h, w - px(12), h)
                })
                .collect()
        };
        let h = y + px(6);
        let m = monitor(at);
        let mut x = if hang_left { at.x - w } else { at.x };
        let mut top = at.y;
        if top + h > m.bottom {
            top = if at.y - h >= m.top { at.y - h } else { m.bottom - h };
        }
        x = x.min(m.right - w).max(m.left);
        let me = Rc::new(Menu { hwnd: Cell::new(HWND::default()), items, rows, cols, look: Theme::pick(mode), fonts, dpi, size: (w, h), hot: Cell::new(None), done: Cell::new(None) });
        let style = WS_POPUP | WS_CAPTION | WS_THICKFRAME;
        let Ok(hwnd) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, w!("FileWispMenu"), None, style, x, top.max(m.top), w, h, Some(owner), None, Some(inst), None) else {
            return 0;
        };
        me.hwnd.set(hwnd);
        MENU.with(|m| *m.borrow_mut() = Some(me.clone()));
        theme::frame(hwnd);
        theme::paint_frame(hwnd, &me.look);
        let _ = SetWindowPos(hwnd, None, x, top.max(m.top), w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
        let mut m = MSG::default();
        while me.done.get().is_none() {
            if GetMessageW(&mut m, None, 0, 0).0 <= 0 {
                PostQuitMessage(m.wParam.0 as i32);
                break;
            }
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        MENU.with(|m| *m.borrow_mut() = None);
        let _ = DestroyWindow(hwnd);
        me.done.get().unwrap_or(0)
    }
}

impl Menu {
    fn paint(&self, dc: HDC) {
        let ((w, h), t, f, px, rtl) = (self.size, &self.look, &self.fonts, |v: i32| v * self.dpi / 96, lang::now().rtl());
        let Some(mut c) = Canvas::new(w, h) else { return };
        let back = if t.dark { t.bar } else { t.list };
        c.clear(rect(0, 0, w, h), back);
        for (i, (it, r)) in self.items.iter().zip(&self.rows).enumerate() {
            if self.cols > 0 {
                tile(&mut c, f, t, self.dpi, *r, it, (self.hot.get() == Some(i)) as i32 as f32, false);
                continue;
            }
            if it.id == 0 {
                c.fill(rect(px(14), (r.top + r.bottom) / 2, w - px(28), 1), t.line);
                continue;
            }
            if self.hot.get() == Some(i) {
                c.round(*r, px(8) as f32, t.hover);
                c.round(*r, px(8) as f32, t.hover.a(0.5));
            }
            let color = if it.tick == Tick::On { t.accent } else { t.text };
            c.line(f.icon, it.glyph, flip(RECT { left: r.left + px(4), right: r.left + px(30), ..*r }, w, rtl), DT_CENTER, color);
            c.line(f.ui, &it.text, flip(RECT { left: px(40), right: w - px(18), ..*r }, w, rtl), start(rtl), color);
            c.line(f.small, it.key, flip(RECT { left: px(40), right: w - px(18), ..*r }, w, rtl), if rtl { DT_LEFT } else { DT_RIGHT }, t.dim);
        }
        c.finish(theme::corner() * self.dpi as f32 / 96.0, (theme::corner() > 0.0).then_some(t.line));
        c.show(dc, rect(0, 0, w, h));
    }
    fn go(&self, by: i32) {
        let n = self.items.len() as i32;
        let mut i = self.hot.get().map_or(if by > 0 { -by } else { n }, |i| i as i32);
        for _ in 0..n {
            i = (i + by).rem_euclid(n);
            if self.items[i as usize].id != 0 {
                return self.light(Some(i as usize));
            }
        }
    }
    fn light(&self, i: Option<usize>) {
        if self.hot.replace(i) != i {
            unsafe {
                let _ = InvalidateRect(Some(self.hwnd.get()), None, false);
            }
        }
    }
    fn hit(&self, lp: LPARAM) -> Option<usize> {
        let (x, y) = xy(lp);
        self.rows.iter().position(|r| inside(r, x, y)).filter(|i| self.items[*i].id != 0)
    }
}

unsafe extern "system" fn menu_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCCALCSIZE if wp.0 != 0 => return LRESULT(0),
        WM_NCACTIVATE => return DefWindowProcW(h, msg, wp, LPARAM(-1)),
        WM_NCHITTEST => return LRESULT(HTCLIENT as isize),
        WM_ERASEBKGND => return LRESULT(1),
        _ => {}
    }
    let Some(m) = MENU.with(|m| m.borrow().clone()).filter(|m| m.hwnd.get() == h) else { return DefWindowProcW(h, msg, wp, lp) };
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            m.paint(BeginPaint(h, &mut ps));
            let _ = EndPaint(h, &ps);
        }
        WM_MOUSEMOVE => {
            track_leave(h);
            m.light(m.hit(lp));
        }
        WM_MOUSELEAVE => m.light(None),
        WM_LBUTTONUP | WM_RBUTTONUP => {
            if let Some(i) = m.hit(lp) {
                m.done.set(Some(m.items[i].id));
            }
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => match VIRTUAL_KEY(wp.0 as u16) {
            VK_DOWN => m.go(m.cols.max(1)),
            VK_UP => m.go(-m.cols.max(1)),
            VK_RIGHT | VK_LEFT if m.cols > 0 => m.go(if (wp.0 == VK_RIGHT.0 as usize) != lang::now().rtl() { 1 } else { -1 }),
            VK_TAB => m.go(1),
            VK_RETURN | VK_SPACE => {
                if let Some(i) = m.hot.get() {
                    m.done.set(Some(m.items[i].id));
                }
            }
            VK_ESCAPE | VK_F10 | VK_MENU | VK_LEFT => m.done.set(Some(0)),
            _ => {}
        },
        WM_ACTIVATE if wp.0 & 0xFFFF == WA_INACTIVE as usize => {
            if m.done.get().is_none() {
                m.done.set(Some(0));
            }
        }
        WM_CLOSE => m.done.set(Some(0)),
        _ => return DefWindowProcW(h, msg, wp, lp),
    }
    LRESULT(0)
}
