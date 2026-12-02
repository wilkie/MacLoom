//! The volume reader checked against hfsutils reading the same images: the
//! System 6.0.8 disks the oracle installs from, and the oracle's own boot
//! disk -- every folder's files and folders, their types and creators and
//! both forks' sizes (`hls -la`), and the bytes of a sample of forks
//! (`hcopy -r` for a data fork, `hcopy -m`'s MacBinary for both). The images
//! are fetched and made by the oracle's scripts, never committed; without
//! them, or without hfsutils, the test says so and passes.

use std::path::{Path, PathBuf};
use std::process::Command;

use macloom_hfs::{Fork, Kind, Volume};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A disk image's volume: a `DiskCopy` 4.2 image's data after its 84-byte
/// header, or a raw image as it is.
fn raw(path: &Path) -> Option<Vec<u8>> {
    let bytes = std::fs::read(path).ok()?;
    let dc42 = bytes.len() > 84 && bytes[0x52] == 0x01 && bytes[0x53] == 0x00;
    let data_size = u32::from_be_bytes(bytes[64..68].try_into().ok()?) as usize;
    if dc42 && bytes.len() >= 84 + data_size {
        Some(bytes[84..84 + data_size].to_vec())
    } else {
        Some(bytes)
    }
}

fn hfsutils(args: &[&str]) -> Option<Vec<u8>> {
    let out = Command::new(args[0]).args(&args[1..]).output().ok()?;
    out.status.success().then_some(out.stdout)
}

/// One line of `hls -la`: a folder's name, or a file's name, type and
/// creator, and resource and data fork sizes.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Listed {
    Folder(Vec<u8>),
    File(Vec<u8>, Vec<u8>, u32, u32),
}

/// A slice past its leading spaces.
fn skip(s: &[u8]) -> &[u8] {
    s.iter()
        .position(|&c| c != b' ')
        .map_or(&[][..], |i| &s[i..])
}

/// The next word, and what follows it.
fn word(s: &[u8]) -> (Vec<u8>, &[u8]) {
    let s = skip(s);
    let end = s.iter().position(|&c| c == b' ').unwrap_or(s.len());
    (s[..end].to_vec(), &s[end..])
}

fn parse(listing: &[u8]) -> Vec<Listed> {
    let mut out = Vec::new();
    for line in listing.split(|&c| c == b'\n').filter(|l| !l.is_empty()) {
        // After the flags, a file's TYPE/CREA (nine bytes, spaces and all),
        // its two sizes, a date of three words, then its name.
        let rest = &line[3..];
        if line[0] == b'd' {
            let (_, r) = word(rest); // count
            let (_, r) = word(r); // "items"
            let (_, r) = word(r);
            let (_, r) = word(r);
            let (_, r) = word(r);
            out.push(Listed::Folder(r[1..].to_vec()));
        } else {
            let rest = skip(rest);
            let kind = rest[..4].to_vec();
            let creator = rest[5..9].to_vec();
            let (rsrc, r) = word(&rest[9..]);
            let (data, r) = word(r);
            let (_, r) = word(r);
            let (_, r) = word(r);
            let (_, r) = word(r);
            let num = |v: Vec<u8>| String::from_utf8(v).unwrap().parse().unwrap();
            out.push(Listed::File(
                r[1..].to_vec(),
                [kind, creator].concat(),
                num(rsrc),
                num(data),
            ));
        }
    }
    out.sort();
    out
}

#[test]
fn the_same_as_hfsutils() {
    let images = [
        root().join("oracle/.cache/system/6.0.8/MacOS_6.0.8_System_Startup.img"),
        root().join("oracle/.cache/system/6.0.8/MacOS_6.0.8_System_Additions.img"),
        root().join("oracle/build/plus-6.0.8.dsk"),
    ];
    if hfsutils(&["hls", "-h"]).is_none() && Command::new("hmount").output().is_err() {
        eprintln!("no hfsutils: not compared");
        return;
    }
    let temp = std::env::temp_dir().join(format!("macloom-hfs-{}", std::process::id()));
    std::fs::create_dir_all(&temp).unwrap();
    let mut volumes = 0;
    for image in images {
        let Some(bytes) = raw(&image) else {
            eprintln!("{}: not there, not compared", image.display());
            continue;
        };
        let file = temp.join("volume.raw");
        std::fs::write(&file, &bytes).unwrap();
        let volume = Volume::open(bytes).expect("an HFS volume");
        hfsutils(&["hmount", file.to_str().unwrap()]).expect("hmount");
        volumes += 1;

        let mut folders = vec![(macloom_hfs::ROOT, b":".to_vec())];
        let mut sampled = 0;
        while let Some((id, path)) = folders.pop() {
            let listing =
                hfsutils(&["hls", "-la", std::str::from_utf8(&path).unwrap_or(":")]).expect("hls");
            let mut ours = Vec::new();
            for e in volume.children(id) {
                match &e.kind {
                    Kind::Folder(d) => {
                        ours.push(Listed::Folder(e.name.clone()));
                        folders.push((d.id, [&path[..], &e.name, b":"].concat()));
                    }
                    Kind::File(f) => {
                        ours.push(Listed::File(
                            e.name.clone(),
                            [f.file_type, f.creator].concat(),
                            f.resource.length,
                            f.data.length,
                        ));
                        // Every fourth file's forks, byte for byte.
                        sampled += 1;
                        if sampled % 4 == 1 {
                            let at = [&path[..], &e.name].concat();
                            let at = String::from_utf8_lossy(&at).into_owned();
                            let out = temp.join("fork");
                            hfsutils(&["hcopy", "-r", &at, out.to_str().unwrap()])
                                .expect("hcopy -r");
                            let data = volume.fork(f, Fork::Data).unwrap();
                            assert_eq!(std::fs::read(&out).unwrap(), data, "{at}: data fork");
                            hfsutils(&["hcopy", "-m", &at, out.to_str().unwrap()])
                                .expect("hcopy -m");
                            let bin = std::fs::read(&out).unwrap();
                            let rsrc_at = 128 + data.len().div_ceil(128) * 128;
                            let rsrc = volume.fork(f, Fork::Resource).unwrap();
                            assert_eq!(
                                &bin[rsrc_at..rsrc_at + rsrc.len()],
                                &rsrc[..],
                                "{at}: resource fork"
                            );
                        }
                    }
                }
            }
            ours.sort();
            assert_eq!(ours, parse(&listing), "{}", String::from_utf8_lossy(&path));
        }
        let _ = hfsutils(&["humount"]);
        eprintln!(
            "{}: {} entries, all as hfsutils reads them",
            image.display(),
            volume.entries.len()
        );
    }
    let _ = std::fs::remove_dir_all(&temp);
    if volumes == 0 {
        eprintln!("no images: not compared");
    }
}
