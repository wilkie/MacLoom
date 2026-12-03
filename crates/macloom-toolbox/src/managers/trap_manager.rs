//! The Trap Manager, and the calls that end a program.

use crate::dispatch::{Answer, Args};
use crate::mac::{Mac, Stop};
use crate::traps::{OS_TABLE, TOOLBOX_ENTRIES, TOOLBOX_TABLE};

/// The table entry `GetTrapAddress` and `SetTrapAddress` read, by number and
/// the trap word's flag bits, as measured (`kb/topics/trap-tables.md`) and
/// as the Plus ROM decides ($401FBA): bit 9 clear, whatever bit 10, the
/// number's low nine bits name the OS table up to $4F and at $54 and $57,
/// the Toolbox table otherwise [read out; observed: the Apple Installer
/// patches `GetTrapAddress` as $A046 with bit 10 set]; bit 9 set, bit 10
/// picks the Toolbox table, else the OS table.
fn entry(number: u32, flags: u8) -> u32 {
    let toolbox = match flags & 3 {
        0 | 2 => {
            let n = number & 0x1FF;
            !(n <= 0x4F || n == 0x54 || n == 0x57)
        }
        1 => false,
        _ => true,
    };
    if toolbox {
        TOOLBOX_TABLE + 4 * (number % u32::from(TOOLBOX_ENTRIES))
    } else {
        OS_TABLE + 4 * (number & 0xFF)
    }
}

/// `GetTrapAddress` (`$A146`), `GetOSTrapAddress` (`$A346`),
/// `GetToolTrapAddress` (`$A746`): D0 the number, A0 answered.
pub fn get_trap_address(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let at = entry(mac.cpu.registers.d[0] & 0xFFFF, flags);
    mac.cpu.registers.a[0] = mac.long(at);
    mac.cpu.registers.d[0] = 0;
    Ok(())
}

/// `SetTrapAddress` and its kin (`$A047`, `$A247`, `$A647`): A0 the
/// address, D0 the number.
pub fn set_trap_address(mac: &mut Mac, flags: u8) -> Result<(), Stop> {
    let at = entry(mac.cpu.registers.d[0] & 0xFFFF, flags);
    let address = mac.cpu.registers.a[0];
    mac.set_long(at, address);
    mac.cpu.registers.d[0] = 0;
    Ok(())
}

/// `_ShutDown(selector)` (`$A895`): every selector ends the run, as the
/// probes end theirs (`ShutDwnPower`, 1).
pub fn shut_down(_mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    Err(Stop::ShutDown)
}

/// `ExitToShell` (`$A9F4`): the run ends. On the Mac the shell is launched
/// in the program's place -- in the oracle's runs the program itself again,
/// its startup application -- and the cursor is hidden from then on
/// [inferred: the screens of Cluster Works and Tic-Tac-Mac, which quit at
/// once, the arrow gone where a launch leaves it showing].
pub fn exit_to_shell(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    mac.input.cursor_level = mac.input.cursor_level.min(0) - 1;
    Err(Stop::ExitToShell)
}

/// `_Unimplemented` (`$A89F`), where every trap the Mac lacks leads: the
/// System's `SysError(dsCoreErr)`, 12.
pub fn unimplemented(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    Err(mac.system_error(12))
}

/// `SysError` (`$A9C9`): D0 the error, its alert shown
/// (`managers::syserror`); the run ends there, as the Mac waits.
pub fn sys_error(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    let id = mac.cpu.registers.d[0] as i16;
    Err(mac.system_error(id))
}

/// `SysEnvirons` (`$A090`): A0 the record, D0 the version asked for; the
/// record filled for a Mac Plus under System 6.0.8 [measured: `environs`]:
/// the version given back, machine 2 (Plus), System $0607 -- 6.0.8 says
/// 6.0.7 -- a 68000, no FPU, no Color QuickDraw, keyboard 3 (the Plus's),
/// no `AppleTalk` driver, and the System's folder as working directory $8023.
#[allow(clippy::unnecessary_wraps)]
pub fn sys_environs(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let rec = mac.cpu.registers.a[0];
    let version = mac.cpu.registers.d[0] as u16;
    if version == 0 {
        mac.cpu.registers.d[0] = (-5501i32) as u32; // envBadVers
        return Ok(());
    }
    mac.set_bytes(
        rec,
        &[
            0,
            version.min(2) as u8,
            0,
            2,
            6,
            7,
            0,
            1,
            0,
            0,
            0,
            3,
            0,
            0,
            0x80,
            0x23,
        ],
    );
    mac.set_word(rec, version.min(2));
    mac.cpu.registers.d[0] = 0;
    Ok(())
}

/// `SetStdProcs(VAR procs)` (`$A8EA`): a `QDProcs` record filled with the
/// standard bottleneck routines -- `StdText`, `StdLine`, `StdRect`,
/// `StdRRect`, `StdOval`, `StdArc`, `StdPoly`, `StdRgn`, `StdBits`,
/// `StdComment`, `StdTxMeas`, `StdGetPic`, `StdPutPic` -- each as the trap
/// table has it [documented: Inside Macintosh I-198].
pub fn set_std_procs(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    const STD: [u32; 13] = [
        0x082, 0x090, 0x0A0, 0x0AF, 0x0B6, 0x0BD, 0x0C5, 0x0D1, 0x0EB, 0x0F1, 0x0ED, 0x0EE, 0x0F0,
    ];
    let at = args.long(mac);
    for (i, n) in STD.iter().enumerate() {
        let address = mac.long(TOOLBOX_TABLE + 4 * (n % u32::from(TOOLBOX_ENTRIES)));
        mac.set_long(at + 4 * i as u32, address);
    }
    Ok(Answer::Nothing)
}

/// `GetAppParms(VAR apName, VAR apRefNum, VAR apParam)` (`$A9F5`): the
/// application's name (`CurApName`), its resource file (`CurApRefNum`), and
/// the files it was opened with (`AppParmHandle`) [documented: Inside
/// Macintosh II-58].
pub fn get_app_parms(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let name_at = args.long(mac);
    let refnum_at = args.long(mac);
    let param_at = args.long(mac);
    let name = mac.bytes(macloom_machine::lowmem::CUR_AP_NAME, 32);
    mac.set_bytes(name_at, &name[..=usize::from(name[0].min(31))]);
    mac.set_word(refnum_at, mac.word(0x900));
    mac.set_long(param_at, mac.long(crate::launch::APP_PARM_HANDLE));
    Ok(Answer::Nothing)
}
