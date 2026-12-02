//! The 68000 held to SingleStepTests/m68000 (`scripts/fetch-cpu-tests.mjs`):
//! each file's tests run one instruction each, from the initial state to the
//! final, registers and memory compared. Each test's clocks, as the vectors
//! count them, are compared with `Cpu::cycles` apart; the bus cycles one by
//! one are not.
//!
//! Each file's count of tests passed is held to `baseline68000.json`, and
//! its count of tests whose clocks agree to `baseline68000_cycles.json`;
//! neither may fall. A count that rises is reported, and both baselines
//! written afresh with `M68K_WRITE_BASELINE=1`. Without the vectors, the
//! test says so and passes. `M68K_DETAIL=<file>` prints that file's first
//! failures, of either kind.
//!
//!   cargo test --release -p macloom-m68k --test conformance -- --nocapture

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use macloom_m68k::{Bus, Cpu, Host, Registers};

/// Memory for one test: the bytes it gives, and nothing else.
#[derive(Default)]
struct Ram(HashMap<u32, u8>);

impl Bus for Ram {
    fn read_byte(&mut self, address: u32) -> Result<u8, Host> {
        Ok(*self.0.get(&address).unwrap_or(&0))
    }

    fn write_byte(&mut self, address: u32, value: u8) -> Result<(), Host> {
        self.0.insert(address, value);
        Ok(())
    }
}

#[derive(Debug)]
struct State {
    regs: [u32; 19], // d0-d7, a0-a6, usp, ssp, sr, pc
    prefetch: [u32; 2],
    ram: Vec<(u32, u16)>,
}

#[derive(Debug)]
struct Test {
    name: String,
    initial: State,
    final_: State,
    /// The clocks the instruction took, exceptions included.
    cycles: u32,
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn u8(&mut self) -> u8 {
        self.at += 1;
        self.bytes[self.at - 1]
    }

    fn u16(&mut self) -> u16 {
        self.at += 2;
        u16::from_le_bytes([self.bytes[self.at - 2], self.bytes[self.at - 1]])
    }

    fn u32(&mut self) -> u32 {
        self.at += 4;
        u32::from_le_bytes(self.bytes[self.at - 4..self.at].try_into().unwrap())
    }

    fn magic(&mut self, value: u32) {
        assert_eq!(self.u32(), value, "bad magic at {}", self.at - 4);
    }

    fn state(&mut self) -> State {
        self.u32();
        self.magic(0x0123_4567);
        let mut regs = [0; 19];
        for r in &mut regs {
            *r = self.u32();
        }
        let prefetch = [self.u32(), self.u32()];
        let n = self.u32();
        let ram = (0..n)
            .map(|_| {
                let a = self.u32();
                (a, self.u16())
            })
            .collect();
        State {
            regs,
            prefetch,
            ram,
        }
    }
}

/// One file's tests, in the repository's encoding (its `decode.py`).
fn decode(bytes: &[u8]) -> Vec<Test> {
    let mut r = Reader { bytes, at: 0 };
    r.magic(0x1A3F_5D71);
    let count = r.u32();
    (0..count)
        .map(|_| {
            r.u32();
            r.magic(0xABC1_2367);
            r.u32();
            r.magic(0x89AB_CDEF);
            let len = r.u32() as usize;
            let name = String::from_utf8_lossy(&r.bytes[r.at..r.at + len]).into_owned();
            r.at += len;
            let initial = r.state();
            let final_ = r.state();
            r.u32();
            r.magic(0x4567_89AB);
            let cycles = r.u32();
            let transactions = r.u32();
            for _ in 0..transactions {
                let kind = r.u8();
                r.u32();
                if kind != 0 {
                    r.at += 20;
                }
            }
            Test {
                name,
                initial,
                final_,
                cycles,
            }
        })
        .collect()
}

const NAMES: [&str; 19] = [
    "d0", "d1", "d2", "d3", "d4", "d5", "d6", "d7", "a0", "a1", "a2", "a3", "a4", "a5", "a6",
    "usp", "ssp", "sr", "pc",
];

/// Runs one test: `None` where it passes, else what differs; and the clocks
/// it took.
fn run(test: &Test) -> (Option<String>, u64) {
    let mut ram = Ram::default();
    for &(address, word) in &test.initial.ram {
        ram.0.insert(address, (word >> 8) as u8);
        ram.0.insert(address | 1, word as u8);
    }
    let i = &test.initial.regs;
    let mut cpu = Cpu::default();
    cpu.registers = Registers {
        d: i[0..8].try_into().unwrap(),
        a: i[8..15].try_into().unwrap(),
        usp: i[15],
        ssp: i[16],
        sr: i[17] as u16,
        pc: i[18].wrapping_sub(4),
    };
    // The two words the part had prefetched, where it fetched them from.
    let pc = cpu.registers.pc & 0x00FF_FFFF;
    for (k, word) in test.initial.prefetch.iter().enumerate() {
        let at = pc + 2 * k as u32;
        ram.0.insert(at, (word >> 8) as u8);
        ram.0.insert(at + 1, *word as u8);
    }
    let before = cpu.cycles;
    let _ = cpu.step(&mut ram);
    let cycles = cpu.cycles - before;

    let r = &cpu.registers;
    let ours: [u32; 19] = [
        r.d[0],
        r.d[1],
        r.d[2],
        r.d[3],
        r.d[4],
        r.d[5],
        r.d[6],
        r.d[7],
        r.a[0],
        r.a[1],
        r.a[2],
        r.a[3],
        r.a[4],
        r.a[5],
        r.a[6],
        r.usp,
        r.ssp,
        u32::from(r.sr),
        // The vectors' PC is the next prefetch's address, two words past the
        // next instruction -- but STOP stops the queue unfilled.
        if cpu.stopped {
            r.pc
        } else {
            r.pc.wrapping_add(4)
        },
    ];
    let mut diff = String::new();
    for (k, name) in NAMES.iter().enumerate() {
        if ours[k] != test.final_.regs[k] {
            let _ = write!(diff, " {name} {:x} not {:x};", ours[k], test.final_.regs[k]);
        }
    }
    for &(address, word) in &test.final_.ram {
        let got = u16::from(*ram.0.get(&address).unwrap_or(&0)) << 8
            | u16::from(*ram.0.get(&(address | 1)).unwrap_or(&0));
        if got != word {
            let _ = write!(diff, " [{address:x}] {got:04x} not {word:04x};");
        }
    }
    if !diff.is_empty() && test.final_.regs[16] == test.initial.regs[16].wrapping_sub(14)
        || std::env::var("M68K_FRAMES").is_ok() && !diff.is_empty()
    {
        // An address error's frame, expected and ours, relative to where
        // the instruction began.
        let start = test.initial.regs[18].wrapping_sub(4);
        let ssp = test.final_.regs[16];
        let word = |ram: &dyn Fn(u32) -> u16, at: u32| ram(at);
        let theirs = |at: u32| {
            test.final_
                .ram
                .iter()
                .find(|(a, _)| *a == at & 0xFF_FFFE)
                .map_or(0, |(_, w)| *w)
        };
        let mine = |at: u32| {
            u16::from(*ram.0.get(&(at & 0xFF_FFFF)).unwrap_or(&0)) << 8
                | u16::from(*ram.0.get(&((at + 1) & 0xFF_FFFF)).unwrap_or(&0))
        };
        let frame = |f: &dyn Fn(u32) -> u16| {
            let pc = u32::from(word(f, ssp + 10)) << 16 | u32::from(word(f, ssp + 12));
            let addr = u32::from(word(f, ssp + 2)) << 16 | u32::from(word(f, ssp + 4));
            format!(
                "status {:02x} addr {:x} ir {:04x} sr {:04x} pc start{:+}",
                word(f, ssp) & 0x1F,
                addr,
                word(f, ssp + 6),
                word(f, ssp + 8),
                pc.wrapping_sub(start) as i32
            )
        };
        let _ = write!(
            diff,
            "\n    frame: theirs {} | ours {}",
            frame(&theirs),
            frame(&mine)
        );
    }
    ((!diff.is_empty()).then_some(diff), cycles)
}

fn vectors() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test/conformance/vectors68000")
}

fn baseline_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/baseline68000.json")
}

fn cycle_baseline_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/baseline68000_cycles.json")
}

/// Each file's count held to a baseline: what fell below it, what rose.
fn against(counts: &BTreeMap<String, (usize, usize)>, path: &Path) -> (Vec<String>, Vec<String>) {
    let baseline: BTreeMap<String, usize> = std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let mut fell = Vec::new();
    let mut rose = Vec::new();
    for (name, &(ok, n)) in counts {
        let before = baseline.get(name).copied().unwrap_or(0);
        if ok < before {
            fell.push(format!("{name}: {ok} of {n}, was {before}"));
        } else if ok > before {
            rose.push(format!("{name}: {ok} of {n}, was {before}"));
        }
    }
    (fell, rose)
}

/// The totals, and the files that fall short, worst first.
#[allow(clippy::cast_precision_loss)] // the percentage, to one place
fn summary(what: &str, counts: &BTreeMap<String, (usize, usize)>) {
    let passed: usize = counts.values().map(|(ok, _)| ok).sum();
    let total: usize = counts.values().map(|(_, n)| n).sum();
    let whole = counts.values().filter(|(ok, n)| ok == n).count();
    println!(
        "68000 {what}: {passed} of {total} tests agree ({:.1}%); {whole} of {} files whole",
        100.0 * passed as f64 / total.max(1) as f64,
        counts.len()
    );
    let mut worst: Vec<_> = counts.iter().filter(|(_, (ok, n))| ok < n).collect();
    worst.sort_by_key(|(_, (ok, n))| n - ok);
    worst.reverse();
    for (name, (ok, n)) in worst.iter().take(40) {
        println!("  {name:<14} {ok:>5} of {n}");
    }
}

fn write_baseline(counts: &BTreeMap<String, (usize, usize)>, path: &Path) {
    let map: BTreeMap<&String, usize> = counts.iter().map(|(k, (ok, _))| (k, *ok)).collect();
    std::fs::write(path, serde_json::to_string_pretty(&map).unwrap() + "\n").unwrap();
}

#[test]
fn conformance() {
    let dir = vectors();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        println!(
            "no vectors in {}: node scripts/fetch-cpu-tests.mjs",
            dir.display()
        );
        return;
    };
    let mut files: Vec<PathBuf> = entries
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".json.bin"))
        .collect();
    files.sort();
    let detail = std::env::var("M68K_DETAIL").ok();
    let limit = std::env::var("M68K_LIMIT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(12);

    let mut counts = BTreeMap::new();
    let mut cycle_counts = BTreeMap::new();
    for path in &files {
        let name = path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .trim_end_matches(".json.bin")
            .to_string();
        let tests = decode(&std::fs::read(path).unwrap());
        let (mut ok, mut timed) = (0, 0);
        let mut shown = 0;
        for test in &tests {
            let (diff, cycles) = run(test);
            let mut show = diff.clone().unwrap_or_default();
            if diff.is_none() {
                ok += 1;
            }
            if cycles == u64::from(test.cycles) {
                timed += 1;
            } else {
                let _ = write!(show, " cycles {cycles} not {};", test.cycles);
            }
            if !show.is_empty() && detail.as_deref() == Some(name.as_str()) && shown < limit {
                println!("{}:{show}", test.name);
                shown += 1;
            }
        }
        counts.insert(name.clone(), (ok, tests.len()));
        cycle_counts.insert(name, (timed, tests.len()));
    }

    let (fell, rose) = against(&counts, &baseline_path());
    let (cycles_fell, cycles_rose) = against(&cycle_counts, &cycle_baseline_path());
    summary("state", &counts);
    summary("cycles", &cycle_counts);
    let risen = rose.len() + cycles_rose.len();
    if risen > 0 {
        println!("{risen} counts risen past the baselines (M68K_WRITE_BASELINE=1 to keep them)");
    }
    if std::env::var("M68K_WRITE_BASELINE").is_ok() {
        write_baseline(&counts, &baseline_path());
        write_baseline(&cycle_counts, &cycle_baseline_path());
        println!("baselines written");
    }
    assert!(
        fell.is_empty() && cycles_fell.is_empty(),
        "fallen below the baseline:\n{}",
        [
            fell,
            cycles_fell
                .iter()
                .map(|f| format!("{f} (cycles)"))
                .collect()
        ]
        .concat()
        .join("\n")
    );
}
