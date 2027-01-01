//! Simulates two drives with random changes, applies them in batches like those of `ntfs::Watcher`, and compares
//! the index with the model: file tree, every sort order, saving and loading the overlay, merging.
use std::collections::{BTreeMap, HashMap};
use filewisp::{fold::cmp_names, index::*, proto::*, query::*, search::*};

struct Rng(u64);
impl Rng {
    fn n(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
}

#[derive(Clone)]
struct Node {
    seq: u16,
    dir: bool,
    size: u64,
    mtime: u32,
    links: Vec<(u32, String)>,
}
#[derive(Default)]
struct Disk {
    n: BTreeMap<u32, Node>,
    seqs: HashMap<u32, u16>,
    free: Vec<u32>,
    next: u32,
    ev: Vec<(u32, u16, u32, u16, String)>,
}
const NAMES: [&str; 19] = ["a", "A", "b.txt", "B.TXT", "Tài liệu", "tai lieu", "Ta\u{300}i lie\u{323}\u{302}u", "src", "main.rs", "ảnh.PNG", "z", "日本.jpg", "x y", "node_modules", "한국어.txt", "한국.txt", "Straße", "ガイド", "ΟΔΌΣ"];

impl Disk {
    fn new() -> Disk {
        let mut d = Disk { next: 20, ..Default::default() };
        d.n.insert(5, Node { seq: 5, dir: true, size: 0, mtime: 0, links: vec![] });
        d
    }
    fn dirs(&self) -> Vec<u32> {
        self.n.iter().filter(|(_, n)| n.dir).map(|(r, _)| *r).collect()
    }
    fn taken(&self, p: u32, s: &str) -> bool {
        self.n.values().any(|n| n.links.iter().any(|l| l.0 == p && l.1 == s))
    }
    fn note(&mut self, r: u32, l: &(u32, String)) {
        self.ev.push((r, self.n[&r].seq, l.0, self.n[&l.0].seq, l.1.clone()));
    }
    fn under(&self, mut d: u32, top: u32) -> bool {
        while d != 5 {
            if d == top {
                return true;
            }
            d = self.n[&d].links[0].0;
        }
        false
    }
    fn step(&mut self, g: &mut Rng) {
        let dirs = self.dirs();
        let p = dirs[g.n(dirs.len())];
        let name = if g.n(3) == 0 { format!("f{}", g.n(300)) } else { NAMES[g.n(NAMES.len())].to_string() };
        let all: Vec<u32> = self.n.keys().copied().filter(|r| *r != 5).collect();
        match g.n(10) {
            0..=4 if !self.taken(p, &name) => {
                let r = if g.n(2) == 0 { self.free.pop() } else { None }.unwrap_or_else(|| {
                    self.next += 1;
                    self.next
                });
                let s = self.seqs.entry(r).or_insert(0);
                *s += 1;
                let big = if g.n(20) == 0 { 5_000_000_000 + g.n(1000) as u64 } else { g.n(5000) as u64 };
                let dir = g.n(3) == 0;
                let l = (p, name);
                self.n.insert(r, Node { seq: *s, dir, size: if dir { 0 } else { big }, mtime: g.n(1 << 30) as u32, links: vec![l.clone()] });
                self.note(r, &l);
            }
            5 | 6 if !all.is_empty() && !self.taken(p, &name) => {
                let r = all[g.n(all.len())];
                if self.n[&r].dir && self.under(p, r) {
                    return;
                }
                let k = g.n(self.n[&r].links.len());
                let old = self.n[&r].links[k].clone();
                self.note(r, &old);
                let l = (p, name);
                self.n.get_mut(&r).unwrap().links[k] = l.clone();
                self.note(r, &l);
            }
            7 if !all.is_empty() => {
                let r = all[g.n(all.len())];
                self.delete(r);
            }
            8 if !all.is_empty() => {
                let r = all[g.n(all.len())];
                let l = self.n[&r].links[0].clone();
                let n = self.n.get_mut(&r).unwrap();
                n.mtime = g.n(1 << 30) as u32;
                if !n.dir {
                    n.size = g.n(100) as u64;
                }
                self.note(r, &l);
            }
            9 if !all.is_empty() && !self.taken(p, &name) => {
                let r = all[g.n(all.len())];
                if !self.n[&r].dir {
                    let l = (p, name);
                    self.n.get_mut(&r).unwrap().links.push(l.clone());
                    self.note(r, &l);
                }
            }
            _ => {}
        }
    }
    fn delete(&mut self, r: u32) {
        let kids: Vec<u32> = self.n.iter().filter(|(_, n)| n.links.iter().any(|l| l.0 == r)).map(|(k, _)| *k).collect();
        for k in kids {
            // A file with several names only loses those in this folder.
            let gone: Vec<_> = self.n[&k].links.iter().filter(|l| l.0 == r).cloned().collect();
            if self.n[&k].links.len() > gone.len() {
                for l in &gone {
                    self.note(k, l);
                }
                self.n.get_mut(&k).unwrap().links.retain(|l| l.0 != r);
            } else {
                self.delete(k);
            }
        }
        for l in self.n[&r].links.clone() {
            self.note(r, &l);
        }
        self.n.remove(&r);
        self.free.push(r);
    }
    fn rec(&self, r: u32, l: &(u32, String), out: &mut Vec<u8>) {
        let n = &self.n[&r];
        Rec { flags: n.dir as u8, rec: r, seq: n.seq, prec: l.0, pseq: self.n[&l.0].seq, size: n.size, mtime: n.mtime, name: &[] }
            .encode_with(out, |o| o.extend_from_slice(l.1.as_bytes()));
    }
    /// Packs the first `k` events into a batch, with the state of this moment.
    fn batch(&mut self, k: usize) -> Vec<u8> {
        let mut order: Vec<(u32, u16, Vec<(u32, u16, String)>)> = vec![];
        for e in self.ev.drain(..k) {
            let i = order.iter().position(|o| (o.0, o.1) == (e.0, e.1)).unwrap_or_else(|| {
                order.push((e.0, e.1, vec![]));
                order.len() - 1
            });
            order[i].2.push((e.2, e.3, e.4));
        }
        let (mut out, mut add) = (vec![], vec![]);
        for (r, seq, seen) in order {
            let now = self.n.get(&r).filter(|n| n.seq == seq);
            for (p, ps, name) in seen {
                if !now.is_some_and(|n| n.links.iter().any(|l| l.0 == p && l.1 == name && self.n[&p].seq == ps)) {
                    let f = R_GONE | now.map_or(0, |n| n.dir as u8);
                    Rec { flags: f, rec: r, seq, prec: p, pseq: ps, size: 0, mtime: 0, name: &[] }
                        .encode_with(&mut out, |o| o.extend_from_slice(name.as_bytes()));
                }
            }
            if let Some(n) = now {
                n.links.iter().for_each(|l| self.rec(r, l, &mut add));
            }
        }
        out.extend(add);
        out
    }
    fn path(&self, l: &(u32, String), letter: char) -> String {
        let mut s = l.1.clone();
        let mut p = l.0;
        while p != 5 {
            s = format!("{}\\{s}", self.n[&p].links[0].1);
            p = self.n[&p].links[0].0;
        }
        format!("{letter}:\\{s}")
    }
}

type Row = (String, u64, u32, bool);
fn truth(d: &[Disk; 2]) -> Vec<Row> {
    let mut v: Vec<Row> = d
        .iter()
        .zip(['C', 'D'])
        .flat_map(|(d, c)| d.n.iter().flat_map(move |(_, n)| n.links.iter().map(move |l| (d.path(l, c), n.size, n.mtime, n.dir))))
        .collect();
    v.sort();
    v
}
fn rows(x: &Index, q: &str, s: Sort, desc: bool) -> Vec<(u32, Row)> {
    let r = search(x, &Query::parse(q, Opts::default(), &x.base.hist), s, desc, &|| false).unwrap();
    (0..r.total)
        .map(|i| {
            let id = r.get(i).unwrap();
            assert_eq!(r.row_of(id), Some(i), "{q} {s:?}");
            (id, (String::from_utf8(x.full_path(id)).unwrap(), x.size(id), x.mtime(id), x.is_dir(id)))
        })
        .collect()
}
fn same(x: &Index, d: &[Disk; 2], when: &str) {
    let mut got: Vec<Row> = rows(x, "", Sort::Name, false).into_iter().map(|r| r.1).collect();
    got.sort();
    let want = truth(d);
    if got != want {
        for g in got.iter().filter(|g| !want.contains(g)).take(5) {
            println!("EXTRA {g:?} x{}", got.iter().filter(|y| *y == g).count());
        }
        for w in want.iter().filter(|w| !got.contains(w)).take(5) {
            println!("MISSING {w:?}");
        }
        for w in got.windows(2).filter(|w| w[0] == w[1]) {
            println!("DUP {:?}", w[0]);
        }
        panic!("different: {when}");
    }
    assert_eq!(x.live(), want.len(), "{when}");
}
fn orders(x: &Index) {
    for q in ["", "a", "tai", "\\src\\", "path:tai", "ext:rs;png !main", "size:>1gb", "c:\\t", "u\\", "file: f1|b.txt", "日本", "path:src|size:<50"] {
        let mut tmp = vec![];
        let p = Query::parse(q, Opts::default(), &x.base.hist);
        let by_name = rows(x, q, Sort::Name, false);
        let all = rows(x, "", Sort::Name, false);
        let want: Vec<u32> = all.iter().filter(|r| p.matches(x, r.0, &mut tmp)).map(|r| r.0).collect();
        assert_eq!(by_name.iter().map(|r| r.0).collect::<Vec<_>>(), want, "{q}");
        assert!(by_name.windows(2).all(|w| cmp_names(x.name(w[0].0), x.name(w[1].0)).is_le()), "name order {q}");
        let mut down = rows(x, q, Sort::Name, true);
        down.reverse();
        assert_eq!(down, by_name);
        for s in [Sort::Path, Sort::Size, Sort::Date] {
            let v = rows(x, q, s, false);
            assert_eq!(v.len(), by_name.len());
            for w in v.windows(2) {
                let (a, b) = (w[0].0, w[1].0);
                let ok = match s {
                    Sort::Size => x.size(a) <= x.size(b),
                    Sort::Date => x.mtime(a) <= x.mtime(b),
                    _ => {
                        let parts = |id: u32| {
                            let (mut v, mut d) = (vec![], x.parent(id));
                            while d != NONE {
                                v.push(x.dir_name(d).to_vec());
                                d = x.dir(d).0;
                            }
                            v.reverse();
                            v
                        };
                        let (pa, pb) = (parts(a), parts(b));
                        let c = pa.iter().zip(&pb).map(|(a, b)| cmp_names(a, b)).find(|c| c.is_ne()).unwrap_or(pa.len().cmp(&pb.len()));
                        c.is_lt() || c.is_eq() && cmp_names(x.name(a), x.name(b)).is_le()
                    }
                };
                assert!(ok, "{q} {s:?}: {:?} {:?}", w[0].1, w[1].1);
            }
        }
    }
}

fn run(seed: u64, tag: &str) {
    let dir = std::env::temp_dir().join(format!("filewisp-test-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut g = Rng(seed);
    let mut d = [Disk::new(), Disk::new()];
    for i in 0..600 {
        d[i % 2].step(&mut g);
    }
    let mut b = Builder::new();
    for (i, c) in [b'C', b'D'].into_iter().enumerate() {
        let v = b.volume(&VolInfo { letter: c, serial: c as u64, ..Default::default() }).unwrap();
        let mut buf = vec![];
        for (r, n) in d[i].n.iter().filter(|(r, _)| **r != 5) {
            n.links.iter().for_each(|l| d[i].rec(*r, l, &mut buf));
        }
        d[i].ev.clear();
        RecIter(&buf).for_each(|r| b.add(v, &r).unwrap());
        b.set_usn(v, 1, 100);
    }
    let mut gen = 1;
    b.finish(&dir.join("1.idx"), 1).unwrap();
    let mut x = Index::new(Base::open(&dir.join("1.idx")).unwrap());
    same(&x, &d, "just built");
    orders(&x);
    for round in 0..24 {
        for _ in 0..g.n(120) {
            let v = g.n(2);
            d[v].step(&mut g);
            if g.n(6) == 0 {
                let k = g.n(d[v].ev.len() + 1); // leave a few events for the next batch
                let ops = d[v].batch(k);
                let seq = x.free_seq;
                x.apply(v, RecIter(&ops), 200 + round, if g.n(2) == 0 { seq } else { 0 });
            }
        }
        for v in 0..2 {
            let k = d[v].ev.len();
            let ops = d[v].batch(k);
            x.apply(v, RecIter(&ops), 300 + round, u64::MAX);
            x.apply(v, RecIter(&ops), 300 + round, u64::MAX); // again: must change nothing
        }
        same(&x, &d, &format!("round {round} seed {seed}"));
        orders(&x);
        // Exclude a few random folders, even while they are being moved.
        let all: Vec<String> = truth(&d).into_iter().filter(|r| r.3).map(|r| r.0).collect();
        if !all.is_empty() {
            let ex: Vec<String> = (0..2).map(|_| all[g.n(all.len())].to_uppercase()).collect();
            x.set_exclude(&ex);
            let v = g.n(2);
            for _ in 0..15 {
                d[v].step(&mut g);
            }
            let k = d[v].ev.len();
            let ops = d[v].batch(k);
            x.apply(v, RecIter(&ops), 300 + round, u64::MAX);
            x.refresh_exclude();
            let cut: Vec<String> = ex.iter().map(|e| e.to_lowercase()).collect();
            let want: Vec<Row> = truth(&d)
                .into_iter()
                .filter(|r| {
                    let f = r.0.to_lowercase();
                    // Only folders can be excluded: a file with that path still shows.
                    !cut.iter().any(|c| (f == *c && r.3) || f.strip_prefix(&c[..]).is_some_and(|t| t.starts_with('\\')))
                })
                .collect();
            let mut got: Vec<Row> = rows(&x, "", Sort::Name, false).into_iter().map(|r| r.1).collect();
            got.sort();
            let extra: Vec<&Row> = got.iter().filter(|r| !want.contains(r)).take(4).collect();
            let missing: Vec<&Row> = want.iter().filter(|r| !got.contains(r)).take(4).collect();
            assert!(got == want, "excluding {ex:?} round {round}: EXTRA {extra:?} MISSING {missing:?}");
            x.set_exclude(&[]);
            same(&x, &d, "nothing excluded");
        }
        if g.n(3) == 0 {
            let o = dir.join("o.ovl");
            x.save_overlay(&o).unwrap();
            let before = rows(&x, "", Sort::Path, false);
            x = Index::new(Base::open(&dir.join(format!("{gen}.idx"))).unwrap());
            x.load_overlay(&o).unwrap();
            assert_eq!(rows(&x, "", Sort::Path, false), before, "overlay loaded again");
            assert_eq!(x.vols[0].usn, 300 + round);
        }
        if g.n(4) == 0 {
            gen += 1;
            let to = dir.join(format!("{gen}.idx"));
            if g.n(3) == 0 {
                let mut b = Builder::new();
                b.add_index(&x, |_| true).unwrap();
                b.finish(&to, gen).unwrap();
            } else {
                merge(&x, &to, gen).unwrap();
            }
            x = Index::new(Base::open(&dir.join(format!("{gen}.idx"))).unwrap());
            same(&x, &d, "after merging");
            orders(&x);
        }
    }
    drop(x);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn random_1() {
    (1..13).for_each(|s| run(s * 7919, "a"));
}
#[test]
fn random_2() {
    (100..112).for_each(|s| run(s * 104729, "b"));
}
#[test]
fn random_3() {
    (1000..1012).for_each(|s| run(s * 1299709, "c"));
}

/// An excluded folder that is deleted and made again, moved away and back, or whose parent is renamed, must
/// always be hidden correctly.
#[test]
fn exclude_follows_the_path() {
    let dir = std::env::temp_dir().join(format!("filewisp-test-ex-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // (record, sequence, parent, sequence of the parent, name, is a folder)
    let rec = |gone: bool, r: (u32, u16, u32, u16, &'static str, bool)| Rec {
        flags: if r.5 { R_DIR } else { 0 } | if gone { R_GONE } else { 0 },
        rec: r.0,
        seq: r.1,
        prec: r.2,
        pseq: r.3,
        size: 1,
        mtime: 1,
        name: r.4.as_bytes(),
    };
    let (a, x, f) = ((20, 1, 5, 5, "Dự Án", true), (21, 1, 20, 1, "node_modules", true), (22, 1, 21, 1, "f.js", false));
    let keep = (23, 1, 20, 1, "main.rs", false);
    let mut b = Builder::new();
    let v = b.volume(&VolInfo { letter: b'C', serial: 1, ..Default::default() }).unwrap();
    [a, x, f, keep].into_iter().for_each(|r| b.add(v, &rec(false, r)).unwrap());
    b.finish(&dir.join("1.idx"), 1).unwrap();
    let mut i = Index::new(Base::open(&dir.join("1.idx")).unwrap());
    let seen = |i: &Index| -> Vec<String> {
        let mut v: Vec<String> = rows(i, "", Sort::Name, false).into_iter().map(|r| r.1 .0).collect();
        v.sort();
        v
    };
    let go = |i: &mut Index, ops: Vec<Rec>| {
        i.apply(0, ops.into_iter(), 1, u64::MAX);
        i.refresh_exclude();
        seen(i)
    };
    assert_eq!(seen(&i).len(), 4);
    i.set_exclude(&["c:/dự án/NODE_MODULES/".into()]);
    assert_eq!(seen(&i), ["C:\\Dự Án", "C:\\Dự Án\\main.rs"]);
    // Deleted and made again.
    go(&mut i, vec![rec(true, f), rec(true, x)]);
    let (x2, f2) = ((31, 7, 20, 1, "node_modules", true), (32, 7, 31, 7, "moi.js", false));
    assert_eq!(go(&mut i, vec![rec(false, x2), rec(false, f2)]), ["C:\\Dự Án", "C:\\Dự Án\\main.rs"]);
    // Shown when moved out, hidden when moved back.
    let out = (31, 7, 5, 5, "khac", true);
    assert_eq!(go(&mut i, vec![rec(true, x2), rec(false, out)]), ["C:\\Dự Án", "C:\\Dự Án\\main.rs", "C:\\khac", "C:\\khac\\moi.js"]);
    assert_eq!(go(&mut i, vec![rec(true, out), rec(false, x2)]), ["C:\\Dự Án", "C:\\Dự Án\\main.rs"]);
    // With the parent renamed, the path no longer matches.
    let a2 = (20, 1, 5, 5, "Cũ", true);
    assert_eq!(go(&mut i, vec![rec(true, a), rec(false, a2)]).len(), 4);
    assert_eq!(go(&mut i, vec![rec(true, a2), rec(false, a)]).len(), 2);
    i.set_exclude(&["C:".into()]);
    assert!(seen(&i).is_empty());
    i.set_exclude(&[]);
    assert_eq!(seen(&i).len(), 4);
    drop(i);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A file can be reported before its folder. If the program ends in between, the file must not be lost: what was
/// saved has to point to a journal position before it.
#[test]
fn waiting_files_survive_saving() {
    let dir = std::env::temp_dir().join(format!("filewisp-test-wait-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let at = |n: u32| dir.join(format!("{n}.idx"));
    let rec = |rec, prec, pseq, flags, name: &'static str| Rec { flags, rec, seq: 1, prec, pseq, size: 1, mtime: 1, name: name.as_bytes() };
    let mut b = Builder::new();
    let v = b.volume(&VolInfo { letter: b'C', ..Default::default() }).unwrap();
    b.set_usn(v, 1, 100);
    b.finish(&at(1), 1).unwrap();
    let mut x = Index::new(Base::open(&at(1)).unwrap());
    x.apply(0, [rec(30, 5, 5, 0, "first")].into_iter(), 200, 0);
    x.apply(0, [rec(31, 40, 1, 0, "child")].into_iter(), 300, 0);
    x.apply(0, [rec(32, 5, 5, 0, "last")].into_iter(), 400, 0);
    assert_eq!((x.vols[0].usn, x.live()), (400, 2));

    x.save_overlay(&dir.join("o.ovl")).unwrap();
    let mut loaded = Index::new(Base::open(&at(1)).unwrap());
    loaded.load_overlay(&dir.join("o.ovl")).unwrap();
    merge(&x, &at(2), 2).unwrap();
    let mut b = Builder::new();
    b.add_index(&x, |_| true).unwrap();
    b.finish(&at(3), 3).unwrap();
    for mut y in [loaded, Index::new(Base::open(&at(2)).unwrap()), Index::new(Base::open(&at(3)).unwrap())] {
        assert_eq!((y.vols[0].usn, y.live()), (200, 2));
        y.apply(0, [rec(31, 40, 1, 0, "child"), rec(32, 5, 5, 0, "last"), rec(40, 5, 5, R_DIR, "folder")].into_iter(), 500, 0);
        assert_eq!((y.vols[0].usn, y.live()), (500, 4));
    }
    x.apply(0, [rec(40, 5, 5, R_DIR, "folder")].into_iter(), 500, 0);
    x.save_overlay(&dir.join("o.ovl")).unwrap();
    let mut y = Index::new(Base::open(&at(1)).unwrap());
    y.load_overlay(&dir.join("o.ovl")).unwrap();
    assert_eq!((y.vols[0].usn, y.live()), (500, 4));
    drop((x, y));
    std::fs::remove_dir_all(&dir).unwrap();
}
