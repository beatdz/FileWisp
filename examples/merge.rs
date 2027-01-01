//! merge <index> <overlay> <output file>: measures time and peak RAM of merging, then compares the result.
use std::time::Instant;
use filewisp::{index::*, query::*, search::*, util::calm};
use windows::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess};
fn peak() -> usize {
    let mut m = PROCESS_MEMORY_COUNTERS::default();
    unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut m, size_of_val(&m) as u32).unwrap() };
    m.PeakPagefileUsage >> 20
}
fn main() {
    calm();
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut x = Index::new(Base::open(a[0].as_ref()).unwrap());
    x.load_overlay(a[1].as_ref()).unwrap();
    println!("{} entries, overlay {}, peak RAM {} MB", x.live(), x.overlay(), peak());
    let t = Instant::now();
    merge(&x, a[2].as_ref(), 7).unwrap();
    println!("merged in {:?}, peak RAM {} MB", t.elapsed(), peak());
    let y = Index::new(Base::open(a[2].as_ref()).unwrap());
    // Row by row in name order: same name, size and date; every 50th row the whole path too.
    let all = |x: &Index| search(x, &Query::default(), Sort::Name, false, &|| false).unwrap();
    let (p, q) = (all(&x), all(&y));
    assert_eq!(p.total, q.total);
    let mut bad = 0;
    let mut i = 0;
    // Entries of the same name may have changed places, so compare them as a group.
    while i < p.total {
        let n = x.name(p.get(i).unwrap()).to_vec();
        let mut j = i;
        let (mut u, mut v) = (vec![], vec![]);
        while j < p.total && x.name(p.get(j).unwrap()) == n {
            let (e, f) = (p.get(j).unwrap(), q.get(j).unwrap());
            let deep = i % 50 == 0 && j - i < 200_000;
            u.push((x.size(e), x.mtime(e), x.is_dir(e), if deep { x.full_path(e) } else { vec![] }));
            v.push((y.size(f), y.mtime(f), y.is_dir(f), if deep { y.full_path(f) } else { vec![] }));
            j += 1;
        }
        u.sort_unstable();
        v.sort_unstable();
        bad += (u != v) as usize;
        i = j;
    }
    println!("compared {} entries: {bad} groups differ", p.total);
}
