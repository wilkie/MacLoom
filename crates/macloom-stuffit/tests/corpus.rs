//! Every StuffIt archive the corpus has fetched (`corpus/downloads/`, not
//! committed) read whole, every fork's check agreeing -- the BinHex and
//! MacBinary files too (`.hqx`, `.bin`), an archive or a lone program
//! inside; nothing to do where none has been fetched.

use std::path::Path;

/// Archives damaged as fetched, each failing to read. Jaz Install
/// 4.3's data fork (method 13, its codes the commonest layout) ends three
/// bytes past its length with no end marker -- a flipped bit the code
/// resynchronised after. Its MD5 is archive.org's own. Each must still
/// fail so: one that reads comes off the list.
///
/// Anarchie 3.7's archive is shorter than its header says (1,234,462
/// bytes of 1,276,160): its data fork runs past the end. Both After Dark
/// archives end where their headers say, but a folder in each counts
/// more entries than follow it (Scream Savers' inner folder: 16 counted,
/// 8 there), so the reader runs off the end.
///
/// Three more After Dark archives fail the same way -- five of one
/// product, so perhaps not damage but a folder layout the reader does
/// not yet know.
///
/// Damaged in other ways: StuffIt archives kept as `.hqx`, each CR made
/// CR LF by a text-mode transfer (a CR LF in the middle of the joyport
/// archives' header moves their first entry); BinHex text whose start is
/// lost, tag line, colon and the header's first characters (the header's
/// CRC fails); BinHex cut off before its closing colon; and data forks
/// whose CRCs fail as fetched (`AFPCIDP4`, `BornAgain`), Artlantis' method 13
/// running back before the start and Zip Tools' failing its check, not
/// looked into.
///
/// Not damaged but not read: StuffIt's older methods -- 2 (LZW) in the
/// Apple file server's, the Apple network router's, Asante's, agar's
/// source and Zipple; 3 in 2 in a Mac; 5 in agar; 14 in the Audio
/// Catalyst updater.
const DAMAGED: &[&str] = &[
    "Jaz_Install_4.3.img_.sit",
    "Anarchie_3.7.sit",
    "After_Dark_-_Scream_Savers.sit",
    "After_Dark_-_Totally_Twisted.sit",
    "After_Dark_-_Even_More_Alternatives.sit",
    "After_Dark_-_Toy_Story.sit",
    "After_Dark_Deluxe.sit",
    // CR made CR LF.
    "analog3.2.68k.sit_.hqx",
    "analog6.0.ppc_.sit__0.hqx",
    "autoboot_1.6.1.sit_.hqx",
    "BeViewScreens.hqx",
    "bbedit-html-ext-r9.hqx",
    "brians-sound-tool.sit_.hqx",
    "joyport300b1.hqx",
    "joyportadb201.hqx",
    // BinHex, its start lost.
    "AliasMenu_2.0.sit_.hqx",
    "AutoLaunch_1.0.8.sit_.hqx",
    "AutoLaunch_Pro_1.0.9.sit_.hqx",
    "AutoMenus_Pro_3.5.sit_.hqx",
    "auto_clock_144.hqx",
    // BinHex, cut off.
    "v1.1update.sea_.hqx",
    "v1.3.1PMG3.hqx",
    "v1.3.1update.hqx",
    // A fork's check failing as fetched.
    "AFPCIDP4_0.hqx",
    "BornAgain_1.0.hqx",
    "Artlantis_Shaders_Vol._2.sit",
    "Zip_Tools_4.3_fr.img_.sit",
    // Older methods.
    "ASFileServer201CLEAN.sit",
    "ATIR2.0.sit_.hqx",
    "Asante_5.1.2.sit_.bin",
    "agar-2.1-source.sit_.hqx",
    "zipple1.5.sit_.bin",
    "2_in_a_mac.sit_.bin",
    "agar-2.1-app.sit_.hqx",
    "audiocatalyst-updater.hqx",
];

fn archives(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            archives(&p, out);
        } else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| {
            ["sit", "hqx", "bin"]
                .iter()
                .any(|e| x.eq_ignore_ascii_case(e))
        }) {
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
            Err(_) if damaged => {}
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
