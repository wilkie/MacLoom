//! The Mac: the 68000, its address space, and the Toolbox's state; the run
//! loop that answers the traps.
//!
//! The core stops at every A-line word (`Exit::ALine`), and `trap` does what
//! the ROM's dispatcher does: it reads the trap's entry from the trap table
//! in guest memory. Where the entry is still MacLoom's own stub, the trap's
//! function runs at once, in Rust. Where a program has patched it
//! (`SetTrapAddress`), the patch is called as the ROM would call it, and when
//! the patch calls on through the address it saved -- MacLoom's stub -- the
//! core stops at the stub's F-line word (`Exit::FLine`) and the function runs
//! then, returning to the patch.

use std::collections::BTreeMap;

use macloom_m68k::{Cpu, Exit};
use macloom_rsrc::Fork;

use crate::bus::{MacBus, ROM_BASE};
use crate::dispatch;
use crate::managers::file::Volume;
use crate::managers::memory::Heap;
use crate::traps::{OS_TABLE, TOOLBOX_ENTRIES, TOOLBOX_TABLE, Trap};

/// An argument to a guest routine (`Mac::call_guest`).
#[derive(Clone, Copy, Debug)]
pub enum Arg {
    Word(u16),
    Long(u32),
}

/// Why a run stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop {
    /// `ShutDown`: the program is done, as the oracle's probes end.
    ShutDown,
    /// `ExitToShell`.
    ExitToShell,
    /// A trap MacLoom has no function for, by word and name.
    Unimplemented(u16, &'static str),
    /// A system error, as `SysError` raises it: the bomb box, and the end of
    /// the program. `_Unimplemented` raises 12, `dsCoreErr`.
    SysError(i16),
    /// Something MacLoom cannot do yet, said in words.
    Unsupported(String),
    /// The budget of cycles was spent.
    Budget,
    /// The core stopped otherwise: halted, stopped, an access to nothing.
    Core(Exit),
    /// The machine hangs, as the Mac does, said in words: the program
    /// never runs again, and the screen stays as it is.
    Hang(&'static str),
}

/// The machine and the Toolbox's state.
#[derive(Debug)]
pub struct Mac {
    pub cpu: Cpu,
    pub bus: MacBus,
    /// The application's resource fork.
    pub app: Fork,
    /// The System file's resource fork, where the fonts, the definition
    /// procedures and the System's other resources are; `None` without one.
    pub system: Option<Fork>,
    /// Fonts read so far, by `FONT` ID.
    pub fonts: BTreeMap<i16, crate::quickdraw::font::Font>,
    /// Its name, as `CurApName` has it.
    pub app_name: String,
    /// The volume the application is on, and writes to.
    pub volume: Volume,
    pub heap: Heap,
    /// Resources loaded, by type and ID: their handles.
    pub resources: BTreeMap<([u8; 4], i16, u16), u32>,
    /// The ROM's own resources a program has been given, by type and ID:
    /// their handles (`managers::resource::rom_resource`).
    pub rom_resources: BTreeMap<([u8; 4], i16), u32>,
    /// Resource files opened by `OpenResFile`, in the order opened: each its
    /// reference number and its fork (`managers::resource`).
    pub res_files: Vec<(u16, Fork)>,
    /// The parameter block a driver's routines are given
    /// (`managers::device`), 0 until one is wanted.
    pub device_block: u32,
    /// The dialogs made and not disposed of: a desk accessory's own
    /// `windowKind` is its reference number, not `dialogKind`.
    pub dialogs: std::collections::BTreeSet<u32>,
    /// Every trap called, in order: the word.
    pub calls: Vec<u16>,
    /// Traps answered only as stubs, by word: how many times.
    pub stubbed: BTreeMap<u16, usize>,
    /// The A5 world laid out at launch.
    pub launch: crate::launch::Launch,
    /// The region `OpenRgn` is recording, until `CloseRgn`.
    pub open_region: Option<crate::quickdraw::region::Region>,
    /// The lines drawn while a region is open, each `(h1, v1, h2, v2)`.
    pub open_lines: Vec<(i16, i16, i16, i16)>,
    /// The polygon open (`OpenPoly`): its handle, and its points so far.
    pub open_poly: Option<(u32, Vec<(i16, i16)>)>,
    /// The resource maps in memory (`managers::resmap`).
    pub res_maps: crate::managers::resmap::Maps,
    /// A stop met where it could not be returned -- in guest code a
    /// resource's loading called -- raised when the trap ends.
    pub pending: Option<Stop>,
    /// A vertical retrace task is running (`managers::vbl`).
    pub in_vbl: bool,
    /// The sound channel with a synthesizer, if one is open
    /// (`managers::sound`).
    pub synth_channel: Option<u32>,
    /// The Sound Manager's system beep state: 1, on.
    pub sys_beep_state: u16,
    /// Which of the serial drivers are open, a bit each by unit less 5
    /// (`managers::device::serial_refnum`).
    pub serial_open: u8,
    /// Each port's output configuration, as `SerReset` last set it.
    pub serial_config: [u16; 2],
    /// Each port's output: the cycle at which its last byte is sent.
    pub serial_sent: [u64; 2],
    /// `.MPP`'s variables, once it is open (`managers::appletalk`).
    pub appletalk: Option<u32>,
    /// Asynchronous calls not yet finished: the tick each is due, its
    /// block, its result (`Mac::io_done`).
    pub io_pending: Vec<(u32, u32, i16)>,
    /// The Script Manager's variables a program has set: by script (-1
    /// for `SetEnvirons`' own) and verb (`managers::script`).
    pub script_vars: BTreeMap<(i16, u16), u32>,
    /// The clock chip's 256 bytes of parameter RAM (`devices::read_xpram`).
    pub xpram: [u8; 256],
    /// The Time Manager's primed tasks, and each extended task's last
    /// run: its `tmWakeUp` and the cycle (`managers::time`).
    pub time_tasks: Vec<crate::managers::time::Primed>,
    pub time_wake: BTreeMap<u32, (u32, u64)>,
    /// The SCSI bus, between the SCSI Manager's calls.
    pub scsi: crate::managers::scsi::Scsi,
    /// The Notification Manager's queue: each request's address.
    pub notifications: Vec<u32>,
    /// The event queue (`managers::event`).
    pub events: crate::managers::event::Queue,
    /// Windows between `BeginUpdate` and `EndUpdate`: their visible regions
    /// as they were.
    pub updating: crate::managers::event::Saved,
    /// `ParamText`'s four strings.
    pub param_text: [Vec<u8>; 4],
    /// Alerts on the screen: their icon (-1 for none) and the default
    /// item to outline, by dialog.
    pub alert_extras: BTreeMap<u32, (i16, usize)>,
    /// The mouse, its button, the keyboard, and the clock (`devices`).
    pub input: crate::devices::Input,
    /// The HFS volume the program was launched from, where it was
    /// (`managers::disk`); else the File Manager is `volume`'s.
    pub disk: Option<crate::managers::disk::Disk>,
}

/// Where the stubs begin in MacLoom's ROM, and how many there are: one for
/// each OS number, then one for each Toolbox number.
const STUBS: u32 = ROM_BASE + 0x100;
const STUB_COUNT: u32 = 256 + TOOLBOX_ENTRIES as u32;

/// The address of a trap's stub: an F-line word naming it, then RTS.
pub fn stub_address(trap: Trap) -> u32 {
    STUBS + 4 * stub_index(trap)
}

fn stub_index(trap: Trap) -> u32 {
    match trap {
        Trap::Os { number, .. } => u32::from(number),
        Trap::Toolbox { number, .. } => 256 + u32::from(number % TOOLBOX_ENTRIES),
    }
}

/// Where guest code that MacLoom called returns to: an F-line word of its
/// own, after the stubs (`Mac::call_guest`).
pub const RETURN_WORD: u16 = 0xFFFE;
pub const RETURN_ADDRESS: u32 = STUBS + 4 * STUB_COUNT;

/// Where the 68000's exceptions go -- bus and address errors, an illegal
/// instruction, a division by zero, `CHK`, `TRAPV`, a privilege violation,
/// a trace -- an F-line word of its own after the return word: the System
/// Error Handler's alert for each, as the ROM's handlers call `SysError`
/// with the vector's number less one [observed: Kye's "address error"].
pub const EXCEPTION_WORD: u16 = 0xFFFD;
pub const EXCEPTION_ADDRESS: u32 = RETURN_ADDRESS + 2;

/// Where `TEInit` points TextEdit's hooks, `TEDoText` and `TERecal`: an
/// F-line word of its own after the exception's. MacLoom's TextEdit does
/// their work itself; a program calling one stops MacLoom by name.
pub const TE_HOOK_WORD: u16 = 0xFFFC;
pub const TE_HOOK_ADDRESS: u32 = EXCEPTION_ADDRESS + 2;

/// The Plus ROM's version word, at `ROMBase` + 8.
pub const ROM_VERSION: u16 = 0x0075;

/// MacLoom's ROM: the stubs, then the return word.
pub fn rom() -> Vec<u8> {
    let mut rom = vec![0; (STUBS - ROM_BASE + 4 * STUB_COUNT + 6) as usize];
    // The ROM's version, in its header, which programs read to know the
    // machine: the Plus's $0075 [read out: the Plus ROM's bytes 8 and 9;
    // Trivia Bingo runs only on the ROMs it knows]. A number, not code.
    rom[8..10].copy_from_slice(&ROM_VERSION.to_be_bytes());
    let at = (RETURN_ADDRESS - ROM_BASE) as usize;
    rom[at..at + 2].copy_from_slice(&RETURN_WORD.to_be_bytes());
    rom[at + 2..at + 4].copy_from_slice(&EXCEPTION_WORD.to_be_bytes());
    rom[at + 4..at + 6].copy_from_slice(&TE_HOOK_WORD.to_be_bytes());
    for i in 0..STUB_COUNT {
        let at = (STUBS - ROM_BASE + 4 * i) as usize;
        rom[at..at + 2].copy_from_slice(&(0xF000 | i as u16).to_be_bytes());
        rom[at + 2..at + 4].copy_from_slice(&0x4E75u16.to_be_bytes());
    }
    rom
}

impl Mac {
    /// Runs until the program stops, or `budget` cycles have passed.
    pub fn run(&mut self, budget: u64) -> Stop {
        let end = self.cpu.cycles.saturating_add(budget);
        loop {
            match self.run_until(end.saturating_sub(self.cpu.cycles), false) {
                Ok(()) => return Stop::Budget,
                // The shell launched: the program again (`relaunch`).
                Err(Stop::ExitToShell) if self.relaunch() => {}
                Err(stop) => return stop,
            }
        }
    }

    /// The run loop: until something stops it, or -- for a call MacLoom
    /// made into the guest -- until that call returns to `RETURN_ADDRESS`.
    pub(crate) fn run_until(&mut self, budget: u64, returning: bool) -> Result<(), Stop> {
        // Time is the 68000's cycles. The deadline counts every cycle, and
        // every tick a native wait lets pass (`devices::Mac::idle`); a call
        // into guest code keeps the run's.
        let deadline = self.cpu.cycles.saturating_add(budget);
        if !returning || self.input.deadline == 0 {
            self.input.deadline = deadline;
        }
        let end = deadline.min(self.input.deadline);
        while self.cpu.cycles < end {
            // Each slice ends at the next tick, so the clock (`devices`)
            // keeps time with the cycles. A trap MacLoom answers costs what
            // the part's exception would -- not yet what the ROM's routine
            // would.
            let limit = self
                .input
                .next_tick
                .min(end)
                .min(self.next_time_task().unwrap_or(u64::MAX));
            let exit = self
                .cpu
                .run_to(&mut self.bus, limit.max(self.cpu.cycles + 1));
            if !matches!(exit, Exit::Budget) {
                self.cpu.instructions += 1;
                self.cpu.cycles += u64::from(Cpu::EXCEPTION_CYCLES);
            }
            self.time_tasks_due()?;
            self.clock()?;
            // A jump into low memory runs what is there, as on the Mac: at
            // nought, $00F8, an illegal instruction, and the System's
            // alert [measured: Aaron's Register, the Mac's "illegal
            // instruction"]. The first such jump is kept in
            // `cpu.wild_jump`, for telling where guest code went wrong.
            match exit {
                Exit::Budget => {}
                Exit::ALine(word) => {
                    self.trap(word)?;
                }
                Exit::FLine(RETURN_WORD)
                    if returning && self.cpu.registers.pc == RETURN_ADDRESS =>
                {
                    return Ok(());
                }
                Exit::FLine(EXCEPTION_WORD) if self.cpu.registers.pc == EXCEPTION_ADDRESS => {
                    let vector = self.cpu.last_exception.map_or(0, |(v, _)| v);
                    return Err(self.system_error(i16::from(vector) - 1));
                }
                Exit::FLine(TE_HOOK_WORD) if self.cpu.registers.pc == TE_HOOK_ADDRESS => {
                    return Err(Stop::Unsupported(
                        "a program called TextEdit's hook, TEDoText or TERecal".into(),
                    ));
                }
                Exit::FLine(word) => {
                    self.stub_called(word)?;
                }
                other => return Err(Stop::Core(other)),
            }
        }
        Err(Stop::Budget)
    }

    /// Calls a Pascal routine of the guest's -- a definition procedure, a
    /// filter -- and answers its result: room for it pushed, then the
    /// arguments left to right, each a word or a long, then the return
    /// address, MacLoom's `RETURN_ADDRESS`. The registers are as they were
    /// after, but for the result read off the stack.
    pub fn call_guest(&mut self, address: u32, args: &[Arg], result: u32) -> Result<u32, Stop> {
        self.call_guest_from(address, args, result, 0)
    }

    /// `call_guest`, the room for the result holding `initial` (its low
    /// `result` bytes) rather than zero, as a caller in the ROM leaves it.
    pub fn call_guest_from(
        &mut self,
        address: u32,
        args: &[Arg],
        result: u32,
        initial: u32,
    ) -> Result<u32, Stop> {
        let saved = self.cpu.registers.clone();
        let mut sp = self.cpu.registers.sp().wrapping_sub(result);
        let result_at = sp;
        for i in 0..result {
            let byte = initial >> (8 * (result - 1 - i));
            self.set_byte(result_at + i, byte as u8);
        }
        for arg in args {
            match *arg {
                Arg::Word(w) => {
                    sp = sp.wrapping_sub(2);
                    self.set_word(sp, w);
                }
                Arg::Long(l) => {
                    sp = sp.wrapping_sub(4);
                    self.set_long(sp, l);
                }
            }
        }
        sp = sp.wrapping_sub(4);
        self.set_long(sp, RETURN_ADDRESS);
        self.cpu.registers.set_sp(sp);
        self.cpu.registers.pc = address;
        let outcome = self.run_until(500_000_000, true);
        let value = match result {
            2 => u32::from(self.word(result_at)),
            4 => self.long(result_at),
            _ => 0,
        };
        self.cpu.registers = saved;
        outcome.map(|()| value)
    }

    /// Calls a routine of the guest's that takes its arguments in
    /// registers -- a TextEdit hook -- `set` giving them; its return
    /// address MacLoom's `RETURN_ADDRESS`. The registers are as they were
    /// after.
    pub fn call_guest_with(
        &mut self,
        address: u32,
        set: impl FnOnce(&mut macloom_m68k::Registers),
    ) -> Result<(), Stop> {
        let saved = self.cpu.registers.clone();
        set(&mut self.cpu.registers);
        let sp = self.cpu.registers.sp().wrapping_sub(4);
        self.set_long(sp, RETURN_ADDRESS);
        self.cpu.registers.set_sp(sp);
        self.cpu.registers.pc = address;
        let outcome = self.run_until(500_000_000, true);
        self.cpu.registers = saved;
        outcome
    }

    /// Where a program has patched a trap, its patch: the entry, where it
    /// is not MacLoom's own stub.
    pub(crate) fn trap_patch(&self, word: u16) -> Option<u32> {
        let trap = Trap::decode(word)?;
        let target = self.long(Self::table_entry(trap));
        (target != stub_address(trap)).then_some(target)
    }

    /// The trap table entry a trap word reads.
    pub fn table_entry(trap: Trap) -> u32 {
        match trap {
            Trap::Os { number, .. } => OS_TABLE + 4 * u32::from(number),
            Trap::Toolbox { number, .. } => TOOLBOX_TABLE + 4 * u32::from(number % TOOLBOX_ENTRIES),
        }
    }

    /// An A-line word, the core stopped at it.
    fn trap(&mut self, word: u16) -> Result<(), Stop> {
        let trap = Trap::decode(word).expect("an A-line word");
        let pc = self.cpu.registers.pc;
        let target = self.long(Self::table_entry(trap));
        if target == stub_address(trap)
            && let Trap::Toolbox { number, auto_pop } = trap
            && let Some(pack) = crate::managers::package::number(number)
        {
            return crate::managers::package::enter(self, pack, pc.wrapping_add(2), auto_pop);
        }
        if target == stub_address(trap) {
            self.cpu.registers.pc = pc.wrapping_add(2);
            let auto_pop = matches!(trap, Trap::Toolbox { auto_pop: true, .. });
            let ret = if auto_pop {
                Some(self.pop_long())
            } else {
                None
            };
            dispatch::call(self, word)?;
            if let Some(stop) = self.pending.take() {
                return Err(stop);
            }
            if let Some(ret) = ret {
                self.cpu.registers.pc = ret;
            }
            return Ok(());
        }
        // Patched: called as the ROM's dispatcher calls it.
        match trap {
            Trap::Toolbox { auto_pop, .. } => {
                if !auto_pop {
                    self.push_long(pc.wrapping_add(2));
                }
                self.cpu.registers.pc = target;
                Ok(())
            }
            Trap::Os { .. } => self.call_os_patch(word, target, pc.wrapping_add(2)),
        }
    }

    /// A patched OS trap, called as the Plus ROM's dispatcher ($401F52)
    /// calls it: on the stack the exception's PC and SR, a spare word, D1,
    /// D2 and A2, then A0 and A1 -- A1 alone where the trap's bit 8 says A0
    /// is a result -- then the return; D1 the trap word, D2 its entry's
    /// offset in the table, A2 the routine. Back from it, those are
    /// restored, the flags set by `TST.W D0`, and the caller resumed.
    fn call_os_patch(&mut self, word: u16, target: u32, resume: u32) -> Result<(), Stop> {
        let keep_a0 = word & 0x0100 == 0;
        let r = &self.cpu.registers;
        let (d1, d2, a0, a1, a2, sr) = (r.d[1], r.d[2], r.a[0], r.a[1], r.a[2], r.sr);
        self.push_long(resume);
        let sp = self.cpu.registers.sp().wrapping_sub(4);
        self.cpu.registers.set_sp(sp);
        self.set_word(sp + 2, sr);
        self.set_word(sp, 0);
        self.push_long(a2);
        self.push_long(d2);
        self.push_long(d1);
        if keep_a0 {
            self.push_long(a1);
            self.push_long(a0);
        } else {
            self.push_long(a1);
        }
        let regs = &mut self.cpu.registers;
        regs.d[1] = (d1 & 0xFFFF_0000) | u32::from(word);
        regs.d[2] = (d2 & 0xFFFF_0000) | (u32::from(word & 0xFF) << 2);
        regs.a[2] = target;
        self.push_long(RETURN_ADDRESS);
        self.cpu.registers.pc = target;
        self.run_until(500_000_000, true)?;
        if keep_a0 {
            self.cpu.registers.a[0] = self.pop_long();
        }
        self.cpu.registers.a[1] = self.pop_long();
        self.cpu.registers.d[1] = self.pop_long();
        self.cpu.registers.d[2] = self.pop_long();
        self.cpu.registers.a[2] = self.pop_long();
        let sp = self.cpu.registers.sp().wrapping_add(4);
        self.cpu.registers.set_sp(sp);
        let pc = self.pop_long();
        let d0 = self.cpu.registers.d[0] as u16;
        let regs = &mut self.cpu.registers;
        // N and Z by D0's word, V and C clear, X kept.
        regs.sr = (regs.sr & !0x0F)
            | if d0 == 0 { 0x04 } else { 0 }
            | if d0 & 0x8000 != 0 { 0x08 } else { 0 };
        regs.pc = pc;
        Ok(())
    }

    /// A stub reached through its address, as a patch calls the trap it
    /// patched: the trap runs, and returns to the patch.
    fn stub_called(&mut self, word: u16) -> Result<(), Stop> {
        let index = u32::from(word & 0x0FFF);
        if index >= STUB_COUNT || self.cpu.registers.pc != STUBS + 4 * index {
            // A coprocessor's instruction -- an F-line word anywhere but at
            // its own stub -- which a Plus has no coprocessor for:
            // `SysError` 10, "coprocessor not installed" [observed:
            // Consecutive Four's and Unicycle's screens, their 68881's
            // instructions].
            return Err(self.system_error(10));
        }
        // An OS routine reads its flag bits (9 and 10) from D1, where the
        // dispatcher put the trap word: a patch calling the original sets
        // them there as it likes [read out: the Plus ROM's
        // `GetTrapAddress`, $401FBA; observed: the Apple Installer's
        // `SetTrapAddress` patch, which sets D1 to reach the Toolbox
        // table].
        let trap_word = if index < 256 {
            0xA000 | (self.cpu.registers.d[1] as u16 & 0x0600) | index as u16
        } else {
            0xA800 | (index - 256) as u16
        };
        // The return made the PC before the trap runs, as though the trap
        // were the word before it: a trap that reads where it was called
        // from sees the caller -- `LoadSeg`, called by address with a jump
        // table entry's return pushed, as the THINK C runtime calls it --
        // and one that sends the PC elsewhere does so.
        let ret = self.pop_long();
        self.cpu.registers.pc = ret;
        dispatch::call(self, trap_word)?;
        if let Some(stop) = self.pending.take() {
            return Err(stop);
        }
        Ok(())
    }

    // Guest memory, by address.

    /// Memory as a trap reads it: RAM, or past it the ROM -- a pattern or
    /// a string a definition procedure in the ROM passes from its own code
    /// (`managers::resource::rom_resource`) -- and nought elsewhere.
    pub fn byte(&self, address: u32) -> u8 {
        self.bus
            .ram
            .byte(address)
            .or_else(|| self.bus.rom_byte(address))
            .unwrap_or(0)
    }

    pub fn word(&self, address: u32) -> u16 {
        self.bus.ram.word(address).unwrap_or_else(|| {
            u16::from_be_bytes([self.byte(address), self.byte(address.wrapping_add(1))])
        })
    }

    pub fn long(&self, address: u32) -> u32 {
        self.bus.ram.long(address).unwrap_or_else(|| {
            u32::from(self.word(address)) << 16 | u32::from(self.word(address.wrapping_add(2)))
        })
    }

    pub fn set_byte(&mut self, address: u32, value: u8) {
        let _ = self.bus.ram.set_byte(address, value);
    }

    pub fn set_word(&mut self, address: u32, value: u16) {
        let _ = self.bus.ram.set_word(address, value);
    }

    pub fn set_long(&mut self, address: u32, value: u32) {
        let _ = self.bus.ram.set_long(address, value);
    }

    pub fn bytes(&self, address: u32, len: usize) -> Vec<u8> {
        (0..len as u32)
            .map(|i| self.byte(address.wrapping_add(i)))
            .collect()
    }

    pub fn set_bytes(&mut self, address: u32, bytes: &[u8]) {
        for (i, &b) in bytes.iter().enumerate() {
            self.set_byte(address.wrapping_add(i as u32), b);
        }
    }

    /// A Pascal string at an address.
    pub fn pstring(&self, address: u32) -> Vec<u8> {
        let len = usize::from(self.byte(address));
        self.bytes(address.wrapping_add(1), len)
    }

    pub fn push_long(&mut self, value: u32) {
        let sp = self.cpu.registers.sp().wrapping_sub(4);
        self.cpu.registers.set_sp(sp);
        self.set_long(sp, value);
    }

    pub fn pop_long(&mut self) -> u32 {
        let sp = self.cpu.registers.sp();
        self.cpu.registers.set_sp(sp.wrapping_add(4));
        self.long(sp)
    }
}
