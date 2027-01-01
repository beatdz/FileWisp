//! The main window. Everything except the search box is drawn by us on one canvas.

mod export;
mod paint;

use crate::boxes::{fade, menu, track_leave, window_text, xy, Item};
use crate::canvas::*;
use crate::config::Config;
use crate::dialogs::{self, Leave};
use crate::engine::{Ask, Engine, Notify, Phase};
use crate::format::{self, date, group, human};
use crate::index::NONE;
use crate::lang::{self, t, tf, K};
use crate::list::{Scroll, Sel};
use crate::query::Opts;
use crate::search::{Results, Sort};
use crate::setup::{self, RUN, VERSION};
use crate::shell::{self, Icons, Picked, WPath};
use crate::theme::{self, glyph, Fonts, Mode, Theme};
use crate::util::*;
use paint::{Geo, Row};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVE_FILE_FLAGS};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::{OleFlushClipboard, OleInitialize, CF_UNICODETEXT};
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcess, SetProcessWorkingSetSize};
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASS: PCWSTR = w!("FileWispWindow");
const TITLE: &str = "FileWisp";
const HOTKEY: &str = "Ctrl+Alt+F";

/// The most files that are handed to Explorer at once.
const MOST: usize = 10_000;
/// Up to this many selected items are found again when the list refreshes itself.
const FOLLOW: usize = 200;

const WM_RESULTS: u32 = WM_APP + 1;
const WM_PHASE: u32 = WM_APP + 2;
const WM_TRAY: u32 = WM_APP + 3;
const WM_SHOWME: u32 = WM_APP + 4;
const WM_ICONS: u32 = WM_APP + 5;
const WM_ASKADMIN: u32 = WM_APP + 6;
/// The installer tells us to exit. This number must never change between versions.
const WM_QUITNOW: u32 = WM_APP + 7;
const WM_NOTE: u32 = WM_APP + 8;
/// Lets test scripts read counters: 0 results, 1 selected, 2 current row, 3 first visible row.
const WM_COUNT: u32 = WM_APP + 9;

const T_SCAN: usize = 1;
const T_DEVICE: usize = 2;
const T_SAVE: usize = 3;
const T_TRIM: usize = 4;
const T_TOAST: usize = 5;

const ID_OPEN: u16 = 100;
const ID_REVEAL: u16 = 101;
const ID_COPYPATH: u16 = 102;
const ID_CLOSE: u16 = 103;
const ID_EXIT: u16 = 104;
const ID_FOCUS: u16 = 105;
const ID_SHOW: u16 = 106;
const ID_EXPORT: u16 = 107;
const ID_FILTER: u16 = 200;
const ID_THEME: u16 = 320;
const ID_LANG: u16 = 330;
const ID_SETTINGS: u16 = 331;
const ID_ADVANCED: u16 = 332;
const ID_REBUILD: u16 = 403;
const ID_UNINSTALL: u16 = 404;
const ID_INSTALL: u16 = 405;
const ID_EXCLUDE: u16 = 406;
const ID_HELP: u16 = 500;
const ID_ABOUT: u16 = 501;

/// Caption, query, icon.
const FILTERS: [(K, &str, &str); 8] = [
    (K::f_all, "", glyph::ALL),
    (K::f_folder, "folder:", glyph::FOLDER),
    (K::f_pic, "pic:", glyph::PICTURE),
    (K::f_video, "video:", glyph::VIDEO),
    (K::f_audio, "audio:", glyph::AUDIO),
    (K::f_doc, "doc:", glyph::DOCUMENT),
    (K::f_zip, "zip:", glyph::ARCHIVE),
    (K::f_exe, "exe:", glyph::PROGRAM),
];
const COLS: [(K, Sort); 4] = [(K::c_name, Sort::Name), (K::c_path, Sort::Path), (K::c_size, Sort::Size), (K::c_date, Sort::Date)];
const MODES: [(K, Mode, &str); 3] = [(K::m_light, Mode::Light, glyph::SUN), (K::m_dark, Mode::Dark, glyph::MOON), (K::m_auto, Mode::Auto, glyph::SCREEN)];

/// Something the mouse can be over.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum At {
    #[default]
    None,
    Brand,
    Search,
    Clear,
    Menu,
    Min,
    Max,
    Close,
    Chip(usize),
    More,
    Status,
    Head(usize),
    Split(usize),
    Row(usize),
    List,
    Bar,
    Button,
}

struct App {
    hwnd: HWND,
    edit: HWND,
    tip: HWND,
    dpi: Cell<i32>,
    look: Cell<Theme>,
    fonts: RefCell<Rc<Fonts>>,
    brush: Cell<HBRUSH>,
    canvas: RefCell<Option<Canvas>>,
    strips: RefCell<Option<paint::Strips>>,
    geo: RefCell<Rc<Geo>>,
    engine: OnceCell<Arc<Engine>>,
    results: RefCell<Arc<Results>>,
    rows: RefCell<HashMap<usize, Rc<Row>>>,
    icons: RefCell<Icons>,
    images: isize,
    icon_size: (i32, i32),
    cfg: RefCell<Config>,
    filter: Cell<usize>,

    sel: RefCell<Sel>,
    /// Keyboard row, and where a Shift selection starts.
    cur: Cell<usize>,
    anchor: Cell<usize>,
    /// The keyboard is in the list, not in the search box.
    in_list: Cell<bool>,
    /// Show the focus ring only while the keyboard is being used.
    keys: Cell<bool>,
    scroll: Cell<Scroll>,
    mouse: Cell<Option<(i32, i32)>>,
    hot: Cell<At>,
    down: Cell<At>,
    /// Where the button went down on a row, for dragging files out.
    press: Cell<Option<(i32, i32)>>,
    /// A click on a selected row selects only that row when the button comes up without a drag.
    later: Cell<Option<usize>>,
    grab: Cell<i32>,
    glow: RefCell<Vec<(At, f32)>>,
    last: Cell<Option<Instant>>,
    status: RefCell<(String, bool)>,
    toast: RefCell<String>,
    tip_text: RefCell<Vec<u16>>,
    has_text: Cell<bool>,
    /// A query is on its way, so "nothing found" would be premature.
    waiting: Cell<bool>,
    rename: Cell<Option<(usize, HWND)>>,
    /// Results that arrived during a rename wait until it is over.
    held: Cell<Option<bool>>,
    /// Enter was pressed while the search was still running: open the first result when it is there.
    enter: Cell<Option<Instant>>,
    menu_open: Cell<bool>,
    menu_gone: Cell<Option<Instant>>,
    busy: Cell<bool>,
    asked: Cell<bool>,
    warned: Cell<bool>,
    dir: PathBuf,
    taskbar: u32,
}

thread_local! {
    static APP: OnceCell<&'static App> = const { OnceCell::new() };
}
fn app() -> Option<&'static App> {
    APP.with(|a| a.get().copied())
}

struct Post(isize);
impl Post {
    fn send(&self, m: u32, w: usize) {
        unsafe {
            let _ = PostMessageW(Some(HWND(self.0 as *mut _)), m, WPARAM(w), LPARAM(0));
        }
    }
}
impl Notify for Post {
    fn results(&self, live: bool) {
        self.send(WM_RESULTS, live as usize)
    }
    fn phase(&self) {
        self.send(WM_PHASE, 0)
    }
}

fn send(h: HWND, m: u32, w: usize, l: isize) -> isize {
    unsafe { SendMessageW(h, m, Some(WPARAM(w)), Some(LPARAM(l))).0 }
}
fn key_down(k: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(k.0 as i32) < 0 }
}

/// A message from a background thread: (is an error, text).
static NOTE: Mutex<Option<(bool, String)>> = Mutex::new(None);

fn why(code: u32) -> String {
    if code <= 1 { t(K::e_unknown).into() } else { std::io::Error::from_raw_os_error(code as i32).to_string() }
}

/// Asks a running copy to exit and waits for it.
fn close_running() {
    unsafe {
        if let Ok(h) = FindWindowW(CLASS, None) {
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            let _ = PostMessageW(Some(h), WM_QUITNOW, WPARAM(0), LPARAM(0));
            setup::wait_pid(pid);
        }
    }
}

fn open_installed(args: &[&str]) -> bool {
    match std::process::Command::new(setup::exe()).args(args).spawn() {
        Ok(c) => unsafe {
            let _ = AllowSetForegroundWindow(c.id());
            true
        },
        Err(_) => false,
    }
}

fn install_arg() -> String {
    format!("--install {}", crate::svc::my_sid())
}

/// Loads the settings and applies language and menu colours.
fn settings() -> (PathBuf, Config) {
    let dir = setup::data_dir();
    let cfg = Config::load(&dir.join("config.ini"));
    lang::set(cfg.lang.as_deref().unwrap_or(""));
    theme::menus(&Theme::pick(cfg.theme));
    (dir, cfg)
}

/// A downloaded copy was started although the program is installed: update if this file is newer, then switch to the installed one.
fn hand_over(hidden: bool, mode: Mode) -> bool {
    let Some(have) = setup::installed().filter(|_| !setup::running_installed()) else { return false };
    if setup::newer(VERSION, &have) && !hidden && dialogs::yes(None, mode, t(K::update_title).into(), tf(K::update_text, &[&have, VERSION]), K::b_update) {
        close_running();
        match shell::elevate(HWND::default(), &install_arg(), true) {
            Ok(0) | Err(_) => {}
            Ok(c) => dialogs::tell(None, mode, &tf(K::e_install, &[&why(c)])),
        }
    }
    open_installed(if hidden { &["--hidden"] } else { &[] })
}

/// `--uninstall`: started by Windows Settings or from our menu.
pub fn uninstall() {
    let (_, cfg) = settings();
    if !dialogs::yes(None, cfg.theme, t(K::un_title).into(), t(K::un_text).into(), K::b_uninstall) {
        return;
    }
    close_running();
    match shell::elevate(HWND::default(), "--uninstall-admin", true) {
        Ok(0) => {
            setup::forget_user();
            dialogs::tell(None, cfg.theme, t(K::un_done));
        }
        Ok(c) => dialogs::tell(None, cfg.theme, &tf(K::e_uninstall, &[&why(c)])),
        Err(_) => {} // the user said No to the permission prompt
    }
}

pub fn run(hidden: bool) {
    let (dir, mut cfg) = settings();
    if hand_over(hidden, cfg.theme) {
        return;
    }
    unsafe {
        // Already running: bring that window up.
        let _one = CreateMutexW(None, false, w!("Local\\FileWisp.one"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(h) = FindWindowW(CLASS, None) {
                let mut pid = 0;
                GetWindowThreadProcessId(h, Some(&mut pid));
                let _ = AllowSetForegroundWindow(pid);
                let _ = PostMessageW(Some(h), WM_SHOWME, WPARAM(0), LPARAM(0));
            }
            return;
        }
        let _ = OleInitialize(None);
        let _ = std::fs::create_dir_all(&dir);
        if cfg.lang.is_none() && !hidden {
            let tag = dialogs::welcome(cfg.theme).unwrap_or_default();
            lang::set(&tag);
            cfg.lang = Some(tag);
            cfg.save(&dir.join("config.ini"));
        }
        let inst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let icc = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_BAR_CLASSES };
        let _ = InitCommonControlsEx(&icc);
        let icon = |m: SYSTEM_METRICS_INDEX| {
            let s = GetSystemMetrics(m);
            HICON(LoadImageW(Some(inst), PCWSTR(1 as *const u16), IMAGE_ICON, s, s, LR_SHARED).unwrap_or_default().0)
        };
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(wndproc),
            hInstance: inst,
            hIcon: icon(SM_CXICON),
            hIconSm: icon(SM_CXSMICON),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: CLASS,
            ..Default::default()
        });

        crate::log::init(dir.join("log.txt"));
        crate::log::put(&format!("started {VERSION}"));
        let style = WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN;
        let (d, title) = (CW_USEDEFAULT, WStr::new(TITLE));
        let Ok(hwnd) = CreateWindowExW(WINDOW_EX_STYLE(0), CLASS, title.p(), style, d, d, d, d, None, None, Some(inst), None) else { return };
        let es = WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32);
        let edit = CreateWindowExW(WINDOW_EX_STYLE(0), w!("EDIT"), None, es, 0, 0, 0, 0, Some(hwnd), None, Some(inst), None).unwrap_or_default();
        let tip_style = WS_POPUP | WINDOW_STYLE(TTS_NOPREFIX | TTS_ALWAYSTIP);
        let tip = CreateWindowExW(WS_EX_TOPMOST, w!("tooltips_class32"), None, tip_style, 0, 0, 0, 0, Some(hwnd), None, Some(inst), None).unwrap_or_default();
        theme::solid_child(edit);

        let dpi = (GetDpiForWindow(hwnd) as i32).max(96);
        let (post, images) = (Post(hwnd.0 as isize), shell::image_list() as isize);
        let (mut iw, mut ih) = (16, 16);
        let _ = ImageList_GetIconSize(HIMAGELIST(images), Some(&mut iw), Some(&mut ih));
        let look = Theme::pick(cfg.theme);
        let a: &'static App = Box::leak(Box::new(App {
            hwnd,
            edit,
            tip,
            dpi: Cell::new(dpi),
            look: Cell::new(look),
            fonts: RefCell::new(Rc::new(Fonts::new(dpi))),
            brush: Cell::new(CreateSolidBrush(look.field.gdi())),
            canvas: RefCell::new(None),
            strips: RefCell::new(None),
            geo: Default::default(),
            engine: OnceCell::new(),
            results: RefCell::new(Arc::new(Results::empty())),
            rows: Default::default(),
            icons: RefCell::new(Icons::new(move || post.send(WM_ICONS, 0))),
            images,
            icon_size: (iw, ih),
            cfg: RefCell::new(cfg.clone()),
            filter: Cell::new(0),
            sel: Default::default(),
            cur: Cell::new(0),
            anchor: Cell::new(0),
            in_list: Cell::new(false),
            keys: Cell::new(false),
            scroll: Default::default(),
            mouse: Cell::new(None),
            hot: Cell::new(At::None),
            down: Cell::new(At::None),
            press: Cell::new(None),
            later: Cell::new(None),
            grab: Cell::new(0),
            glow: Default::default(),
            last: Cell::new(None),
            status: Default::default(),
            toast: Default::default(),
            tip_text: Default::default(),
            has_text: Cell::new(false),
            waiting: Cell::new(true),
            rename: Cell::new(None),
            held: Cell::new(None),
            enter: Cell::new(None),
            menu_open: Cell::new(false),
            menu_gone: Cell::new(None),
            busy: Cell::new(true),
            asked: Cell::new(false),
            warned: Cell::new(false),
            dir: dir.clone(),
            taskbar: RegisterWindowMessageW(w!("TaskbarCreated")),
        }));
        APP.with(|x| {
            let _ = x.set(a);
        });
        let e = Engine::start(dir, cfg.exclude.clone(), Box::new(Post(hwnd.0 as isize)));
        let _ = a.engine.set(e);

        let _ = SetWindowSubclass(edit, Some(edit_proc), 1, 0);
        let _ = SHAutoComplete(edit, SHACF_AUTOSUGGEST_FORCE_OFF | SHACF_AUTOAPPEND_FORCE_OFF); // makes Ctrl+Backspace work
        let tool = a.tool();
        send(tip, TTM_ADDTOOLW, 0, &tool as *const _ as isize);
        theme::frame(hwnd);
        a.restyle();
        a.tray(NIM_ADD);
        a.hotkey();
        if let Some([x, y, w, h]) = cfg.rect {
            let r = rect(x, y, w, h);
            // If that monitor is gone, let Windows choose the place.
            if !MonitorFromRect(&r, MONITOR_DEFAULTTONULL).is_invalid() {
                let _ = SetWindowPos(hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
            }
        } else {
            let _ = SetWindowPos(hwnd, None, 0, 0, a.px(980), a.px(640), SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE);
        }
        a.ask();
        if hidden {
            a.hide();
        } else {
            let _ = ShowWindow(hwnd, if cfg.maximized { SW_MAXIMIZE } else { SW_SHOWNORMAL });
            let _ = SetFocus(Some(edit));
        }
        SetTimer(Some(hwnd), T_SAVE, 15 * 60_000, None);

        let ctrl = FVIRTKEY | FCONTROL;
        let mut keys = vec![
            (ctrl, b'F' as u16, ID_FOCUS),
            (FVIRTKEY, VK_F3.0, ID_FOCUS),
            (FVIRTKEY, VK_F1.0, ID_HELP),
            (ctrl, b'W' as u16, ID_CLOSE),
            (ctrl, b'Q' as u16, ID_EXIT),
            (ctrl, b'S' as u16, ID_EXPORT),
            (ctrl | FSHIFT, b'C' as u16, ID_COPYPATH),
            (ctrl, VK_RETURN.0, ID_REVEAL),
        ];
        keys.extend((0..FILTERS.len() as u16).map(|i| (ctrl, b'1' as u16 + i, ID_FILTER + i)));
        let keys: Vec<ACCEL> = keys.into_iter().map(|(v, key, cmd)| ACCEL { fVirt: v, key, cmd }).collect();
        let acc = CreateAcceleratorTableW(&keys).unwrap_or_default();
        let mut m = MSG::default();
        loop {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                if m.message == WM_QUIT {
                    return;
                }
                if a.rename.get().is_none() && TranslateAcceleratorW(hwnd, acc, &m) != 0 {
                    continue;
                }
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            if a.animate() {
                let _ = UpdateWindow(hwnd);
                let _ = DwmFlush();
            } else {
                let _ = WaitMessage();
            }
        }
    }
}

impl App {
    fn eng(&self) -> &Arc<Engine> {
        self.engine.get().expect("the engine starts before the message loop")
    }
    fn mode(&self) -> Mode {
        self.cfg.borrow().theme
    }
    fn redraw(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }
    fn redraw_at(&self, r: RECT) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), Some(&r), false);
        }
    }
    fn redraw_list(&self) {
        self.redraw_at(self.geo.borrow().card);
    }
    fn redraw_top(&self) {
        let g = self.geo.borrow().clone();
        self.redraw_at(rect(0, 0, g.w, g.card.top));
    }

    /// Theme, language, text size or region changed: rebuild everything that depends on them.
    fn restyle(&self) {
        let look = Theme::pick(self.mode());
        self.look.set(look);
        theme::menus(&look);
        theme::paint_frame(self.hwnd, &look);
        format::reload();
        *self.fonts.borrow_mut() = Rc::new(Fonts::new(self.dpi.get()));
        let f = self.fonts.borrow().clone();
        unsafe {
            let old = self.brush.replace(CreateSolidBrush(look.field.gdi()));
            let _ = DeleteObject(old.into());
            let rtl = lang::now().rtl();
            let set = |i: WINDOW_LONG_PTR_INDEX, bits: u32| {
                let v = GetWindowLongW(self.edit, i) as u32;
                SetWindowLongW(self.edit, i, if rtl { v | bits } else { v & !bits } as i32);
            };
            set(GWL_STYLE, ES_RIGHT as u32);
            set(GWL_EXSTYLE, WS_EX_RTLREADING.0);
            let _ = SetWindowTheme(self.tip, if look.dark { w!("DarkMode_Explorer") } else { w!("Explorer") }, None);
        }
        send(self.edit, WM_SETFONT, f.input.0 as usize, 1);
        send(self.edit, EM_SETMARGINS, 3, 0);
        send(self.tip, WM_SETFONT, f.small.0 as usize, 0);
        send(self.tip, TTM_SETMAXTIPWIDTH, 0, self.px(700) as isize);
        send(self.tip, TTM_SETDELAYTIME, TTDT_AUTOPOP as usize, 20_000);
        *self.status.borrow_mut() = self.status_now();
        self.layout();
        unsafe {
            let _ = InvalidateRect(Some(self.edit), None, true);
        }
    }

    // ---- motion
    fn glow(&self, a: At) -> f32 {
        self.glow.borrow().iter().find(|g| g.0 == a).map_or(0.0, |g| g.1)
    }
    /// One frame. Returns false when nothing moves any more, so an idle window costs no CPU.
    fn animate(&self) -> bool {
        if unsafe { !IsWindowVisible(self.hwnd).as_bool() || IsIconic(self.hwnd).as_bool() } {
            self.last.set(None);
            return false;
        }
        let dt = self.last.get().map_or(0.008, |t| t.elapsed().as_secs_f64()).min(0.05);
        let mut s = self.scroll.get();
        let mut on = s.moving();
        if on {
            s.step(dt);
            self.scroll.set(s);
            self.hover();
            self.redraw_list();
        }
        let hot = self.hot.get();
        let moved: Vec<At> = {
            let mut g = self.glow.borrow_mut();
            let v = g.iter_mut().filter_map(|(a, v)| {
                let (was, more) = (*v, fade(v, *a == hot || *a == self.down.get(), dt));
                on |= more;
                (was != *v).then_some(*a)
            });
            let v = v.collect();
            g.retain(|g| g.1 > 0.0 || g.0 == hot);
            v
        };
        moved.into_iter().for_each(|a| self.redraw_at(self.spot(a)));
        self.last.set(on.then(Instant::now));
        on
    }

    /// Where `a` is painted.
    fn spot(&self, a: At) -> RECT {
        let g = self.geo.borrow().clone();
        match a {
            At::Clear => g.clear,
            At::Brand => g.brand,
            At::Menu | At::Min | At::Max | At::Close => g.buttons.iter().find(|b| b.0 == a).map_or(g.card, |b| b.1),
            At::Chip(i) => g.chips.iter().find(|c| c.0 == i).map_or(g.card, |c| c.1),
            At::More => g.more.unwrap_or(g.card),
            At::Button => g.button,
            At::Head(_) | At::Split(_) => RECT { bottom: g.head.bottom + 1, ..g.head },
            At::Row(i) => rect(g.card.left, self.row_y(i), g.card.right - g.card.left, self.row_h()),
            At::Bar => {
                let w = self.px(14);
                let x = if lang::now().rtl() { g.card.left } else { g.card.right - w };
                RECT { left: x, right: x + w, ..g.rows }
            }
            _ => RECT::default(),
        }
    }

    fn hit(&self, x: i32, y: i32) -> At {
        let g = self.geo.borrow().clone();
        if let Some(b) = g.buttons.iter().find(|b| inside(&b.1, x, y)) {
            return b.0;
        }
        if self.has_text.get() && inside(&g.clear, x, y) {
            return At::Clear;
        }
        if inside(&g.pill, x, y) {
            return At::Search;
        }
        if inside(&g.brand, x, y) {
            return At::Brand;
        }
        if let Some(c) = g.chips.iter().find(|c| inside(&c.1, x, y)) {
            return At::Chip(c.0);
        }
        if g.more.is_some_and(|m| inside(&m, x, y)) {
            return At::More;
        }
        if self.status.borrow().1 && inside(&g.status, x, y) {
            return At::Status;
        }
        if inside(&g.head, x, y) {
            if let Some(s) = g.splits.iter().find(|s| (x - s.0).abs() <= self.px(4)) {
                return At::Split(s.1);
            }
            return g.cols.iter().position(|c| x >= c.0 && x < c.1).map_or(At::List, At::Head);
        }
        if !inside(&g.rows, x, y) {
            return At::None;
        }
        if self.thumb().is_some() && inside(&self.spot(At::Bar), x, y) {
            return At::Bar;
        }
        let total = self.results.borrow().total;
        if total == 0 {
            let ask = self.eng().phase() == Phase::NeedAdmin && self.eng().index().is_none();
            return if ask && inside(&g.button, x, y) { At::Button } else { At::List };
        }
        let i = ((y - g.rows.top - self.px(4)) as f64 + self.scroll.get().pos) / self.row_h() as f64;
        if i >= 0.0 && (i as usize) < total { At::Row(i as usize) } else { At::List }
    }

    /// Works out what is under the mouse now; rows may have moved beneath it.
    fn hover(&self) {
        let at = self.mouse.get().map_or(At::None, |(x, y)| self.hit(x, y));
        let was = self.hot.replace(at);
        if was == at {
            return;
        }
        if !matches!(at, At::None | At::Row(_) | At::Head(_) | At::Split(_) | At::List | At::Search | At::Status) {
            let mut g = self.glow.borrow_mut();
            if !g.iter().any(|x| x.0 == at) {
                g.push((at, 0.0));
            }
        }
        for a in [was, at] {
            self.redraw_at(self.spot(a));
        }
        send(self.tip, TTM_POP, 0, 0);
    }

    // ---- searching
    fn ask(&self) {
        let text = window_text(self.edit);
        let title = if text.trim().is_empty() { TITLE.to_string() } else { format!("{} - {TITLE}", text.trim()) };
        unsafe {
            let _ = SetWindowTextW(self.hwnd, WStr::new(&title).p());
        }
        if self.has_text.replace(!text.is_empty()) == text.is_empty() {
            self.redraw_top();
        }
        self.enter.set(None);
        let c = self.cfg.borrow();
        self.eng().ask(Ask {
            text,
            filter: FILTERS[self.filter.get()].1.to_string(),
            opts: Opts { case: c.case, marks: c.marks },
            sort: c.sort,
            desc: c.desc,
        });
        self.waiting.set(self.eng().asking());
    }

    fn on_results(&self, live: bool) {
        if self.rename.get().is_some() {
            self.held.set(Some(live && self.held.get().unwrap_or(true)));
            return;
        }
        let old = self.results.borrow().clone();
        // A big selection cannot be carried over to a changed list, and must not vanish by itself either. So the
        // list stays as it is until the selection changes, see `show_status`.
        let big = self.sel.borrow().len() > FOLLOW;
        if live && big && self.eng().index().as_ref().is_some_and(|x| x.base.gen == old.gen) {
            self.held.set(Some(true));
            return;
        }
        self.held.set(None);
        let new = self.eng().results();
        let same = live && new.gen == old.gen && old.total > 0;
        // Remember items, not row numbers, so files that come and go don't shift the selection or the view.
        let (mut keep, mut cur, mut top) = (vec![], None, None);
        if same {
            let s = self.sel.borrow();
            if s.len() <= FOLLOW {
                keep = s.iter().filter_map(|i| old.get(i)).collect();
            }
            cur = old.get(self.cur.get());
            let at = self.scroll.get().pos;
            if at > 0.0 {
                let i = (at / self.row_h() as f64) as usize;
                top = old.get(i).map(|id| (i, id));
            }
        }
        self.icons.borrow_mut().forget(new.gen != old.gen);
        *self.results.borrow_mut() = new.clone();
        self.rows.borrow_mut().clear();
        self.waiting.set(self.eng().asking());
        {
            let mut s = self.sel.borrow_mut();
            s.clear();
            keep.into_iter().filter_map(|id| new.row_of(id)).for_each(|r| s.add(r, r + 1));
        }
        let cur = cur.and_then(|id| new.row_of(id)).unwrap_or(0);
        self.cur.set(cur);
        self.anchor.set(cur);
        let mut s = self.scroll.get();
        if same {
            if let Some((i, r)) = top.and_then(|(i, id)| Some((i, new.row_of(id)?))) {
                let d = (r as f64 - i as f64) * self.row_h() as f64;
                s.pos += d;
                s.target += d;
            }
            let most = self.max_scroll();
            s.pos = s.pos.clamp(0.0, most);
            s.target = s.target.clamp(0.0, most);
        } else {
            s = Scroll::default();
        }
        self.scroll.set(s);
        self.hover();
        self.redraw_list();
        self.show_status();
        if live && big {
            self.toast(t(K::e_rebuilt)); // the whole index was replaced, and the selection went with it
        }
        // Not if it took long: a file that opens out of nowhere is worse than pressing Enter again.
        if !self.waiting.get() && self.enter.take().is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
            self.open(false);
        }
    }

    fn show_status(&self) {
        if self.held.get().is_some() && self.rename.get().is_none() && self.sel.borrow().len() <= FOLLOW {
            self.held.set(None);
            unsafe {
                let _ = PostMessageW(Some(self.hwnd), WM_RESULTS, WPARAM(1), LPARAM(0));
            }
        }
        let s = self.status_now();
        if *self.status.borrow() != s {
            let was = self.geo.borrow().status;
            *self.status.borrow_mut() = s;
            // The filters give way when the text needs more room.
            let f = self.fonts.borrow().clone();
            let need = crate::boxes::measure(f.small, &self.status.borrow().0, 9999, false).0;
            let have = was.right - was.left;
            if need > have || need + self.px(80) < have {
                self.layout();
            } else {
                self.redraw_top();
            }
        }
        if self.results.borrow().total == 0 || self.busy.get() {
            self.redraw_list();
        }
        if !self.busy.get() && !self.warned.get() {
            let bad = self.eng().bad_drives();
            if !bad.is_empty() {
                self.warned.set(true);
                let v: Vec<String> = bad.iter().map(|(l, e)| tf(K::skipped, &[&(*l as char).to_string(), e])).collect();
                self.toast(&v.join("\n"));
            }
        }
    }

    /// A short message that goes away by itself.
    fn toast(&self, s: &str) {
        *self.toast.borrow_mut() = s.into();
        unsafe {
            SetTimer(Some(self.hwnd), T_TOAST, 6000, None);
        }
        self.redraw_list();
    }

    // ---- moving around
    fn focus(&self, list: bool) {
        self.in_list.set(list);
        unsafe {
            let _ = SetFocus(Some(if list { self.hwnd } else { self.edit }));
        }
        self.redraw();
    }
    /// Scrolls by the smallest amount that shows row `i` completely.
    fn reveal(&self, i: usize) {
        let (r, h) = (self.geo.borrow().rows, self.row_h() as f64);
        let see = (r.bottom - r.top - self.px(8)) as f64;
        let top = i as f64 * h;
        let mut s = self.scroll.get();
        let to = s.target.min(top).max(top + h - see);
        s.to(to, self.max_scroll(), !theme::calm_motion());
        self.scroll.set(s);
    }
    fn go(&self, to: i64, extend: bool, only_move: bool) {
        let total = self.results.borrow().total;
        if total == 0 {
            return;
        }
        let i = to.clamp(0, total as i64 - 1) as usize;
        self.cur.set(i);
        if extend {
            let a = self.anchor.get().min(total - 1);
            self.sel.borrow_mut().only(a.min(i), a.max(i) + 1);
        } else if !only_move {
            self.anchor.set(i);
            self.sel.borrow_mut().only(i, i + 1);
        }
        self.reveal(i);
        self.redraw_list();
        self.show_status();
    }
    fn page(&self) -> i64 {
        let r = self.geo.borrow().rows;
        ((r.bottom - r.top) / self.row_h() - 1).max(1) as i64
    }
    fn wheel(&self, wp: WPARAM) {
        let mut lines = 3u32;
        unsafe {
            let _ = SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, Some(&mut lines as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        }
        let lines = if lines > 100 { self.page() as f64 } else { lines as f64 };
        self.end_rename(true);
        let mut s = self.scroll.get();
        s.to(s.target - (wp.0 >> 16) as i16 as f64 / 120.0 * lines * self.row_h() as f64, self.max_scroll(), !theme::calm_motion());
        self.scroll.set(s);
        self.redraw_list();
    }

    fn list_key(&self, k: VIRTUAL_KEY) -> bool {
        let (ctrl, shift, cur) = (key_down(VK_CONTROL), key_down(VK_SHIFT), self.cur.get() as i64);
        self.keys.set(true);
        match k {
            // Up from the first row goes back to the search box.
            VK_UP if cur == 0 && !shift && !ctrl => self.to_edit(),
            VK_UP => self.go(cur - 1, shift, ctrl),
            VK_DOWN => self.go(cur + 1, shift, ctrl),
            VK_PRIOR => self.go(cur - self.page(), shift, ctrl),
            VK_NEXT => self.go(cur + self.page(), shift, ctrl),
            VK_HOME => self.go(0, shift, ctrl),
            VK_END => self.go(i64::MAX, shift, ctrl),
            VK_SPACE if self.results.borrow().total > 0 => {
                self.sel.borrow_mut().toggle(cur as usize);
                self.anchor.set(cur as usize);
                self.show_status();
            }
            VK_RETURN => self.open(ctrl),
            VK_DELETE => self.shell_verb("delete"),
            VK_F2 => self.start_rename(),
            VK_C if ctrl => self.shell_verb("copy"),
            VK_X if ctrl => self.shell_verb("cut"),
            VK_A if ctrl => {
                let n = self.results.borrow().total;
                self.sel.borrow_mut().only(0, n);
                self.show_status();
            }
            VK_ESCAPE | VK_TAB => self.to_edit(),
            _ => return false,
        }
        self.redraw_list();
        true
    }
    fn to_edit(&self) {
        self.focus(false);
        let n = unsafe { GetWindowTextLengthW(self.edit) } as usize;
        send(self.edit, EM_SETSEL, n, n as isize);
    }

    // ---- mouse
    fn mouse_down(&self, x: i32, y: i32, right: bool) {
        self.enter.set(None);
        self.end_rename(true);
        self.mouse.set(Some((x, y)));
        self.hover();
        self.keys.set(false);
        let at = self.hit(x, y);
        let (ctrl, shift) = (key_down(VK_CONTROL), key_down(VK_SHIFT));
        match at {
            At::Row(i) => {
                self.focus(true);
                let has = self.sel.borrow().has(i);
                self.press.set((!right).then_some((x, y)));
                self.later.set(None);
                if shift && !right {
                    self.go(i as i64, true, false);
                } else if ctrl && !right {
                    self.sel.borrow_mut().toggle(i);
                    self.cur.set(i);
                    self.anchor.set(i);
                } else if has {
                    self.cur.set(i);
                    self.later.set((!right).then_some(i));
                } else {
                    self.sel.borrow_mut().only(i, i + 1);
                    self.cur.set(i);
                    self.anchor.set(i);
                }
                self.show_status();
            }
            At::List => {
                self.focus(true);
                self.sel.borrow_mut().clear();
                self.show_status();
            }
            At::Search if !right => self.focus(false),
            _ if right => return,
            At::Bar => {
                if let Some((ty, th)) = self.thumb() {
                    if y >= ty && y < ty + th {
                        self.grab.set(y - ty);
                        self.down.set(at);
                    } else {
                        let g = self.geo.borrow().rows;
                        let by = (g.bottom - g.top - self.row_h()) as f64;
                        let mut s = self.scroll.get();
                        s.to(s.target + if y < ty { -by } else { by }, self.max_scroll(), !theme::calm_motion());
                        self.scroll.set(s);
                    }
                }
            }
            At::Split(i) => {
                let x0 = self.geo.borrow().splits.iter().find(|s| s.1 == i).map_or(x, |s| s.0);
                self.grab.set(x - x0);
                self.down.set(at);
            }
            // A click that just closed the menu must not open it again.
            At::Menu | At::More if self.menu_open.get() || self.menu_gone.get().is_some_and(|t| t.elapsed().as_millis() < 200) => {}
            At::Menu | At::More => self.press_button(at),
            _ => self.down.set(at),
        }
        unsafe {
            if !right {
                SetCapture(self.hwnd);
            }
        }
        self.redraw();
    }

    fn mouse_move(&self, x: i32, y: i32) {
        self.mouse.set(Some((x, y)));
        track_leave(self.hwnd);
        match self.down.get() {
            At::Bar => {
                if let Some((_, th)) = self.thumb() {
                    let r = self.geo.borrow().rows;
                    let track = (r.bottom - r.top - self.px(8) - th).max(1) as f64;
                    let mut s = self.scroll.get();
                    s.to((y - self.grab.get() - r.top - self.px(4)) as f64 / track * self.max_scroll(), self.max_scroll(), false);
                    self.scroll.set(s);
                    self.redraw_list();
                }
                return;
            }
            At::Split(i) => return self.drag_split(i, x - self.grab.get()),
            _ => {}
        }
        if let Some((px, py)) = self.press.get() {
            let far = unsafe { (x - px).abs() > GetSystemMetrics(SM_CXDRAG) || (y - py).abs() > GetSystemMetrics(SM_CYDRAG) };
            if far {
                self.press.set(None);
                self.later.set(None);
                unsafe {
                    let _ = ReleaseCapture();
                }
                let p = self.paths(self.chosen(MOST), true);
                if !p.is_empty() {
                    self.fail(shell::drag(self.hwnd, &p));
                }
            }
            return;
        }
        self.hover();
    }

    fn mouse_up(&self, x: i32, y: i32) {
        self.press.set(None);
        if let Some(i) = self.later.take() {
            self.sel.borrow_mut().only(i, i + 1);
            self.anchor.set(i);
            self.show_status();
        }
        let d = self.down.replace(At::None);
        unsafe {
            let _ = ReleaseCapture();
        }
        self.hover();
        self.redraw();
        match d {
            At::None | At::Bar => {}
            At::Split(_) => self.remember(),
            _ if self.hit(x, y) == d => self.press_button(d),
            _ => {}
        }
    }

    fn press_button(&self, a: At) {
        match a {
            At::Clear => unsafe {
                let _ = SetWindowTextW(self.edit, None);
                self.focus(false);
            },
            At::Brand => self.command(ID_ABOUT),
            At::Menu => self.main_menu(),
            At::Min => unsafe {
                let _ = ShowWindow(self.hwnd, SW_MINIMIZE);
            },
            At::Max => unsafe {
                let _ = ShowWindow(self.hwnd, if IsZoomed(self.hwnd).as_bool() { SW_RESTORE } else { SW_MAXIMIZE });
            },
            At::Close => self.command(ID_CLOSE),
            At::Chip(i) => self.command(ID_FILTER + i as u16),
            At::More => {
                let g = self.geo.borrow().clone();
                let Some(r) = &g.more else { return };
                let v = (g.chips.len()..FILTERS.len()).map(|i| Item::new(ID_FILTER + i as u16, FILTERS[i].2, t(FILTERS[i].0)).on(i == self.filter.get())).collect();
                self.popup_menu(v, 0, *r, false);
            }
            At::Head(i) => self.set_sort(COLS[i].1),
            At::Status | At::Button => self.command(ID_INSTALL),
            _ => {}
        }
    }

    fn drag_split(&self, i: usize, x: i32) {
        let g = self.geo.borrow().clone();
        let x = if lang::now().rtl() { g.w - x } else { x };
        let (l, r) = (g.card.left + self.px(4), g.card.right - self.px(12));
        let c = self.cfg.borrow().cols.map(|v| self.px(v));
        let w = match i {
            0 => (x - l).clamp(self.px(60), (r - l - self.px(110) - c[1] - c[2]).max(self.px(60))),
            1 => (r - c[2] - x).clamp(self.px(50), self.px(240)),
            _ => (r - x).clamp(self.px(50), self.px(300)),
        };
        // Round up, so that a width survives the trip to 96 dpi and back.
        self.cfg.borrow_mut().cols[i] = (w * 96 + self.dpi.get() - 1) / self.dpi.get();
        self.layout();
    }

    // ---- menus
    fn popup_menu(&self, items: Vec<Item>, cols: i32, below: RECT, right: bool) {
        let rtl = lang::now().rtl();
        let hang = right != rtl;
        let mut p = POINT { x: if hang { below.right } else { below.left }, y: below.bottom + self.px(4) };
        unsafe {
            let _ = ClientToScreen(self.hwnd, &mut p);
        }
        self.menu_open.set(true);
        let id = menu(self.hwnd, self.mode(), self.dpi.get(), items, cols, p, hang);
        self.menu_open.set(false);
        self.menu_gone.set(Some(Instant::now()));
        self.focus(self.in_list.get());
        if id != 0 {
            self.command(id);
        }
    }
    fn main_menu(&self) {
        let theme = self.mode();
        let mut v: Vec<Item> = MODES.iter().enumerate().map(|(i, m)| Item::new(ID_THEME + i as u16, m.2, t(m.0)).on(m.1 == theme)).collect();
        v.extend([Item::new(ID_LANG, glyph::GLOBE, dialogs::LANGUAGE), Item::new(ID_HELP, glyph::TIP, t(K::m_help)), Item::new(ID_SETTINGS, glyph::SETTINGS, t(K::m_settings))]);
        v.extend([Item::new(ID_EXPORT, glyph::SAVE, t(K::m_export)), Item::new(ID_ABOUT, glyph::ABOUT, t(K::m_about)), Item::new(ID_EXIT, glyph::POWER, t(K::m_exit))]);
        self.popup_menu(v, 3, self.spot(At::Menu), true);
    }
    fn tray_menu(&self) {
        let mut p = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut p);
        }
        if self.menu_open.replace(true) {
            return;
        }
        let v = vec![Item::new(ID_SHOW, glyph::SEARCH, t(K::m_show)), Item::new(ID_SETTINGS, glyph::SETTINGS, t(K::m_settings)), Item::new(ID_EXIT, glyph::POWER, t(K::m_exit))];
        let id = menu(self.hwnd, self.mode(), self.dpi.get(), v, 0, p, false);
        self.menu_open.set(false);
        if id != 0 {
            self.command(id);
        }
    }

    // ---- files
    /// The selected rows. Nothing selected while typing means the first result.
    /// None if there are more than `max`, after saying so: leaving some out without a word could cost the user
    /// those files, for example when they copy a folder's contents and then delete the originals.
    fn chosen(&self, max: usize) -> Option<Vec<usize>> {
        let n = self.sel.borrow().len();
        if n > max {
            self.say(&tf(K::e_many, &[&crate::format::group(max as u64)]));
            return None;
        }
        let first = n == 0 && self.results.borrow().total > 0 && !self.in_list.get() && self.has_text.get();
        Some(if first { vec![0] } else { self.sel.borrow().iter().collect() })
    }
    /// The full paths of these rows. Empty if nothing can be done, after saying why.
    /// `act`: for commands on the files themselves, not just their names.
    fn paths(&self, rows: Option<Vec<usize>>, act: bool) -> Vec<WPath> {
        let Some(rows) = rows.filter(|r| !r.is_empty()) else { return vec![] };
        let r = self.results.borrow().clone();
        let v: Option<Vec<WPath>> = self.eng().index().as_ref().filter(|x| x.base.gen == r.gen).map(|x| {
            let full = |id| {
                let mut w = Vec::new();
                wtf8_to_wide(&x.full_path(id), &mut w);
                w.push(0);
                w
            };
            rows.into_iter().filter_map(|i| r.get(i)).filter(|id| x.alive(*id)).map(full).collect()
        });
        let Some(v) = v else {
            self.say(t(K::e_rebuilt));
            return vec![];
        };
        if act && !v.iter().all(|p| self.can_act(p)) {
            return vec![];
        }
        v
    }
    /// Refuses files that Windows would mistake for another one, see `shell::exact`.
    fn can_act(&self, p: &[u16]) -> bool {
        let ok = shell::exact(p);
        if !ok {
            let why = windows::core::Error::from(ERROR_INVALID_NAME.to_hresult()).message();
            self.say(&format!("{}\n{}", why.trim(), String::from_utf16_lossy(&p[..p.len() - 1])));
        }
        ok
    }
    fn fail<T>(&self, r: windows::core::Result<T>) {
        if let Err(e) = r {
            // Stay quiet when the user cancelled.
            if e.code() != ERROR_CANCELLED.to_hresult() && !e.message().is_empty() {
                self.say(&e.message());
            }
        }
    }
    fn say(&self, s: &str) {
        dialogs::tell(Some(self.hwnd), self.mode(), s);
    }

    fn open(&self, folder: bool) {
        let first = self.sel.borrow().iter().next().filter(|_| folder);
        let p = self.paths(first.map(|i| vec![i]).or_else(|| self.chosen(30)), true);
        if p.len() > 10 && !dialogs::yes(Some(self.hwnd), self.mode(), tf(K::many_title, &[&p.len().to_string()]), String::new(), K::b_open) {
            return;
        }
        for p in &p {
            self.fail(if folder { shell::reveal(p) } else { shell::open(self.hwnd, p) });
        }
    }

    fn copy_paths(&self) {
        let v = self.paths(self.chosen(200_000), false);
        if v.is_empty() {
            return;
        }
        let mut t: Vec<u16> = Vec::new();
        for (i, p) in v.iter().enumerate() {
            if i > 0 {
                t.extend([13, 10]);
            }
            t.extend(&p[..p.len() - 1]);
        }
        t.push(0);
        unsafe {
            if OpenClipboard(Some(self.hwnd)).is_err() {
                return;
            }
            let _ = EmptyClipboard();
            if let Ok(h) = GlobalAlloc(GMEM_MOVEABLE, t.len() * 2) {
                let p = GlobalLock(h) as *mut u16;
                if !p.is_null() {
                    std::ptr::copy_nonoverlapping(t.as_ptr(), p, t.len());
                    let _ = GlobalUnlock(h);
                    let _ = SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(h.0)));
                }
            }
            let _ = CloseClipboard();
        }
    }

    fn shell_verb(&self, v: &str) {
        let p = self.paths(self.chosen(MOST), true);
        // The paths are fixed before asking: the list may change while the question is open.
        if !p.is_empty() && (v != "delete" || dialogs::delete(self.hwnd, self.mode(), &p)) {
            self.fail(shell::verb(self.hwnd, &p, v));
        }
    }

    fn start_rename(&self) {
        let i = self.cur.get();
        if self.sel.borrow().len() != 1 || !self.sel.borrow().has(i) || self.rename.get().is_some() {
            return;
        }
        self.reveal(i);
        let mut s = self.scroll.get();
        s.pos = s.target;
        self.scroll.set(s);
        let r = self.results.borrow().clone();
        let mut name = Vec::new();
        let dir = {
            let g = self.eng().index();
            let Some(x) = g.as_ref().filter(|x| x.base.gen == r.gen) else { return };
            let Some(id) = r.get(i).filter(|id| x.alive(*id)) else { return };
            wtf8_to_wide(x.name(id), &mut name);
            x.is_dir(id)
        };
        let g = self.geo.borrow().clone();
        let f = self.fonts.borrow().clone();
        let (a, b) = g.cols[0];
        let gap = self.px(32);
        let (a, b) = if lang::now().rtl() { (a + self.px(8), b - gap) } else { (a + gap, b - self.px(8)) };
        let eh = crate::boxes::measure(f.ui, "Ág", 99, false).1;
        // Select the name without its extension.
        let dot = if dir { None } else { name.iter().rposition(|c| *c == b'.' as u16).filter(|i| *i > 0) };
        let n = dot.unwrap_or(name.len());
        name.push(0);
        unsafe {
            let inst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
            let style = WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32);
            let y = self.row_y(i) + (self.row_h() - eh) / 2;
            let Ok(e) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("EDIT"), PCWSTR(name.as_ptr()), style, a, y, b - a, eh, Some(self.hwnd), None, Some(inst), None) else { return };
            theme::solid_child(e);
            let _ = SetWindowSubclass(e, Some(rename_proc), 1, 0);
            send(e, WM_SETFONT, f.ui.0 as usize, 0);
            self.rename.set(Some((i, e)));
            let _ = SetFocus(Some(e));
            send(e, EM_SETSEL, 0, n as isize);
        }
        self.redraw_list();
    }
    fn end_rename(&self, keep: bool) {
        // Taken first: destroying the box sends focus messages that lead back here.
        let Some((row, e)) = self.rename.take() else { return };
        let new: Vec<u16> = window_text(e).trim_end_matches([' ', '.']).encode_utf16().collect(); // as Explorer does
        unsafe {
            let had = GetFocus() == e;
            let _ = DestroyWindow(e);
            if had {
                self.focus(true);
            }
        }
        if keep {
            self.rename_to(row, &new);
        }
        if let Some(live) = self.held.take() {
            self.on_results(live);
        }
        self.redraw_list();
    }
    fn rename_to(&self, row: usize, new: &[u16]) {
        let r = self.results.borrow().clone();
        let old = {
            let g = self.eng().index();
            let Some(x) = g.as_ref().filter(|x| x.base.gen == r.gen) else { return };
            let Some(id) = r.get(row).filter(|id| x.alive(*id)) else { return };
            let mut w = Vec::new();
            wtf8_to_wide(&x.full_path(id), &mut w);
            w
        };
        let cut = old.iter().rposition(|c| *c == b'\\' as u16).map_or(0, |i| i + 1);
        if old[cut..] == *new || new.is_empty() {
            return;
        }
        if new.iter().any(|c| *c < 128 && b"\\/:*?\"<>|".contains(&(*c as u8))) {
            return self.say(&tf(K::e_name, &["\\ / : * ? \" < > |"]));
        }
        let to: Vec<u16> = old[..cut].iter().chain(new).copied().chain([0]).collect();
        let from: Vec<u16> = old.iter().copied().chain([0]).collect();
        if !self.can_act(&from) || !self.can_act(&to) {
            return;
        }
        // Flags 0: an existing file is an error, never overwritten.
        self.fail(unsafe { MoveFileExW(PCWSTR(from.as_ptr()), PCWSTR(to.as_ptr()), MOVE_FILE_FLAGS(0)) });
    }

    fn popup(&self, lp: LPARAM) {
        let p = self.paths(self.chosen(MOST), true);
        if p.is_empty() {
            return;
        }
        let (x, y) = xy(lp);
        let mut at = POINT { x, y };
        if lp.0 == -1 {
            // From the keyboard: next to the current row.
            let g = self.geo.borrow().clone();
            at = POINT { x: g.cols[0].0 + self.px(32), y: (self.row_y(self.cur.get()) + self.row_h()).clamp(g.rows.top, g.rows.bottom) };
            unsafe {
                let _ = ClientToScreen(self.hwnd, &mut at);
            }
        }
        let mut extra = vec![WStr::new(&format!("{}\tCtrl+Enter", t(K::m_reveal))), WStr::new(&format!("{}\tCtrl+Shift+C", t(K::m_copy_path)))];
        if p.len() == 1 && self.row(self.sel.borrow().iter().next().unwrap_or(0)).is_some_and(|r| r.dir) {
            extra.push(WStr::new(t(K::m_hide_folder)));
        }
        let extra: Vec<PCWSTR> = extra.iter().map(|e| e.p()).collect();
        match shell::context_menu(self.hwnd, &p, at, &extra) {
            Ok(Picked::Extra(0)) => self.open(true),
            Ok(Picked::Extra(1)) => self.copy_paths(),
            Ok(Picked::Extra(_)) => {
                let mut v = self.cfg.borrow().exclude.clone();
                v.push(String::from_utf16_lossy(&p[0][..p[0].len() - 1]));
                self.set_exclude(v);
            }
            Ok(Picked::Rename) => self.start_rename(),
            Ok(Picked::Delete) => self.shell_verb("delete"),
            Ok(Picked::None) => {}
            Err(e) => self.fail::<()>(Err(e)),
        }
    }

    // ---- settings
    /// Everyday switches. What only experts need is one step further, under "Advanced".
    fn settings(&self) {
        let (c, boot) = (self.cfg.borrow().clone(), startup_on());
        let checks = vec![(t(K::m_startup).into(), boot), (t(K::m_tray).into(), c.tray), (tf(K::m_hotkey, &[HOTKEY]), c.hotkey)];
        let installed = setup::installed().is_some();
        let (id, icon, text) = if installed { (ID_UNINSTALL, glyph::DELETE, K::m_uninstall) } else { (ID_INSTALL, glyph::INSTALL, K::m_install) };
        let tiles = vec![Item::new(ID_EXCLUDE, glyph::EYE, t(K::m_exclude)), Item::new(ID_ADVANCED, glyph::TOOLS, t(K::m_advanced)), Item::new(id, icon, t(text))];
        let r = dialogs::settings(self.hwnd, c.theme, K::m_settings, checks, tiles);
        if r.id == crate::boxes::CANCEL {
            return;
        }
        (self.cfg.borrow_mut().tray, self.cfg.borrow_mut().hotkey) = (r.checks[1], r.checks[2]);
        if r.checks[0] != boot {
            set_startup(r.checks[0]);
        }
        if r.checks[2] != c.hotkey {
            self.hotkey();
        }
        self.remember();
        if r.id != 1 {
            self.command(r.id as u16);
        }
    }
    fn advanced(&self) {
        let c = self.cfg.borrow().clone();
        let checks = vec![(t(K::m_case).into(), c.case), (t(K::m_marks).into(), c.marks)];
        let tiles = vec![Item::new(ID_REBUILD, glyph::REFRESH, t(K::m_rescan)), Item::new(ID_EXPORT, glyph::SAVE, t(K::m_export)), Item::new(ID_HELP, glyph::TIP, t(K::m_help))];
        let r = dialogs::settings(self.hwnd, c.theme, K::m_advanced, checks, tiles);
        if r.id == crate::boxes::CANCEL {
            return;
        }
        if (r.checks[0], r.checks[1]) != (c.case, c.marks) {
            (self.cfg.borrow_mut().case, self.cfg.borrow_mut().marks) = (r.checks[0], r.checks[1]);
            self.remember();
            self.ask();
        }
        if r.id != 1 {
            self.command(r.id as u16);
        }
    }
    fn set_exclude(&self, v: Vec<String>) {
        let v = dialogs::clean(&v.join("\n"));
        self.cfg.borrow_mut().exclude = v.clone();
        self.remember();
        self.eng().set_exclude(v);
    }

    /// Writes the visible list to a file in the background, so millions of lines don't block the window.
    fn export(&self) {
        if self.results.borrow().total == 0 {
            return;
        }
        let Some(to) = dialogs::save_as(self.hwnd) else { return };
        let (e, post) = (self.eng().clone(), Post(self.hwnd.0 as isize));
        let pin = e.pin(); // item numbers must not change while we read the list
        let r = self.results.borrow().clone();
        std::thread::spawn(move || {
            calm();
            let done = match export::write_list(&e, &r, &to) {
                Ok(()) => (false, tf(K::saved, &[&group(r.total as u64), &to.display().to_string()])),
                Err(x) => (true, tf(K::e_export, &[&x.to_string()])),
            };
            drop(pin);
            *NOTE.lock().unwrap_or_else(PoisonError::into_inner) = Some(done);
            post.send(WM_NOTE, 0);
        });
    }

    fn set_sort(&self, s: Sort) {
        {
            let mut c = self.cfg.borrow_mut();
            if c.sort == s {
                c.desc = !c.desc;
            } else {
                // The first click on size or date usually looks for the largest or the newest.
                (c.sort, c.desc) = (s, matches!(s, Sort::Size | Sort::Date));
            }
        }
        self.redraw_list();
        self.ask();
    }

    fn hotkey(&self) {
        unsafe {
            let _ = UnregisterHotKey(Some(self.hwnd), 1);
            let on = self.cfg.borrow().hotkey;
            if on && RegisterHotKey(Some(self.hwnd), 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, b'F' as u32).is_err() {
                self.cfg.borrow_mut().hotkey = false;
                self.toast(&tf(K::e_hotkey, &[HOTKEY]));
            }
        }
    }

    fn tray(&self, op: NOTIFY_ICON_MESSAGE) {
        let mut d = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_TRAY,
            szTip: fixed(TITLE),
            ..Default::default()
        };
        unsafe {
            let inst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
            let size = GetSystemMetrics(SM_CXSMICON);
            d.hIcon = HICON(LoadImageW(Some(inst), PCWSTR(1 as *const u16), IMAGE_ICON, size, size, LR_SHARED).unwrap_or_default().0);
            let _ = Shell_NotifyIconW(op, &d);
        }
    }

    // ---- tooltips
    fn tool(&self) -> TTTOOLINFOW {
        TTTOOLINFOW {
            cbSize: size_of::<TTTOOLINFOW>() as u32,
            uFlags: TTF_IDISHWND | TTF_SUBCLASS,
            hwnd: self.hwnd,
            uId: self.hwnd.0 as usize,
            lpszText: PWSTR(-1isize as *mut u16), // LPSTR_TEXTCALLBACK
            ..Default::default()
        }
    }
    fn tip_for(&self, a: At) -> String {
        let zoomed = unsafe { IsZoomed(self.hwnd).as_bool() };
        match a {
            At::Menu => format!("{} (F10)", t(K::t_menu)),
            At::Min => t(K::t_min).into(),
            At::Max => t(if zoomed { K::t_restore } else { K::t_max }).into(),
            At::Close => t(K::b_close).into(),
            At::Brand => t(K::m_about).into(),
            At::Clear => t(K::t_clear).into(),
            At::Row(i) => self.row(i).and_then(|r| r.full.clone()).unwrap_or_default(),
            _ => String::new(),
        }
    }

    // ---- show, hide, exit
    fn show(&self) {
        unsafe {
            if IsIconic(self.hwnd).as_bool() {
                let _ = ShowWindow(self.hwnd, SW_RESTORE);
            } else if !IsWindowVisible(self.hwnd).as_bool() {
                let _ = ShowWindow(self.hwnd, if self.cfg.borrow().maximized { SW_MAXIMIZE } else { SW_SHOW });
            }
            let _ = SetForegroundWindow(self.hwnd);
        }
        self.focus(false);
        send(self.edit, EM_SETSEL, 0, -1);
        self.wake(true);
    }
    fn hide(&self) {
        self.end_rename(false);
        self.remember();
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
        self.wake(false);
    }
    /// People who close a window expect the program to be gone, so the first time say where it went.
    fn close_to_tray(&self) {
        if !self.cfg.borrow().told {
            self.cfg.borrow_mut().told = true;
            let d = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: 1,
                uFlags: NIF_INFO,
                dwInfoFlags: NIIF_INFO,
                szInfo: fixed(t(K::still_running)),
                szInfoTitle: fixed(TITLE),
                ..Default::default()
            };
            unsafe {
                let _ = Shell_NotifyIconW(NIM_MODIFY, &d);
            }
        }
        self.hide();
    }
    /// Hidden or minimised: give back almost all memory. Showing again searches again within milliseconds.
    fn wake(&self, on: bool) {
        let Some(e) = self.engine.get() else { return };
        e.set_visible(on);
        if on {
            return;
        }
        *self.results.borrow_mut() = Arc::new(Results::empty());
        *self.rows.borrow_mut() = HashMap::new();
        *self.canvas.borrow_mut() = None;
        *self.strips.borrow_mut() = None;
        self.sel.borrow_mut().clear();
        self.icons.borrow_mut().clear();
        self.waiting.set(true);
        self.mouse.set(None);
        unsafe {
            SetTimer(Some(self.hwnd), T_TRIM, 800, None);
        }
    }

    fn remember(&self) {
        unsafe {
            let mut c = self.cfg.borrow_mut();
            if IsWindowVisible(self.hwnd).as_bool() && !IsIconic(self.hwnd).as_bool() {
                c.maximized = IsZoomed(self.hwnd).as_bool();
                if !c.maximized {
                    let mut r = RECT::default();
                    let _ = GetWindowRect(self.hwnd, &mut r);
                    c.rect = Some([r.left, r.top, r.right - r.left, r.bottom - r.top]);
                }
            }
            c.save(&self.dir.join("config.ini"));
        }
    }
    fn shutdown(&self) {
        self.remember();
        self.eng().save();
        unsafe {
            let _ = OleFlushClipboard(); // what was copied can still be pasted after we exit
        }
    }
    fn quit(&self) {
        match dialogs::leave(Some(self.hwnd), self.mode()) {
            Leave::Stay => {}
            Leave::Hide => self.hide(),
            Leave::Exit => unsafe {
                let _ = DestroyWindow(self.hwnd);
            },
        }
    }

    // ---- administrator permission
    fn ask_admin(&self) {
        if self.asked.replace(true) {
            return;
        }
        let r = dialogs::permission(self.hwnd, self.mode());
        match r.id {
            1 => self.install(r.checks.first().is_some_and(|c| *c)),
            2 => match shell::elevate(self.hwnd, &format!("--helper {}", crate::svc::my_sid()), false) {
                Ok(_) => self.eng().retry(),
                Err(e) => self.fail::<()>(Err(e)),
            },
            _ => {}
        }
        self.show_status();
    }
    fn install(&self, boot: bool) {
        match shell::elevate(self.hwnd, &install_arg(), true) {
            Ok(0) => {
                set_startup(boot);
                if setup::running_installed() {
                    return self.eng().retry();
                }
                // Make way for the installed copy.
                if open_installed(&["--after", &std::process::id().to_string()]) {
                    unsafe {
                        let _ = DestroyWindow(self.hwnd);
                    }
                }
            }
            Ok(c) => self.say(&tf(K::e_install, &[&why(c)])),
            Err(e) => self.fail::<()>(Err(e)),
        }
    }

    fn command(&self, id: u16) {
        match id {
            ID_OPEN => self.open(false),
            ID_REVEAL => self.open(true),
            ID_COPYPATH => self.copy_paths(),
            ID_CLOSE => unsafe {
                let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            },
            ID_EXIT => self.quit(),
            ID_SHOW => self.show(),
            ID_FOCUS => {
                self.focus(false);
                send(self.edit, EM_SETSEL, 0, -1);
            }
            ID_SETTINGS => self.settings(),
            ID_ADVANCED => self.advanced(),
            ID_LANG => {
                let now = self.cfg.borrow().lang.clone().unwrap_or_default();
                if let Some(tag) = dialogs::language(Some(self.hwnd), self.mode(), &now) {
                    lang::set(&tag);
                    self.cfg.borrow_mut().lang = Some(tag);
                    self.restyle();
                    self.remember();
                }
            }
            ID_REBUILD => self.eng().rebuild(),
            ID_INSTALL => {
                self.asked.set(false);
                self.ask_admin();
            }
            ID_UNINSTALL => {
                let _ = std::process::Command::new(std::env::current_exe().unwrap_or_default()).arg("--uninstall").spawn();
            }
            ID_EXPORT => self.export(),
            ID_EXCLUDE => {
                let now = self.cfg.borrow().exclude.clone();
                if let Some(v) = dialogs::exclude(self.hwnd, self.mode(), &now) {
                    self.set_exclude(v);
                }
            }
            ID_HELP => dialogs::help(self.hwnd, self.mode()),
            ID_ABOUT => {
                let n = self.eng().index().as_ref().map_or(0, |x| x.live());
                if let Some(url) = dialogs::about(self.hwnd, self.mode(), n, &self.dir) {
                    self.fail(shell::open(self.hwnd, &url.encode_utf16().chain([0]).collect()));
                }
            }
            x if (ID_THEME..ID_THEME + 3).contains(&x) => {
                self.cfg.borrow_mut().theme = MODES[(x - ID_THEME) as usize].1;
                self.restyle();
                self.remember();
            }
            x if (ID_FILTER..ID_FILTER + FILTERS.len() as u16).contains(&x) => {
                self.filter.set((x - ID_FILTER) as usize);
                self.layout();
                self.ask();
            }
            _ => {}
        }
    }
}

fn startup_on() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, w!("FileWisp"), RRF_RT_REG_SZ, None, None, None).is_ok() }
}
fn set_startup(on: bool) {
    unsafe {
        if on {
            let exe = setup::installed().map_or_else(|| std::env::current_exe().unwrap_or_default(), |_| setup::exe());
            let v = WStr::new(&format!("\"{}\" --hidden", exe.display())).0;
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, RUN, w!("FileWisp"), REG_SZ.0, Some(v.as_ptr() as *const _), (v.len() * 2) as u32);
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, w!("FileWisp"));
        }
    }
}

/// Thickness of the invisible resize border at this dpi.
fn border(dpi: i32) -> i32 {
    unsafe { GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi as u32) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi as u32) }
}

/// The whole window is ours to paint. A maximised window reaches past the screen by the border width, so take that off.
unsafe fn client_area(hwnd: HWND, r: &mut RECT) {
    if !IsZoomed(hwnd).as_bool() {
        return;
    }
    let b = border(GetDpiForWindow(hwnd) as i32);
    *r = RECT { left: r.left + b, top: r.top + b, right: r.right - b, bottom: r.bottom - b };
    // Leave one pixel for an auto-hiding taskbar, or it could never be called up.
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut m);
    for (edge, side) in [(ABE_LEFT, &mut r.left), (ABE_TOP, &mut r.top), (ABE_RIGHT, &mut r.right), (ABE_BOTTOM, &mut r.bottom)] {
        let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, uEdge: edge, rc: m.rcMonitor, ..Default::default() };
        if SHAppBarMessage(ABM_GETAUTOHIDEBAREX, &mut d) != 0 {
            *side += if edge == ABE_LEFT || edge == ABE_TOP { 1 } else { -1 };
        }
    }
}

fn nc_hit(a: &App, lp: LPARAM) -> u32 {
    let (x, y) = xy(lp);
    let mut p = POINT { x, y };
    let g = a.geo.borrow().clone();
    unsafe {
        let _ = ScreenToClient(a.hwnd, &mut p);
        if !IsZoomed(a.hwnd).as_bool() {
            let (e, c) = (a.px(5), a.px(14));
            let (l, r, t, b) = (p.x < e, p.x >= g.w - e, p.y < e, p.y >= g.h - e);
            if l || r || t || b {
                let (nl, nr, nt, nb) = (p.x < c, p.x >= g.w - c, p.y < c, p.y >= g.h - c);
                return match () {
                    _ if nl && nt => HTTOPLEFT,
                    _ if nr && nt => HTTOPRIGHT,
                    _ if nl && nb => HTBOTTOMLEFT,
                    _ if nr && nb => HTBOTTOMRIGHT,
                    _ if l => HTLEFT,
                    _ if r => HTRIGHT,
                    _ if t => HTTOP,
                    _ => HTBOTTOM,
                };
            }
        }
    }
    match a.hit(p.x, p.y) {
        At::Max => HTMAXBUTTON, // this is what makes Windows 11 offer its snap layouts
        At::None if p.y < g.card.top => HTCAPTION,
        _ => HTCLIENT,
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCCALCSIZE if wp.0 != 0 => {
            client_area(hwnd, &mut (*(lp.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0]);
            return LRESULT(0);
        }
        WM_NCACTIVATE => return DefWindowProcW(hwnd, msg, wp, LPARAM(-1)), // no old-style title bar
        WM_ERASEBKGND => return LRESULT(1),
        _ => {}
    }
    let Some(a) = app().filter(|a| a.hwnd == hwnd) else { return DefWindowProcW(hwnd, msg, wp, lp) };
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            a.paint(dc, ps.rcPaint);
            let _ = EndPaint(hwnd, &ps);
        }
        WM_NCHITTEST => return LRESULT(nc_hit(a, lp) as isize),
        WM_GETMINMAXINFO => {
            (*(lp.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: a.px(440), y: a.px(280) };
        }
        WM_SIZE => {
            if wp.0 == SIZE_MINIMIZED as usize {
                a.wake(false);
            } else {
                a.end_rename(false);
                a.layout();
                if IsWindowVisible(hwnd).as_bool() {
                    a.wake(true);
                }
            }
        }
        WM_ACTIVATE if wp.0 & 0xFFFF != 0 => a.focus(a.in_list.get()),
        WM_ACTIVATE => {
            send(a.tip, TTM_POP, 0, 0);
        }

        WM_MOUSEMOVE => {
            let (x, y) = xy(lp);
            a.mouse_move(x, y);
        }
        WM_MOUSELEAVE => {
            if a.down.get() == At::None {
                a.mouse.set(None);
                a.hover();
            }
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
            let (x, y) = xy(lp);
            a.mouse_down(x, y, msg == WM_RBUTTONDOWN);
        }
        WM_LBUTTONUP => {
            let (x, y) = xy(lp);
            a.mouse_up(x, y);
        }
        WM_LBUTTONDBLCLK => {
            let (x, y) = xy(lp);
            match a.hit(x, y) {
                At::Row(_) => a.open(key_down(VK_CONTROL)),
                At::Split(i) => {
                    a.cfg.borrow_mut().cols[i] = Config::default().cols[i];
                    a.layout();
                }
                _ => a.mouse_down(x, y, false),
            }
        }
        WM_CAPTURECHANGED if lp.0 != hwnd.0 as isize => {
            a.press.set(None);
            a.down.set(At::None);
        }
        WM_MOUSEWHEEL => a.wheel(wp),
        WM_CONTEXTMENU => {
            let (x, y) = xy(lp);
            let mut p = POINT { x, y };
            let _ = ScreenToClient(hwnd, &mut p);
            if lp.0 == -1 || matches!(a.hit(p.x, p.y), At::Row(_)) {
                a.popup(lp);
            }
        }
        WM_SETCURSOR if lp.0 as u16 as u32 == HTCLIENT => {
            let c = match if a.down.get() != At::None { a.down.get() } else { a.hot.get() } {
                At::Split(_) => IDC_SIZEWE,
                At::Status => IDC_HAND,
                At::Search => IDC_IBEAM,
                _ => IDC_ARROW,
            };
            if HWND(wp.0 as *mut _) != hwnd {
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            SetCursor(LoadCursorW(None, c).ok());
            return LRESULT(1);
        }
        // The maximise button belongs to the frame, so its mouse messages arrive this way.
        WM_NCMOUSEMOVE => {
            let (x, y) = xy(lp);
            let mut p = POINT { x, y };
            let _ = ScreenToClient(hwnd, &mut p);
            a.mouse.set((wp.0 == HTMAXBUTTON as usize).then_some((p.x, p.y)));
            a.hover();
            if wp.0 == HTMAXBUTTON as usize {
                let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: hwnd, dwHoverTime: 0 });
                let m = MSG { hwnd, message: WM_MOUSEMOVE, lParam: LPARAM((p.y as isize) << 16 | p.x as isize & 0xFFFF), ..Default::default() };
                send(a.tip, TTM_RELAYEVENT, 0, &m as *const _ as isize);
                return LRESULT(0);
            }
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        WM_NCMOUSELEAVE => {
            a.down.set(At::None);
            a.mouse.set(None);
            a.hover();
        }
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if wp.0 == HTMAXBUTTON as usize => {
            a.end_rename(true);
            a.down.set(At::Max);
            a.redraw_top();
        }
        WM_NCLBUTTONUP if wp.0 == HTMAXBUTTON as usize => {
            if a.down.replace(At::None) == At::Max {
                a.press_button(At::Max);
            }
        }
        WM_NCLBUTTONDOWN => {
            a.end_rename(true);
            return DefWindowProcW(hwnd, msg, wp, lp);
        }

        WM_SYSKEYDOWN if wp.0 == VK_F10.0 as usize && !key_down(VK_SHIFT) => a.main_menu(),
        WM_SYSKEYDOWN if wp.0 == VK_RETURN.0 as usize => a.shell_verb("properties"),
        WM_SYSCHAR if wp.0 == 13 => {}
        // Alt alone would freeze the keyboard in a menu bar we don't have.
        WM_SYSCOMMAND if wp.0 & 0xFFF0 == SC_KEYMENU as usize && lp.0 == 0 => {}
        WM_KEYDOWN => {
            if !a.list_key(VIRTUAL_KEY(wp.0 as u16)) {
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
        }
        // Typing while in the list continues the search.
        WM_CHAR => {
            if wp.0 == 8 || wp.0 > 32 {
                a.to_edit();
                send(a.edit, msg, wp.0, lp.0);
            }
        }
        WM_COMMAND => {
            if lp.0 == a.edit.0 as isize {
                if (wp.0 >> 16) as u32 == EN_CHANGE {
                    let _ = InvalidateRect(Some(a.edit), None, true);
                    a.ask();
                }
            } else if lp.0 == 0 {
                a.command(wp.0 as u16);
            }
        }
        WM_NOTIFY => {
            let n = &mut *(lp.0 as *mut NMTTDISPINFOW);
            if n.hdr.hwndFrom == a.tip && n.hdr.code == TTN_GETDISPINFOW {
                let s = a.tip_for(a.hot.get());
                *a.tip_text.borrow_mut() = WStr::new(&s).0;
                n.lpszText = PWSTR(a.tip_text.borrow_mut().as_mut_ptr());
            }
        }
        WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR => {
            return shell::menu_msg(msg, wp, lp).unwrap_or_else(|| DefWindowProcW(hwnd, msg, wp, lp));
        }
        WM_CTLCOLOREDIT => {
            let (dc, l) = (HDC(wp.0 as *mut _), a.look.get());
            SetTextColor(dc, l.text.gdi());
            SetBkColor(dc, l.field.gdi());
            return LRESULT(a.brush.get().0 as isize);
        }

        WM_RESULTS => a.on_results(wp.0 != 0),
        WM_ICONS => {
            a.rows.borrow_mut().clear();
            a.redraw_list();
        }
        WM_PHASE => {
            let p = a.eng().phase();
            let busy = matches!(p, Phase::Starting | Phase::Scanning | Phase::Building);
            if busy {
                SetTimer(Some(hwnd), T_SCAN, 100, None);
            } else {
                let _ = KillTimer(Some(hwnd), T_SCAN);
                if a.busy.get() && !IsWindowVisible(hwnd).as_bool() {
                    SetTimer(Some(hwnd), T_TRIM, 800, None);
                }
            }
            a.busy.set(busy);
            a.show_status();
            a.redraw_list();
            if p == Phase::NeedAdmin && IsWindowVisible(hwnd).as_bool() {
                let _ = PostMessageW(Some(hwnd), WM_ASKADMIN, WPARAM(0), LPARAM(0));
            }
        }
        WM_ASKADMIN => a.ask_admin(),
        WM_SHOWME => a.show(),
        WM_QUITNOW => {
            let _ = DestroyWindow(hwnd);
        }
        WM_COUNT => {
            return LRESULT(match wp.0 {
                0 => a.results.borrow().total as isize,
                1 => a.sel.borrow().len() as isize,
                2 => a.cur.get() as isize,
                _ => (a.scroll.get().pos / a.row_h() as f64) as isize,
            });
        }
        WM_NOTE => match NOTE.lock().unwrap_or_else(PoisonError::into_inner).take() {
            Some((true, s)) => a.say(&s),
            Some((_, s)) => a.toast(&s),
            None => {}
        },
        WM_HOTKEY => {
            if GetForegroundWindow() == hwnd { a.hide() } else { a.show() }
        }
        WM_TRAY => match lp.0 as u32 {
            WM_LBUTTONUP => a.show(),
            WM_RBUTTONUP => a.tray_menu(),
            _ => {}
        },
        WM_TIMER => match wp.0 {
            T_SCAN => a.show_status(),
            T_TOAST => {
                let _ = KillTimer(Some(hwnd), T_TOAST);
                a.toast.borrow_mut().clear();
                a.redraw_list();
            }
            T_DEVICE => {
                let _ = KillTimer(Some(hwnd), T_DEVICE);
                a.warned.set(false);
                a.eng().look();
            }
            T_SAVE => {
                let e = a.eng().clone();
                std::thread::spawn(move || e.save_if_grown());
            }
            T_TRIM => {
                let _ = KillTimer(Some(hwnd), T_TRIM);
                if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
                    let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
                }
            }
            _ => {}
        },
        WM_DEVICECHANGE => {
            // A drive came or went: let the system settle, then look at the drives again.
            if wp.0 == 0x8000 || wp.0 == 0x8004 {
                SetTimer(Some(hwnd), T_DEVICE, 2500, None);
            }
            return LRESULT(1);
        }
        WM_SETTINGCHANGE | WM_SYSCOLORCHANGE | WM_THEMECHANGED => {
            let what = if msg == WM_SETTINGCHANGE && lp.0 != 0 { PCWSTR(lp.0 as *const u16).to_string().unwrap_or_default() } else { String::new() };
            let region = what == "intl";
            if region || Theme::pick(a.mode()) != a.look.get() {
                a.restyle();
            }
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        WM_DPICHANGED => {
            let r = &*(lp.0 as *const RECT);
            a.dpi.set(((wp.0 & 0xFFFF) as i32).max(96));
            a.restyle();
            let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        WM_CLOSE => {
            if a.cfg.borrow().tray { a.close_to_tray() } else { a.quit() }
        }
        WM_ENDSESSION if wp.0 != 0 => a.shutdown(),
        WM_DESTROY => {
            a.tray(NIM_DELETE);
            a.shutdown();
            PostQuitMessage(0);
        }
        m if m == a.taskbar && m != 0 => a.tray(NIM_ADD),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

unsafe extern "system" fn edit_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    let Some(a) = app() else { return DefSubclassProc(h, msg, wp, lp) };
    match msg {
        WM_KEYDOWN => match VIRTUAL_KEY(wp.0 as u16) {
            VK_DOWN | VK_UP | VK_NEXT | VK_PRIOR | VK_TAB => {
                if a.results.borrow().total > 0 {
                    a.focus(true);
                    if a.sel.borrow().is_empty() {
                        a.keys.set(true);
                        a.go(0, false, false);
                    } else {
                        a.list_key(VIRTUAL_KEY(wp.0 as u16));
                    }
                }
                return LRESULT(0);
            }
            VK_RETURN => {
                // The rows on screen may still be those of the text before.
                if a.waiting.get() { a.enter.set(Some(Instant::now())) } else { a.open(false) }
                return LRESULT(0);
            }
            VK_ESCAPE => {
                a.enter.set(None);
                if GetWindowTextLengthW(h) > 0 {
                    let _ = SetWindowTextW(h, None);
                } else {
                    a.hide();
                }
                return LRESULT(0);
            }
            _ => {}
        },
        // A single-line box beeps on these.
        WM_CHAR if matches!(wp.0, 9 | 10 | 13 | 27) => return LRESULT(0),
        WM_MOUSEWHEEL => {
            a.wheel(wp);
            return LRESULT(0);
        }
        WM_SETFOCUS if a.in_list.get() => {
            a.in_list.set(false);
            a.redraw();
        }
        WM_MOUSEMOVE => {
            a.mouse.set(None);
            a.hover();
        }
        WM_SYSKEYDOWN if wp.0 == VK_F10.0 as usize && !key_down(VK_SHIFT) => {
            a.main_menu();
            return LRESULT(0);
        }
        WM_PAINT => {
            let r = DefSubclassProc(h, msg, wp, lp);
            crate::boxes::hint(h, a.fonts.borrow().input, a.look.get().dim, t(K::search_hint));
            return r;
        }
        _ => {}
    }
    DefSubclassProc(h, msg, wp, lp)
}

/// Text in an array of fixed size, always with a zero at the end.
fn fixed<const N: usize>(s: &str) -> [u16; N] {
    let mut v = [0; N];
    v.iter_mut().take(N - 1).zip(s.encode_utf16()).for_each(|(a, b)| *a = b);
    v
}

unsafe extern "system" fn rename_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    let Some(a) = app() else { return DefSubclassProc(h, msg, wp, lp) };
    match msg {
        WM_KEYDOWN if wp.0 == VK_RETURN.0 as usize || wp.0 == VK_ESCAPE.0 as usize => {
            a.end_rename(wp.0 == VK_RETURN.0 as usize);
            return LRESULT(0);
        }
        WM_CHAR if matches!(wp.0, 10 | 13 | 27) => return LRESULT(0),
        WM_KILLFOCUS => {
            let r = DefSubclassProc(h, msg, wp, lp);
            a.end_rename(true);
            return r;
        }
        _ => {}
    }
    DefSubclassProc(h, msg, wp, lp)
}
