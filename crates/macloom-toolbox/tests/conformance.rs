//! The oracle's replay: each fixture in `oracle/fixtures` whose probe is
//! built (`node scripts/oracle/build-probes.mjs`) is run on MacLoom, its
//! records read back off MacLoom's volume, and each function's records held
//! to what the real Mac recorded. The counterpart of WinLoom's
//! `crates/winloom-win16/tests/conformance.rs`.
//!
//! A function `KNOWN_GAPS` names is excused, and fails the moment every one
//! of its records agrees, so the list only shrinks. A fixture `SURVEYS`
//! names is not replayed: it records the real machine's own addresses, not
//! behaviour MacLoom should reproduce. A fixture `TIMED` names records
//! how long the disk takes, which a model holds to a tolerance it states,
//! not tick for tick. A probe not built is said so and skipped. A full run writes `kb/data/conformance.json`.
//!
//! `CONFORMANCE_DETAIL=<probe>` prints that probe's every record, the Mac's
//! and MacLoom's.
//!
//!   cargo test --release -p macloom-toolbox --test conformance -- --nocapture
//!
//! In the debug profile the fixtures `SLOW` names are skipped, and the
//! report is not written.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use macloom_machine::lowmem;
use macloom_rsrc::Fork;
use macloom_rsrc::macbinary::MacBinary;

/// Fixtures that survey the real machine rather than record behaviour, and
/// why they are not replayed.
const SURVEYS: &[(&str, &str)] = &[
    (
        "lowmem",
        "the real Mac's low memory, byte for byte: its heap's and ROM's addresses, which MacLoom's layout does not share; its globals are held to their meanings in macloom-machine's lowmem.rs",
    ),
    (
        "trapsurv",
        "the real Mac's trap addresses: which traps exist is held by tests/survey.rs and survey.rs, the addresses themselves are the real ROM's",
    ),
];

/// How near a `TIMED` fixture's ticks must come.
#[derive(Clone, Copy)]
enum Tolerance {
    /// Its records' ticks, summed, within this many percent of the Mac's.
    Sum(u32),
    /// Each record's within this many ticks.
    Each(u32),
}

/// Fixtures that time the disk (`managers::disktime`): the floppy's single
/// reads turn on where the disk is in its turn, which no model holds to the
/// tick, so its fixtures are held as a sum; the hard disk's reads, each
/// record. The File Manager's calls (`filetime`) are timed by the call, the
/// floppy's varying run to run (`close` 57 ticks, then 44), held as sums.
const TIMED: &[(&str, Tolerance)] = &[
    ("disktime", Tolerance::Sum(10)),
    ("disktime2", Tolerance::Sum(10)),
    ("disktimehd", Tolerance::Each(1)),
    ("disktime2hd", Tolerance::Each(1)),
    ("filetime", Tolerance::Sum(10)),
    ("filetimehd", Tolerance::Sum(10)),
];

/// The ticks a timing record's result ends with.
fn ticks_of(result: &str) -> Option<i64> {
    result.split(' ').next_back()?.parse().ok()
}

/// A `TIMED` fixture held to its tolerance: every record the Mac's function
/// and arguments, its ticks near enough. `Err` says how not.
fn timed(
    fixture: &serde_json::Value,
    ours: &[Record],
    tolerance: Tolerance,
) -> Result<String, String> {
    let theirs = fixture["records"].as_array().unwrap();
    if theirs.len() != ours.len() {
        return Err(format!(
            "{} records, the Mac's {}",
            ours.len(),
            theirs.len()
        ));
    }
    let (mut mac, mut ml, mut worst) = (0, 0, 0);
    for (record, mine) in theirs.iter().zip(ours) {
        let function = record["function"].as_str().unwrap();
        let args = record["args"].as_str().unwrap();
        let result = record["result"].as_str().unwrap();
        let (Some(theirs), Some(ticks)) = (ticks_of(result), ticks_of(&mine.result)) else {
            return Err(format!(
                "{function} {args}: no ticks in {result} or {}",
                mine.result
            ));
        };
        if mine.function != function || mine.args != args {
            return Err(format!(
                "{function} {args}: MacLoom's record is {} {}",
                mine.function, mine.args
            ));
        }
        // What comes before the ticks (`read`'s result code) exactly.
        if result.rsplit_once(' ').map(|x| x.0) != mine.result.rsplit_once(' ').map(|x| x.0) {
            return Err(format!(
                "{function} {args}: Mac {result}, MacLoom {}",
                mine.result
            ));
        }
        mac += theirs;
        ml += ticks;
        worst = worst.max((theirs - ticks).abs());
        if let Tolerance::Each(n) = tolerance
            && (theirs - ticks).abs() > i64::from(n)
        {
            return Err(format!(
                "{function} {args}: Mac {theirs} ticks, MacLoom {ticks}"
            ));
        }
    }
    if let Tolerance::Sum(percent) = tolerance
        && (ml - mac).abs() * 100 > mac * i64::from(percent)
    {
        return Err(format!("{ml} ticks in all, the Mac's {mac}"));
    }
    Ok(format!(
        " {} records, {ml} ticks in all (the Mac's {mac}), the most one is off {worst}",
        theirs.len()
    ))
}

/// Fixtures replayed only in the release profile: their probes run long on
/// the debug build's 68000 (`shapes` scans its bitmap after each of 956
/// cases). As WinLoom's debug runs keep to a sample, the rest is `--release`'s.
const SLOW: &[&str] = &["shapes"];

/// Recorded behaviour MacLoom is known not to reproduce, by
/// `probe:function`, with the reason and count.
const KNOWN_GAPS: &[(&str, &str)] = &[
    // AppleTalk (`managers::appletalk`).
    (
        "mpp:lookupName",
        "a lookup that finds no one takes its interval times its count, eight ticks each -- but the probe's first lookup (2,3) took 9 ticks more, and its (4,2) 8 more, which no rule yet found accounts for: 3 of 5 records",
    ),
    // Text (`managers::text`, `quickdraw::font`).
    (
        "fonts:widths",
        "Geneva 16's four glyphs 18 wide in Geneva 18, which it is made from: 16 on the Mac, 15 by the rounded 16.16 ratio every other width of every scaled size fits: 78 of 81 records",
    ),
    // The Dialog Manager (`managers::dialog`).
    (
        "dialogs:dlg",
        "editOpen is 339 on the Mac, 0 here: an internal field GetNewDialog leaves as the heap left it (no storage given, the record is an uncleared block) -- stable only because the oracle's boot is: the other four fields agree in all 3 records",
    ),
    (
        "rgnlines:path",
        "a path not closed (`open`): each line marks its own two ends as well, which a closed path cancels at every corner; one not closed leaves them, and the Mac's region never closes -- its last row the line's end, its box the ends' box (10..40). MacLoom's bands cannot hold a region that never closes, and cover the same pixels within the box: 14 of 15 records",
    ),
    (
        "dlgte:te",
        "a dialog with no edit item: the Mac's record keeps a handle the Dialog Manager gave up, whose master pointer item 1's control then took -- its hText that control, its length after TECalText the control's 43 bytes; MacLoom's heap does not reuse master pointers, and its record keeps its own empty text: 16 of 20 records",
    ),
    // The File Manager on a volume (`managers::disk`).
    (
        "vinfohd:vinfo",
        "as files:vinfo, the hard disk's allocation blocks are a booted Mac's: HGetVInfo's 38342, the disk's master directory block 38950 -- the free blocks and GetVolInfo's pinned counts agree: 1 of 2 records",
    ),
    (
        "files:vinfo",
        "three fields of the volume's description are a booted Mac's, not its disk's: attributes $0060 (the disk's $0100), 1570 allocation blocks (the disk's master directory block says 1594), and a write count of 6 (the disk's 4, two writes as it booted) -- not yet modelled: 1 of 5 records, the bad volume's",
    ),
    (
        "moremasters:next",
        "MoreMasters's block goes as low in the heap as it can, as the Mac's does, but the heap's low blocks -- the Toolbox's own, as the probe's start leaves them -- are not yet all the Mac's, and the hole it takes is $18 lower: 8 of 9 records",
    ),
    (
        "iospace:far",
        "the IWM's space reads the floppy's data as the disk turns, which MacLoom has as $FF throughout: 29 of 38 records",
    ),
    (
        "compact:gap",
        "where handles land among the heap's low blocks -- the Toolbox's own, as the probe's start leaves them (the Window Manager port's clip region the Mac's wide open by then, MacLoom's the desktop's) -- which MacLoom's do not yet all match: 1 of 3 records",
    ),
    (
        "compact:locked",
        "as compact:gap: the handles land in a different hole: 0 of 1 records",
    ),
    (
        "compact:ptr",
        "as compact:gap: the handle lands in a different hole, so the pointer, made as low as it goes (the same place as on the Mac), is $56 nearer it: 0 of 1 records",
    ),
    (
        "scriptvars:env",
        "smPrint (16) and smKeySwap (28) are a routine and a handle in the Mac's memory, which MacLoom has not got: answered 0: 34 of 36 records",
    ),
    (
        "scriptvars:get",
        "Roman's smScriptPrint (36) and smScriptTrap (38) are routines in the Mac's memory: answered 0: 21 of 23 records",
    ),
    (
        "scriptvars:set",
        "as scriptvars:get, read again after SetScript: 21 of 23 records",
    ),
    (
        "fsdatahd:fcbs",
        "as fsdata:fcbs, booted from the hard disk: 0 of 1 records",
    ),
    (
        "fsdata:fcbs",
        "the FCBs agree in every field but three the Mac's own running leaves: each fork's current position (fcbCrPs, where the Resource Manager last read), and the volume's B-trees' control block pointers (fcbBTCBPtr), and their clump sizes -- not yet followed: 0 of 1 records",
    ),
    // SANE (`macloom-sane`, `managers::sane`).
    (
        "sane:d2b:ext",
        "10^4932 and 1.7976931348623157e300: SANE's power of ten a unit or two from the one MacLoom builds the same way (read out of PACK 4: its nine stored powers multiplied largest first, the integer times it toward zero, then the last bit set) -- below it for 4932, above for 300, under every policy for the stored powers tried; something in the multiplication not yet read: 83 of 88 records",
    ),
    // Gestalt (`managers::gestalt`).
    (
        "gestalt:gestalt",
        "`tabl` and `xttt` answer the addresses of tables in the Mac's own RAM and ROM ($184F8, $400806), which are not where MacLoom's are: 56 of 58 records",
    ),
    // QuickDraw's ovals (`quickdraw::shapes::oval`).
    (
        "shapes:oval",
        "the geometric-mean ellipse (kb/topics/ovals.md) is not the whole of it: ovals two pixels high and wider than 14 are inset 1 on the Mac and not here, and some odd sizes' top and bottom rows differ by one on the Mac (16x3: 2, 0, 1; 24x3; 3x12; 100x7; 2x8) -- the rounding of an incremental integer computation not yet followed: 575 of 590 records",
    ),
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[derive(Debug, PartialEq)]
struct Record {
    function: String,
    args: String,
    result: String,
}

/// The records a probe wrote: one a line, tab-separated, the last
/// `probe end ok`, as `record.mjs` reads them.
fn parse(bytes: &[u8]) -> Vec<Record> {
    String::from_utf8_lossy(bytes)
        .split(['\r', '\n'])
        .filter(|l| !l.is_empty())
        .map(|line| {
            let mut f = line.splitn(3, '\t');
            Record {
                function: f.next().unwrap_or_default().to_string(),
                args: f.next().unwrap_or_default().to_string(),
                result: f.next().unwrap_or_default().to_string(),
            }
        })
        .collect()
}

/// Runs a probe on MacLoom: its records, or why there are none.
fn replay(binary: &Path) -> Result<Vec<Record>, String> {
    let file = MacBinary::parse(&std::fs::read(binary).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let fork = Fork::parse(&file.resource).map_err(|e| e.to_string())?;
    // The System file's resources, where the oracle's build has them
    // (`oracle/build/system-6.0.8.bin`, made by install-system.mjs).
    let system = std::fs::read(root().join("oracle/build/system-6.0.8.bin"))
        .ok()
        .and_then(|b| MacBinary::parse(&b).ok())
        .and_then(|m| Fork::parse(&m.resource).ok());
    // From the disk the oracle booted, where its recording kept it
    // (`oracle/build/disks/<probe>.raw`, record.mjs): the same volume, the
    // probe and the System on it. Else from the probe's MacBinary.
    let stem = binary.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let disk = root()
        .join("oracle/build/disks")
        .join(format!("{stem}.raw"));
    let mut mac = if let Ok(image) = std::fs::read(&disk) {
        macloom_toolbox::launch_from_disk(image, b"System Folder:Probe")
            .map_err(|e| format!("{e:?}"))?
    } else {
        macloom_toolbox::launch_with(fork, "Probe", system).map_err(|e| format!("{e:?}"))?
    };
    let stop = mac.run(2_000_000_000);
    // The records, where the probe told of them (`probe.h`): ApplScratch
    // holds 'PRBE', their address and their length.
    let scratch = lowmem::APPL_SCRATCH;
    let out = if mac.long(scratch) == 0x5052_4245 {
        mac.bytes(
            mac.long(scratch + 4) & 0x00FF_FFFF,
            mac.long(scratch + 8) as usize,
        )
    } else {
        Vec::new()
    };

    let mut records = parse(&out);
    match records.last() {
        Some(r) if r.function == "probe" && r.args == "end" => {
            records.pop();
            Ok(records)
        }
        _ => Err(format!("stopped {stop:?} after {} records", records.len())),
    }
}

#[derive(Default)]
struct Counts {
    total: usize,
    agreed: usize,
}

#[test]
// One pass over the fixtures, read top to bottom: its 101 lines allowed.
#[allow(clippy::too_many_lines)]
fn conformance() {
    let root = root();
    let mut entries: Vec<PathBuf> = std::fs::read_dir(root.join("oracle/fixtures"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    entries.sort();

    let mut report = BTreeMap::new();
    let mut failures = Vec::new();
    let mut unbuilt = 0;
    for path in entries {
        let fixture: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let probe = fixture["probe"].as_str().unwrap().to_string();
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        if let Some((_, why)) = SURVEYS.iter().find(|(p, _)| *p == probe) {
            println!("{name}: a survey, not replayed: {why}");
            continue;
        }
        if cfg!(debug_assertions) && SLOW.contains(&name.as_str()) {
            println!("{name}: replayed in the release profile alone (cargo test --release)");
            unbuilt += 1;
            continue;
        }
        let binary = root
            .join("oracle/build/probes")
            .join(format!("{probe}.bin"));
        if !binary.exists() {
            println!("{name}: not built (node scripts/oracle/build-probes.mjs {probe})");
            unbuilt += 1;
            continue;
        }
        let ours = match replay(&binary) {
            Ok(records) => records,
            Err(why) => {
                failures.push(format!("{name}: {why}"));
                continue;
            }
        };
        if let Some(&(_, tolerance)) = TIMED.iter().find(|(f, _)| *f == name) {
            if std::env::var("CONFORMANCE_DETAIL").is_ok_and(|d| d == name) {
                let theirs = fixture["records"].as_array().unwrap();
                for (t, o) in theirs.iter().zip(&ours) {
                    println!(
                        "{name} {} {}: Mac {}, MacLoom {}",
                        t["function"].as_str().unwrap_or(""),
                        t["args"].as_str().unwrap_or(""),
                        t["result"].as_str().unwrap_or(""),
                        o.result
                    );
                }
            }
            match timed(&fixture, &ours, tolerance) {
                Ok(line) => {
                    println!("{name}: timed:{line}");
                    report.insert(
                        name,
                        serde_json::json!({
                            "probe": probe,
                            "machine": fixture["machine"],
                            "system": fixture["source"]["system"],
                            "timed": line.trim(),
                        }),
                    );
                }
                Err(why) => failures.push(format!("{name}: timed: {why}")),
            }
            continue;
        }
        let mut functions: BTreeMap<String, Counts> = BTreeMap::new();
        let mut first = BTreeMap::new();
        // `CONFORMANCE_DETAIL=<probe>`: every record of it, the Mac's and
        // MacLoom's side by side.
        let detail = std::env::var("CONFORMANCE_DETAIL").is_ok_and(|d| d == name);
        for (i, theirs) in fixture["records"].as_array().unwrap().iter().enumerate() {
            if detail {
                let mine = ours.get(i).map_or("nothing", |r| r.result.as_str());
                println!(
                    "{name} {} {}: Mac {}, MacLoom {mine}",
                    theirs["function"].as_str().unwrap_or(""),
                    theirs["args"].as_str().unwrap_or(""),
                    theirs["result"].as_str().unwrap_or("")
                );
            }
            let function = theirs["function"].as_str().unwrap().to_string();
            let counts = functions.entry(function.clone()).or_default();
            counts.total += 1;
            let expected = (
                theirs["args"].as_str().unwrap(),
                theirs["result"].as_str().unwrap(),
            );
            match ours.get(i) {
                Some(r)
                    if r.function == function
                        && (r.args.as_str(), r.result.as_str()) == expected =>
                {
                    counts.agreed += 1;
                }
                other => {
                    first.entry(function).or_insert_with(|| {
                        let got = other.map_or("nothing".to_string(), |r| {
                            format!("{} {} {}", r.function, r.args, r.result)
                        });
                        format!(
                            "{} {}: Mac {}, MacLoom {got}",
                            expected.0, theirs["function"], expected.1
                        )
                    });
                }
            }
        }
        let mut line = String::new();
        for (function, c) in &functions {
            let key = format!("{probe}:{function}");
            let gap = KNOWN_GAPS.iter().any(|(k, _)| *k == key);
            let _ = write!(line, " {function} {}/{}", c.agreed, c.total);
            match (c.agreed == c.total, gap) {
                (false, false) => failures.push(format!(
                    "{key}: {} of {} agree; first: {}",
                    c.agreed, c.total, first[function]
                )),
                (true, true) => failures.push(format!(
                    "{key}: every record agrees -- take it out of KNOWN_GAPS"
                )),
                _ => {}
            }
        }
        println!("{name}:{line}");
        report.insert(
            name,
            serde_json::json!({
                "probe": probe,
                "machine": fixture["machine"],
                "system": fixture["source"]["system"],
                "functions": functions.iter().map(|(f, c)| (f.clone(), serde_json::json!({"records": c.total, "agree": c.agreed}))).collect::<BTreeMap<_, _>>(),
            }),
        );
    }
    // The report is written only from a run of every fixture, so a checkout
    // without the probes built leaves the committed one as it is.
    if unbuilt == 0 {
        let json = serde_json::to_string_pretty(&report).unwrap() + "\n";
        std::fs::write(root.join("kb/data/conformance.json"), json).unwrap();
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
