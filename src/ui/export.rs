//! Saving the result list to a file.

use crate::engine::Engine;
use crate::format::{iso, locale};
use crate::lang::{t, K};
use crate::search::Results;
use std::io::{BufWriter, Error, Result, Write};
use std::path::Path;

pub fn write_list(e: &Engine, r: &Results, to: &Path) -> Result<()> {
    let csv = !to.extension().is_some_and(|x| x.eq_ignore_ascii_case("txt"));
    let mut f = BufWriter::new(std::fs::File::create(to)?);
    // Excel splits columns at the list separator of the region, often a semicolon.
    let s = locale(windows::Win32::Globalization::LOCALE_SLIST);
    let s = if s.is_empty() { "," } else { &s[..] };
    f.write_all("\u{feff}".as_bytes())?;
    if csv {
        write!(f, "{}{s}{}{s}{}{s}{}\r\n", t(K::c_path), t(K::x_type), t(K::x_size), t(K::c_date))?;
    }
    // Small batches, so that index updates can get in between.
    for from in (0..r.total).step_by(20_000) {
        let g = e.index();
        let x = g.as_ref().filter(|x| x.base.gen == r.gen).ok_or_else(|| Error::other(t(K::e_rebuilt)))?;
        for id in (from..r.total.min(from + 20_000)).filter_map(|i| r.get(i)).filter(|id| x.alive(*id)) {
            let p = x.full_path(id);
            let p = String::from_utf8_lossy(&p);
            if !csv {
                write!(f, "{p}\r\n")?;
            } else if x.is_dir(id) {
                write!(f, "\"{p}\"{s}{}{s}{s}{}\r\n", t(K::x_folder), iso(x.mtime(id)))?;
            } else {
                write!(f, "\"{p}\"{s}{}{s}{}{s}{}\r\n", t(K::x_file), x.size(id), iso(x.mtime(id)))?;
            }
        }
    }
    f.flush()
}
