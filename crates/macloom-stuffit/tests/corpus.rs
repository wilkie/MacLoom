//! Every StuffIt archive the corpus has fetched (`corpus/downloads/`, not
//! committed) read whole, every fork's check agreeing; nothing to do where
//! none has been fetched.

use std::path::Path;

fn archives(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            archives(&p, out);
        } else if p
            .extension()
            .and_then(|x| x.to_str())
            .is_some_and(|x| x.eq_ignore_ascii_case("sit"))
        {
            out.push(p);
        }
    }
}

#[test]
fn every_fetched_archive() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/downloads");
    let mut found = Vec::new();
    archives(&root, &mut found);
    found.sort();
    let mut failed = Vec::new();
    for p in &found {
        let bytes = std::fs::read(p).unwrap();
        match macloom_stuffit::read(&bytes) {
            Ok(files) => assert!(!files.is_empty(), "{}: no files", p.display()),
            Err(e) => failed.push(format!("{}: {e}", p.display())),
        }
    }
    assert!(
        failed.is_empty(),
        "{} of {} archives:\n{}",
        failed.len(),
        found.len(),
        failed.join("\n")
    );
}
