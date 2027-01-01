//! Runs queries on the index. Results are a bitmap with 1 bit per file, so even 14 million of them
//! take less than 2 MB.

use crate::fold::*;
use crate::index::*;
use crate::query::*;
use crate::simd::{self, Needle};
use crate::util::{filled, listed};
use std::cmp::Ordering as Ord_;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::*};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Sort {
    #[default]
    Name,
    Path,
    Size,
    Date,
}

/// Results in order. They only make sense with the index of the same `gen`.
pub struct Results {
    pub gen: u64,
    pub total: usize,
    pub desc: bool,
    /// Slots that were freed up to this number do not occur in here.
    pub free_seq: u64,
    pub micros: u32,
    bits: Vec<u64>,
    /// Number of results before each block of 8 words.
    rank: Vec<u32>,
    /// (number of base entries before it, overlay entry id)
    delta: Vec<(u32, u32)>,
    list: Option<Vec<u32>>,
}

impl Results {
    pub fn empty() -> Results {
        Results { gen: 0, total: 0, desc: false, free_seq: 0, micros: 0, bits: vec![], rank: vec![], delta: vec![], list: None }
    }

    fn select(&self, k: u32) -> u32 {
        let b = self.rank.partition_point(|r| *r <= k) - 1;
        let mut left = k - self.rank[b];
        let mut w = b * 8;
        loop {
            let c = self.bits[w].count_ones();
            if left < c {
                break;
            }
            left -= c;
            w += 1;
        }
        let mut x = self.bits[w];
        for _ in 0..left {
            x &= x - 1;
        }
        w as u32 * 64 + x.trailing_zeros()
    }

    fn before(&self, e: u32) -> u32 {
        let w = e as usize / 64;
        let b = w / 8;
        let Some(r) = self.rank.get(b) else { return (self.total - self.delta.len()) as u32 };
        let n: u32 = self.bits[b * 8..w].iter().map(|x| x.count_ones()).sum();
        let part = self.bits.get(w).map_or(0, |x| (x & ((1u64 << (e % 64)) - 1)).count_ones());
        r + n + part
    }

    /// Id of the entry in this row.
    pub fn get(&self, row: usize) -> Option<u32> {
        if row >= self.total {
            return None;
        }
        let r = if self.desc { self.total - 1 - row } else { row };
        if let Some(l) = &self.list {
            return l.get(r).copied();
        }
        // Overlay entry i is in row (base entries before it + i).
        let (mut a, mut b) = (0, self.delta.len());
        while a < b {
            let m = (a + b) / 2;
            if self.delta[m].0 as usize + m < r {
                a = m + 1
            } else {
                b = m
            }
        }
        match self.delta.get(a) {
            Some(d) if d.0 as usize + a == r => Some(d.1),
            _ => Some(self.select((r - a) as u32)),
        }
    }

    /// Row of an entry, to keep the selection when the list refreshes itself.
    pub fn row_of(&self, id: u32) -> Option<usize> {
        let r = if let Some(l) = &self.list {
            l.iter().position(|x| *x == id)?
        } else if id & DELTA != 0 {
            let i = self.delta.iter().position(|d| d.1 == id)?;
            self.delta[i].0 as usize + i
        } else {
            if self.bits.get(id as usize / 64)? >> (id % 64) & 1 == 0 {
                return None;
            }
            let k = self.before(id);
            k as usize + self.delta.partition_point(|d| d.0 <= k)
        };
        Some(if self.desc { self.total - 1 - r } else { r })
    }

    fn each(&self, mut f: impl FnMut(u32)) {
        let (mut d, mut seen) = (0, 0u32);
        for (i, w) in self.bits.iter().enumerate() {
            let mut w = *w;
            while w != 0 {
                while d < self.delta.len() && self.delta[d].0 <= seen {
                    f(self.delta[d].1);
                    d += 1;
                }
                f(i as u32 * 64 + w.trailing_zeros());
                seen += 1;
                w &= w - 1;
            }
        }
        self.delta[d..].iter().for_each(|x| f(x.1));
    }

    pub fn memory(&self) -> usize {
        self.bits.len() * 8 + self.rank.len() * 4 + self.delta.len() * 8 + self.list.as_ref().map_or(0, |l| l.len() * 4)
    }
}

pub fn threads() -> usize {
    use std::sync::OnceLock;
    static N: OnceLock<usize> = OnceLock::new();
    *N.get_or_init(|| std::thread::available_parallelism().map_or(1, |n| n.get()).div_ceil(3).clamp(1, 4))
}

/// Runs `f(i)` for every i < n on a few threads, or on fewer if Windows has none to give.
fn parallel(n: usize, f: impl Fn(usize) + Sync) {
    let t = threads().min(n);
    let next = AtomicUsize::new(0);
    let work = || loop {
        let i = next.fetch_add(1, Relaxed);
        if i >= n {
            return;
        }
        f(i);
    };
    if t <= 1 {
        return work();
    }
    std::thread::scope(|s| {
        for _ in 1..t {
            let _ = std::thread::Builder::new().spawn_scoped(s, work);
        }
        work();
    });
}

/// Names per chunk. A multiple of 64, so that no two chunks share a word of the bitmap.
const STEP: usize = 64 * 512;

/// Calls `hit(i)` for each name in [a, b) that contains `n`, at most once per name and pool.
fn scan_names(base: &Base, n: &Needle, a: usize, b: usize, mut hit: impl FnMut(usize)) {
    let lead = (n.bytes()[0] == 0) as usize;
    let run = |blob: &[u8], off: &[u32], a: usize, b: usize, hit: &mut dyn FnMut(usize)| {
        if a >= b {
            return;
        }
        let mut cur = a;
        simd::scan(blob, off[a] as usize - 1, off[b] as usize - 1, n, |q| {
            let q = (q + lead) as u32;
            if q >= off[cur + 1] {
                // Doubling steps, then bisection: fast for dense as well as for rare matches.
                let (mut lo, mut step) = (cur + 1, 1);
                while lo + step < b && off[lo + step] <= q {
                    lo += step;
                    step *= 2;
                }
                let hi = (lo + step).min(b);
                cur = lo + off[lo..hi].partition_point(|o| *o <= q) - 1;
            }
            hit(cur);
            off[cur + 1] as usize - 1
        });
    };
    if n.bytes().is_ascii() {
        run(base.blob(), base.offs(), a, b, &mut hit);
    }
    let (fb, fo, fi) = base.fold_pool();
    let (x, y) = (fi.partition_point(|i| (*i as usize) < a), fi.partition_point(|i| (*i as usize) < b));
    run(fb, fo, x, y, &mut |k| hit(fi[k] as usize));
}

#[inline]
fn set(v: &mut [u64], i: usize) {
    v[i / 64] |= 1 << (i % 64)
}
#[inline]
fn has(v: &[u64], i: usize) -> bool {
    v[i / 64] >> (i % 64) & 1 == 1
}

/// Bitmap of the names in [a, b) that match `t`.
fn term_bits(base: &Base, t: &Term, a: usize, b: usize) -> Vec<u64> {
    let mut v = vec![0u64; (b - a).div_ceil(64)];
    match t {
        Term::Sub(s) => {
            let check = s.needs_verify();
            scan_names(base, &s.n, a, b, |i| {
                if !check || s.verify(base.name(i)) {
                    set(&mut v, i - a)
                }
            });
        }
        Term::Wild(w) if w.lit.is_some() => {
            let mut tmp = Vec::new();
            scan_names(base, w.lit.as_ref().unwrap(), a, b, |i| {
                if w.lit_only || t.name_match(base.name(i), &mut tmp) {
                    set(&mut v, i - a)
                }
            });
        }
        _ => {
            let mut tmp = Vec::new();
            for i in a..b {
                if t.name_match(base.name(i), &mut tmp) {
                    set(&mut v, i - a)
                }
            }
        }
    }
    v
}

/// How every folder stands to one path condition.
struct PathEval {
    /// bit 0: the path of the folder contains the whole text; bit 1: all parts but the last match up to here.
    flags: Vec<u8>,
    /// Range of the names that start with the last part.
    last: (u32, u32),
}

fn starts(name: &[u8], pat: &[u8]) -> Ord_ {
    if name.is_ascii() {
        let n = name.len().min(pat.len());
        for i in 0..n {
            let c = name[i].to_ascii_lowercase().cmp(&pat[i]);
            if c.is_ne() {
                return c;
            }
        }
        return if name.len() < pat.len() { Ord_::Less } else { Ord_::Equal };
    }
    let f = fold(name);
    if f.starts_with(pat) { Ord_::Equal } else { f[..].cmp(pat) }
}

fn path_eval(x: &Index, p: &PathPat) -> PathEval {
    let base = &x.base;
    let n = x.dirs();
    let mut flags = vec![0u8; n];
    let k = p.comps.len();
    let bits = |needle: &Needle, v: Option<&Sub>| -> Vec<u64> {
        let out: Vec<AtomicU64> = (0..base.names().div_ceil(64)).map(|_| AtomicU64::new(0)).collect();
        parallel(base.names().div_ceil(STEP), |c| {
            let (a, b) = (c * STEP, ((c + 1) * STEP).min(base.names()));
            scan_names(base, needle, a, b, |i| {
                if v.is_none_or(|s| s.verify(base.name(i))) {
                    out[i / 64].fetch_or(1 << (i % 64), Relaxed);
                }
            });
        });
        out.into_iter().map(|a| a.into_inner()).collect()
    };
    let mut tmp = Vec::new();
    // Parents before children. The base is in that order; for changed folders, climb to an ancestor that is done.
    let walk = |eval: &mut dyn FnMut(u32, u32, u32)| {
        if x.dirs_pristine() {
            let (dp, dn) = base.dir_cols();
            for d in 0..n {
                eval(d as u32, dp[d], dn[d]);
            }
            return;
        }
        let mut done = vec![false; n];
        let mut chain = Vec::new();
        for d in 0..n as u32 {
            let mut at = d;
            while at != NONE && !done[at as usize] && chain.len() < 4096 {
                chain.push(at);
                at = x.dir(at).0;
            }
            while let Some(c) = chain.pop() {
                done[c as usize] = true;
                let (p, m) = x.dir(c);
                eval(c, p, m);
            }
        }
    };
    if let Some(one) = &p.one {
        let hit = bits(&one.n, Some(one));
        walk(&mut |d, parent, name| {
            let up = parent != NONE && flags[parent as usize] & 1 != 0;
            let mut here = || {
                if name & DELTA != 0 {
                    one.name_match(x.name_ref(name), &mut tmp)
                } else {
                    has(&hit, name as usize)
                }
            };
            flags[d as usize] = (up || here()) as u8;
        });
        return PathEval { flags, last: (0, 0) };
    }
    let first = &p.comps[0];
    // "c:" can only be a drive, no need to scan the names.
    let scan = !first.is_empty() && !first.contains(&b':');
    let suffix = if scan {
        let mut s = first.clone();
        s.push(0);
        Needle::new(&s, &base.hist).map(|n| bits(&n, None)).unwrap_or_default()
    } else {
        Vec::new()
    };
    let mids: Vec<(u32, u32)> = p.comps[1..k - 1]
        .iter()
        .map(|c| base.name_range(|n| cmp_fold(n, c)))
        .map(|(a, b)| (a as u32, b as u32))
        .collect();
    let last = base.name_range(|n| starts(n, &p.comps[k - 1]));
    let last = (last.0 as u32, last.1 as u32);
    let mut st = vec![0u32; n];
    walk(&mut |d, parent, name| {
        let (up, inside) = if parent == NONE { (0, 0) } else { (st[parent as usize], flags[parent as usize] & 1) };
        let text = (name & DELTA != 0 || parent == NONE).then(|| fold(x.name_ref(name)));
        let mut s = match &text {
            Some(t) => t.ends_with(first),
            None => first.is_empty() || (scan && has(&suffix, name as usize)),
        } as u32;
        for (j, r) in mids.iter().enumerate() {
            if up >> j & 1 == 1 {
                let eq = match &text {
                    Some(t) => *t == p.comps[j + 1],
                    None => r.0 <= name && name < r.1,
                };
                s |= (eq as u32) << (j + 1);
            }
        }
        let tail = up >> (k - 2) & 1 == 1
            && match &text {
                Some(t) => t.starts_with(&p.comps[k - 1]),
                None => last.0 <= name && name < last.1,
            };
        st[d as usize] = s;
        flags[d as usize] = inside | tail as u8 | ((s >> (k - 2) & 1) as u8) << 1;
    });
    PathEval { flags, last }
}

struct Run<'a> {
    x: &'a Index,
    q: &'a Query,
    /// In the order in which the `Term::Path`s occur in the query.
    paths: Vec<(*const PathPat, PathEval)>,
}
// The pointers only serve as keys to compare.
unsafe impl Sync for Run<'_> {}

/// The entry being looked at.
struct Item<'a> {
    parent: u32,
    size: u64,
    mtime: u32,
    dir: bool,
    name_id: u32,
    name: &'a [u8],
}

fn collect_paths<'a>(t: &'a Term, out: &mut Vec<&'a PathPat>) {
    match t {
        Term::Path(p) => out.push(p),
        Term::All(v) => v.iter().for_each(|t| collect_paths(t, out)),
        _ => {}
    }
}

impl Run<'_> {
    fn eval(&self, t: &Term, e: &Item, tmp: &mut Vec<u8>) -> bool {
        match t {
            Term::Size(a, b) => !e.dir && *a <= e.size && e.size <= *b,
            Term::Date(a, b) => *a <= e.mtime && e.mtime <= *b,
            Term::Dir(d) => e.dir == *d,
            Term::All(v) => v.iter().all(|t| self.eval(t, e, tmp)),
            Term::Path(p) => {
                let v = &self.paths.iter().find(|x| std::ptr::eq(x.0, p)).unwrap().1;
                let f = v.flags[e.parent as usize];
                if f & 1 != 0 {
                    return true;
                }
                if let Some(s) = &p.one {
                    return s.name_match(e.name, tmp);
                }
                f & 2 != 0
                    && if e.name_id == NONE {
                        starts(e.name, &p.comps[p.comps.len() - 1]).is_eq()
                    } else {
                        v.last.0 <= e.name_id && e.name_id < v.last.1
                    }
            }
            t => t.name_match(e.name, tmp),
        }
    }

    /// Handles the names [a, b) and writes the results to `out`, a bitmap of entries.
    fn chunk(&self, a: usize, b: usize, out: &[AtomicU64]) {
        let base = &self.x.base;
        let words = (b - a).div_ceil(64);
        let mut bits: Option<Vec<u64>> = None;
        let mut tmp = Vec::new();
        let (mut by_name, rest): (Vec<_>, Vec<_>) = self.q.groups.iter().partition(|g| g.iter().all(|a| a.term.by_name()));
        // The strongest condition (the longest text) goes first.
        by_name.sort_by_key(|g| match &g[..] {
            [Alt { neg: false, term: Term::Sub(s) }] => 1000 - s.n.bytes().len().min(900),
            [Alt { neg: false, term: Term::Wild(w) }] => 1000 - w.lit.as_ref().map_or(0, |l| l.bytes().len().min(900)),
            [Alt { neg: false, .. }] => 1001,
            _ => 1002,
        });
        for g in by_name {
            if let Some(v) = &mut bits {
                let n: u32 = v.iter().map(|w| w.count_ones()).sum();
                if n == 0 {
                    return;
                }
                if (n as usize) < (b - a) / 16 {
                    // Few candidates left: asking each one is cheaper than another scan.
                    for (i, w) in v.iter_mut().enumerate() {
                        let mut left = *w;
                        while left != 0 {
                            let k = left.trailing_zeros();
                            left &= left - 1;
                            let name = base.name(a + i * 64 + k as usize);
                            if !g.iter().any(|x| x.term.name_match(name, &mut tmp) != x.neg) {
                                *w &= !(1 << k);
                            }
                        }
                    }
                    continue;
                }
            }
            let mut or = vec![0u64; words];
            for x in g {
                let t = term_bits(base, &x.term, a, b);
                let flip = if x.neg { !0 } else { 0 };
                or.iter_mut().zip(&t).for_each(|(o, t)| *o |= t ^ flip);
            }
            match &mut bits {
                Some(v) => v.iter_mut().zip(&or).for_each(|(v, o)| *v &= o),
                None => bits = Some(or),
            }
        }
        // Negation may have set bits past the end of the chunk.
        let mut bits = bits.unwrap_or_else(|| vec![!0; words]);
        if (b - a) % 64 != 0 {
            *bits.last_mut().unwrap() &= (1 << ((b - a) % 64)) - 1;
        }

        let st = base.starts();
        let (mut word, mut acc) = (usize::MAX, 0u64);
        let mut put = |e: usize| {
            if e / 64 != word {
                if acc != 0 {
                    out[word].fetch_or(acc, Relaxed);
                }
                (word, acc) = (e / 64, 0);
            }
            acc |= 1 << (e % 64);
        };
        let tomb = self.x.tomb();
        let (par, siz, mti) = (base.parents(), base.sizes_enc(), base.mtimes());
        for (i, w) in bits.iter().enumerate() {
            let mut w = *w;
            while w != 0 {
                let n = a + i * 64 + w.trailing_zeros() as usize;
                w &= w - 1;
                for e in st[n] as usize..st[n + 1] as usize {
                    if !rest.is_empty() {
                        if has(tomb, e) {
                            continue;
                        }
                        let dir = base.is_dir(e);
                        let it = Item {
                            parent: par[e],
                            size: if dir { 0 } else { base.dec_size(siz[e]) },
                            mtime: mti[e],
                            dir,
                            name_id: n as u32,
                            name: if rest.iter().any(|g| g.iter().any(|a| needs_name(&a.term))) { base.name(n) } else { &[] },
                        };
                        if !rest.iter().all(|g| g.iter().any(|a| self.eval(&a.term, &it, &mut tmp) != a.neg)) {
                            continue;
                        }
                    }
                    put(e);
                }
            }
        }
        if acc != 0 {
            out[word].fetch_or(acc, Relaxed);
        }
    }
}

fn needs_name(t: &Term) -> bool {
    match t {
        Term::Path(p) => p.one.is_some(),
        Term::All(v) => v.iter().any(needs_name),
        t => t.by_name(),
    }
}

/// `stop()` turns true when there is a newer query; the result is None then.
pub fn search(x: &Index, q: &Query, sort: Sort, desc: bool, stop: &(dyn Fn() -> bool + Sync)) -> Option<Results> {
    let t0 = std::time::Instant::now();
    let base = &x.base;
    let n = base.len();
    let mut bits: Vec<u64>;
    let mut delta: Vec<(u32, u32)>;
    if q.is_empty() {
        bits = vec![!0; n.div_ceil(64)];
        if n % 64 != 0 {
            *bits.last_mut().unwrap() = (1 << (n % 64)) - 1;
        }
        delta = x.delta_ids().filter(|i| !x.excluded(*i)).map(|i| (x.delta_at(i), i)).collect();
    } else {
        let mut pats = Vec::new();
        q.groups.iter().flatten().for_each(|a| collect_paths(&a.term, &mut pats));
        let run = Run { x, q, paths: pats.into_iter().map(|p| (p as *const _, path_eval(x, p))).collect() };
        if stop() {
            return None;
        }
        let out: Vec<AtomicU64> = (0..n.div_ceil(64)).map(|_| AtomicU64::new(0)).collect();
        let m = base.names();
        parallel(m.div_ceil(STEP), |c| {
            if !stop() {
                run.chunk(c * STEP, ((c + 1) * STEP).min(m), &out)
            }
        });
        if stop() {
            return None;
        }
        bits = out.into_iter().map(|a| a.into_inner()).collect();
        let mut tmp = Vec::new();
        delta = x
            .delta_ids()
            .filter(|i| {
                if x.excluded(*i) {
                    return false;
                }
                let it = Item {
                    parent: x.parent(*i),
                    size: x.size(*i),
                    mtime: x.mtime(*i),
                    dir: x.is_dir(*i),
                    name_id: NONE,
                    name: x.name(*i),
                };
                q.groups.iter().all(|g| g.iter().any(|a| run.eval(&a.term, &it, &mut tmp) != a.neg))
            })
            .map(|i| (x.delta_at(i), i))
            .collect();
    }
    bits.iter_mut().zip(x.tomb()).for_each(|(b, t)| *b &= !t);
    bits.iter_mut().zip(x.hidden()).for_each(|(b, h)| *b &= !h);
    let mut rank = Vec::with_capacity(bits.len() / 8 + 1);
    let mut sum = 0u32;
    for c in bits.chunks(8) {
        rank.push(sum);
        sum += c.iter().map(|w| w.count_ones()).sum::<u32>();
    }
    delta.sort_unstable_by(|a, b| a.0.cmp(&b.0).then_with(|| cmp_names(x.name(a.1), x.name(b.1))).then(a.1.cmp(&b.1)));
    let mut r = Results {
        gen: base.gen,
        total: sum as usize + delta.len(),
        desc,
        free_seq: x.free_seq,
        micros: 0,
        bits,
        rank,
        delta: Vec::new(),
        list: None,
    };
    let at: Vec<(u32, u32)> = delta.iter().map(|d| (if d.0 as usize >= n { sum } else { r.before(d.0) }, d.1)).collect();
    r.delta = at;
    if sort != Sort::Name {
        if let Some(l) = sorted(x, &r, sort, stop) {
            r.list = Some(l);
            (r.bits, r.rank, r.delta) = (Vec::new(), Vec::new(), Vec::new());
        } else if stop() {
            return None;
        } // else there is too little memory: stay with name order
    }
    r.micros = t0.elapsed().as_micros() as u32;
    Some(r)
}

fn sorted(x: &Index, r: &Results, sort: Sort, stop: &(dyn Fn() -> bool + Sync)) -> Option<Vec<u32>> {
    let base = &x.base;
    if sort == Sort::Path {
        // Counting sort by the rank of the parent folder; within a folder the name order stays.
        let ranks = x.dir_ranks();
        let key = |id: u32| {
            let p = if id & DELTA == 0 { base.parents()[id as usize] } else { x.parent(id) };
            ranks.as_ref().map_or(p, |r| r[p as usize]) as usize
        };
        return bucket(r, x.dirs(), key);
    }
    let key = |id: u32| -> u32 {
        if sort == Sort::Date {
            if id & DELTA == 0 { base.mtimes()[id as usize] } else { x.mtime(id) }
        } else if id & DELTA == 0 {
            if base.is_dir(id as usize) { 0 } else { base.sizes_enc()[id as usize] }
        } else {
            base.enc_size(x.size(id))
        }
    };
    // Buckets that keep the order (like floating point: small numbers exactly, big ones by their top 11 bits),
    // then a sort within each bucket.
    let slot = |k: u32| -> usize {
        let e = 32 - k.leading_zeros();
        if e <= 12 { k as usize } else { ((e - 11) as usize) << 11 | (k >> (e - 12) & 2047) as usize }
    };
    // Dates crowd into the last few years, which suits linear buckets better.
    let slots = if sort == Sort::Date { 1 << 16 } else { 22 << 11 };
    let slot = |k: u32| if sort == Sort::Date { (k >> 15) as usize } else { slot(k) };
    let mut v = bucket(r, slots, |id| slot(key(id)))?;
    if stop() {
        return None;
    }
    // Runs of the same bucket lie together: collect them and sort them in parallel.
    let mut runs: Vec<&mut [u32]> = Vec::new();
    let mut rest = &mut v[..];
    while !rest.is_empty() {
        let s = slot(key(rest[0]));
        let (mut lo, mut hi) = (1, 1);
        while hi < rest.len() && slot(key(rest[hi])) == s {
            lo = hi + 1;
            hi = (hi * 2).min(rest.len());
            if hi == rest.len() {
                break;
            }
        }
        let n = lo + rest[lo..hi].partition_point(|i| slot(key(*i)) == s);
        let (a, b) = rest.split_at_mut(n);
        if n > 1 {
            runs.push(a);
        }
        rest = b;
    }
    runs.sort_unstable_by_key(|r| std::cmp::Reverse(r.len()));
    let cells: Vec<std::sync::Mutex<&mut [u32]>> = runs.into_iter().map(std::sync::Mutex::new).collect();
    parallel(cells.len(), |i| {
        let mut g = cells[i].lock().unwrap();
        let first = key(g[0]);
        if g.iter().all(|id| key(*id) == first) {
            return;
        }
        let t = listed(g.iter().enumerate().map(|(i, id)| (key(*id) as u64) << 32 | i as u64));
        let ids = t.and_then(|mut t| {
            t.sort_unstable();
            listed(t.iter().map(|k| g[*k as u32 as usize]))
        });
        match ids {
            Ok(ids) => g.copy_from_slice(&ids),
            Err(_) => g.sort_unstable_by_key(|id| key(*id)), // needs no memory, but mixes up equal ones
        }
    });
    drop(cells);
    if sort == Sort::Size {
        // Very big sizes of new entries may share a code, so compare the real ones.
        let a = v.partition_point(|id| key(*id) < base.enc_size(0xF000_0000));
        v[a..].sort_by_key(|id| x.size(*id));
    }
    Some(v)
}

/// None if there is not enough memory.
fn bucket(r: &Results, n: usize, key: impl Fn(u32) -> usize) -> Option<Vec<u32>> {
    let mut at = vec![0u32; n + 1];
    r.each(|id| at[key(id) + 1] += 1);
    for i in 1..at.len() {
        at[i] += at[i - 1];
    }
    let mut out = filled(0u32, r.total).ok()?;
    r.each(|id| {
        let p = &mut at[key(id)];
        out[*p as usize] = id;
        *p += 1;
    });
    Some(out)
}
