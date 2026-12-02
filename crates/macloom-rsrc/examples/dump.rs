//! Lists the resources of a MacBinary file's resource fork, and `CODE` 0's
//! jump table: `cargo run -p macloom-rsrc --example dump -- FILE.bin`.

use macloom_rsrc::code::JumpTable;
use macloom_rsrc::{Fork, OsType};

fn main() {
    let path = std::env::args().nth(1).expect("a MacBinary file");
    let bytes = std::fs::read(&path).expect("readable");
    // MacBinary: a 128-byte header, the data fork padded to 128, then the
    // resource fork. The forks' lengths at 0x53 and 0x57.
    let long = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    let (data, rsrc) = (long(0x53), long(0x57));
    let start = 128 + data.div_ceil(128) * 128;
    let fork = Fork::parse(&bytes[start..start + rsrc]).expect("a resource fork");
    for r in &fork.resources {
        let name = r
            .name
            .as_ref()
            .map(|n| String::from_utf8_lossy(n).into_owned())
            .unwrap_or_default();
        println!(
            "{:?} {:>6} {:>6} bytes  attrs {:02x}  {name}",
            r.kind,
            r.id,
            r.data.len(),
            r.attributes
        );
    }
    if let Some(code0) = fork.get(OsType::new(b"CODE"), 0) {
        let t = JumpTable::parse(&code0.data).expect("CODE 0");
        println!(
            "CODE 0: above A5 {}, below A5 {}, offset {}, {} entries",
            t.above_a5,
            t.below_a5,
            t.offset,
            t.entries.len()
        );
        for e in t.entries.iter().take(8) {
            println!("  {e:?}");
        }
    }
}
