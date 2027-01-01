//! The index has two layers:
//! - `Base`: a compact, immutable, memory-mapped file. Equal names are stored once, names are in order,
//!   and entry i of the table is also the i-th in name order, so results come out already sorted.
//! - The overlay in RAM: tombstones for deleted entries, plus new entries from the USN journal.

use crate::fold::*;
use crate::proto::{Rec, VolInfo, R_DIR, R_GONE};
use crate::util::*;
use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::hash::{BuildHasherDefault, Hasher};
use std::io::{self, Error, Read, Seek, SeekFrom, Write};
use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
use std::path::Path;
use windows::Win32::Foundation::{ERROR_FILE_CORRUPT, ERROR_FILE_TOO_LARGE, ERROR_NOT_ENOUGH_MEMORY, HANDLE};
use windows::Win32::Storage::FileSystem::{FILE_SHARE_DELETE, FILE_SHARE_READ};
use windows::Win32::System::Memory::*;

/// Entry ids with this bit are in the overlay.
pub const DELTA: u32 = 0x8000_0000;
pub const NONE: u32 = u32::MAX;
/// File sizes from here on are kept in a separate table.
const BIG: u32 = 0xF000_0000;
/// Padding after the names, so that SIMD loads past the end stay inside.
pub const PAD: usize = 2560;
const MAGIC: [u8; 8] = *b"FWidx\x01\0\0";
const SECT: usize = 16;

#[repr(C)]
#[derive(Clone, Copy)]
struct VolHdr {
    letter: u32,
    external: u32,
    serial: u64,
    journal: u64,
    usn: i64,
    map_at: u32,
    map_len: u32,
    root: u32,
    _pad: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Header {
    magic: [u8; 8],
    gen: u64,
    file_len: u64,
    sect: [[u64; 2]; SECT], // position, number of bytes
    nvol: u32,
    _pad: u32,
    vols: [VolHdr; 26],
    hist: [u32; 256],
}
// The file is the same for 32-bit and 64-bit builds, and has no gaps that would be written uninitialized.
const _: () = assert!(size_of::<VolHdr>() == 48 && size_of::<Header>() == 24 + 16 * SECT + 8 + 26 * 48 + 1024);

/// The file stays open so that no other program can change it while it is in use.
struct Map(*const u8, usize, #[allow(dead_code)] File);
unsafe impl Send for Map {}
unsafe impl Sync for Map {}
impl Map {
    fn open(path: &Path) -> io::Result<Map> {
        let f = File::options().read(true).share_mode((FILE_SHARE_READ | FILE_SHARE_DELETE).0).open(path)?;
        let Ok(len) = usize::try_from(f.metadata()?.len()) else { return Err(os(ERROR_NOT_ENOUGH_MEMORY)) };
        if len < size_of::<Header>() {
            return Err(os(ERROR_FILE_CORRUPT));
        }
        unsafe {
            let m = CreateFileMappingW(HANDLE(f.as_raw_handle()), None, PAGE_READONLY, 0, 0, None)?;
            let m = Handle(m);
            let p = MapViewOfFile(m.0, FILE_MAP_READ, 0, 0, 0);
            if p.Value.is_null() {
                return Err(Error::last_os_error());
            }
            Ok(Map(p.Value as *const u8, len, f))
        }
    }
}
impl Drop for Map {
    fn drop(&mut self) {
        unsafe {
            let _ = UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.0 as *mut _ });
        }
    }
}

/// The slices point into `_map` and live exactly as long as `Base`; they are only lent out through `&self`.
pub struct Base {
    pub gen: u64,
    blob: &'static [u8],
    off: &'static [u32],
    start: &'static [u32],
    parent: &'static [u32],
    size: &'static [u32],
    mtime: &'static [u32],
    isdir: &'static [u64],
    big: &'static [u64],
    fblob: &'static [u8],
    foff: &'static [u32],
    fid: &'static [u32],
    dparent: &'static [u32],
    dname: &'static [u32],
    drec: &'static [u32],
    dseq: &'static [u16],
    map: &'static [[u32; 2]],
    pub hist: [u32; 256],
    vols: Vec<VolHdr>,
    _map: Map,
}

impl Base {
    pub fn open(path: &Path) -> io::Result<Base> {
        let map = Map::open(path)?;
        let h = unsafe { *(map.0 as *const Header) };
        if h.magic != MAGIC || h.file_len != map.1 as u64 || h.nvol > 26 {
            return Err(os(ERROR_FILE_CORRUPT)); // or written by another version
        }
        fn cut<T>(m: &Map, h: &Header, i: usize) -> io::Result<&'static [T]> {
            let [at, len] = h.sect[i];
            if at % 64 != 0 || at.checked_add(len).is_none_or(|e| e > m.1 as u64) || len % size_of::<T>() as u64 != 0 {
                return Err(os(ERROR_FILE_CORRUPT));
            }
            Ok(unsafe { std::slice::from_raw_parts(m.0.add(at as usize) as *const T, len as usize / size_of::<T>()) })
        }
        let b = Base {
            gen: h.gen,
            blob: cut(&map, &h, 0)?,
            off: cut(&map, &h, 1)?,
            start: cut(&map, &h, 2)?,
            parent: cut(&map, &h, 3)?,
            size: cut(&map, &h, 4)?,
            mtime: cut(&map, &h, 5)?,
            isdir: cut(&map, &h, 6)?,
            big: cut(&map, &h, 7)?,
            fblob: cut(&map, &h, 8)?,
            foff: cut(&map, &h, 9)?,
            fid: cut(&map, &h, 10)?,
            dparent: cut(&map, &h, 11)?,
            dname: cut(&map, &h, 12)?,
            drec: cut(&map, &h, 13)?,
            dseq: cut(&map, &h, 14)?,
            map: cut(&map, &h, 15)?,
            hist: h.hist,
            vols: h.vols[..h.nvol as usize].to_vec(),
            _map: map,
        };
        let (n, u, d) = (b.parent.len(), b.off.len(), b.dparent.len());
        let ok = u >= 1
            && b.start.len() == u
            && b.start[u - 1] as usize == n
            && b.off[u - 1] as u64 + PAD as u64 <= b.blob.len() as u64
            && b.size.len() == n
            && b.mtime.len() == n
            && b.isdir.len() == n.div_ceil(64)
            && b.foff.len() == b.fid.len() + 1
            && b.fblob.len() >= PAD
            && b.dname.len() == d
            && b.drec.len() == d
            && b.dseq.len() == d
            && b.vols.iter().all(|v| (v.root as usize) < d && v.map_at as u64 + v.map_len as u64 <= b.map.len() as u64);
        if !ok {
            return Err(os(ERROR_FILE_CORRUPT));
        }
        Ok(b)
    }
    /// Number of entries (files and folders).
    pub fn len(&self) -> usize {
        self.parent.len()
    }
    pub fn is_empty(&self) -> bool {
        self.parent.is_empty()
    }
    /// Number of different names.
    pub fn names(&self) -> usize {
        self.off.len() - 1
    }
    pub fn dirs(&self) -> usize {
        self.dparent.len()
    }
    pub fn blob(&self) -> &[u8] {
        self.blob
    }
    pub fn offs(&self) -> &[u32] {
        self.off
    }
    pub fn starts(&self) -> &[u32] {
        self.start
    }
    pub fn parents(&self) -> &[u32] {
        self.parent
    }
    pub fn mtimes(&self) -> &[u32] {
        self.mtime
    }
    /// Encoded sizes: for files they compare like the real sizes.
    pub fn sizes_enc(&self) -> &[u32] {
        self.size
    }
    pub fn fold_pool(&self) -> (&[u8], &[u32], &[u32]) {
        (self.fblob, self.foff, self.fid)
    }
    pub fn dir_cols(&self) -> (&[u32], &[u32]) {
        (self.dparent, self.dname)
    }
    #[inline]
    pub fn name(&self, i: usize) -> &[u8] {
        &self.blob[self.off[i] as usize..self.off[i + 1] as usize - 1]
    }
    #[inline]
    pub fn is_dir(&self, e: usize) -> bool {
        self.isdir[e / 64] >> (e % 64) & 1 == 1
    }
    /// Which name an entry has.
    pub fn name_of(&self, e: u32) -> usize {
        self.start.partition_point(|s| *s <= e) - 1
    }
    pub fn dec_size(&self, enc: u32) -> u64 {
        if enc < BIG {
            enc as u64
        } else {
            self.big.get((enc - BIG) as usize).copied().unwrap_or(0)
        }
    }
    /// Encodes any size on the same scale, for sorting; very big ones may come out equal.
    pub fn enc_size(&self, s: u64) -> u32 {
        if s < BIG as u64 {
            s as u32
        } else {
            BIG + self.big.partition_point(|b| *b < s) as u32
        }
    }
    /// Range [first, last) of the names that `cmp` calls equal.
    pub fn name_range(&self, cmp: impl Fn(&[u8]) -> std::cmp::Ordering) -> (usize, usize) {
        let n = self.names();
        let bound = |upper: bool| {
            let (mut a, mut b) = (0, n);
            while a < b {
                let m = (a + b) / 2;
                let c = cmp(self.name(m));
                if c.is_lt() || (upper && c.is_eq()) {
                    a = m + 1
                } else {
                    b = m
                }
            }
            a
        };
        (bound(false), bound(true))
    }
}

#[derive(Default)]
pub struct Fx(u64);
impl Hasher for Fx {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, b: &[u8]) {
        for c in b {
            self.write_u64(*c as u64)
        }
    }
    fn write_u32(&mut self, x: u32) {
        self.write_u64(x as u64)
    }
    fn write_u64(&mut self, x: u64) {
        let m = ((self.0 ^ x) as u128).wrapping_mul(0x9E37_79B9_7F4A_7C15_F39C_C060_5CED_C835);
        self.0 = (m >> 64) as u64 ^ m as u64;
    }
}
type FxMap<K, V> = HashMap<K, V, BuildHasherDefault<Fx>>;

pub fn hash_name(b: &[u8], seed: u64) -> u64 {
    // Mix in `seed` before the name: with a plain XOR of both, short (parent, name) pairs collide easily.
    let mut h = Fx(0x243F_6A88_85A3_08D3);
    h.write_u64(seed ^ (b.len() as u64) << 56);
    let mut c = b.chunks_exact(8);
    for x in &mut c {
        h.write_u64(u64::from_le_bytes(x.try_into().unwrap()));
    }
    let mut t = [0u8; 8];
    t[..c.remainder().len()].copy_from_slice(c.remainder());
    h.write_u64(u64::from_le_bytes(t));
    h.0
}

#[derive(Clone, Debug)]
pub struct Vol {
    pub letter: u8,
    pub external: bool,
    pub serial: u64,
    pub journal: u64,
    pub usn: i64,
    pub root: u32,
}

struct DEnt {
    name: Box<[u8]>,
    parent: u32,
    /// Folder id if this is a folder, otherwise NONE.
    dir: u32,
    size: u64,
    mtime: u32,
    /// Where it belongs in the name order of the base.
    at: u32,
    alive: bool,
}

struct DDir {
    parent: u32,
    name: u32,
    rec: u32,
    seq: u16,
    vol: u8,
}

struct Pend {
    /// Journal position before the batch it came in.
    since: i64,
    vol: u8,
    age: u8,
    flags: u8,
    rec: u32,
    seq: u16,
    prec: u32,
    pseq: u16,
    size: u64,
    mtime: u32,
    name: Box<[u8]>,
}

pub struct Index {
    pub base: Base,
    tomb: Vec<u64>,
    dead: u32,
    pub vols: Vec<Vol>,
    dents: Vec<DEnt>,
    dlive: u32,
    /// Free slots waiting to be used again, with the running number of their deletion.
    free: VecDeque<(u64, u32)>,
    pub free_seq: u64,
    dmap: FxMap<u64, u32>,
    ddirs: Vec<DDir>,
    /// Folders of the base that were moved or renamed: (parent, name).
    over: FxMap<u32, (u32, u32)>,
    frn: FxMap<u64, u32>,
    pending: Vec<Pend>,
    /// Folders the user does not want to see: lowercase paths, and the folder ids found for them.
    exclude: Vec<Vec<u8>>,
    ex_dirs: Vec<u32>,
    /// Every folder along those paths, the last one included: if one moves, all this must be worked out again.
    ex_path: Vec<u32>,
    /// Entries of the base below those folders. Empty if nothing is excluded.
    hidden: Vec<u64>,
    /// A known folder was just moved or renamed, so `hidden` may be wrong.
    moved: bool,
}

/// What one `apply` has touched.
#[derive(Default)]
pub struct Touched {
    pub ids: Vec<u32>,
    pub count: usize,
}
impl Touched {
    const CAP: usize = 2000;
    fn add(&mut self, id: u32) {
        self.count += 1;
        if self.ids.len() < Self::CAP {
            self.ids.push(id)
        }
    }
    pub fn overflow(&self) -> bool {
        self.count > self.ids.len()
    }
}

impl Index {
    pub fn new(base: Base) -> Index {
        let vols = base
            .vols
            .iter()
            .map(|v| Vol {
                letter: v.letter as u8,
                external: v.external != 0,
                serial: v.serial,
                journal: v.journal,
                usn: v.usn,
                root: v.root,
            })
            .collect();
        Index {
            tomb: vec![0; base.len().div_ceil(64)],
            dead: 0,
            vols,
            dents: Vec::new(),
            dlive: 0,
            free: VecDeque::new(),
            free_seq: 0,
            dmap: Default::default(),
            ddirs: Vec::new(),
            over: Default::default(),
            frn: Default::default(),
            pending: Vec::new(),
            exclude: Vec::new(),
            ex_dirs: Vec::new(),
            ex_path: Vec::new(),
            hidden: Vec::new(),
            moved: false,
            base,
        }
    }

    pub fn live(&self) -> usize {
        self.base.len() - self.dead as usize + self.dlive as usize
    }
    /// Size of the overlay, to know when to merge.
    pub fn overlay(&self) -> usize {
        self.dents.len() + self.dead as usize / 4
    }
    pub fn tomb(&self) -> &[u64] {
        &self.tomb
    }
    pub fn delta_ids(&self) -> impl Iterator<Item = u32> + '_ {
        (0..self.dents.len() as u32).filter(|i| self.dents[*i as usize].alive).map(|i| i | DELTA)
    }
    pub fn alive(&self, id: u32) -> bool {
        if id & DELTA != 0 {
            self.dents.get((id & !DELTA) as usize).is_some_and(|d| d.alive)
        } else {
            (id as usize) < self.base.len() && self.tomb[id as usize / 64] >> (id % 64) & 1 == 0
        }
    }

    pub fn name(&self, id: u32) -> &[u8] {
        if id & DELTA != 0 {
            &self.dents[(id & !DELTA) as usize].name
        } else {
            self.base.name(self.base.name_of(id))
        }
    }
    pub fn parent(&self, id: u32) -> u32 {
        if id & DELTA != 0 {
            self.dents[(id & !DELTA) as usize].parent
        } else {
            self.base.parent[id as usize]
        }
    }
    /// Folder id, or NONE for a file.
    pub fn dir_of(&self, id: u32) -> u32 {
        if id & DELTA != 0 {
            self.dents[(id & !DELTA) as usize].dir
        } else if self.base.is_dir(id as usize) {
            self.base.size[id as usize]
        } else {
            NONE
        }
    }
    pub fn is_dir(&self, id: u32) -> bool {
        self.dir_of(id) != NONE
    }
    pub fn size(&self, id: u32) -> u64 {
        if id & DELTA != 0 {
            self.dents[(id & !DELTA) as usize].size
        } else if self.base.is_dir(id as usize) {
            0
        } else {
            self.base.dec_size(self.base.size[id as usize])
        }
    }
    pub fn mtime(&self, id: u32) -> u32 {
        if id & DELTA != 0 {
            self.dents[(id & !DELTA) as usize].mtime
        } else {
            self.base.mtime[id as usize]
        }
    }

    /// Where an overlay entry belongs in the name order of the base.
    pub fn delta_at(&self, id: u32) -> u32 {
        self.dents[(id & !DELTA) as usize].at
    }

    // ---- folders
    pub fn dirs(&self) -> usize {
        self.base.dirs() + self.ddirs.len()
    }
    /// No folder is new, renamed or moved compared with the base.
    pub fn dirs_pristine(&self) -> bool {
        self.ddirs.is_empty() && self.over.is_empty()
    }
    pub fn dirs_changed(&self) -> impl Iterator<Item = u32> + '_ {
        self.over.keys().copied()
    }
    /// (parent, name reference). With the DELTA bit the name is an overlay slot, otherwise a name of the base.
    #[inline]
    pub fn dir(&self, d: u32) -> (u32, u32) {
        let b = self.base.dirs() as u32;
        if d >= b {
            let x = &self.ddirs[(d - b) as usize];
            return (x.parent, x.name);
        }
        if !self.over.is_empty() {
            if let Some(x) = self.over.get(&d) {
                return *x;
            }
        }
        (self.base.dparent[d as usize], self.base.dname[d as usize])
    }
    pub fn name_ref(&self, r: u32) -> &[u8] {
        if r & DELTA != 0 {
            &self.dents[(r & !DELTA) as usize].name
        } else {
            self.base.name(r as usize)
        }
    }
    pub fn dir_name(&self, d: u32) -> &[u8] {
        self.name_ref(self.dir(d).1)
    }
    /// Path of a folder without a `\` at the end (the root of a drive is "C:").
    pub fn dir_path(&self, d: u32, out: &mut Vec<u8>) {
        let mut chain = [0u32; 256];
        let (mut n, mut at) = (0, d);
        while at != NONE && n < chain.len() {
            let (p, name) = self.dir(at);
            chain[n] = name;
            n += 1;
            at = p;
        }
        for (i, r) in chain[..n].iter().rev().enumerate() {
            if i > 0 {
                out.push(b'\\');
            }
            out.extend_from_slice(self.name_ref(*r));
        }
    }
    pub fn full_path(&self, id: u32) -> Vec<u8> {
        let mut v = Vec::new();
        self.dir_path(self.parent(id), &mut v);
        v.push(b'\\');
        v.extend_from_slice(self.name(id));
        v
    }

    /// MFT record and sequence number of a folder.
    fn dir_frn(&self, d: u32) -> (u32, u16) {
        match (d as usize).checked_sub(self.base.dirs()) {
            Some(i) => (self.ddirs[i].rec, self.ddirs[i].seq),
            None => (self.base.drec[d as usize], self.base.dseq[d as usize]),
        }
    }

    fn dir_by_frn(&self, vol: usize, rec: u32, seq: u16) -> Option<u32> {
        let b = self.base.dirs() as u32;
        if rec == 5 {
            return Some(self.vols[vol].root);
        }
        if let Some(d) = self.frn.get(&((vol as u64) << 32 | rec as u64)) {
            return (self.ddirs[(*d - b) as usize].seq == seq).then_some(*d);
        }
        let v = self.base.vols[vol];
        let m = &self.base.map[v.map_at as usize..(v.map_at + v.map_len) as usize];
        let d = m[m.binary_search_by_key(&rec, |x| x[0]).ok()?][1];
        (self.base.dseq[d as usize] == seq).then_some(d)
    }

    // ---- updating
    fn dkey(parent: u32, name: &[u8]) -> u64 {
        hash_name(name, (parent as u64) << 20 | 0x5bd1)
    }

    pub fn find(&self, parent: u32, name: &[u8]) -> Option<u32> {
        if let Some(&s) = self.dmap.get(&Self::dkey(parent, name)) {
            let d = &self.dents[s as usize];
            if d.parent == parent && *d.name == *name {
                return Some(s | DELTA);
            }
        }
        if parent as usize >= self.base.dirs() {
            return None;
        }
        let (i, j) = self.base.name_range(|n| cmp_names(n, name));
        if i == j {
            return None;
        }
        let (a, b) = (self.base.start[i] as usize, self.base.start[i + 1] as usize);
        let e = a + self.base.parent[a..b].binary_search(&parent).ok()?;
        self.alive(e as u32).then_some(e as u32)
    }

    fn kill(&mut self, id: u32, t: &mut Touched) {
        t.add(id);
        if id & DELTA != 0 {
            let s = id & !DELTA;
            let d = &mut self.dents[s as usize];
            d.alive = false;
            let k = Self::dkey(d.parent, &d.name);
            self.dmap.remove(&k);
            self.dlive -= 1;
            self.free_seq += 1;
            self.free.push_back((self.free_seq, s));
        } else {
            self.tomb[id as usize / 64] |= 1 << (id % 64);
            self.dead += 1;
        }
    }

    fn insert(&mut self, mut e: DEnt, reuse: u64, t: &mut Touched) -> u32 {
        e.at = self.base.start[self.base.name_range(|n| cmp_names(n, &e.name)).1];
        let k = Self::dkey(e.parent, &e.name);
        let s = match self.free.front() {
            // Only reuse slots that the interface certainly no longer points to.
            Some(&(seq, s)) if seq <= reuse => {
                self.free.pop_front();
                self.dents[s as usize] = e;
                s
            }
            _ => {
                self.dents.push(e);
                self.dents.len() as u32 - 1
            }
        };
        self.dmap.insert(k, s);
        self.dlive += 1;
        t.add(s | DELTA);
        s
    }

    fn set_dir(&mut self, d: u32, parent: u32, name: u32) {
        let was = self.under(d);
        self.put_dir(d, parent, name);
        self.moved |= was != self.under(d); // it just went into or out of an excluded folder
    }
    /// Whether this name occurs in any excluded path.
    fn is_part(&self, name: &[u8]) -> bool {
        !self.exclude.is_empty() && self.exclude.iter().flat_map(|p| p.split(|c| *c == b'\\')).any(|p| lower(name) == p)
    }
    fn put_dir(&mut self, d: u32, parent: u32, name: u32) {
        let b = self.base.dirs() as u32;
        if d >= b {
            let x = &mut self.ddirs[(d - b) as usize];
            (x.parent, x.name) = (parent, name);
        } else {
            self.over.insert(d, (parent, name));
        }
    }

    /// Is `d` inside `top`, or `top` itself? Prevents parent-child loops.
    fn inside(&self, mut d: u32, top: u32) -> bool {
        for _ in 0..1024 {
            if d == top {
                return true;
            }
            if d == NONE {
                return false;
            }
            d = self.dir(d).0;
        }
        true
    }

    /// Returns false if the parent folder is not known yet.
    fn upsert(&mut self, vol: usize, r: &Rec, reuse: u64, t: &mut Touched) -> bool {
        let Some(pd) = self.dir_by_frn(vol, r.prec, r.pseq) else { return false };
        let found = self.find(pd, r.name);
        if r.flags & R_DIR == 0 {
            if let Some(e) = found {
                if !self.is_dir(e) && self.size(e) == r.size && self.mtime(e) == r.mtime {
                    return true;
                }
                self.kill(e, t);
            }
            let e = DEnt { name: r.name.into(), parent: pd, dir: NONE, size: r.size, mtime: r.mtime, at: 0, alive: true };
            self.insert(e, reuse, t);
            return true;
        }
        let known = self.dir_by_frn(vol, r.rec, r.seq);
        let stays = found.is_some_and(|e| Some(self.dir_of(e)) == known); // only its date changed, not its place
        if let Some(e) = found {
            if known.is_some() && self.dir_of(e) == known.unwrap() && self.mtime(e) == r.mtime {
                return true;
            }
            self.kill(e, t);
        }
        let d = match known {
            Some(d) => {
                if self.inside(pd, d) {
                    return false; // by the old data the new parent is still inside it: wait for the parent to be updated
                }
                // Remove the entry at the old place if the folder was renamed or moved.
                let (op, on) = self.dir(d);
                let old = self.name_ref(on).to_vec();
                // Recognized by folder id: the old name may be gone already, so it proves nothing.
                self.moved |= !stays && (self.ex_path.contains(&d) || self.is_part(r.name));
                if let Some(e) = self.find(op, &old) {
                    if self.dir_of(e) == d {
                        self.kill(e, t);
                    }
                }
                d
            }
            None => {
                let d = self.dirs() as u32;
                self.moved |= self.is_part(r.name);
                self.ddirs.push(DDir { parent: pd, name: 0, rec: r.rec, seq: r.seq, vol: vol as u8 });
                self.frn.insert((vol as u64) << 32 | r.rec as u64, d);
                d
            }
        };
        let e = DEnt { name: r.name.into(), parent: pd, dir: d, size: 0, mtime: r.mtime, at: 0, alive: true };
        let s = self.insert(e, reuse, t);
        self.set_dir(d, pd, s | DELTA);
        true
    }

    fn remove(&mut self, vol: usize, r: &Rec, t: &mut Touched) {
        let Some(pd) = self.dir_by_frn(vol, r.prec, r.pseq) else { return };
        let Some(e) = self.find(pd, r.name) else { return };
        let d = self.dir_of(e);
        // By now that name may belong to another folder.
        if d != NONE && self.dir_by_frn(vol, r.rec, r.seq) != Some(d) {
            return;
        }
        self.kill(e, t);
    }

    /// Applies a batch of changes. `reuse`: free slots up to this number may be used again.
    pub fn apply<'a>(&mut self, vol: usize, recs: impl Iterator<Item = Rec<'a>>, usn: i64, reuse: u64) -> Touched {
        let mut t = Touched::default();
        let old = std::mem::take(&mut self.pending);
        let mut wait: Vec<Pend> = Vec::new();
        let since = self.vols[vol].usn;
        let hold = |r: &Rec| Pend {
            since,
            vol: vol as u8,
            age: 0,
            flags: r.flags,
            rec: r.rec,
            seq: r.seq,
            prec: r.prec,
            pseq: r.pseq,
            size: r.size,
            mtime: r.mtime,
            name: r.name.into(),
        };
        let mut news: std::collections::HashSet<u32> = Default::default();
        for r in recs {
            if !old.is_empty() {
                news.insert(r.rec);
            }
            if r.flags & R_GONE != 0 {
                self.remove(vol, &r, &mut t);
            } else if !self.upsert(vol, &r, reuse, &mut t) {
                wait.push(hold(&r));
            }
        }
        // Files that came before their parent folder: try again until nothing moves, and keep the rest for a few rounds.
        wait.extend(old.into_iter().filter_map(|mut p| {
            p.age += 1;
            // If this batch already tells the new state of the file, the waiting one is old news.
            let stale = p.vol as usize == vol && news.contains(&p.rec);
            (p.age < 20 && !stale).then_some(p)
        }));
        loop {
            let before = wait.len();
            wait.retain(|p| {
                let r = Rec {
                    flags: p.flags,
                    rec: p.rec,
                    seq: p.seq,
                    prec: p.prec,
                    pseq: p.pseq,
                    size: p.size,
                    mtime: p.mtime,
                    name: &p.name,
                };
                !self.upsert(p.vol as usize, &r, reuse, &mut t)
            });
            if wait.len() == before || wait.is_empty() {
                break;
            }
        }
        wait.truncate(10_000);
        self.pending = wait;
        self.vols[vol].usn = usn;
        t
    }

    /// Where the journal must be picked up again after saving. Files that still wait for their parent folder
    /// are not saved, so go back to before they came. Applying changes twice does no harm.
    fn saved_usn(&self, vol: usize) -> i64 {
        self.pending.iter().filter(|p| p.vol as usize == vol).map(|p| p.since).fold(self.vols[vol].usn, i64::min)
    }

    // ---- excluding
    pub fn set_exclude(&mut self, paths: &[String]) {
        let clean = |p: &String| lower(p.trim().trim_matches('"').replace('/', "\\").trim_end_matches('\\').as_bytes());
        self.exclude = paths.iter().map(clean).filter(|p| !p.is_empty()).collect();
        self.moved = true;
        self.refresh_exclude();
    }
    /// Works it out again if needed. Returns true if it did.
    pub fn refresh_exclude(&mut self) -> bool {
        if !std::mem::take(&mut self.moved) || (self.exclude.is_empty() && self.hidden.is_empty()) {
            return false;
        }
        (self.hidden, self.ex_dirs, self.ex_path) = Default::default();
        if self.exclude.is_empty() {
            return true;
        }
        let n = self.dirs();
        // Follow each path part by part, from the drive down.
        let mut found: Vec<Vec<u32>> = self.exclude.iter().map(|_| vec![NONE]).collect();
        let parts: Vec<Vec<&[u8]>> = self.exclude.iter().map(|p| p.split(|c| *c == b'\\').collect()).collect();
        for depth in 0..parts.iter().map(|p| p.len()).max().unwrap_or(0) {
            let mut next: Vec<Vec<u32>> = parts.iter().zip(&found).map(|(p, f)| if p.len() <= depth { f.clone() } else { vec![] }).collect();
            for d in 0..n as u32 {
                let (p, name) = self.dir(d);
                for (k, part) in parts.iter().enumerate().filter(|(_, p)| p.len() > depth) {
                    if found[k].contains(&p) && lower(self.name_ref(name)) == part[depth] {
                        next[k].push(d);
                    }
                }
            }
            found = next;
            self.ex_path.extend(found.iter().flatten().filter(|d| **d != NONE));
        }
        self.ex_dirs = found.into_iter().flatten().filter(|d| *d != NONE).collect();
        let mut skip = vec![0u8; n]; // 0 unknown, 1 shown, 2 hidden
        self.ex_dirs.iter().for_each(|d| skip[*d as usize] = 2);
        let mut chain = Vec::new();
        for d in 0..n as u32 {
            let mut at = d;
            while at != NONE && skip[at as usize] == 0 && chain.len() < 4096 {
                chain.push(at);
                at = self.dir(at).0;
            }
            let v = if at == NONE { 1 } else { skip[at as usize].max(1) };
            chain.drain(..).for_each(|c| skip[c as usize] = v);
        }
        let b = &self.base;
        self.hidden = (0..b.len().div_ceil(64))
            .map(|w| {
                let end = (w * 64 + 64).min(b.len());
                (w * 64..end).fold(0u64, |acc, e| {
                    let h = skip[b.parent[e] as usize] == 2 || (b.is_dir(e) && skip[b.size[e] as usize] == 2);
                    acc | (h as u64) << (e % 64)
                })
            })
            .collect();
        true
    }
    pub fn hidden(&self) -> &[u64] {
        &self.hidden
    }
    /// Whether this entry is in an excluded folder.
    pub fn excluded(&self, id: u32) -> bool {
        if self.ex_dirs.is_empty() {
            return false;
        }
        let d = self.dir_of(id);
        self.under(if d != NONE { d } else { self.parent(id) })
    }
    fn under(&self, mut at: u32) -> bool {
        for _ in 0..4096 {
            if at == NONE || self.ex_dirs.is_empty() {
                return false;
            }
            if self.ex_dirs.contains(&at) {
                return true;
            }
            at = self.dir(at).0;
        }
        false
    }

    /// Rank of every folder in path order. None = the folder id is the rank.
    pub fn dir_ranks(&self) -> Option<Vec<u32>> {
        if self.dirs_pristine() {
            return None;
        }
        let n = self.dirs();
        // Children lie together; those of the base are in name order already, so sort only where something changed.
        let mut at = vec![0u32; n + 2];
        for d in 0..n as u32 {
            let p = self.dir(d).0;
            at[if p == NONE { 0 } else { p as usize + 1 } + 1] += 1;
        }
        for i in 1..at.len() {
            at[i] += at[i - 1];
        }
        let mut pos = at.clone();
        let mut kids = vec![0u32; n];
        for d in 0..n as u32 {
            let p = self.dir(d).0;
            let b = if p == NONE { 0 } else { p as usize + 1 };
            kids[pos[b] as usize] = d;
            pos[b] += 1;
        }
        let mut dirty: Vec<u32> = (self.base.dirs() as u32..n as u32).chain(self.over.keys().copied()).map(|d| self.dir(d).0).collect();
        dirty.sort_unstable();
        dirty.dedup();
        for p in dirty.into_iter().filter(|p| *p != NONE) {
            let r = at[p as usize + 1] as usize..at[p as usize + 2] as usize;
            kids[r].sort_by(|a, b| cmp_names(self.dir_name(*a), self.dir_name(*b)));
        }
        let mut rank = vec![0u32; n];
        let (mut next, mut stack) = (0u32, Vec::<u32>::new());
        stack.extend(kids[at[0] as usize..at[1] as usize].iter().rev());
        while let Some(d) = stack.pop() {
            rank[d as usize] = next;
            next += 1;
            stack.extend(kids[at[d as usize + 1] as usize..at[d as usize + 2] as usize].iter().rev());
        }
        Some(rank)
    }

    // ---- saving the overlay, so that the next start needs no scan
    pub fn save_overlay(&self, path: &Path) -> io::Result<()> {
        let mut o: Vec<u8> = Vec::new();
        let w32 = |o: &mut Vec<u8>, x: u32| o.extend_from_slice(&x.to_le_bytes());
        let w64 = |o: &mut Vec<u8>, x: u64| o.extend_from_slice(&x.to_le_bytes());
        o.extend_from_slice(b"FWovl\x01\0\0");
        w64(&mut o, self.base.gen);
        w32(&mut o, self.vols.len() as u32);
        for v in 0..self.vols.len() {
            w64(&mut o, self.saved_usn(v) as u64);
        }
        w32(&mut o, self.dead);
        for (i, w) in self.tomb.iter().enumerate() {
            let mut w = *w;
            while w != 0 {
                w32(&mut o, i as u32 * 64 + w.trailing_zeros());
                w &= w - 1;
            }
        }
        // Free slots are written too, so that the slot numbers stay the same.
        w32(&mut o, self.dents.len() as u32);
        for d in &self.dents {
            o.push(d.alive as u8);
            w32(&mut o, d.parent);
            w32(&mut o, d.dir);
            w64(&mut o, d.size);
            w32(&mut o, d.mtime);
            w32(&mut o, d.at);
            w32(&mut o, d.name.len() as u32);
            o.extend_from_slice(&d.name);
        }
        w32(&mut o, self.ddirs.len() as u32);
        for d in &self.ddirs {
            for x in [d.parent, d.name, d.rec, d.seq as u32, d.vol as u32] {
                w32(&mut o, x);
            }
        }
        w32(&mut o, self.over.len() as u32);
        for (k, v) in &self.over {
            for x in [*k, v.0, v.1] {
                w32(&mut o, x);
            }
        }
        let sum = hash_name(&o, 7);
        w64(&mut o, sum);
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, &o)?;
        std::fs::rename(&tmp, path)
    }

    pub fn load_overlay(&mut self, path: &Path) -> io::Result<()> {
        let all = std::fs::read(path)?;
        let bad = || os(ERROR_FILE_CORRUPT);
        let body = all.len().checked_sub(8).ok_or_else(bad)?;
        if hash_name(&all[..body], 7).to_le_bytes() != all[body..] {
            return Err(bad());
        }
        let mut r = &all[..body];
        let mut m = [0u8; 8];
        r.read_exact(&mut m)?;
        fn r32(r: &mut &[u8]) -> io::Result<u32> {
            let mut b = [0u8; 4];
            r.read_exact(&mut b)?;
            Ok(u32::from_le_bytes(b))
        }
        fn r64(r: &mut &[u8]) -> io::Result<u64> {
            let mut b = [0u8; 8];
            r.read_exact(&mut b)?;
            Ok(u64::from_le_bytes(b))
        }
        if &m != b"FWovl\x01\0\0" || r64(&mut r)? != self.base.gen || r32(&mut r)? as usize != self.vols.len() {
            return Err(bad());
        }
        for v in &mut self.vols {
            v.usn = r64(&mut r)? as i64;
        }
        for _ in 0..r32(&mut r)? {
            let e = r32(&mut r)?;
            *self.tomb.get_mut(e as usize / 64).ok_or_else(bad)? |= 1 << (e % 64);
            self.dead += 1;
        }
        for s in 0..r32(&mut r)? {
            let mut a = [0u8; 1];
            r.read_exact(&mut a)?;
            let (parent, dir, size, mtime, at) = (r32(&mut r)?, r32(&mut r)?, r64(&mut r)?, r32(&mut r)?, r32(&mut r)?);
            let n = r32(&mut r)? as usize;
            let name = r.get(..n).ok_or_else(bad)?;
            r = &r[n..];
            let e = DEnt { name: name.into(), parent, dir, size, mtime, at, alive: a[0] != 0 };
            if e.alive {
                self.dmap.insert(Self::dkey(parent, name), s);
                self.dlive += 1;
            } else {
                self.free.push_back((0, s));
            }
            self.dents.push(e);
        }
        for i in 0..r32(&mut r)? {
            let x = DDir {
                parent: r32(&mut r)?,
                name: r32(&mut r)?,
                rec: r32(&mut r)?,
                seq: r32(&mut r)? as u16,
                vol: r32(&mut r)? as u8,
            };
            self.frn.insert((x.vol as u64) << 32 | x.rec as u64, self.base.dirs() as u32 + i);
            self.ddirs.push(x);
        }
        for _ in 0..r32(&mut r)? {
            let (k, p, n) = (r32(&mut r)?, r32(&mut r)?, r32(&mut r)?);
            self.over.insert(k, (p, n));
        }
        Ok(())
    }
}

// ================================================================ building the base

struct Ent {
    name: u32,
    parent: u32,
    size: u32,
    /// Top bit: is a folder (then `size` is its temporary folder number).
    mtime: u32,
}
struct BDir {
    rec: u32,
    seq: u16,
    pseq: u16,
    prec: u32,
    name: u32,
}
pub struct BVol {
    info: Vol,
    ents: Vec<Ent>,
    dirs: Vec<BDir>,
    /// rec -> folder number + 1
    map: Vec<u32>,
}

#[derive(Default)]
pub struct Builder {
    blob: Vec<u8>,
    off: Vec<u32>,
    tab: Vec<u64>,
    big: Vec<u64>,
    pub vols: Vec<BVol>,
}

const DIRBIT: u32 = 0x8000_0000;

impl Builder {
    pub fn new() -> Self {
        Builder { off: vec![0], tab: vec![0; 1 << 16], ..Default::default() }
    }
    pub fn entries(&self) -> usize {
        self.vols.iter().map(|v| v.ents.len()).sum()
    }

    fn intern(&mut self, name: &[u8]) -> io::Result<u32> {
        if self.tab.is_empty() {
            return Err(os(ERROR_NOT_ENOUGH_MEMORY)); // growing it has failed before
        }
        let h = hash_name(name, 0);
        let mask = self.tab.len() - 1;
        let tag = h >> 32;
        let mut i = h as usize & mask;
        loop {
            let x = self.tab[i];
            if x == 0 {
                break;
            }
            if x >> 32 == tag {
                let id = (x as u32 - 1) as usize;
                if self.blob[self.off[id] as usize..self.off[id + 1] as usize] == *name {
                    return Ok(id as u32);
                }
            }
            i = (i + 1) & mask;
        }
        let id = self.off.len() as u32 - 1;
        if self.blob.len() as u64 + name.len() as u64 > u32::MAX as u64 {
            return Err(os(ERROR_FILE_TOO_LARGE));
        }
        room(&mut self.blob, name.len())?;
        room(&mut self.off, 1)?;
        self.blob.extend_from_slice(name);
        self.off.push(self.blob.len() as u32);
        self.tab[i] = tag << 32 | (id + 1) as u64;
        if self.off.len() * 4 > self.tab.len() * 3 {
            let n = self.tab.len() * 2;
            self.tab = Vec::new();
            let mut tab = filled(0u64, n)?;
            for id in 0..self.off.len() - 1 {
                let h = hash_name(&self.blob[self.off[id] as usize..self.off[id + 1] as usize], 0);
                let mut i = h as usize & (n - 1);
                while tab[i] != 0 {
                    i = (i + 1) & (n - 1);
                }
                tab[i] = h >> 32 << 32 | (id as u64 + 1);
            }
            self.tab = tab;
        }
        Ok(id)
    }

    /// Starts a new drive and returns its number.
    pub fn volume(&mut self, v: &VolInfo) -> io::Result<usize> {
        let name = self.intern(&[v.letter, b':'])?;
        let mut map = vec![0u32; 64];
        map[5] = 1;
        self.vols.push(BVol {
            info: Vol { letter: v.letter, external: v.external, serial: v.serial, journal: v.journal, usn: 0, root: 0 },
            ents: Vec::new(),
            dirs: vec![BDir { rec: 5, seq: 5, pseq: 0, prec: 0, name }],
            map,
        });
        Ok(self.vols.len() - 1)
    }
    pub fn set_usn(&mut self, vol: usize, journal: u64, usn: i64) {
        self.vols[vol].info.journal = journal;
        self.vols[vol].info.usn = usn;
    }

    pub fn add(&mut self, vol: usize, r: &Rec) -> io::Result<()> {
        let name = self.intern(r.name)?;
        let v = &mut self.vols[vol];
        room(&mut v.ents, 1)?;
        let (size, mut mtime) = if r.flags & R_DIR != 0 {
            let i = r.rec as usize;
            if i >= v.map.len() {
                let more = i - v.map.len() + 1;
                room(&mut v.map, more)?;
                v.map.resize(i + 1, 0);
            }
            room(&mut v.dirs, 1)?;
            v.dirs.push(BDir { rec: r.rec, seq: r.seq, pseq: r.pseq, prec: r.prec, name });
            v.map[i] = v.dirs.len() as u32;
            (v.dirs.len() as u32 - 1, r.mtime | DIRBIT)
        } else if r.size < BIG as u64 {
            (r.size as u32, r.mtime)
        } else {
            self.big.push(r.size);
            (BIG + self.big.len() as u32 - 1, r.mtime)
        };
        if r.flags & R_DIR == 0 {
            mtime &= !DIRBIT;
        }
        v.ents.push(Ent { name, parent: r.prec, size, mtime });
        Ok(())
    }

    /// Copies the chosen drives from the index in use, overlay included.
    pub fn add_index(&mut self, x: &Index, keep: impl Fn(&Vol) -> bool) -> io::Result<()> {
        let b = x.base.dirs();
        let mut slot = vec![usize::MAX; x.vols.len()];
        for (i, v) in x.vols.iter().enumerate().filter(|(_, v)| keep(v)) {
            slot[i] = self.volume(&VolInfo { letter: v.letter, external: v.external, serial: v.serial, ..Default::default() })?;
            self.set_usn(slot[i], v.journal, x.saved_usn(i));
        }
        // The folders of a drive lie together in the base, so the positions of the roots tell the drive.
        let vol_of = |d: u32| -> usize {
            if d as usize >= b {
                return x.ddirs[d as usize - b].vol as usize;
            }
            x.base.vols.partition_point(|v| v.root <= d) - 1
        };
        let push = |this: &mut Builder, id: u32, name: &[u8]| -> io::Result<()> {
            let (p, d) = (x.parent(id), x.dir_of(id));
            let vol = slot[vol_of(p)];
            if vol == usize::MAX {
                return Ok(());
            }
            let (prec, pseq) = x.dir_frn(p);
            let (flags, (rec, seq)) = if d == NONE { (0, (0, 0)) } else { (R_DIR, x.dir_frn(d)) };
            this.add(vol, &Rec { flags, rec, seq, prec, pseq, size: x.size(id), mtime: x.mtime(id), name })
        };
        for i in 0..x.base.names() {
            for e in x.base.start[i]..x.base.start[i + 1] {
                if x.alive(e) {
                    push(self, e, x.base.name(i))?;
                }
            }
        }
        for id in x.delta_ids() {
            push(self, id, x.name(id))?;
        }
        Ok(())
    }

    fn tmp_name(&self, id: u32) -> &[u8] {
        &self.blob[self.off[id as usize] as usize..self.off[id as usize + 1] as usize]
    }

    /// Sorts everything and writes the index file.
    pub fn finish(mut self, path: &Path, gen: u64) -> io::Result<()> {
        self.tab = Vec::new();
        self.vols.sort_by_key(|v| v.info.letter);
        let names = self.off.len() - 1;

        // 1. Order of the names.
        let mut keys: Vec<(u64, u32)> = listed((0..names as u32).map(|i| (key8(self.tmp_name(i)), i)))?;
        par_sort(&mut keys, 2, &|a, b| a.0.cmp(&b.0).then_with(|| cmp_names(self.tmp_name(a.1), self.tmp_name(b.1))));
        let mut rank = filled(0u32, names)?;
        for (r, k) in keys.iter().enumerate() {
            rank[k.1 as usize] = r as u32;
        }
        let order: Vec<u32> = listed(keys.iter().map(|k| k.1))?;
        drop(keys);

        // 2. Folders: numbered again along the tree, children in name order. Orphans are left out.
        let mut dfinal: Vec<Vec<u32>> = Vec::new();
        let mut dirs: Vec<(u32, u32, u32, u16)> = Vec::new(); // parent, name, rec, seq
        let mut maps: Vec<[u32; 2]> = Vec::new();
        let mut vh = Vec::new();
        for v in &self.vols {
            let mut kids: Vec<(u32, u32, u32)> = Vec::new();
            room(&mut kids, v.dirs.len())?;
            room(&mut dirs, v.dirs.len())?;
            room(&mut maps, v.dirs.len())?;
            for (i, d) in v.dirs.iter().enumerate().skip(1) {
                let p = v.map.get(d.prec as usize).copied().unwrap_or(0);
                // If a record came twice, only the newest counts.
                if p == 0 || v.map[d.rec as usize] != i as u32 + 1 {
                    continue;
                }
                if p != 1 && v.dirs[p as usize - 1].seq != d.pseq {
                    continue;
                }
                kids.push((p - 1, rank[d.name as usize], i as u32));
            }
            kids.sort_unstable();
            let mut fin = filled(NONE, v.dirs.len())?;
            let root = dirs.len() as u32;
            let mut stack = vec![(0u32, NONE)];
            while let Some((t, parent)) = stack.pop() {
                let d = &v.dirs[t as usize];
                let id = dirs.len() as u32;
                fin[t as usize] = id;
                dirs.push((parent, rank[d.name as usize], d.rec, d.seq));
                let a = kids.partition_point(|k| k.0 < t);
                let z = a + kids[a..].partition_point(|k| k.0 == t);
                stack.extend(kids[a..z].iter().rev().map(|k| (k.2, id)));
            }
            let at = maps.len() as u32;
            maps.extend(dirs[root as usize..].iter().enumerate().map(|(i, d)| [d.2, root + i as u32]));
            maps[at as usize..].sort_unstable();
            vh.push(VolHdr {
                letter: v.info.letter as u32,
                external: v.info.external as u32,
                serial: v.info.serial,
                journal: v.info.journal,
                usn: v.info.usn,
                map_at: at,
                map_len: maps.len() as u32 - at,
                root,
                _pad: 0,
            });
            dfinal.push(fin);
        }

        // 3. Entries: counting sort by name, and by parent folder within a name.
        let mut start = filled(0u32, names + 1)?;
        let mut all: Vec<Ent> = Vec::new();
        let vols = std::mem::take(&mut self.vols);
        let single = vols.len() == 1;
        for (v, fin) in vols.into_iter().zip(&dfinal) {
            let BVol { mut ents, map, .. } = v;
            ents.retain_mut(|e| {
                let p = map.get(e.parent as usize).copied().unwrap_or(0);
                if p == 0 || fin[p as usize - 1] == NONE {
                    return false;
                }
                e.parent = fin[p as usize - 1];
                if e.mtime & DIRBIT != 0 {
                    e.size = fin[e.size as usize];
                    if e.size == NONE {
                        return false;
                    }
                }
                e.name = rank[e.name as usize];
                start[e.name as usize] += 1;
                true
            });
            if single {
                all = ents;
            } else {
                room(&mut all, ents.len())?;
                all.append(&mut ents);
            }
        }
        drop(dfinal);
        drop(rank);
        let n = all.len();
        let mut sum = 0;
        for s in start.iter_mut() {
            sum += *s;
            *s = sum;
        }
        let mut ord = filled(0u32, n)?;
        for (i, e) in all.iter().enumerate().rev() {
            let s = &mut start[e.name as usize];
            *s -= 1;
            ord[*s as usize] = i as u32;
        }
        for i in 0..names {
            let (a, b) = (start[i] as usize, start[i + 1] as usize);
            if b - a > 1 {
                ord[a..b].sort_unstable_by_key(|x| all[*x as usize].parent);
            }
        }

        // 4. Big sizes: sorted, so that their codes compare like the sizes.
        let mut bo: Vec<u32> = (0..self.big.len() as u32).collect();
        bo.sort_by_key(|i| self.big[*i as usize]);
        let mut brank = vec![0u32; bo.len()];
        for (r, i) in bo.iter().enumerate() {
            brank[*i as usize] = r as u32;
        }

        // 5. Write the file.
        let f = File::create(path)?;
        let mut o = Out { w: io::BufWriter::with_capacity(1 << 20, f), at: 0, sect: [[0; 2]; SECT] };
        o.raw(&vec![0u8; size_of::<Header>()])?;
        let mut hist = [0u32; 256];
        let (mut fblob, mut foff, mut fid) = (vec![0u8], vec![1u32], Vec::<u32>::new());
        let mut off: Vec<u32> = Vec::new();
        room(&mut off, names + 1)?;
        let mut at = 1u64;
        o.begin(0)?;
        o.raw(&[0])?;
        for (r, t) in order.iter().enumerate() {
            let s = self.tmp_name(*t);
            off.push(at as u32);
            at += s.len() as u64 + 1;
            let mut ascii = 0u8;
            for c in s {
                hist[c.to_ascii_lowercase() as usize] += 1;
                ascii |= c;
            }
            if ascii >= 0x80 {
                room(&mut fblob, s.len() * 4 + 1)?;
                fold_into(s, &mut fblob);
                fblob.push(0);
                foff.push(fblob.len() as u32);
                fid.push(r as u32);
            }
            o.raw(s)?;
            o.raw(&[0])?;
        }
        off.push(at as u32);
        if at > u32::MAX as u64 - PAD as u64 {
            return Err(os(ERROR_FILE_TOO_LARGE));
        }
        o.raw(&[0u8; PAD])?;
        o.end(0);
        self.blob = Vec::new();
        drop(order);
        fblob.extend_from_slice(&[0u8; PAD]);

        o.put(1, &off)?;
        o.put(2, &start)?;
        let col = |o: &mut Out, i: usize, f: &dyn Fn(&Ent) -> u32| -> io::Result<()> {
            o.begin(i)?;
            let mut b = Vec::with_capacity(16384);
            for c in ord.chunks(16384) {
                b.clear();
                b.extend(c.iter().map(|x| f(&all[*x as usize])));
                o.raw(bytes(&b))?;
            }
            o.end(i);
            Ok(())
        };
        col(&mut o, 3, &|e| e.parent)?;
        col(&mut o, 4, &|e| if e.mtime & DIRBIT == 0 && e.size >= BIG { BIG + brank[(e.size - BIG) as usize] } else { e.size })?;
        col(&mut o, 5, &|e| e.mtime & !DIRBIT)?;
        let mut bits = vec![0u64; n.div_ceil(64)];
        for (i, x) in ord.iter().enumerate() {
            bits[i / 64] |= ((all[*x as usize].mtime >> 31) as u64) << (i % 64);
        }
        o.put(6, &bits)?;
        o.put(7, &bo.iter().map(|i| self.big[*i as usize]).collect::<Vec<u64>>())?;
        o.put(8, &fblob)?;
        o.put(9, &foff)?;
        o.put(10, &fid)?;
        o.put(11, &dirs.iter().map(|d| d.0).collect::<Vec<u32>>())?;
        o.put(12, &dirs.iter().map(|d| d.1).collect::<Vec<u32>>())?;
        o.put(13, &dirs.iter().map(|d| d.2).collect::<Vec<u32>>())?;
        o.put(14, &dirs.iter().map(|d| d.3).collect::<Vec<u16>>())?;
        o.put(15, &maps)?;

        let f = o.w.into_inner().map_err(|e| e.into_error())?;
        seal(f, gen, o.at, o.sect, &vh, hist)
    }
}

/// Lowercase with accents kept, which is how Windows decides that two names are the same.
fn lower(name: &[u8]) -> Vec<u8> {
    if name.is_ascii() { name.to_ascii_lowercase() } else { String::from_utf8_lossy(name).to_lowercase().into_bytes() }
}

/// The header is written last: after a power cut in between, the file is invalid and gets discarded, never used by mistake.
fn seal(mut f: File, gen: u64, len: u64, sect: [[u64; 2]; SECT], vh: &[VolHdr], hist: [u32; 256]) -> io::Result<()> {
    let mut h: Header = unsafe { std::mem::zeroed() };
    h.magic = MAGIC;
    h.gen = gen;
    h.file_len = len;
    h.sect = sect;
    h.nvol = vh.len() as u32;
    h.vols[..vh.len()].copy_from_slice(vh);
    h.hist = hist;
    f.sync_data()?;
    f.seek(SeekFrom::Start(0))?;
    f.write_all(bytes(std::slice::from_ref(&h)))?;
    f.sync_data()
}

/// Writes one after the other into its own region of the file, so many columns can grow side by side with small buffers.
struct Col<'a> {
    f: &'a File,
    at: u64,
    buf: Vec<u8>,
}
impl Col<'_> {
    fn raw(&mut self, b: &[u8]) -> io::Result<()> {
        self.buf.extend_from_slice(b);
        if self.buf.len() >= 256 << 10 {
            self.flush()?;
        }
        Ok(())
    }
    fn put<T: Copy>(&mut self, v: T) -> io::Result<()> {
        self.raw(bytes(std::slice::from_ref(&v)))
    }
    fn flush(&mut self) -> io::Result<()> {
        use std::os::windows::fs::FileExt;
        let mut b = &self.buf[..];
        while !b.is_empty() {
            let n = self.f.seek_write(b, self.at)?;
            self.at += n as u64;
            b = &b[n..];
        }
        self.buf.clear();
        Ok(())
    }
}

/// Merges the overlay into the base, as two sorted sequences. Only the folder table is held in RAM;
/// every other column streams from the old file to the new one.
pub fn merge(x: &Index, path: &Path, gen: u64) -> io::Result<()> {
    let b = &x.base;
    let nd = x.dirs();

    // 1. Folders that exist and lead to a root, numbered again along the tree.
    let mut live = vec![false; nd];
    for (i, w) in b.isdir.iter().enumerate() {
        let mut w = w & !x.tomb[i];
        while w != 0 {
            live[b.size[i * 64 + w.trailing_zeros() as usize] as usize] = true;
            w &= w - 1;
        }
    }
    x.dents.iter().filter(|d| d.alive && d.dir != NONE).for_each(|d| live[d.dir as usize] = true);
    x.vols.iter().for_each(|v| live[v.root as usize] = true);
    let order: Vec<u32> = match x.dir_ranks() {
        None => (0..nd as u32).collect(),
        Some(r) => {
            let mut o = vec![0u32; nd];
            r.iter().enumerate().for_each(|(d, k)| o[*k as usize] = d as u32);
            o
        }
    };
    let mut id = vec![NONE; nd];
    let mut count = 0u32;
    for d in &order {
        let p = x.dir(*d).0;
        if live[*d as usize] && (p == NONE || id[p as usize] != NONE) {
            id[*d as usize] = count;
            count += 1;
        }
    }
    drop(live);

    // 2. The new entries in name order.
    let mut add: Vec<u32> = x
        .delta_ids()
        .filter(|i| id[x.parent(*i) as usize] != NONE && (!x.is_dir(*i) || id[x.dir_of(*i) as usize] != NONE))
        .collect();
    add.sort_unstable_by(|p, q| x.delta_at(*p).cmp(&x.delta_at(*q)).then_with(|| cmp_names(x.name(*p), x.name(*q))));
    let roots: Vec<u32> = b.vols.iter().map(|v| b.dname[v.root as usize]).collect();
    let keep = |e: usize| {
        x.tomb[e / 64] >> (e % 64) & 1 == 0 && id[b.parent[e] as usize] != NONE && (!b.is_dir(e) || id[b.size[e] as usize] != NONE)
    };

    // Walks both sequences side by side; calls f(name, old name id or NONE, range in `add`).
    let walk = |f: &mut dyn FnMut(&[u8], usize, std::ops::Range<usize>) -> io::Result<()>| -> io::Result<()> {
        let mut k = 0;
        let same = |k: usize, n: &[u8]| {
            let mut z = k;
            while z < add.len() && x.name(add[z]) == n {
                z += 1;
            }
            z
        };
        for i in 0..b.names() {
            // `at` of a new entry is the position right after the entries of the same name in the base.
            while k < add.len() && x.delta_at(add[k]) <= b.start[i] {
                let n = x.name(add[k]);
                if b.start[i] == x.delta_at(add[k]) && cmp_names(n, b.name(i)).is_ge() {
                    break;
                }
                let z = same(k, n);
                f(n, NONE as usize, k..z)?;
                k = z;
            }
            let z = if k < add.len() && x.delta_at(add[k]) <= b.start[i + 1] { same(k, b.name(i)) } else { k };
            f(b.name(i), i, k..z)?;
            k = z;
        }
        while k < add.len() {
            let z = same(k, x.name(add[k]));
            f(x.name(add[k]), NONE as usize, k..z)?;
            k = z;
        }
        Ok(())
    };
    let range = |i: usize| if i == NONE as usize { 0..0 } else { b.start[i] as usize..b.start[i + 1] as usize };

    // 3. Count first, to know where each column goes.
    let (mut names, mut text, mut n, mut big) = (0usize, 1u64, 0usize, Vec::<u64>::new());
    walk(&mut |s, i, d| {
        let mut c = d.len();
        for e in range(i).filter(|e| keep(*e)) {
            c += 1;
            if !b.is_dir(e) && b.size[e] >= BIG {
                big.push(b.dec_size(b.size[e]));
            }
        }
        big.extend(d.map(|k| x.size(add[k])).filter(|s| *s >= BIG as u64));
        if c > 0 || roots.contains(&(i as u32)) {
            names += 1;
            text += s.len() as u64 + 1;
            n += c;
        }
        Ok(())
    })?;
    if text + PAD as u64 > u32::MAX as u64 || n >= DELTA as usize {
        return Err(os(ERROR_FILE_TOO_LARGE));
    }
    big.sort_unstable();
    let enc = |s: u64| if s < BIG as u64 { s as u32 } else { BIG + big.partition_point(|b| *b < s) as u32 };

    let f = File::create(path)?;
    let mut sect = [[0u64; 2]; SECT];
    let mut end = size_of::<Header>() as u64;
    let mut place = |i: usize, len: u64| {
        let at = end.next_multiple_of(64);
        sect[i] = [at, len];
        end = at + len;
        Col { f: &f, at, buf: Vec::with_capacity(260 << 10) }
    };
    let mut blob = place(0, text + PAD as u64);
    let mut off = place(1, (names as u64 + 1) * 4);
    let mut start = place(2, (names as u64 + 1) * 4);
    let mut parent = place(3, n as u64 * 4);
    let mut size = place(4, n as u64 * 4);
    let mut mtime = place(5, n as u64 * 4);
    let mut isdir = vec![0u64; n.div_ceil(64)];

    // 4. Merge and write.
    let mut hist = [0u32; 256];
    let (mut fblob, mut foff, mut fid) = (vec![0u8], vec![1u32], Vec::<u32>::new());
    let mut dname = vec![0u32; count as usize];
    let (mut u, mut at, mut e) = (0u32, 1u32, 0u32);
    let mut row: Vec<(u32, u32, u32, bool)> = Vec::new();
    blob.raw(&[0])?;
    walk(&mut |s, i, d| {
        row.clear();
        for e in range(i).filter(|e| keep(*e)) {
            let dir = b.is_dir(e);
            let z = if dir { id[b.size[e] as usize] } else { enc(b.dec_size(b.size[e])) };
            row.push((id[b.parent[e] as usize], z, b.mtime[e], dir));
        }
        for k in d {
            let (g, dir) = (add[k], x.dir_of(add[k]));
            let z = if dir != NONE { id[dir as usize] } else { enc(x.size(g)) };
            row.push((id[x.parent(g) as usize], z, x.mtime(g), dir != NONE));
        }
        let root = roots.iter().position(|r| *r == i as u32);
        if row.is_empty() && root.is_none() {
            return Ok(());
        }
        if let Some(v) = root {
            dname[id[x.vols[v].root as usize] as usize] = u;
        }
        if !row.windows(2).all(|w| w[0].0 <= w[1].0) {
            row.sort_unstable();
        }
        off.put(at)?;
        start.put(e)?;
        for (p, z, t, dir) in &row {
            parent.put(*p)?;
            size.put(*z)?;
            mtime.put(*t)?;
            if *dir {
                dname[*z as usize] = u;
                isdir[e as usize / 64] |= 1 << (e % 64);
            }
            e += 1;
        }
        let mut or = 0u8;
        for c in s {
            hist[c.to_ascii_lowercase() as usize] += 1;
            or |= c;
        }
        if or >= 0x80 {
            room(&mut fblob, s.len() * 4 + 1)?;
            fold_into(s, &mut fblob);
            fblob.push(0);
            foff.push(fblob.len() as u32);
            fid.push(u);
        }
        blob.raw(s)?;
        blob.raw(&[0])?;
        at += s.len() as u32 + 1;
        u += 1;
        Ok(())
    })?;
    off.put(at)?;
    start.put(e)?;
    blob.raw(&[0u8; PAD])?;
    for mut c in [blob, off, start, parent, size, mtime] {
        c.flush()?;
    }
    fblob.extend_from_slice(&[0u8; PAD]);

    // 5. The folder table and the rest.
    let (mut dp, mut dr, mut dq) = (Vec::with_capacity(count as usize), Vec::with_capacity(count as usize), Vec::with_capacity(count as usize));
    for d in order.iter().filter(|d| id[**d as usize] != NONE) {
        let p = x.dir(*d).0;
        dp.push(if p == NONE { NONE } else { id[p as usize] });
        let (r, q) = x.dir_frn(*d);
        dr.push(r);
        dq.push(q);
    }
    let mut vh: Vec<VolHdr> = Vec::new();
    let mut map: Vec<[u32; 2]> = Vec::with_capacity(count as usize);
    for (i, v) in x.vols.iter().enumerate() {
        let root = id[v.root as usize];
        let last = x.vols.get(i + 1).map_or(count, |v| id[v.root as usize]);
        let at = map.len();
        map.extend((root..last).map(|d| [dr[d as usize], d]));
        map[at..].sort_unstable();
        vh.push(VolHdr {
            letter: v.letter as u32,
            external: v.external as u32,
            serial: v.serial,
            journal: v.journal,
            usn: x.saved_usn(i),
            map_at: at as u32,
            map_len: (map.len() - at) as u32,
            root,
            _pad: 0,
        });
    }
    let mut put = |i: usize, v: &[u8]| -> io::Result<()> {
        let mut c = place(i, v.len() as u64);
        v.chunks(256 << 10).try_for_each(|b| c.raw(b))?;
        c.flush()
    };
    put(6, bytes(&isdir))?;
    put(7, bytes(&big))?;
    put(8, &fblob)?;
    put(9, bytes(&foff))?;
    put(10, bytes(&fid))?;
    put(11, bytes(&dp))?;
    put(12, bytes(&dname))?;
    put(13, bytes(&dr))?;
    put(14, bytes(&dq))?;
    put(15, bytes(&map))?;
    seal(f, gen, end, sect, &vh, hist)
}

struct Out {
    w: io::BufWriter<File>,
    at: u64,
    sect: [[u64; 2]; SECT],
}
impl Out {
    fn raw(&mut self, b: &[u8]) -> io::Result<()> {
        self.at += b.len() as u64;
        self.w.write_all(b)
    }
    fn begin(&mut self, i: usize) -> io::Result<()> {
        let pad = self.at.next_multiple_of(64) - self.at;
        self.raw(&[0u8; 64][..pad as usize])?;
        self.sect[i][0] = self.at;
        Ok(())
    }
    fn end(&mut self, i: usize) {
        self.sect[i][1] = self.at - self.sect[i][0];
    }
    fn put<T: Copy>(&mut self, i: usize, v: &[T]) -> io::Result<()> {
        self.begin(i)?;
        self.raw(bytes(v))?;
        self.end(i);
        Ok(())
    }
}

/// Only for plain numbers and `Header`, which has no gaps.
fn bytes<T: Copy>(v: &[T]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, size_of_val(v)) }
}

/// Splits at the median and sorts the halves on two threads; needs no extra memory.
pub fn par_sort<T: Send, F: Fn(&T, &T) -> std::cmp::Ordering + Sync>(v: &mut [T], depth: u32, f: &F) {
    if depth == 0 || v.len() < 50_000 {
        v.sort_unstable_by(f);
        return;
    }
    let m = v.len() / 2;
    v.select_nth_unstable_by(m, f);
    let (a, b) = v.split_at_mut(m);
    std::thread::scope(|s| {
        s.spawn(|| {
            calm();
            par_sort(a, depth - 1, f)
        });
        par_sort(b, depth - 1, f);
    });
}
