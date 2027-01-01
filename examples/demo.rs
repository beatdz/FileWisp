//! demo <folder>: writes a small made-up index, for screenshots and for looking at the interface in another language
//! without reading a real drive. Start FileWisp with %LOCALAPPDATA% set to the parent of <folder> to see it.
use filewisp::{index::*, proto::*};

const MB: u64 = 1 << 20;
/// Path, size. A path that ends with `\` is an empty folder.
const FILES: &[(&str, u64)] = &[
    (r"Users\Anna\Documents\Report 2026.docx", 84_512),
    (r"Users\Anna\Documents\Report 2026 final.docx", 91_337),
    (r"Users\Anna\Documents\Report 2026.pdf", 2 * MB),
    (r"Users\Anna\Documents\Work\Monthly report.xlsx", 48_120),
    (r"Users\Anna\Documents\Work\Sales report Q4.pptx", 6 * MB),
    (r"Users\Anna\Documents\Work\Reports\Report - January.pdf", 412_000),
    (r"Users\Anna\Documents\Work\Reports\Report - February.pdf", 398_211),
    (r"Users\Anna\Documents\Work\Reports\Report - March.pdf", 455_870),
    (r"Users\Anna\Documents\Résumé.docx", 31_200),
    (r"Users\Anna\Documents\Budget.xlsx", 22_810),
    (r"Users\Anna\Documents\School\Book report.odt", 18_333),
    (r"Users\Anna\Documents\Recipes\Crème brûlée.txt", 1_240),
    (r"Users\Anna\Pictures\Report cover.png", 3 * MB),
    (r"Users\Anna\Pictures\2026\Beach.jpg", 4 * MB),
    (r"Users\Anna\Pictures\2026\Mountains.jpg", 5 * MB),
    (r"Users\Anna\Pictures\2026\Família.jpg", 4 * MB),
    (r"Users\Anna\Music\Morning song.mp3", 7 * MB),
    (r"Users\Anna\Videos\Birthday.mp4", 812 * MB),
    (r"Users\Anna\Videos\Weather report.mp4", 246 * MB),
    (r"Users\Anna\Downloads\report-template.zip", 940_000),
    (r"Users\Anna\Downloads\Setup.exe", 58 * MB),
    (r"Users\Anna\Desktop\Shopping list.txt", 312),
    (r"Users\Anna\Desktop\報告書.docx", 52_480),
    (r"Users\Anna\Desktop\Отчёт 2026.docx", 47_100),
    (r"Users\Anna\Desktop\Báo cáo 2026.docx", 39_870),
    (r"Users\Anna\Desktop\보고서.hwp", 61_240),
    (r"Users\Anna\Desktop\تقرير 2026.docx", 44_020),
    (r"Projects\Garden\Plan.pdf", MB),
    (r"Projects\Garden\Photos\", 0),
];

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("demo <folder>"));
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = Builder::new();
    let v = b.volume(&VolInfo { letter: b'C', serial: 1, journal: 1, next_usn: 1, ..Default::default() }).unwrap();
    // 2026-12-30 18:20 UTC in seconds since 1980, going back a few hours per file.
    let now = 1_482_690_000u32;
    let mut dirs = vec![(String::new(), 5u32)];
    let mut next = 20;
    for (i, (path, size)) in FILES.iter().enumerate() {
        let (mut at, mut parent) = (String::new(), 5);
        let parts: Vec<&str> = path.split('\\').collect();
        for (k, name) in parts.iter().enumerate().filter(|p| !p.1.is_empty()) {
            at = format!("{at}\\{name}");
            if let Some(d) = dirs.iter().find(|d| d.0 == at) {
                parent = d.1;
                continue;
            }
            next += 1;
            let dir = k + 1 < parts.len();
            let mtime = now - (i as u32 * 7 + k as u32) * 9_431;
            let flags = if dir { R_DIR } else { 0 };
            b.add(v, &Rec { flags, rec: next, seq: 1, prec: parent, pseq: 1, size: *size, mtime, name: name.as_bytes() }).unwrap();
            if dir {
                dirs.push((at.clone(), next));
                parent = next;
            }
        }
    }
    b.set_usn(v, 1, 1);
    b.finish(&dir.join("0000000000000001.idx"), 1).unwrap();
    println!("{} entries", Base::open(&dir.join("0000000000000001.idx")).unwrap().len());
}
