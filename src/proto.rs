//! Protocol between the drive reader (elevated) and the interface (ordinary rights).
//!
//! The client sends fixed 18-byte requests: [op u8][drive u8][journal u64][usn i64].
//! The server answers with frames: [length u32][kind u8][body].

use crate::util::os;
use std::io::{self, Read, Write};
use windows::Win32::Foundation::ERROR_INVALID_DATA;

pub const PIPE: &str = r"\\.\pipe\FileWisp.v1";

pub const OP_LIST: u8 = 1;
pub const OP_SCAN: u8 = 2;
pub const OP_WATCH: u8 = 3;

pub const F_VOL: u8 = 1; // one drive of the list
pub const F_RECS: u8 = 2; // a batch of scanned records
pub const F_END: u8 = 3; // done: [journal u64][usn i64]
pub const F_OPS: u8 = 4; // a batch of changes
pub const F_ERR: u8 = 5; // error: [Windows error code i32, 0 if none][utf-8 text]
pub const F_RESCAN: u8 = 6; // the journal has moved past that point, the drive must be scanned again

pub const REQ_LEN: usize = 18;

pub fn request(op: u8, letter: u8, journal: u64, usn: i64) -> [u8; REQ_LEN] {
    let mut r = [0u8; REQ_LEN];
    r[0] = op;
    r[1] = letter;
    r[2..10].copy_from_slice(&journal.to_le_bytes());
    r[10..18].copy_from_slice(&usn.to_le_bytes());
    r
}

pub fn u16_at(b: &[u8], o: usize) -> u16 {
    b.get(o..o + 2).map_or(0, |s| u16::from_le_bytes(s.try_into().unwrap()))
}
pub fn u32_at(b: &[u8], o: usize) -> u32 {
    b.get(o..o + 4).map_or(0, |s| u32::from_le_bytes(s.try_into().unwrap()))
}
pub fn u64_at(b: &[u8], o: usize) -> u64 {
    b.get(o..o + 8).map_or(0, |s| u64::from_le_bytes(s.try_into().unwrap()))
}

pub fn write_frame(w: &mut dyn Write, kind: u8, body: &[u8]) -> io::Result<()> {
    let mut h = [0u8; 5];
    h[..4].copy_from_slice(&(body.len() as u32).to_le_bytes());
    h[4] = kind;
    w.write_all(&h)?;
    w.write_all(body)
}

pub fn read_frame(r: &mut dyn Read, buf: &mut Vec<u8>) -> io::Result<u8> {
    let mut h = [0u8; 5];
    r.read_exact(&mut h)?;
    let n = u32::from_le_bytes(h[..4].try_into().unwrap()) as usize;
    if n > 64 << 20 {
        return Err(os(ERROR_INVALID_DATA));
    }
    buf.resize(n, 0);
    r.read_exact(buf)?;
    Ok(h[4])
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VolInfo {
    pub letter: u8,
    pub serial: u64,
    /// 0: the drive has no change journal, so changes cannot be followed.
    pub journal: u64,
    pub first_usn: i64,
    pub next_usn: i64,
    pub records: u64,
    /// Can be taken away: handles are not kept open, so it can still be removed safely.
    pub external: bool,
}
impl VolInfo {
    pub fn encode(&self) -> Vec<u8> {
        let mut v = vec![self.letter, self.external as u8];
        for x in [self.serial, self.journal, self.first_usn as u64, self.next_usn as u64, self.records] {
            v.extend_from_slice(&x.to_le_bytes());
        }
        v
    }
    pub fn decode(b: &[u8]) -> VolInfo {
        VolInfo {
            letter: b.first().copied().unwrap_or(0),
            external: b.get(1).copied().unwrap_or(0) != 0,
            serial: u64_at(b, 2),
            journal: u64_at(b, 10),
            first_usn: u64_at(b, 18) as i64,
            next_usn: u64_at(b, 26) as i64,
            records: u64_at(b, 34),
        }
    }
}

/// One file name on a drive, used for scans as well as changes.
/// Layout: [flags u8][rec u32][seq u16][parent rec u32][parent seq u16][size u64][time u32][name length u16][name]
#[derive(Clone, Copy, Debug)]
pub struct Rec<'a> {
    pub flags: u8,
    pub rec: u32,
    pub seq: u16,
    pub prec: u32,
    pub pseq: u16,
    pub size: u64,
    pub mtime: u32,
    pub name: &'a [u8],
}
pub const R_DIR: u8 = 1;
/// This name is gone (only in batches of changes).
pub const R_GONE: u8 = 2;
const REC_HEAD: usize = 27;

impl<'a> Rec<'a> {
    /// Writes the fixed part, lets `name` append the name, then patches in its length.
    pub fn encode_with(&self, out: &mut Vec<u8>, name: impl FnOnce(&mut Vec<u8>)) {
        let at = out.len();
        out.push(self.flags);
        out.extend_from_slice(&self.rec.to_le_bytes());
        out.extend_from_slice(&self.seq.to_le_bytes());
        out.extend_from_slice(&self.prec.to_le_bytes());
        out.extend_from_slice(&self.pseq.to_le_bytes());
        out.extend_from_slice(&self.size.to_le_bytes());
        out.extend_from_slice(&self.mtime.to_le_bytes());
        out.extend_from_slice(&[0, 0]);
        name(out);
        let n = (out.len() - at - REC_HEAD) as u16;
        out[at + REC_HEAD - 2..at + REC_HEAD].copy_from_slice(&n.to_le_bytes());
    }
}

pub struct RecIter<'a>(pub &'a [u8]);
impl<'a> Iterator for RecIter<'a> {
    type Item = Rec<'a>;
    fn next(&mut self) -> Option<Rec<'a>> {
        let b = self.0;
        if b.len() < REC_HEAD {
            return None;
        }
        let n = u16_at(b, 25) as usize;
        let name = b.get(REC_HEAD..REC_HEAD + n)?;
        self.0 = &b[REC_HEAD + n..];
        Some(Rec {
            flags: b[0],
            rec: u32_at(b, 1),
            seq: u16_at(b, 5),
            prec: u32_at(b, 7),
            pseq: u16_at(b, 11),
            size: u64_at(b, 13),
            mtime: u32_at(b, 21) & 0x7FFF_FFFF, // the index keeps a flag in the top bit
            name,
        })
    }
}
