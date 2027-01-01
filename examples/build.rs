//! build <folder with .scan files> <index file>: builds an index from what the `dump` example wrote.
use std::time::Instant;
use filewisp::{index::*, proto::*};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let t = Instant::now();
    let mut b = Builder::new();
    for l in ["C", "D", "E"] {
        let Ok(f) = std::fs::File::open(format!("{}/{l}.scan", a[1])) else { continue };
        let mut r = std::io::BufReader::with_capacity(1 << 20, f);
        let mut buf = Vec::new();
        assert_eq!(read_frame(&mut r, &mut buf).unwrap(), F_VOL);
        let v = b.volume(&VolInfo::decode(&buf)).unwrap();
        loop {
            match read_frame(&mut r, &mut buf).unwrap() {
                F_RECS => RecIter(&buf).for_each(|x| b.add(v, &x).unwrap()),
                F_END => break b.set_usn(v, u64_at(&buf, 0), u64_at(&buf, 8) as i64),
                k => panic!("frame {k}"),
            }
        }
        println!("{l}: {} entries so far, {:?}", b.entries(), t.elapsed());
    }
    let t2 = Instant::now();
    b.finish(a[2].as_ref(), 1).unwrap();
    println!("finish {:?}", t2.elapsed());
    let x = Base::open(a[2].as_ref()).unwrap();
    println!("entries {} | different names {} | folders {} | index file {} MB", x.len(), x.names(), x.dirs(), std::fs::metadata(&a[2]).unwrap().len() >> 20);
}
