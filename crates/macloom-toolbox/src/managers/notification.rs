//! The Notification Manager (`NMInstall`, `NMRemove`): requests queued for
//! the program to be told of. MacLoom keeps the queue; it does not yet show
//! a request's mark, icon, sound or string, nor call its response.

use crate::mac::{Mac, Stop};

/// `nmType`, a request's `qType`.
const NM_TYPE: u16 = 8;
const NM_TYP_ERR: i16 = -299;
const Q_ERR: i16 = -1;

fn answer(mac: &mut Mac, err: i16) {
    mac.cpu.registers.d[0] = i32::from(err) as u32;
}

/// `NMInstall` (`$A05E`), A0 the request: queued, its `nmReserved` word -1;
/// a `qType` not `nmType` refused, `nmTypErr` [measured: `notify`].
pub fn nm_install(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let r = mac.cpu.registers.a[0];
    if mac.word(r + 4) != NM_TYPE {
        answer(mac, NM_TYP_ERR);
        return Ok(());
    }
    mac.set_word(r + 12, 0xFFFF);
    if !mac.notifications.contains(&r) {
        mac.notifications.push(r);
    }
    answer(mac, 0);
    Ok(())
}

/// `NMRemove` (`$A05F`), A0 the request: taken out; one not queued,
/// `qErr` [measured: `notify`].
pub fn nm_remove(mac: &mut Mac, _flags: u8) -> Result<(), Stop> {
    let r = mac.cpu.registers.a[0];
    let Some(i) = mac.notifications.iter().position(|&x| x == r) else {
        answer(mac, Q_ERR);
        return Ok(());
    };
    mac.notifications.remove(i);
    answer(mac, 0);
    Ok(())
}
