//! Runs a Mac application on MacLoom and says what happened: how it stopped,
//! the traps it called, those answered only as stubs, and the files it wrote.
//!
//!   cargo run -p macloom-toolbox --example run -- APP.bin [--calls] [--save DIR] [--system SYSTEM.bin]
//!   cargo run -p macloom-toolbox --example run -- DISK.raw --app 'System Folder:Probe' [...]
//!       [--ticks N] [--screen FILE] [--mouse V,H] [--steps T,K,A,B;...]
//!       [--dump-file :PATH] [--time T,D,M] [--peek ADDR,LEN]

use macloom_rsrc::Fork;
use macloom_rsrc::macbinary::MacBinary;
use macloom_toolbox::traps::KEPT;

fn name(word: u16) -> String {
    let base = if word & 0x0800 != 0 {
        word & 0xFBFF
    } else {
        word & 0xF8FF
    };
    KEPT.iter()
        .find(|k| k.word & if k.word & 0x0800 != 0 { 0xFBFF } else { 0xF8FF } == base)
        .map_or_else(|| format!("${word:04X}"), |k| k.name.to_string())
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("an application, as MacBinary, or a disk image with --app");
    // `--app PATH`: the first argument is a disk image, and the application
    // is at PATH on it (`System Folder:Probe`); the System is the volume's.
    let app_path = std::env::args().skip_while(|a| a != "--app").nth(1);
    let mut mac = if let Some(app_path) = app_path {
        let image = std::fs::read(&path).expect("readable");
        macloom_toolbox::launch_from_disk(image, app_path.as_bytes()).expect("launched")
    } else {
        let file = MacBinary::parse(&std::fs::read(&path).expect("readable")).expect("MacBinary");
        let fork = Fork::parse(&file.resource).expect("a resource fork");
        let app_name = String::from_utf8_lossy(&file.name).into_owned();
        // The System file, as MacBinary, where `--system FILE` names one.
        let system = std::env::args()
            .skip_while(|a| a != "--system")
            .nth(1)
            .map(|p| MacBinary::parse(&std::fs::read(p).expect("readable")).expect("MacBinary"))
            .map(|m| Fork::parse(&m.resource).expect("a resource fork"));
        macloom_toolbox::launch_with(fork, &app_name, system).expect("launched")
    };
    // `--ticks N`: run that long on the clock, as a corpus program is run to
    // a moment of its life; else until it stops, within 50 million
    // instructions.
    let ticks = std::env::args()
        .skip_while(|a| a != "--ticks")
        .nth(1)
        .map(|t| t.parse::<u64>().expect("a number of ticks"));
    let budget = ticks.map_or(500_000_000, |t| t * macloom_toolbox::devices::TICK);
    set_clock(&mut mac, ticks);
    // `--steps T,K,A,B;...`: a timeline played from the launch, as the
    // oracle plays a corpus program's (dump-records.lua's INPUT_STEPS).
    if let Some(steps) = std::env::args().skip_while(|a| a != "--steps").nth(1) {
        for step in steps.split(';').filter(|s| !s.is_empty()) {
            let n: Vec<i32> = step
                .split(',')
                .map(|x| x.parse().expect("a number"))
                .collect();
            mac.input
                .script
                .push((n[0] as u32, n[1] as u16, n[2] as u16, n[3] as u16));
        }
    }
    // `--mouse V,H`: the mouse kept there, as the oracle parks it for a
    // corpus program's screen (record.mjs --app parks it at 330,500).
    if let Some(at) = std::env::args().skip_while(|a| a != "--mouse").nth(1) {
        let (v, h) = at.split_once(',').expect("V,H");
        let place = (u32::from(v.parse::<u16>().expect("v")) << 16)
            | u32::from(h.parse::<u16>().expect("h"));
        for g in [0x828, 0x82C, 0x830] {
            mac.set_long(g, place);
        }
    }
    let stop = mac.run(budget);
    let r = &mac.cpu.registers;
    println!(
        "stopped: {stop:?} at pc ${:08X}, a5 ${:08X}, sp ${:08X}",
        r.pc,
        r.a[5],
        r.sp()
    );
    if let Some((from, to)) = mac.cpu.wild_jump {
        println!("wild jump: from ${from:08X} to ${to:08X}");
    }
    println!(
        "clock: Ticks {}, Time {}",
        mac.long(macloom_machine::lowmem::TICKS),
        mac.long(macloom_toolbox::devices::TIME)
    );
    peek(&mac);
    println!("{} trap calls", mac.calls.len());
    if std::env::args().any(|a| a == "--calls") {
        for w in &mac.calls {
            println!("  {} ${:04X}", name(*w), w);
        }
    }
    for (w, n) in &mac.stubbed {
        println!("  stub: {} x{n}", name(*w));
    }
    // `--screen FILE`: the screen as it stands -- 342 rows of 64 bytes, as
    // the oracle reads a corpus program's (scripts/oracle/record.mjs --app).
    if let Some(file) = std::env::args().skip_while(|a| a != "--screen").nth(1) {
        std::fs::write(&file, mac.screen()).expect("written");
        println!("screen written to {file}");
    }
    // `--dump-file PATH`, as often as wanted: a file on the volume as the
    // run left it (`:n`, from the root), one line of JSON -- what
    // scripts/corpus/screen.mjs compares with the Mac's disk after its run.
    let wanted = std::env::args().collect::<Vec<_>>();
    for path in wanted
        .windows(2)
        .filter(|w| w[0] == "--dump-file")
        .map(|w| &w[1])
    {
        println!("dump-file {}", dump_file(&mac, path));
    }
    let save = std::env::args().skip_while(|a| a != "--save").nth(1);
    // A probe's records, where it told of them (oracle/probes/probe.h).
    let scratch = macloom_machine::lowmem::APPL_SCRATCH;
    if mac.long(scratch) == 0x5052_4245 {
        let records = mac.bytes(
            mac.long(scratch + 4) & 0x00FF_FFFF,
            mac.long(scratch + 8) as usize,
        );
        println!("probe records: {} bytes", records.len());
        if let Some(dir) = &save {
            std::fs::write(std::path::Path::new(dir).join("records.out"), &records).expect("saved");
        }
    }
    for (file, bytes) in &mac.volume.files {
        let name = String::from_utf8_lossy(file).into_owned();
        println!("file {name}: {} bytes", bytes.len());
        if let Some(dir) = &save {
            std::fs::write(std::path::Path::new(dir).join(&name), bytes).expect("saved");
        }
    }
}

/// A file on the mounted volume: its path, type, creator, Finder flags and
/// forks (hex), as JSON; `{"path":..,"missing":true}` where it is not.
fn dump_file(mac: &macloom_toolbox::Mac, path: &str) -> String {
    let hex = |b: &[u8]| {
        b.iter().fold(String::new(), |mut s, x| {
            use std::fmt::Write;
            let _ = write!(s, "{x:02x}");
            s
        })
    };
    let text = |b: &[u8]| b.iter().map(|&c| char::from(c)).collect::<String>();
    let missing = format!("{{\"path\":{path:?},\"missing\":true}}");
    let Some(disk) = &mac.disk else {
        return missing;
    };
    let Some(entry) = disk.volume.path(path.as_bytes()) else {
        return missing;
    };
    let macloom_hfs::Kind::File(f) = &entry.kind else {
        return missing;
    };
    let data = disk
        .volume
        .fork(f, macloom_hfs::Fork::Data)
        .unwrap_or_default();
    let rsrc = disk
        .volume
        .fork(f, macloom_hfs::Fork::Resource)
        .unwrap_or_default();
    format!(
        "{{\"path\":{path:?},\"type\":{:?},\"creator\":{:?},\"flags\":{},\"data\":\"{}\",\"rsrc\":\"{}\"}}",
        text(&f.file_type),
        text(&f.creator),
        f.finder_flags,
        hex(&data),
        hex(&rsrc)
    )
}

/// The clock set by `--time`.
fn set_clock(mac: &mut macloom_toolbox::Mac, ticks: Option<u64>) {
    // `--time T,D,M`: the Mac's clock as its screen was taken, M ticks
    // after the program's launch (else at the end of `--ticks`): `Time`
    // T, having gone on D ticks before. MacLoom's clock goes on at the same
    // ticks from the launch, and is T at M.
    let mac_time = std::env::args()
        .skip_while(|a| a != "--time")
        .nth(1)
        .and_then(|t| {
            let parts: Vec<i64> = t.split(',').filter_map(|p| p.parse().ok()).collect();
            Some((
                *parts.first()? as u32,
                parts.get(1).copied().unwrap_or(0),
                parts.get(2).copied().unwrap_or(-1),
            ))
        });
    if let (Some((t, since, at)), Some(n)) = (mac_time, ticks) {
        let m = if at >= 0 { at } else { n as i64 };
        let phase = (m - since).rem_euclid(60) as u32;
        mac.input.time_phase = phase;
        let steps = (1..=m.max(0) as u32).filter(|k| k % 60 == phase).count() as u32;
        mac.set_long(macloom_toolbox::devices::TIME, t.wrapping_sub(steps));
    }
}

/// `--peek ADDR,LEN` (hex): guest memory as the run left it.
fn peek(mac: &macloom_toolbox::Mac) {
    if let Some(spec) = std::env::args().skip_while(|a| a != "--peek").nth(1)
        && let Some((at, len)) = spec.split_once(',')
        && let (Ok(at), Ok(len)) = (u32::from_str_radix(at, 16), u32::from_str_radix(len, 16))
    {
        println!("peek {at:06x} {}", hex(&mac.bytes(at, len as usize)));
    }
}

/// Bytes as hex.
fn hex(b: &[u8]) -> String {
    b.iter().fold(String::new(), |mut s, x| {
        use std::fmt::Write;
        let _ = write!(s, "{x:02x}");
        s
    })
}
