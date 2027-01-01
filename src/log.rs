//! Small error log that users can attach to a bug report. Never contains file names or search text.
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;

/// Name of the file that a crash leaves behind, next to the log.
pub const CRASHED: &str = "crashed";

static FILE: OnceLock<PathBuf> = OnceLock::new();

/// Turns logging on, crashes included.
pub fn init(path: PathBuf) {
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 256 << 10) {
        let _ = std::fs::rename(&path, path.with_extension("old.txt"));
    }
    let _ = FILE.set(path);
    std::panic::set_hook(Box::new(|p| {
        if let Some(f) = FILE.get() {
            let _ = std::fs::write(f.with_file_name(CRASHED), "");
        }
        // Only the place: the message of a panic can contain the text it was working on, and the start of the
        // path names a folder on the PC where the program was built.
        if let Some(l) = p.location() {
            let parts: Vec<&str> = l.file().split(['\\', '/']).collect();
            put(&format!("crashed at {}:{}", parts[parts.len().saturating_sub(4)..].join("/"), l.line()));
        }
    }));
}

pub fn put(s: &str) {
    let Some(p) = FILE.get() else { return };
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        // In one piece, or lines written by two threads at once would get mixed up.
        let line = format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}  {s}\n", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
        let _ = f.write_all(line.as_bytes());
    }
}
