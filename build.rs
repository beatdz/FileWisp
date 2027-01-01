use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=lang");
    langs();
    embed_resource::compile_for("assets/app.rc", ["FileWisp"], embed_resource::NONE).manifest_required().unwrap();
}

/// Collects `lang/*.txt` into one table, so adding a language is just adding a file.
/// Each file starts with two lines: `# name:` with the native name and `# search:` with the words people
/// may type to find it, English name first.
fn langs() {
    let root = env::var("CARGO_MANIFEST_DIR").unwrap();
    let mut v = vec![];
    for f in fs::read_dir(Path::new(&root).join("lang")).unwrap().flatten() {
        let p = f.path();
        if p.extension().is_some_and(|e| e == "txt") {
            let tag = p.file_stem().unwrap().to_str().unwrap().to_string();
            let text = fs::read_to_string(&p).unwrap();
            let head = |k: &str| text.trim_start_matches('\u{feff}').lines().take(2).find_map(|l| l.strip_prefix(k)).unwrap_or("").trim().to_string();
            let name = head("# name:");
            v.push((name.to_lowercase(), name, tag, head("# search:"), p.to_str().unwrap().to_string()));
        }
    }
    v.sort();
    let rows: String = v.iter().map(|(_, name, tag, find, p)| format!("Lang {{ tag: {tag:?}, name: {name:?}, search: {find:?}, text: include_str!({p:?}) }},\n")).collect();
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("langs.rs"), format!("pub static LANGS: &[Lang] = &[\n{rows}];\n")).unwrap();
}
