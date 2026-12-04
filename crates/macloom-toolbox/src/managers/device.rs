//! The Device Manager, as far as desk accessories take it, and the Desk
//! Manager over it: `OpenDeskAcc`, `CloseDeskAcc`, `SystemEvent`,
//! `SystemClick`, `SystemTask`, `SystemEdit`, `SystemMenu`.
//!
//! A desk accessory is a driver, a `DRVR` resource: a header of flags,
//! periodic delay, event mask and menu, then the offsets of its five
//! routines -- open, prime, control, status, close -- and its name. Opened,
//! it is given a device control entry (a DCE, 40 bytes, by handle in the
//! unit table at `UTableBase`, its unit the resource's ID, its reference
//! number `-(unit + 1)`), and its routines run as guest code: A0 the
//! parameter block, A1 the DCE, the result in D0. A routine that ends by
//! `IODone` (`JMP` through `jIODone`) returns as one that ends by `RTS`:
//! `jIODone` is MacLoom's return address.
//!
//! What a desk accessory is told comes by `Control`: `accEvent` (64) with
//! an event, `accRun` (65) in its time, `accMenu` (67), and the edit
//! commands (`accUndo` 68 + the Edit menu's item). Its window's
//! `windowKind` is its reference number, negative: `FindWindow` calls it
//! `inSysWindow`, and `GetNextEvent` gives its activate, update and key
//! events to it, not to the program [documented: Inside Macintosh I, "The
//! Desk Manager", "The Device Manager"].
//!
//! The ROM's Sound Driver and serial drivers MacLoom answers itself, as
//! far as programs have asked them (`kb/topics/serial.md`).
//!
//! Not yet: other drivers (`Open`, `Control`, `Status`, `Prime` by a
//! program), the rest of the unit table's own (`.Sony` ...), the queue of
//! requests, dragging and closing a desk accessory's window from
//! `SystemClick`.

use macloom_machine::lowmem;

use crate::dispatch::{Answer, Args};
use crate::mac::{Mac, RETURN_ADDRESS, Stop};
use crate::managers::event::Event;
use crate::managers::memory::LOCKED;

/// `UTableBase` and `UnitNtryCnt`: the unit table, and how many entries.
const UTABLE_BASE: u32 = 0x11C;
const UNIT_NTRY_CNT: u32 = 0x1D2;
/// Its entries [inferred: 32 on a Plus's ROM; System 6 may grow it].
const UNITS: u16 = 48;
/// `jIODone`.
const JIO_DONE: u32 = 0x8FC;
/// `SEvtEnb`: whether `GetNextEvent` calls `SystemEvent`.
const SEVT_ENB: u32 = 0x15C;

// The driver's header.
const DRVR_FLAGS: u32 = 0;
const DRVR_DELAY: u32 = 2;
const DRVR_EMASK: u32 = 4;
const DRVR_MENU: u32 = 6;
const DRVR_OPEN: u32 = 8;
const DRVR_CTL: u32 = 12;
const DRVR_STATUS: u32 = 14;
const DRVR_CLOSE: u32 = 16;
const DRVR_NAME: u32 = 18;

// The DCE.
const DCE_SIZE: u32 = 40;
const DCTL_DRIVER: u32 = 0;
const DCTL_FLAGS: u32 = 4;
const DCTL_REFNUM: u32 = 24;
const DCTL_CUR_TICKS: u32 = 26;
const DCTL_WINDOW: u32 = 30;
const DCTL_DELAY: u32 = 34;
const DCTL_EMASK: u32 = 36;
const DCTL_MENU: u32 = 38;
/// `dCtlFlags`: open, held by handle (a resource), wanting time.
const D_OPENED: u16 = 0x0020;
const D_RAM_BASED: u16 = 0x0040;
const D_NEED_TIME: u16 = 0x2000;

// The parameter block given a routine: a `CntrlParam`, then an event.
const PB_SIZE: u32 = 50;
const IO_TRAP: u32 = 6;
const IO_RESULT: u32 = 16;
const IO_NAME_PTR: u32 = 18;
const IO_CREF_NUM: u32 = 24;
const CS_CODE: u32 = 26;
const CS_PARAM: u32 = 28;

const ACC_EVENT: u16 = 64;
const ACC_RUN: u16 = 65;
const ACC_MENU: u16 = 67;
const ACC_UNDO: u16 = 68;

const WINDOW_KIND: u32 = 108;

const KEY_DOWN: u16 = 3;
const AUTO_KEY: u16 = 5;
const UPDATE: u16 = 6;
const ACTIVATE: u16 = 8;
/// The Command key, in an event's modifiers.
const CMD_KEY: u16 = 0x0100;

impl Mac {
    /// The unit table, made the first time it is wanted.
    fn unit_table(&mut self) -> Option<u32> {
        let base = self.long(UTABLE_BASE);
        if base != 0 && self.word(UNIT_NTRY_CNT) != 0 {
            return Some(base);
        }
        let base = self.allocate(4 * u32::from(UNITS), true)?;
        self.set_long(UTABLE_BASE, base);
        self.set_word(UNIT_NTRY_CNT, UNITS);
        Some(base)
    }

    /// A driver's DCE, by its reference number; `None` where it has none.
    fn dce(&self, refnum: i16) -> Option<u32> {
        let unit = u32::from((-(i32::from(refnum)) - 1) as u16);
        let base = self.long(UTABLE_BASE);
        if base == 0 || refnum >= 0 || unit >= u32::from(self.word(UNIT_NTRY_CNT)) {
            return None;
        }
        let h = self.long(base + 4 * unit);
        (h != 0).then(|| self.deref(h))
    }

    /// Every open driver's DCE.
    fn open_dces(&self) -> Vec<u32> {
        let base = self.long(UTABLE_BASE);
        if base == 0 {
            return Vec::new();
        }
        (0..u32::from(self.word(UNIT_NTRY_CNT)))
            .map(|u| self.long(base + 4 * u))
            .filter(|&h| h != 0)
            .map(|h| self.deref(h))
            .filter(|&d| self.word(d + DCTL_FLAGS) & D_OPENED != 0)
            .collect()
    }

    /// The driver a DCE holds: its header.
    fn driver_of(&self, dce: u32) -> u32 {
        let d = self.long(dce + DCTL_DRIVER);
        if self.word(dce + DCTL_FLAGS) & D_RAM_BASED != 0 {
            self.deref(d)
        } else {
            d & 0x00FF_FFFF
        }
    }

    /// The parameter block routines are given, and the event after it.
    fn device_block(&mut self) -> Option<u32> {
        if self.device_block == 0 {
            self.device_block = self.allocate(PB_SIZE + 16, true)?;
        }
        Some(self.device_block)
    }

    /// One of a driver's routines (`which`, its offset's place in the
    /// header) run: A0 the block, A1 the DCE; D0 its answer.
    fn driver_routine(&mut self, dce: u32, which: u32, pb: u32) -> Result<i16, Stop> {
        let drvr = self.driver_of(dce);
        let entry = drvr + u32::from(self.word(drvr + which));
        self.set_long(JIO_DONE, RETURN_ADDRESS);
        let saved = self.cpu.registers.clone();
        self.cpu.registers.a[0] = pb;
        self.cpu.registers.a[1] = dce;
        let sp = self.cpu.registers.sp().wrapping_sub(4);
        self.set_long(sp, RETURN_ADDRESS);
        self.cpu.registers.set_sp(sp);
        self.cpu.registers.pc = entry;
        let outcome = self.run_until(500_000_000, true);
        let d0 = self.cpu.registers.d[0] as i16;
        self.cpu.registers = saved;
        outcome.map(|()| d0)
    }

    /// `Control(refnum, code, param)` to a desk accessory.
    fn da_control(&mut self, refnum: i16, code: u16, param: u32) -> Result<i16, Stop> {
        let Some(dce) = self.dce(refnum) else {
            return Ok(-28);
        };
        let Some(pb) = self.device_block() else {
            return Ok(-108);
        };
        self.set_bytes(pb, &[0; PB_SIZE as usize]);
        self.set_word(pb + IO_TRAP, 0xA004);
        self.set_word(pb + IO_CREF_NUM, refnum as u16);
        self.set_word(pb + CS_CODE, code);
        self.set_long(pb + CS_PARAM, param);
        let err = self.driver_routine(dce, DRVR_CTL, pb)?;
        self.set_word(pb + IO_RESULT, err as u16);
        Ok(err)
    }

    /// An event given to a desk accessory, by `accEvent`.
    fn da_event(&mut self, refnum: i16, e: &Event) -> Result<(), Stop> {
        let Some(pb) = self.device_block() else {
            return Ok(());
        };
        let at = pb + PB_SIZE;
        self.write_event(at, e);
        self.da_control(refnum, ACC_EVENT, at)?;
        Ok(())
    }

    /// The desk accessory a window belongs to: its reference number.
    fn da_of(&self, w: u32) -> Option<i16> {
        if w == 0 {
            return None;
        }
        let kind = self.word(w + WINDOW_KIND) as i16;
        (kind < 0 && self.dce(kind).is_some()).then_some(kind)
    }

    fn front(&self) -> u32 {
        self.windows()
            .into_iter()
            .find(|&w| self.byte(w + 110) != 0)
            .unwrap_or(0)
    }

    /// `SystemEvent`'s work: whether a desk accessory took the event --
    /// its window's activate or update, or a key (but a Command key) while
    /// its window is in front; each only where its event mask takes it.
    pub(crate) fn system_event(&mut self, e: &Event) -> Result<bool, Stop> {
        if self.byte(SEVT_ENB) == 0 {
            return Ok(false);
        }
        let refnum = match e.what {
            ACTIVATE | UPDATE => self.da_of(e.message),
            KEY_DOWN | AUTO_KEY if e.modifiers & CMD_KEY == 0 => self.da_of(self.front()),
            _ => None,
        };
        let Some(refnum) = refnum else {
            return Ok(false);
        };
        let dce = self.dce(refnum).expect("a desk accessory's");
        if self.word(dce + DCTL_EMASK) & (1 << e.what) == 0 {
            return Ok(false);
        }
        self.da_event(refnum, e)?;
        Ok(true)
    }
}

/// `OpenDeskAcc(theAcc): INTEGER` (`$A9B6`): the desk accessory of that
/// name -- a `DRVR` resource -- opened, or brought forward where it is
/// open; its reference number, 0 where there is none.
pub fn open_desk_acc(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let name = mac.pstring(args.long(mac));
    let Some((id, h)) = mac.resource_named(*b"DRVR", &name) else {
        return Ok(Answer::Word(0));
    };
    let refnum = -(id + 1);
    if let Some(dce) = mac.dce(refnum)
        && mac.word(dce + DCTL_FLAGS) & D_OPENED != 0
    {
        let w = mac.long(dce + DCTL_WINDOW);
        if w != 0 {
            crate::managers::window::select(mac, w)?;
        }
        return Ok(Answer::Word(refnum as u16));
    }
    let Some(table) = mac.unit_table() else {
        return Ok(Answer::Word(0));
    };
    let unit = u32::from(id as u16);
    if unit >= u32::from(mac.word(UNIT_NTRY_CNT)) {
        return Ok(Answer::Word(0));
    }
    let flags = mac.byte(h) | LOCKED;
    mac.set_byte(h, flags);
    let dce_h = match mac.long(table + 4 * unit) {
        0 => {
            let Some(dce_h) = mac.new_handle_of(DCE_SIZE, true) else {
                return Ok(Answer::Word(0));
            };
            let f = mac.byte(dce_h) | LOCKED;
            mac.set_byte(dce_h, f);
            mac.set_long(table + 4 * unit, dce_h);
            dce_h
        }
        dce_h => dce_h,
    };
    let dce = mac.deref(dce_h);
    let drvr = mac.deref(h);
    mac.set_long(dce + DCTL_DRIVER, h);
    let header = mac.word(drvr + DRVR_FLAGS);
    mac.set_word(dce + DCTL_FLAGS, (header & 0xFF00) | D_RAM_BASED);
    mac.set_word(dce + DCTL_REFNUM, refnum as u16);
    mac.set_long(dce + DCTL_CUR_TICKS, mac.long(lowmem::TICKS));
    mac.set_long(dce + DCTL_WINDOW, 0);
    mac.set_word(dce + DCTL_DELAY, mac.word(drvr + DRVR_DELAY));
    mac.set_word(dce + DCTL_EMASK, mac.word(drvr + DRVR_EMASK));
    mac.set_word(dce + DCTL_MENU, mac.word(drvr + DRVR_MENU));
    let Some(pb) = mac.device_block() else {
        return Ok(Answer::Word(0));
    };
    mac.set_bytes(pb, &[0; PB_SIZE as usize]);
    mac.set_word(pb + IO_TRAP, 0xA000);
    mac.set_long(pb + IO_NAME_PTR, drvr + DRVR_NAME);
    mac.set_word(pb + IO_CREF_NUM, refnum as u16);
    let err = mac.driver_routine(dce, DRVR_OPEN, pb)?;
    if err != 0 {
        return Ok(Answer::Word(0));
    }
    let f = mac.word(dce + DCTL_FLAGS) | D_OPENED;
    mac.set_word(dce + DCTL_FLAGS, f);
    // Its window shown, where its open routine made it invisible [measured:
    // the Scrapbook's and Alarm Clock's `WIND`s are, and neither shows
    // its own: on the Mac both appear, `teachtext-da-scrapbook`].
    let w = mac.long(dce + DCTL_WINDOW);
    if w != 0 {
        crate::managers::window::show(mac, w)?;
    }
    Ok(Answer::Word(refnum as u16))
}

/// `CloseDeskAcc(refNum)` (`$A9B7`): its close routine run -- it disposes
/// of its own window -- and it marked closed.
pub fn close_desk_acc(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let refnum = args.word(mac) as i16;
    close(mac, refnum)?;
    Ok(Answer::Nothing)
}

fn close(mac: &mut Mac, refnum: i16) -> Result<(), Stop> {
    let Some(dce) = mac.dce(refnum) else {
        return Ok(());
    };
    if mac.word(dce + DCTL_FLAGS) & D_OPENED == 0 {
        return Ok(());
    }
    let Some(pb) = mac.device_block() else {
        return Ok(());
    };
    mac.set_bytes(pb, &[0; PB_SIZE as usize]);
    mac.set_word(pb + IO_TRAP, 0xA001);
    mac.set_word(pb + IO_CREF_NUM, refnum as u16);
    mac.driver_routine(dce, DRVR_CLOSE, pb)?;
    let f = mac.word(dce + DCTL_FLAGS) & !D_OPENED;
    mac.set_word(dce + DCTL_FLAGS, f);
    Ok(())
}

/// `SystemEvent(theEvent): Boolean` (`$A9B2`): whether a desk accessory
/// took it (`Mac::system_event`).
pub fn system_event(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let at = args.long(mac);
    let e = mac.read_event(at);
    Ok(Answer::Boolean(mac.system_event(&e)?))
}

/// `SystemClick(theEvent, theWindow)` (`$A9B3`): a press in a desk
/// accessory's window: the window brought forward where it is behind, else
/// the press given to it where it is in the content.
pub fn system_click(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let at = args.long(mac);
    let w = args.long(mac);
    let e = mac.read_event(at);
    let Some(refnum) = mac.da_of(w) else {
        return Ok(Answer::Nothing);
    };
    if w != mac.front() {
        crate::managers::window::select(mac, w)?;
        return Ok(Answer::Nothing);
    }
    let point = (u32::from(e.v as u16) << 16) | u32::from(e.h as u16);
    // `wInContent`, by the window's definition.
    match crate::managers::window::hit(mac, w, point)? {
        // `wInContent`: the press is the desk accessory's.
        1 => mac.da_event(refnum, &e)?,
        // `wInDrag`: dragged within the desktop, 4 pixels in from the
        // screen's edges and below the menu bar [documented: Inside
        // Macintosh I-441].
        2 => {
            let mut bounds = mac.rect(mac.long(lowmem::WMGR_PORT) + 16);
            bounds.top += mac.word(0xBAA) as i16;
            bounds.top += 4;
            bounds.left += 4;
            bounds.bottom -= 4;
            bounds.right -= 4;
            mac.drag_window(w, (e.v, e.h), bounds)?;
        }
        // `wInGoAway`: followed, and the desk accessory closed if the
        // button comes up in it.
        4 if mac.track_go_away(w)? => close(mac, refnum)?,
        _ => {}
    }
    Ok(Answer::Nothing)
}

/// `SystemTask` (`$A9B4`): each open desk accessory that wants time
/// (`dNeedTime`) and whose delay has passed given `accRun`.
pub fn system_task(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    for dce in mac.open_dces() {
        let flags = mac.word(dce + DCTL_FLAGS);
        let now = mac.long(lowmem::TICKS);
        let due = mac.long(dce + DCTL_CUR_TICKS) + u32::from(mac.word(dce + DCTL_DELAY));
        if flags & D_NEED_TIME != 0 && now >= due {
            mac.set_long(dce + DCTL_CUR_TICKS, now);
            let refnum = mac.word(dce + DCTL_REFNUM) as i16;
            mac.da_control(refnum, ACC_RUN, 0)?;
        }
    }
    Ok(Answer::Nothing)
}

/// `SystemEdit(editCmd): Boolean` (`$A9C2`): an Edit command given to the
/// desk accessory in front, if one is (`accUndo` + the command).
pub fn system_edit(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let cmd = args.word(mac);
    let Some(refnum) = mac.da_of(mac.front()) else {
        return Ok(Answer::Boolean(false));
    };
    mac.da_control(refnum, ACC_UNDO + cmd, 0)?;
    Ok(Answer::Boolean(true))
}

/// `SystemMenu(menuResult)` (`$A9B5`): a choice from a desk accessory's
/// menu given to it (`accMenu`).
pub fn system_menu(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let result = args.long(mac);
    let menu = (result >> 16) as u16;
    for dce in mac.open_dces() {
        if mac.word(dce + DCTL_MENU) == menu {
            let refnum = mac.word(dce + DCTL_REFNUM) as i16;
            mac.da_control(refnum, ACC_MENU, result)?;
            break;
        }
    }
    Ok(Answer::Nothing)
}

/// The ROM's Sound Driver's reference number, unit 3: `Open` of
/// `.Sound`, case aside, gives it, `noErr`, as often as asked [measured:
/// `sounddrv`].
pub const SOUND_REFNUM: i16 = -4;

/// Whether a driver's name is the Sound Driver's.
pub fn is_sound(name: &[u8]) -> bool {
    name.eq_ignore_ascii_case(b".Sound")
}

/// The ROM's serial drivers' reference numbers by name, case aside:
/// `.AIn` -6, `.AOut` -7, `.BIn` -8, `.BOut` -9 -- the units 5 to 8 a
/// Plus's unit table has from the start. Opened with nothing on the ports,
/// each is `noErr` [measured: `serialdrv`].
pub fn serial_refnum(name: &[u8]) -> Option<i16> {
    [&b".AIn"[..], b".AOut", b".BIn", b".BOut"]
        .iter()
        .position(|n| name.eq_ignore_ascii_case(n))
        .map(|i| -6 - i as i16)
}

/// A port's configuration before `SerReset`: 9600 baud, eight data bits,
/// one stop bit, no parity [documented: Inside Macintosh II, "The Serial
/// Drivers"].
pub const SERIAL_DEFAULT: u16 = 0x4C0A;

/// The cycles one byte takes on the line in a configuration: its start
/// bit, data bits, parity bit and stop bits, each bit 32 × (code + 2)
/// cycles of the SCC's 3.672 MHz clock, the code the configuration's low
/// ten bits (94 for "1200": 1195 baud) [read out: the Plus ROM's
/// `SerSetBaud`, $41BB8C; documented: Inside Macintosh II, "The Serial
/// Drivers"].
fn byte_cycles(config: u16) -> u64 {
    let code = u64::from(config & 0x3FF) + 2;
    let data = [10, 14, 12, 16][usize::from(config >> 10 & 3)];
    let parity = if matches!(config >> 12 & 3, 0) { 0 } else { 2 };
    let stop = [2, 2, 3, 4][usize::from(config >> 14 & 3)];
    // Half-bits, to count a stop bit and a half; the 68000's 7.8336 MHz.
    (2 + data + parity + stop) * 32 * code * 7_833_600 / (2 * 3_672_000)
}

/// The cycles a `Write` to a serial driver takes besides its bytes: the
/// Device Manager's and the driver's own path [measured: `serialwrite`,
/// 200 bytes a call each at 1200 baud 104 ticks -- 1,900 to 3,200 cycles a
/// call beyond the line's].
const SERIAL_WRITE_CYCLES: u64 = 2_500;

/// The bit of `Mac::serial_open` a serial driver's reference number is.
fn serial_bit(refnum: i16) -> Option<u8> {
    (-9..=-6).contains(&refnum).then(|| 1 << (-6 - refnum))
}

/// `Open` of a serial driver: it opens.
pub fn open_serial(mac: &mut Mac, refnum: i16) {
    if let Some(bit) = serial_bit(refnum) {
        mac.serial_open |= bit;
    }
}

/// `Write` to a serial driver, if `refnum` is one: to an open output
/// driver, `noErr`, every byte written. A byte waits for the one before it
/// to be sent and for the call's own path, then goes out while the call
/// returns [measured:
/// `serialwrite`, runs of 1 to 200 bytes a call each at 1200 baud: 0, 0, 1,
/// 1, 4, 20 and 104 ticks]. The rest stop MacLoom by name.
pub fn write_serial(mac: &mut Mac, pb: u32, refnum: i16) -> Option<Result<i16, Stop>> {
    let bit = serial_bit(refnum)?;
    if matches!(refnum, -7 | -9) && mac.serial_open & bit != 0 {
        let count = mac.long(pb + 36);
        mac.set_long(pb + 40, count);
        let port = usize::from(refnum == -9);
        let each = byte_cycles(mac.serial_config[port]);
        for _ in 0..count {
            mac.cpu.cycles = mac.cpu.cycles.max(mac.serial_sent[port]) + SERIAL_WRITE_CYCLES;
            mac.serial_sent[port] = mac.cpu.cycles + each;
        }
        return Some(Ok(0));
    }
    Some(Err(Stop::Unsupported(format!(
        "Write to serial driver {refnum}, not an open output"
    ))))
}

/// `Read` of a serial driver, if `refnum` is one: MacLoom has none yet.
pub fn read_serial(refnum: i16) -> Option<Stop> {
    serial_bit(refnum)?;
    Some(Stop::Unsupported(format!("Read of serial driver {refnum}")))
}

/// `Close` of a serial driver, if `refnum` is one: `noErr`, open or not
/// [measured: `serialdrv`, `.AIn` closed twice].
pub fn close_serial(mac: &mut Mac, refnum: i16) -> Option<i16> {
    let bit = serial_bit(refnum)?;
    mac.serial_open &= !bit;
    Some(0)
}

/// A `Control` or `Status` call to a serial driver, nothing on its port
/// [measured: `serialdrv`, `serialwrite`]: closed, `notOpenErr` (-28).
/// `Control`'s `SerReset` (8), `SerSetBuf` (9), `SerHShake` (10),
/// `SerClrBrk` (12), the extended handshake (14) and 22, which ends an
/// XOFF, are `noErr`; `SerSetBrk` (11) never comes back on the Mac. The
/// driver has csCodes 8 to 27 and `KillIO`'s 1, any other `controlErr`
/// (-17) [read out: the Plus ROM, $41BA4C; measured: 99, and `ZTerm`'s
/// 19014]. `Status`'s `SerGetBuf` (2), no bytes waiting, and `SerStatus`
/// (8), no errors or holds, are `noErr`, their answers nought; any other
/// the driver's `statusErr` (-18) [read out: $41BA06; measured: 99] -- but
/// 1, the Device Manager's own, the DCE's handle.
fn serial_call(mac: &mut Mac, pb: u32, refnum: i16, control: bool) -> Result<i16, Stop> {
    let bit = serial_bit(refnum).unwrap_or(0);
    if mac.serial_open & bit == 0 {
        return Ok(-28);
    }
    let code = mac.word(pb + 26);
    match (control, code) {
        (true, 8) => {
            if matches!(refnum, -7 | -9) {
                mac.serial_config[usize::from(refnum == -9)] = mac.word(pb + 28);
            }
            Ok(0)
        }
        (true, 9 | 10 | 12 | 14 | 22) => Ok(0),
        (true, 11) => Err(Stop::Hang(
            "serial driver SerSetBrk: on the Mac it never comes back",
        )),
        (true, 0 | 2..=7 | 28..) => Ok(-17),
        (false, 2 | 8) => {
            mac.set_bytes(pb + 28, &[0; 8]);
            Ok(0)
        }
        (false, 0 | 3..=7 | 9..) => Ok(-18),
        _ => Err(Stop::Unsupported(format!(
            "serial driver {} csCode {code}",
            if control { "Control" } else { "Status" }
        ))),
    }
}

/// A call to the Sound Driver: csCode 2, by `Control` or `Status`, is
/// `noErr` [measured: `sounddrv`, as `NetTrek` makes it] -- on the Mac a
/// `Control` of csCode 1 never comes back. Others MacLoom has not met.
fn sound_call(mac: &Mac, pb: u32) -> Result<i16, Stop> {
    match mac.word(pb + 26) {
        2 => Ok(0),
        code => Err(Stop::Unsupported(format!(
            ".Sound: csCode {code} is not yet done"
        ))),
    }
}

/// `Control` (`$A004`) and `Status` (`$A005`): A0 a `CntrlParam` block, its
/// `ioCRefNum` the driver; the driver's routine run on it where the driver
/// is open, its answer in D0 and `ioResult`. Of the ROM's drivers MacLoom
/// answers the sound and serial ones itself; to the rest, as to any driver
/// not open, `notOpenErr` (-28).
fn control_or_status(mac: &mut Mac, which: u32, flags: u8) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    let refnum = mac.word(pb + IO_CREF_NUM) as i16;
    // AppleTalk's driver, MacLoom's own (`managers::appletalk`); the async
    // flag, the trap's bit 10.
    if refnum == crate::managers::appletalk::MPP_REFNUM && which == DRVR_CTL {
        let err = mac.mpp_control(pb, flags & 2 != 0)?;
        mac.set_word(pb + IO_RESULT, err as u16);
        mac.cpu.registers.d[0] = if err > 0 { 0 } else { i32::from(err) as u32 };
        return Ok(());
    }
    if serial_bit(refnum).is_some() {
        let err = serial_call(mac, pb, refnum, which == DRVR_CTL)?;
        mac.set_word(pb + IO_RESULT, err as u16);
        mac.cpu.registers.d[0] = i32::from(err) as u32;
        return Ok(());
    }
    if refnum == SONY_REFNUM {
        let err = if which == DRVR_STATUS {
            sony_status(mac, pb)
        } else {
            sony_control(mac, pb)
        };
        mac.set_word(pb + IO_RESULT, err as u16);
        mac.cpu.registers.d[0] = i32::from(err) as u32;
        return Ok(());
    }
    if refnum == SOUND_REFNUM {
        let err = sound_call(mac, pb)?;
        mac.set_word(pb + IO_RESULT, err as u16);
        mac.cpu.registers.d[0] = i32::from(err) as u32;
        return Ok(());
    }
    let err = match mac.dce(refnum) {
        Some(dce) if mac.word(dce + DCTL_FLAGS) & D_OPENED != 0 => {
            mac.driver_routine(dce, which, pb)?
        }
        _ => -28,
    };
    mac.set_word(pb + IO_RESULT, err as u16);
    mac.cpu.registers.d[0] = i32::from(err) as u32;
    Ok(())
}

/// The floppy driver, `.Sony`.
const SONY_REFNUM: i16 = -5;

/// The floppy driver's `Control`: csCode 8, `SetTagBuffer`, csParam the
/// buffer its reads put each block's tags in (nil, none); 5 (verify) and 9
/// (the track cache) `noErr`; an unknown csCode, as 99, `controlErr`
/// [measured: `sonytags`]. Others (eject, format) are taken as unknown
/// [inferred].
fn sony_control(mac: &mut Mac, pb: u32) -> i16 {
    const CS_PARAM: u32 = 28;
    match mac.word(pb + 26) {
        8 => {
            let buffer = mac.long(pb + CS_PARAM) & 0x00FF_FFFF;
            if let Some(disk) = mac.disk.as_mut() {
                disk.tag_buffer = buffer;
            }
            0
        }
        5 | 9 => 0,
        _ => -17,
    }
}

/// The floppy driver's `Status`: csCode 8, `DriveStatus`, the drive's
/// `DrvSts` record -- the track the head is on, then its drive queue
/// element as the boot left it, from the four bytes before it to
/// `needsFlush`, and `diskErrs` nought. The boot floppy's track is where
/// the head is (`managers::disktime`), 29 as the probe found it; the
/// other drive's, empty, 0; booted from the hard disk, both empty and
/// $FF00. Drive 0 is `nsDrvErr`; a drive it has not (3), `noErr` and
/// "not installed" ($FF), the rest nought. Any other csCode `statusErr`
/// [measured: `sonystatus`, `sonystatushd`; observed: Vision asks drive
/// 1's before it goes on].
fn sony_status(mac: &mut Mac, pb: u32) -> i16 {
    const CS_PARAM: u32 = 28;
    let drive = mac.word(pb + 22) as i16;
    if mac.word(pb + 26) != 8 {
        return -18;
    }
    if drive == 0 {
        return -56;
    }
    let mut record = [0u8; 22];
    let mut el = mac.long(0x308 + 2) & 0x00FF_FFFF;
    let mut found = None;
    while el != 0 {
        if mac.word(el + 6) as i16 == drive && mac.word(el + 8) as i16 == SONY_REFNUM {
            found = Some(el);
            break;
        }
        el = mac.long(el) & 0x00FF_FFFF;
    }
    if let Some(el) = found {
        let boot = mac
            .disk
            .as_ref()
            .map(|d| (d.is_hard_disk(), d.clock.cylinder()));
        let track: u16 = match boot {
            Some((true, _)) | None => 0xFF00,
            Some((false, cylinder)) if drive == 1 => cylinder as u16,
            Some((false, _)) => 0,
        };
        record[..2].copy_from_slice(&track.to_be_bytes());
        record[2..6].copy_from_slice(&mac.bytes(el - 4, 4));
        record[6..20].copy_from_slice(&mac.bytes(el, 14));
    } else {
        record[4] = 0xFF;
    }
    mac.set_bytes(pb + CS_PARAM, &record);
    0
}

/// `Control` (`$A004`).
pub fn control(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    control_or_status(mac, DRVR_CTL, flags)
}

/// `Status` (`$A005`).
pub fn status(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    control_or_status(mac, DRVR_STATUS, flags)
}

/// `KillIO` (`$A006`): a driver's pending calls stopped. MacLoom's calls
/// are done when made, so there are none: `noErr`.
#[allow(clippy::unnecessary_wraps)]
pub fn kill_io(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let pb = mac.cpu.registers.a[0];
    mac.set_word(pb + IO_RESULT, 0);
    mac.cpu.registers.d[0] = 0;
    Ok(())
}
