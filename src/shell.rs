//! Things that Windows Explorer does for us: opening files, context menu, copying, dragging, icons.

use crate::util::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};
use windows::core::{w, Interface, PCSTR, PCWSTR, PSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_SHIFT};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

type R<T> = windows::core::Result<T>;
/// UTF-16 path with a zero at the end.
pub type WPath = Vec<u16>;

struct Pidl(*mut ITEMIDLIST);
impl Pidl {
    fn new(p: &WPath) -> R<Pidl> {
        let mut out = std::ptr::null_mut();
        unsafe { SHParseDisplayName(PCWSTR(p.as_ptr()), None, &mut out, 0, None)? };
        Ok(Pidl(out))
    }
}
impl Drop for Pidl {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0 as *const _)) }
    }
}

/// Whether Windows means the same file by this path. NTFS allows names that end in a dot or a space, or that
/// are reserved (made by Linux tools, for example), but Windows changes them on the way: "report." becomes
/// "report", and the command would hit another file.
pub fn exact(path: &[u16]) -> bool {
    let mut b = vec![0u16; path.len() + 8];
    let n = unsafe { GetFullPathNameW(PCWSTR(path.as_ptr()), Some(&mut b), None) } as usize;
    // Explorer takes the path apart and changes each folder name too, which this function of Windows does not.
    let folders = path.split(|c| *c == b'\\' as u16).all(|f| !matches!(f.last(), Some(0x20 | 0x2E)));
    folders && b.get(..=n) == Some(path)
}

/// Attributes of a file, also if the path is very long.
fn attributes(path: &[u16]) -> Result<u32, WIN32_ERROR> {
    let p: Vec<u16> = r"\\?\".encode_utf16().chain(path.iter().copied()).collect();
    match unsafe { GetFileAttributesW(PCWSTR(p.as_ptr())) } {
        INVALID_FILE_ATTRIBUTES => Err(unsafe { GetLastError() }),
        a => Ok(a),
    }
}

fn items(paths: &[WPath]) -> R<IShellItemArray> {
    // Files that were just deleted are left out, as long as one is left. Any other problem stops everything:
    // copying all but a few without a word could cost the user those few.
    let (mut ids, mut gone) = (Vec::with_capacity(paths.len()), None);
    if paths.len() > 500 {
        unsafe { SetCursor(LoadCursorW(None, IDC_WAIT).ok()) }; // until the mouse moves over something again
    }
    for p in paths {
        match Pidl::new(p) {
            Ok(i) => ids.push(i),
            Err(e) if matches!(attributes(p), Err(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND)) => gone = Some(e),
            Err(e) => return Err(e),
        }
    }
    if ids.is_empty() {
        return Err(gone.unwrap_or_else(|| ERROR_FILE_NOT_FOUND.to_hresult().into()));
    }
    let raw: Vec<*const ITEMIDLIST> = ids.iter().map(|p| p.0 as *const _).collect();
    unsafe { SHCreateShellItemArrayFromIDLists(&raw) }
}

pub fn open(hwnd: HWND, path: &WPath) -> R<()> {
    let dir: WPath = match path.iter().rposition(|c| *c == b'\\' as u16) {
        Some(i) => path[..i].iter().copied().chain([0]).collect(),
        None => vec![0],
    };
    let mut i = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        hwnd,
        lpFile: PCWSTR(path.as_ptr()),
        lpDirectory: PCWSTR(dir.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut i) }
}

pub fn reveal(path: &WPath) -> R<()> {
    let p = Pidl::new(path)?;
    unsafe { SHOpenFolderAndSelectItems(p.0, None, 0) }
}

/// Runs this same exe elevated. `wait`: wait until it ends and return its exit code.
pub fn elevate(hwnd: HWND, arg: &str, wait: bool) -> R<u32> {
    let exe = WStr::new(&std::env::current_exe().unwrap_or_default().to_string_lossy());
    let arg = WStr::new(arg);
    let mut i = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        hwnd,
        lpVerb: w!("runas"),
        lpFile: exe.p(),
        lpParameters: arg.p(),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    unsafe {
        ShellExecuteExW(&mut i)?;
        let h = Handle(i.hProcess);
        let mut code = 0;
        if wait {
            windows::Win32::System::Threading::WaitForSingleObject(h.0, 60_000);
            windows::Win32::System::Threading::GetExitCodeProcess(h.0, &mut code)?;
        }
        Ok(code)
    }
}

/// Calls a named command of Explorer: "copy", "cut", "delete", "properties".
pub fn verb(hwnd: HWND, paths: &[WPath], verb: &str) -> R<()> {
    let v = format!("{verb}\0");
    unsafe {
        let m: IContextMenu = items(paths)?.BindToHandler(None, &BHID_SFUIObject)?;
        let h = CreatePopupMenu()?;
        let r = m.QueryContextMenu(h, 0, 1, 0x7FFF, CMF_NORMAL).ok().and_then(|_| {
            let i = CMINVOKECOMMANDINFO {
                cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32,
                hwnd,
                lpVerb: PCSTR(v.as_ptr()),
                nShow: SW_SHOWNORMAL.0,
                ..Default::default()
            };
            m.InvokeCommand(&i)
        });
        let _ = DestroyMenu(h);
        r
    }
}

pub fn drag(hwnd: HWND, paths: &[WPath]) -> R<()> {
    unsafe {
        let d: IDataObject = items(paths)?.BindToHandler(None, &BHID_DataObject)?;
        SHDoDragDrop(Some(hwnd), &d, None, DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK).map(|_| ())
    }
}

thread_local! {
    /// The open context menu; "Open with" and "Send to" need messages passed on to draw themselves.
    static MENU: RefCell<Option<IContextMenu>> = const { RefCell::new(None) };
}

/// For the window procedure to pass on WM_INITMENUPOPUP, WM_DRAWITEM, WM_MEASUREITEM and WM_MENUCHAR.
pub fn menu_msg(msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    let m = MENU.with_borrow(|m| m.clone())?;
    unsafe {
        if let Ok(m3) = m.cast::<IContextMenu3>() {
            let mut r = LRESULT(0);
            return m3.HandleMenuMsg2(msg, wp, lp, Some(&mut r)).ok().map(|_| r);
        }
        m.cast::<IContextMenu2>().ok()?.HandleMenuMsg(msg, wp, lp).ok().map(|_| LRESULT(0))
    }
}

pub const EXTRA: u32 = 0x8001;
pub enum Picked {
    None,
    Extra(u32),
    Rename,
    Delete,
}

/// The real context menu of Explorer with a few items of our own at the top.
pub fn context_menu(hwnd: HWND, paths: &[WPath], at: POINT, extra: &[PCWSTR]) -> R<Picked> {
    unsafe {
        let m: IContextMenu = items(paths)?.BindToHandler(None, &BHID_SFUIObject)?;
        let h = CreatePopupMenu()?;
        for (i, t) in extra.iter().enumerate() {
            let _ = AppendMenuW(h, MF_STRING, EXTRA as usize + i, *t);
        }
        let _ = AppendMenuW(h, MF_SEPARATOR, 0, None);
        let more = if GetKeyState(VK_SHIFT.0 as i32) < 0 { CMF_EXTENDEDVERBS } else { 0 };
        let r = m.QueryContextMenu(h, extra.len() as u32 + 1, 1, 0x7FFF, CMF_NORMAL | CMF_CANRENAME | more).ok();
        let mut out = Ok(Picked::None);
        if let Err(e) = r {
            out = Err(e);
        } else {
            MENU.set(Some(m.clone()));
            let id = TrackPopupMenuEx(h, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, at.x, at.y, hwnd, None).0 as u32;
            MENU.set(None);
            if id >= EXTRA {
                out = Ok(Picked::Extra(id - EXTRA));
            } else if id > 0 {
                let mut name = [0u8; 64];
                let _ = m.GetCommandString(id as usize - 1, GCS_VERBA, None, PSTR(name.as_mut_ptr()), 63);
                if name.starts_with(b"rename\0") {
                    out = Ok(Picked::Rename);
                } else if name.starts_with(b"delete\0") {
                    out = Ok(Picked::Delete);
                } else {
                    let i = CMINVOKECOMMANDINFOEX {
                        cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32,
                        fMask: 0x4000 | 0x2000_0000, // UNICODE | PTINVOKE
                        hwnd,
                        lpVerb: PCSTR((id as usize - 1) as *const u8),
                        lpVerbW: PCWSTR((id as usize - 1) as *const u16),
                        nShow: SW_SHOWNORMAL.0,
                        ptInvoke: at,
                        ..Default::default()
                    };
                    out = m.InvokeCommand(&i as *const _ as *const CMINVOKECOMMANDINFO).map(|_| Picked::None);
                }
            }
        }
        let _ = DestroyMenu(h);
        out
    }
}

// ---------------------------------------------------------------- icons

/// The icon for a kind of file. Does not touch any file.
fn icon_of(path: &[u16], attr: FILE_FLAGS_AND_ATTRIBUTES) -> (usize, i32) {
    let mut i = SHFILEINFOW::default();
    let f = SHGFI_SYSICONINDEX | SHGFI_SMALLICON | SHGFI_USEFILEATTRIBUTES;
    let list = unsafe { SHGetFileInfoW(PCWSTR(path.as_ptr()), attr, Some(&mut i), size_of::<SHFILEINFOW>() as u32, f) };
    (list, i.iIcon)
}

/// The shared list of small icons of the system.
pub fn image_list() -> usize {
    icon_of(&WStr::new("x").0, FILE_ATTRIBUTE_DIRECTORY).0
}

/// Whether the file can be read without reaching beyond this PC: on a built-in or plugged-in drive, not a link to
/// somewhere else, and not a cloud file that would be downloaded first.
fn is_near(path: &str) -> bool {
    let b = path.as_bytes();
    if b.len() < 4 || !b[0].is_ascii_alphabetic() || &b[1..3] != b":\\" {
        return false;
    }
    let far = FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;
    let fixed = unsafe { GetDriveTypeW(WStr::new(&path[..3]).p()) } == 3;
    fixed && attributes(&WStr::new(path).0).is_ok_and(|a| a & far.0 == 0)
}

/// Where a shortcut takes its icon from: (file, number). Read from the file itself and not through Explorer,
/// which might go and look: a shortcut can name a server as the place of its icon, and showing it in a list of
/// results must not make this PC connect there. Layout: [MS-SHLLINK].
fn link_icon(b: &[u8]) -> Option<(String, i32)> {
    let u16_at = |i: usize| Some(u16::from_le_bytes(b.get(i..i.checked_add(2)?)?.try_into().ok()?) as usize);
    let u32_at = |i: usize| Some(u32::from_le_bytes(b.get(i..i.checked_add(4)?)?.try_into().ok()?));
    let ansi = |at: usize| {
        let s = b.get(at..)?;
        let s = &s[..s.iter().position(|c| *c == 0)?];
        let mut w = vec![0u16; s.len()];
        let n = unsafe { windows::Win32::Globalization::MultiByteToWideChar(0, Default::default(), s, Some(&mut w)) };
        Some(String::from_utf16_lossy(&w[..n as usize]))
    };
    if u32_at(0)? != 0x4C {
        return None;
    }
    let (flags, number) = (u32_at(20)?, u32_at(56)? as i32);
    let mut at = 76;
    if flags & 1 != 0 {
        at += 2 + u16_at(at)?; // list of ids for Explorer
    }
    let mut target = None;
    if flags & 2 != 0 {
        if u32_at(at + 8)? & 1 != 0 {
            let part = |field: usize| ansi(at.checked_add(u32_at(at + field)? as usize)?);
            target = Some(part(16)? + &part(24)?);
        }
        at = at.checked_add(u32_at(at)? as usize)?;
    }
    let mut icon = None;
    // Name, relative path, working folder, arguments, place of the icon.
    for bit in 2..7 {
        if flags >> bit & 1 != 0 {
            let n = u16_at(at)?;
            let wide = flags & 0x80 != 0;
            let s = b.get(at + 2..at + 2 + n * if wide { 2 } else { 1 })?;
            at += 2 + s.len();
            if bit == 6 && wide {
                let w: Vec<u16> = s.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                icon = Some(String::from_utf16_lossy(&w));
            }
        }
    }
    let p = icon.filter(|i| !i.is_empty()).or(target)?;
    // "%SystemRoot%\..."
    let p = match p.strip_prefix('%').and_then(|r| r.split_once('%')) {
        Some((name, rest)) => std::env::var(name).ok()? + rest,
        None => p,
    };
    Some((p, number))
}

/// The icon of one particular exe, ico, cur, scr or lnk file, or -1 if the general one has to do.
fn own_icon(path: &WPath) -> i32 {
    let find = || {
        let p = String::from_utf16(&path[..path.len() - 1]).ok().filter(|p| is_near(p))?;
        let (file, number) = if p.to_ascii_lowercase().ends_with(".lnk") {
            use std::io::Read;
            let mut b = vec![];
            std::fs::File::open(&p).ok()?.take(256 << 10).read_to_end(&mut b).ok()?;
            link_icon(&b).filter(|(f, _)| is_near(f))?
        } else {
            (p, 0)
        };
        let ext = file.rsplit('.').next()?.to_ascii_lowercase();
        if !matches!(&ext[..], "exe" | "ico" | "dll" | "scr" | "cur" | "icl" | "cpl" | "ocx" | "mun") {
            let (list, i) = icon_of(&WStr::new(&format!("x.{ext}")).0, FILE_ATTRIBUTE_NORMAL);
            return (list != 0).then_some(i);
        }
        Some(unsafe { Shell_GetCachedImageIndexW(WStr::new(&file).p(), number, 0) })
    };
    find().unwrap_or(-1)
}

#[derive(Default)]
struct Jobs {
    todo: Vec<(u32, WPath)>,
    done: HashMap<u32, i32>,
}

/// Icons by extension are fetched once and remembered; exe, lnk, ico and the like have their own, which a
/// background thread fetches. Internet shortcuts (.url) do not: their icon may be on a server.
pub struct Icons {
    by_ext: HashMap<Vec<u8>, i32>,
    folder: i32,
    jobs: Arc<(Mutex<Jobs>, Condvar)>,
}

impl Icons {
    pub fn new(ready: impl Fn() + Send + 'static) -> Icons {
        let jobs: Arc<(Mutex<Jobs>, Condvar)> = Default::default();
        let j = jobs.clone();
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            loop {
                let (id, path) = {
                    let mut g = j.0.lock().unwrap();
                    loop {
                        // Newest first: that is what is on screen.
                        if let Some(x) = g.todo.pop() {
                            break x;
                        }
                        g = j.1.wait(g).unwrap();
                    }
                };
                let icon = own_icon(&path);
                let mut g = j.0.lock().unwrap();
                g.done.insert(id, icon);
                let last = g.todo.is_empty();
                drop(g);
                if last {
                    ready();
                }
            }
        });
        Icons { by_ext: HashMap::new(), folder: icon_of(&WStr::new("x").0, FILE_ATTRIBUTE_DIRECTORY).1, jobs }
    }

    pub fn clear(&mut self) {
        let mut g = self.jobs.0.lock().unwrap();
        *g = Jobs::default();
        self.by_ext = HashMap::new();
    }

    pub fn get(&mut self, id: u32, name: &[u8], dir: bool, path: impl FnOnce() -> WPath) -> i32 {
        if dir {
            return self.folder;
        }
        let ext = match name.iter().rposition(|c| *c == b'.') {
            Some(i) if name.len() - i <= 16 => name[i..].to_ascii_lowercase(),
            _ => Vec::new(),
        };
        if matches!(&ext[..], b".exe" | b".lnk" | b".ico" | b".scr" | b".cur") {
            let mut g = self.jobs.0.lock().unwrap();
            match g.done.get(&id) {
                Some(i) if *i >= 0 => return *i,
                Some(_) => {}
                None => {
                    if g.done.len() > 4000 {
                        g.done.clear();
                    }
                    if !g.todo.iter().any(|t| t.0 == id) {
                        if g.todo.len() > 200 {
                            g.todo.drain(..100);
                        }
                        g.todo.push((id, path()));
                        self.jobs.1.notify_one();
                    }
                }
            }
        }
        *self.by_ext.entry(ext).or_insert_with_key(|e| {
            let mut w = vec![b'x' as u16];
            wtf8_to_wide(e, &mut w);
            w.push(0);
            icon_of(&w, FILE_ATTRIBUTE_NORMAL).1
        })
    }
    /// Forgets the icons of ids that may no longer be right: all of them if the index was replaced, otherwise
    /// only those of overlay slots, which may belong to another file by now.
    pub fn forget(&mut self, all: bool) {
        let mut g = self.jobs.0.lock().unwrap();
        g.done.retain(|id, _| !all && id & crate::index::DELTA == 0);
        g.todo.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn w(s: &str) -> WPath {
        WStr::new(s).0
    }
    #[test]
    fn paths_windows_would_change() {
        for ok in [r"C:\a\b.txt", r"C:\", r"D:\x\.hidden", r"C:\a b\tệp tin.docx", r"C:\a\...x"] {
            assert!(exact(&w(ok)), "{ok}");
        }
        for bad in [r"C:\a\report.", r"C:\a\pic.txt ", r"C:\a.\b.txt", r"C:\a \b.txt", r"C:\a\nul", r"C:\a\..", r"C:\a\b..."] {
            assert!(!exact(&w(bad)), "{bad}");
        }
        assert!(exact(&w(&format!(r"C:\{}", r"long folder name\".repeat(40) + "x"))));
    }
    /// A shortcut as Explorer writes it, put together by hand.
    fn link(icon: Option<&str>, target: &str) -> Vec<u8> {
        let mut b = vec![0u8; 76];
        b[0] = 0x4C;
        b[20] = 0x80 | 1 | 2 | if icon.is_some() { 0x40 } else { 0 };
        b[56] = 3;
        b.extend([3, 0, 9, 9, 9]); // ids
        let size = 28 + target.len() as u32 + 2;
        for x in [size, 28, 1, 0, 28, 0, size - 1] {
            b.extend(x.to_le_bytes());
        }
        b.extend(target.bytes().chain([0, 0]));
        if let Some(i) = icon {
            b.extend((i.len() as u16).to_le_bytes());
            b.extend(i.encode_utf16().flat_map(|c| c.to_le_bytes()));
        }
        b
    }
    #[test]
    fn shortcut_icons() {
        let want = |s: &str| Some((s.to_string(), 3));
        assert_eq!(link_icon(&link(None, r"C:\x\app.exe")), want(r"C:\x\app.exe"));
        assert_eq!(link_icon(&link(Some(r"\\evil\s\x.ico"), r"C:\x\app.exe")), want(r"\\evil\s\x.ico"));
        let root = std::env::var("SystemRoot").unwrap();
        assert_eq!(link_icon(&link(Some(r"%SystemRoot%\explorer.exe"), "C:\\x")), want(&format!(r"{root}\explorer.exe")));
        // Cut off anywhere: no crash.
        let b = link(Some("C:\\i.ico"), "C:\\x");
        (0..b.len()).for_each(|n| {
            link_icon(&b[..n]);
        });
        (0..b.len()).for_each(|n| {
            let mut c = b.clone();
            c[n] = 0xFF;
            link_icon(&c);
        });
        for far in [r"\\evil\s\x.ico", r"\\?\UNC\evil\s\x.ico", r"//evil/s/x.ico", "http://evil/x.ico", r"C:x.ico", "", "é:\\x"] {
            assert!(!is_near(far), "{far}");
        }
        assert!(is_near(&format!(r"{root}\explorer.exe")));
        assert!(own_icon(&w(&format!(r"{root}\explorer.exe"))) >= 0);
    }
}
