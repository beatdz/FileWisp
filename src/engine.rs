//! Coordination: loads and builds the index, follows the drives, runs searches on a background thread.

use crate::index::*;
use crate::lang::{t, tf, K};
use crate::proto::*;
use crate::query::{Opts, Query};
use crate::search::{search, Results, Sort};
use crate::svc::{self, Client};
use crate::util::{calm, uncalm};
use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, RwLock, RwLockReadGuard, RwLockWriteGuard, TryLockError};
use std::time::{Duration, Instant, SystemTime};
use windows::Win32::Foundation::ERROR_FILE_CORRUPT;

#[derive(Clone, Debug, PartialEq)]
pub enum Phase {
    Starting,
    /// No service, or none that this user may use: the interface has to ask.
    NeedAdmin,
    Scanning,
    Building,
    Ready,
    Error(String),
}

#[derive(Clone, Default, PartialEq)]
pub struct Ask {
    pub text: String,
    /// Condition of the chosen filter button, put in front.
    pub filter: String,
    pub opts: Opts,
    pub sort: Sort,
    pub desc: bool,
}

#[derive(Default)]
struct Req {
    ask: Ask,
    seq: u64,
    dirty: bool,
}

/// Tells the interface. Called on background threads, so it may only post messages.
pub trait Notify: Send + Sync {
    fn results(&self, live: bool);
    fn phase(&self);
}

pub struct Engine {
    index: RwLock<Option<Index>>,
    /// Held by whoever changes or replaces the index. Merging holds it for long without blocking searches.
    gate: Mutex<()>,
    /// Only one start or rebuild at a time.
    boot: Mutex<()>,
    req: Mutex<Req>,
    wake: Condvar,
    seq: AtomicU64,
    /// The question that `out` answers.
    answered: AtomicU64,
    out: Mutex<Arc<Results>>,
    query: RwLock<Arc<Query>>,
    phase: Mutex<Phase>,
    visible: AtomicBool,
    vis: (Mutex<()>, Condvar),
    /// Free slots up to this number are not used by the results on screen.
    reuse: AtomicU64,
    /// Goes up when new watchers take over; those of an older epoch must not touch the index any more.
    epoch: AtomicU64,
    pub scanned: AtomicU64,
    pub scan_total: AtomicU64,
    /// Changes since the overlay was last saved.
    unsaved: AtomicU64,
    /// After a failed merge (usually a full disk), the overlay size at which to try again.
    defer: AtomicUsize,
    /// Something long needs the entry ids to stay the same (saving a list): no merging, no reuse of free slots.
    pins: AtomicUsize,
    /// Drives that could not be read this time, with the reason.
    bad: Mutex<Vec<(u8, String)>>,
    /// Drives without a change journal that were scanned since the start: (letter, serial).
    still: Mutex<Vec<(u8, u64)>>,
    /// Watchers of the current epoch that are at work.
    alive: AtomicUsize,
    /// When each drive last had to be scanned again because its journal ran over, and how many times in a row.
    again: Mutex<HashMap<u8, (Instant, u32)>>,
    dir: PathBuf,
    exclude: Mutex<Vec<String>>,
    ui: Box<dyn Notify>,
}

pub struct Pin(Arc<Engine>);
impl Drop for Pin {
    fn drop(&mut self) {
        self.0.pins.fetch_sub(1, SeqCst);
    }
}

type Io<T> = io::Result<T>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Engine {
    pub fn start(dir: PathBuf, exclude: Vec<String>, ui: Box<dyn Notify>) -> Arc<Engine> {
        let e = Arc::new(Engine {
            index: RwLock::new(None),
            gate: Mutex::new(()),
            boot: Mutex::new(()),
            req: Default::default(),
            wake: Condvar::new(),
            seq: AtomicU64::new(0),
            answered: AtomicU64::new(0),
            out: Mutex::new(Arc::new(Results::empty())),
            query: RwLock::new(Arc::new(Query::default())),
            phase: Mutex::new(Phase::Starting),
            visible: AtomicBool::new(true),
            vis: Default::default(),
            reuse: AtomicU64::new(0),
            epoch: AtomicU64::new(0),
            scanned: AtomicU64::new(0),
            scan_total: AtomicU64::new(0),
            unsaved: AtomicU64::new(0),
            defer: AtomicUsize::new(0),
            pins: AtomicUsize::new(0),
            bad: Default::default(),
            still: Default::default(),
            alive: AtomicUsize::new(0),
            again: Default::default(),
            dir,
            exclude: Mutex::new(exclude),
            ui,
        });
        let w = e.clone();
        std::thread::spawn(move || w.worker());
        let s = e.clone();
        std::thread::spawn(move || s.startup());
        e
    }

    // ---- for the interface
    pub fn ask(&self, a: Ask) {
        let mut r = lock(&self.req);
        if r.ask != a || r.seq == 0 {
            r.ask = a;
            r.seq += 1;
            self.seq.store(r.seq, SeqCst);
            self.wake.notify_one();
        }
    }
    /// Whether the newest question still waits for its answer.
    pub fn asking(&self) -> bool {
        self.seq.load(SeqCst) != self.answered.load(SeqCst)
    }
    pub fn results(&self) -> Arc<Results> {
        let r = lock(&self.out).clone();
        self.reuse.store(r.free_seq, SeqCst);
        r
    }
    pub fn index(&self) -> RwLockReadGuard<'_, Option<Index>> {
        self.index.read().unwrap_or_else(|e| e.into_inner())
    }
    pub fn query(&self) -> Arc<Query> {
        self.query.read().unwrap_or_else(|e| e.into_inner()).clone()
    }
    pub fn phase(&self) -> Phase {
        lock(&self.phase).clone()
    }
    /// Hidden window: drop the results, stop refreshing, and only collect changes every 5 seconds.
    pub fn set_visible(&self, v: bool) {
        if self.visible.swap(v, SeqCst) == v {
            return;
        }
        if v {
            self.reuse.store(0, SeqCst);
            lock(&self.req).dirty = true;
            self.wake.notify_one();
            let _g = lock(&self.vis.0);
            self.vis.1.notify_all();
        } else {
            *lock(&self.out) = Arc::new(Results::empty());
            self.reuse.store(u64::MAX, SeqCst);
        }
    }
    /// Tries again after the user gave permission.
    pub fn retry(self: &Arc<Self>) {
        lock(&self.bad).clear();
        self.look();
    }
    /// A drive was connected or removed. One that could not be read before is left alone as long as it stays:
    /// it may be failing, and reading it over and over would only make that worse.
    pub fn look(self: &Arc<Self>) {
        let s = self.clone();
        std::thread::spawn(move || {
            if s.phase() == Phase::NeedAdmin {
                Client::wait(Duration::from_secs(3)); // a helper that was just allowed needs a moment
            }
            s.startup()
        });
    }
    /// The drives that were skipped because they could not be read, to tell the user.
    pub fn bad_drives(&self) -> Vec<(u8, String)> {
        lock(&self.bad).clone()
    }
    /// Keeps the entry ids as they are until it is dropped.
    pub fn pin(self: &Arc<Self>) -> Pin {
        self.pins.fetch_add(1, SeqCst);
        Pin(self.clone())
    }
    /// Changes the list of folders that are left out of the results.
    pub fn set_exclude(self: &Arc<Self>, list: Vec<String>) {
        *lock(&self.exclude) = list;
        let s = self.clone();
        std::thread::spawn(move || {
            let _g = lock(&s.gate);
            // Read only now: after two quick changes the threads may get here in any order.
            let list = lock(&s.exclude).clone();
            if let Some(x) = &mut *s.index_mut() {
                x.set_exclude(&list);
            }
            s.changed();
        });
    }
    /// Saves the overlay, so that the next start is ready at once. The window calls this when it closes, so it
    /// does not wait for a scan or a merge: without it, the next start gets the changes from the journal.
    pub fn save(&self) {
        let t = Instant::now();
        let _g = loop {
            match self.gate.try_lock() {
                Ok(g) => break g,
                Err(TryLockError::Poisoned(e)) => break e.into_inner(),
                Err(TryLockError::WouldBlock) if t.elapsed() > Duration::from_secs(1) => return,
                Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(10)),
            }
        };
        if let Some(x) = &*self.index() {
            if let Err(e) = x.save_overlay(&self.overlay_path(x.base.gen)) {
                crate::log::put(&format!("cannot save the overlay: {e:?}"));
            }
            self.unsaved.store(0, SeqCst);
        }
    }
    /// Called now and then: saves only after many changes, in case the PC is switched off.
    pub fn save_if_grown(&self) {
        calm();
        if self.unsaved.load(SeqCst) > 5000 {
            self.save();
        }
    }
    pub fn rebuild(self: &Arc<Self>) {
        let s = self.clone();
        std::thread::spawn(move || {
            calm();
            let _b = lock(&s.boot);
            lock(&s.bad).clear();
            match s.drives() {
                Ok(v) => {
                    let r = s.build(&v, &[]);
                    s.finish_start(r)
                }
                Err(e) => s.no_service(&e),
            }
        });
    }

    fn set_phase(&self, p: Phase) {
        *lock(&self.phase) = p;
        self.ui.phase();
    }

    /// Write access without standing in line: a waiting writer would hold up new readers, and with them the
    /// window, until the current search is done.
    fn index_mut(&self) -> RwLockWriteGuard<'_, Option<Index>> {
        loop {
            match self.index.try_write() {
                Ok(g) => return g,
                Err(TryLockError::Poisoned(e)) => return e.into_inner(),
                Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(1)),
            }
        }
    }

    // ---- searching
    fn worker(&self) {
        let mut done = 0u64;
        let mut due = Instant::now();
        let mut last = Arc::new(Ask::default());
        let mut text_key: Option<(String, String, Opts, u64)> = None;
        loop {
            let (ask, seq, live) = {
                let mut r = lock(&self.req);
                loop {
                    if r.seq != done {
                        break;
                    }
                    if r.dirty && self.visible.load(SeqCst) {
                        let now = Instant::now();
                        if now >= due {
                            break;
                        }
                        r = self.wake.wait_timeout(r, due - now).unwrap_or_else(|e| e.into_inner()).0;
                    } else {
                        r = self.wake.wait(r).unwrap_or_else(|e| e.into_inner());
                    }
                }
                let live = r.seq == done;
                r.dirty = false;
                (Arc::new(r.ask.clone()), r.seq, live)
            };
            done = seq;
            {
                let g = self.index();
                let Some(x) = &*g else { continue };
                let key = (ask.text.clone(), ask.filter.clone(), ask.opts, x.base.gen);
                if text_key.as_ref() != Some(&key) {
                    let q = Query::parse(&format!("{} {}", ask.filter, ask.text), ask.opts, &x.base.hist);
                    *self.query.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(q);
                    text_key = Some(key);
                }
                let q = self.query();
                let stop = || self.seq.load(Relaxed) != seq;
                let Some(r) = search(x, &q, ask.sort, ask.desc, &stop) else { continue };
                // Automatic refreshing may take 2% of the CPU at most, and runs twice a second at most.
                due = Instant::now() + Duration::from_micros(r.micros as u64 * 50).max(Duration::from_millis(500));
                *lock(&self.out) = Arc::new(r);
                self.answered.store(seq, SeqCst);
                // Checked after storing: results from before hiding would point to slots that were reused since.
                if !self.visible.load(SeqCst) {
                    *lock(&self.out) = Arc::new(Results::empty());
                    lock(&self.req).dirty = true;
                    continue;
                }
            }
            self.ui.results(live && *last == *ask);
            last = ask;
        }
    }

    // ---- index
    fn overlay_path(&self, gen: u64) -> PathBuf {
        self.dir.join(format!("{gen:016x}.ovl"))
    }
    fn base_path(&self, gen: u64) -> PathBuf {
        self.dir.join(format!("{gen:016x}.idx"))
    }

    /// Loads the newest index that can be read.
    fn load(&self) -> Option<Index> {
        // After a crash start from scratch: if a damaged index was the cause, it would happen again every time.
        let crashed = std::fs::remove_file(self.dir.join(crate::log::CRASHED)).is_ok();
        let mut gens: Vec<u64> = std::fs::read_dir(&self.dir)
            .ok()?
            .flatten()
            .filter_map(|f| {
                let p = f.path();
                (p.extension()? == "idx").then(|| u64::from_str_radix(p.file_stem()?.to_str()?, 16).ok())?
            })
            .collect();
        gens.sort_unstable_by(|a, b| b.cmp(a));
        let mut found = None;
        for g in gens {
            if found.is_none() && !crashed {
                match Base::open(&self.base_path(g)) {
                    Ok(b) => {
                        let mut x = Index::new(b);
                        if x.load_overlay(&self.overlay_path(g)).is_err() {
                            // No overlay, or a broken one: use the bare base, the journal has the rest.
                            drop(x);
                            x = Index::new(Base::open(&self.base_path(g)).ok()?);
                        }
                        found = Some(x);
                        continue;
                    }
                    Err(e) => {
                        crate::log::put(&format!("cannot load the index: {e:?}"));
                        if e.raw_os_error() != Some(ERROR_FILE_CORRUPT.0 as i32) {
                            continue; // nothing wrong with the file itself, for example too little memory
                        }
                    }
                }
            }
            let _ = std::fs::remove_file(self.base_path(g));
            let _ = std::fs::remove_file(self.overlay_path(g));
        }
        found
    }

    fn startup(self: &Arc<Self>) {
        calm();
        let _b = lock(&self.boot);
        let _ = std::fs::create_dir_all(&self.dir);
        if self.index().is_none() {
            let _g = lock(&self.gate);
            if let Some(mut x) = self.load() {
                let list = lock(&self.exclude).clone();
                x.set_exclude(&list);
                // Show results right away and catch up with the changes later.
                *self.index_mut() = Some(x);
                drop(_g);
                self.changed();
            }
        }
        let vols = match self.drives() {
            Ok(v) => v,
            Err(e) => return self.no_service(&e),
        };
        let r = (|| {
            let have: Vec<Vol> = self.index().as_ref().map_or(vec![], |x| x.vols.clone());
            // Still good: the same drive, the same journal, and the journal has not moved past our position.
            let fresh = |v: &&VolInfo| {
                have.iter().any(|h| (h.letter, h.serial, h.journal) == (v.letter, v.serial, v.journal) && h.usn >= v.first_usn && h.usn <= v.next_usn)
                    && (v.journal != 0 || lock(&self.still).contains(&(v.letter, v.serial)))
            };
            let keep: Vec<u8> = vols.iter().filter(fresh).map(|v| v.letter).collect();
            if keep.len() == vols.len() && have.len() == vols.len() && self.index().is_some() {
                return Ok(());
            }
            self.build(&vols, &keep)
        })();
        self.finish_start(r);
    }

    fn no_service(&self, e: &io::Error) {
        crate::log::put(&format!("no connection to the service: {e:?}"));
        // Access denied means that the service is there for other users only.
        let ask = e.kind() == io::ErrorKind::PermissionDenied || !svc::installed();
        self.set_phase(if ask { Phase::NeedAdmin } else { Phase::Error(tf(K::e_service, &[&e.to_string()])) });
    }

    fn finish_start(self: &Arc<Self>, r: Io<()>) {
        match r {
            Ok(()) => {
                self.set_phase(Phase::Ready);
                let mut vols = self.index().as_ref().map_or(vec![], |x| x.vols.clone());
                vols.retain(|v| v.journal != 0);
                if self.alive.load(SeqCst) == vols.len() {
                    return; // all of them are followed already
                }
                let ep = self.epoch.fetch_add(1, SeqCst) + 1;
                self.alive.store(vols.len(), SeqCst);
                for v in vols {
                    let s = self.clone();
                    let go = move || {
                        s.watch(v.letter, v.external, ep);
                        if s.epoch.load(SeqCst) == ep {
                            s.alive.fetch_sub(1, SeqCst);
                        }
                    };
                    if let Err(e) = std::thread::Builder::new().stack_size(512 << 10).spawn(go) {
                        self.alive.fetch_sub(1, SeqCst);
                        self.lost(v.letter, &e);
                    }
                }
            }
            Err(e) => {
                crate::log::put(&format!("cannot build the index: {e:?}"));
                self.set_phase(Phase::Error(e.to_string()))
            }
        }
    }

    /// The drives to index. Wakes the service if nobody answers, or if it was just ending from being idle.
    fn drives(&self) -> Io<Vec<VolInfo>> {
        let ask = || Client::connect()?.list();
        let mut v = ask().or_else(|e| if svc::installed() { svc::start().and_then(|_| ask()) } else { Err(e) })?;
        let mut bad = lock(&self.bad);
        bad.retain(|b| v.iter().any(|v| v.letter == b.0));
        v.retain(|v| !bad.iter().any(|b| b.0 == v.letter));
        Ok(v)
    }

    /// Builds a new index: copies the drives in `keep` from the old one and scans the others.
    fn build(&self, vols: &[VolInfo], keep: &[u8]) -> Io<()> {
        let _g = lock(&self.gate);
        let scan: Vec<&VolInfo> = vols.iter().filter(|v| !keep.contains(&v.letter)).collect();
        self.scanned.store(0, SeqCst);
        self.scan_total.store(scan.iter().map(|v| v.records).sum(), SeqCst);
        if !scan.is_empty() {
            self.set_phase(Phase::Scanning);
        }
        let b = Mutex::new(Builder::new());
        let errs: Vec<(u8, String)> = std::thread::scope(|s| {
            let hs: Vec<_> = scan.iter().map(|v| (v.letter, std::thread::Builder::new().spawn_scoped(s, || self.scan_one(v, &b)))).collect();
            hs.into_iter()
                .filter_map(|(l, h)| match h.map(|h| h.join()) {
                    Ok(Ok(Ok(()))) => None,
                    Ok(Ok(Err(e))) | Err(e) => Some((l, e.to_string())),
                    Ok(Err(_)) => Some((l, t(K::e_unknown).into())),
                })
                .collect()
        });
        if !errs.is_empty() {
            let all: Vec<String> = errs.iter().map(|(l, e)| format!("{}: {e}", *l as char)).collect();
            crate::log::put(&format!("cannot read drives: {}", all.join("; ")));
            let left: Vec<VolInfo> = vols.iter().filter(|v| !errs.iter().any(|e| e.0 == v.letter)).cloned().collect();
            if left.is_empty() {
                return Err(io::Error::other(tf(K::e_drives, &[&all.join("; ")])));
            }
            // One bad drive must not spoil everything: leave it out and build again with the good ones.
            lock(&self.bad).extend(errs);
            drop((b, _g));
            return self.build(&left, keep);
        }
        self.set_phase(Phase::Building);
        let mut b = b.into_inner().unwrap_or_else(|e| e.into_inner());
        let gen = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(1, |d| d.as_micros() as u64);
        {
            let g = self.index();
            if let Some(x) = &*g {
                b.add_index(x, |v| keep.contains(&v.letter))?;
            }
        }
        let path = self.base_path(gen);
        let base = b.finish(&path, gen).and_then(|_| Base::open(&path)).inspect_err(|_| {
            let _ = std::fs::remove_file(&path);
        })?;
        // From here on the old watchers are out: the drive may have a new journal, where their positions mean nothing.
        self.epoch.fetch_add(1, SeqCst);
        self.alive.store(0, SeqCst);
        self.swap(Index::new(base));
        *lock(&self.still) = vols.iter().filter(|v| v.journal == 0).map(|v| (v.letter, v.serial)).collect();
        Ok(())
    }

    fn swap(&self, mut x: Index) {
        let list = lock(&self.exclude).clone();
        x.set_exclude(&list);
        let old = self.index_mut().replace(x);
        self.defer.store(0, SeqCst);
        if let Some(g) = old.map(|o| o.base.gen) {
            let _ = std::fs::remove_file(self.base_path(g));
            let _ = std::fs::remove_file(self.overlay_path(g));
        }
        self.changed();
    }

    fn changed(&self) {
        lock(&self.req).dirty = true;
        self.wake.notify_one();
    }

    fn scan_one(&self, v: &VolInfo, b: &Mutex<Builder>) -> Io<()> {
        calm();
        let mut c = Client::connect()?;
        let slot = lock(b).volume(v)?;
        c.send(OP_SCAN, v.letter, 0, 0)?;
        let mut buf = Vec::new();
        loop {
            match c.recv(&mut buf)? {
                F_RECS => {
                    let mut n = 0;
                    let mut g = lock(b);
                    for r in RecIter(&buf) {
                        g.add(slot, &r)?;
                        n += 1;
                    }
                    drop(g);
                    self.scanned.fetch_add(n, Relaxed);
                }
                F_END => {
                    lock(b).set_usn(slot, u64_at(&buf, 0), u64_at(&buf, 8) as i64);
                    return Ok(());
                }
                _ => return Err(io::ErrorKind::InvalidData.into()),
            }
        }
    }

    // ---- following changes
    fn lost(&self, letter: u8, e: &io::Error) {
        crate::log::put(&format!("stopped following {}: {e:?}", letter as char));
        self.set_phase(Phase::Error(tf(K::e_lost, &[&(letter as char).to_string()])));
    }
    /// How long to wait before a drive is scanned again because its journal ran over: nothing the first time, then
    /// longer and longer. Otherwise a tiny journal on a busy drive would mean scanning all the time.
    fn pause(&self, letter: u8) -> Duration {
        let mut m = lock(&self.again);
        let e = m.entry(letter).or_insert((Instant::now(), 0));
        let n = if e.0.elapsed() < Duration::from_secs(3600) { e.1 } else { 0 };
        *e = (Instant::now(), n + 1);
        Duration::from_secs(if n == 0 { 0 } else { 60 << (n - 1).min(5) })
    }
    fn watch(self: &Arc<Self>, letter: u8, external: bool, ep: u64) {
        calm();
        let mut fails = 0;
        while self.epoch.load(SeqCst) == ep {
            match self.watch_once(letter, external, ep, &mut fails) {
                Ok(true) => {}
                Ok(false) => return,
                Err(e) => {
                    if self.epoch.load(SeqCst) != ep {
                        return;
                    }
                    fails += 1;
                    let gone = Client::connect().err();
                    if fails > 5 || gone.as_ref().is_some_and(|g| g.kind() == io::ErrorKind::PermissionDenied) {
                        return gone.map_or_else(|| self.lost(letter, &e), |g| self.no_service(&g));
                    }
                    std::thread::sleep(Duration::from_secs(fails));
                    if svc::installed() {
                        let _ = svc::start();
                    }
                }
            }
        }
    }

    /// Ok(false): stop following, newer watchers have taken over.
    fn watch_once(self: &Arc<Self>, letter: u8, external: bool, ep: u64, fails: &mut u64) -> Io<bool> {
        let mut c = Client::connect()?;
        let (mut buf, mut ops) = (Vec::new(), Vec::new());
        loop {
            let Some((journal, usn)) =
                self.index().as_ref().and_then(|x| x.vols.iter().find(|v| v.letter == letter).map(|v| (v.journal, v.usn)))
            else {
                return Ok(false);
            };
            c.send(OP_WATCH, letter | if external { 0x80 } else { 0 }, journal, usn)?;
            ops.clear();
            let next = loop {
                match c.recv(&mut buf)? {
                    F_OPS => ops.extend_from_slice(&buf),
                    F_END => break u64_at(&buf, 8) as i64,
                    F_RESCAN => {
                        let until = Instant::now() + self.pause(letter);
                        while Instant::now() < until {
                            if self.epoch.load(SeqCst) != ep {
                                return Ok(false);
                            }
                            std::thread::sleep(Duration::from_secs(1));
                        }
                        let _b = lock(&self.boot);
                        if self.epoch.load(SeqCst) != ep {
                            return Ok(false);
                        }
                        let vols = self.drives()?;
                        let keep: Vec<u8> = vols.iter().map(|v| v.letter).filter(|l| *l != letter).collect();
                        let r = self.build(&vols, &keep);
                        self.finish_start(r);
                        return Ok(false);
                    }
                    _ => return Err(io::ErrorKind::InvalidData.into()),
                }
            };
            if self.epoch.load(SeqCst) != ep {
                return Ok(false);
            }
            *fails = 0;
            self.apply(letter, &ops, next, ep)?;
            if ops.capacity() > 1 << 20 {
                (ops, buf) = (Vec::new(), Vec::new());
            }
            // How often to collect: every 0.3 seconds while visible, every 5 when hidden and for external drives.
            let g = lock(&self.vis.0);
            let slow = external || !self.visible.load(SeqCst);
            let _ = self.vis.1.wait_timeout(g, Duration::from_millis(if slow { 5000 } else { 300 }));
        }
    }

    fn apply(&self, letter: u8, ops: &[u8], usn: i64, ep: u64) -> Io<()> {
        let _g = lock(&self.gate);
        if self.epoch.load(SeqCst) != ep {
            return Ok(()); // the index was replaced while this waited for the gate
        }
        // The window cannot read the index during this, so on a busy PC it must not be stuck in the background.
        uncalm();
        let t = (|| {
            let mut g = self.index_mut();
            let x = g.as_mut()?;
            let vol = x.vols.iter().position(|v| v.letter == letter)?;
            let t = x.apply(vol, RecIter(ops), usn, if self.pins.load(SeqCst) > 0 { 0 } else { self.reuse.load(SeqCst) });
            if x.refresh_exclude() {
                self.changed();
            }
            Some(t)
        })();
        calm();
        let Some(t) = t else { return Ok(()) };
        if t.count == 0 {
            return Ok(());
        }
        self.unsaved.fetch_add(t.count as u64, SeqCst);
        let g = self.index();
        let Some(x) = g.as_ref() else { return Ok(()) };
        let q = self.query();
        let mut tmp = Vec::new();
        // Search again only if the changes concern what is on screen.
        if t.overflow() || t.ids.iter().any(|id| !x.excluded(*id) && q.matches(x, *id, &mut tmp)) {
            self.changed();
        }
        let full = (x.base.len() / 40).max(100_000).max(self.defer.load(SeqCst));
        if x.overlay() > full && self.pins.load(SeqCst) == 0 {
            let gen = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(1, |d| d.as_micros() as u64);
            let path = self.base_path(gen);
            match merge(x, &path, gen).and_then(|_| Base::open(&path)) {
                Ok(b) => {
                    drop(g);
                    self.swap(Index::new(b));
                }
                Err(e) => {
                    let _ = std::fs::remove_file(&path);
                    crate::log::put(&format!("cannot merge the index: {e:?}"));
                    // The overlay is still right, it only takes more RAM.
                    self.defer.store(x.overlay() + x.overlay() / 2, SeqCst);
                }
            }
        }
        Ok(())
    }
}
