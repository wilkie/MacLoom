//! The Operating System's queues, as a program reaches them: `Enqueue` and
//! `Dequeue`, in the Toolbox's table though they take registers -- A0 the
//! element, A1 the queue's header (`qFlags`, `qHead`, `qTail`); each
//! element's first long its link [read out: the Plus ROM, $4019CA and
//! $4019F0, which `trapsurv` finds at Toolbox `$16F` and `$16E`].

use crate::mac::{Mac, Stop};

const MASK: u32 = 0x00FF_FFFF;
const Q_HEAD: u32 = 2;
const Q_TAIL: u32 = 6;

/// `Enqueue` (`$A96F`): the element, its link cleared, put at the tail.
#[allow(clippy::unnecessary_wraps)]
pub fn enqueue(mac: &mut Mac) -> Result<(), Stop> {
    let element = mac.cpu.registers.a[0];
    let queue = mac.cpu.registers.a[1] & MASK;
    mac.set_long(element & MASK, 0);
    if mac.long(queue + Q_HEAD) == 0 {
        mac.set_long(queue + Q_HEAD, element);
    } else {
        let tail = mac.long(queue + Q_TAIL) & MASK;
        mac.set_long(tail, element);
    }
    mac.set_long(queue + Q_TAIL, element);
    Ok(())
}

/// `Dequeue` (`$A96E`): the element taken out of the queue, the head or
/// the tail moved past it; D0 0, or -1 (`qErr`) where it is not there.
/// The element's own link is left as it was.
#[allow(clippy::unnecessary_wraps)]
pub fn dequeue(mac: &mut Mac) -> Result<(), Stop> {
    let element = mac.cpu.registers.a[0];
    let queue = mac.cpu.registers.a[1] & MASK;
    let head = mac.long(queue + Q_HEAD);
    let tail = mac.long(queue + Q_TAIL);
    let mut before = head;
    let mut at = head;
    let found = loop {
        if at == element {
            break true;
        }
        before = at;
        at = mac.long(before & MASK);
        if before == tail {
            break false;
        }
    };
    let err: i16 = if !found {
        -1
    } else if before == at {
        let next = mac.long(at & MASK);
        mac.set_long(queue + Q_HEAD, next);
        if next == 0 {
            mac.set_long(queue + Q_TAIL, 0);
        }
        0
    } else {
        let next = mac.long(at & MASK);
        mac.set_long(before & MASK, next);
        if at == tail {
            mac.set_long(queue + Q_TAIL, before);
        }
        0
    };
    // The status register as the caller had it: the ROM's restores it
    // after setting D0.
    mac.cpu.registers.d[0] = i32::from(err) as u32;
    Ok(())
}
