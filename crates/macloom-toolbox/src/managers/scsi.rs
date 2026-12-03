//! The SCSI Manager (`_SCSIDispatch`, `$A815`), as the oracle's Plus has
//! it: on its bus an Apple CD-ROM, no disc in it, at ID 3; the hard disk
//! at 6 where the Mac boots from one -- a Seagate ST225N, as MAME has it --
//! else nothing there; the Mac itself at 7 [measured: `scsi`, `scsihd`].
//!
//! A transaction is `SCSIGet` (the bus taken: `SCSIGet` again before a
//! select is `scMgrBusyErr`), `SCSISelect` of an ID, `SCSICmd`, the data
//! by a transfer instruction block (`SCSIRead`, `SCSIRBlind`), and
//! `SCSIComplete`, which gives the status and message and frees the bus.
//! An ID no device answers fails the select, `scCommErr`, some 14.5 ticks
//! on, the bus freed. The CD-ROM answers `INQUIRY` (a Sony CDU-8002),
//! `TEST UNIT READY` (status 2, check condition: no disc), `REQUEST
//! SENSE` (not ready), and `READ CAPACITY` with no data -- the read a
//! phase error -- and status 2. The hard disk answers the four, its
//! capacity the oracle's 20 MB disk's. Both refuse `READ DEFECT DATA`
//! the same way: no data, status 2. `SCSIStat` is the bus's state as the Mac gave
//! it: $1800 free after a floppy's boot or a reset, $1000 after a
//! transaction or a hard disk's boot, $40 more while taken.
//!
//! Not yet: the hard disk's reads and writes, the other commands, and the
//! block's instructions past `scInc`, `scNoInc`, `scAdd`, `scLoop`,
//! `scNop` and `scStop`; each stops MacLoom by name.

use crate::mac::{Mac, Stop};

/// The selectors' results.
const SC_COMM_ERR: i16 = 2;
const SC_PHASE_ERR: i16 = 5;
const SC_MGR_BUSY_ERR: i16 = 7;

/// The bus's states, as `SCSIStat` gives them.
const FREE: u16 = 0x1800;
const DONE: u16 = 0x1000;
const TAKEN: u16 = 0x0040;

/// The devices' IDs, and what they answer [measured: `scsi`, `scsihd`].
const CD_ROM: u16 = 3;
const HARD_DISK: u16 = 6;
const CD_INQUIRY: [u8; 36] = *b"\x05\x80\x01\x01\x31\x00\x00\x00SONY    CD-ROM CDU-8002 1.8g";
const CD_SENSE: [u8; 18] = [
    0xF0, 0, 2, 0, 0, 0, 0, 0x0A, 0, 0, 0, 0, 0xB0, 0, 0, 0, 0, 0,
];
/// The hard disk's INQUIRY data: 56 bytes, as its additional length ($34)
/// says, the standard 36 and 20 more [measured: `scsihd` `inquiry`,
/// `inquiry96`].
const HD_INQUIRY: [u8; 56] = *b"\x00\x00\x05\x01\x34\x00\x00\x00 SEAGATE          ST225N1.00\x00\x08\x00\x99\xA0\x27\x34\x01\x04\xA0\x01\x18\x07\x00\xA0\x00\x00\xFF\x00\x00";
/// The CD-ROM's past its first 36: as many as asked, these and then
/// noughts [measured: `scsi`, `scsihd` `inquiry96`, alike].
const CD_INQUIRY_MORE: [u8; 15] = [
    0x00, 0x00, 0x00, 0xD0, 0x90, 0x27, 0x3E, 0x01, 0x04, 0x91, 0x00, 0x18, 0x06, 0xF0, 0xFE,
];
/// The oracle's hard disk's blocks [measured: `scsihd` `capacity`].
const DISK_BLOCKS: u32 = 40_960;
const HD_SENSE: [u8; 18] = [0xF0, 0, 0, 0, 0, 0, 0, 0x0A, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
/// `MODE SENSE` of every page ($3F), its first 76 bytes: the hard
/// disk's [measured: `scsihd` `mode3f`].
const HD_MODE_ALL: [u8; 76] = [
    0x80, 0x00, 0x00, 0x08, 0x00, 0x00, 0x9F, 0xFF, 0x00, 0x00, 0x02, 0x00, 0xB0, 0x16, 0x41, 0x50,
    0x50, 0x4C, 0x45, 0x20, 0x43, 0x4F, 0x4D, 0x50, 0x55, 0x54, 0x45, 0x52, 0x2C, 0x20, 0x49, 0x4E,
    0x43, 0x20, 0x20, 0x20, 0x08, 0x0A, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x84, 0x16, 0x00, 0x00, 0x40, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x27, 0x10, 0x00, 0x00, 0x83, 0x16, 0x04, 0x00,
];
/// `MODE SENSE` of page 3, its first 36 bytes [measured: `scsihd` `mode03`].
const HD_MODE_03: [u8; 36] = [
    0x24, 0x00, 0x00, 0x08, 0x00, 0x00, 0x9F, 0xFF, 0x00, 0x00, 0x02, 0x00, 0x83, 0x16, 0x04, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x28, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00,
];
/// The CD-ROM's every page, its first 76 bytes [measured: `scsi` `mode3f`].
const CD_MODE_ALL: [u8; 76] = [
    0x55, 0x00, 0x80, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x30, 0x00, 0x41, 0x50,
    0x50, 0x4C, 0x45, 0x20, 0x43, 0x4F, 0x4D, 0x50, 0x55, 0x54, 0x45, 0x52, 0x2C, 0x20, 0x49, 0x4E,
    0x43, 0x20, 0x20, 0x20, 0x8E, 0x0E, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0xFF, 0x02, 0xFF,
    0x04, 0xFF, 0x08, 0xFF, 0x82, 0x0E, 0xE6, 0x1A, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x01, 0x0A, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00,
];

/// The bus, as the SCSI Manager leaves it between calls.
#[derive(Clone, Debug, Default)]
pub struct Scsi {
    /// `SCSIGet` has taken it.
    taken: bool,
    /// The device selected.
    selected: Option<u16>,
    /// What the command gives back, the next byte to be read, and its
    /// status; whether it had none to give, a read then a phase error.
    data: Vec<u8>,
    next: usize,
    status: u16,
    no_data: bool,
    /// `SCSIStat`'s answer, `TAKEN` aside; none yet, the boot's.
    stat: Option<u16>,
}

impl Mac {
    /// Whether a device answers at the ID.
    fn scsi_device(&self, id: u16) -> bool {
        id == CD_ROM
            || (id == HARD_DISK
                && self
                    .disk
                    .as_ref()
                    .is_some_and(crate::managers::disk::Disk::is_hard_disk))
    }

    /// The bus's state as the boot left it.
    fn scsi_start(&self) -> u16 {
        if self.scsi_device(HARD_DISK) {
            DONE
        } else {
            FREE
        }
    }
}

/// `_SCSIDispatch`: the selector a word on top, its arguments under it,
/// room for an `OSErr` (or `SCSIStat`'s word) under them.
pub fn scsi_dispatch(mac: &mut Mac) -> Result<(), Stop> {
    let sp = mac.cpu.registers.sp();
    let selector = mac.word(sp);
    let arg = sp + 2;
    let (pops, result): (u32, u16) = match selector {
        // SCSIReset.
        0 => {
            mac.scsi = Scsi {
                stat: Some(FREE),
                ..Scsi::default()
            };
            (0, 0)
        }
        // SCSIGet.
        1 => {
            if mac.scsi.taken {
                (0, SC_MGR_BUSY_ERR as u16)
            } else {
                mac.scsi.taken = true;
                (0, 0)
            }
        }
        // SCSISelect(targetID).
        2 => {
            let id = mac.word(arg);
            (2, select(mac, id)?)
        }
        // SCSICmd(buffer, count).
        3 => {
            let count = mac.word(arg);
            let buffer = mac.long(arg + 2);
            let cmd = mac.bytes(buffer, usize::from(count));
            command(mac, &cmd)?;
            (6, 0)
        }
        // SCSIComplete(VAR stat, VAR message, wait).
        4 => {
            let message = mac.long(arg + 4);
            let stat = mac.long(arg + 8);
            mac.set_word(stat, mac.scsi.status);
            mac.set_word(message, 0);
            mac.scsi = Scsi {
                stat: Some(DONE),
                ..Scsi::default()
            };
            (12, 0)
        }
        // SCSIRead(tibPtr), SCSIRBlind(tibPtr).
        5 | 8 => {
            if mac.scsi.no_data {
                (4, SC_PHASE_ERR as u16)
            } else {
                let tib = mac.long(arg);
                if read(mac, tib)? {
                    (4, 0)
                } else {
                    (4, SC_PHASE_ERR as u16)
                }
            }
        }
        // SCSIStat.
        10 => {
            let stat = mac.scsi.stat.unwrap_or_else(|| mac.scsi_start());
            (0, stat | if mac.scsi.taken { TAKEN } else { 0 })
        }
        // Past the SCSI Manager's selectors (0 to 12): the System's
        // dispatcher's "unimplemented trap" [observed: viahttp's readme,
        // selector 63].
        13.. => return Err(mac.system_error(12)),
        _ => {
            return Err(Stop::Unsupported(format!(
                "SCSIDispatch's selector {selector} is not answered yet"
            )));
        }
    };
    let at = sp + 2 + pops;
    mac.set_word(at, result);
    mac.cpu.registers.set_sp(at);
    Ok(())
}

/// A select: a device's ID selected; another, after the Mac's wait, the
/// bus freed and `scCommErr`.
fn select(mac: &mut Mac, id: u16) -> Result<u16, Stop> {
    if mac.scsi_device(id) {
        mac.scsi.selected = Some(id);
        return Ok(0);
    }
    // Some 14.5 ticks [measured: `scsi`, 14 and 15 alike].
    mac.idle(14)?;
    mac.cpu.cycles += crate::devices::TICK / 2;
    mac.scsi = Scsi {
        stat: Some(FREE),
        ..Scsi::default()
    };
    Ok(SC_COMM_ERR as u16)
}

/// A command to the device selected: its data and status made ready.
fn command(mac: &mut Mac, cmd: &[u8]) -> Result<(), Stop> {
    let Some(id) = mac.scsi.selected else {
        return Err(Stop::Unsupported("SCSICmd with no device selected".into()));
    };
    let op = cmd.first().copied().unwrap_or(0);
    // A six-byte command's allocation length; a ten-byte's, all of it.
    let length = if op < 0x20 {
        usize::from(cmd.get(4).copied().unwrap_or(0))
    } else {
        usize::MAX
    };
    let cd = id == CD_ROM;
    let (data, status): (Vec<u8>, u16) = match op {
        // INQUIRY with EVPD set, a vital product page asked for: neither
        // has one -- no data, status good, a read a phase error [measured:
        // `scsi`, `scsihd` `evpd80`; observed: Vision's question of page
        // $80].
        0x12 if cmd.get(1).is_some_and(|b| b & 1 != 0) => (Vec::new(), 0),
        0x12 if cd => {
            let mut data = CD_INQUIRY.to_vec();
            data.extend_from_slice(&CD_INQUIRY_MORE);
            data.resize(data.len().max(length), 0);
            (data, 0)
        }
        0x12 => (HD_INQUIRY.to_vec(), 0),
        0x00 => (Vec::new(), if cd { 2 } else { 0 }),
        0x03 => ((if cd { CD_SENSE } else { HD_SENSE }).to_vec(), 0),
        0x25 if cd => (Vec::new(), 2),
        // READ DEFECT DATA: refused by both, check condition.
        0x37 => (Vec::new(), 2),
        // MODE SENSE: every page from both; the hard disk's page 3; any
        // other page measured refused, check condition, no data -- page
        // $20 by both, 3 by the CD-ROM [measured: `scsi`, `scsihd`; observed:
        // Vision's question of page $20].
        0x1A => {
            let page = cmd.get(2).copied().unwrap_or(0) & 0x3F;
            let known: Option<&[u8]> = match (page, cd) {
                (0x3F, true) => Some(&CD_MODE_ALL),
                (0x3F, false) => Some(&HD_MODE_ALL),
                (0x03, false) => Some(&HD_MODE_03),
                (0x20 | 0x03, _) => None,
                _ => {
                    return Err(Stop::Unsupported(format!(
                        "SCSI MODE SENSE of page ${page:02X} to ID {id} is not answered yet"
                    )));
                }
            };
            match known {
                Some(bytes) if length <= bytes.len() => (bytes.to_vec(), 0),
                Some(_) => {
                    return Err(Stop::Unsupported(format!(
                        "SCSI MODE SENSE of page ${page:02X}, {length} bytes, to ID {id}: more than measured"
                    )));
                }
                None => (Vec::new(), 2),
            }
        }
        // The last block and the block's size: the whole disk's, as the
        // oracle's is -- 20 MB, made by `install-hd.mjs`, its partition map
        // and driver before the volume MacLoom is given.
        0x25 => {
            let mut c = (DISK_BLOCKS - 1).to_be_bytes().to_vec();
            c.extend_from_slice(&512u32.to_be_bytes());
            (c, 0)
        }
        _ => {
            return Err(Stop::Unsupported(format!(
                "SCSI command {cmd:02X?} to ID {id} is not answered yet"
            )));
        }
    };
    mac.scsi.no_data = data.is_empty();
    mac.scsi.data = data[..data.len().min(length)].to_vec();
    mac.scsi.next = 0;
    mac.scsi.status = status;
    Ok(())
}

/// A transfer instruction block run, the command's data read into the
/// guest's memory: each instruction an opcode word and two longs. False
/// where the device's data ran out first: the transfer ends there, the
/// rest of the buffer as it was past one byte more, the read a phase error
/// [measured: `scsihd` `inquiry96`, 56 bytes of 96].
fn read(mac: &mut Mac, tib: u32) -> Result<bool, Stop> {
    let mut pc = tib;
    for _ in 0..10_000 {
        let op = mac.word(pc);
        let (p1, p2) = (mac.long(pc + 2), mac.long(pc + 6));
        match op {
            // scInc: p2 bytes to p1, p1 moved on past them.
            1 | 2 => {
                for i in 0..p2 {
                    let Some(b) = mac.scsi.data.get(mac.scsi.next).copied() else {
                        // One byte more, the status's, read as the bus
                        // turns to the status phase [measured: `scsihd`
                        // `inquiry96`: a 57th byte, nought, the status
                        // good; inferred: that it is the status].
                        let to = if op == 1 { p1 + i } else { p1 };
                        mac.set_byte(to, mac.scsi.status as u8);
                        return Ok(false);
                    };
                    mac.scsi.next += 1;
                    let to = if op == 1 { p1 + i } else { p1 };
                    mac.set_byte(to, b);
                }
                if op == 1 {
                    mac.set_long(pc + 2, p1 + p2);
                }
            }
            // scAdd: p2 added to the long at p1.
            3 => {
                let v = mac.long(p1).wrapping_add(p2);
                mac.set_long(p1, v);
            }
            // scLoop: back p1 bytes, p2 times.
            5 => {
                if p2 > 1 {
                    mac.set_long(pc + 6, p2 - 1);
                    pc = pc.wrapping_add(p1);
                    continue;
                }
            }
            // scNop.
            6 => {}
            // scStop.
            7 => return Ok(true),
            _ => {
                return Err(Stop::Unsupported(format!(
                    "a SCSI transfer block's instruction {op} is not done yet"
                )));
            }
        }
        pc += 10;
    }
    Err(Stop::Unsupported(
        "a SCSI transfer block that never stops".into(),
    ))
}
