//! The elevated part. It does two things: hand out the list of names, sizes and dates, and report changes.
//! It never reads file contents and takes no paths or commands from clients. The only thing it ever writes
//! to a drive is the USN journal, which it turns on where an internal drive has none.
//! The service runs only while an interface is connected, and ends after a minute without one.
//!
//! Only the accounts that installed FileWisp may connect. Their SIDs are kept in the service's registry key.

use crate::lang::{t, K};
use crate::ntfs::{self, Changes, Watcher};
use crate::proto::*;
use crate::util::*;
use std::io::{self, Error, ErrorKind, Read, Write};
use std::sync::atomic::{AtomicUsize, Ordering::*};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Security::Authorization::*;
use windows::Win32::Security::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Pipes::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Services::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::*;

pub const SERVICE: &str = "FileWisp";
/// Clients may read and write the pipe, but not open further server ends to impersonate the service.
pub const PIPE_ACCESS: u32 = 0x0012_019B;

// ---------------------------------------------------------------- who may connect

const KEY: PCWSTR = w!("SYSTEM\\CurrentControlSet\\Services\\FileWisp");
const USERS: PCWSTR = w!("Users");

fn sid_text(sid: PSID) -> Option<String> {
    let mut p = PWSTR::null();
    unsafe {
        ConvertSidToStringSidW(sid, &mut p).ok()?;
        let s = p.to_string().ok();
        LocalFree(Some(HLOCAL(p.0 as *mut _)));
        s
    }
}
/// Reads `s` as a SID and hands it to `f`.
fn with_sid<T>(s: &str, f: impl FnOnce(PSID) -> Option<T>) -> Option<T> {
    let (s, mut p) = (WStr::new(s), PSID::default());
    unsafe {
        ConvertStringSidToSidW(s.p(), &mut p).ok()?;
        let r = f(p);
        LocalFree(Some(HLOCAL(p.0)));
        r
    }
}

/// SID of the user this process runs as. Empty if Windows does not say.
pub fn my_sid() -> String {
    let mut h = HANDLE::default();
    let mut b = [0u64; 32];
    let mut n = 0;
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut h).is_err() {
            return String::new();
        }
        let h = Handle(h);
        if GetTokenInformation(h.0, TokenUser, Some(b.as_mut_ptr() as *mut _), size_of_val(&b) as u32, &mut n).is_err() {
            return String::new();
        }
        sid_text((*(b.as_ptr() as *const TOKEN_USER)).User.Sid).unwrap_or_default()
    }
}

/// Whether a SID in Windows' own spelling has the form of a person's account: local, domain or Microsoft Entra.
/// Below 1000 only the built-in administrator counts; the rest are guests and groups such as Domain Users.
fn is_account(sid: &str) -> bool {
    match sid.split('-').collect::<Vec<_>>()[..] {
        ["S", "1", "5", "21", _, _, _, rid] => rid == "500" || rid.parse::<u32>().is_ok_and(|r| r >= 1000),
        ["S", "1", "12", "1", _, _, _, _] => true,
        _ => false,
    }
}

/// The SID given on the command line by the unelevated interface. Anyone can write that command line, so it
/// counts only if it names an existing user (not a group), and only as Windows spells it.
/// Otherwise the account of this elevated process is used.
fn user_sid(arg: &str) -> String {
    let given = with_sid(arg, |sid| {
        let (mut a, mut b) = ([0u16; 257], [0u16; 257]);
        let (mut na, mut nb, mut kind) = (257, 257, SID_NAME_USE::default());
        let s = sid_text(sid).filter(|s| is_account(s))?;
        unsafe { LookupAccountSidW(None, sid, Some(PWSTR(a.as_mut_ptr())), &mut na, Some(PWSTR(b.as_mut_ptr())), &mut nb, &mut kind) }.ok()?;
        (kind == SidTypeUser).then_some(s)
    });
    given.unwrap_or_else(my_sid)
}

/// One access entry per SID. Anything that is not a SID is left out, whatever else it may contain.
fn grant(rights: &str, sids: &[String]) -> String {
    sids.iter().filter_map(|s| with_sid(s, sid_text)).map(|s| format!("(A;;{rights};;;{s})")).collect()
}
/// Owned by Administrators, which is how the client tells the real server from an impostor.
fn pipe_sddl(sids: &[String]) -> String {
    format!("O:BAD:(D;;GA;;;NU)(A;;GA;;;SY)(A;;GA;;;BA){}", grant("0x12019b", sids))
}
/// The users may see the state of the service and start it, but not change or stop it.
fn service_sddl(sids: &[String]) -> String {
    format!("D:(A;;CCLCSWRPWPDTLOCRRC;;;SY)(A;;CCDCLCSWRPWPDTLOCRSDRCWDWO;;;BA){}", grant("CCLCSWRPLOCRRC", sids))
}

fn read_users(root: HKEY, key: PCWSTR) -> Vec<String> {
    let mut n = 0;
    unsafe {
        if RegGetValueW(root, key, USERS, RRF_RT_REG_MULTI_SZ, None, None, Some(&mut n)).is_err() {
            return vec![];
        }
        let mut b = vec![0u16; n as usize / 2 + 1];
        n = b.len() as u32 * 2;
        if RegGetValueW(root, key, USERS, RRF_RT_REG_MULTI_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)).is_err() {
            return vec![];
        }
        b[..n as usize / 2].split(|c| *c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
    }
}
/// Adds one user and returns the whole list.
fn add_user(root: HKEY, key: PCWSTR, sid: String) -> io::Result<Vec<String>> {
    let mut v = read_users(root, key);
    if !sid.is_empty() && !v.contains(&sid) {
        v.push(sid);
    }
    let b: Vec<u16> = v.iter().flat_map(|s| s.encode_utf16().chain([0])).chain([0]).collect();
    win(unsafe { RegSetKeyValueW(root, key, USERS, REG_MULTI_SZ.0, Some(b.as_ptr() as *const _), (b.len() * 2) as u32).ok() })?;
    Ok(v)
}

/// A `--helper` has its own pipe name for its user, so it never collides with a service that serves others.
fn helper_pipe(sid: &str) -> String {
    format!("{PIPE}.{sid}")
}

// ---------------------------------------------------------------- the server

pub fn event(manual: bool) -> io::Result<Handle> {
    win(unsafe { CreateEventW(None, manual, false, None) }).map(Handle)
}

/// A read that is always pending; when it completes there is a new request, or the client has left.
struct Pending {
    ov: Box<OVERLAPPED>,
    buf: Box<[u8; REQ_LEN]>,
    ev: Handle,
    live: bool,
}

struct Conn {
    h: Handle,
    wev: Handle,
    rd: Pending,
}

// `ov` is boxed, so its address stays the same when this moves to another thread.
unsafe impl Send for Conn {}

impl Conn {
    fn new(h: Handle) -> io::Result<Conn> {
        let rd = Pending { ov: Default::default(), buf: Box::new([0; REQ_LEN]), ev: event(true)?, live: false };
        Ok(Conn { h, wev: event(true)?, rd })
    }
    fn begin(&mut self) -> io::Result<()> {
        *self.rd.ov = OVERLAPPED { hEvent: self.rd.ev.0, ..Default::default() };
        let r = win(unsafe { ReadFile(self.h.0, Some(&mut self.rd.buf[..]), None, Some(&mut *self.rd.ov)) });
        match r {
            Err(e) if e.raw_os_error() != Some(ERROR_IO_PENDING.0 as i32) => Err(e),
            _ => {
                self.rd.live = true;
                Ok(())
            }
        }
    }
    fn finish(&mut self) -> io::Result<[u8; REQ_LEN]> {
        let mut n = 0;
        let r = win(unsafe { GetOverlappedResult(self.h.0, &*self.rd.ov, &mut n, true) });
        self.rd.live = false;
        r?;
        if n as usize != REQ_LEN {
            return Err(ErrorKind::InvalidData.into());
        }
        Ok(*self.rd.buf)
    }
}
impl Write for Conn {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let mut ov = OVERLAPPED { hEvent: self.wev.0, ..Default::default() };
        let mut n = 0;
        unsafe {
            if let Err(e) = win(WriteFile(self.h.0, Some(b), None, Some(&mut ov))) {
                if e.raw_os_error() != Some(ERROR_IO_PENDING.0 as i32) {
                    return Err(e);
                }
            }
            win(GetOverlappedResult(self.h.0, &ov, &mut n, true))?;
        }
        Ok(n as usize)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
impl Drop for Conn {
    fn drop(&mut self) {
        unsafe {
            if self.rd.live {
                let _ = CancelIoEx(self.h.0, Some(&*self.rd.ov));
                let mut n = 0;
                let _ = GetOverlappedResult(self.h.0, &*self.rd.ov, &mut n, true);
            }
            let _ = DisconnectNamedPipe(self.h.0);
        }
    }
}

fn client(mut c: Conn, stop: HANDLE) -> io::Result<()> {
    let mut watch: Option<(u8, Watcher)> = None;
    c.begin()?;
    loop {
        if unsafe { WaitForMultipleObjects(&[c.rd.ev.0, stop], false, INFINITE) } != WAIT_OBJECT_0 {
            return Ok(());
        }
        let r = c.finish()?;
        c.begin()?; // the next read is already pending, which shows whether the client is still there
        let (op, letter) = (r[0], r[1] & 0x7F);
        let poll = r[1] & 0x80 != 0;
        let res = match op {
            _ if op != OP_LIST && !letter.is_ascii_uppercase() => Err(ErrorKind::InvalidInput.into()),
            OP_LIST => {
                for v in ntfs::list_volumes() {
                    write_frame(&mut c, F_VOL, &v.encode())?;
                }
                write_frame(&mut c, F_END, &[])
            }
            OP_SCAN => ntfs::scan(letter, &mut c),
            OP_WATCH => (|| {
                let mut w = match watch.take() {
                    Some((l, w)) if l == letter => w,
                    _ => Watcher::open(letter)?,
                };
                let mut ops = Vec::new();
                match w.next(u64_at(&r, 2), u64_at(&r, 10) as i64, !poll, c.rd.ev.0, &mut ops)? {
                    Changes::Ops(usn) => {
                        for part in split(&ops) {
                            write_frame(&mut c, F_OPS, part)?;
                        }
                        write_frame(&mut c, F_END, &[&r[2..10], &usn.to_le_bytes()].concat())?;
                    }
                    Changes::Rescan => write_frame(&mut c, F_RESCAN, &[])?,
                    Changes::Cancelled => return Err(ErrorKind::BrokenPipe.into()),
                }
                if !poll {
                    watch = Some((letter, w)); // external drives are let go at once, so they can be removed
                }
                Ok(())
            })(),
            _ => Err(ErrorKind::InvalidInput.into()),
        };
        if let Err(e) = res {
            write_frame(&mut c, F_ERR, &error_body(&e))?;
        }
    }
}

/// The code goes along so that the client can show the message in the user's language, not the service's.
fn error_body(e: &Error) -> Vec<u8> {
    [&e.raw_os_error().unwrap_or(0).to_le_bytes(), e.to_string().as_bytes()].concat()
}

/// Cuts a big batch of changes into pieces of about 4 MB, between records.
fn split(ops: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let (mut from, mut it) = (0, RecIter(ops));
    while it.next().is_some() {
        let at = ops.len() - it.0.len();
        if at - from > 4 << 20 {
            out.push(&ops[from..at]);
            from = at;
        }
    }
    if from < ops.len() {
        out.push(&ops[from..]);
    }
    out
}

/// Opens the pipe and answers until `stop` is set or nobody has been connected for `idle`.
/// Calls `ready` once clients can connect.
fn serve(name: &str, sddl: &str, stop: HANDLE, idle: Duration, ready: &dyn Fn()) -> io::Result<()> {
    let mut sd = PSECURITY_DESCRIPTOR::default();
    let sddl = WStr::new(sddl);
    win(unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.p(), 1, &mut sd, None) })?;
    let sa = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd.0, bInheritHandle: false.into() };
    let name = WStr::new(name);
    let active = Arc::new(AtomicUsize::new(0));
    let ev = event(true)?;
    let mut first = FILE_FLAG_FIRST_PIPE_INSTANCE;
    let mut last = Instant::now();
    loop {
        let h = unsafe {
            CreateNamedPipeW(
                name.p(),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | first,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                40,
                256 << 10,
                4096,
                0,
                Some(&sa),
            )
        };
        if h.is_invalid() {
            let e = Error::last_os_error();
            // All 40 are in use. Ending here would throw everybody out, so wait for one to leave.
            if e.raw_os_error() == Some(ERROR_PIPE_BUSY.0 as i32) && first.0 == 0 {
                match unsafe { WaitForSingleObject(stop, 200) } {
                    WAIT_TIMEOUT => continue,
                    _ => return Ok(()),
                }
            }
            return Err(e);
        }
        let h = Handle(h);
        if first.0 != 0 {
            first = FILE_FLAGS_AND_ATTRIBUTES(0);
            ready();
        }
        let mut ov = OVERLAPPED { hEvent: ev.0, ..Default::default() };
        let pending = match win(unsafe { ConnectNamedPipe(h.0, Some(&mut ov)) }) {
            Err(e) if e.raw_os_error() == Some(ERROR_IO_PENDING.0 as i32) => true,
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_CONNECTED.0 as i32) => false,
            Err(e) if e.raw_os_error() == Some(ERROR_NO_DATA.0 as i32) => continue, // came and left already
            Err(e) => return Err(e),
            Ok(_) => false,
        };
        while pending {
            match unsafe { WaitForMultipleObjects(&[ev.0, stop], false, 15_000) } {
                WAIT_OBJECT_0 => break,
                WAIT_TIMEOUT => {
                    if active.load(SeqCst) > 0 {
                        last = Instant::now();
                    }
                    if last.elapsed() < idle {
                        continue;
                    }
                }
                _ => {}
            }
            unsafe {
                let _ = CancelIoEx(h.0, Some(&ov));
                let mut n = 0;
                let _ = GetOverlappedResult(h.0, &ov, &mut n, true);
            }
            return Ok(());
        }
        let Ok(c) = Conn::new(h) else { continue };
        last = Instant::now();
        let (n, stop) = (active.clone(), stop.0 as usize);
        n.fetch_add(1, SeqCst);
        let t = std::thread::Builder::new().stack_size(256 << 10).spawn({
            let n = n.clone();
            move || {
                let _ = client(c, HANDLE(stop as *mut _));
                n.fetch_sub(1, SeqCst);
            }
        });
        if t.is_err() {
            n.fetch_sub(1, SeqCst);
        }
    }
}

// ---------------------------------------------------------------- the Windows service

static STOP: OnceLock<Handle> = OnceLock::new();
static STATUS: OnceLock<usize> = OnceLock::new();

fn report(state: SERVICE_STATUS_CURRENT_STATE, code: i32) {
    let s = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: state,
        dwControlsAccepted: if state == SERVICE_RUNNING { SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN } else { 0 },
        dwWin32ExitCode: code as u32,
        ..Default::default()
    };
    if let Some(h) = STATUS.get() {
        unsafe {
            let _ = SetServiceStatus(SERVICE_STATUS_HANDLE(*h as *mut _), &s);
        }
    }
}

unsafe extern "system" fn control(code: u32, _: u32, _: *mut core::ffi::c_void, _: *mut core::ffi::c_void) -> u32 {
    if code == SERVICE_CONTROL_STOP || code == SERVICE_CONTROL_SHUTDOWN {
        report(SERVICE_STOP_PENDING, 0);
        if let Some(e) = STOP.get() {
            let _ = SetEvent(e.0);
        }
    }
    0
}

unsafe extern "system" fn service_main(_: u32, _: *mut PWSTR) {
    let name = WStr::new(SERVICE);
    let Ok(h) = RegisterServiceCtrlHandlerExW(name.p(), Some(control), None) else { return };
    let _ = STATUS.set(h.0 as usize);
    if let Ok(e) = event(true) {
        let _ = STOP.set(e);
    }
    let r = match STOP.get() {
        // Running means that the pipe is there: whoever starts the service connects right away.
        Some(e) => serve(PIPE, &pipe_sddl(&read_users(HKEY_LOCAL_MACHINE, KEY)), e.0, Duration::from_secs(60), &|| report(SERVICE_RUNNING, 0)),
        None => Err(Error::last_os_error()),
    };
    report(SERVICE_STOPPED, r.map_or_else(|e| e.raw_os_error().unwrap_or(1), |_| 0));
}

/// `--service`: called by Windows.
pub fn run_service() {
    let mut name = WStr::new(SERVICE);
    let table = [SERVICE_TABLE_ENTRYW { lpServiceName: PWSTR(name.0.as_mut_ptr()), lpServiceProc: Some(service_main) }, Default::default()];
    unsafe {
        let _ = StartServiceCtrlDispatcherW(table.as_ptr());
    }
}

/// `--helper`: the same job without installing anything; ends by itself after the interface closes.
/// `sid`: see `user_sid`.
pub fn run_helper(sid: &str) -> io::Result<()> {
    let (e, sid) = (event(true)?, user_sid(sid));
    serve(&helper_pipe(&sid), &pipe_sddl(&[sid]), e.0, Duration::from_secs(30), &|| {})
}

struct Sc(SC_HANDLE);
impl Drop for Sc {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseServiceHandle(self.0);
        }
    }
}

fn scm(access: u32) -> io::Result<Sc> {
    win(unsafe { OpenSCManagerW(None, None, access) }).map(Sc)
}
fn open(m: &Sc, access: u32) -> io::Result<Sc> {
    let n = WStr::new(SERVICE);
    win(unsafe { OpenServiceW(m.0, n.p(), access) }).map(Sc)
}
fn status(s: &Sc) -> SERVICE_STATUS {
    let mut st = SERVICE_STATUS::default();
    unsafe {
        let _ = QueryServiceStatus(s.0, &mut st);
    }
    st
}

/// The service is there and this user may use it.
pub fn installed() -> bool {
    scm(SC_MANAGER_CONNECT).and_then(|m| open(&m, SERVICE_START | SERVICE_QUERY_STATUS)).is_ok()
}

/// Wakes the service and waits until it can be connected to. Needs no elevation for the users on the list.
pub fn start() -> io::Result<()> {
    let s = open(&scm(SC_MANAGER_CONNECT)?, SERVICE_START | SERVICE_QUERY_STATUS)?;
    for i in 0..100 {
        match status(&s).dwCurrentState {
            SERVICE_RUNNING => return Ok(()),
            // More than once, because it may just have been on its way to stop from being idle.
            SERVICE_STOPPED if i % 20 == 0 => match win(unsafe { StartServiceW(s.0, None) }) {
                Err(e) if e.raw_os_error() != Some(ERROR_SERVICE_ALREADY_RUNNING.0 as i32) => return Err(e),
                _ => {}
            },
            _ => {}
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let code = WIN32_ERROR(status(&s).dwWin32ExitCode);
    Err(os(if code == ERROR_SUCCESS { ERROR_SERVICE_REQUEST_TIMEOUT } else { code }))
}

fn stop_wait(s: &Sc) {
    for _ in 0..100 {
        match status(s).dwCurrentState {
            SERVICE_STOPPED => break,
            SERVICE_RUNNING => unsafe {
                let _ = ControlService(s.0, SERVICE_CONTROL_STOP, &mut SERVICE_STATUS::default());
            },
            _ => {}
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Stops the service if it is running.
pub fn stop() {
    if let Ok(s) = scm(SC_MANAGER_CONNECT).and_then(|m| open(&m, SERVICE_ALL_ACCESS)) {
        stop_wait(&s);
    }
}

/// Registers the service for `exe`, or updates it, and adds `sid` (see `user_sid`) to those who may use it.
/// Leaves the service stopped, so that the next start uses the new file and the new list.
pub fn register(exe: &std::path::Path, sid: &str) -> io::Result<()> {
    let m = scm(SC_MANAGER_CONNECT | SC_MANAGER_CREATE_SERVICE)?;
    let old = open(&m, SERVICE_ALL_ACCESS).ok();
    let cmd = WStr::new(&format!("\"{}\" --service", exe.display()));
    let (name, title) = (WStr::new(SERVICE), WStr::new("FileWisp file list reader"));
    let none = PCWSTR::null();
    let s = match old {
        Some(s) => {
            win(unsafe {
                ChangeServiceConfigW(s.0, SERVICE_WIN32_OWN_PROCESS, SERVICE_DEMAND_START, SERVICE_ERROR_NORMAL, cmd.p(), none, None, none, none, none, title.p())
            })?;
            s
        }
        None => Sc(win(unsafe {
            CreateServiceW(m.0, name.p(), title.p(), SERVICE_ALL_ACCESS, SERVICE_WIN32_OWN_PROCESS, SERVICE_DEMAND_START, SERVICE_ERROR_NORMAL, cmd.p(), none, None, none, none, none)
        })?),
    };
    let mut text = WStr::new(t(K::svc_text));
    let d = SERVICE_DESCRIPTIONW { lpDescription: PWSTR(text.0.as_mut_ptr()) };
    // Drops every privilege of SYSTEM that is not needed.
    let mut privs: Vec<u16> = "SeChangeNotifyPrivilege\0\0".encode_utf16().collect();
    let p = SERVICE_REQUIRED_PRIVILEGES_INFOW { pmszRequiredPrivileges: PWSTR(privs.as_mut_ptr()) };
    let mut sd = PSECURITY_DESCRIPTOR::default();
    let sddl = WStr::new(&service_sddl(&add_user(HKEY_LOCAL_MACHINE, KEY, user_sid(sid))?));
    unsafe {
        let _ = ChangeServiceConfig2W(s.0, SERVICE_CONFIG_DESCRIPTION, Some(&d as *const _ as *const _));
        win(ChangeServiceConfig2W(s.0, SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO, Some(&p as *const _ as *const _)))?;
        win(ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.p(), 1, &mut sd, None))?;
        win(SetServiceObjectSecurity(s.0, DACL_SECURITY_INFORMATION, sd))?;
    }
    stop_wait(&s); // a window that is still open may have woken it in the meantime
    Ok(())
}

/// Removes the service and the list of its users.
pub fn unregister() {
    if let Ok(s) = scm(SC_MANAGER_CONNECT).and_then(|m| open(&m, SERVICE_ALL_ACCESS)) {
        stop_wait(&s);
        unsafe {
            let _ = RegDeleteKeyValueW(HKEY_LOCAL_MACHINE, KEY, USERS);
            let _ = DeleteService(s.0);
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

// ---------------------------------------------------------------- the client

pub struct Client(std::fs::File);
impl Client {
    pub fn connect() -> io::Result<Client> {
        // The service may be missing or may serve other accounts only. A helper of our own counts as well.
        Client::open(PIPE).or_else(|e| match Client::open(&helper_pipe(&my_sid())) {
            Err(h) if h.kind() == ErrorKind::NotFound => Err(e),
            r => r,
        })
    }
    fn open(name: &str) -> io::Result<Client> {
        use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
        let t = Instant::now();
        loop {
            // SECURITY_IDENTIFICATION: whoever is at the other end cannot borrow our rights.
            let r = std::fs::OpenOptions::new().access_mode(PIPE_ACCESS).security_qos_flags(0x0001_0000).open(name);
            match r {
                Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY.0 as i32) && t.elapsed() < Duration::from_secs(5) => {
                    std::thread::sleep(Duration::from_millis(20))
                }
                Ok(f) if !elevated_owner(HANDLE(f.as_raw_handle())) => return Err(os(ERROR_INVALID_OWNER)),
                r => return r.map(Client),
            }
        }
    }
    /// Waits until a helper that was just launched answers, or the service is there.
    pub fn wait(max: Duration) {
        let (t, n) = (Instant::now(), WStr::new(&helper_pipe(&my_sid())));
        while t.elapsed() < max && !installed() && !unsafe { WaitNamedPipeW(n.p(), 1) }.as_bool() {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    pub fn send(&mut self, op: u8, letter: u8, journal: u64, usn: i64) -> io::Result<()> {
        self.0.write_all(&request(op, letter, journal, usn))
    }
    pub fn recv(&mut self, buf: &mut Vec<u8>) -> io::Result<u8> {
        let k = read_frame(&mut self.0, buf)?;
        if k == F_ERR {
            return Err(match u32_at(buf, 0) as i32 {
                0 => Error::other(String::from_utf8_lossy(buf.get(4..).unwrap_or(&[])).into_owned()),
                code => Error::from_raw_os_error(code),
            });
        }
        Ok(k)
    }
    pub fn list(&mut self) -> io::Result<Vec<VolInfo>> {
        self.send(OP_LIST, 0, 0, 0)?;
        let (mut v, mut b) = (Vec::new(), Vec::new());
        while self.recv(&mut b)? == F_VOL {
            v.push(VolInfo::decode(&b));
        }
        Ok(v)
    }
}
/// Any program can create a pipe with our name, but only an elevated one can make Administrators its owner.
fn elevated_owner(h: HANDLE) -> bool {
    let (mut sid, mut sd) = (PSID::default(), PSECURITY_DESCRIPTOR::default());
    unsafe {
        if GetSecurityInfo(h, SE_KERNEL_OBJECT, OWNER_SECURITY_INFORMATION, Some(&mut sid), None, None, None, Some(&mut sd)).is_err() {
            return false;
        }
        let ok = IsWellKnownSid(sid, WinBuiltinAdministratorsSid).as_bool();
        LocalFree(Some(HLOCAL(sd.0)));
        ok
    }
}
impl Read for Client {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.0.read(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;

    const OTHER: &str = "S-1-5-21-1111111111-2222222222-3333333333-1001";

    fn admin() -> bool {
        scm(SC_MANAGER_CREATE_SERVICE).is_ok()
    }
    /// Runs a server under a name of its own until the returned value is dropped.
    struct Server(Arc<Handle>, Option<std::thread::JoinHandle<io::Result<()>>>, String);
    impl Server {
        fn new(tag: &str, sddl: String) -> Server {
            let name = format!("{PIPE}.test-{tag}-{}", std::process::id());
            let (stop, n) = (Arc::new(event(true).unwrap()), name.clone());
            let s = stop.clone();
            let (tx, rx) = std::sync::mpsc::channel();
            let t = std::thread::spawn(move || serve(&n, &sddl, s.0, Duration::from_secs(60), &|| tx.send(()).unwrap()));
            rx.recv_timeout(Duration::from_secs(10)).expect("no pipe");
            Server(stop, Some(t), name)
        }
        fn running(&self) -> bool {
            !self.1.as_ref().unwrap().is_finished()
        }
        fn open(&self) -> io::Result<File> {
            let t = Instant::now();
            loop {
                match File::options().read(true).write(true).open(&self.2) {
                    Err(e) if t.elapsed() < Duration::from_secs(10) && e.kind() != ErrorKind::PermissionDenied => std::thread::sleep(Duration::from_millis(5)),
                    r => return r,
                }
            }
        }
    }
    impl Drop for Server {
        fn drop(&mut self) {
            let _ = unsafe { SetEvent(self.0 .0) };
            let r = self.1.take().unwrap().join().unwrap();
            assert!(r.is_ok() || std::thread::panicking(), "{r:?}");
        }
    }
    /// Rights for the current user only, including the right to open more server ends.
    fn mine() -> String {
        format!("D:(A;;GA;;;{})", my_sid())
    }
    fn ask(f: &mut File, op: u8, letter: u8) -> io::Result<(u8, Vec<u8>)> {
        f.write_all(&request(op, letter, 0, 0))?;
        let mut b = vec![];
        read_frame(f, &mut b).map(|k| (k, b))
    }

    #[test]
    fn only_accounts_pass() {
        let me = my_sid();
        assert!(me.starts_with("S-1-"), "{me}");
        assert_eq!(user_sid(&me), me);
        for s in [OTHER, "S-1-5-21-1-2-3-500", "S-1-12-1-1-2-3-4"] {
            assert!(is_account(s), "{s}");
        }
        let domain = me.rsplit_once('-').unwrap().0;
        let bad = [
            "", "-", "x", "BA", "WD", "IU", "SY", "AU", // the short names that SDDL knows
            "S-1-1-0", "S-1-5-2", "S-1-5-4", "S-1-5-11", "S-1-5-18", "S-1-5-32-544", "S-1-5-32-545", "S-1-15-2-1", "S-1-16-4096",
            "S-1-5-21-1-2-3", "S-1-5-21-1-2-3-501", "S-1-5-21-1-2-3-512", "S-1-5-21-1-2-3-513", "S-1-5-21-1-2-3-4-1001", "S-1-12-1-1-2-3", "S-1-12-2-1-2-3-4",
            &format!("{domain}-513"), &format!("{me})(A;;GA;;;WD"), &format!("{me}\0)(A;;GA;;;WD)"), &format!(" {me} x"),
            OTHER, // the right form, but nobody here has it
        ];
        for s in bad {
            assert!(!is_account(s) || s == OTHER, "{s}");
            assert_eq!(user_sid(s), me, "{s}"); // falls back to the account of the process
        }
    }

    #[test]
    fn access_lists() {
        let v = [OTHER.to_string(), ")(A;;GA;;;WD)".into(), format!("{OTHER})(A;;GA;;;WD"), "".into(), "S-1-12-1-1-2-3-4".into()];
        let (p, s) = (pipe_sddl(&v), service_sddl(&v));
        assert_eq!(p, format!("O:BAD:(D;;GA;;;NU)(A;;GA;;;SY)(A;;GA;;;BA)(A;;0x12019b;;;{OTHER})(A;;0x12019b;;;S-1-12-1-1-2-3-4)"));
        assert!(s.ends_with(&format!("(A;;CCLCSWRPLOCRRC;;;{OTHER})(A;;CCLCSWRPLOCRRC;;;S-1-12-1-1-2-3-4)")));
        for x in [p, s, pipe_sddl(&[]), service_sddl(&[])] {
            let (w, mut sd) = (WStr::new(&x), PSECURITY_DESCRIPTOR::default());
            unsafe {
                ConvertStringSecurityDescriptorToSecurityDescriptorW(w.p(), 1, &mut sd, None).unwrap();
                LocalFree(Some(HLOCAL(sd.0)));
            }
            assert!(!["WD", "IU", "AU", "BU"].iter().any(|g| x.contains(&format!(";;;{g})"))), "{x}");
        }
    }

    #[test]
    fn user_list_in_the_registry() {
        let key = WStr::new(&format!("Software\\FileWisp-test-{}", std::process::id()));
        let k = key.p();
        assert!(read_users(HKEY_CURRENT_USER, k).is_empty());
        let long: Vec<String> = (0..40).map(|i| format!("{OTHER}{i}")).collect();
        for s in &long {
            add_user(HKEY_CURRENT_USER, k, s.clone()).unwrap();
        }
        let again = add_user(HKEY_CURRENT_USER, k, long[3].clone()).unwrap();
        let empty = add_user(HKEY_CURRENT_USER, k, String::new()).unwrap();
        let read = read_users(HKEY_CURRENT_USER, k);
        let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, k) };
        assert!(long == again && long == empty && long == read);
    }

    #[test]
    fn others_are_refused() {
        if admin() {
            return; // administrators always have access
        }
        // Only an elevated process may name Administrators as the owner.
        let list = |sids: &[String]| pipe_sddl(sids).replace("O:BA", "");
        let s = Server::new("other", list(&[OTHER.into()]));
        assert_eq!(s.open().unwrap_err().kind(), ErrorKind::PermissionDenied);
        drop(s);
        let name = WStr::new(&format!("{PIPE}.test-listed-{}", std::process::id()));
        let (sddl, mut sd) = (WStr::new(&list(&[OTHER.into(), my_sid()])), PSECURITY_DESCRIPTOR::default());
        unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.p(), 1, &mut sd, None).unwrap() };
        let sa = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd.0, bInheritHandle: false.into() };
        let _h = Handle(unsafe { CreateNamedPipeW(name.p(), PIPE_ACCESS_DUPLEX, PIPE_TYPE_BYTE, 2, 512, 512, 0, Some(&sa)) });
        let name = name.0[..name.0.len() - 1].iter().map(|c| *c as u8 as char).collect::<String>();
        // The right to connect is there, and the client then notices that this is not the real server.
        let e = Client::open(&name).err().unwrap();
        assert_eq!(e.raw_os_error(), Some(ERROR_INVALID_OWNER.0 as i32));
    }

    /// Complete run with the real access list. Only possible elevated, as on a build server.
    #[test]
    fn elevated_server() {
        if !admin() {
            return;
        }
        let s = Server::new("real", pipe_sddl(&[my_sid()]));
        let mut c = Client::open(&s.2).unwrap();
        for v in c.list().unwrap() {
            assert!(v.letter.is_ascii_uppercase() && v.records > 0, "{v:?}");
        }
    }

    #[test]
    fn bad_requests() {
        let s = Server::new("bad", mine());
        let mut f = s.open().unwrap();
        for (op, letter) in [(OP_SCAN, 0), (OP_WATCH, b'?'), (OP_SCAN, b'c'), (99, b'C'), (0, 0)] {
            assert_eq!(ask(&mut f, op, letter).unwrap().0, F_ERR);
        }
        if !admin() {
            // Errors travel with their Windows code.
            let (k, b) = ask(&mut f, OP_SCAN, b'C').unwrap();
            assert_eq!((k, u32_at(&b, 0)), (F_ERR, ERROR_ACCESS_DENIED.0));
        }
        f.write_all(&[1, 2, 3]).unwrap(); // half a request ends the connection, not the server
        assert!(read_frame(&mut f, &mut vec![]).is_err());
        assert_eq!(ask(&mut s.open().unwrap(), 99, b'C').unwrap().0, F_ERR);
        assert!(s.running());
    }

    /// Neither clients that leave at once nor too many of them may end the service for everybody.
    #[test]
    fn survives_rude_clients() {
        let s = Server::new("rude", mine());
        std::thread::scope(|x| {
            for _ in 0..4 {
                x.spawn(|| (0..500).for_each(|_| drop(File::options().read(true).write(true).open(&s.2))));
            }
        });
        assert!(s.running());
        let mut all: Vec<File> = (0..40).map(|_| s.open().unwrap()).collect();
        std::thread::sleep(Duration::from_millis(600));
        assert!(s.running());
        assert_eq!(ask(&mut all[39], 99, b'C').unwrap().0, F_ERR);
        all.truncate(10);
        assert_eq!(ask(&mut s.open().unwrap(), 99, b'C').unwrap().0, F_ERR);
    }
}
