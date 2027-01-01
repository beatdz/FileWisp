//! An index file with a bad sector: an error or a panic is fine (the program then starts over with a new index),
//! reading outside the file is not.
use filewisp::{index::*, proto::*, query::*, search::*};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

fn build(p: &Path) {
    let mut b = Builder::new();
    let v = b.volume(&VolInfo { letter: b'C', serial: 1, journal: 2, ..Default::default() }).unwrap();
    for i in 0..4000u32 {
        let prec = if i < 100 { 5 } else { 20 + (i % 100) / 10 * 10 };
        let pseq = if prec == 5 { 5 } else { 1 };
        let n = if i % 7 == 0 { format!("Tài liệu {i}.doc") } else { format!("file{i}.txt") };
        let flags = if i % 10 == 0 { R_DIR } else { 0 };
        b.add(v, &Rec { flags, rec: 20 + i, seq: 1, prec, pseq, size: i as u64 * 999, mtime: i, name: n.as_bytes() }).unwrap();
    }
    b.set_usn(v, 2, 100);
    b.finish(p, 7).unwrap();
}

/// Searches in all the ways that read different tables, and looks at many results.
fn touch(x: &Index) -> usize {
    let mut n = 0;
    for (q, s) in [("", Sort::Path), ("file1", Sort::Name), ("tài", Sort::Size), ("c:\\file", Sort::Date), ("*.doc size:>5", Sort::Name)] {
        let r = search(x, &Query::parse(q, Opts::default(), &x.base.hist), s, true, &|| false).unwrap();
        for id in (0..r.total).step_by(37).filter_map(|i| r.get(i)) {
            n += x.full_path(id).len();
        }
    }
    n
}

#[test]
fn bad_sectors() {
    let d = std::env::temp_dir().join(format!("filewisp-damage-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let (good, bad) = (d.join("a.idx"), d.join("b.idx"));
    build(&good);
    let base = Base::open(&good).unwrap();
    assert!(std::fs::File::options().write(true).open(&good).is_err(), "nobody may change the file while it is in use");
    assert!(touch(&Index::new(base)) > 0);

    let bytes = std::fs::read(&good).unwrap();
    std::panic::set_hook(Box::new(|_| {}));
    let mut x = 88172645463325252u64;
    for round in 0..500 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let mut b = bytes.clone();
        let at = x as usize % (b.len() / 512) * 512;
        for (i, c) in b[at..].iter_mut().take(512).enumerate() {
            *c = if round % 2 == 0 { 0 } else { (x >> (i % 50)) as u8 ^ i as u8 };
        }
        std::fs::write(&bad, &b).unwrap();
        if let Ok(base) = Base::open(&bad) {
            let _ = catch_unwind(AssertUnwindSafe(|| touch(&Index::new(base))));
        }
    }
    let _ = std::panic::take_hook();
    std::fs::remove_dir_all(&d).unwrap();
}
