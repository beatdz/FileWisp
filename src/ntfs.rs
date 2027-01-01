//! Reads NTFS directly: scans the whole $MFT and follows the USN journal. Needs administrator rights.
//! Data on disk is not trusted: every access is bounds-checked.

use crate::proto::*;
use crate::util::*;
use std::collections::HashMap;
use std::ffi::c_void;
use std::io::{self, Write};
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::*;

type Res<T> = io::Result<T>;

fn fixed(letter: u8) -> bool {
    let root = WStr::new(&format!("{}:\\", letter as char));
    unsafe { GetDriveTypeW(root.p()) == 3 } // DRIVE_FIXED
}

fn open_volume(letter: u8, flags: FILE_FLAGS_AND_ATTRIBUTES) -> Res<Handle> {
    // Clients name the drive, so the limit to fixed drives has to hold here and not just in the list.
    if !fixed(letter) {
        return Err(os(ERROR_INVALID_DRIVE));
    }
    let path = WStr::new(&format!(r"\\.\{}:", letter as char));
    win(unsafe {
        CreateFileW(path.p(), GENERIC_READ.0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, flags, None)
    })
    .map(Handle)
}

fn ioctl<I, O: Default>(h: &Handle, code: u32, input: Option<&I>) -> Res<O> {
    let mut out = O::default();
    let mut n = 0;
    win(unsafe {
        DeviceIoControl(
            h.0,
            code,
            input.map(|i| i as *const I as *const c_void),
            input.map_or(0, |_| size_of::<I>() as u32),
            Some(&mut out as *mut O as *mut c_void),
            size_of::<O>() as u32,
            Some(&mut n),
            None,
        )
    })?;
    Ok(out)
}

/// The state of the change journal. `make`: turn it on if the drive has none. Without one all numbers are 0.
fn journal(h: &Handle, make: bool) -> Res<USN_JOURNAL_DATA_V0> {
    match ioctl::<(), _>(h, FSCTL_QUERY_USN_JOURNAL, None) {
        Err(e) if e.raw_os_error() == Some(ERROR_JOURNAL_NOT_ACTIVE.0 as i32) => {
            let c = CREATE_USN_JOURNAL_DATA { MaximumSize: 32 << 20, AllocationDelta: 8 << 20 };
            let mut n = 0;
            let made = make
                && unsafe {
                    DeviceIoControl(
                        h.0,
                        FSCTL_CREATE_USN_JOURNAL,
                        Some(&c as *const _ as *const c_void),
                        size_of_val(&c) as u32,
                        None,
                        0,
                        Some(&mut n),
                        None,
                    )
                }
                .is_ok();
            if made { ioctl::<(), _>(h, FSCTL_QUERY_USN_JOURNAL, None) } else { Ok(Default::default()) }
        }
        r => r,
    }
}

/// Cluster and record sizes go into every later calculation, so they are checked once here.
fn geometry(h: &Handle) -> Res<NTFS_VOLUME_DATA_BUFFER> {
    let d: NTFS_VOLUME_DATA_BUFFER = ioctl::<(), _>(h, FSCTL_GET_NTFS_VOLUME_DATA, None)?;
    let (c, r) = (d.BytesPerCluster, d.BytesPerFileRecordSegment);
    if !c.is_power_of_two() || !r.is_power_of_two() || !(512..=2 << 20).contains(&c) || !(512..=65536).contains(&r) {
        return Err(os(ERROR_UNRECOGNIZED_VOLUME));
    }
    Ok(d)
}

/// Everything that is not surely built into the PC: USB and Thunderbolt drives, mounted images, encrypted
/// containers. Those are only opened for a moment at a time, so that they can be ejected or locked, and nothing
/// is ever written to them.
fn is_external(h: &Handle, letter: u8) -> bool {
    #[repr(C)]
    struct Out([u8; 1024]);
    impl Default for Out {
        fn default() -> Self {
            Out([0; 1024])
        }
    }
    if system_drive() == letter {
        return false;
    }
    let q = [0u32; 3]; // StorageDeviceProperty, PropertyStandardQuery
    let Ok(o) = ioctl::<_, Out>(h, IOCTL_STORAGE_QUERY_PROPERTY, Some(&q)) else { return true };
    let bus = STORAGE_BUS_TYPE(u32_at(&o.0, 28) as i32);
    let inside = [BusTypeScsi, BusTypeAta, BusTypeRAID, BusTypeSas, BusTypeSata, BusTypeSpaces, BusTypeNvme, BusTypeSCM, BusTypeUfs];
    // A Thunderbolt or eSATA drive looks like an internal one, except that it may be unplugged while running.
    !inside.contains(&bus) || ioctl::<(), STORAGE_HOTPLUG_INFO>(h, IOCTL_STORAGE_GET_HOTPLUG_INFO, None).is_ok_and(|i| i.DeviceHotplug != 0)
}

pub fn volume_info(letter: u8) -> Res<VolInfo> {
    let h = open_volume(letter, FILE_FLAGS_AND_ATTRIBUTES(0))?;
    let d = geometry(&h)?;
    let external = is_external(&h, letter);
    let j = journal(&h, !external)?;
    Ok(VolInfo {
        letter,
        serial: d.VolumeSerialNumber as u64,
        journal: j.UsnJournalID,
        first_usn: j.FirstUsn.max(j.LowestValidUsn),
        next_usn: j.NextUsn,
        records: d.MftValidDataLength as u64 / d.BytesPerFileRecordSegment as u64,
        external,
    })
}

/// Every fixed NTFS drive that has a letter.
pub fn list_volumes() -> Vec<VolInfo> {
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask >> i & 1 == 1)
        .filter_map(|i| {
            let letter = b'A' + i;
            let root = WStr::new(&format!("{}:\\", letter as char));
            let mut fs = [0u16; 16];
            if !fixed(letter) {
                return None;
            }
            unsafe {
                GetVolumeInformationW(root.p(), None, None, None, None, Some(&mut fs)).ok()?;
            }
            if fs[..5] != [b'N' as u16, b'T' as u16, b'F' as u16, b'S' as u16, 0] {
                return None;
            }
            volume_info(letter).ok()
        })
        .collect()
}

// ---------------------------------------------------------------- MFT records

#[derive(Clone, Copy)]
struct Run {
    vcn: u64,
    lcn: u64,
    len: u64,
}

#[derive(Default)]
enum AttrList {
    #[default]
    None,
    Resident(Vec<u8>),
    Runs(Vec<Run>, u64),
}

#[derive(Default)]
struct Parsed {
    rec: u32,
    seq: u16,
    dir: bool,
    base: u64,
    mtime: u32,
    size: Option<u64>,
    /// (parent, position in `wide`, length)
    names: Vec<(u64, u32, u32)>,
    wide: Vec<u16>,
    list: AttrList,
}

impl Parsed {
    fn clear(&mut self) {
        self.names.clear();
        self.wide.clear();
        self.size = None;
        self.mtime = 0;
        self.list = AttrList::None;
    }
    fn name(&self, i: usize) -> &[u16] {
        let (_, at, n) = self.names[i];
        &self.wide[at as usize..(at + n) as usize]
    }
}

/// NTFS keeps the last 2 bytes of each sector in the "update sequence array"; puts them back.
fn fixup(b: &mut [u8]) -> bool {
    let (off, cnt) = (u16_at(b, 4) as usize, u16_at(b, 6) as usize);
    if cnt < 2 || off + cnt * 2 > b.len() {
        return false;
    }
    let stride = b.len() / (cnt - 1);
    if stride < 256 {
        return false;
    }
    let usn = [b[off], b[off + 1]];
    for i in 1..cnt {
        let end = i * stride;
        if b[end - 2..end] != usn {
            return false; // half-written
        }
        b[end - 2] = b[off + i * 2];
        b[end - 1] = b[off + i * 2 + 1];
    }
    true
}

/// No NTFS volume has this many clusters. Keeps `cluster number * cluster size` far from overflowing.
const FAR: u64 = 1 << 40;

fn parse_runs(b: &[u8], mut vcn: u64, out: &mut Vec<Run>) {
    let (mut i, mut lcn) = (0usize, 0i64);
    while i < b.len() && b[i] != 0 {
        let (ln, on) = ((b[i] & 15) as usize, (b[i] >> 4) as usize);
        if ln == 0 || ln > 8 || on > 8 || i + 1 + ln + on > b.len() {
            return;
        }
        let mut len = 0u64;
        for k in 0..ln {
            len |= (b[i + 1 + k] as u64) << (8 * k);
        }
        if len >= FAR || vcn >= FAR {
            return;
        }
        if on > 0 {
            let mut d = 0i64;
            for k in 0..on {
                d |= (b[i + 1 + ln + k] as i64) << (8 * k);
            }
            let sh = 64 - 8 * on as u32;
            lcn = lcn.wrapping_add(d << sh >> sh);
            if !(0..FAR as i64).contains(&lcn) {
                return;
            }
            if len > 0 {
                out.push(Run { vcn, lcn: lcn as u64, len });
            }
        }
        vcn += len;
        i += 1 + ln + on;
    }
}

/// Takes apart a record that has been through `fixup`. `false` if unused or broken.
fn parse(b: &[u8], rec: u32, p: &mut Parsed) -> bool {
    p.clear();
    if b.len() < 48 || &b[..4] != b"FILE" {
        return false;
    }
    let flags = u16_at(b, 0x16);
    if flags & 1 == 0 {
        return false;
    }
    p.rec = rec;
    p.seq = u16_at(b, 0x10);
    p.dir = flags & 2 != 0;
    p.base = u64_at(b, 0x20);
    let used = (u32_at(b, 0x18) as usize).min(b.len());
    let mut at = u16_at(b, 0x14) as usize;
    while at + 24 <= used {
        let ty = u32_at(b, at);
        let len = u32_at(b, at + 4) as usize;
        if ty == 0xFFFF_FFFF || len < 24 || len > used - at {
            break;
        }
        let a = &b[at..at + len];
        at += len;
        let (nonres, nlen) = (a[8] != 0, a[9]);
        let body = || -> &[u8] {
            let (n, o) = (u32_at(a, 16) as usize, u16_at(a, 20) as usize);
            a.get(o..o.saturating_add(n)).unwrap_or(&[])
        };
        match ty {
            0x10 if !nonres => p.mtime = ft_to_secs(u64_at(body(), 8)),
            0x20 => {
                p.list = if nonres {
                    let mut r = Vec::new();
                    parse_runs(a.get(u16_at(a, 32) as usize..).unwrap_or(&[]), u64_at(a, 16), &mut r);
                    AttrList::Runs(r, u64_at(a, 48))
                } else {
                    AttrList::Resident(body().to_vec())
                }
            }
            0x30 if !nonres => {
                let c = body();
                if c.len() < 66 || c[65] == 2 {
                    continue; // 2 = the short 8.3 name, not wanted
                }
                let n = c[64] as usize;
                if let Some(s) = c.get(66..66 + n * 2) {
                    p.names.push((u64_at(c, 0), p.wide.len() as u32, n as u32));
                    p.wide.extend(s.chunks_exact(2).map(|x| u16::from_le_bytes([x[0], x[1]])));
                }
            }
            0x80 if nlen == 0 => {
                if !nonres {
                    p.size = Some(u32_at(a, 16) as u64);
                } else if u64_at(a, 16) == 0 {
                    p.size = Some(u64_at(a, 48));
                }
            }
            _ => {}
        }
    }
    true
}

const REC_MASK: u64 = 0xFFFF_FFFF_FFFF;
const ROOT: u32 = 5;

fn emit(out: &mut Vec<u8>, flags: u8, rec: u32, seq: u16, parent: u64, size: u64, mtime: u32, name: &[u16]) {
    let prec = (parent & REC_MASK) as u32;
    if prec != ROOT && prec < 16 {
        return; // system files inside $Extend
    }
    let r = Rec { flags, rec, seq, prec, pseq: (parent >> 48) as u16, size, mtime, name: &[] };
    r.encode_with(out, |o| wtf8_push(o, name));
}

// ---------------------------------------------------------------- full scan

/// Memory aligned to 4 KB, which FILE_FLAG_NO_BUFFERING needs.
struct Aligned(Vec<u8>, usize);
impl Aligned {
    fn new(n: usize) -> Self {
        let v = vec![0u8; n + 4096];
        let o = v.as_ptr().align_offset(4096);
        Aligned(v, o)
    }
    fn get(&mut self, n: usize) -> &mut [u8] {
        &mut self.0[self.1..self.1 + n]
    }
}

fn read_at(h: &Handle, off: u64, buf: &mut [u8]) -> Res<()> {
    let mut n = 0;
    win(unsafe { SetFilePointerEx(h.0, off as i64, None, FILE_BEGIN) })?;
    win(unsafe { ReadFile(h.0, Some(&mut buf[..]), Some(&mut n), None) })?;
    if n as usize != buf.len() {
        return Err(os(ERROR_HANDLE_EOF));
    }
    Ok(())
}

struct Mft {
    h: Handle,
    cluster: u64,
    rec: usize,
    runs: Vec<Run>,
    len: u64,
}

impl Mft {
    fn open(letter: u8) -> Res<Mft> {
        let h = open_volume(letter, FILE_FLAG_NO_BUFFERING | FILE_FLAG_SEQUENTIAL_SCAN)?;
        let d = geometry(&h)?;
        Mft::new(h, d.BytesPerCluster as u64, d.BytesPerFileRecordSegment as usize, d.MftStartLcn as u64, d.MftValidDataLength as u64)
    }
    fn new(h: Handle, cluster: u64, rec: usize, lcn: u64, len: u64) -> Res<Mft> {
        let start = Run { vcn: 0, lcn, len: (rec as u64 * 16).div_ceil(cluster) };
        let mut m = Mft { h, cluster, rec, runs: vec![start], len };
        // Record 0 describes $MFT itself: get the list of pieces it is scattered in.
        let (mut runs, mut extra) = (Vec::new(), Vec::new());
        m.data_runs(0, &mut runs, &mut extra)?;
        if runs.is_empty() {
            return Err(os(ERROR_DISK_CORRUPT));
        }
        m.runs = runs;
        extra.sort_unstable();
        extra.dedup();
        for r in extra {
            let (mut more, mut skip) = (Vec::new(), Vec::new());
            m.data_runs(r, &mut more, &mut skip)?;
            m.runs.extend(more);
            m.runs.sort_by_key(|r| r.vcn);
        }
        Ok(m)
    }

    fn data_runs(&self, rec: u32, runs: &mut Vec<Run>, extra: &mut Vec<u32>) -> Res<()> {
        // NO_BUFFERING wants whole sectors, so read the whole cluster around the record. No more than that:
        // with small clusters the next one may already be outside $MFT.
        let unit = (self.cluster as usize).max(self.rec);
        let off = rec as u64 * self.rec as u64;
        let base = off / unit as u64 * unit as u64;
        let mut buf = Aligned::new(unit);
        self.read(base, buf.get(unit))?;
        let o = (off - base) as usize;
        let b = &mut buf.get(unit)[o..o + self.rec];
        if &b[..4] != b"FILE" || !fixup(b) {
            return Err(os(ERROR_DISK_CORRUPT));
        }
        let mut at = u16_at(b, 0x14) as usize;
        while at + 24 <= b.len() {
            let (ty, len) = (u32_at(b, at), u32_at(b, at + 4) as usize);
            if ty == 0xFFFF_FFFF || len < 24 || len > b.len() - at {
                break;
            }
            let a = &b[at..at + len];
            at += len;
            if ty == 0x80 && a[8] != 0 && a[9] == 0 {
                parse_runs(a.get(u16_at(a, 32) as usize..).unwrap_or(&[]), u64_at(a, 16), runs);
            } else if ty == 0x20 {
                let data;
                let list: &[u8] = if a[8] == 0 {
                    let (n, o) = (u32_at(a, 16) as usize, u16_at(a, 20) as usize);
                    a.get(o..o.saturating_add(n)).unwrap_or(&[])
                } else {
                    let mut r = Vec::new();
                    parse_runs(a.get(u16_at(a, 32) as usize..).unwrap_or(&[]), 0, &mut r);
                    data = read_runs(&self.h, self.cluster, &r, u64_at(a, 48))?;
                    &data
                };
                list_refs(list, |t, r| {
                    if t == 0x80 && (r & REC_MASK) as u32 != rec {
                        extra.push((r & REC_MASK) as u32)
                    }
                });
            }
        }
        Ok(())
    }

    /// Reads by logical position in $MFT, across its pieces.
    fn read(&self, mut off: u64, mut buf: &mut [u8]) -> Res<()> {
        while !buf.is_empty() {
            let vcn = off / self.cluster;
            let i = self.runs.partition_point(|r| r.vcn <= vcn);
            let r = match i.checked_sub(1).map(|i| self.runs[i]) {
                Some(r) if vcn < r.vcn + r.len => r,
                _ => return Err(os(ERROR_HANDLE_EOF)),
            };
            let inside = off - r.vcn * self.cluster;
            let n = (r.len * self.cluster - inside).min(buf.len() as u64) as usize;
            let (a, b) = buf.split_at_mut(n);
            read_at(&self.h, r.lcn * self.cluster + inside, a)?;
            off += n as u64;
            buf = b;
        }
        Ok(())
    }
}

fn read_runs(h: &Handle, cluster: u64, runs: &[Run], size: u64) -> Res<Vec<u8>> {
    let size = size.min(1 << 20); // attribute lists never get this big
    let mut left = size.next_multiple_of(cluster) as usize;
    let mut out = Vec::new();
    for r in runs {
        let n = (r.len * cluster).min(left as u64) as usize;
        if n == 0 {
            break;
        }
        let mut b = Aligned::new(n);
        read_at(h, r.lcn * cluster, b.get(n))?;
        out.extend_from_slice(b.get(n));
        left -= n;
    }
    out.truncate(size as usize);
    Ok(out)
}

fn list_refs(b: &[u8], mut f: impl FnMut(u32, u64)) {
    let mut at = 0;
    while at + 26 <= b.len() {
        let n = u16_at(b, at + 4) as usize;
        if n < 26 {
            break;
        }
        f(u32_at(b, at), u64_at(b, at + 16));
        at += n;
    }
}

const CHUNK: usize = 2 << 20;
const FRAME: usize = 256 << 10;

/// Reads `total` bytes chunk by chunk on a second thread while `each` works on the previous chunk.
/// Reads are rounded up to `align`.
fn pump(total: u64, align: usize, read: impl Fn(u64, &mut [u8]) -> Res<()> + Send, mut each: impl FnMut(u64, &mut [u8]) -> Res<()>) -> Res<()> {
    let (full_tx, full_rx) = std::sync::mpsc::sync_channel::<Res<(u64, usize, Aligned)>>(2);
    let (free_tx, free_rx) = std::sync::mpsc::channel::<Aligned>();
    for _ in 0..3 {
        let _ = free_tx.send(Aligned::new(CHUNK));
    }
    std::thread::scope(|s| -> Res<()> {
        std::thread::Builder::new().spawn_scoped(s, move || {
            calm();
            let mut off = 0u64;
            while off < total {
                let Ok(mut buf) = free_rx.recv() else { return };
                let n = (total - off).min(CHUNK as u64) as usize;
                let r = read(off, buf.get(n.next_multiple_of(align)));
                let bad = r.is_err();
                if full_tx.send(r.map(|_| (off, n, buf))).is_err() || bad {
                    return;
                }
                off += n as u64;
            }
        })?;
        // Moved in here so that it closes as soon as `each` fails (the client left). Otherwise the reader
        // would wait for a free buffer forever, and this scope for the reader.
        let free_tx = free_tx;
        for got in full_rx {
            let (off, n, mut buf) = got?;
            each(off, buf.get(n))?;
            let _ = free_tx.send(buf);
        }
        Ok(())
    })
}

/// A record whose attributes spill over into other records; put together at the end of the scan.
#[derive(Default)]
struct Split {
    head: Option<(u16, bool, u32)>, // seq, is a folder, modified
    size: Option<u64>,
    names: Vec<(u64, Vec<u16>)>,
}

/// Scans a whole drive: F_RECS frames, then F_END with the USN to catch up from.
pub fn scan(letter: u8, w: &mut dyn Write) -> Res<()> {
    calm();
    let info = volume_info(letter)?;
    // NTFS writes $MFT to disk a few seconds late, so go back a stretch in the journal to miss nothing.
    let usn = ((info.next_usn - (4 << 20)).max(0) & !4095).max(info.first_usn);
    walk(Mft::open(letter)?, w)?;
    let mut end = info.journal.to_le_bytes().to_vec();
    end.extend_from_slice(&usn.to_le_bytes());
    write_frame(w, F_END, &end)
}

fn walk(mft: Mft, w: &mut dyn Write) -> Res<()> {
    let rec = mft.rec;
    let total = mft.len / rec as u64 * rec as u64;
    // Sectors are at most 4 KB and never bigger than a cluster.
    let align = mft.cluster.min(4096) as usize;

    let mut out: Vec<u8> = Vec::with_capacity(FRAME + 64 * 1024);
    let mut p = Parsed::default();
    let mut split: HashMap<u32, Split> = HashMap::new();
    pump(total, align, move |off, b| mft.read(off, b), |off, buf| {
        let first = off / rec as u64;
        for (i, b) in buf.chunks_exact_mut(rec).enumerate() {
            let id = (first + i as u64) as u32;
            if id < 16 || &b[..4] != b"FILE" || !fixup(b) || !parse(b, id, &mut p) {
                continue;
            }
            if p.base != 0 || !matches!(p.list, AttrList::None) {
                let main = p.base == 0;
                let e = split.entry(if main { id } else { (p.base & REC_MASK) as u32 }).or_default();
                if main {
                    e.head = Some((p.seq, p.dir, p.mtime));
                }
                e.size = e.size.or(p.size);
                for k in 0..p.names.len() {
                    e.names.push((p.names[k].0, p.name(k).to_vec()));
                }
                continue;
            }
            for k in 0..p.names.len() {
                let size = if p.dir { 0 } else { p.size.unwrap_or(0) };
                emit(&mut out, p.dir as u8 * R_DIR, id, p.seq, p.names[k].0, size, p.mtime, p.name(k));
            }
            if out.len() >= FRAME {
                write_frame(w, F_RECS, &out)?;
                out.clear();
            }
        }
        Ok(())
    })?;
    for (id, e) in split {
        let Some((seq, dir, mtime)) = e.head else { continue };
        for (parent, name) in &e.names {
            let size = if dir { 0 } else { e.size.unwrap_or(0) };
            emit(&mut out, dir as u8 * R_DIR, id, seq, *parent, size, mtime, name);
        }
        if out.len() >= FRAME {
            write_frame(w, F_RECS, &out)?;
            out.clear();
        }
    }
    if !out.is_empty() {
        write_frame(w, F_RECS, &out)?;
    }
    Ok(())
}

// ---------------------------------------------------------------- following changes

pub struct Watcher {
    /// Overlapped handle, so that waiting for the journal can be cancelled.
    vol: Handle,
    sync: Handle,
    ev: Handle,
    cluster: u64,
    rec: usize,
    buf: Vec<u64>,
    p: Parsed,
}

pub enum Changes {
    /// `out` is filled, go on from this USN.
    Ops(i64),
    /// The journal was overwritten or created anew.
    Rescan,
    Cancelled,
}

const REASONS: u32 = USN_REASON_FILE_CREATE
    | USN_REASON_FILE_DELETE
    | USN_REASON_RENAME_OLD_NAME
    | USN_REASON_RENAME_NEW_NAME
    | USN_REASON_HARD_LINK_CHANGE
    | USN_REASON_DATA_EXTEND
    | USN_REASON_DATA_OVERWRITE
    | USN_REASON_DATA_TRUNCATION
    | USN_REASON_BASIC_INFO_CHANGE
    | USN_REASON_CLOSE;

impl Watcher {
    pub fn open(letter: u8) -> Res<Watcher> {
        let vol = open_volume(letter, FILE_FLAG_OVERLAPPED)?;
        let sync = open_volume(letter, FILE_FLAGS_AND_ATTRIBUTES(0))?;
        let d = geometry(&sync)?;
        Ok(Watcher {
            vol,
            sync,
            ev: Handle(win(unsafe { CreateEventW(None, true, false, None) })?),
            cluster: d.BytesPerCluster as u64,
            rec: d.BytesPerFileRecordSegment as usize,
            buf: vec![0; 8192], // 64 KB, aligned to 8 bytes
            p: Parsed::default(),
        })
    }

    /// Number of bytes read, 0 if nothing happened for a minute, None if `cancel` was set.
    fn read_usn(&mut self, id: u64, usn: i64, wait: bool, cancel: HANDLE) -> Res<Option<usize>> {
        let q = READ_USN_JOURNAL_DATA_V0 {
            StartUsn: usn,
            ReasonMask: REASONS,
            ReturnOnlyOnClose: 0,
            Timeout: 0,
            BytesToWaitFor: wait as u64,
            UsnJournalID: id,
        };
        let mut ov = OVERLAPPED { hEvent: self.ev.0, ..Default::default() };
        let mut n = 0u32;
        unsafe {
            let r = DeviceIoControl(
                self.vol.0,
                FSCTL_READ_USN_JOURNAL,
                Some(&q as *const _ as *const c_void),
                size_of_val(&q) as u32,
                Some(self.buf.as_mut_ptr() as *mut c_void),
                (self.buf.len() * 8) as u32,
                None,
                Some(&mut ov),
            );
            if let Err(e) = win(r) {
                if e.raw_os_error() != Some(ERROR_IO_PENDING.0 as i32) {
                    return Err(e);
                }
                let w = WaitForMultipleObjects(&[self.ev.0, cancel], false, 60_000);
                if w != WAIT_OBJECT_0 {
                    let _ = CancelIoEx(self.vol.0, Some(&ov));
                    let _ = GetOverlappedResult(self.vol.0, &ov, &mut n, true);
                    return Ok((w == WAIT_TIMEOUT).then_some(0));
                }
            }
            win(GetOverlappedResult(self.vol.0, &ov, &mut n, true))?;
        }
        Ok(Some(n as usize))
    }

    /// Collects changes from `usn` on. `wait`: if there are none yet, sleep until there are, or for a minute:
    /// on a quiet drive the client must get a chance to notice that it is no longer needed.
    pub fn next(&mut self, id: u64, mut usn: i64, wait: bool, cancel: HANDLE, out: &mut Vec<u8>) -> Res<Changes> {
        // In order of appearance: one entry per file, with the (parent, name) pairs that were mentioned.
        let mut order: Vec<(u64, Vec<(u64, Vec<u16>)>)> = Vec::new();
        let mut index: HashMap<u64, usize> = HashMap::new();
        let mut events = 0;
        let mut block = false;
        loop {
            let n = match self.read_usn(id, usn, block, cancel) {
                Ok(Some(n)) => n,
                Ok(None) => return Ok(Changes::Cancelled),
                Err(e) => {
                    let c = WIN32_ERROR(e.raw_os_error().unwrap_or(0) as u32);
                    let lost = [
                        ERROR_JOURNAL_ENTRY_DELETED,
                        ERROR_JOURNAL_NOT_ACTIVE,
                        ERROR_JOURNAL_DELETE_IN_PROGRESS,
                        ERROR_INVALID_PARAMETER,
                    ];
                    return if lost.contains(&c) { Ok(Changes::Rescan) } else { Err(e) };
                }
            };
            let bytes = unsafe { std::slice::from_raw_parts(self.buf.as_ptr() as *const u8, n.min(self.buf.len() * 8)) };
            if bytes.len() < 8 {
                break;
            }
            let next = u64_at(bytes, 0) as i64;
            let mut at = 8;
            while at + 60 <= bytes.len() {
                let len = u32_at(bytes, at) as usize;
                if len < 60 || len > bytes.len() - at {
                    break;
                }
                let r = &bytes[at..at + len];
                at += len;
                if u16_at(r, 4) != 2 {
                    continue;
                }
                let (frn, parent) = (u64_at(r, 8), u64_at(r, 16));
                let (nl, no) = (u16_at(r, 56) as usize, u16_at(r, 58) as usize);
                let Some(name) = r.get(no..no + nl) else { continue };
                let name: Vec<u16> = name.chunks_exact(2).map(|x| u16::from_le_bytes([x[0], x[1]])).collect();
                let i = *index.entry(frn).or_insert_with(|| {
                    order.push((frn, Vec::new()));
                    order.len() - 1
                });
                let list = &mut order[i].1;
                if !list.iter().any(|(p, n)| *p == parent && *n == name) {
                    list.push((parent, name));
                }
                events += 1;
            }
            let drained = next == usn;
            usn = next;
            if !drained && events < 50_000 {
                block = false;
                continue;
            }
            if !order.is_empty() || !wait {
                break;
            }
            if block {
                // Woken by something that does not matter here: pause a little instead of spinning.
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            block = true;
        }

        // The journal only says "this file was touched". The current state comes from the MFT, so applying
        // the same changes again gives the same result. Removals first, additions after.
        let mut add = Vec::new();
        for (frn, seen) in &order {
            let (rec, seq) = ((frn & REC_MASK) as u32, (frn >> 48) as u16);
            if rec < 16 {
                continue;
            }
            let alive = self.load(rec, seq);
            for (parent, name) in seen {
                let here = alive && (0..self.p.names.len()).any(|k| self.p.names[k].0 == *parent && self.p.name(k) == &name[..]);
                if !here {
                    let f = R_GONE | if alive && self.p.dir { R_DIR } else { 0 };
                    emit(out, f, rec, seq, *parent, 0, 0, name);
                }
            }
            if alive {
                let size = if self.p.dir { 0 } else { self.p.size.unwrap_or(0) };
                for k in 0..self.p.names.len() {
                    emit(&mut add, self.p.dir as u8 * R_DIR, rec, seq, self.p.names[k].0, size, self.p.mtime, self.p.name(k));
                }
            }
        }
        out.extend_from_slice(&add);
        Ok(Changes::Ops(usn))
    }

    fn raw_record(&self, rec: u32) -> Option<Vec<u8>> {
        let mut out = vec![0u8; self.rec + 16];
        let q = rec as i64;
        let mut n = 0;
        unsafe {
            DeviceIoControl(
                self.sync.0,
                FSCTL_GET_NTFS_FILE_RECORD,
                Some(&q as *const i64 as *const c_void),
                8,
                Some(out.as_mut_ptr() as *mut c_void),
                out.len() as u32,
                Some(&mut n),
                None,
            )
            .ok()?;
        }
        // If this record is unused, Windows returns the closest used one before it.
        if u64_at(&out, 0) & REC_MASK != rec as u64 {
            return None;
        }
        let len = (u32_at(&out, 8) as usize).min(self.rec);
        Some(out[12..12 + len].to_vec())
    }

    /// Loads the current state of the file into `self.p`. `false` if the file is gone.
    fn load(&mut self, rec: u32, seq: u16) -> bool {
        let Some(b) = self.raw_record(rec) else { return false };
        let mut p = std::mem::take(&mut self.p);
        let ok = parse(&b, rec, &mut p) && p.seq == seq && p.base == 0;
        if ok {
            let list = match std::mem::take(&mut p.list) {
                AttrList::None => Vec::new(),
                AttrList::Resident(v) => v,
                AttrList::Runs(r, size) => read_runs(&self.sync, self.cluster, &r, size).unwrap_or_default(),
            };
            let mut refs = Vec::new();
            list_refs(&list, |t, r| {
                let r = (r & REC_MASK) as u32;
                if (t == 0x30 || t == 0x80) && r != rec && !refs.contains(&r) {
                    refs.push(r)
                }
            });
            let mut q = Parsed::default();
            for r in refs {
                if self.raw_record(r).is_some_and(|b| parse(&b, r, &mut q)) && (q.base & REC_MASK) as u32 == rec {
                    p.size = p.size.or(q.size);
                    for k in 0..q.names.len() {
                        p.names.push((q.names[k].0, p.wide.len() as u32, q.names[k].2));
                        p.wide.extend_from_slice(q.name(k));
                    }
                }
            }
        }
        self.p = p;
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::ErrorKind;
    use std::time::Duration;

    /// Fails instead of hanging when `f` never returns.
    fn soon<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || tx.send(f()));
        rx.recv_timeout(Duration::from_secs(60)).expect("still running")
    }

    fn resident(ty: u32, body: &[u8]) -> Vec<u8> {
        let mut a = vec![0u8; 24];
        a.extend_from_slice(body);
        a.resize(a.len().next_multiple_of(8), 0);
        let len = a.len() as u32;
        a[..4].copy_from_slice(&ty.to_le_bytes());
        a[4..8].copy_from_slice(&len.to_le_bytes());
        a[16..20].copy_from_slice(&(body.len() as u32).to_le_bytes());
        a[20] = 24;
        a
    }
    fn scattered(ty: u32, size: u64, runs: &[u8]) -> Vec<u8> {
        let mut a = vec![0u8; 64];
        a.extend_from_slice(runs);
        a.resize((a.len() + 1).next_multiple_of(8), 0);
        let len = a.len() as u32;
        a[..4].copy_from_slice(&ty.to_le_bytes());
        a[4..8].copy_from_slice(&len.to_le_bytes());
        a[8] = 1;
        a[32] = 64;
        a[48..56].copy_from_slice(&size.to_le_bytes());
        a
    }
    fn name(parent: u64, s: &str) -> Vec<u8> {
        let w: Vec<u16> = s.encode_utf16().collect();
        let mut b = vec![0u8; 66];
        b[..8].copy_from_slice(&parent.to_le_bytes());
        b[64] = w.len() as u8;
        b[65] = 1;
        b.extend(w.iter().flat_map(|c| c.to_le_bytes()));
        resident(0x30, &b)
    }
    /// A 1 KB record as it lies on disk, sector ends moved to the update sequence array.
    fn record(flags: u16, attrs: &[Vec<u8>]) -> Vec<u8> {
        let mut r = vec![0u8; 0x38];
        r[..4].copy_from_slice(b"FILE");
        (r[4], r[6], r[0x10], r[0x14]) = (0x30, 3, 1, 0x38);
        r[0x16..0x18].copy_from_slice(&flags.to_le_bytes());
        attrs.iter().for_each(|a| r.extend_from_slice(a));
        r.extend_from_slice(&[0xFF; 4]);
        let used = r.len() as u32;
        r[0x18..0x1C].copy_from_slice(&used.to_le_bytes());
        r.resize(1024, 0);
        r[0x30..0x32].copy_from_slice(&[7, 7]);
        for i in 1..3 {
            let (a, z) = (0x30 + i * 2, i * 512);
            r.copy_within(z - 2..z, a);
            r[z - 2..z].copy_from_slice(&[7, 7]);
        }
        r
    }

    struct Sink(Vec<u8>, usize);
    impl Write for Sink {
        fn write(&mut self, b: &[u8]) -> Res<usize> {
            if self.0.len() + b.len() > self.1 {
                return Err(ErrorKind::BrokenPipe.into());
            }
            self.0.extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> Res<()> {
            Ok(())
        }
    }

    /// $MFT in two pieces on a volume with 512-byte clusters, ending where the disk ends.
    #[test]
    fn scans_an_image() {
        const N: u64 = 41;
        let path = std::env::temp_dir().join(format!("filewisp-test-mft-{}", std::process::id()));
        // 32 clusters at 10, then 50 at 60 (relative +50).
        let mut mft = record(1, &[scattered(0x80, N * 1024, &[0x11, 32, 10, 0x11, 50, 50])]);
        for i in 1..N {
            mft.extend(record(1 + (i % 4 == 0) as u16 * 2, &[name(5 | 5 << 48, &format!("ảnh {i}")), resident(0x80, &vec![0; i as usize])]));
        }
        let mut disk = vec![0u8; 60 * 512];
        disk[10 * 512..42 * 512].copy_from_slice(&mft[..32 * 512]);
        disk.extend_from_slice(&mft[32 * 512..]);
        std::fs::write(&path, &disk).unwrap();
        let open = || {
            use std::os::windows::io::IntoRawHandle;
            let f = std::fs::File::open(&path).unwrap();
            Mft::new(Handle(HANDLE(f.into_raw_handle())), 512, 1024, 10, N * 1024).unwrap()
        };
        let mut out = Sink(vec![], usize::MAX);
        walk(open(), &mut out).unwrap();
        let (mut r, mut buf) = (&out.0[..], vec![]);
        assert_eq!(read_frame(&mut r, &mut buf).unwrap(), F_RECS);
        let got: Vec<_> = RecIter(&buf).map(|r| (r.rec as u64, r.flags == R_DIR, r.size, String::from_utf8(r.name.to_vec()).unwrap())).collect();
        let want: Vec<_> = (16..N).map(|i| (i, i % 4 == 0, if i % 4 == 0 { 0 } else { i }, format!("ảnh {i}"))).collect();
        assert_eq!(got, want);
        assert!(walk(open(), &mut Sink(vec![], 0)).is_err());
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn pump_covers_more_than_4_gb() {
        let total = (4u64 << 30) + 5000;
        let sum = soon(move || {
            let mut sum = 0;
            pump(total, 512, |_, _| Ok(()), |off, b| {
                assert_eq!(off, sum);
                sum += b.len() as u64;
                Ok(())
            })
            .map(|_| sum)
        });
        assert_eq!(sum.unwrap(), total);
    }

    /// The client closes the window in the middle of a scan.
    #[test]
    fn pump_ends_when_the_client_leaves() {
        let r = soon(|| {
            pump(1 << 40, 512, |_, _| Ok(()), |_, _| {
                std::thread::sleep(Duration::from_millis(200)); // the reader fills every buffer meanwhile
                Err(ErrorKind::BrokenPipe.into())
            })
        });
        assert_eq!(r.unwrap_err().kind(), ErrorKind::BrokenPipe);
    }

    /// Damaged or hostile records must never make the service crash.
    #[test]
    fn damaged_records() {
        let good = record(
            3,
            &[
                resident(0x10, &[9; 48]),
                resident(0x20, &[1; 64]),
                name(5, "abc.txt"),
                scattered(0x20, 99, &[0x21, 5, 1, 1]),
                scattered(0x80, 1 << 33, &[0x44, 1, 2, 3, 4, 5, 6, 7, 0]),
            ],
        );
        let (mut x, mut p, mut runs) = (88172645463325252u64, Parsed::default(), vec![]);
        let mut rnd = |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 20) as usize % n
        };
        for i in 0..300_000 {
            let mut b = good.clone();
            for _ in 0..1 + rnd(6) {
                let at = if rnd(4) == 0 { rnd(1024) } else { rnd(0x1A0) };
                b[at] = [0, 1, 0x7F, 0x80, 0xFF, rnd(256) as u8][rnd(6)];
            }
            if i % 2 == 0 {
                fixup(&mut b);
            }
            if parse(&b, 20, &mut p) {
                (0..p.names.len()).for_each(|k| assert!(p.name(k).len() < 256));
            }
            runs.clear();
            parse_runs(&b[rnd(1024)..], rnd(1 << 30) as u64, &mut runs);
            assert!(runs.iter().all(|r| r.len > 0 && r.vcn + r.len < 2 * FAR && r.lcn < FAR));
            list_refs(&b[rnd(1024)..], |_, _| {});
        }
        // Lengths near 4 GB wrap around in a 32-bit process unless compared with care.
        for len in [u32::MAX, u32::MAX - 7, u32::MAX - 0x37, 1 << 31] {
            let mut b = good.clone();
            b[0x3C..0x40].copy_from_slice(&len.to_le_bytes());
            assert!(parse(&b, 20, &mut p) && p.names.is_empty());
            let mut b = good.clone();
            b[0x48..0x4C].copy_from_slice(&len.to_le_bytes());
            assert!(parse(&b, 20, &mut p) && p.names.len() == 1);
        }
    }
}
