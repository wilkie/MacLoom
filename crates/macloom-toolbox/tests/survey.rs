//! `KEPT` held to the survey of the real trap tables
//! (`kb/data/traps-plus-6.0.8.json`, from the `trapsurv` probe): MacLoom keeps
//! no trap the Mac Plus under System 6.0.8 does not implement, as WinLoom's
//! `kept.rs` is held to its survey of the Windows binaries.

use macloom_toolbox::traps::{KEPT, Trap};

fn survey() -> serde_json::Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../kb/data/traps-plus-6.0.8.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The word the survey files a trap under: its flag bits cleared.
fn surveyed(word: u16) -> String {
    match Trap::decode(word).unwrap() {
        Trap::Os { number, .. } => format!("${:04X}", 0xA000 | u16::from(number)),
        Trap::Toolbox { number, .. } => format!("${:04X}", 0xA800 | number),
    }
}

#[test]
fn every_kept_trap_is_implemented_on_the_plus() {
    let survey = survey();
    let mut absent = Vec::new();
    for kept in KEPT {
        // _Unimplemented's own entry is _Unimplemented's, by definition.
        if kept.word == 0xA89F {
            continue;
        }
        let entry = &survey["traps"][surveyed(kept.word)];
        match entry["kind"].as_str() {
            Some("rom" | "ram") => {}
            other => absent.push(format!("{} (${:04X}): {other:?}", kept.name, kept.word)),
        }
    }
    assert!(
        absent.is_empty(),
        "kept, but not implemented on the Plus under 6.0.8:\n{}",
        absent.join("\n")
    );
}

/// The share of the machine's traps MacLoom keeps: printed, not held, as the
/// knowledge base's completion signal (`cargo test -- --nocapture`).
#[test]
fn how_much_is_kept() {
    let survey = survey();
    let implemented = survey["traps"]
        .as_object()
        .unwrap()
        .values()
        .filter(|t| t["kind"] != "unimplemented" && t.get("same").is_none())
        .count();
    let answered = KEPT.iter().filter(|k| !k.stub).count();
    println!(
        "{} traps kept ({answered} answered) of {implemented} the Plus implements under 6.0.8",
        KEPT.len()
    );
}
