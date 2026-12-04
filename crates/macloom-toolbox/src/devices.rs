//! The hardware a hand works: the mouse, its button and the keyboard, and
//! the clock that makes the System see them -- `Ticks`, a sixtieth of a
//! second, every `TICK` cycles.
//!
//! What moves them is a probe's input timeline (`oracle/probes/probe.h`),
//! played as the oracle's recorder plays it on the real hardware
//! (`scripts/oracle/dump-records.lua`): while `ApplScratch` holds `'PRBI'`,
//! each step at its tick after the start. The System's own part -- events
//! made of what changed, as the Plus's interrupt handlers make them -- is
//! here too [measured: `input`]: a button down or up posts `mouseDown` or
//! `mouseUp` where the mouse is; a key down posts `keyDown`, its message
//! the key's code and its character; a key up posts `keyUp`, which
//! `SysEvtMask` ($FFEF) keeps out of the queue; a modifier key posts
//! nothing, and is in every event's modifiers while it is down.

use macloom_machine::lowmem;

use crate::dispatch::{Answer, Args};
use crate::mac::{Mac, Stop};

/// The 68000's cycles to a tick: 7.8336 MHz at the screen's 60.15 Hz
/// [measured: the timing probe's loops, each its cycle count at that rate].
pub const TICK: u64 = 130_240;

/// The cycles each tick's interrupt takes from the program: the 68000's
/// own 44 and the ROM's vertical retrace work, which MacLoom does natively
/// [measured: the timing probe's loops, each about 1.07% slower than its
/// cycles at `TICK` a tick: 1,390 a tick fits all nine].
pub const INTERRUPT: u64 = 1_390;

// Low memory.
const MTEMP: u32 = 0x828;
const RAW_MOUSE: u32 = 0x82C;
const MOUSE: u32 = 0x830;
/// `CrsrVis` and `CrsrState`: the cursor drawn or not, and its hide level.
const CRSR_VIS: u32 = 0x8CC;
const CRSR_STATE: u32 = 0x8D0;
const MB_STATE: u32 = 0x172;
const SYS_EVT_MASK: u32 = 0x144;
const KEY_MAP: u32 = 0x174;
const APPL_SCRATCH: u32 = 0xA78;
const INPUT_TAG: u32 = 0x5052_4249; // 'PRBI'

// The timeline's steps.
const MOVE: u16 = 1;
const DOWN: u16 = 2;
const UP: u16 = 3;
const KEY_DOWN: u16 = 4;
const KEY_UP: u16 = 5;

// Events.
const MOUSE_DOWN: u16 = 1;
const MOUSE_UP: u16 = 2;
const EV_KEY_DOWN: u16 = 3;
const EV_KEY_UP: u16 = 4;

/// The mouse and keyboard as they are, and where the timeline is.
#[derive(Debug, Default)]
pub struct Input {
    /// The instruction count at which the next tick falls.
    pub next_tick: u64,
    /// The instruction count at which the run stops (`Mac::run`).
    pub deadline: u64,
    /// The timeline playing, and its next step.
    playing: Option<u32>,
    next: usize,
    /// The button down.
    button: bool,
    /// The modifier keys down: their bits, as in an event's modifiers.
    held: u16,
    /// The keys down, by code.
    keys: Vec<u8>,
    /// Whether any input has been given yet.
    touched: bool,
    /// A timeline given by the host -- a corpus program's, as the oracle
    /// plays it from the program's launch: (tick, kind, a, b) -- and its
    /// next step.
    pub script: Vec<(u32, u16, u16, u16)>,
    script_next: usize,
    /// The cursor: its image, mask and hot spot, as a `Cursor` lays them
    /// out (68 bytes); whether `ObscureCursor` has hidden it until the
    /// mouse moves. Its hide level is the Mac's own, in low memory
    /// (`Mac::cursor_level`).
    pub cursor: Vec<u8>,
    pub obscured: bool,
    /// Whether the cursor is drawn though its level is below nought:
    /// `ShieldCursor` takes the level down and leaves a cursor its rect
    /// misses where it is, until `HideCursor` (`shield`).
    pub shield_kept: bool,
    /// Ticks past a whole second, counting from the launch, at which `Time`
    /// goes on.
    pub time_phase: u32,
    /// `Ticks` at the launch: the host's timeline and the clock's phase
    /// count from it.
    pub launch_ticks: u32,
}

/// A key, as `probe.h` numbers them: its code and characters, or the
/// modifier bit it sets. The codes and characters of a, q, Return, Space
/// and 1, shifted and with Command, are measured (`input`); the rest are
/// the Plus keyboard's as Inside Macintosh gives them [documented].
enum Key {
    Char { code: u8, plain: u8, shifted: u8 },
    Modifier(u16),
}

fn key(id: u16) -> Option<Key> {
    let char = |code, plain, shifted| {
        Some(Key::Char {
            code,
            plain,
            shifted,
        })
    };
    match id {
        1 => char(0x00, b'a', b'A'),
        2 => char(0x0C, b'q', b'Q'),
        3 => char(0x24, b'\r', b'\r'),
        4 => Some(Key::Modifier(0x0200)),
        5 => Some(Key::Modifier(0x0100)),
        6 => Some(Key::Modifier(0x0800)),
        7 => char(0x31, b' ', b' '),
        8 => char(0x12, b'1', b'!'),
        9 => char(0x33, 0x08, 0x08),
        10 => char(0x30, b'\t', b'\t'),
        11 => char(0x1F, b'o', b'O'),
        12 => char(0x2D, b'n', b'N'),
        13 => char(0x01, b's', b'S'),
        14 => char(0x0D, b'w', b'W'),
        _ => None,
    }
}

impl Mac {
    /// The modifiers every event carries now: the button's state (`btnState`
    /// when up) and the modifier keys down. Before any input, bits 4 to 6
    /// read set as well [measured: `events`, $00F0 throughout; `input`, $0080
    /// from its first event -- inferred, a state of the emulated keyboard
    /// the recorder's first input clears].
    pub(crate) fn modifiers(&self) -> u16 {
        let mut m = self.input.held;
        if !self.input.button {
            m |= 0x0080;
        }
        if !self.input.touched {
            m |= 0x0070;
        }
        m
    }

    /// The clock caught up with the instructions run: a tick for each
    /// `TICK` of them.
    pub(crate) fn clock(&mut self) -> Result<(), Stop> {
        while self.cpu.cycles >= self.input.next_tick {
            self.time_tasks_due()?;
            self.input.next_tick += TICK;
            self.cpu.cycles += INTERRUPT;
            let ticks = self.long(lowmem::TICKS).wrapping_add(1);
            self.set_long(lowmem::TICKS, ticks);
            let since = ticks.wrapping_sub(self.input.launch_ticks);
            // `Time`, a second every 60 ticks, at its phase.
            if since % 60 == self.input.time_phase {
                let t = self.long(TIME);
                self.set_long(TIME, t.wrapping_add(1));
            }
            self.play_input();
            self.play_script(since);
            self.vertical_retrace()?;
            self.io_done()?;
        }
        Ok(())
    }

    /// An event posted as the System posts one of the hardware's: where
    /// `SysEvtMask` lets it in.
    fn post_hardware(&mut self, what: u16, message: u32) {
        if self.word(SYS_EVT_MASK) & (1 << what) == 0 {
            return;
        }
        let modifiers = self.modifiers();
        let mut e = self.event_now(what, message, modifiers);
        e.modifiers = modifiers;
        self.events.push_back(e);
    }

    /// The host's timeline's steps due by `now`, done: its ticks count
    /// from the launch, `Ticks` 0.
    fn play_script(&mut self, now: u32) {
        while let Some(&(tick, kind, a, b)) = self.input.script.get(self.input.script_next) {
            if tick > now {
                return;
            }
            self.input.touched = true;
            self.step_input(kind, a, b);
            self.input.script_next += 1;
        }
    }

    /// The timeline's steps due by now, done.
    fn play_input(&mut self) {
        if self.long(APPL_SCRATCH) != INPUT_TAG {
            self.input.playing = None;
            return;
        }
        let t = self.long(APPL_SCRATCH + 4) & 0x00FF_FFFF;
        let now = self.long(lowmem::TICKS);
        match self.word(t + 2) {
            0 => {
                self.set_long(t + 4, now);
                self.set_word(t + 2, 1);
                self.input.playing = Some(t);
                self.input.next = 0;
                return;
            }
            1 if self.input.playing == Some(t) => {}
            _ => return,
        }
        let elapsed = now.wrapping_sub(self.long(t + 4));
        let count = usize::from(self.word(t));
        while self.input.next < count {
            let at = t + 8 + 8 * self.input.next as u32;
            if u32::from(self.word(at)) > elapsed {
                return;
            }
            let (kind, a, b) = (self.word(at + 2), self.word(at + 4), self.word(at + 6));
            self.input.touched = true;
            self.step_input(kind, a, b);
            self.input.next += 1;
        }
        self.set_word(t + 2, 2);
    }

    fn step_input(&mut self, kind: u16, a: u16, b: u16) {
        match kind {
            MOVE => {
                self.input.obscured = false;
                self.sync_cursor_vis();
                let place = (u32::from(a) << 16) | u32::from(b);
                for at in [MTEMP, RAW_MOUSE, MOUSE] {
                    self.set_long(at, place);
                }
            }
            DOWN | UP => {
                let down = kind == DOWN;
                if self.input.button != down {
                    self.input.button = down;
                    self.set_byte(MB_STATE, if down { 0 } else { 0x80 });
                    self.post_hardware(if down { MOUSE_DOWN } else { MOUSE_UP }, 0);
                }
            }
            KEY_DOWN | KEY_UP => {
                let down = kind == KEY_DOWN;
                match key(a) {
                    Some(Key::Modifier(bit)) => {
                        if down {
                            self.input.held |= bit;
                        } else {
                            self.input.held &= !bit;
                        }
                    }
                    Some(Key::Char {
                        code,
                        plain,
                        shifted,
                    }) => {
                        if down {
                            self.input.keys.push(code);
                        } else {
                            self.input.keys.retain(|&k| k != code);
                        }
                        let c = if self.input.held & 0x0200 != 0 {
                            shifted
                        } else {
                            plain
                        };
                        let message = (u32::from(code) << 8) | u32::from(c);
                        self.post_hardware(if down { EV_KEY_DOWN } else { EV_KEY_UP }, message);
                    }
                    None => {}
                }
            }
            _ => {}
        }
    }

    /// The screen as it stands: 342 rows of 64 bytes from `ScrnBase`, the
    /// cursor on it where it shows -- as the ROM draws it, `(screen AND NOT
    /// mask) XOR image` with its hot spot at the mouse.
    /// `CrsrState` ($8D0): how many more `ShowCursor`s than `HideCursor`s,
    /// 0 shown [measured: `crsrlaunch`].
    pub(crate) fn cursor_level(&self) -> i16 {
        self.word(CRSR_STATE) as i16
    }

    /// The hide level set, and `CrsrVis` ($8CC) with it: 1 while the
    /// cursor is drawn, 0 not [measured: `crsrlaunch`].
    pub(crate) fn set_cursor_level(&mut self, level: i16) {
        self.set_word(CRSR_STATE, level as u16);
        self.sync_cursor_vis();
    }

    /// `CrsrVis` as the level and `ObscureCursor` leave the cursor.
    pub(crate) fn sync_cursor_vis(&mut self) {
        let drawn = self.cursor_drawn();
        self.set_byte(CRSR_VIS, u8::from(drawn));
    }

    /// Whether the cursor is on the screen.
    fn cursor_drawn(&self) -> bool {
        (self.cursor_level() >= 0 || self.input.shield_kept) && !self.input.obscured
    }

    pub fn screen(&self) -> Vec<u8> {
        let base = self.long(lowmem::SCRN_BASE) & 0x00FF_FFFF;
        let mut screen = self.bytes(base, 342 * 64);
        if self.cursor_drawn() && self.input.cursor.len() == 68 {
            let c = &self.input.cursor;
            let word = |at: usize| u16::from_be_bytes([c[at], c[at + 1]]);
            let (hv, hh) = (word(64) as i16, word(66) as i16);
            let (mv, mh) = self.mouse();
            let (top, left) = (i32::from(mv - hv), i32::from(mh - hh));
            for row in 0..16 {
                let y = top + row;
                if !(0..342).contains(&y) {
                    continue;
                }
                let (image, mask) = (word(2 * row as usize), word(32 + 2 * row as usize));
                for col in 0..16 {
                    let x = left + col;
                    if !(0..512).contains(&x) {
                        continue;
                    }
                    let bit = 0x8000 >> col;
                    let at = (y * 64 + x / 8) as usize;
                    let b = 0x80u8 >> (x & 7);
                    if mask & bit != 0 {
                        screen[at] &= !b;
                    }
                    if image & bit != 0 {
                        screen[at] ^= b;
                    }
                }
            }
        }
        screen
    }

    /// Whether the button is down.
    pub(crate) fn button_down(&self) -> bool {
        self.input.button
    }

    /// Time let pass: `ticks` ticks, the timeline played through them, as
    /// a loop of the ROM's would spend them.
    ///
    /// The run's deadline holds here as in the run loop: reached, the run
    /// stops where it is -- inside the trap, mid-gesture -- as a screen at
    /// that moment wants.
    pub(crate) fn idle(&mut self, ticks: u32) -> Result<(), Stop> {
        for _ in 0..ticks {
            self.cpu.cycles = self.cpu.cycles.max(self.input.next_tick);
            self.clock()?;
            if self.cpu.cycles >= self.input.deadline {
                return Err(Stop::Budget);
            }
        }
        Ok(())
    }

    /// The mouse, global.
    fn mouse(&self) -> (i16, i16) {
        let m = self.long(MOUSE);
        ((m >> 16) as i16, m as i16)
    }
}

/// `Delay` (`$A03B`): A0 ticks let pass; D0 `Ticks` after.
#[allow(clippy::unnecessary_wraps)]
pub fn delay(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let ticks = mac.cpu.registers.a[0];
    mac.idle(ticks.min(36_000))?;
    mac.cpu.registers.d[0] = mac.long(lowmem::TICKS);
    Ok(())
}

/// `TickCount: LONGINT` (`$A975`): `Ticks`.
pub fn tick_count(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    Ok(Answer::Long(mac.long(lowmem::TICKS)))
}

/// `Button: Boolean` (`$A974`): the button down [measured: `input`
/// `after`].
#[allow(clippy::unnecessary_wraps)]
pub fn button(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    Ok(Answer::Boolean(mac.input.button))
}

/// `StillDown: Boolean` (`$A973`): the button down, and no `mouseUp`
/// waiting.
#[allow(clippy::unnecessary_wraps)]
pub fn still_down(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    let up = mac.events.iter().any(|e| e.what == MOUSE_UP);
    Ok(Answer::Boolean(mac.input.button && !up))
}

/// `WaitMouseUp: Boolean` (`$A977`): as `StillDown`, the `mouseUp` taken
/// off the queue if there is one.
#[allow(clippy::unnecessary_wraps)]
pub fn wait_mouse_up(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    if let Some(i) = mac.events.iter().position(|e| e.what == MOUSE_UP) {
        mac.events.remove(i);
        return Ok(Answer::Boolean(false));
    }
    Ok(Answer::Boolean(mac.input.button))
}

/// `GetMouse(VAR mouseLoc)` (`$A972`): the mouse, local to the current
/// port [measured: `input` `after`].
pub fn get_mouse(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let var = args.long(mac);
    let (v, h) = mac.mouse();
    let bounds = mac.rect(mac.the_port() + 8);
    mac.set_word(var, (v + bounds.top) as u16);
    mac.set_word(var + 2, (h + bounds.left) as u16);
    Ok(Answer::Nothing)
}

/// `GetKeys(VAR theKeys)` (`$A976`): the keyboard as a map of 128 bits, a
/// key's bit set while it is down.
pub fn get_keys(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let var = args.long(mac);
    let mut map = [0u8; 16];
    for &code in &mac.input.keys {
        map[usize::from(code >> 3)] |= 1 << (code & 7);
    }
    for (bit, code) in [(0x0100, 0x37u8), (0x0200, 0x38), (0x0800, 0x3A)] {
        if mac.input.held & bit != 0 {
            map[usize::from(code >> 3)] |= 1 << (code & 7);
        }
    }
    mac.set_bytes(var, &map);
    mac.set_bytes(KEY_MAP, &map);
    Ok(Answer::Nothing)
}

/// `InitCursor` (`$A850`): the arrow, shown.
#[allow(clippy::unnecessary_wraps)]
pub fn init_cursor(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    // The arrow, as `InitGraf` put it in the QuickDraw globals, 108 below
    // `thePort`'s place.
    let globals = mac.long(mac.cpu.registers.a[5]);
    mac.input.cursor = mac.bytes(globals.wrapping_sub(108), 68);
    mac.input.obscured = false;
    mac.input.shield_kept = false;
    mac.set_cursor_level(0);
    Ok(Answer::Nothing)
}

/// `SetCursor(crsr)` (`$A851`).
pub fn set_cursor(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let at = args.long(mac);
    mac.input.cursor = mac.bytes(at, 68);
    Ok(Answer::Nothing)
}

/// `HideCursor` (`$A852`).
#[allow(clippy::unnecessary_wraps)]
pub fn hide_cursor(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    mac.input.shield_kept = false;
    mac.set_cursor_level(mac.cursor_level() - 1);
    Ok(Answer::Nothing)
}

/// `ShowCursor` (`$A853`): shown again once as many as were hidden; never
/// more than shown.
#[allow(clippy::unnecessary_wraps)]
pub fn show_cursor(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    mac.set_cursor_level((mac.cursor_level() + 1).min(0));
    Ok(Answer::Nothing)
}

/// `ShieldCursor(shieldRect, offsetPt)` (`$A855`): the rect less the
/// point, global; the level taken down one, and the cursor taken off the
/// screen only where its own 16-by-16 rect meets the rect -- or its left
/// is at 496 or past -- else left drawn as it is [read out: the Plus ROM's,
/// $4082FE and $401DC8; measured: `shield`]. `ShowCursor` balances it.
pub fn shield_cursor(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let r = mac.rect(args.long(mac));
    let offset = args.long(mac);
    let (ov, oh) = ((offset >> 16) as i16, offset as i16);
    let (top, left, bottom, right) = (
        r.top.wrapping_sub(ov),
        r.left.wrapping_sub(oh),
        r.bottom.wrapping_sub(ov),
        r.right.wrapping_sub(oh),
    );
    let c = &mac.input.cursor;
    let hot = if c.len() == 68 {
        (
            i16::from_be_bytes([c[64], c[65]]),
            i16::from_be_bytes([c[66], c[67]]),
        )
    } else {
        (0, 0)
    };
    let (mv, mh) = mac.mouse();
    let (ct, cl) = (mv - hot.0, mh - hot.1);
    let (cb, cr) = (ct + 16, cl + 16);
    let misses = cl < 496 && (bottom < ct || right <= cl || top >= cb || left >= cr);
    let drawn = mac.cursor_drawn();
    mac.input.shield_kept = misses && (drawn || mac.input.shield_kept);
    mac.set_cursor_level(mac.cursor_level() - 1);
    Ok(Answer::Nothing)
}

/// `ObscureCursor` (`$A856`): hidden until the mouse moves.
#[allow(clippy::unnecessary_wraps)]
pub fn obscure_cursor(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    mac.input.obscured = true;
    mac.sync_cursor_vis();
    Ok(Answer::Nothing)
}

/// `GetCursor(cursorID): CursHandle` (`$A9B9`): the `CURS` resource.
pub fn get_cursor(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let id = args.signed(mac);
    Ok(Answer::Long(mac.resource(*b"CURS", id).unwrap_or(0)))
}

/// `WriteParam` (`$A038`): the system parameters in low memory (`SysParam`,
/// $1F8) written to the clock chip's RAM -- which MacLoom does not keep
/// apart from low memory, so there is nothing to do but answer.
#[allow(clippy::unnecessary_wraps)]
pub fn write_param(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    mac.cpu.registers.d[0] = 0;
    Ok(())
}

/// The Plus's clock chip's parameter RAM as the oracle's holds it: nought
/// but `SysParam`'s twenty bytes -- its last four at $08, its first
/// sixteen at $10 -- and "Bugs" at $0C between [measured: `xpram`].
pub const XPRAM: [u8; 256] = {
    let mut x = [0u8; 256];
    let sys: [u8; 20] = [
        0xA8, 0, 0, 0, 0xCC, 0x0A, 0xCC, 0x0A, 0, 0, 0, 0, 0, 2, 0x63, 0, 3, 0x88, 0, 0x4C,
    ];
    let mut i = 0;
    while i < 16 {
        x[0x10 + i] = sys[i];
        i += 1;
    }
    while i < 20 {
        x[0x08 + i - 16] = sys[i];
        i += 1;
    }
    x[0x0C] = b'B';
    x[0x0D] = b'u';
    x[0x0E] = b'g';
    x[0x0F] = b's';
    x
};

/// `ReadXPRam` (`$A051`) and `WriteXPRam` (`$A052`): D0's low word the
/// first byte, its high word how many, A0 the buffer -- the Plus has the
/// chip's 256 bytes, `HWCfgFlags` ($B22) saying so [read out: the ROM's,
/// $40FE18, -87 without; measured: `xpram`]. The address wraps within
/// them.
#[allow(clippy::unnecessary_wraps)]
pub fn read_xpram(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    xpram(mac, false)
}

/// `WriteXPRam` (`$A052`).
#[allow(clippy::unnecessary_wraps)]
pub fn write_xpram(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    xpram(mac, true)
}

#[allow(clippy::unnecessary_wraps)]
fn xpram(mac: &mut Mac, write: bool) -> Result<(), Stop> {
    let d0 = mac.cpu.registers.d[0];
    let (start, count) = (d0 as u16, (d0 >> 16) as u16);
    let buf = mac.cpu.registers.a[0];
    for i in 0..u32::from(count) {
        let at = usize::from((u32::from(start) + i) as u8);
        if write {
            mac.xpram[at] = mac.byte(buf + i);
        } else {
            mac.set_byte(buf + i, mac.xpram[at]);
        }
    }
    mac.cpu.registers.d[0] = 0;
    Ok(())
}

/// `Time`: the clock, seconds since 1904.
pub const TIME: u32 = 0x20C;

/// `ReadDateTime` (`$A039`): the clock's seconds since 1904 (`Time`) put
/// where A0 points.
#[allow(clippy::unnecessary_wraps)]
pub fn read_date_time(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let at = mac.cpu.registers.a[0];
    let now = mac.long(TIME);
    mac.set_long(at, now);
    mac.cpu.registers.d[0] = 0;
    Ok(())
}

/// `SecondsToDate` (`$A9C6`): D0's seconds since 1904 taken apart into the
/// date-time record A0 points at -- year, month, day, hour, minute,
/// second, day of the week (1 Sunday) [documented: Inside Macintosh
/// II-380].
#[allow(clippy::unnecessary_wraps)]
pub fn seconds_to_date(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    let secs = mac.cpu.registers.d[0];
    let at = mac.cpu.registers.a[0];
    for (i, v) in date_of(secs).iter().enumerate() {
        mac.set_word(at + 2 * i as u32, *v);
    }
    Ok(Answer::Nothing)
}

/// `DateToSeconds` (`$A9C7`): the date-time record A0 points at as seconds
/// since 1904, in D0 -- as the ROM reckons it, by words, so that a field
/// out of its range wraps as there (the day of the week unread) [read
/// out: the Plus ROM, $4170CA; measured: `date2secs`].
#[allow(clippy::unnecessary_wraps)]
pub fn date_to_seconds(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    let at = mac.cpu.registers.a[0];
    let [year, month, day, hour, minute, second] =
        std::array::from_fn(|i| mac.word(at + 2 * i as u32));
    let mut secs = u32::from(second);
    let hm = u32::from(hour) * 60;
    secs = secs.wrapping_add(u32::from((hm as u16).wrapping_add(minute)) * 60);
    let mut days = day.wrapping_sub(1);
    let years = (u32::from(year.wrapping_sub(1904)) * 1461 + 3) >> 2;
    days = days.wrapping_add(years as u16);
    let mut m = month.wrapping_sub(1);
    if m as i16 > 1 {
        m = m.wrapping_sub(2);
        days = days.wrapping_add(if year.trailing_zeros() >= 2 { 60 } else { 59 });
    }
    let into = ((u32::from(m) * 3917) as u16).wrapping_add(52) >> 7;
    days = days.wrapping_add(into);
    secs = secs.wrapping_add(u32::from(days) * 86_400);
    mac.cpu.registers.d[0] = secs;
    Ok(Answer::Nothing)
}

/// Seconds since 1 January 1904 as year, month, day, hour, minute, second
/// and day of the week (1 Sunday; 1904 began on a Friday).
pub fn date_of(secs: u32) -> [u16; 7] {
    let mut days = secs / 86_400;
    let rest = secs % 86_400;
    let weekday = ((days + 5) % 7 + 1) as u16;
    let mut year = 1904u32;
    loop {
        let len =
            if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) {
                366
            } else {
                365
            };
        if days < len {
            break;
        }
        days -= len;
        year += 1;
    }
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let months = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let mut month = 0;
    while days >= months[month] {
        days -= months[month];
        month += 1;
    }
    [
        year as u16,
        month as u16 + 1,
        days as u16 + 1,
        (rest / 3600) as u16,
        (rest / 60 % 60) as u16,
        (rest % 60) as u16,
        weekday,
    ]
}

/// `SysBeep(duration)` (`$A9C8`): the speaker sounded -- there is no
/// sound here, and nothing changes on the screen while the volume is not
/// nought [documented: Inside Macintosh I-428] -- and the program kept
/// waiting until it is done: its duration in ticks and three more, under
/// System 6.0.8 on the Plus [measured: `beeptime`, 0 to 120 ticks, three
/// times each]. A negative duration taken as nought, not measured.
pub fn sys_beep(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let duration = args.signed(mac).max(0) as u32;
    mac.idle(duration + 3)?;
    Ok(Answer::Nothing)
}

#[cfg(test)]
mod date_tests {
    #[test]
    fn dates() {
        // 1 January 1904, a Friday; 1 January 2000, a Saturday.
        assert_eq!(super::date_of(0), [1904, 1, 1, 0, 0, 0, 6]);
        assert_eq!(super::date_of(3_029_529_600), [2000, 1, 1, 0, 0, 0, 7]);
    }
}
