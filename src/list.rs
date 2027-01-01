//! The parts of the result list that don't touch Windows: selection, smooth scrolling, fitting text to a column.

/// Selected rows as sorted, separate [a, b) ranges: selecting all 14 million rows still takes 16 bytes.
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Sel(Vec<(usize, usize)>);
impl Sel {
    pub fn clear(&mut self) {
        self.0.clear();
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn len(&self) -> usize {
        self.0.iter().map(|r| r.1 - r.0).sum()
    }
    pub fn has(&self, i: usize) -> bool {
        let k = self.0.partition_point(|r| r.1 <= i);
        self.0.get(k).is_some_and(|r| r.0 <= i)
    }
    pub fn add(&mut self, a: usize, b: usize) {
        if a >= b {
            return;
        }
        // Ranges that touch or overlap [a, b) become one.
        let i = self.0.partition_point(|r| r.1 < a);
        let j = self.0.partition_point(|r| r.0 <= b);
        let (mut a, mut b) = (a, b);
        if i < j {
            a = a.min(self.0[i].0);
            b = b.max(self.0[j - 1].1);
        }
        self.0.splice(i..j, [(a, b)]);
    }
    pub fn only(&mut self, a: usize, b: usize) {
        self.0.clear();
        self.add(a, b);
    }
    pub fn toggle(&mut self, i: usize) {
        if !self.has(i) {
            return self.add(i, i + 1);
        }
        let k = self.0.partition_point(|r| r.1 <= i);
        let (a, b) = self.0[k];
        let parts = [(a, i), (i + 1, b)];
        self.0.splice(k..k + 1, parts.into_iter().filter(|r| r.0 < r.1));
    }
    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.0.iter().flat_map(|r| r.0..r.1)
    }
}

/// Scroll position in pixels, gliding towards its target.
#[derive(Default, Clone, Copy, Debug)]
pub struct Scroll {
    pub pos: f64,
    pub target: f64,
}
impl Scroll {
    /// Advances by `dt` seconds. Returns true while there is still some way to go.
    pub fn step(&mut self, dt: f64) -> bool {
        let d = self.target - self.pos;
        if d.abs() < 0.5 {
            self.pos = self.target;
            return false;
        }
        self.pos += d * (1.0 - (-dt * 20.0).exp());
        true
    }
    pub fn moving(&self) -> bool {
        self.pos != self.target
    }
    pub fn to(&mut self, t: f64, max: f64, smooth: bool) {
        self.target = t.clamp(0.0, max.max(0.0));
        if !smooth {
            self.pos = self.target;
        }
    }
}

const DOTS: u16 = 0x2026;

/// Never splits a surrogate pair.
fn whole(t: &[u16], n: usize) -> usize {
    if n > 0 && n < t.len() && (0xDC00..0xE000).contains(&t[n]) { n - 1 } else { n }
}

/// How many units to keep so the text and "…" fit in `room`; None if it already fits. `dx` comes from `canvas::widths`.
pub fn fit_end(t: &[u16], dx: &[i32], dots: i32, room: i32) -> Option<usize> {
    if dx.last().is_none_or(|w| *w <= room) {
        return None;
    }
    Some(whole(t, dx.partition_point(|w| *w <= room - dots)))
}

/// Shortens a long path in the middle and keeps the last folder: "C:\Users\…\photos".
pub fn fit_path(t: &[u16], dx: &[i32], dots: i32, room: i32) -> Option<Vec<u16>> {
    let n = fit_end(t, dx, dots, room)?;
    let all = *dx.last()?;
    let cut = t[..t.len() - 1].iter().rposition(|c| *c == b'\\' as u16).unwrap_or(0);
    let before = if cut == 0 { 0 } else { dx[cut - 1] };
    let tail = all - before;
    if cut == 0 || tail + dots > room * 7 / 10 {
        return Some(t[..n].iter().copied().chain([DOTS]).collect());
    }
    let head = whole(t, dx.partition_point(|w| *w <= room - dots - tail)).min(cut);
    Some(t[..head].iter().copied().chain([DOTS]).chain(t[cut..].iter().copied()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection_matches_a_plain_set() {
        let (mut s, mut set, mut x) = (Sel::default(), std::collections::BTreeSet::new(), 7u64);
        let mut rnd = |n: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % n) as usize
        };
        for _ in 0..4000 {
            let (a, n) = (rnd(60), rnd(9));
            match rnd(12) {
                0 => {
                    s.only(a, a + n);
                    set = (a..a + n).collect();
                }
                1..=4 => {
                    s.add(a, a + n);
                    set.extend(a..a + n);
                }
                _ => {
                    s.toggle(a);
                    if !set.remove(&a) {
                        set.insert(a);
                    }
                }
            }
            assert_eq!(s.iter().collect::<Vec<_>>(), set.iter().copied().collect::<Vec<_>>());
            assert_eq!(s.len(), set.len());
            assert!((0..70).all(|i| s.has(i) == set.contains(&i)));
            assert!(s.0.windows(2).all(|w| w[0].1 < w[1].0));
        }
    }
    #[test]
    fn scrolling_settles() {
        let mut s = Scroll::default();
        s.to(1000.0, 500.0, true);
        let mut n = 0;
        while s.step(1.0 / 120.0) {
            assert!(s.pos <= 500.0);
            n += 1;
        }
        assert!(s.pos == 500.0 && (20..90).contains(&n), "{n} frames");
    }
    #[test]
    fn fitting() {
        let w = |s: &str| -> (Vec<u16>, Vec<i32>) {
            let t: Vec<u16> = s.encode_utf16().collect();
            let d = (1..=t.len() as i32).map(|i| i * 10).collect();
            (t, d)
        };
        let show = |s: &str, room: i32| {
            let (t, d) = w(s);
            fit_path(&t, &d, 10, room).map(|v| String::from_utf16(&v).unwrap())
        };
        assert_eq!(show("C:\\ab", 50), None);
        assert_eq!(show("C:\\Users\\Anna\\anh", 140).unwrap(), "C:\\Users\\…\\anh");
        assert_eq!(show("C:\\Users\\mot_ten_rat_la_dai", 100).unwrap(), "C:\\Users\\…");
        for room in 10..300 {
            if let Some(s) = show("D:\\dự án\\bản vẽ\\khách hàng\\2026", room) {
                assert!(s.encode_utf16().count() as i32 * 10 <= room.max(10), "{room} {s}");
            }
        }
        let (t, d) = w("a😀b");
        assert_eq!(fit_end(&t, &d, 10, 30), Some(1));
        assert_eq!(fit_end(&t, &d, 10, 40), None);
        assert_eq!(fit_end(&[], &[], 10, 5), None);
    }
}
