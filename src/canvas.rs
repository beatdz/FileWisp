//! An in-memory surface with anti-aliased rounded shapes, copied to the window in one go.
//! Pixels are premultiplied 0xAARRGGBB, which is what DWM needs to blend the rounded window corners.

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;

/// A 0xAARRGGBB colour, not premultiplied.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rgba(pub u32);
impl Rgba {
    pub const fn rgb(c: u32) -> Rgba {
        Rgba(c | 0xFF00_0000)
    }
    /// Scales the opacity by `k` (0..1).
    pub fn a(self, k: f32) -> Rgba {
        let a = ((self.0 >> 24) as f32 * k.clamp(0.0, 1.0) + 0.5) as u32;
        Rgba(self.0 & 0xFF_FFFF | a << 24)
    }
    pub fn gdi(self) -> COLORREF {
        COLORREF((self.0 & 0xFF) << 16 | self.0 & 0xFF00 | self.0 >> 16 & 0xFF)
    }
    pub fn from_gdi(c: u32) -> Rgba {
        Rgba::rgb((c & 0xFF) << 16 | c & 0xFF00 | c >> 16 & 0xFF)
    }
    /// This colour blended over an opaque one.
    pub fn on(self, back: Rgba) -> Rgba {
        Rgba(over(back.0 | 0xFF00_0000, self.pre()))
    }
    fn pre(self) -> u32 {
        scale(self.0 | 0xFF00_0000, self.0 >> 24)
    }
}

/// Multiplies all four channels by k/255.
#[inline(always)]
fn scale(c: u32, k: u32) -> u32 {
    let rb = (c & 0xFF_00FF) * k + 0x80_0080;
    let ag = (c >> 8 & 0xFF_00FF) * k + 0x80_0080;
    let rb = (rb + (rb >> 8 & 0xFF_00FF)) >> 8 & 0xFF_00FF;
    let ag = (ag + (ag >> 8 & 0xFF_00FF)) & 0xFF00_FF00;
    rb | ag
}
/// Blends premultiplied `s` over `d`.
#[inline(always)]
fn over(d: u32, s: u32) -> u32 {
    s + scale(d, 255 - (s >> 24))
}

pub fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT { left: x, top: y, right: x + w, bottom: y + h }
}
pub fn inside(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

pub struct Canvas {
    pub dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    px: *mut u32,
    pub w: i32,
    pub h: i32,
    clip: RECT,
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}
impl Canvas {
    pub fn new(w: i32, h: i32) -> Option<Canvas> {
        let (w, h) = (w.max(1), h.max(1));
        let bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let dc = CreateCompatibleDC(None);
            let mut px = std::ptr::null_mut();
            let bmp = match CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut px, None, 0) {
                Ok(b) if !px.is_null() => b,
                _ => {
                    let _ = DeleteDC(dc);
                    return None;
                }
            };
            let old = SelectObject(dc, bmp.into());
            SetBkMode(dc, TRANSPARENT);
            Some(Canvas { dc, bmp, old, px: px as *mut u32, w, h, clip: rect(0, 0, w, h) })
        }
    }

    fn cut(&self, r: RECT) -> RECT {
        let c = &self.clip;
        RECT { left: r.left.max(c.left), top: r.top.max(c.top), right: r.right.min(c.right), bottom: r.bottom.min(c.bottom) }
    }
    /// Runs `f(y, pixels)` for each row of `r`.
    fn rows(&mut self, r: RECT, mut f: impl FnMut(i32, &mut [u32])) {
        let r = self.cut(r);
        if r.left >= r.right {
            return;
        }
        unsafe {
            let _ = GdiFlush();
            for y in r.top..r.bottom {
                let at = self.px.add((y * self.w + r.left) as usize);
                f(y, std::slice::from_raw_parts_mut(at, (r.right - r.left) as usize));
            }
        }
    }

    /// Copies what `from` shows at (r.left, y) to `r`.
    pub fn copy(&mut self, from: &Canvas, y: i32, r: RECT) {
        let r = meet(r, rect(0, r.top - y, from.w, from.h));
        let left = self.cut(r).left;
        self.rows(r, |at, l| unsafe {
            let src = from.px.add(((y + at - r.top) * from.w + left) as usize);
            l.copy_from_slice(std::slice::from_raw_parts(src, l.len()));
        });
    }
    /// Overwrites, alpha included.
    pub fn clear(&mut self, r: RECT, c: Rgba) {
        let p = c.pre();
        self.rows(r, |_, l| l.fill(p));
    }
    pub fn fill(&mut self, r: RECT, c: Rgba) {
        let p = c.pre();
        self.rows(r, |_, l| l.iter_mut().for_each(|d| *d = over(*d, p)));
    }
    /// A round picture: `f` gives the 0xRRGGBB colour at (x, y), both from -1 to 1.
    pub fn disc(&mut self, r: RECT, f: impl Fn(f32, f32) -> u32) {
        const N: i32 = 4; // samples per side of a pixel
        let (rad, left) = ((r.right - r.left) as f32 / 2.0, self.cut(r).left);
        self.rows(r, |y, l| {
            for (i, d) in l.iter_mut().enumerate() {
                let mut sum = [0u32; 4];
                for k in 0..N * N {
                    let at = |p: i32, k: i32| (p as f32 + (k as f32 + 0.5) / N as f32) / rad - 1.0;
                    let (fx, fy) = (at(left + i as i32 - r.left, k % N), at(y - r.top, k / N));
                    if fx * fx + fy * fy < 1.0 {
                        let c = f(fx, fy);
                        sum[0] += 255;
                        (1..4).for_each(|j| sum[j] += c >> (24 - 8 * j) & 0xFF);
                    }
                }
                let n = (N * N) as u32;
                *d = over(*d, sum.iter().fold(0, |p, s| p << 8 | (s + n / 2) / n));
            }
        });
    }
    /// A filled rounded shape.
    pub fn round(&mut self, r: RECT, rad: f32, c: Rgba) {
        self.shape(r, rad, 0.0, c);
    }
    /// A rounded outline of thickness `t`.
    pub fn ring(&mut self, r: RECT, rad: f32, t: f32, c: Rgba) {
        self.shape(r, rad, t, c);
    }
    fn shape(&mut self, r: RECT, rad: f32, t: f32, c: Rgba) {
        let (p, s) = (c.pre(), self.cut(r));
        if p >> 24 == 0 {
            return;
        }
        let (hw, hh) = ((r.right - r.left) as f32 / 2.0, (r.bottom - r.top) as f32 / 2.0);
        let rad = rad.min(hw).min(hh);
        let (cx, cy) = (r.left as f32 + hw, r.top as f32 + hh);
        let edge = (rad.max(t) + 1.0).ceil() as i32;
        self.rows(r, |y, l| {
            let qy = (y as f32 + 0.5 - cy).abs() - hh + rad;
            let middle = y >= r.top + edge && y < r.bottom - edge;
            // Nearly all of a large shape is plain: only its ends need the exact distance to the outline.
            let n = l.len() as i32;
            let (mut a, mut b) = ((r.left + edge - s.left).clamp(0, n), (r.right - edge - s.left).clamp(0, n));
            if t == 0.0 && middle {
                (a, b) = (0, n);
            } else if a >= b || (t > 0.0 && !middle) {
                (a, b) = (n, n);
            }
            if t == 0.0 {
                let l = &mut l[a as usize..b as usize];
                if p >> 24 == 255 {
                    l.fill(p);
                } else {
                    l.iter_mut().for_each(|d| *d = over(*d, p));
                }
            }
            for i in (0..a).chain(b..n) {
                let d = &mut l[i as usize];
                let qx = ((s.left + i) as f32 + 0.5 - cx).abs() - hw + rad;
                let out = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rad;
                let mut k = (0.5 - out).clamp(0.0, 1.0);
                if t > 0.0 {
                    k -= (0.5 - out - t).clamp(0.0, 1.0);
                }
                if k > 0.0 {
                    *d = over(*d, scale(p, (k * 255.0 + 0.5) as u32));
                }
            }
        });
    }

    /// Text on an opaque background.
    pub fn text(&mut self, font: HFONT, text: &[u16], mut r: RECT, how: DRAW_TEXT_FORMAT, c: Rgba) {
        if text.is_empty() || r.left >= r.right {
            return;
        }
        unsafe {
            let old = SelectObject(self.dc, font.into());
            SetTextColor(self.dc, c.gdi());
            let mut t = text.to_vec();
            DrawTextW(self.dc, &mut t, &mut r, how | DT_NOPREFIX);
            SelectObject(self.dc, old);
        }
    }
    /// One centred line.
    pub fn line(&mut self, font: HFONT, text: &str, r: RECT, how: DRAW_TEXT_FORMAT, c: Rgba) {
        let t: Vec<u16> = text.encode_utf16().collect();
        self.text(font, &t, r, how | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS, c);
    }

    /// Text at an exact spot, optionally only the part inside `only`.
    pub fn put(&mut self, font: HFONT, t: &[u16], x: i32, y: i32, only: Option<RECT>, c: Rgba) {
        if t.is_empty() {
            return;
        }
        unsafe {
            let old = SelectObject(self.dc, font.into());
            SetTextColor(self.dc, c.gdi());
            let how = if only.is_some() { ETO_CLIPPED } else { ETO_OPTIONS(0) };
            let _ = ExtTextOutW(self.dc, x, y, how, only.as_ref().map(|r| r as *const _), windows::core::PCWSTR(t.as_ptr()), t.len() as u32, None);
            SelectObject(self.dc, old);
        }
    }

    /// Everything drawn from now on stays inside `r`.
    pub fn clip(&mut self, r: RECT) {
        let r = RECT { left: r.left.max(0), top: r.top.max(0), right: r.right.min(self.w), bottom: r.bottom.min(self.h) };
        self.clip = r;
        unsafe {
            SelectClipRgn(self.dc, None);
            IntersectClipRect(self.dc, r.left, r.top, r.right, r.bottom);
        }
    }

    /// Last step for the clipped area: make it opaque, outline the window and cut its rounded corners.
    pub fn finish(&mut self, rad: f32, edge: Option<Rgba>) {
        let all = rect(0, 0, self.w, self.h);
        // GDI leaves alpha at 0 wherever it draws text.
        self.rows(all, |_, l| l.iter_mut().for_each(|d| *d |= 0xFF00_0000));
        if let Some(c) = edge {
            self.ring(all, rad, 1.0, c);
        }
        let n = rad.ceil() as i32;
        for (x, y) in [(0, 0), (self.w - n, 0), (0, self.h - n), (self.w - n, self.h - n)] {
            let (cx, cy) = (if x == 0 { rad } else { self.w as f32 - rad }, if y == 0 { rad } else { self.h as f32 - rad });
            let at = self.cut(rect(x, y, n, n)).left;
            self.rows(rect(x, y, n, n), |y, l| {
                for (i, d) in l.iter_mut().enumerate() {
                    let out = ((at + i as i32) as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy) - rad;
                    let k = (0.5 - out).clamp(0.0, 1.0);
                    if k < 1.0 {
                        *d = scale(*d, (k * 255.0 + 0.5) as u32);
                    }
                }
            });
        }
    }

    pub fn show(&self, to: HDC, r: RECT) {
        let r = self.cut(r);
        unsafe {
            let _ = BitBlt(to, r.left, r.top, r.right - r.left, r.bottom - r.top, Some(self.dc), r.left, r.top, SRCCOPY);
        }
    }
    #[cfg(test)]
    fn at(&self, x: i32, y: i32) -> u32 {
        unsafe { *self.px.add((y * self.w + x) as usize) }
    }
}

/// The common part of two areas, possibly empty.
pub fn meet(a: RECT, b: RECT) -> RECT {
    RECT { left: a.left.max(b.left), top: a.top.max(b.top), right: a.right.min(b.right), bottom: a.bottom.min(b.bottom) }
}

/// Running width up to and including each UTF-16 unit.
pub fn widths(dc: HDC, t: &[u16]) -> Vec<i32> {
    let mut dx = vec![0i32; t.len()];
    let mut s = SIZE::default();
    if !t.is_empty() {
        unsafe {
            let _ = GetTextExtentExPointW(dc, windows::core::PCWSTR(t.as_ptr()), t.len() as i32, 0, None, Some(dx.as_mut_ptr()), &mut s);
        }
    }
    dx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blending() {
        assert_eq!(Rgba::rgb(0x102030).on(Rgba::rgb(0xFFFFFF)), Rgba::rgb(0x102030));
        assert_eq!(Rgba(0x00123456).on(Rgba::rgb(0xABCDEF)), Rgba::rgb(0xABCDEF));
        assert_eq!(Rgba(0x80FFFFFF).on(Rgba::rgb(0)), Rgba::rgb(0x808080));
        assert_eq!(Rgba::rgb(0x112233).gdi(), COLORREF(0x332211));
        assert_eq!(Rgba::from_gdi(0x332211), Rgba::rgb(0x112233));
    }
    #[test]
    fn shapes() {
        let mut c = Canvas::new(40, 20).unwrap();
        c.clear(rect(0, 0, 40, 20), Rgba(0));
        c.round(rect(0, 0, 40, 20), 10.0, Rgba::rgb(0xFFFFFF));
        assert_eq!((c.at(0, 0), c.at(20, 0), c.at(20, 10), c.at(0, 10) >> 24 > 200), (0, !0, !0, true));
        // All four corners mirror each other.
        for (x, y) in [(2, 3), (5, 1), (1, 6), (3, 3)] {
            let v = c.at(x, y);
            assert_eq!([v; 3], [c.at(39 - x, y), c.at(x, 19 - y), c.at(39 - x, 19 - y)]);
        }
        // Drawing past the edges must not crash, and an outline is hollow.
        c.clear(rect(-5, -5, 99, 99), Rgba(0));
        c.ring(rect(-3, -3, 30, 15), 6.0, 1.0, Rgba::rgb(0xFF0000));
        assert_eq!(c.at(10, 5), 0);
        assert!(c.at(26, 4) >> 24 > 200);
    }

    /// The fast paths give the same pixels as working out every single one.
    #[test]
    fn shapes_match_slow() {
        fn slow(c: &mut Canvas, r: RECT, rad: f32, t: f32, color: Rgba) {
            let (p, s) = (color.pre(), c.cut(r));
            let (hw, hh) = ((r.right - r.left) as f32 / 2.0, (r.bottom - r.top) as f32 / 2.0);
            let rad = rad.min(hw).min(hh);
            let (cx, cy) = (r.left as f32 + hw, r.top as f32 + hh);
            c.rows(r, |y, l| {
                let qy = (y as f32 + 0.5 - cy).abs() - hh + rad;
                for (i, d) in l.iter_mut().enumerate() {
                    let qx = ((s.left + i as i32) as f32 + 0.5 - cx).abs() - hw + rad;
                    let out = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rad;
                    let mut k = (0.5 - out).clamp(0.0, 1.0);
                    if t > 0.0 {
                        k -= (0.5 - out - t).clamp(0.0, 1.0);
                    }
                    if k > 0.0 {
                        *d = over(*d, scale(p, (k * 255.0 + 0.5) as u32));
                    }
                }
            });
        }
        let (mut a, mut b) = (Canvas::new(90, 70).unwrap(), Canvas::new(90, 70).unwrap());
        for clip in [rect(0, 0, 90, 70), rect(13, 9, 41, 37)] {
            for r in [rect(3, 4, 80, 60), rect(-6, -7, 60, 50), rect(20, 20, 9, 30), rect(10, 10, 50, 5), rect(0, 0, 90, 70)] {
                for (rad, t) in [(0.0, 0.0), (8.0, 0.0), (40.0, 0.0), (8.0, 1.0), (6.0, 1.5), (0.0, 3.0), (20.0, 2.0)] {
                    for color in [Rgba::rgb(0x3366CC), Rgba::rgb(0x3366CC).a(0.4)] {
                        for c in [&mut a, &mut b] {
                            c.clip(rect(0, 0, 90, 70));
                            c.clear(rect(0, 0, 90, 70), Rgba::rgb(0xF0E0D0));
                            c.clip(clip);
                        }
                        if t > 0.0 { a.ring(r, rad, t, color) } else { a.round(r, rad, color) }
                        slow(&mut b, r, rad, t, color);
                        for (y, x) in (0..70).flat_map(|y| (0..90).map(move |x| (y, x))) {
                            assert_eq!(a.at(x, y), b.at(x, y), "{x},{y} {r:?} {rad} {t}");
                        }
                    }
                }
            }
        }
    }
}
