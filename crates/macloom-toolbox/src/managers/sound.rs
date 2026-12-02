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
pub fn snd_new_channel(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let chan_at = args.long(mac);
    let _synth = args.signed(mac);
    let _init = args.long(mac);
    let routine = args.long(mac);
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
    Ok(Answer::Word(0))
}

/// `SndDisposeChannel(chan, quietNow): OSErr` (`$A801`).
pub fn snd_dispose_channel(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let _chan = args.long(mac);
    let _quiet = args.boolean(mac);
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
