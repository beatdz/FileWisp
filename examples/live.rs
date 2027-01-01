//! live <index folder> [query...]: runs the real engine without a window against the running service or helper.
//! 1. Shuffles real files in a temporary folder and compares the index with the real folder tree.
//! 2. Prints the number of results of the queries.
//! 3. Scans everything again and compares it with the index that was updated step by step.
use std::{collections::BTreeMap, fs, path::{Path, PathBuf}, sync::Mutex, time::*};
use filewisp::{engine::*, index::*, proto::*, query::*, search::*, svc::Client, util::calm};
struct Quiet;
impl Notify for Quiet {
    fn results(&self, _: bool) {}
    fn phase(&self) {}
}
type Tree = BTreeMap<String, (bool, u64)>;
fn walk(p: &Path, t: &mut Tree) {
    for e in fs::read_dir(p).unwrap().flatten() {
        let m = e.metadata().unwrap();
        // Size from a handle: the directory entry of a hard link may hold an old one.
        let size = if m.is_dir() { 0 } else { fs::File::open(e.path()).unwrap().metadata().unwrap().len() };
        t.insert(e.path().to_string_lossy().into(), (m.is_dir(), size));
        if m.is_dir() {
            walk(&e.path(), t);
        }
    }
}
fn seen(x: &Index, root: &str) -> Tree {
    let q = Query::parse(&format!("\"{root}\\\""), Opts::default(), &x.base.hist);
    let r = search(x, &q, Sort::Path, false, &|| false).unwrap();
    (0..r.total).map(|i| r.get(i).unwrap()).map(|id| (String::from_utf8(x.full_path(id)).unwrap(), (x.is_dir(id), x.size(id)))).collect()
}
fn main() {
    calm();
    let a: Vec<String> = std::env::args().skip(1).collect();
    let t = Instant::now();
    let e = Engine::start(PathBuf::from(&a[0]), vec![], Box::new(Quiet));
    while e.phase() != Phase::Ready {
        if let Phase::Error(m) = e.phase() {
            panic!("{m}");
        }
        assert!(e.phase() != Phase::NeedAdmin && t.elapsed().as_secs() < 90, "{:?}", e.phase());
        std::thread::sleep(Duration::from_millis(50));
    }
    println!("ready after {:?}", t.elapsed());

    let root = std::env::temp_dir().join(format!("filewisp-test-live-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let (mut seed, mut dirs, mut files) = (2463534242u64, vec![root.clone()], Vec::<PathBuf>::new());
    let mut rnd = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 9) as usize % n.max(1)
    };
    let names = ["Tài liệu", "ảnh cưới", "a", "B", "Ghi chú", "src"];
    for round in 0..4 {
        for i in 0..350 {
            let d = dirs[rnd(dirs.len())].clone();
            let n = format!("{} {round}-{i}", names[rnd(names.len())]);
            match rnd(9) {
                0..=2 => fs::write(d.join(n + ".txt"), vec![7u8; rnd(9000)]).map(|_| ()).unwrap(),
                3 => {
                    fs::create_dir(d.join(&n)).unwrap();
                    dirs.push(d.join(n));
                }
                k => {
                    files.clear();
                    let mut t = Tree::new();
                    walk(&root, &mut t);
                    files.extend(t.iter().filter(|x| !x.1 .0).map(|x| PathBuf::from(x.0)));
                    if files.is_empty() {
                        continue;
                    }
                    let f = files[rnd(files.len())].clone();
                    match k {
                        4 => fs::rename(&f, d.join(n + ".md")).unwrap(),
                        5 => fs::remove_file(&f).unwrap(),
                        6 => fs::write(&f, vec![1u8; rnd(70_000)]).unwrap(),
                        7 => fs::hard_link(&f, d.join(n + ".lnk2")).unwrap(),
                        _ if dirs.len() > 3 => {
                            let s = dirs[1 + rnd(dirs.len() - 1)].clone();
                            if rnd(3) == 0 {
                                fs::remove_dir_all(&s).unwrap();
                            } else if !d.starts_with(&s) {
                                fs::rename(&s, d.join(n)).unwrap();
                            }
                            dirs = vec![root.clone()];
                            dirs.extend(t.iter().filter(|x| x.1 .0).map(|x| PathBuf::from(x.0)).filter(|p| p.is_dir()));
                        }
                        _ => {}
                    }
                }
            }
        }
        let mut want = Tree::new();
        walk(&root, &mut want);
        let t = Instant::now();
        loop {
            let got = seen(e.index().as_ref().unwrap(), &root.to_string_lossy());
            if got == want {
                println!("round {round}: {} entries equal after {:?}", want.len(), t.elapsed());
                break;
            }
            if t.elapsed().as_secs() > 8 {
                got.iter().filter(|g| want.get(g.0) != Some(g.1)).take(5).for_each(|g| println!("  EXTRA {g:?}"));
                want.iter().filter(|g| got.get(g.0) != Some(g.1)).take(5).for_each(|g| println!("  MISSING {g:?}"));
                println!("round {round}: DIFFERENT {} / {}", got.len(), want.len());
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    fs::remove_dir_all(&root).unwrap();

    for text in &a[1..] {
        let g = e.index();
        let x = g.as_ref().unwrap();
        let r = search(x, &Query::parse(text, Opts::default(), &x.base.hist), Sort::Name, false, &|| false).unwrap();
        println!("[{text}] {} | {:.1} ms", r.total, r.micros as f32 / 1e3);
    }

    // Scan from scratch, then compare a fingerprint of each entry.
    let b = Mutex::new(Builder::new());
    for v in Client::connect().unwrap().list().unwrap() {
        let mut c = Client::connect().unwrap();
        let s = b.lock().unwrap().volume(&v).unwrap();
        c.send(OP_SCAN, v.letter, 0, 0).unwrap();
        let mut buf = vec![];
        while c.recv(&mut buf).unwrap() == F_RECS {
            let mut g = b.lock().unwrap();
            RecIter(&buf).for_each(|r| g.add(s, &r).unwrap());
        }
    }
    std::thread::sleep(Duration::from_secs(2));
    let p = Path::new(&a[0]).join("fresh.tmp");
    b.into_inner().unwrap().finish(&p, 9).unwrap();
    let fresh = Index::new(Base::open(&p).unwrap());
    let g = e.index();
    let live = g.as_ref().unwrap();
    let marks = |x: &Index| {
        let r = search(x, &Query::default(), Sort::Name, false, &|| false).unwrap();
        let mut v: Vec<(u64, u32)> = (0..r.total).map(|i| r.get(i).unwrap()).map(|id| (hash_name(&x.full_path(id), x.size(id)), id)).collect();
        v.sort_unstable();
        v
    };
    let (l, f) = (marks(live), marks(&fresh));
    let only = |a: &[(u64, u32)], b: &[(u64, u32)]| -> Vec<u32> { a.iter().filter(|x| b.binary_search_by_key(&x.0, |y| y.0).is_err()).map(|x| x.1).collect() };
    let (x, y) = (only(&l, &f), only(&f, &l));
    println!("live {} | fresh {} | only live {} | only fresh {} | overlay {}", l.len(), f.len(), x.len(), y.len(), live.overlay());
    x.iter().take(12).for_each(|i| println!("  live:  {} {}", live.size(*i), String::from_utf8_lossy(&live.full_path(*i))));
    y.iter().take(12).for_each(|i| println!("  fresh: {} {}", fresh.size(*i), String::from_utf8_lossy(&fresh.full_path(*i))));
    drop(fresh);
    let _ = fs::remove_file(&p);
}
