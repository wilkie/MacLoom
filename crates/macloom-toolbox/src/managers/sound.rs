//! The Sound Manager, as System 6 gives a Plus it: channels and their
//! commands [documented: Inside Macintosh V-473]. Silent: MacLoom makes no
//! sound yet, so every sound is over as soon as it begins -- a channel's
//! callback command calls its routine at once, as though the sounds before
//! it had played.
//!
//! A channel is a `SndChannel` in the program's memory: `nextChan`,
//! `firstMod`, `callBack`, `userInfo`, `wait`, `cmdInProgress` (8),
//! `flags`, `qLength`, `qHead`, `qTail`, then its queue of 8-byte
//! commands -- `stdQLength`, 128, where the program gives none.

use crate::dispatch::{Answer, Args};
use crate::mac::{Arg, Mac, Stop};

const CALL_BACK: u32 = 8;
const Q_LENGTH: u32 = 30;
const STD_Q_LENGTH: u16 = 128;
const CHANNEL_SIZE: u32 = 36 + 8 * STD_Q_LENGTH as u32;
/// `callBackCmd`.
const CALL_BACK_CMD: u16 = 13;

/// `SndNewChannel(VAR chan, synth, init, userRoutine): OSErr` (`$A807`): a
/// channel made where the program gives none, its callback the routine.
/// The Plus has one sound output: a channel with a synthesizer while
/// another is open is refused, `notEnoughHardwareErr`, whichever the two
/// synthesizers -- one without (0) is not [measured: the `sndchannels`
/// probe].
pub fn snd_new_channel(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let chan_at = args.long(mac);
    let synth = args.signed(mac);
    let _init = args.long(mac);
    let routine = args.long(mac);
    if synth == WAVE_TABLE_SYNTH {
        return Err(Stop::Hang(WAVE_TABLE_HANG));
    }
    if synth != 0 && mac.synth_channel.is_some() {
        return Ok(Answer::Word(NOT_ENOUGH_HARDWARE as u16));
    }
    let mut chan = mac.long(chan_at);
    if chan == 0 {
        let Some(p) = mac.allocate(CHANNEL_SIZE, true) else {
            return Ok(Answer::Word(-108i16 as u16));
        };
        chan = p;
        mac.set_word(chan + Q_LENGTH, STD_Q_LENGTH);
        mac.set_long(chan_at, chan);
    }
    mac.set_long(chan + CALL_BACK, routine);
    if synth != 0 {
        mac.synth_channel = Some(chan);
    }
    Ok(Answer::Word(0))
}

/// `waveTableSynth`.
const WAVE_TABLE_SYNTH: i16 = 3;

/// A channel of `waveTableSynth` hangs a Plus [measured: `sndchannels`,
/// whose run of it never gets to its next record; and the oracle's Mac
/// running Indy PPC, its registers and RAM read out at the end]: 2,684
/// VBL interrupts nested on the stack, one a tick, each caught at $401B20,
/// just after it lowers the mask and before it runs its tasks; `Ticks`
/// counting on, nothing else running again. What catches them is not
/// seen: an interrupt never cleared, most likely Timer 2's, which `Lvl1DT`
/// gives the System's Time Manager [inferred]. The screen, the cursor and
/// the program stay as they are.
const WAVE_TABLE_HANG: &str =
    "SndNewChannel of waveTableSynth: on a Plus an interrupt comes for ever";

/// `notEnoughHardwareErr`.
const NOT_ENOUGH_HARDWARE: i16 = -201;

/// `SoundDispatch` (`$A800`): the Sound Manager's later routines, by the
/// selector in D0 -- its top byte the arguments' size in words, popped;
/// the result left in the room the caller made for it. As System 6.0.8
/// answers on the Plus [measured: the `snddispatch` probe]: the Sound
/// Manager 2.0, MACE 1.0 and sound input 1.0 (final), and no sound input
/// device (`siBadSoundInDevice`).
pub fn sound_dispatch(mac: &mut Mac) -> Result<(), Stop> {
    let selector = mac.cpu.registers.d[0];
    let sp = mac.cpu.registers.sp();
    let pops = 2 * (selector >> 24);
    let result = sp + pops;
    match selector {
        // SndSoundManagerVersion, MACEVersion, SPBVersion: a NumVersion.
        0x000C_0008 => mac.set_long(result, 0x0200_6000),
        0x0000_0010 => mac.set_long(result, 0x0100_0000),
        0x0000_0014 => mac.set_long(result, 0x0100_8000),
        // SPBGetIndexedDevice(count, deviceName, deviceIconHandle): OSErr.
        0x0514_0014 => mac.set_word(result, SI_BAD_SOUND_IN_DEVICE as u16),
        _ => {
            return Err(Stop::Unsupported(format!(
                "SoundDispatch's selector ${selector:08X} is not answered yet"
            )));
        }
    }
    mac.cpu.registers.set_sp(result);
    Ok(())
}

/// `siBadSoundInDevice`: no such sound input device.
const SI_BAD_SOUND_IN_DEVICE: i16 = -221;

/// `SndDisposeChannel(chan, quietNow): OSErr` (`$A801`).
pub fn snd_dispose_channel(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let chan = args.long(mac);
    let _quiet = args.boolean(mac);
    if mac.synth_channel == Some(chan) {
        mac.synth_channel = None;
    }
    Ok(Answer::Word(0))
}

/// A command done: a callback calls the channel's routine, `(chan, cmd)`.
fn command(mac: &mut Mac, chan: u32, cmd: u32) -> Result<(), Stop> {
    if mac.word(cmd) == CALL_BACK_CMD && chan != 0 {
        let routine = mac.long(chan + CALL_BACK);
        if routine != 0 {
            mac.call_guest(routine, &[Arg::Long(chan), Arg::Long(cmd)], 0)?;
        }
    }
    Ok(())
}

/// `SndDoCommand(chan, cmd, noWait): OSErr` (`$A803`).
pub fn snd_do_command(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let chan = args.long(mac);
    let cmd = args.long(mac);
    let _no_wait = args.boolean(mac);
    command(mac, chan, cmd)?;
    Ok(Answer::Word(0))
}

/// `SndDoImmediate(chan, cmd): OSErr` (`$A804`).
pub fn snd_do_immediate(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let chan = args.long(mac);
    let cmd = args.long(mac);
    command(mac, chan, cmd)?;
    Ok(Answer::Word(0))
}

/// `SndPlay(chan, sndHdl, async): OSErr` (`$A805`): played, at once.
pub fn snd_play(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let _chan = args.long(mac);
    let _snd = args.long(mac);
    let _async = args.boolean(mac);
    Ok(Answer::Word(0))
}

/// `SndControl(id, VAR cmd): OSErr` (`$A806`).
pub fn snd_control(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let _id = args.signed(mac);
    let _cmd = args.long(mac);
    Ok(Answer::Word(0))
}

/// `SndAddModifier(chan, modifier, id, init): OSErr` (`$A802`).
pub fn snd_add_modifier(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let _chan = args.long(mac);
    let _modifier = args.long(mac);
    let _id = args.signed(mac);
    let _init = args.long(mac);
    Ok(Answer::Word(0))
}
