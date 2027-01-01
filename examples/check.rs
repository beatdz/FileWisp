//! check <index file> <query>...: compares the fast search with checking entries one by one.
use std::sync::atomic::*;
use filewisp::{index::*, query::*, search::*};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let x = Index::new(Base::open(a[0].as_ref()).unwrap());
    let n = x.base.len() as u32;
    for text in &a[1..] {
        let q = Query::parse(text, Opts::default(), &x.base.hist);
        let r = search(&x, &q, Sort::Name, false, &|| false).unwrap();
        // A sample of 1 in 7 entries is quicker; the query decides which ones.
        let (bad, seen) = (AtomicUsize::new(0), AtomicUsize::new(0));
        std::thread::scope(|s| {
            for t in 0..8u32 {
                let (x, q, r, bad, seen) = (&x, &q, &r, &bad, &seen);
                s.spawn(move || {
                    let mut tmp = vec![];
                    for id in (t * 7 + text.len() as u32 % 7..n).step_by(56) {
                        let slow = q.matches(x, id, &mut tmp);
                        seen.fetch_add(slow as usize, Ordering::Relaxed);
                        if slow != r.row_of(id).is_some() && bad.fetch_add(1, Ordering::Relaxed) < 3 {
                            println!("  DIFFERENT {} slow={slow}", String::from_utf8_lossy(&x.full_path(id)));
                        }
                    }
                });
            }
        });
        println!("{} [{text}] {} results, {} hits in the sample, {} different", if bad.load(Ordering::Relaxed) == 0 { "OK " } else { "BAD" }, r.total, seen.load(Ordering::Relaxed), bad.load(Ordering::Relaxed));
    }
}
