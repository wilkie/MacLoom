//! Dumps the start of each CODE segment of a MacBinary application:
//! `cargo run -p macloom-rsrc --example code -- FILE.bin`.

use macloom_rsrc::{Fork, OsType};

fn main() {
    let path = std::env::args().nth(1).expect("a MacBinary file");
    let bytes = std::fs::read(&path).expect("readable");
    let long = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    let (data, rsrc) = (long(0x53), long(0x57));
    let start = 128 + data.div_ceil(128) * 128;
    let fork = Fork::parse(&bytes[start..start + rsrc]).expect("a resource fork");
    for r in fork
        .resources
        .iter()
        .filter(|r| r.kind == OsType::new(b"CODE"))
    {
        let head: Vec<String> = r.data.iter().take(48).map(|b| format!("{b:02x}")).collect();
        println!("CODE {} ({} bytes): {}", r.id, r.data.len(), head.join(" "));
    }
}
