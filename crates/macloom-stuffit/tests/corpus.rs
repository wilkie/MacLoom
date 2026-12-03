//! Every StuffIt archive the corpus has fetched (`corpus/downloads/`, not
//! committed) read whole, every fork's check agreeing; nothing to do where
//! none has been fetched.

use std::path::Path;

/// Archives damaged as fetched, each failing its fork's CRC: Jaz Install
/// 4.3's data fork (method 13, its codes the commonest layout) ends three
/// bytes past its length with no end marker -- a flipped bit the code
/// resynchronised after. Its MD5 is archive.org's own. Each must still
/// fail so: one that reads comes off the list.
const DAMAGED: &[&str] = &["Jaz_Install_4.3.img_.sit"];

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
        let damaged = p
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| DAMAGED.contains(&n));
        match macloom_stuffit::read(&bytes) {
            Ok(_) if damaged => failed.push(format!("{}: reads now", p.display())),
            Ok(files) => assert!(!files.is_empty(), "{}: no files", p.display()),
            Err(e) if damaged && e.contains("CRC does not agree") => {}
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
