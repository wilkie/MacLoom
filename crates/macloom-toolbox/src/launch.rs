//! An application launched as System 6.0.8 launches one on a Mac Plus of 4
//! MiB: low memory set as the `lowmem` probe found it, the trap tables
//! filled with MacLoom's stubs, the A5 world laid out from `CODE` 0, and the
//! first jump table entry run.
//!
//! The values given low memory here are those the probe recorded where
//! MacLoom lays memory out the same way (`MemTop`, `ROMBase`, `ROM85`,
//! `ScrnBase`, `BufPtr`, `SysZone`, `WindowList`'s `$FFFFFFFF`), and
//! MacLoom's own where it does not yet (the application heap is not the real
//! one's, so neither are `ApplZone`'s contents; A5 is below `BufPtr` by the
//! application's own above-A5 size).

use std::collections::BTreeMap;

use macloom_m68k::Cpu;
use macloom_machine::lowmem;
use macloom_rsrc::code::JumpTable;
use macloom_rsrc::{Fork, OsType};

use crate::bus::{MacBus, ROM_BASE};
use crate::mac::{Mac, rom, stub_address};
use crate::managers::file::Volume;
use crate::managers::memory::Heap;
use crate::survey::{OS_UNIMPLEMENTED, TOOLBOX_UNIMPLEMENTED};
use crate::traps::{OS_ENTRIES, OS_TABLE, TOOLBOX_ENTRIES, TOOLBOX_TABLE, Trap, UNIMPLEMENTED};

/// 4 MiB, as the oracle's Plus has.
pub const RAM: usize = 4 << 20;
/// The top of the application's memory, below the screen (`BufPtr`,
/// measured).
const BUF_PTR: u32 = 0x003F_A700;
/// Where the application heap begins (`ApplZone`, measured) -- booted
/// from a floppy, and from the hard disk, whose boot leaves more in the
/// System heap [measured: `sysmap`, `sysmaphd` `zones`].
const APPL_ZONE: u32 = 0x0002_3A4C;
const APPL_ZONE_HD: u32 = 0x0002_5196;
/// How far the zone reaches (`HeapEnd`, its `bkLim`, less `ApplZone`) as
/// a program begins, before `MaxApplZone`: from the floppy, $28640; from
/// the hard disk, $29D8A, its zone higher [measured: `lowmem`, `sysmap`
/// and `sysmaphd` `heap`].
const FIRST_ZONE_SIZE: u32 = 0x4BF4;
/// `AppParmHandle`: the files the application was opened with.
pub(crate) const APP_PARM_HANDLE: u32 = 0xAEC;
/// The application's stack: 8 KiB below its globals, as `ApplLimit` is
/// below `CurStackBase` on the Plus (measured).
const STACK: u32 = 0x2000;

/// What the launch laid out, which the Segment Loader reads again.
#[derive(Clone, Debug)]
pub struct Launch {
    pub a5: u32,
    pub jump_table: JumpTable,
    /// Where the program is on its volume, launched from one: what
    /// `ExitToShell` launches again (`Mac::relaunch`).
    pub path: Vec<u8>,
    /// A `_Launch` of the program itself: its configuration word, what
    /// the relaunch makes `CurPageOption` (`Mac::relaunch`).
    pub page_option: Option<i16>,
}

/// Why an application could not be launched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LaunchError {
    NoCode0,
    BadCode0(macloom_rsrc::Error),
    /// The disk image is not an HFS volume.
    BadVolume(macloom_hfs::Error),
    /// No such file on the volume, or not one with a resource fork to run.
    NoApplication,
}

/// Launches an application from an HFS volume -- a disk image's -- as a
/// booted Plus launches one from its disk: the application's resource fork
/// and the System file's (in the blessed folder) read from it, and the
/// volume mounted for the File Manager (`managers::disk`), the two forks
/// open in the FCBs a booted Mac gives them.
/// The word `FlushEvents` ands its mask with (`managers::event`).
pub(crate) const FLUSH_MASK: u32 = 0x25E;

pub fn launch_from_disk(image: Vec<u8>, app_path: &[u8]) -> Result<Mac, LaunchError> {
    let volume = macloom_hfs::Volume::open(image).map_err(LaunchError::BadVolume)?;
    let mut mac = launch_from_volume(volume, app_path, BUF_PTR)?;
    draw_welcome(&mut mac);
    // Booted from the SCSI disk, a disk-inserted event for it, drive 8,
    // waits in the queue, posted 84 ticks before the program starts, the
    // mouse where the ROM leaves it [measured: `launcheventshd`; from a
    // floppy none, `launchevents`]. Art Importer's splash screen goes at
    // the first event.
    if mac
        .disk
        .as_ref()
        .is_some_and(crate::managers::disk::Disk::is_hard_disk)
    {
        let mut e = mac.event_now(7, 8, 0x00F0);
        e.when = e.when.wrapping_sub(84);
        mac.events.push_back(e);
    }
    Ok(mac)
}

/// The program at `app_path` launched from the volume as it stands.
fn launch_from_volume(
    volume: macloom_hfs::Volume,
    app_path: &[u8],
    top: u32,
) -> Result<Mac, LaunchError> {
    use macloom_hfs::{Fork as HfsFork, Kind};
    let entry = volume
        .path(app_path)
        .ok_or(LaunchError::NoApplication)?
        .clone();
    let Kind::File(file) = &entry.kind else {
        return Err(LaunchError::NoApplication);
    };
    let app_bytes = volume
        .fork(file, HfsFork::Resource)
        .map_err(LaunchError::BadVolume)?;
    let app = Fork::parse(&app_bytes).map_err(LaunchError::BadCode0)?;
    let blessed = volume.info.finder_info[0];
    let system_entry = volume.lookup(blessed, b"System").cloned();
    let system_bytes = system_entry.as_ref().and_then(|e| match &e.kind {
        Kind::File(f) => volume.fork(f, HfsFork::Resource).ok(),
        Kind::Folder(_) => None,
    });
    let system = system_bytes.as_ref().and_then(|b| Fork::parse(b).ok());
    let name = String::from_utf8_lossy(&entry.name).into_owned();
    let appl_zone = if crate::managers::disk::drive_of(&volume).0 == 1 {
        APPL_ZONE
    } else {
        APPL_ZONE_HD
    };
    let mut mac = launch_at(app, &name, system, top, appl_zone)?;
    mac.disk = Some(crate::managers::disk::Disk::mount(
        volume,
        entry.id(),
        system_entry.map(|e| e.id()),
    ));
    // `CurApRefNum`: the application's resource file, as the File Manager
    // numbers it.
    mac.set_word(0x900, crate::managers::disk::APP_REFNUM);
    mac.lay_out_file_system();
    mac.start_resources();
    // The maps in memory, the System's then the application's above it.
    if let Some(b) = &system_bytes {
        mac.install_map(crate::managers::disk::SYSTEM_REFNUM, b);
        mac.init_all_packs();
    }
    mac.install_map(crate::managers::disk::APP_REFNUM, &app_bytes);
    mac.launch.path = app_path.to_vec();
    Ok(mac)
}

impl Mac {
    /// `ExitToShell`'s launch of the shell, `FinderName` -- on the oracle's
    /// disk the program itself, "Probe" [measured: `lowmem`, $2E0] -- so
    /// the program starts over from its volume as it now stands: a new
    /// heap and A5 world, the screen as it was left (`Launch` draws
    /// nothing), the clock, the mouse and the timeline going on [observed:
    /// Cluster Works and Tic-Tac-Mac, which quit at once, again and
    /// again]. False where it was not launched from a volume.
    pub(crate) fn relaunch(&mut self) -> bool {
        let Some(disk) = &self.disk else {
            return false;
        };
        // Launched by itself with the alternate screen (a negative
        // configuration word), its A5 world goes below that screen,
        // `BufPtr` as it was [measured: `altscreen`]; with the alternate
        // sound buffer alone (positive), below that [inferred: Inside
        // Macintosh II-11's layout].
        let page_option = self.launch.page_option;
        let top = match page_option {
            Some(p) if p < 0 => ALT_SCREEN,
            Some(p) if p > 0 => ALT_SOUND,
            _ => BUF_PTR,
        };
        let Ok(mut new) = launch_from_volume(disk.volume.clone(), &self.launch.path, top) else {
            return false;
        };
        new.set_word(CUR_PAGE_OPTION, page_option.unwrap_or(0) as u16);
        let screen = self.bytes(BUF_PTR, RAM - BUF_PTR as usize);
        new.set_bytes(BUF_PTR, &screen);
        for at in [
            lowmem::TICKS,
            crate::devices::TIME,
            0x828,
            0x82C,
            0x830,
            lowmem::TE_DO_TEXT,
            lowmem::TE_RECAL,
        ] {
            new.set_long(at, self.long(at));
        }
        // The cursor's state, `CrsrVis` to `CrsrObscure` ($8CC to $8D2):
        // its hide level as the program left it [measured:
        // `crsrrelaunch`, `crsrrelaunch0`].
        new.set_bytes(0x8CC, &self.bytes(0x8CC, 8));
        new.cpu.cycles = self.cpu.cycles + RELAUNCH_CYCLES;
        new.cpu.instructions = self.cpu.instructions;
        new.bus.via = self.bus.via;
        std::mem::swap(&mut new.input, &mut self.input);
        let mut calls = std::mem::take(&mut self.calls);
        calls.append(&mut new.calls);
        new.calls = calls;
        for (word, n) in std::mem::take(&mut self.stubbed) {
            *new.stubbed.entry(word).or_default() += n;
        }
        *self = new;
        true
    }
}

/// The time a program's quitting and launching again take, from
/// `ExitToShell` to its first instruction: the Plus relaunches Suitcase
/// Launcher (which opens a desk accessory and returns) every 6.83 ticks,
/// 7 five times in six and then 6, over 450 launches [measured: the
/// oracle's `LAUNCH_LOG`, the writes to `CurrentA5`] -- its own few
/// instructions aside. The Mac's first relaunch took 133 ticks, the disk
/// not yet in its cache: not modelled.
const RELAUNCH_CYCLES: u64 = 889_000;

/// "Welcome to Macintosh.": the startup alert the System draws as it boots
/// (its `DSAT` 0's alert 40), still on the screen as the program begins
/// and there until the program's `InitWindows` paints the desktop over it
/// [observed: the screens of Cluster Works and Tic-Tac-Mac, which quit
/// before `InitWindows`]. Drawn as the error alerts are; everything the
/// drawing changed but the screen put back as it was, so the program
/// starts as it would have.
fn draw_welcome(mac: &mut Mac) {
    let below_screen = mac.bytes(0, BUF_PTR as usize);
    let heap = mac.heap.clone();
    let resources = mac.resources.clone();
    let rom = (mac.rom_resources.clone(), mac.bus.rom.clone());
    let fonts = mac.fonts.clone();
    let cpu = mac.cpu.clone();
    let (calls, stubbed) = (mac.calls.len(), mac.stubbed.clone());
    let (next_tick, deadline) = (mac.input.next_tick, mac.input.deadline);
    let _ = mac.draw_ds_alert(
        crate::managers::syserror::STARTUP,
        crate::managers::syserror::WELCOME,
    );
    mac.set_bytes(0, &below_screen);
    mac.heap = heap;
    mac.resources = resources;
    (mac.rom_resources, mac.bus.rom) = rom;
    mac.fonts = fonts;
    mac.cpu = cpu;
    mac.calls.truncate(calls);
    mac.stubbed = stubbed;
    mac.input.next_tick = next_tick;
    mac.input.deadline = deadline;
    mac.pending = None;
}

/// Launches an application: its resource fork, and its name, with no
/// System file.
pub fn launch(app: Fork, name: &str) -> Result<Mac, LaunchError> {
    launch_with(app, name, None)
}

/// `CurPageOption`, and the alternate screen and sound buffers' bases on a
/// 4 MB Plus [documented: Inside Macintosh II-11, III-20].
const CUR_PAGE_OPTION: u32 = 0x936;
const ALT_SCREEN: u32 = BUF_PTR - 0x8000;
const ALT_SOUND: u32 = 0x003F_A100;

/// Launches an application with the System file's resource fork beside it.
pub fn launch_with(app: Fork, name: &str, system: Option<Fork>) -> Result<Mac, LaunchError> {
    launch_at(app, name, system, BUF_PTR, APPL_ZONE)
}

/// Launches an application, its A5 world below `top`.
// The machine laid out in one pass, field by field and global by global:
// read top to bottom.
#[allow(clippy::too_many_lines)]
fn launch_at(
    app: Fork,
    name: &str,
    system: Option<Fork>,
    top: u32,
    appl_zone: u32,
) -> Result<Mac, LaunchError> {
    let code0 = app
        .get(OsType::new(b"CODE"), 0)
        .ok_or(LaunchError::NoCode0)?
        .data
        .clone();
    let jump_table = JumpTable::parse(&code0).map_err(LaunchError::BadCode0)?;

    let a5 = (top - jump_table.above_a5) & !3;
    let stack_base = a5 - jump_table.below_a5;
    let mut mac = Mac {
        cpu: Cpu::default(),
        bus: MacBus::new(RAM, rom()),
        app,
        system,
        fonts: BTreeMap::new(),
        app_name: name.to_string(),
        volume: Volume::default(),
        heap: Heap::new(),
        resources: BTreeMap::new(),
        rom_resources: BTreeMap::new(),
        calls: Vec::new(),
        stubbed: BTreeMap::new(),
        launch: Launch {
            a5,
            jump_table,
            path: Vec::new(),
            page_option: None,
        },
        open_region: None,
        open_lines: Vec::new(),
        open_poly: None,
        res_maps: crate::managers::resmap::Maps::default(),
        pending: None,
        in_vbl: false,
        synth_channel: None,
        sys_beep_state: 1,
        serial_open: 0,
        serial_config: [crate::managers::device::SERIAL_DEFAULT; 2],
        serial_sent: [0; 2],
        appletalk: None,
        io_pending: Vec::new(),
        script_vars: BTreeMap::new(),
        xpram: crate::devices::XPRAM,
        time_tasks: Vec::new(),
        time_wake: BTreeMap::new(),
        scsi: crate::managers::scsi::Scsi::default(),
        notifications: Vec::new(),
        events: crate::managers::event::Queue::new(),
        updating: crate::managers::event::Saved::new(),
        param_text: Default::default(),
        alert_extras: BTreeMap::new(),
        input: crate::devices::Input::default(),
        disk: None,
        res_files: Vec::new(),
        device_block: 0,
        dialogs: std::collections::BTreeSet::new(),
    };

    // Memory nothing has written since the power came on: the ROM's
    // start fills all of it with $FF before it sizes it, and the boot
    // leaves the application's heap alone -- not its stack, which the boot
    // used before it [read out: the Plus ROM, $400352; measured: the Mac's
    // RAM, every program's heap above what it has used $FF, the space
    // below its stack mostly not; SimpleText's stray `FixMul` and Tara's
    // unanswered `$AA32` the Mac's so].
    let limit = stack_base - STACK;
    mac.set_bytes(appl_zone, &vec![0xFF; (limit - appl_zone) as usize]);
    // Low memory.
    machine_globals(&mut mac);
    // MacLoom's stretch of the System heap, a zone before anything is put
    // in it, its flags nought as the Mac's zones' are.
    mac.set_word(0x326, 0);
    mac.init_system_heap();
    // The 68000's first two vectors, the reset's, as the Plus leaves
    // them: a NIL handle's master pointer, read at 0, is `$00F80000`,
    // where all reads nought [measured: `lowmem`, `iospace`].
    mac.set_long(0, 0x00F8_0000);
    mac.set_long(4, 0xFFFF_FFFF);
    mac.set_long(lowmem::MEM_TOP, RAM as u32);
    // `HWCfgFlags`: SCSI and the clock chip [measured: `lowmem`, $C000].
    mac.set_word(lowmem::HW_CFG_FLAGS, 0xC000);
    // `DAStrings` ($AA0), -1 until `InitDialogs` clears them [measured:
    // `lowmem` `main`, read before the Toolbox is set up].
    for i in 0..4 {
        mac.set_long(0xAA0 + 4 * i, 0xFFFF_FFFF);
    }
    // TextEdit's hooks, -1 until `TEInit` [measured: `lowmem`].
    mac.set_long(lowmem::TE_DO_TEXT, 0xFFFF_FFFF);
    mac.set_long(lowmem::TE_RECAL, 0xFFFF_FFFF);
    // `SoundBase`: the main sound buffer, $300 below the top [measured:
    // `altscreen`].
    mac.set_long(0x266, RAM as u32 - 0x300);
    mac.set_long(lowmem::ROM_BASE, ROM_BASE);
    mac.set_word(lowmem::ROM85, 0x7FFF);
    mac.set_long(lowmem::ONE_ONE, 0x0001_0001);
    mac.set_long(lowmem::MINUS_ONE, 0xFFFF_FFFF);
    // The mouse where the Plus's ROM leaves it: (15, 15), in `MTemp`,
    // `RawMouse` and `Mouse` [measured: `lowmem`].
    for at in [0x828, 0x82C, 0x830] {
        mac.set_long(at, 0x000F_000F);
    }
    // The button up (`MBState`), and the events the hardware's handlers
    // post: all but `keyUp` (`SysEvtMask`) [measured: `input` `after`].
    mac.set_byte(0x172, 0x80);
    mac.set_word(0x144, 0xFFEF);
    // The word at $25E, the kinds `FlushEvents` may take: all but
    // `diskEvt` [measured: `lowmem`; read: the Plus ROM's `FlushEvents`,
    // $40281C, ands its mask with it].
    mac.set_word(FLUSH_MASK, 0xFF7F);
    // `SEvtEnb`: `GetNextEvent` calls `SystemEvent` [inferred: Inside
    // Macintosh I-443, set but by programs that want desk accessories'
    // events themselves].
    mac.set_byte(0x15C, 0xFF);
    mac.input.next_tick = crate::devices::TICK;
    crate::managers::scrap::init(&mut mac);
    // `DoubleTime` and `CaretTime`: 32 ticks each [measured: `lowmem`].
    mac.set_long(0x2F0, 32);
    mac.set_long(0x2F4, 32);
    mac.set_long(lowmem::SCRN_BASE, BUF_PTR);
    paint_boot_screen(&mut mac);
    // The arrow, hidden once, as the boot leaves the cursor for the startup
    // application -- `InitWindows` shows it, and the System error alert's
    // `ShowCursor` [measured: `crsrlaunch`, `crsrlaunchhd`; observed: the
    // Fallout character editor's screen, before its `InitCursor`].
    mac.input.cursor = crate::managers::quickdraw::ARROW
        .iter()
        .flat_map(|w| w.to_be_bytes())
        .collect();
    mac.set_cursor_level(-1);
    mac.set_long(lowmem::BUF_PTR, BUF_PTR);
    mac.set_long(lowmem::SYS_ZONE, 0x1400);
    mac.set_long(lowmem::APPL_ZONE, appl_zone);
    mac.set_long(lowmem::THE_ZONE, appl_zone);
    // Parameter RAM as the System copies it into low memory ($1F8 to $20B):
    // `SPValid` $A8, AppleTalk's node hints and `SPConfig` nought, both
    // ports' settings $CC0A, the alarm nought, `SPFont` 2, `SPKbd` $63,
    // `SPPrint` 0, `SPVolCtl` 3, `SPClikCaret` $88, `SPMisc1` 0, `SPMisc2`
    // $4C [measured: the `lowmem` probe; documented: Inside Macintosh
    // II-370]. And `SysResName` ($AD8), the System file's name, padded with
    // spaces to its 16 bytes [measured: the same].
    mac.set_bytes(
        0x1F8,
        &[
            0xA8, 0, 0, 0, 0xCC, 0x0A, 0xCC, 0x0A, 0, 0, 0, 0, 0, 2, 0x63, 0, 3, 0x88, 0, 0x4C,
        ],
    );
    mac.set_bytes(0xAD8, b"\x06System         ");
    // `PortAUse` and `PortBUse` ($290, $291): both serial ports free, as
    // $FF says [measured: the `lowmem` probe]; NetTrek finds AppleTalk's
    // port in use (`portInUse`) where they are nought.
    mac.set_byte(0x290, 0xFF);
    mac.set_byte(0x291, 0xFF);
    // `ABusVars`: no AppleTalk driver's variables yet [measured: `lowmem`,
    // $FFFFFFFF] (`managers::appletalk`).
    mac.set_long(0x2D8, 0xFFFF_FFFF);
    // The Memory Manager's own: `MinStack` $400, `DefltStack` $2000, the
    // zones' flags nought [measured: the Mac's RAM]. Then the
    // application's zone, as `InitApplZone` makes it, grown to where the
    // Segment Loader leaves it as a program begins (`FIRST_ZONE_SIZE`).
    mac.set_long(0x31E, 0x400);
    mac.set_long(0x322, 0x2000);
    mac.set_word(0x326, 0);
    // `SegHiEnable` [measured: the Mac's RAM, $FF].
    mac.set_byte(crate::managers::segment::SEG_HI_ENABLE, 0xFF);
    mac.init_appl_zone(appl_zone, stack_base - STACK);
    mac.grow_appl_zone_to(appl_zone + FIRST_ZONE_SIZE);
    mac.set_long(lowmem::CURRENT_A5, a5);
    mac.set_long(lowmem::CUR_STACK_BASE, stack_base);
    mac.set_long(lowmem::WINDOW_LIST, 0xFFFF_FFFF);
    let mut pname = vec![name.len().min(31) as u8];
    pname.extend_from_slice(&name.as_bytes()[..name.len().min(31)]);
    mac.set_bytes(lowmem::CUR_AP_NAME, &pname);
    // `AppParmHandle`: the Finder's message (0, open) and its files (none)
    // [documented: Inside Macintosh II-57].
    // In the System heap, where the Finder leaves it [measured: the Mac's
    // RAM, $184E8].
    if let Some(h) = mac.system_new_handle(4) {
        mac.set_long(APP_PARM_HANDLE, h);
    }

    // The trap tables: each trap the Plus has, MacLoom's stub for it; each it
    // has not, _Unimplemented's (`survey`), so a program asking whether a
    // trap is there finds what it would on the Plus.
    let unimplemented = stub_address(Trap::Toolbox {
        number: UNIMPLEMENTED,
        auto_pop: false,
    });
    for n in 0..OS_ENTRIES {
        let trap = Trap::Os {
            number: n as u8,
            flags: 0,
            keeps_a0: true,
        };
        let stub = if OS_UNIMPLEMENTED.contains(&n) {
            unimplemented
        } else {
            stub_address(trap)
        };
        mac.set_long(OS_TABLE + 4 * u32::from(n), stub);
    }
    for n in 0..TOOLBOX_ENTRIES {
        let trap = Trap::Toolbox {
            number: n,
            auto_pop: false,
        };
        let stub = if TOOLBOX_UNIMPLEMENTED.contains(&n) {
            unimplemented
        } else {
            stub_address(trap)
        };
        mac.set_long(TOOLBOX_TABLE + 4 * u32::from(n), stub);
    }

    // The A5 world: the jump table above A5, as CODE 0 has it.
    let table = mac.launch.jump_table.clone();
    let length = table.entries.len() * 8;
    // Past the resource's end, nought (`JumpTable::parse`).
    let mut bytes = code0.get(16..).unwrap_or_default().to_vec();
    bytes.resize(length, 0);
    mac.set_bytes(a5 + table.offset, &bytes);
    // `Lo3Bytes`: the mask of a 24-bit address, which programs strip
    // pointers with [measured: `lowmem`, $00FFFFFF].
    mac.set_long(0x31A, 0x00FF_FFFF);
    // `FSFCBLen`: a file control block's length, positive under HFS
    // [measured: `lowmem`, 94]. Programs divide by it to check a file's
    // reference number.
    mac.set_word(0x3F6, 94);
    // `ResLoad`: resources read as they are asked for [measured: `lowmem`].
    mac.set_byte(0xA5E, 0xFF);
    // `CurJTOffset`: where it begins above A5.
    mac.set_word(0x934, table.offset as u16);

    // The Segment Loader calls the first entry, its second word, by JSR
    // (the Plus ROM's at $40F6D6 [read out]): a program whose main returns
    // by RTS goes back into the ROM, which sets the volume to `BootDrive`
    // and launches `FinderName` as `ExitToShell` does -- here its stub,
    // called directly, as the ROM does not go by the trap table.
    // (BirthAlert, ZipIt Drop Box and Suitcase Launcher return so, after
    // `Gestalt` and two beeps.) D0 to D7 nought and A0 to A2 $F80000, as
    // the ROM leaves them [read out].
    let exit = stub_address(Trap::decode(0xA9F4).expect("ExitToShell"));
    mac.set_long(stack_base - 4, exit);
    let cpu = &mut mac.cpu;
    cpu.registers.d = [0; 8];
    for a in 0..3 {
        cpu.registers.a[a] = 0x00F8_0000;
    }
    // Supervisor mode, as the Plus runs applications.
    cpu.line_a_exits = true;
    cpu.line_f_exits = true;
    cpu.registers.sr = 0x2000;
    cpu.registers.a[5] = a5;
    cpu.registers.ssp = stack_base - 4;
    cpu.registers.usp = stack_base - 4;
    cpu.registers.pc = a5 + table.offset + 2;
    Ok(mac)
}

/// What the machine is as a program finds it, beyond the Toolbox's own
/// globals.
fn machine_globals(mac: &mut Mac) {
    // Below the vectors' end no code runs: a jump there is noted.
    mac.cpu.wild_below = 0x400;
    // The exceptions, 2 (bus error) to 9 (trace), to the System Error
    // Handler's alert (`mac::EXCEPTION_ADDRESS`).
    for vector in 2..=9u32 {
        mac.set_long(4 * vector, crate::mac::EXCEPTION_ADDRESS);
    }
    // The rest as the booted Plus has them, read as data, never taken:
    // MacLoom answers the A-line and F-line words and the interrupts
    // itself. Mostly the ROM's handlers, each a `SysError`; level 1's, $64,
    // the System's own in RAM. Jam Session, its event loop with no window
    // open, reads `FrontWindow`'s nil plus 108 -- the level 3 vector's high
    // word, $0040 -- as a window's kind, and above nought puts the arrow
    // back [measured: `lowmem`, $28 to $7C and $C0 to $FC; observed: Jam
    // Session's cursor]. The TRAP instructions' vectors, 32 to 47, MacLoom
    // leaves nought, a program that takes one caught at the jump.
    for (vector, address) in [
        (10, 0x0040_1F52),
        (11, 0x0040_113A),
        (25, 0x0000_8D96),
        (26, 0x0040_1A84),
        (27, 0x0040_1AB4),
    ] {
        mac.set_long(4 * vector, address);
    }
    for vector in (12..=24).chain(48..=63) {
        mac.set_long(4 * vector, 0x0040_113C);
    }
    for vector in 28..=31 {
        mac.set_long(4 * vector, 0x0040_1140);
    }
    // `LAPMgrPtr`: no AppleTalk LAP Manager, -1 -- the System's own is
    // installed as it boots, which MacLoom's launch does not do; a desk
    // accessory that finds -1 does without (the Chooser calls through it
    // otherwise, `teachtext-da-chooser`) [inferred: the Chooser's code].
    mac.set_long(0xB18, 0xFFFF_FFFF);
    // `WWExist` and `QDExist` ($8F2, $8F3): $FF, as a launch leaves them --
    // and as the Toolbox's initialisations leave them too [measured:
    // `lowmem`, after the probe's own]. THINK C's start-up calls
    // `InitGraf` and `InitWindows` only where they are not 0 (BattleMac).
    mac.set_word(0x8F2, 0xFFFF);
    // `Time`: a clock that is never nought -- a real Mac's reads the date,
    // and programs seed `Random` from it (a seed of 0 gives 0 for ever;
    // 500 - Cards shuffled so for ever). Midnight on 1 January 1990, the
    // same every run; a corpus entry sets the Mac's own (`run --time`).
    mac.set_long(crate::devices::TIME, 2_713_996_800);
    // `Ticks`: forty seconds of them, as a Plus has counted by the time it
    // launches a program from its floppy (the oracle's runs: 40 to 60) --
    // not nought, which a program seeding `Random` from `TickCount` takes
    // for ever (500 - Cards). The host's timeline counts from here.
    mac.set_long(lowmem::TICKS, LAUNCH_TICKS);
    mac.input.launch_ticks = LAUNCH_TICKS;
    // `SdVolume`: the volume register A says.
    mac.set_byte(0x260, crate::bus::VIA_A & 7);
    // `MonkeyLives` ($100): negative, no Monkey running; `ScrVRes` and
    // `ScrHRes` ($102, $104): 72 dots to the inch; `ScreenRow` ($106): the
    // screen's 64 bytes to a row [measured: `lowmem`]. NetTrek's own
    // drawing finds each row of the screen by `ScreenRow`.
    mac.set_word(0x100, 0xFFFF);
    mac.set_word(0x102, 72);
    mac.set_word(0x104, 72);
    mac.set_word(0x106, 64);
    // The Font Manager's style table ($9B6): for bold, italic, underline,
    // outline, shadow, condense and extend, an FMOutput field (from
    // `boldPixels`), what is added to it and what to `extra`; then
    // underlining's offset, shadow and thickness [measured: `swapfont`
    // `table`]. `FMSwapFont` reads it.
    mac.set_bytes(
        0x9B6,
        &[
            0, 1, 1, 1, 8, 0, 0, 0, 0, 5, 1, 1, 5, 2, 2, 0, 0, 0xFF, 0, 0, 1, 1, 1, 1,
        ],
    );
    // `JSwapFont` ($8E0): `FMSwapFont`'s address, as the trap table has it
    // [measured: `swapfont`, every case]; HyperCard calls through it.
    mac.set_long(0x8E0, stub_address(Trap::decode(0xA901).expect("a trap")));
}

/// `Ticks` at a launch.
pub const LAUNCH_TICKS: u32 = 2400;

/// The screen as the boot leaves it for the program: the desktop pattern
/// (the System's `PAT` 16) inside the screen's rectangle rounded 16 by 16,
/// black outside it, and no menu bar -- what a program that never calls
/// `InitWindows` is seen over [measured: the screens of the Fallout
/// character editor and Slippy, whose alerts are drawn over it].
fn paint_boot_screen(mac: &mut Mac) {
    use crate::quickdraw::rect::{Point, Rect};
    let pattern = mac
        .system
        .as_ref()
        .and_then(|s| s.get(OsType::new(b"PAT "), 16))
        .map_or(vec![0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55], |r| {
            r.data.clone()
        });
    let rounded = crate::quickdraw::shapes::round_rect(Rect::new(0, 0, 512, 342), 16, 16);
    let mut screen = vec![0u8; 342 * 64];
    for y in 0..342i16 {
        for x in 0..512i16 {
            let on = if rounded.contains(Point { v: y, h: x }) {
                pattern.get(y as usize % 8).copied().unwrap_or(0) & (0x80 >> (x % 8)) != 0
            } else {
                true
            };
            if on {
                screen[y as usize * 64 + x as usize / 8] |= 0x80 >> (x % 8);
            }
        }
    }
    mac.set_bytes(BUF_PTR, &screen);
}
