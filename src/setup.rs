//! Installs, updates and uninstalls itself: this one exe is the whole setup.

use crate::svc;
use crate::util::*;
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::core::{w, Interface, PCWSTR};
use windows::Win32::Foundation::ERROR_FILE_INVALID;
use windows::Win32::Storage::FileSystem::{MoveFileExW, FILE_SHARE_READ, MOVEFILE_DELAY_UNTIL_REBOOT};
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::{SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::ProcessStatus::GetMappedFileNameW;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const UNINST: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\FileWisp");
pub const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

fn known(id: &windows::core::GUID) -> io::Result<PathBuf> {
    unsafe {
        let p = win(SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None))?;
        let s = String::from_utf16_lossy(p.as_wide());
        CoTaskMemFree(Some(p.0 as *const _));
        Ok(s.into())
    }
}
/// Asks Windows and not the environment, because the elevated process uses this too.
/// On 64-bit Windows a 32-bit build goes to the same folder, registry keys and service as the 64-bit one.
/// Otherwise both could be installed, and removing one would break the other.
pub fn dir() -> PathBuf {
    let shared = if cfg!(target_pointer_width = "32") {
        reg_text(HKEY_LOCAL_MACHINE, w!("Software\\Microsoft\\Windows\\CurrentVersion"), w!("ProgramFilesDir")).map(PathBuf::from)
    } else {
        None
    };
    shared.or_else(|| known(&FOLDERID_ProgramFiles).ok()).unwrap_or("C:\\Program Files".into()).join("FileWisp")
}
pub fn exe() -> PathBuf {
    dir().join("FileWisp.exe")
}
pub fn data_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("FileWisp")
}

pub fn reg_text(root: HKEY, key: PCWSTR, name: PCWSTR) -> Option<String> {
    let mut b = [0u16; 512];
    let mut n = size_of_val(&b) as u32;
    unsafe { RegGetValueW(root, key, name, RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)).ok().ok()? };
    Some(String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]))
}
fn reg_put(root: HKEY, key: PCWSTR, name: PCWSTR, kind: REG_VALUE_TYPE, v: &[u8]) -> io::Result<()> {
    let mut h = HKEY::default();
    unsafe {
        win(RegCreateKeyExW(root, key, None, None, REG_OPTION_NON_VOLATILE, KEY_SET_VALUE | KEY_WOW64_64KEY, None, &mut h, None).ok())?;
        let r = RegSetValueExW(h, name, None, kind, Some(v));
        let _ = RegCloseKey(h);
        win(r.ok())
    }
}
pub fn reg_set(root: HKEY, key: PCWSTR, name: PCWSTR, v: &str) -> io::Result<()> {
    reg_put(root, key, name, REG_SZ, &WStr::new(v).0.iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<u8>>())
}
fn reg_num(key: PCWSTR, name: PCWSTR, v: u32) {
    let _ = reg_put(HKEY_LOCAL_MACHINE, key, name, REG_DWORD, &v.to_le_bytes());
}

/// The installed version, if any.
pub fn installed() -> Option<String> {
    if !exe().is_file() {
        return None;
    }
    reg_text(HKEY_LOCAL_MACHINE, UNINST, w!("DisplayVersion"))
}
pub fn running_installed() -> bool {
    std::env::current_exe().is_ok_and(|p| p.as_os_str().eq_ignore_ascii_case(exe().as_os_str()))
}
/// "0.10.2" > "0.9.9"
pub fn newer(a: &str, b: &str) -> bool {
    let p = |s: &str| -> Vec<u32> { s.split('.').map(|x| x.parse().unwrap_or(0)).collect() };
    p(a) > p(b)
}

fn shortcut() -> io::Result<PathBuf> {
    Ok(known(&FOLDERID_CommonPrograms)?.join("FileWisp.lnk"))
}

/// Scanners like to hold new files for a moment, so a few tries.
fn patient<T>(f: impl Fn() -> io::Result<T>) -> io::Result<T> {
    for _ in 0..10 {
        if let Ok(x) = f() {
            return Ok(x);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    f()
}
fn aside(p: &Path) -> PathBuf {
    p.with_extension(format!("old{}", std::process::id()))
}
/// Deletes an exe that may still be running: then Windows does it at the next restart.
fn discard(p: &Path) {
    if std::fs::remove_file(p).is_err() {
        for x in [p, &dir()] {
            let t = WStr::new(&x.to_string_lossy());
            unsafe {
                // The folder only goes if it is empty by then, so updating or installing again does no harm.
                let _ = MoveFileExW(t.p(), None, MOVEFILE_DELAY_UNTIL_REBOOT);
            }
        }
    }
}
/// Writes `src` to `to`, whole or not at all: if anything fails, the old file is still there.
/// Not `fs::copy`: that also copies the mark of a downloaded file, and Windows would then ask for confirmation at
/// every start.
fn put_in_place(src: &mut impl io::Read, to: &Path) -> io::Result<()> {
    let (new, old) = (to.with_extension("new"), aside(to));
    let mut write = || -> io::Result<()> {
        let mut f = std::fs::File::create(&new)?;
        io::copy(src, &mut f)?;
        f.sync_all()
    };
    let r = write().and_then(|_| {
        // A running exe cannot be deleted or overwritten, but it can be renamed.
        let had = to.exists();
        if had {
            patient(|| std::fs::rename(to, &old))?;
        }
        patient(|| std::fs::rename(&new, to)).inspect_err(|_| {
            if had {
                let _ = patient(|| std::fs::rename(&old, to));
            }
        })
    });
    if r.is_ok() {
        discard(&old);
    } else {
        let _ = std::fs::remove_file(&new);
    }
    r
}

/// The file this process runs from, opened so that nobody can replace or rename it while it is being copied.
/// Going by the path alone would be a way in: whoever swaps the file after the user said Yes to Windows' question
/// would have their own program installed as a service.
fn own_exe() -> io::Result<std::fs::File> {
    // Windows knows the name of the running file even if it was renamed since the start.
    let name = || {
        let mut b = vec![0u16; 32768];
        let n = unsafe { GetMappedFileNameW(GetCurrentProcess(), own_exe as *const std::ffi::c_void, &mut b) };
        b.truncate(n as usize);
        String::from_utf16_lossy(&b)
    };
    let at = name();
    let f = std::fs::File::options().read(true).share_mode(FILE_SHARE_READ.0).open(format!(r"\\?\GLOBALROOT{at}"))?;
    // From here on it cannot be renamed. Still the same name: what was opened is the running file.
    if at.is_empty() || name() != at {
        return Err(os(ERROR_FILE_INVALID));
    }
    Ok(f)
}

fn sweep() {
    for f in std::fs::read_dir(dir()).into_iter().flatten().flatten() {
        if f.path().extension().and_then(|e| e.to_str()).is_some_and(|e| e.starts_with("old") || e == "new") {
            let _ = std::fs::remove_file(f.path());
        }
    }
}

/// A process keeps its current folder from being deleted and its drive from being ejected, so move to one that stays.
pub fn settle() {
    let _ = std::env::set_current_dir(windows_dir());
}

/// For the elevated modes: load DLLs from the system folder only.
pub fn harden() {
    unsafe {
        let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
    }
}

/// `--install` (elevated): first installation, update, or access for one more user.
/// `sid` is the user who asked for it, see `svc::register`.
/// The exe has to be in Program Files: a service that runs as SYSTEM must not be where anyone can replace it.
pub fn install(sid: &str) -> io::Result<()> {
    let (mut me, to) = (own_exe()?, exe());
    svc::stop();
    std::fs::create_dir_all(dir())?;
    if !running_installed() {
        sweep();
        put_in_place(&mut me, &to)?;
    }
    svc::register(&to, sid)?;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let l: IShellLinkW = win(CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER))?;
        let t = WStr::new(&to.to_string_lossy());
        win(l.SetPath(t.p()))?;
        win(l.SetDescription(w!("Instant file search")))?;
        let at = WStr::new(&shortcut()?.to_string_lossy());
        win(win(l.cast::<IPersistFile>())?.Save(at.p(), true))?;
    }
    let path = to.display();
    for (k, v) in [
        (w!("DisplayName"), "FileWisp".to_string()),
        (w!("DisplayVersion"), VERSION.into()),
        (w!("Publisher"), "FileWisp contributors".into()),
        (w!("DisplayIcon"), path.to_string()),
        (w!("InstallLocation"), dir().display().to_string()),
        (w!("UninstallString"), format!("\"{path}\" --uninstall")),
    ] {
        reg_set(HKEY_LOCAL_MACHINE, UNINST, k, &v)?;
    }
    reg_num(UNINST, w!("NoModify"), 1);
    reg_num(UNINST, w!("NoRepair"), 1);
    reg_num(UNINST, w!("EstimatedSize"), std::fs::metadata(&to).map_or(1024, |m| (m.len() / 1024) as u32));
    svc::start()
}

/// `--uninstall-admin`: the part of uninstalling that needs elevation.
pub fn uninstall_admin() -> io::Result<()> {
    svc::unregister();
    sweep();
    let (at, old) = (exe(), aside(&exe()));
    if at.exists() {
        patient(|| std::fs::rename(&at, &old))?;
        discard(&old);
    }
    if let Ok(p) = shortcut() {
        let _ = std::fs::remove_file(p);
    }
    let _ = std::fs::remove_dir(dir()); // only if it is empty
    // The entry in Windows Settings goes last: until then, uninstalling can be tried again.
    unsafe {
        let _ = RegDeleteKeyExW(HKEY_LOCAL_MACHINE, UNINST, KEY_WOW64_64KEY.0, None);
    }
    Ok(())
}

/// Removes what belongs to the user: index, settings, the entry that starts it with Windows.
pub fn forget_user() {
    unsafe {
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, w!("FileWisp"));
    }
    let d = data_dir();
    for f in std::fs::read_dir(&d).into_iter().flatten().flatten() {
        let p = f.path();
        // Only files made by this program.
        let ours = matches!(p.extension().and_then(|e| e.to_str()), Some("idx" | "ovl" | "tmp")) || matches!(p.file_name().and_then(|e| e.to_str()), Some("config.ini" | "log.txt" | "log.old.txt" | crate::log::CRASHED));
        if ours {
            let _ = std::fs::remove_file(p);
        }
    }
    let _ = std::fs::remove_dir(d);
}

/// Waits until a process is gone.
pub fn wait_pid(pid: u32) {
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            let h = Handle(h);
            WaitForSingleObject(h.0, 15_000);
        }
    }
    std::thread::sleep(Duration::from_millis(50));
}

#[cfg(test)]
mod tests {
    #[test]
    fn versions() {
        use super::newer;
        assert!(newer("0.10.0", "0.9.9") && newer("1.0.0", "0.99.0") && !newer("1.0.0", "1.0.0") && !newer("0.9", "0.9.1"));
    }
    #[test]
    fn replacing() {
        let d = std::env::temp_dir().join(format!("filewisp-put-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let to = d.join("a.exe");
        let names = || std::fs::read_dir(&d).unwrap().flatten().map(|f| f.file_name().into_string().unwrap()).collect::<Vec<_>>();
        super::put_in_place(&mut &b"one"[..], &to).unwrap();
        super::put_in_place(&mut &b"two"[..], &to).unwrap();
        assert_eq!((std::fs::read(&to).unwrap(), names()), (b"two".to_vec(), vec!["a.exe".to_string()]));
        // A source that breaks off leaves the old file alone.
        struct Broken;
        impl std::io::Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::UnexpectedEof.into())
            }
        }
        assert!(super::put_in_place(&mut Broken, &to).is_err());
        // So does one that something else holds on to.
        let held = std::fs::File::open(&to).unwrap();
        let keep = std::os::windows::fs::OpenOptionsExt::share_mode(std::fs::File::options().read(true), 1).open(&to).unwrap();
        assert!(super::put_in_place(&mut &b"three"[..], &to).is_err());
        drop((held, keep));
        assert_eq!((std::fs::read(&to).unwrap(), names()), (b"two".to_vec(), vec!["a.exe".to_string()]));
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// The running file is found under its new name after it was renamed, and is pinned while it is open.
    #[test]
    fn own_file() {
        use std::io::Read;
        let me = std::env::current_exe().unwrap();
        let moved = me.with_extension("moved");
        let read = || {
            let mut v = vec![];
            super::own_exe().unwrap().read_to_end(&mut v).unwrap();
            v
        };
        let want = std::fs::read(&me).unwrap();
        assert!(read() == want);
        std::fs::rename(&me, &moved).unwrap();
        std::fs::write(&me, "planted").unwrap();
        let got = read();
        let f = super::own_exe().unwrap();
        let pinned = std::fs::rename(&moved, me.with_extension("x")).is_err();
        drop(f);
        std::fs::remove_file(&me).unwrap();
        std::fs::rename(&moved, &me).unwrap();
        assert!(got == want && pinned);
    }
    /// 32-bit and 64-bit builds must agree on where the program is installed.
    #[test]
    fn one_folder_for_both() {
        let want = std::env::var("ProgramW6432").or_else(|_| std::env::var("ProgramFiles")).unwrap();
        assert_eq!(super::dir(), std::path::Path::new(&want).join("FileWisp"));
    }
}
