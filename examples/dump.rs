//! dump <output folder>: run elevated; writes the raw scan of each drive to a file, so that everything else can be
//! tried without elevation.
use std::io::Write;
use std::time::Instant;
fn main() {
    let dir = std::env::args().nth(1).expect("no output folder given");
    let mut log = std::fs::File::create(format!("{dir}/dump.log")).unwrap();
    for v in filewisp::ntfs::list_volumes() {
        let t = Instant::now();
        let _ = writeln!(log, "{v:?}");
        let r = std::fs::File::create(format!("{dir}/{}.scan", v.letter as char)).and_then(|f| {
            let mut w = std::io::BufWriter::with_capacity(1 << 20, f);
            filewisp::proto::write_frame(&mut w, filewisp::proto::F_VOL, &v.encode())?;
            filewisp::ntfs::scan(v.letter, &mut w)?;
            w.flush()
        });
        let _ = writeln!(log, "{}: {:?} {:?}", v.letter as char, r, t.elapsed());
    }
    let _ = writeln!(log, "done");
}
