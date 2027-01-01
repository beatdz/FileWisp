//! Layout and painting of the main window.

use super::*;
use crate::boxes::{end, flip, measure, start, wide};
use crate::list::{fit_end, fit_path};
use crate::theme::{corner, glyph};
use std::sync::atomic::Ordering::Relaxed;

/// Where everything is, in pixels, already mirrored for right-to-left languages.
#[derive(Default)]
pub struct Geo {
    pub w: i32,
    pub h: i32,
    /// App icon, name and version.
    pub brand: RECT,
    pub pill: RECT,
    pub clear: RECT,
    pub buttons: [(At, RECT); 4],
    pub chips: Vec<(usize, RECT)>,
    /// Holds the filters that did not fit.
    pub more: Option<RECT>,
    pub status: RECT,
    pub card: RECT,
    pub head: RECT,
    /// The scrolling area.
    pub rows: RECT,
    /// Left and right edge of Name, Path, Size, Modified; an empty one is hidden.
    pub cols: [(i32, i32); 4],
    /// Draggable edges between columns: x and which width it changes.
    pub splits: Vec<(i32, usize)>,
    pub button: RECT,
}

/// One visible row, ready to draw.
pub struct Row {
    pub name: Vec<u16>,
    pub path: Vec<u16>,
    size: Vec<u16>,
    date: Vec<u16>,
    w: [i32; 4],
    marks: Vec<(i32, i32)>,
    icon: i32,
    pub dir: bool,
    /// Full text when it did not fit.
    pub full: Option<String>,
}

/// Rows that are already drawn, one below the other; row `i` is at place `i % have.len()`. Scrolling only copies
/// them, and nothing but new or changed rows has to be drawn again.
pub struct Strips {
    canvas: Canvas,
    key: (i32, i32, [(i32, i32); 4], Theme),
    /// Keeps the row, so that no other one can appear at the same address, and how it was drawn.
    have: Vec<Option<(Rc<Row>, Option<Rgba>, bool)>>,
}

/// Ranges of `name` matched by the folded words of the query.
pub fn marks(name: &[u16], words: &[Vec<u8>]) -> Vec<(usize, usize)> {
    // Fold one character at a time, remembering which byte came from which unit.
    let (mut f, mut at) = (Vec::new(), Vec::new());
    let mut k = 0;
    while k < name.len() {
        let n = if (0xD800..0xDC00).contains(&name[k]) && k + 1 < name.len() { 2 } else { 1 };
        let mut b = Vec::new();
        wtf8_push(&mut b, &name[k..k + n]);
        crate::fold::fold_into(&b, &mut f);
        at.resize(f.len(), k);
        k += n;
    }
    at.push(name.len());
    let mut v = vec![];
    for m in words.iter().filter(|m| !m.is_empty() && m.len() <= f.len()) {
        let mut from = 0;
        while let Some(p) = f[from..].windows(m.len()).position(|w| w == &m[..]) {
            let (a, b) = (from + p, from + p + m.len());
            // To the end of the last character, even if only a part of it matched.
            let end = at[b..].iter().copied().find(|e| *e > at[b - 1]).unwrap_or(name.len());
            v.push((at[a], end));
            from = b;
        }
    }
    v.sort();
    // Join overlaps so nothing is tinted twice.
    v.dedup_by(|b, a| {
        let join = b.0 <= a.1;
        if join {
            a.1 = a.1.max(b.1);
        }
        join
    });
    v
}
fn right_to_left(t: &[u16]) -> bool {
    t.iter().any(|c| matches!(c, 0x590..=0x8FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFE))
}

impl App {
    pub fn px(&self, v: i32) -> i32 {
        v * self.dpi.get() / 96
    }
    pub fn row_h(&self) -> i32 {
        self.px(25)
    }
    pub fn max_scroll(&self) -> f64 {
        let r = self.geo.borrow().rows;
        (self.results.borrow().total as f64 * self.row_h() as f64 + self.px(8) as f64 - (r.bottom - r.top) as f64).max(0.0)
    }

    pub fn layout(&self) {
        let px = |v| self.px(v);
        let (rtl, f) = (lang::now().rtl(), self.fonts.borrow().clone());
        let mut r = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut r);
        }
        let (w, h) = (r.right, r.bottom);
        let m = |r: RECT| flip(r, w, rtl);
        let (top, b) = (px(7), px(30));
        let mut x = w - px(6);
        let mut btn = |a: At| {
            x -= b + px(1);
            (a, m(rect(x, top, b, b)))
        };
        let buttons = [btn(At::Close), btn(At::Max), btn(At::Min), btn(At::Menu)];
        // The name gives way first when the window gets narrow.
        let name = measure(f.bold, TITLE, 9999, false).0.max(measure(f.small, VERSION, 9999, false).0);
        let bw = if w >= px(700) { px(44) + name } else { px(40) };
        let brand = rect(px(6), top, bw, b);
        let pill = rect(brand.right + px(6), top, x - px(6) - brand.right - px(6), b);
        let eh = measure(f.input, "Ág", 99, false).1;
        let edit = rect(pill.left + px(34), top + (b - eh) / 2, pill.right - pill.left - px(34 + 32), eh);
        let clear = rect(pill.right - px(27), top + px(3), px(24), px(24));

        // Filters on the left, status on the right; what does not fit goes into one last tile.
        let (y, ch) = (top + b + px(6), px(45));
        let sw = measure(f.small, &self.status.borrow().0, 9999, false).0;
        let sw = (sw + px(39)) / px(40) * px(40);
        let status = rect(w - px(16) - sw, y, sw, ch);
        let names: Vec<(usize, i32)> = FILTERS.iter().enumerate().map(|(i, x)| (i, (measure(f.small, t(x.0), 9999, false).0 + px(16)).max(px(54)))).collect();
        let room = status.left - px(12);
        let all: i32 = names.iter().map(|n| n.1 + px(2)).sum::<i32>() + px(6);
        let (mut chips, mut more, mut x) = (vec![], None, px(6));
        let widest = names.iter().map(|n| n.1).max().unwrap_or(0) + px(10);
        for (i, cw) in names {
            if all > room && x + cw + px(2) + widest > room {
                let r = rect(x, y, widest.min(room - x).max(px(40)), ch);
                more = Some(m(r));
                break;
            }
            chips.push((i, m(rect(x, y, cw, ch))));
            x += cw + px(2);
        }

        let card = rect(px(6), y + ch + px(5), w - px(12), h - px(6) - (y + ch + px(5)));
        let head = RECT { bottom: card.top + px(25), ..card };
        let rows = RECT { top: head.bottom + 1, bottom: card.bottom - 1, ..card };
        let (l, rw) = (card.left + px(4), card.right - card.left - px(4 + 12));
        let c = self.cfg.borrow().cols.map(px);
        let (nm, pm) = (px(150), px(110));
        let date = if rw >= nm + pm + c[1] + c[2] { c[2] } else { 0 };
        let size = if rw >= nm + pm + c[1] { c[1].min(rw - nm - pm - date) } else { 0 };
        let name = c[0].min(rw - pm - size - date).max(px(60));
        let at = [0, name, rw - size - date, rw - date, rw].map(|v| l + v);
        let cols = [0, 1, 2, 3].map(|i| {
            let r = m(RECT { left: at[i], right: at[i + 1].max(at[i]), ..head });
            (r.left, r.right)
        });
        let mut splits = vec![(at[1], 0)];
        if size > 0 {
            splits.push((at[2], 1));
        }
        if date > 0 {
            splits.push((at[3], 2));
        }
        splits.iter_mut().for_each(|s| s.0 = if rtl { w - s.0 } else { s.0 });
        let bw = measure(f.bold, t(K::m_install), 9999, false).0 + px(40);
        let button = rect((w - bw) / 2, (rows.top + rows.bottom) / 2 + px(8), bw, px(32));

        *self.geo.borrow_mut() = Rc::new(Geo { w, h, brand: m(brand), pill: m(pill), clear: m(clear), buttons, chips, more, status: m(status), card, head, rows, cols, splits, button });
        self.rows.borrow_mut().clear();
        let e = m(edit);
        unsafe {
            let _ = MoveWindow(self.edit, e.left, e.top, e.right - e.left, e.bottom - e.top, true);
        }
        let mut s = self.scroll.get();
        s.to(s.target, self.max_scroll(), false);
        self.scroll.set(s);
        self.redraw();
    }

    /// What the text on the right of the filters says, and whether it can be clicked.
    pub fn status_now(&self) -> (String, bool) {
        let p = self.eng().phase();
        let r = self.results.borrow().clone();
        let n = self.sel.borrow().len();
        let have = self.eng().index().is_some();
        let s = match &p {
            Phase::Scanning => tf(K::scanning, &[&self.percent()]),
            Phase::Building => t(K::building).into(),
            Phase::NeedAdmin if have && n == 0 => return (t(K::old_data).into(), true),
            Phase::NeedAdmin if !have => String::new(),
            Phase::Error(_) if !have => String::new(),
            _ if !have => t(K::starting).into(),
            _ if n > 0 => {
                let mut sum = 0;
                if n <= 2000 {
                    let g = self.eng().index();
                    if let Some(x) = g.as_ref().filter(|x| x.base.gen == r.gen) {
                        sum = self.sel.borrow().iter().filter_map(|i| r.get(i)).map(|id| x.size(id)).sum::<u64>();
                    }
                }
                let size = if sum > 0 { format!(" · {}", human(sum)) } else { String::new() };
                tf(K::selected, &[&group(n as u64)]) + &size
            }
            _ => tf(K::items, &[&group(r.total as u64)]),
        };
        (s, false)
    }
    fn done(&self) -> f32 {
        let (a, b) = (self.eng().scanned.load(Relaxed), self.eng().scan_total.load(Relaxed));
        (a as f32 / b.max(1) as f32).min(0.99)
    }
    fn percent(&self) -> String {
        format!("{}%", (self.done() * 100.0) as u32)
    }

    /// The text of row `i`, kept while it is on screen.
    pub fn row(&self, i: usize) -> Option<Rc<Row>> {
        if let Some(r) = self.rows.borrow().get(&i) {
            return Some(r.clone());
        }
        let (r, g) = (self.results.borrow().clone(), self.geo.borrow().clone());
        let x = self.eng().index();
        let x = x.as_ref().filter(|x| x.base.gen == r.gen)?;
        let id = r.get(i)?;
        let raw = x.name(id);
        let (mut name, mut path, mut p) = (Vec::new(), Vec::new(), Vec::new());
        wtf8_to_wide(raw, &mut name);
        let parent = x.parent(id);
        x.dir_path(parent, &mut p);
        if x.dir(parent).0 == NONE {
            p.push(b'\\');
        }
        wtf8_to_wide(&p, &mut path);
        let dir = x.is_dir(id);
        let size = if dir { vec![] } else { wide(&human(x.size(id))) };
        let date = wide(&date(x.mtime(id)));
        let icon = self.icons.borrow_mut().get(id, raw, dir, || {
            let mut w = Vec::new();
            wtf8_to_wide(&x.full_path(id), &mut w);
            w.push(0);
            w
        });
        let room = |c: usize| g.cols[c].1 - g.cols[c].0 - self.px(16);
        let (rn, rp) = (room(0) - self.px(24), room(1));
        let f = self.fonts.borrow().clone();
        let mut full = None;
        let out = unsafe {
            let dc = CreateCompatibleDC(None);
            let old = SelectObject(dc, f.ui.into());
            let dx = widths(dc, &name);
            let dots = widths(dc, &[0x2026])[0];
            let mut w = [dx.last().copied().unwrap_or(0), 0, 0, 0];
            let mut m = vec![];
            if !right_to_left(&name) {
                let x = |i: usize| if i == 0 { 0 } else { dx[i - 1] };
                m = marks(&name, &self.eng().query().marks).into_iter().map(|(a, b)| (x(a), x(b))).collect();
            }
            if let Some(n) = fit_end(&name, &dx, dots, rn) {
                full = Some(String::from_utf16_lossy(&name));
                name.truncate(n);
                name.push(0x2026);
                w[0] = if n == 0 { 0 } else { dx[n - 1] } + dots;
                m.iter_mut().for_each(|m| *m = (m.0.min(w[0]), m.1.min(w[0])));
                m.retain(|m| m.0 < m.1);
            }
            let dx = widths(dc, &path);
            w[1] = dx.last().copied().unwrap_or(0);
            if let Some(p) = fit_path(&path, &dx, dots, rp) {
                let mut s = full.unwrap_or_default();
                if !s.is_empty() {
                    s.push('\n');
                }
                full = Some(s + &String::from_utf16_lossy(&path));
                path = p;
                w[1] = widths(dc, &path).last().copied().unwrap_or(0);
            }
            w[2] = widths(dc, &size).last().copied().unwrap_or(0);
            w[3] = widths(dc, &date).last().copied().unwrap_or(0);
            SelectObject(dc, old);
            let _ = DeleteDC(dc);
            Rc::new(Row { name, path, size, date, w, marks: m, icon, dir, full })
        };
        let mut c = self.rows.borrow_mut();
        if c.len() > 300 {
            c.clear();
        }
        c.insert(i, out.clone());
        Some(out)
    }

    /// Position and height of the scroll thumb.
    pub fn thumb(&self) -> Option<(i32, i32)> {
        let (r, most) = (self.geo.borrow().rows, self.max_scroll());
        if most <= 0.0 {
            return None;
        }
        let (track, see) = ((r.bottom - r.top - self.px(8)) as f64, (r.bottom - r.top) as f64);
        let h = (track * see / (most + see)).max(self.px(28) as f64);
        Some((r.top + self.px(4) + ((track - h) * self.scroll.get().pos / most) as i32, h as i32))
    }
    /// The row at `y` and the y of its top edge, both possibly outside the list.
    pub fn row_y(&self, i: usize) -> i32 {
        let top = self.geo.borrow().rows.top + self.px(4);
        (top as i64 + i as i64 * self.row_h() as i64 - self.scroll.get().pos.round() as i64).clamp(-100_000, 100_000) as i32
    }

    pub fn paint(&self, dc: HDC, dirty: RECT) {
        let g = self.geo.borrow().clone();
        let (f, th) = (self.fonts.borrow().clone(), self.look.get());
        let dirty = meet(dirty, rect(0, 0, g.w, g.h));
        if dirty.left >= dirty.right || dirty.top >= dirty.bottom {
            return;
        }
        // Loading icons may call into Explorer code, so do it before the canvas is borrowed.
        let view = meet(dirty, g.rows);
        let mut rows = vec![];
        if view.top < view.bottom {
            let (total, h) = (self.results.borrow().total, self.row_h());
            let mut i = ((self.scroll.get().pos - self.px(4) as f64) / h as f64).floor().max(0.0) as usize;
            while i < total && self.row_y(i) < view.bottom {
                if self.row_y(i) + h > view.top {
                    rows.extend(self.row(i).map(|r| (i, r)));
                }
                i += 1;
            }
        }
        let Ok(mut slot) = self.canvas.try_borrow_mut() else { return };
        if slot.as_ref().is_none_or(|c| (c.w, c.h) != (g.w, g.h)) {
            *slot = None;
            *slot = Canvas::new(g.w, g.h);
        }
        let Some(c) = slot.as_mut() else { return };
        c.clip(dirty);
        c.clear(dirty, th.bar);
        if dirty.top < g.card.top {
            self.paint_top(c, &g, &f, &th);
        }
        if dirty.bottom > g.card.top {
            c.round(g.card, self.px(8) as f32, th.list);
            self.paint_head(c, &g, &f, &th);
            c.clip(view);
            self.paint_rows(c, &g, &f, &th, &rows);
            c.clip(dirty);
            self.paint_over(c, &g, &f, &th);
            c.ring(g.card, self.px(8) as f32, 1.0, th.line.a(0.7));
        }
        let max = unsafe { IsZoomed(self.hwnd).as_bool() };
        let rad = if max { 0.0 } else { corner() * self.dpi.get() as f32 / 96.0 };
        c.finish(rad, (rad > 0.0).then_some(th.line));
        c.clip(rect(0, 0, g.w, g.h));
        c.show(dc, dirty);
    }

    fn paint_top(&self, c: &mut Canvas, g: &Geo, f: &Fonts, th: &Theme) {
        let rtl = lang::now().rtl();
        let b = g.brand;
        c.round(b, self.px(8) as f32, th.hover.a(self.glow(At::Brand)));
        let side = self.px(26);
        let x = if rtl { b.right - self.px(5) - side } else { b.left + self.px(5) };
        crate::boxes::app_icon(c, x, b.top + (b.bottom - b.top - side) / 2, side);
        if b.right - b.left > self.px(44) {
            let t = if rtl { RECT { right: x - self.px(7), ..b } } else { RECT { left: x + side + self.px(7), ..b } };
            c.line(f.bold, TITLE, RECT { bottom: t.top + self.px(17), ..t }, start(rtl), th.text);
            c.line(f.small, VERSION, RECT { top: t.top + self.px(15), ..t }, start(rtl), th.dim);
        }
        let rad = (g.pill.bottom - g.pill.top) as f32 / 2.0;
        c.round(g.pill, rad, th.field);
        let typing = !self.in_list.get();
        c.ring(g.pill, rad, if typing { self.px(3) as f32 / 2.0 } else { 1.0 }, if typing { th.accent.a(0.75) } else { th.line });
        let icon = rect(if rtl { g.pill.right - self.px(34) } else { g.pill.left + self.px(4) }, g.pill.top, self.px(30), g.pill.bottom - g.pill.top);
        c.line(f.icon, glyph::SEARCH, icon, DT_CENTER, if typing { th.accent } else { th.dim });
        let round = |c: &mut Canvas, a: At, r: RECT, color: Rgba| {
            let k = self.glow(a) + if self.down.get() == a { 0.7 } else { 0.0 };
            c.round(r, (r.bottom - r.top) as f32 / 2.0, color.a(k));
        };
        if self.has_text.get() {
            round(c, At::Clear, g.clear, th.hover);
            c.line(f.icon_small, glyph::CLEAR, g.clear, DT_CENTER, th.dim);
        }
        let max = unsafe { IsZoomed(self.hwnd).as_bool() };
        for (a, r) in g.buttons {
            let close = a == At::Close;
            round(c, a, r, if close { th.danger } else { th.hover });
            let sign = match a {
                At::Close => glyph::CLOSE,
                At::Min => glyph::MIN,
                At::Menu => glyph::MORE,
                _ if max => glyph::RESTORE,
                _ => glyph::MAX,
            };
            let color = if close && self.glow(a) > 0.5 { Rgba::rgb(0xFFFFFF) } else { th.text };
            c.line(if a == At::Menu { f.icon } else { f.icon_small }, sign, r, DT_CENTER, color);
        }
        let now = self.filter.get();
        for (i, r) in &g.chips {
            self.chip(c, f, th, At::Chip(*i), *r, FILTERS[*i].2, t(FILTERS[*i].0), *i == now);
        }
        if let Some(r) = &g.more {
            let on = g.chips.len() <= now;
            let (icon, name) = if on { (FILTERS[now].2, t(FILTERS[now].0)) } else { (glyph::MORE, "") };
            self.chip(c, f, th, At::More, *r, icon, name, on);
            let arrow = RECT { top: r.top + self.px(26), ..*r };
            if !on {
                c.line(f.tiny, glyph::DOWN, arrow, DT_CENTER, th.dim);
            }
        }
        let (s, link) = &*self.status.borrow();
        let color = if !*link { th.dim } else { th.accent };
        c.line(f.small, s, g.status, end(rtl), color);
    }
    /// A filter: an icon with its name in small letters below.
    #[allow(clippy::too_many_arguments)]
    fn chip(&self, c: &mut Canvas, f: &Fonts, th: &Theme, a: At, r: RECT, icon: &str, name: &str, on: bool) {
        let rad = self.px(9) as f32;
        if on {
            c.round(r, rad, th.mark.a(0.75));
        }
        c.round(r, rad, th.hover.a(self.glow(a) + if self.down.get() == a { 0.7 } else { 0.0 }));
        let (ink, text) = if on { (th.accent, th.accent) } else { (th.text, th.dim) };
        c.line(f.chip, icon, RECT { top: r.top + self.px(5), bottom: r.top + self.px(25), ..r }, DT_CENTER, ink);
        c.line(f.small, name, RECT { top: r.top + self.px(25), bottom: r.bottom - self.px(3), ..r }, DT_CENTER, text);
    }

    fn paint_head(&self, c: &mut Canvas, g: &Geo, f: &Fonts, th: &Theme) {
        let rtl = lang::now().rtl();
        let (sort, desc) = {
            let c = self.cfg.borrow();
            (c.sort, c.desc)
        };
        for (i, (k, s)) in COLS.iter().enumerate() {
            let (a, b) = g.cols[i];
            if a >= b {
                continue;
            }
            let r = RECT { left: a, right: b, ..g.head };
            if self.hot.get() == At::Head(i) {
                c.round(RECT { top: r.top + self.px(3), bottom: r.bottom - self.px(2), ..r }, self.px(6) as f32, th.hover);
            }
            let on = *s == sort;
            let arrow = if on { self.px(14) } else { 0 };
            let tw = measure(f.small, t(*k), 9999, false).0.min(b - a - self.px(16) - arrow).max(0);
            let to_right = (i == 2) != rtl;
            let x = if to_right { b - self.px(8) - tw } else { a + self.px(8) };
            c.line(f.small, t(*k), rect(x, r.top, tw + 1, r.bottom - r.top), start(rtl), if on { th.text } else { th.dim });
            if on {
                let x = if to_right { x - arrow } else { x + tw };
                c.line(f.tiny, if desc { glyph::DOWN } else { glyph::UP }, rect(x, r.top + 1, arrow, r.bottom - r.top), DT_CENTER, th.accent);
            }
        }
        c.fill(RECT { top: g.head.bottom, bottom: g.head.bottom + 1, left: g.card.left, right: g.card.right }, th.line.a(0.6));
        if let At::Split(i) = self.hot.get() {
            if let Some(s) = g.splits.iter().find(|s| s.1 == i) {
                c.fill(rect(s.0 - 1, g.head.top + self.px(5), self.px(2), g.head.bottom - g.head.top - self.px(10)), th.accent);
            }
        }
    }

    fn paint_rows(&self, c: &mut Canvas, g: &Geo, f: &Fonts, th: &Theme, rows: &[(usize, Rc<Row>)]) {
        let h = self.row_h();
        let (sel, cur, in_list) = (self.sel.borrow(), self.cur.get(), self.in_list.get());
        let first = sel.is_empty() && !in_list && self.has_text.get();
        let n = ((g.rows.bottom - g.rows.top) / h + 2).max(1);
        let mut slot = self.strips.borrow_mut();
        let key = (g.w, h, g.cols, *th);
        if slot.as_ref().is_none_or(|s| s.key != key || s.have.len() != n as usize) {
            *slot = None;
            *slot = Canvas::new(g.w, n * h).map(|canvas| Strips { canvas, key, have: vec![None; n as usize] });
        }
        let Some(s) = slot.as_mut() else { return };
        for (i, row) in rows {
            let back = if sel.has(*i) {
                Some(if in_list { th.sel } else { th.sel_idle })
            } else {
                (self.hot.get() == At::Row(*i) || (first && *i == 0)).then_some(th.hover)
            };
            let ring = in_list && cur == *i && self.keys.get();
            let k = i % n as usize;
            let y = k as i32 * h;
            if !matches!(&s.have[k], Some((r, b, o)) if Rc::ptr_eq(r, row) && (*b, *o) == (back, ring)) {
                s.canvas.clip(rect(0, y, g.w, h));
                s.canvas.clear(rect(0, y, g.w, h), th.list);
                self.paint_row(&mut s.canvas, g, f, th, row, y, back, ring);
                s.have[k] = Some((row.clone(), back, ring));
            }
            c.copy(&s.canvas, y, RECT { left: g.rows.left, right: g.rows.right, top: self.row_y(*i), bottom: self.row_y(*i) + h });
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn paint_row(&self, c: &mut Canvas, g: &Geo, f: &Fonts, th: &Theme, row: &Row, y: i32, back: Option<Rgba>, ring: bool) {
        let (rtl, h) = (lang::now().rtl(), self.row_h());
        let th_ = measure(f.ui, "Ág", 99, false).1;
        let (iw, ih) = self.icon_size;
        let l = g.cols.iter().filter(|c| c.0 < c.1).map(|c| c.0).min().unwrap_or(0);
        let r = g.cols.iter().map(|c| c.1).max().unwrap_or(0);
        let all = rect(l, y, r - l, h);
        let rad = self.px(6) as f32;
        if let Some(b) = back {
            c.round(all, rad, b);
        }
        if ring {
            c.ring(all, rad, self.px(3) as f32 / 2.0, th.accent);
        }
        let ty = y + (h - th_) / 2;
        let text = [&row.name, &row.path, &row.size, &row.date];
        for k in 0..4 {
            let (a, b) = g.cols[k];
            if a >= b {
                continue;
            }
            let pad = self.px(8);
            let mut x = if (k == 2) != rtl { b - pad - row.w[k] } else { a + pad };
            if k == 0 {
                let gap = self.px(24);
                let ix = if rtl { b - pad - (self.px(16) + iw) / 2 } else { a + pad + (self.px(16) - iw) / 2 };
                unsafe {
                    let _ = ImageList_Draw(HIMAGELIST(self.images), row.icon, c.dc, ix, y + (h - ih + 1) / 2, ILD_TRANSPARENT);
                }
                x += if rtl { -gap } else { gap };
                for m in &row.marks {
                    c.round(rect(x + m.0 - 1, ty, m.1 - m.0 + 2, th_), self.px(3) as f32, th.mark);
                }
            }
            // Long sizes and dates are cut at the column edge, names and paths already fit.
            c.put(f.ui, text[k], x, ty, Some(RECT { left: a, right: b, top: y, bottom: y + h }), if k == 0 { th.text } else { th.dim });
        }
    }

    /// Scroll bar, progress, messages: whatever floats above the rows.
    fn paint_over(&self, c: &mut Canvas, g: &Geo, f: &Fonts, th: &Theme) {
        let rtl = lang::now().rtl();
        if let Some((y, h)) = self.thumb() {
            let wide = self.glow(At::Bar);
            let w = self.px(4) as f32 + self.px(4) as f32 * wide;
            let x = if rtl { g.card.left + self.px(3) } else { g.card.right - self.px(3) - w as i32 };
            c.round(rect(x, y, w as i32, h), w / 2.0, th.dim.a(0.45 + 0.3 * wide));
        }
        let (p, r) = (self.eng().phase(), self.results.borrow().clone());
        let busy = matches!(p, Phase::Scanning | Phase::Building | Phase::Starting);
        let have = self.eng().index().is_some();
        let done = if p == Phase::Scanning { self.done() } else { 1.0 };
        let mid = (g.rows.top + g.rows.bottom) / 2;
        if busy && have && p != Phase::Starting {
            let w = ((g.card.right - g.card.left) as f32 * done) as i32;
            let x = if rtl { g.card.right - w } else { g.card.left };
            c.fill(rect(x, g.head.bottom - self.px(1), w, self.px(2)), th.accent);
        }
        if r.total == 0 {
            let say = match &p {
                Phase::NeedAdmin if !have => t(K::no_access).to_string(),
                Phase::Error(e) => e.clone(),
                _ if busy && !have => self.status.borrow().0.clone(),
                _ if have && self.has_text.get() && !self.waiting.get() => t(K::nothing).to_string(),
                _ => String::new(),
            };
            let pad = self.px(30);
            let box_ = RECT { left: g.card.left + pad, right: g.card.right - pad, top: mid - self.px(44), bottom: mid - self.px(4) };
            if !say.is_empty() && box_.top - g.rows.top > self.px(56) {
                let sign = if busy { glyph::CLOCK } else if p == Phase::NeedAdmin && !have { glyph::SHIELD } else { glyph::SEARCH };
                c.line(f.big, sign, RECT { top: box_.top - self.px(50), bottom: box_.top - self.px(10), ..box_ }, DT_CENTER, th.dim.a(0.8));
            }
            c.text(f.ui, &wide(&say), box_, DT_CENTER | DT_WORDBREAK | if rtl { DT_RTLREADING } else { DRAW_TEXT_FORMAT(0) }, th.dim);
            if busy && !have {
                let t = rect((g.w - self.px(220)) / 2, mid, self.px(220), self.px(4));
                c.round(t, self.px(2) as f32, th.hover);
                c.round(RECT { right: t.left + ((t.right - t.left) as f32 * done) as i32, ..t }, self.px(2) as f32, th.accent);
            }
            if p == Phase::NeedAdmin && !have {
                let rad = (g.button.bottom - g.button.top) as f32 / 2.0;
                c.round(g.button, rad, th.accent);
                c.round(g.button, rad, th.text.a(0.14 * self.glow(At::Button)));
                c.line(f.bold, t(K::m_install), g.button, DT_CENTER, th.on_accent);
            }
        }
        if let Some((_, h)) = self.rename.get() {
            let mut r = RECT::default();
            unsafe {
                let _ = GetWindowRect(h, &mut r);
                let mut p = POINT { x: r.left, y: r.top };
                let _ = ScreenToClient(self.hwnd, &mut p);
                let (w, h) = (r.right - r.left, r.bottom - r.top);
                let o = self.px(4);
                let b = rect(p.x - o, p.y - self.px(2), w + 2 * o, h + 2 * self.px(2));
                c.round(b, self.px(5) as f32, th.field);
                c.ring(b, self.px(5) as f32, self.px(3) as f32 / 2.0, th.accent);
            }
        }
        let note = self.toast.borrow();
        if !note.is_empty() {
            let (tw, lh) = measure(f.ui, &note, g.w - self.px(90), true);
            let (w, h) = (tw + self.px(32), lh + self.px(14));
            let r = rect((g.w - w) / 2, g.card.bottom - h - self.px(12), w, h);
            let rad = (h as f32 / 2.0).min(self.px(16) as f32);
            c.round(r, rad, th.text);
            let t = RECT { left: r.left + self.px(16), right: r.right - self.px(15), top: r.top + self.px(7), bottom: r.bottom };
            c.text(f.ui, &wide(&note), t, DT_CENTER | DT_WORDBREAK, th.list);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finding_marks() {
        let m = |n: &str, w: &[&str]| {
            let n: Vec<u16> = n.encode_utf16().collect();
            marks(&n, &w.iter().map(|w| crate::fold::fold(w.as_bytes())).collect::<Vec<_>>())
        };
        assert_eq!(m("Tài liệu tải.txt", &["tai"]), [(0, 3), (9, 12)]);
        assert_eq!(m("abcabc", &["abc", "bca"]), [(0, 6)]);
        assert_eq!(m("re\u{301}sume\u{301}", &["resume"]), [(0, 8)]);
        assert_eq!(m("😀x", &["x"]), [(2, 3)]);
        assert_eq!(m("한국어", &["하"]), [(0, 1)]);
        assert_eq!(m("Große", &["gros"]), [(0, 4)]);
        assert!(m("", &["x"]).is_empty() && m("a", &[""]).is_empty());
        assert!(right_to_left(&"ملف.txt".encode_utf16().collect::<Vec<_>>()));
    }
}
