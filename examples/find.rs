//! find <index file> [-s name|path|size|date] [-d] [-n rows] [-r repetitions] <query>...
use filewisp::{index::*, query::*, search::*, util::*};
fn main() {
    let mut a = std::env::args().skip(1);
    let x = Index::new(Base::open(a.next().unwrap().as_ref()).unwrap());
    let (mut sort, mut desc, mut n, mut reps) = (Sort::Name, false, 5, 5);
    while let Some(k) = a.next() {
        match &k[..] {
            "-s" => sort = match &a.next().unwrap()[..] { "path" => Sort::Path, "size" => Sort::Size, "date" => Sort::Date, _ => Sort::Name },
            "-d" => desc = true,
            "-n" => n = a.next().unwrap().parse().unwrap(),
            "-r" => reps = a.next().unwrap().parse().unwrap(),
            text => {
                let q = Query::parse(text, Opts::default(), &x.base.hist);
                let mut t: Vec<u32> = (0..reps).map(|_| search(&x, &q, sort, desc, &|| false).unwrap().micros).collect();
                let first = t[0];
                t.sort();
                let r = search(&x, &q, sort, desc, &|| false).unwrap();
                println!("[{text}] {} results | first {:.1} ms, median {:.1} ms | {} KB", r.total, first as f32 / 1e3, t[t.len() / 2] as f32 / 1e3, r.memory() >> 10);
                for i in 0..n.min(r.total) {
                    let id = r.get(i).unwrap();
                    assert_eq!(r.row_of(id), Some(i));
                    let mut w = vec![];
                    wtf8_to_wide(&x.full_path(id), &mut w);
                    println!("    {:>14}  {}", x.size(id), String::from_utf16_lossy(&w));
                }
            }
        }
    }
}
