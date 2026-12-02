//! A StuffIt archive's files listed, or one written out as MacBinary.
//!
//!   cargo run -p macloom-stuffit --example sit -- ARCHIVE.sit
//!   cargo run -p macloom-stuffit --example sit -- ARCHIVE.sit 'Folder:Name' OUT.bin

use macloom_rsrc::macbinary::Writer;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let Some(path) = args.get(1) else {
        eprintln!("usage: sit ARCHIVE [PATH OUT.bin]");
        std::process::exit(2);
    };
    let bytes = std::fs::read(path).expect("read the archive");
    let files = match macloom_stuffit::read(&bytes) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("{path}: {e}");
            std::process::exit(1);
        }
    };
    if let (Some(want), Some(out)) = (args.get(2), args.get(3)) {
        let Some(f) = files.iter().find(|f| f.path_string() == *want) else {
            eprintln!("{path}: no {want}");
            std::process::exit(1);
        };
        let w = Writer {
            name: f.name(),
            kind: f.file_type,
            creator: f.creator,
            finder_flags: f.finder_flags,
            created: f.created,
            modified: f.modified,
            data: &f.data,
            resource: &f.resource,
        };
        std::fs::write(out, w.write()).expect("write");
        return;
    }
    for f in &files {
        println!(
            "{}/{} {:>8} {:>8}  {}",
            String::from_utf8_lossy(&f.file_type),
            String::from_utf8_lossy(&f.creator),
            f.data.len(),
            f.resource.len(),
            f.path_string()
        );
    }
}
