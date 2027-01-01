//! Case-insensitive substring search with AVX2 (SSE2 on old PCs, NEON on ARM).
//! The trick: compare the two rarest bytes of the needle at once, and the rest only when both hit.

#[cfg(target_arch = "aarch64")]
use std::arch::aarch64::*;
#[cfg(target_arch = "x86")]
use std::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;

pub struct Needle {
    b: Vec<u8>,
    /// 0x20 where the needle has a letter: OR makes the text lowercase there.
    m: Vec<u8>,
    i1: usize,
    i2: usize,
}

/// Longest needle. A name has up to 255 characters, folding makes up to 9 bytes of each, plus the zero on each side.
pub const MAX: usize = 2304;
const _: () = assert!(MAX + 64 <= crate::index::PAD);

impl Needle {
    /// `b` is already folded. `hist`: how often each byte occurs in the name pool.
    pub fn new(b: &[u8], hist: &[u32; 256]) -> Option<Needle> {
        if b.len() > MAX { None } else { Needle::any(b, hist) }
    }
    /// Any length, but only for `find`.
    pub fn any(b: &[u8], hist: &[u32; 256]) -> Option<Needle> {
        if b.is_empty() {
            return None;
        }
        let mut pos: Vec<usize> = (0..b.len()).collect();
        pos.sort_by_key(|i| hist[b[*i] as usize]);
        let i1 = pos[0];
        let i2 = pos.iter().copied().find(|i| b[*i] != b[i1]).unwrap_or(pos[pos.len() - 1]);
        let m = b.iter().map(|c| if c.is_ascii_lowercase() { 0x20 } else { 0 }).collect();
        Some(Needle { b: b.to_vec(), m, i1, i2 })
    }
    pub fn bytes(&self) -> &[u8] {
        &self.b
    }
    #[inline]
    fn at(&self, h: &[u8], p: usize) -> bool {
        h[p..p + self.b.len()].iter().zip(self.b.iter().zip(&self.m)).all(|(h, (b, m))| h | m == *b)
    }
    /// Plain version for short strings.
    pub fn find(&self, h: &[u8]) -> Option<usize> {
        let n = self.b.len();
        if h.len() < n {
            return None;
        }
        let (c, m) = (self.b[self.i1], self.m[self.i1]);
        (0..=h.len() - n).find(|p| h[p + self.i1] | m == c && self.at(h, *p))
    }
}

#[cfg(not(target_arch = "aarch64"))]
macro_rules! scanner {
    ($name:ident, $feat:literal, $w:expr, $mask:ty, $load:ident, $set1:ident, $or:ident, $and:ident, $eq:ident, $mm:ident) => {
        #[target_feature(enable = $feat)]
        unsafe fn $name<F: FnMut(usize) -> usize>(h: &[u8], mut p: usize, hi: usize, n: &Needle, f: &mut F) {
            let base = h.as_ptr();
            let (c1, c2) = ($set1(n.b[n.i1] as i8), $set1(n.b[n.i2] as i8));
            let (m1, m2) = ($set1(n.m[n.i1] as i8), $set1(n.m[n.i2] as i8));
            while p < hi {
                let a = $or($load(base.add(p + n.i1) as *const _), m1);
                let b = $or($load(base.add(p + n.i2) as *const _), m2);
                let mut k = $mm($and($eq(a, c1), $eq(b, c2))) as $mask;
                let mut next = p + $w;
                while k != 0 {
                    let q = p + k.trailing_zeros() as usize;
                    if q >= hi {
                        return;
                    }
                    k &= k - 1;
                    if n.at(h, q) {
                        let r = f(q);
                        if r >= next {
                            next = r;
                            break;
                        }
                        k &= (!0 as $mask) << (r - p);
                    }
                }
                p = next;
            }
        }
    };
}
#[cfg(not(target_arch = "aarch64"))]
scanner!(scan_avx2, "avx2", 32, u32, _mm256_loadu_si256, _mm256_set1_epi8, _mm256_or_si256, _mm256_and_si256, _mm256_cmpeq_epi8, _mm256_movemask_epi8);
#[cfg(not(target_arch = "aarch64"))]
scanner!(scan_sse2, "sse2", 16, u16, _mm_loadu_si128, _mm_set1_epi8, _mm_or_si128, _mm_and_si128, _mm_cmpeq_epi8, _mm_movemask_epi8);

/// The same with NEON, which has no movemask: narrowing leaves four bits per byte instead of one.
#[cfg(target_arch = "aarch64")]
unsafe fn scan_neon<F: FnMut(usize) -> usize>(h: &[u8], mut p: usize, hi: usize, n: &Needle, f: &mut F) {
    let base = h.as_ptr();
    let (c1, c2) = (vdupq_n_u8(n.b[n.i1]), vdupq_n_u8(n.b[n.i2]));
    let (m1, m2) = (vdupq_n_u8(n.m[n.i1]), vdupq_n_u8(n.m[n.i2]));
    while p < hi {
        let a = vceqq_u8(vorrq_u8(vld1q_u8(base.add(p + n.i1)), m1), c1);
        let b = vceqq_u8(vorrq_u8(vld1q_u8(base.add(p + n.i2)), m2), c2);
        let mut k = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(vreinterpretq_u16_u8(vandq_u8(a, b)))));
        let mut next = p + 16;
        while k != 0 {
            let i = k.trailing_zeros() as usize / 4;
            let q = p + i;
            if q >= hi {
                return;
            }
            k &= !(0xF << (i * 4));
            if n.at(h, q) {
                let r = f(q);
                if r >= next {
                    next = r;
                    break;
                }
                k &= !0 << ((r - p) * 4);
            }
        }
        p = next;
    }
}

/// Calls `f(position)` for each match that starts in [lo, hi); `f` returns where to go on (> the match).
pub fn scan<F: FnMut(usize) -> usize>(h: &[u8], lo: usize, hi: usize, n: &Needle, mut f: F) {
    // The padding after `hi` keeps every load inside `h`.
    assert!(n.b.len() <= MAX && hi <= h.len() && h.len() - hi >= n.b.len() + 64);
    #[cfg(target_arch = "aarch64")]
    unsafe {
        scan_neon(h, lo, hi, n, &mut f)
    }
    #[cfg(not(target_arch = "aarch64"))]
    unsafe {
        if is_x86_feature_detected!("avx2") {
            scan_avx2(h, lo, hi, n, &mut f)
        } else {
            scan_sse2(h, lo, hi, n, &mut f)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[should_panic]
    fn end_outside() {
        scan(&[0; 4096], 0, usize::MAX, &Needle::new(b"abc", &[1; 256]).unwrap(), |p| p + 1);
    }
    #[test]
    fn same_as_naive() {
        // Pseudo-random text over a small alphabet, so there are many matches.
        let mut x = 12345u32;
        let mut h: Vec<u8> = (0..20_000)
            .map(|_| {
                x = x.wrapping_mul(1103515245).wrapping_add(12345);
                b"aAbB.@`\0"[(x >> 16) as usize % 8]
            })
            .collect();
        h.extend_from_slice(&[0; 1024]);
        for pat in [&b"a"[..], b"ab", b"ab.", b".\0", b"\0ab", b"`", b"@a", b"aabb", b"bbbbb"] {
            let n = Needle::new(pat, &[1; 256]).unwrap();
            let want: Vec<usize> = (0..20_000).filter(|p| h[*p..p + pat.len()].eq_ignore_ascii_case(pat)).collect();
            let mut got = vec![];
            scan(&h, 0, 20_000, &n, |p| {
                got.push(p);
                p + 1
            });
            assert_eq!(got, want, "{pat:?}");
            #[cfg(not(target_arch = "aarch64"))]
            let mut got = vec![];
            #[cfg(not(target_arch = "aarch64"))]
            unsafe {
                scan_sse2(&h, 0, 20_000, &n, &mut |p| {
                    got.push(p);
                    p + 1
                })
            };
            #[cfg(not(target_arch = "aarch64"))]
            assert_eq!(got, want, "sse2 {pat:?}");
        }
    }
}
