//! QuickDraw's traps: `InitGraf`, the GrafPort, regions (`quickdraw::region`)
//! and the rectangle arithmetic of `quickdraw::rect`.

use macloom_machine::lowmem;

use crate::dispatch::{Answer, Args};
use crate::mac::{Arg, Mac, Stop};
use crate::quickdraw::rect::{Point, Rect};
use crate::quickdraw::region::Region;
use crate::quickdraw::shapes;

impl Mac {
    pub fn rect(&self, address: u32) -> Rect {
        Rect {
            top: self.word(address) as i16,
            left: self.word(address + 2) as i16,
            bottom: self.word(address + 4) as i16,
            right: self.word(address + 6) as i16,
        }
    }

    pub fn set_rect(&mut self, address: u32, r: Rect) {
        self.set_word(address, r.top as u16);
        self.set_word(address + 2, r.left as u16);
        self.set_word(address + 4, r.bottom as u16);
        self.set_word(address + 6, r.right as u16);
    }
}

/// The arrow cursor `InitGraf` puts in `arrow`: its 16 rows of image, 16 of
/// mask, and the hot spot (1,1) [measured: `qdglobals`].
pub(crate) const ARROW: [u16; 34] = [
    0x0000, 0x4000, 0x6000, 0x7000, 0x7800, 0x7C00, 0x7E00, 0x7F00, //
    0x7F80, 0x7C00, 0x6C00, 0x4600, 0x0600, 0x0300, 0x0300, 0x0000, //
    0xC000, 0xE000, 0xF000, 0xF800, 0xFC00, 0xFE00, 0xFF00, 0xFF80, //
    0xFFC0, 0xFFE0, 0xFE00, 0xEF00, 0xCF00, 0x8780, 0x0780, 0x0380, //
    0x0001, 0x0001,
];

/// The globals below `thePort`, by how far below it each begins.
const WHITE: u32 = 8;
const BLACK: u32 = 16;
const GRAY: u32 = 24;
const LT_GRAY: u32 = 32;
const DK_GRAY: u32 = 40;
const ARROW_AT: u32 = 40 + 68;
const SCREEN_BITS: u32 = ARROW_AT + 14;
const RAND_SEED: u32 = SCREEN_BITS + 4;
const WIDE_OPEN: u32 = RAND_SEED + 4;
/// Region recording's globals, below `wideOpen`'s region: `rgnBuf`,
/// `rgnIndex` and `rgnMax` [read out: $40BD88]; and a port's `rgnSave`.
const RGN_BUF: u32 = 148;
const RGN_INDEX: u32 = 150;
const RGN_MAX: u32 = 152;
const RGN_SAVE: u32 = 96;
/// The private pattern alignment (`Mac::draw`).
const PAT_ALIGN: u32 = 168;

impl Mac {
    /// Where `thePort` is: the QuickDraw globals' pointer, kept at 0(A5).
    fn the_port_at(&self) -> u32 {
        self.long(self.cpu.registers.a[5])
    }

    pub fn the_port(&self) -> u32 {
        self.long(self.the_port_at())
    }

    pub fn set_the_port(&mut self, port: u32) {
        let at = self.the_port_at();
        self.set_long(at, port);
    }
}

/// `InitGraf(globalPtr)` (`$A86E`): the pointer kept at 0(A5), and the
/// QuickDraw globals below it given their values [measured: `qdglobals`,
/// every record]: `thePort` nil; the five patterns; `arrow`; `screenBits` the
/// screen's (`ScrnBase`, 64 bytes a row, 342 by 512); `randSeed` 1.
pub fn init_graf(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let globals = args.long(mac);
    let a5 = mac.cpu.registers.a[5];
    mac.set_long(a5, globals);
    mac.set_long(globals, 0);
    let patterns: [(u32, [u8; 8]); 5] = [
        (WHITE, [0; 8]),
        (BLACK, [0xFF; 8]),
        (GRAY, [0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55]),
        (LT_GRAY, [0x88, 0x22, 0x88, 0x22, 0x88, 0x22, 0x88, 0x22]),
        (DK_GRAY, [0x77, 0xDD, 0x77, 0xDD, 0x77, 0xDD, 0x77, 0xDD]),
    ];
    for (below, pattern) in patterns {
        mac.set_bytes(globals - below, &pattern);
    }
    for (i, w) in ARROW.iter().enumerate() {
        mac.set_word(globals - ARROW_AT + 2 * i as u32, *w);
    }
    let bits = globals - SCREEN_BITS;
    let screen = mac.long(lowmem::SCRN_BASE);
    mac.set_long(bits, screen);
    mac.set_word(bits + 4, 64);
    mac.set_rect(bits + 6, Rect::new(0, 0, 512, 342));
    mac.set_long(globals - RAND_SEED, 1);
    // QuickDraw's private `wideOpen` region, below `randSeed`: the
    // System's `MBDF` puts the clip back with it [read out: `MBDF` 0]. Not
    // in the heap: the region, its master pointer and the handle all in
    // the globals, 144, 134 and 130 bytes below them [read out: $4087C4].
    let region = globals - 144;
    mac.set_word(region, 10);
    mac.set_rect(region + 2, Rect::new(-32767, -32767, 32767, 32767));
    mac.set_long(region + 10, region);
    mac.set_long(globals - WIDE_OPEN, region + 10);
    Ok(Answer::Nothing)
}

// GrafPort fields.
const PORT_BITS: u32 = 2;
const PORT_RECT: u32 = 16;
const VIS_RGN: u32 = 24;
const CLIP_RGN: u32 = 28;
const PORT_SIZE: u32 = 108;

/// `InitPort(port)` (`$A86D`): every field as a fresh port has it, on the
/// screen, and the port made the current one [measured: the `port bytes`
/// record of `qdglobals`]. Its two regions must be there already (`OpenPort`).
pub fn init_port(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let port = args.long(mac);
    init_port_at(mac, port);
    Ok(Answer::Nothing)
}

fn init_port_at(mac: &mut Mac, port: u32) {
    let (vis, clip) = (mac.long(port + VIS_RGN), mac.long(port + CLIP_RGN));
    let globals = mac.long(mac.cpu.registers.a[5]);
    let screen = mac.bytes(globals - SCREEN_BITS, 14);
    let bounds = mac.rect(globals - SCREEN_BITS + 6);
    let mut bytes = vec![0u8; PORT_SIZE as usize];
    bytes[PORT_BITS as usize..PORT_BITS as usize + 14].copy_from_slice(&screen);
    let mut put = |at: usize, v: &[u8]| bytes[at..at + v.len()].copy_from_slice(v);
    put(PORT_RECT as usize, &screen[6..14]);
    put(40, &[0xFF; 8]); // fillPat: black
    put(52, &[0, 1, 0, 1]); // pnSize: 1 by 1
    put(56, &[0, 8]); // pnMode: patCopy
    put(58, &[0xFF; 8]); // pnPat: black
    put(72, &[0, 1]); // txMode: srcOr
    put(80, &33u32.to_be_bytes()); // fgColor: blackColor
    put(84, &30u32.to_be_bytes()); // bkColor: whiteColor
    mac.set_bytes(port, &bytes);
    mac.set_long(port + VIS_RGN, vis);
    mac.set_long(port + CLIP_RGN, clip);
    mac.write_region(vis, &Region::rect(bounds));
    mac.write_region(clip, &Region::rect(Rect::new(-32767, -32767, 32767, 32767)));
    mac.set_the_port(port);
}

/// `OpenPort(port)` (`$A86F`): its two regions made, then `InitPort`.
pub fn open_port(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let port = args.long(mac);
    open_port_at(mac, port)?;
    Ok(Answer::Nothing)
}

pub fn open_port_at(mac: &mut Mac, port: u32) -> Result<(), Stop> {
    let vis = mac.new_region()?;
    let clip = mac.new_region()?;
    mac.set_long(port + VIS_RGN, vis);
    mac.set_long(port + CLIP_RGN, clip);
    init_port_at(mac, port);
    Ok(())
}

/// `ClosePort(port)` (`$A87D`): its regions given up.
pub fn close_port(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let port = args.long(mac);
    for at in [VIS_RGN, CLIP_RGN] {
        let h = mac.long(port + at);
        mac.dispose_handle_of(h);
    }
    Ok(Answer::Nothing)
}

/// `SetPort(port)` (`$A873`).
pub fn set_port(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let port = args.long(mac);
    mac.set_the_port(port);
    Ok(Answer::Nothing)
}

/// `GetPort(VAR port)` (`$A874`).
pub fn get_port(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let var = args.long(mac);
    let port = mac.the_port();
    mac.set_long(var, port);
    Ok(Answer::Nothing)
}

// Regions, in guest memory.

impl Mac {
    /// A new, empty region's handle.
    pub fn new_region(&mut self) -> Result<u32, Stop> {
        let h = self
            .new_handle_of(10, true)
            .ok_or_else(|| Stop::Unsupported("no room for a region".into()))?;
        self.write_region(h, &Region::empty());
        Ok(h)
    }

    pub fn region(&self, h: u32) -> Region {
        let block = self.deref(h);
        let size = usize::from(self.word(block)).max(10);
        Region::from_bytes(&self.bytes(block, size))
    }

    /// A region written into a handle, the handle sized to it.
    pub fn write_region(&mut self, h: u32, r: &Region) {
        let bytes = r.to_bytes();
        self.resize_handle(h, bytes.len() as u32);
        let block = self.deref(h);
        self.set_bytes(block, &bytes);
    }
}

/// `NewRgn: RgnHandle` (`$A8D8`).
pub fn new_rgn(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    Ok(Answer::Long(mac.new_region()?))
}

/// `DisposeRgn(rgn)` (`$A8D9`).
pub fn dispose_rgn(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    mac.dispose_handle_of(h);
    Ok(Answer::Nothing)
}

/// `OpenRgn` (`$A8DA`): what is framed from here is recorded, until
/// `CloseRgn`.
///
/// As the ROM's: the port's `rgnSave` 1, and a buffer of 256 bytes made
/// for the points -- `rgnBuf`, `rgnMax` and `rgnIndex` among the
/// QuickDraw globals -- which `CloseRgn` lets go [read out: $40BD7A,
/// $40BDA8]. MacLoom records the region itself; the buffer is the heap's
/// as the Mac's is.
pub fn open_rgn(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    mac.open_region = Some(Region::empty());
    mac.open_lines.clear();
    let globals = mac.long(mac.cpu.registers.a[5]);
    let port = mac.long(globals);
    if port != 0 {
        mac.set_long(port + RGN_SAVE, 1);
    }
    mac.set_word(globals - RGN_INDEX, 0);
    mac.set_word(globals - RGN_MAX, 256);
    let buffer = mac
        .new_handle_of(256, false)
        .ok_or_else(|| mac.system_error(25))?;
    mac.set_long(globals - RGN_BUF, buffer);
    Ok(Answer::Nothing)
}

/// `CloseRgn(dstRgn)` (`$A8DB`).
pub fn close_rgn(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    let r = mac.open_region.take().unwrap_or_default();
    // The lines drawn meanwhile, and what was framed, together
    // [measured: `rgnlines` `mixed`].
    let lines = std::mem::take(&mut mac.open_lines);
    let r = r.xor(&shapes::lines_region(&lines));
    let globals = mac.long(mac.cpu.registers.a[5]);
    let port = mac.long(globals);
    if port != 0 {
        mac.set_long(port + RGN_SAVE, 0);
    }
    mac.write_region(h, &r);
    let buffer = mac.long(globals - RGN_BUF);
    if buffer != 0 {
        mac.dispose_handle_of(buffer);
    }
    Ok(Answer::Nothing)
}

/// `CopyRgn(srcRgn, dstRgn)` (`$A8DC`).
pub fn copy_rgn(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (src, dst) = (args.long(mac), args.long(mac));
    let r = mac.region(src);
    mac.write_region(dst, &r);
    Ok(Answer::Nothing)
}

/// `SetEmptyRgn(rgn)` (`$A8DD`).
pub fn set_empty_rgn(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    mac.write_region(h, &Region::empty());
    Ok(Answer::Nothing)
}

/// `SetRectRgn(rgn, left, top, right, bottom)` (`$A8DE`): a flat or
/// inverted rectangle makes the empty region [measured].
pub fn set_rect_rgn(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    let (left, top, right, bottom) = (
        args.signed(mac),
        args.signed(mac),
        args.signed(mac),
        args.signed(mac),
    );
    mac.write_region(h, &Region::rect(Rect::new(left, top, right, bottom)));
    Ok(Answer::Nothing)
}

/// `RectRgn(rgn, r)` (`$A8DF`).
pub fn rect_rgn(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    let r = mac.rect(args.long(mac));
    mac.write_region(h, &Region::rect(r));
    Ok(Answer::Nothing)
}

/// `OffsetRgn(rgn, dh, dv)` (`$A8E0`).
pub fn offset_rgn(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    let (dh, dv) = (args.signed(mac), args.signed(mac));
    let r = mac.region(h).offset(dh, dv);
    mac.write_region(h, &r);
    Ok(Answer::Nothing)
}

/// `InsetRgn(rgn, dh, dv)` (`$A8E1`).
pub fn inset_rgn(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    let (dh, dv) = (args.signed(mac), args.signed(mac));
    let r = mac.region(h).inset(dh, dv);
    mac.write_region(h, &r);
    Ok(Answer::Nothing)
}

/// `EmptyRgn(rgn): Boolean` (`$A8E2`).
pub fn empty_rgn(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    Ok(Answer::Boolean(mac.region(h).is_empty()))
}

/// `EqualRgn(rgnA, rgnB): Boolean` (`$A8E3`).
pub fn equal_rgn(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (a, b) = (args.long(mac), args.long(mac));
    Ok(Answer::Boolean(mac.region(a) == mac.region(b)))
}

/// A Result, as each region trap ends with it.
#[allow(clippy::unnecessary_wraps)]
fn binary(
    mac: &mut Mac,
    args: &mut Args,
    op: fn(&Region, &Region) -> Region,
    which: Op,
) -> Result<Answer, Stop> {
    let (a, b, dst) = (args.long(mac), args.long(mac), args.long(mac));
    let r = op(&mac.region(a), &mac.region(b));
    // Where the ROM works it out in full, it does so in a handle of twice
    // the two regions' sizes, let go once the result is in place
    // [read out: $40C08E].
    let scratch = if mac.region_op_in_full(a, b, which) {
        let size = 2 * (mac.region_size(a) + mac.region_size(b));
        Some(
            mac.new_handle_of(size, false)
                .ok_or_else(|| mac.system_error(25))?,
        )
    } else {
        None
    };
    mac.write_region(dst, &r);
    if let Some(h) = scratch {
        mac.dispose_handle_of(h);
    }
    Ok(Answer::Nothing)
}

/// Which of the four a region operation is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Op {
    Sect,
    Diff,
    Union,
    Xor,
}

impl Mac {
    /// A region's size word.
    fn region_size(&self, h: u32) -> u32 {
        u32::from(self.word(self.deref(h)))
    }

    /// Whether the ROM works a region operation out in full, not by one
    /// of its short cuts: two equal regions; one empty, for a union, an
    /// exclusive or, or a difference's second; bounds that do not meet,
    /// for an intersection or a difference; two rectangles intersected
    /// [read out: $40BFEE].
    fn region_op_in_full(&self, a: u32, b: u32, which: Op) -> bool {
        let equal = a == b || {
            let n = self.region_size(a);
            n == self.region_size(b)
                && self.bytes(self.deref(a), n as usize) == self.bytes(self.deref(b), n as usize)
        };
        if equal {
            return false;
        }
        let empty = |h: u32| {
            let p = self.deref(h);
            self.word(p + 4) as i16 >= self.word(p + 8) as i16
        };
        match which {
            Op::Union | Op::Xor if empty(b) || empty(a) => return false,
            Op::Diff if empty(b) => return false,
            _ => {}
        }
        let (ra, rb) = (self.rect(self.deref(a) + 2), self.rect(self.deref(b) + 2));
        let meet = ra.top.max(rb.top) < ra.bottom.min(rb.bottom)
            && ra.left.max(rb.left) < ra.right.min(rb.right);
        match which {
            Op::Sect | Op::Diff if !meet => false,
            Op::Sect => !(self.region_size(a) == 10 && self.region_size(b) == 10),
            _ => true,
        }
    }
}

/// `SectRgn(srcRgnA, srcRgnB, dstRgn)` (`$A8E4`).
pub fn sect_rgn(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    binary(mac, args, Region::sect, Op::Sect)
}

/// `UnionRgn` (`$A8E5`).
pub fn union_rgn(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    binary(mac, args, Region::union, Op::Union)
}

/// `DiffRgn` (`$A8E6`).
pub fn diff_rgn(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    binary(mac, args, Region::diff, Op::Diff)
}

/// `XorRgn` (`$A8E7`).
pub fn xor_rgn(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    binary(mac, args, Region::xor, Op::Xor)
}

/// `PtInRgn(pt, rgn): Boolean` (`$A8E8`).
pub fn pt_in_rgn(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let pt = args.long(mac);
    let h = args.long(mac);
    let p = Point {
        v: (pt >> 16) as i16,
        h: pt as i16,
    };
    Ok(Answer::Boolean(mac.region(h).contains(p)))
}

/// `RectInRgn(r, rgn): Boolean` (`$A8E9`): whether they share a pixel.
pub fn rect_in_rgn(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let r = mac.rect(args.long(mac));
    let h = args.long(mac);
    Ok(Answer::Boolean(mac.region(h).touches(r)))
}

/// `SetRect(r, left, top, right, bottom)` (`$A8A7`).
pub fn set_rect(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let r = args.long(mac);
    let (left, top, right, bottom) = (
        args.signed(mac),
        args.signed(mac),
        args.signed(mac),
        args.signed(mac),
    );
    mac.set_rect(r, Rect::new(left, top, right, bottom));
    Ok(Answer::Nothing)
}

/// `OffsetRect(r, dh, dv)` (`$A8A8`).
pub fn offset_rect(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let r = args.long(mac);
    let (dh, dv) = (args.signed(mac), args.signed(mac));
    let mut rect = mac.rect(r);
    rect.offset(dh, dv);
    mac.set_rect(r, rect);
    Ok(Answer::Nothing)
}

/// `InsetRect(r, dh, dv)` (`$A8A9`).
pub fn inset_rect(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let r = args.long(mac);
    let (dh, dv) = (args.signed(mac), args.signed(mac));
    let mut rect = mac.rect(r);
    rect.inset(dh, dv);
    mac.set_rect(r, rect);
    Ok(Answer::Nothing)
}

/// `SectRect(src1, src2, dstRect): Boolean` (`$A8AA`).
pub fn sect_rect(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (a, b, dst) = (args.long(mac), args.long(mac), args.long(mac));
    let (r, any) = mac.rect(a).intersect(&mac.rect(b));
    mac.set_rect(dst, r);
    Ok(Answer::Boolean(any))
}

/// `UnionRect(src1, src2, dstRect)` (`$A8AB`).
pub fn union_rect(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (a, b, dst) = (args.long(mac), args.long(mac), args.long(mac));
    let r = mac.rect(a).union(&mac.rect(b));
    mac.set_rect(dst, r);
    Ok(Answer::Nothing)
}

/// `Pt2Rect(pt1, pt2, VAR dstRect)` (`$A8AC`): the smallest rectangle
/// that holds both points [documented: Inside Macintosh I-175].
pub fn pt2_rect(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (a, b, dst) = (args.long(mac), args.long(mac), args.long(mac));
    let point = |p: u32| Point {
        v: (p >> 16) as i16,
        h: p as i16,
    };
    mac.set_rect(dst, Rect::from_points(point(a), point(b)));
    Ok(Answer::Nothing)
}

/// `EqualRect(rect1, rect2): Boolean` (`$A8A6`).
pub fn equal_rect(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (a, b) = (args.long(mac), args.long(mac));
    Ok(Answer::Boolean(mac.rect(a) == mac.rect(b)))
}

/// `EmptyRect(r): Boolean` (`$A8AE`).
pub fn empty_rect(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let r = args.long(mac);
    Ok(Answer::Boolean(mac.rect(r).is_empty()))
}

/// `PtInRect(pt, r): Boolean` (`$A8AD`): the point by value, v in its high
/// word.
pub fn pt_in_rect(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let pt = args.long(mac);
    let r = args.long(mac);
    let point = Point {
        v: (pt >> 16) as i16,
        h: pt as i16,
    };
    Ok(Answer::Boolean(mac.rect(r).contains(point)))
}

/// `PinRect(r, pt): LONGINT` (`$A94E`): the point held within the rect --
/// v to top .. bottom - 1, h to left .. right - 1, each held to the first
/// end, then the second: an empty rect's answer is (top - 1, left - 1)
/// [measured: `deltapoint` `pin`].
pub fn pin_rect(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let r = mac.rect(args.long(mac));
    let pt = args.long(mac);
    let (v, h) = ((pt >> 16) as i16, pt as i16);
    let v = v.max(r.top).min(r.bottom.wrapping_sub(1));
    let h = h.max(r.left).min(r.right.wrapping_sub(1));
    Ok(Answer::Long(
        (u32::from(v as u16) << 16) | u32::from(h as u16),
    ))
}

/// `DeltaPoint(ptA, ptB): LONGINT` (`$A94F`): ptA less ptB, v in the high
/// word and h in the low, each wrapping alone [measured: `deltapoint`
/// `delta`].
pub fn delta_point(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let a = args.long(mac);
    let b = args.long(mac);
    let v = ((a >> 16) as u16).wrapping_sub((b >> 16) as u16);
    let h = (a as u16).wrapping_sub(b as u16);
    Ok(Answer::Long((u32::from(v) << 16) | u32::from(h)))
}

// Drawing.

// More GrafPort fields.
const BK_PAT: u32 = 32;
const FILL_PAT: u32 = 40;
const PN_LOC: u32 = 48;
const PN_SIZE: u32 = 52;
const PN_MODE: u32 = 56;
const PN_PAT: u32 = 58;
const PN_VIS: u32 = 66;
const FG_COLOR: u32 = 80;
const BK_COLOR: u32 = 84;

/// The pattern modes, by their numbers less 8.
const PAT_COPY: u16 = 8;
const PAT_XOR: u16 = 10;

impl Mac {
    fn pattern(&self, at: u32) -> [u8; 8] {
        self.bytes(at, 8).try_into().unwrap()
    }

    /// A shape drawn into the current port: clipped by its `visRgn`,
    /// `clipRgn` and bitmap, each pixel set by the pattern under it and the
    /// mode. The pattern's rows and columns are the local coordinates' low
    /// three bits [measured: `fill ltGray-odd`, `origin ltGray-3-5`]; the
    /// modes are QuickDraw's eight [measured: `mode`].
    ///
    /// Nothing, while the port's pen is hidden: `HidePen` stops every
    /// drawing call, the erasing, filling and inverting ones too [measured:
    /// `hidepen`].
    fn draw(&mut self, shape: &Region, pattern: [u8; 8], mode: u16) {
        if !self.pen_visible() {
            return;
        }
        let port = self.the_port();
        let base = self.long(port + PORT_BITS) & 0x00FF_FFFF;
        let row_bytes = u32::from(self.word(port + PORT_BITS + 4) & 0x3FFF);
        let bounds = self.rect(port + PORT_BITS + 6);
        let clip = shape
            .sect(&self.region(self.long(port + VIS_RGN)))
            .sect(&self.region(self.long(port + CLIP_RGN)))
            .sect(&Region::rect(bounds));
        // QuickDraw's private pattern alignment, a Point below the public
        // globals: the pattern starts there, not at (0, 0). The System's
        // `WDEF` sets it to the title bar's corner to fill the stripes, and
        // clears it after [read out: `WDEF` 0, and the `windows` probe's
        // title bars agree].
        let align = self.long(self.the_port_at().wrapping_sub(PAT_ALIGN));
        let (av, ah) = ((align >> 16) as i16, align as i16);
        let (fg, bk) = self.port_colors();
        for (top, bottom, spans) in clip.rows() {
            for y in top..bottom {
                let pat = pattern[(y.wrapping_sub(av) & 7) as usize];
                let row = base + (i32::from(y) - i32::from(bounds.top)) as u32 * row_bytes;
                for span in spans.chunks(2) {
                    for x in span[0]..span[1] {
                        let col = (i32::from(x) - i32::from(bounds.left)) as u32;
                        let at = row + col / 8;
                        let bit = 0x80u8 >> (col & 7);
                        let on = pat & (0x80u8 >> (x.wrapping_sub(ah) & 7)) != 0;
                        let old = self.byte(at) & bit != 0;
                        // The modes in colour: copy sets the pattern's bits
                        // to the foreground and the rest to the background;
                        // or, its bits to the foreground; bic, to the
                        // background; xor inverts. The `not` modes take the
                        // pattern inverted. Black on white, these are the
                        // boolean modes [measured: `drawing` `mode`].
                        let on = on != (mode & 4 != 0);
                        let new = match mode & 3 {
                            0 => {
                                if on {
                                    fg
                                } else {
                                    bk
                                }
                            }
                            1 => {
                                if on {
                                    fg
                                } else {
                                    old
                                }
                            }
                            2 => old != on,
                            _ => {
                                if on {
                                    bk
                                } else {
                                    old
                                }
                            }
                        };
                        let byte = self.byte(at);
                        self.set_byte(at, if new { byte | bit } else { byte & !bit });
                    }
                }
            }
        }
    }

    /// The port's foreground and background colours on a 1-bit screen:
    /// black, but for `whiteColor` [read out: the System's `MBDF`
    /// highlights a title by `BackColor(blackColor)` and
    /// `ForeColor(whiteColor)`, and the `menus` probe's bars agree].
    pub(crate) fn port_colors(&self) -> (bool, bool) {
        const WHITE_COLOR: u32 = 30;
        let port = self.the_port();
        (
            self.long(port + FG_COLOR) != WHITE_COLOR,
            self.long(port + BK_COLOR) != WHITE_COLOR,
        )
    }

    /// Whether the current port's pen is shown (`pnVis` not negative).
    pub(crate) fn pen_visible(&self) -> bool {
        (self.word(self.the_port() + PN_VIS) as i16) >= 0
    }

    /// The pen's width and height.
    fn pen_size(&self) -> (i16, i16) {
        let port = self.the_port();
        (
            self.word(port + PN_SIZE + 2) as i16,
            self.word(port + PN_SIZE) as i16,
        )
    }

    /// A shape painted with the pen (`draw`).
    fn paint(&mut self, shape: &Region) {
        let port = self.the_port();
        let (pattern, mode) = (self.pattern(port + PN_PAT), self.word(port + PN_MODE));
        self.draw(shape, pattern, mode);
    }

    /// A shape painted with the pen. In a source mode (0 to 7) a
    /// rectangle, region or frame of one takes each pixel's own value for
    /// the source -- `srcCopy` leaves it, `srcBic` and `srcXor` clear it,
    /// `notSrcCopy` inverts it, `notSrcOr` and `notSrcXor` set it -- and
    /// an oval, a rounded rectangle or a line draws nothing [measured:
    /// `penmodes`; observed: Black Night's page buttons, dimmed by `srcBic`].
    fn paint_shape(&mut self, shape: &Region, area: bool) {
        let mode = self.word(self.the_port() + PN_MODE);
        if mode >= 8 {
            return self.paint(shape);
        }
        if !area {
            return;
        }
        // f(old, old): the result depends on the mode alone, given the old.
        // On a 1 bit: copy 1, or 1, xor 0, bic 0, notCopy 0, notOr 1,
        // notXor 1, notBic 1; on a 0 bit: copy 0, or 0, xor 0, bic 0,
        // notCopy 1, notOr 1, notXor 1, notBic 0.
        let (on_one, on_zero) = match mode & 7 {
            2 | 3 => (false, false),
            4 => (false, true),
            5 | 6 => (true, true),
            _ => (true, false),
        };
        match (on_one, on_zero) {
            (true, false) => {}
            (false, false) => self.draw(shape, [0xFF; 8], 11),
            (true, true) => self.draw(shape, [0xFF; 8], 9),
            (false, true) => self.draw(shape, [0xFF; 8], 10),
        }
    }

    /// A shape erased in the current port, with its background pattern.
    pub(crate) fn erase_region_in_port(&mut self, shape: &Region) {
        self.erase(shape);
    }

    fn erase(&mut self, shape: &Region) {
        let pattern = self.pattern(self.the_port() + BK_PAT);
        self.draw(shape, pattern, PAT_COPY);
    }

    /// A shape filled with a pattern in the current port, by `patCopy`.
    pub(crate) fn fill_pattern(&mut self, shape: &Region, pattern: [u8; 8]) {
        self.draw(shape, pattern, PAT_COPY);
    }

    /// A shape drawn in a pattern by `patXor` in the current port: drawn
    /// twice, gone.
    pub(crate) fn xor_pattern(&mut self, shape: &Region, pattern: [u8; 8]) {
        self.draw(shape, pattern, PAT_XOR);
    }

    /// A shape inverted in the current port.
    pub(crate) fn invert_region_in_port(&mut self, shape: &Region) {
        self.invert(shape);
    }

    fn invert(&mut self, shape: &Region) {
        self.draw(shape, [0xFF; 8], PAT_XOR);
    }

    fn fill(&mut self, shape: &Region, pattern: u32) {
        let pattern = self.pattern(pattern);
        let port = self.the_port();
        self.set_bytes(port + FILL_PAT, &pattern);
        self.draw(shape, pattern, PAT_COPY);
    }
}

/// What a shape call does with its shape.
#[derive(Clone, Copy)]
enum Verb {
    Frame,
    Paint,
    Erase,
    Invert,
    Fill,
}

impl Verb {
    /// `GrafVerb`'s number: frame 0 to fill 4.
    fn number(self) -> u16 {
        self as u16
    }

    fn from_number(n: u16) -> Verb {
        match n {
            0 => Verb::Frame,
            1 => Verb::Paint,
            2 => Verb::Erase,
            3 => Verb::Invert,
            _ => Verb::Fill,
        }
    }
}

/// A port's `grafProcs`: nil, or its own `QDProcs` record.
const GRAF_PROCS: u32 = 104;

/// The bottlenecks MacLoom calls a port's own procedure for: each one's
/// place in `QDProcs`, and the standard routine's trap.
const RECT_PROC: (u32, u16) = (8, 0xA8A0);
const RRECT_PROC: (u32, u16) = (12, 0xA8AF);
const OVAL_PROC: (u32, u16) = (16, 0xA8B6);
const RGN_PROC: (u32, u16) = (28, 0xA8D1);

impl Mac {
    /// The current port's own procedure for a bottleneck, where its
    /// `grafProcs` holds one other than the standard routine -- which each
    /// drawing call goes by instead [documented: Inside Macintosh I-197;
    /// Mechanical Anarchy puts its own `rectProc` in for `TEUpdate`, so
    /// that TextEdit's erasing leaves its figures' slashes].
    fn custom_proc(&self, (slot, standard): (u32, u16)) -> Option<u32> {
        let procs = self.long(self.the_port() + GRAF_PROCS);
        if procs == 0 {
            return None;
        }
        let address = self.long(procs + slot);
        let trap = crate::traps::Trap::decode(standard).expect("a trap word");
        let std = self.long(Mac::table_entry(trap));
        (address != 0 && address != std).then_some(address)
    }

    /// A rectangle erased by way of the port's `rectProc`, as `EraseRect`
    /// erases it -- the rectangle put on the stack for a procedure of the
    /// program's.
    pub(crate) fn erase_rect_in_port(&mut self, r: Rect) -> Result<(), Stop> {
        if let Some(proc_at) = self.custom_proc(RECT_PROC) {
            let sp = self.cpu.registers.sp();
            let at = sp.wrapping_sub(8);
            self.set_rect(at, r);
            self.cpu.registers.set_sp(at);
            let done = self.call_guest(
                proc_at,
                &[Arg::Word(Verb::Erase.number() << 8), Arg::Long(at)],
                0,
            );
            self.cpu.registers.set_sp(sp);
            return done.map(|_| ());
        }
        self.erase(&Region::rect(r));
        Ok(())
    }
}

/// A rectangle, oval or region acted on as `verb` says; a frame is the
/// shape less its inset by the pen (`shapes::frame`), and is what an open
/// region records [measured: `regions` `open`].
/// A Result, as each shape trap ends with it.
#[allow(clippy::unnecessary_wraps)]
///
/// A fill's pattern is put in the port's `fillPat` first; then the port's
/// own procedure is called, if it has one (`Mac::custom_proc`), with the
/// verb and the shape, or the standard routine's work done.
fn act(
    mac: &mut Mac,
    args: &mut Args,
    verb: Verb,
    shape: fn(&Mac, u32) -> Region,
    inner: fn(&Mac, u32, i16, i16) -> Region,
    proc_slot: (u32, u16),
) -> Result<Answer, Stop> {
    let at = args.long(mac);
    if matches!(verb, Verb::Fill) {
        let pattern = mac.bytes(args.long(mac), 8);
        let port = mac.the_port();
        mac.set_bytes(port + FILL_PAT, &pattern);
    }
    if let Some(proc_at) = mac.custom_proc(proc_slot) {
        mac.call_guest(proc_at, &[Arg::Word(verb.number() << 8), Arg::Long(at)], 0)?;
        return Ok(Answer::Nothing);
    }
    std_act(mac, verb, at, shape, inner, proc_slot != OVAL_PROC);
    Ok(Answer::Nothing)
}

/// A standard bottleneck's work: the shape at `at` acted on, a fill by the
/// port's `fillPat`.
fn std_act(
    mac: &mut Mac,
    verb: Verb,
    at: u32,
    shape: fn(&Mac, u32) -> Region,
    inner: fn(&Mac, u32, i16, i16) -> Region,
    area: bool,
) {
    let region = shape(mac, at);
    let (w, h) = mac.pen_size();
    let inner = inner(mac, at, w, h);
    let pattern = mac.the_port() + FILL_PAT;
    act_on(mac, verb, &region, &inner, pattern, area);
}

/// A standard bottleneck called by a program: `(verb, shape)`.
// A Result, as the traps it serves end with it.
#[allow(clippy::unnecessary_wraps)]
fn std_shape(
    mac: &mut Mac,
    args: &mut Args,
    shape: fn(&Mac, u32) -> Region,
    inner: fn(&Mac, u32, i16, i16) -> Region,
    area: bool,
) -> Result<Answer, Stop> {
    let verb = Verb::from_number(args.word(mac) >> 8);
    let at = args.long(mac);
    std_act(mac, verb, at, shape, inner, area);
    Ok(Answer::Nothing)
}

/// `StdRect(verb, r)` (`$A8A0`).
pub fn std_rect(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    std_shape(mac, args, rect_shape, rect_inner, true)
}

/// `StdOval(verb, r)` (`$A8B6`).
pub fn std_oval(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    std_shape(mac, args, oval_shape, oval_inner, false)
}

/// `StdRgn(verb, rgn)` (`$A8D1`).
pub fn std_rgn(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    std_shape(mac, args, rgn_shape, rgn_inner, true)
}

/// `StdRRect(verb, r, ovalWidth, ovalHeight)` (`$A8AF`).
pub fn std_rrect(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let verb = Verb::from_number(args.word(mac) >> 8);
    let r = mac.rect(args.long(mac));
    let (ow, oh) = (args.signed(mac), args.signed(mac));
    std_round(mac, verb, r, ow, oh);
    Ok(Answer::Nothing)
}

/// A shape, and its inset by the pen for a frame, acted on.
/// `area`: a rectangle's, a region's or a polygon's, not a curve's (an
/// oval, a rounded rectangle) -- which a source mode treats apart
/// (`Mac::paint_shape`).
fn act_on(mac: &mut Mac, verb: Verb, region: &Region, inner: &Region, pattern: u32, area: bool) {
    match verb {
        Verb::Frame => {
            if let Some(open) = mac.open_region.take() {
                mac.open_region = Some(open.xor(region));
                return;
            }
            let frame = shapes::frame(region, inner);
            mac.paint_shape(&frame, area);
        }
        Verb::Paint => mac.paint_shape(region, area),
        Verb::Erase => mac.erase(region),
        Verb::Invert => mac.invert(region),
        Verb::Fill => mac.fill(region, pattern),
    }
}

/// A rounded rectangle acted on: `(r, ovalWidth, ovalHeight[, pat])`. Its
/// frame is the shape less the rectangle inset by the pen, rounded by an
/// oval smaller by twice the pen [inferred: as QuickDraw insets any frame;
/// the `windows` probe's rounded window is its first measure].
#[allow(clippy::unnecessary_wraps)]
fn act_round(mac: &mut Mac, args: &mut Args, verb: Verb) -> Result<Answer, Stop> {
    let at = args.long(mac);
    let (ow, oh) = (args.signed(mac), args.signed(mac));
    if matches!(verb, Verb::Fill) {
        let pattern = mac.bytes(args.long(mac), 8);
        let port = mac.the_port();
        mac.set_bytes(port + FILL_PAT, &pattern);
    }
    if let Some(proc_at) = mac.custom_proc(RRECT_PROC) {
        mac.call_guest(
            proc_at,
            &[
                Arg::Word(verb.number() << 8),
                Arg::Long(at),
                Arg::Word(ow as u16),
                Arg::Word(oh as u16),
            ],
            0,
        )?;
        return Ok(Answer::Nothing);
    }
    let r = mac.rect(at);
    std_round(mac, verb, r, ow, oh);
    Ok(Answer::Nothing)
}

fn std_round(mac: &mut Mac, verb: Verb, r: Rect, ow: i16, oh: i16) {
    let region = shapes::round_rect(r, ow, oh);
    let (w, h) = mac.pen_size();
    let mut small = r;
    small.inset(w, h);
    let inner = if small.is_empty() {
        Region::empty()
    } else {
        shapes::round_rect(small, (ow - 2 * w).max(0), (oh - 2 * h).max(0))
    };
    let pattern = mac.the_port() + FILL_PAT;
    act_on(mac, verb, &region, &inner, pattern, false);
}

/// `FrameRoundRect(r, ovalWidth, ovalHeight)` (`$A8B0`).
pub fn frame_round_rect(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    act_round(mac, args, Verb::Frame)
}

/// `PaintRoundRect(r, ovalWidth, ovalHeight)` (`$A8B1`).
pub fn paint_round_rect(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    act_round(mac, args, Verb::Paint)
}

/// `EraseRoundRect(r, ovalWidth, ovalHeight)` (`$A8B2`).
pub fn erase_round_rect(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    act_round(mac, args, Verb::Erase)
}

/// `InvertRoundRect(r, ovalWidth, ovalHeight)` (`$A8B3`).
pub fn invert_round_rect(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    act_round(mac, args, Verb::Invert)
}

/// `FillRoundRect(r, ovalWidth, ovalHeight, pat)` (`$A8B4`).
pub fn fill_round_rect(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    act_round(mac, args, Verb::Fill)
}

fn rect_shape(mac: &Mac, at: u32) -> Region {
    Region::rect(mac.rect(at))
}

fn rect_inner(mac: &Mac, at: u32, w: i16, h: i16) -> Region {
    let mut r = mac.rect(at);
    r.inset(w, h);
    Region::rect(r)
}

fn oval_shape(mac: &Mac, at: u32) -> Region {
    shapes::oval(mac.rect(at))
}

fn oval_inner(mac: &Mac, at: u32, w: i16, h: i16) -> Region {
    let mut r = mac.rect(at);
    r.inset(w, h);
    shapes::oval(r)
}

fn rgn_shape(mac: &Mac, at: u32) -> Region {
    mac.region(at)
}

fn rgn_inner(mac: &Mac, at: u32, w: i16, h: i16) -> Region {
    mac.region(at).inset(w, h)
}

macro_rules! shape_traps {
    ($($name:ident: $verb:ident, $shape:ident, $inner:ident, $slot:ident, $doc:literal;)*) => {
        $(
            #[doc = $doc]
            pub fn $name(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
                act(mac, args, Verb::$verb, $shape, $inner, $slot)
            }
        )*
    };
}

shape_traps! {
    frame_rect: Frame, rect_shape, rect_inner, RECT_PROC, "`FrameRect(r)` (`$A8A1`).";
    paint_rect: Paint, rect_shape, rect_inner, RECT_PROC, "`PaintRect(r)` (`$A8A2`).";
    erase_rect: Erase, rect_shape, rect_inner, RECT_PROC, "`EraseRect(r)` (`$A8A3`).";
    invert_rect: Invert, rect_shape, rect_inner, RECT_PROC, "`InvertRect(r)` (`$A8A4`).";
    fill_rect: Fill, rect_shape, rect_inner, RECT_PROC, "`FillRect(r, pat)` (`$A8A5`).";
    frame_oval: Frame, oval_shape, oval_inner, OVAL_PROC, "`FrameOval(r)` (`$A8B7`).";
    paint_oval: Paint, oval_shape, oval_inner, OVAL_PROC, "`PaintOval(r)` (`$A8B8`).";
    erase_oval: Erase, oval_shape, oval_inner, OVAL_PROC, "`EraseOval(r)` (`$A8B9`).";
    invert_oval: Invert, oval_shape, oval_inner, OVAL_PROC, "`InvertOval(r)` (`$A8BA`).";
    fill_oval: Fill, oval_shape, oval_inner, OVAL_PROC, "`FillOval(r, pat)` (`$A8BB`).";
    frame_rgn: Frame, rgn_shape, rgn_inner, RGN_PROC, "`FrameRgn(rgn)` (`$A8D2`).";
    paint_rgn: Paint, rgn_shape, rgn_inner, RGN_PROC, "`PaintRgn(rgn)` (`$A8D3`).";
    erase_rgn: Erase, rgn_shape, rgn_inner, RGN_PROC, "`EraseRgn(rgn)` (`$A8D4`).";
    invert_rgn: Invert, rgn_shape, rgn_inner, RGN_PROC, "`InvertRgn(rgn)` (`$A8D5`).";
    fill_rgn: Fill, rgn_shape, rgn_inner, RGN_PROC, "`FillRgn(rgn, pat)` (`$A8D6`).";
}

/// `SetPortBits(bm)` (`$A875`): the port's bitmap.
pub fn set_port_bits(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let bits = args.long(mac);
    let port = mac.the_port();
    let bytes = mac.bytes(bits, 14);
    mac.set_bytes(port + PORT_BITS, &bytes);
    Ok(Answer::Nothing)
}

/// `PortSize(width, height)` (`$A876`): `portRect`'s bottom right.
pub fn port_size(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (w, h) = (args.signed(mac), args.signed(mac));
    let port = mac.the_port();
    let mut r = mac.rect(port + PORT_RECT);
    r.right = r.left.wrapping_add(w);
    r.bottom = r.top.wrapping_add(h);
    mac.set_rect(port + PORT_RECT, r);
    Ok(Answer::Nothing)
}

/// A point in the current port: global to local, or back.
fn convert(mac: &mut Mac, args: &mut Args, to_local: bool) {
    let at = args.long(mac);
    let bounds = mac.rect(mac.the_port() + PORT_BITS + 6);
    let sign = if to_local { 1 } else { -1 };
    let v = (mac.word(at) as i16).wrapping_add(sign * bounds.top);
    let h = (mac.word(at + 2) as i16).wrapping_add(sign * bounds.left);
    mac.set_word(at, v as u16);
    mac.set_word(at + 2, h as u16);
}

/// `GlobalToLocal(VAR pt)` (`$A871`): by the port's bitmap's bounds.
#[allow(clippy::unnecessary_wraps)]
pub fn global_to_local(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    convert(mac, args, true);
    Ok(Answer::Nothing)
}

/// `LocalToGlobal(VAR pt)` (`$A870`).
#[allow(clippy::unnecessary_wraps)]
pub fn local_to_global(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    convert(mac, args, false);
    Ok(Answer::Nothing)
}

/// `SetOrigin(h, v)` (`$A878`): `portRect`'s top left made (h, v), the
/// bitmap's bounds and `visRgn` moved with it, so the same pixels have new
/// coordinates.
pub fn set_origin(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (h, v) = (args.signed(mac), args.signed(mac));
    let port = mac.the_port();
    let rect = mac.rect(port + PORT_RECT);
    let (dh, dv) = (h.wrapping_sub(rect.left), v.wrapping_sub(rect.top));
    for at in [port + PORT_RECT, port + PORT_BITS + 6] {
        let mut r = mac.rect(at);
        r.offset(dh, dv);
        mac.set_rect(at, r);
    }
    let vis = mac.long(port + VIS_RGN);
    let moved = mac.region(vis).offset(dh, dv);
    mac.write_region(vis, &moved);
    Ok(Answer::Nothing)
}

/// `ClipRect(r)` (`$A87B`).
pub fn clip_rect(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let r = mac.rect(args.long(mac));
    let clip = mac.long(mac.the_port() + CLIP_RGN);
    mac.write_region(clip, &Region::rect(r));
    Ok(Answer::Nothing)
}

/// `SetClip(rgn)` (`$A879`): the port's clip region made a copy of `rgn`.
pub fn set_clip(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let rgn = mac.region(args.long(mac));
    let clip = mac.long(mac.the_port() + CLIP_RGN);
    mac.write_region(clip, &rgn);
    Ok(Answer::Nothing)
}

/// `GetClip(rgn)` (`$A87A`): `rgn` made a copy of the port's clip region.
pub fn get_clip(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let rgn = args.long(mac);
    let clip = mac.region(mac.long(mac.the_port() + CLIP_RGN));
    mac.write_region(rgn, &clip);
    Ok(Answer::Nothing)
}

/// `BackPat(pat)` (`$A87C`): the port's background pattern.
pub fn back_pat(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let pattern = mac.bytes(args.long(mac), 8);
    let port = mac.the_port();
    mac.set_bytes(port + BK_PAT, &pattern);
    Ok(Answer::Nothing)
}

/// `ForeColor(color)` (`$A862`): the port's `fgColor`, one of the eight
/// classic colours.
pub fn fore_color(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let color = args.long(mac);
    let port = mac.the_port();
    mac.set_long(port + 80, color);
    Ok(Answer::Nothing)
}

/// `BackColor(color)` (`$A863`): the port's `bkColor`.
pub fn back_color(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let color = args.long(mac);
    let port = mac.the_port();
    mac.set_long(port + 84, color);
    Ok(Answer::Nothing)
}

/// The pen's state, as a `PenState` holds it: `pnLoc`, `pnSize`, `pnMode`,
/// `pnPat` -- the port's fields from `pnLoc` on, as they lie.
const PEN_STATE: u32 = 18;

/// `GetPenState(VAR pnState)` (`$A898`).
pub fn get_pen_state(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let to = args.long(mac);
    let state = mac.bytes(mac.the_port() + PN_LOC, PEN_STATE as usize);
    mac.set_bytes(to, &state);
    Ok(Answer::Nothing)
}

/// `SetPenState(pnState)` (`$A899`).
pub fn set_pen_state(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let from = args.long(mac);
    let state = mac.bytes(from, PEN_STATE as usize);
    let port = mac.the_port();
    mac.set_bytes(port + PN_LOC, &state);
    Ok(Answer::Nothing)
}

/// `PenSize(width, height)` (`$A89B`).
pub fn pen_size(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (w, h) = (args.word(mac), args.word(mac));
    let port = mac.the_port();
    mac.set_word(port + PN_SIZE, h);
    mac.set_word(port + PN_SIZE + 2, w);
    Ok(Answer::Nothing)
}

/// `PenMode(mode)` (`$A89C`).
pub fn pen_mode(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let mode = args.word(mac);
    let port = mac.the_port();
    mac.set_word(port + PN_MODE, mode);
    Ok(Answer::Nothing)
}

/// `PenPat(pat)` (`$A89D`).
pub fn pen_pat(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let pattern = mac.pattern(args.long(mac));
    let port = mac.the_port();
    mac.set_bytes(port + PN_PAT, &pattern);
    Ok(Answer::Nothing)
}

/// `PenNormal` (`$A89E`): 1 by 1, `patCopy`, black.
pub fn pen_normal(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    let port = mac.the_port();
    mac.set_long(port + PN_SIZE, 0x0001_0001);
    mac.set_word(port + PN_MODE, PAT_COPY);
    mac.set_bytes(port + PN_PAT, &[0xFF; 8]);
    Ok(Answer::Nothing)
}

/// `HidePen` (`$A896`).
pub fn hide_pen(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    let at = mac.the_port() + PN_VIS;
    let v = mac.word(at).wrapping_sub(1);
    mac.set_word(at, v);
    Ok(Answer::Nothing)
}

/// `ShowPen` (`$A897`).
pub fn show_pen(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    let at = mac.the_port() + PN_VIS;
    let v = mac.word(at).wrapping_add(1);
    mac.set_word(at, v);
    Ok(Answer::Nothing)
}

/// `GetPen(VAR pt)` (`$A89A`).
pub fn get_pen(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let var = args.long(mac);
    let loc = mac.long(mac.the_port() + PN_LOC);
    mac.set_long(var, loc);
    Ok(Answer::Nothing)
}

fn pen_location(mac: &Mac) -> (i16, i16) {
    let port = mac.the_port();
    (
        mac.word(port + PN_LOC + 2) as i16,
        mac.word(port + PN_LOC) as i16,
    )
}

fn set_pen_location(mac: &mut Mac, h: i16, v: i16) {
    let port = mac.the_port();
    mac.set_word(port + PN_LOC, v as u16);
    mac.set_word(port + PN_LOC + 2, h as u16);
}

/// `MoveTo(h, v)` (`$A893`).
pub fn move_to(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (h, v) = (args.signed(mac), args.signed(mac));
    set_pen_location(mac, h, v);
    Ok(Answer::Nothing)
}

/// `Move(dh, dv)` (`$A894`).
pub fn move_by(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (dh, dv) = (args.signed(mac), args.signed(mac));
    let (h, v) = pen_location(mac);
    set_pen_location(mac, h.wrapping_add(dh), v.wrapping_add(dv));
    Ok(Answer::Nothing)
}

// A Result, as the line traps end with it.
#[allow(clippy::unnecessary_wraps)]
fn line_to(mac: &mut Mac, h: i16, v: i16) -> Result<Answer, Stop> {
    let (h0, v0) = pen_location(mac);
    if let Some((h_poly, points)) = &mut mac.open_poly {
        // A polygon's next point, its first the pen's place [documented:
        // Inside Macintosh I-190]; nothing drawn.
        if points.is_empty() {
            points.push((h0, v0));
        }
        points.push((h, v));
        let (handle, points) = (*h_poly, points.clone());
        write_poly(mac, handle, &points);
        set_pen_location(mac, h, v);
        return Ok(Answer::Nothing);
    }
    if mac.open_region.is_some() {
        // Recorded, not drawn: the pen is hidden while a region is open.
        mac.open_lines.push((h0, v0, h, v));
        set_pen_location(mac, h, v);
        return Ok(Answer::Nothing);
    }
    let (w, ph) = mac.pen_size();
    let swept = shapes::line(h0, v0, h, v, w, ph);
    mac.paint_shape(&swept, false);
    set_pen_location(mac, h, v);
    Ok(Answer::Nothing)
}

/// `LineTo(h, v)` (`$A891`): the pen swept from where it is (`shapes::line`).
pub fn line_to_trap(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (h, v) = (args.signed(mac), args.signed(mac));
    line_to(mac, h, v)
}

/// `Line(dh, dv)` (`$A892`).
pub fn line_by(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (dh, dv) = (args.signed(mac), args.signed(mac));
    let (h, v) = pen_location(mac);
    line_to(mac, h.wrapping_add(dh), v.wrapping_add(dv))
}

// CopyBits.

/// A bitmap in guest memory: where its bits are, its row bytes, its bounds.
#[derive(Clone, Copy)]
struct Bits {
    base: u32,
    row_bytes: u32,
    bounds: Rect,
}

impl Mac {
    fn bits(&self, at: u32) -> Bits {
        Bits {
            base: self.long(at) & 0x00FF_FFFF,
            row_bytes: u32::from(self.word(at + 4) & 0x3FFF),
            bounds: self.rect(at + 6),
        }
    }

    /// A pixel of a bitmap, by its coordinates; `None` outside its bounds.
    fn pixel(&self, b: Bits, x: i16, y: i16) -> Option<bool> {
        let r = b.bounds;
        if x < r.left || x >= r.right || y < r.top || y >= r.bottom {
            return None;
        }
        let col = (i32::from(x) - i32::from(r.left)) as u32;
        let row = (i32::from(y) - i32::from(r.top)) as u32;
        let at = b.base + row * b.row_bytes + col / 8;
        Some(self.byte(at) & (0x80 >> (col & 7)) != 0)
    }

    /// A pixel by its address alone, as QuickDraw reads a source: past the
    /// bitmap's bottom or right, whatever memory is there.
    fn raw_pixel(&self, b: Bits, x: i32, y: i32) -> bool {
        let col = (x - i32::from(b.bounds.left)) as u32;
        let row = (y - i32::from(b.bounds.top)) as u32;
        let at = b
            .base
            .wrapping_add(row.wrapping_mul(b.row_bytes))
            .wrapping_add(col / 8);
        self.byte(at) & (0x80 >> (col & 7)) != 0
    }

    fn set_pixel(&mut self, b: Bits, x: i16, y: i16, on: bool) {
        let r = b.bounds;
        let col = (i32::from(x) - i32::from(r.left)) as u32;
        let row = (i32::from(y) - i32::from(r.top)) as u32;
        let at = b.base + row * b.row_bytes + col / 8;
        let bit = 0x80u8 >> (col & 7);
        let byte = self.byte(at);
        self.set_byte(at, if on { byte | bit } else { byte & !bit });
    }
}

/// Which source pixels each destination pixel along one axis takes, as
/// offsets into the source rectangle [measured: `stretch`, every width from
/// 1 to 64 of 32 columns and every height from 1 to 40 of 16 rows, each
/// source column and row carrying its own index].
///
/// QuickDraw works in 16.16, each ratio truncated.
///
/// - Shrinking, every source pixel lands on one destination pixel, and a
///   destination pixel is all that land on it OR'd -- black wins. A column
///   lands where its centre falls, `floor((s + 1/2) * dst/src)`; a row at
///   `round(s * dst/src)`, a half rounded down. A destination pixel nothing
///   lands on (none, so far) would take the last that did.
/// - Stretching, a destination pixel takes the source pixel its centre falls
///   in, `floor((d + 1/2) * src/dst)`.
///
/// - Columns stretched to exactly half again (a ratio of $AAAA) take a
///   table of their own: each four source pixels make six, as 0, 1, 1, 2,
///   3, 3 -- the ties of `(d + 1/2) * 2/3` rounded up, where the truncated
///   ratio would round them down [read out: the Plus ROM, `$40D584` and
///   its table at `$40D69E`; measured: `stretch` `cols` 48]. Rows take
///   the general rule.
pub(crate) fn stretch_map(src: i32, dst: i32, columns: bool) -> Vec<Vec<i32>> {
    if columns && 3 * src == 2 * dst {
        return (0..dst).map(|d| vec![(2 * d + 1) / 3]).collect();
    }
    if !columns {
        return stretch_rows(src, dst);
    }
    let (src64, dst64) = (i64::from(src), i64::from(dst));
    if dst < src {
        let r = (dst64 << 16) / src64;
        let mut sets = vec![Vec::new(); dst as usize];
        for s in 0..src64 {
            let d = if columns {
                ((2 * s + 1) * r) >> 17
            } else {
                (s * r + 0x7FFF) >> 16
            };
            sets[d.min(dst64 - 1) as usize].push(s as i32);
        }
        let mut last = 0;
        for set in &mut sets {
            match set.last() {
                Some(&l) => last = l,
                None => set.push(last),
            }
        }
        sets
    } else {
        let r = (src64 << 16) / dst64;
        (0..dst64)
            .map(|d| vec![(((2 * d + 1) * r) >> 17).min(src64 - 1) as i32])
            .collect()
    }
}

/// Rows, as the ROM steps them: an error term from minus half the source's
/// height; each source row read adds the destination's height, and further
/// rows are OR'd in while it is not above nought; the row made is written,
/// and written again while taking the source's height leaves it not below
/// nought [read out: the Plus ROM's `StretchBits`, $40D2D2 to $40D3A8;
/// measured: `stretch` `rows`, every height; `fonts` `draw`, Chicago 18 and
/// Monaco 10, where rounding the centres put a doubled row one off].
fn stretch_rows(src: i32, dst: i32) -> Vec<Vec<i32>> {
    let mut out: Vec<Vec<i32>> = Vec::new();
    let mut err = -(src >> 1);
    let mut s = 0;
    while s < src && (out.len() as i32) < dst {
        let mut row = vec![s];
        err += dst;
        s += 1;
        while err <= 0 && s < src {
            row.push(s);
            err += dst;
            s += 1;
        }
        out.push(row.clone());
        err -= src;
        while err >= 0 && (out.len() as i32) < dst {
            out.push(row.clone());
            err -= src;
        }
    }
    while (out.len() as i32) < dst {
        out.push(vec![src - 1]);
    }
    out
}

/// `CopyBits(srcBits, dstBits, srcRect, dstRect, mode, maskRgn)` (`$A8EC`):
/// the source rectangle's pixels into the destination rectangle, stretched
/// to it, by the mode.
///
/// The destination is clipped to its bitmap, to `maskRgn` if there is one,
/// and -- where it is the current port's bitmap -- to the port's `visRgn`
/// and `clipRgn`. Every source pixel is read before any is written, so a
/// copy within one bitmap that overlaps itself comes out whole. Stretching
/// and shrinking are `stretch_map`'s. The source is read by address, as
/// QuickDraw reads it: a source rectangle past its bitmap's bottom or right
/// reads the memory after it, and one above or left of it reads white
/// throughout -- its start reckoned unsigned, far past memory [measured:
/// `copybits` `edge`]. The modes are the eight source modes [measured].
pub fn copy_bits(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (src_at, dst_at) = (args.long(mac), args.long(mac));
    let (src_rect, dst_rect) = (mac.rect(args.long(mac)), mac.rect(args.long(mac)));
    let mode = args.word(mac);
    let mask = args.long(mac);
    mac.copy_bits_at(src_at, dst_at, src_rect, dst_rect, mode, mask);
    Ok(Answer::Nothing)
}

impl Mac {
    /// `CopyBits` of the bitmaps at `src_at` and `dst_at`: nothing, as all
    /// drawing, while the current port's pen is hidden [measured:
    /// `hidepen`].
    pub(crate) fn copy_bits_at(
        &mut self,
        src_at: u32,
        dst_at: u32,
        src_rect: Rect,
        dst_rect: Rect,
        mode: u16,
        mask: u32,
    ) {
        if !self.pen_visible() {
            return;
        }
        copy_bits_inner(self, src_at, dst_at, src_rect, dst_rect, mode, mask);
    }
}

#[allow(clippy::too_many_lines)]
fn copy_bits_inner(
    mac: &mut Mac,
    src_at: u32,
    dst_at: u32,
    src_rect: Rect,
    dst_rect: Rect,
    mode: u16,
    mask: u32,
) {
    let (src, dst) = (mac.bits(src_at), mac.bits(dst_at));
    if src_rect.is_empty() || dst_rect.is_empty() {
        return;
    }
    let mut clip = Region::rect(dst_rect).sect(&Region::rect(dst.bounds));
    if mask != 0 {
        clip = clip.sect(&mac.region(mask));
    }
    let port = mac.the_port();
    if port != 0 && mac.long(port + PORT_BITS) & 0x00FF_FFFF == dst.base {
        clip = clip
            .sect(&mac.region(mac.long(port + VIS_RGN)))
            .sect(&mac.region(mac.long(port + CLIP_RGN)));
    }
    let (sw, sh) = (
        i32::from(src_rect.right) - i32::from(src_rect.left),
        i32::from(src_rect.bottom) - i32::from(src_rect.top),
    );
    let (dw, dh) = (
        i32::from(dst_rect.right) - i32::from(dst_rect.left),
        i32::from(dst_rect.bottom) - i32::from(dst_rect.top),
    );
    // Read every source pixel the destination asks for, then write. A source
    // rectangle above or left of its bitmap reads white throughout; one past
    // its bottom or right reads on into the memory after it.
    let wrapped = src_rect.top < src.bounds.top || src_rect.left < src.bounds.left;
    let cols = stretch_map(sw, dw, true);
    let rows = stretch_map(sh, dh, false);
    let mut writes = Vec::new();
    for (top, bottom, spans) in clip.rows() {
        for y in top..bottom {
            let ys = &rows[(i32::from(y) - i32::from(dst_rect.top)) as usize];
            for span in spans.chunks(2) {
                for x in span[0]..span[1] {
                    let xs = &cols[(i32::from(x) - i32::from(dst_rect.left)) as usize];
                    let mut on = false;
                    if !wrapped {
                        for &sy in ys {
                            for &sx in xs {
                                on |= mac.raw_pixel(
                                    src,
                                    i32::from(src_rect.left) + sx,
                                    i32::from(src_rect.top) + sy,
                                );
                            }
                        }
                    }
                    writes.push((x, y, on));
                }
            }
        }
    }
    // The mode's low four bits: a pattern mode (8 to 15) as though the
    // pattern were black, the source not read [measured: `copymodes`,
    // each mode 0 to 127 as its low four bits are].
    let pattern = mode & 8 != 0;
    for (x, y, s) in writes {
        let d = mac.pixel(dst, x, y).unwrap_or(false);
        let s = if pattern { true } else { s };
        let on = match mode & 7 {
            0 => s,
            1 => d || s,
            2 => d != s,
            3 => d && !s,
            4 => !s,
            5 => d || !s,
            6 => d == s,
            _ => d && s,
        };
        mac.set_pixel(dst, x, y, on);
    }
}

/// `ScrollRect(r, dh, dv, updateRgn)` (`$A8EF`): the pixels of `r` that
/// are inside the port's `visRgn` and `clipRgn` moved by (dh, dv) -- those
/// moved past them lost, those moved in from outside them not taken --
/// and what they leave behind in it erased with the background pattern,
/// that left-behind area `updateRgn` [documented: Inside Macintosh I-187;
/// measured: `closescroll`, every case; moved by nothing, `updateRgn`
/// empty]. A hidden pen moves and erases nothing, as all drawing.
pub fn scroll_rect(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let r = mac.rect(args.long(mac));
    let dh = args.signed(mac);
    let dv = args.signed(mac);
    let update_at = args.long(mac);
    let port = mac.the_port();
    let bits = mac.bits(port + PORT_BITS);
    let src = Region::rect(r)
        .sect(&Region::rect(bits.bounds))
        .sect(&mac.region(mac.long(port + VIS_RGN)))
        .sect(&mac.region(mac.long(port + CLIP_RGN)));
    let (dst, update) = if dh == 0 && dv == 0 {
        (Region::empty(), Region::empty())
    } else {
        let dst = src.offset(dh, dv).sect(&src);
        let update = src.diff(&dst);
        (dst, update)
    };
    if mac.pen_visible() {
        let mut writes = Vec::new();
        for (top, bottom, spans) in dst.rows() {
            for y in top..bottom {
                for span in spans.chunks(2) {
                    for x in span[0]..span[1] {
                        let on = mac.pixel(bits, x - dh, y - dv).unwrap_or(false);
                        writes.push((x, y, on));
                    }
                }
            }
        }
        for (x, y, on) in writes {
            mac.set_pixel(bits, x, y, on);
        }
        mac.erase(&update);
    }
    if update_at != 0 {
        mac.write_region(update_at, &update);
    }
    Ok(Answer::Nothing)
}

/// `SetPt(VAR pt, h, v)` (`$A880`).
pub fn set_pt(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let at = args.long(mac);
    let h = args.word(mac);
    let v = args.word(mac);
    mac.set_word(at, v);
    mac.set_word(at + 2, h);
    Ok(Answer::Nothing)
}

/// `AddPt(src, VAR dst)` (`$A87E`) and `SubPt` (`$A87F`): `dst` plus or
/// less `src`, coordinate by coordinate.
fn add_sub_pt(mac: &mut Mac, args: &mut Args, sign: i16) {
    let src = args.long(mac);
    let at = args.long(mac);
    let (sv, sh) = ((src >> 16) as i16, src as i16);
    let (dv, dh) = (mac.word(at) as i16, mac.word(at + 2) as i16);
    mac.set_word(at, dv.wrapping_add(sign.wrapping_mul(sv)) as u16);
    mac.set_word(at + 2, dh.wrapping_add(sign.wrapping_mul(sh)) as u16);
}

/// `AddPt(src, VAR dst)` (`$A87E`).
pub fn add_pt(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    add_sub_pt(mac, args, 1);
    Ok(Answer::Nothing)
}

/// `SubPt(src, VAR dst)` (`$A87F`).
pub fn sub_pt(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    add_sub_pt(mac, args, -1);
    Ok(Answer::Nothing)
}

/// `EqualPt(pt1, pt2): Boolean` (`$A881`).
pub fn equal_pt(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let a = args.long(mac);
    let b = args.long(mac);
    Ok(Answer::Boolean(a == b))
}

/// A coordinate mapped from `from`'s span to `to`'s, as `MapPt` maps it:
/// its offset in the first scaled by the ratio of their lengths, the
/// fraction truncated [documented: Inside Macintosh I-196].
fn map_coord(x: i16, from: (i16, i16), to: (i16, i16)) -> i16 {
    let (fl, fw) = (i32::from(from.0), i32::from(from.1) - i32::from(from.0));
    let (tl, tw) = (i32::from(to.0), i32::from(to.1) - i32::from(to.0));
    if fw == 0 {
        return to.0;
    }
    (tl + (i32::from(x) - fl) * tw / fw) as i16
}

fn mappers(src: Rect, dst: Rect) -> (impl Fn(i16) -> i16, impl Fn(i16) -> i16) {
    (
        move |x| map_coord(x, (src.left, src.right), (dst.left, dst.right)),
        move |y| map_coord(y, (src.top, src.bottom), (dst.top, dst.bottom)),
    )
}

/// `MapPt(VAR pt, srcRect, dstRect)` (`$A8F9`).
pub fn map_pt(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let at = args.long(mac);
    let (src, dst) = (mac.rect(args.long(mac)), mac.rect(args.long(mac)));
    let (h, v) = mappers(src, dst);
    let (pv, ph) = (mac.word(at) as i16, mac.word(at + 2) as i16);
    mac.set_word(at, v(pv) as u16);
    mac.set_word(at + 2, h(ph) as u16);
    Ok(Answer::Nothing)
}

/// `MapRect(VAR r, srcRect, dstRect)` (`$A8FA`): its corners mapped.
pub fn map_rect(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let at = args.long(mac);
    let (src, dst) = (mac.rect(args.long(mac)), mac.rect(args.long(mac)));
    let (h, v) = mappers(src, dst);
    let r = mac.rect(at);
    mac.set_rect(
        at,
        Rect {
            top: v(r.top),
            left: h(r.left),
            bottom: v(r.bottom),
            right: h(r.right),
        },
    );
    Ok(Answer::Nothing)
}

/// `MapRgn(rgn, srcRect, dstRect)` (`$A8FB`): every boundary mapped.
pub fn map_rgn(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let rgn = args.long(mac);
    let (src, dst) = (mac.rect(args.long(mac)), mac.rect(args.long(mac)));
    let (h, v) = mappers(src, dst);
    let mapped = mac.region(rgn).map(h, v);
    mac.write_region(rgn, &mapped);
    Ok(Answer::Nothing)
}

/// `MovePortTo(leftGlobal, topGlobal)` (`$A877`): the current port's
/// rectangle placed there on its bitmap -- `portBits.bounds` moved so that
/// the rectangle's top left falls at that global point [documented: Inside
/// Macintosh I-166].
pub fn move_port_to(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let left = args.signed(mac);
    let top = args.signed(mac);
    let port = mac.the_port();
    let r = mac.rect(port + PORT_RECT);
    let mut b = mac.rect(port + PORT_BITS + 6);
    let (w, h) = (b.right - b.left, b.bottom - b.top);
    b.left = r.left - left;
    b.top = r.top - top;
    b.right = b.left + w;
    b.bottom = b.top + h;
    mac.set_rect(port + PORT_BITS + 6, b);
    Ok(Answer::Nothing)
}

/// `Random: INTEGER` (`$A861`): `randSeed` taken on -- times 16807, modulo
/// 2^31 - 1, the seed read unsigned -- and its low word the answer
/// [measured: `random`, seven seeds twenty numbers each: Park and Miller's
/// generator, a seed of -1 the same as 1, of 0 nought for ever].
pub fn random(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    let globals = mac.long(mac.cpu.registers.a[5]);
    let at = globals.wrapping_sub(RAND_SEED);
    let seed = (u64::from(mac.long(at)) * 16807 % 0x7FFF_FFFF) as u32;
    mac.set_long(at, seed);
    Ok(Answer::Word(seed as u16))
}

/// `CopyMask(srcBits, maskBits, dstBits, srcRect, maskRect, dstRect)`
/// (`$A817`): the source's pixels copied where the mask's are black, the
/// destination's kept where they are white -- the three rectangles the
/// same size, no stretching -- clipped to the destination's bitmap and,
/// where it is the current port's, its visible and clip regions
/// [documented: Inside Macintosh IV-24].
pub fn copy_mask(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (src_at, mask_at, dst_at) = (args.long(mac), args.long(mac), args.long(mac));
    let (sr, mr, dr) = (
        mac.rect(args.long(mac)),
        mac.rect(args.long(mac)),
        mac.rect(args.long(mac)),
    );
    let (src, mask, dst) = (mac.bits(src_at), mac.bits(mask_at), mac.bits(dst_at));
    let port = mac.the_port();
    let mut clip = Region::rect(dr).sect(&Region::rect(dst.bounds));
    if port != 0 && mac.long(port + PORT_BITS) & 0x00FF_FFFF == dst.base {
        clip = clip
            .sect(&mac.region(mac.long(port + VIS_RGN)))
            .sect(&mac.region(mac.long(port + CLIP_RGN)));
    }
    let (w, h) = (dr.right - dr.left, dr.bottom - dr.top);
    for dy in 0..h {
        for dx in 0..w {
            let (x, y) = (dr.left + dx, dr.top + dy);
            if !clip.contains(Point { v: y, h: x }) {
                continue;
            }
            if mac.pixel(mask, mr.left + dx, mr.top + dy) != Some(true) {
                continue;
            }
            let on = mac.pixel(src, sr.left + dx, sr.top + dy).unwrap_or(false);
            mac.set_pixel(dst, x, y, on);
        }
    }
    Ok(Answer::Nothing)
}

/// A polygon's record written: `polySize`, `polyBBox` (its points' extent,
/// right and bottom the largest), then its points, each `(v, h)`
/// [documented: Inside Macintosh I-159].
fn write_poly(mac: &mut Mac, h: u32, points: &[(i16, i16)]) {
    let size = 10 + 4 * points.len() as u32;
    mac.resize_handle(h, size);
    let p = mac.deref(h);
    mac.set_word(p, size as u16);
    let bbox = if points.is_empty() {
        Rect::EMPTY
    } else {
        Rect::new(
            points.iter().map(|q| q.0).min().unwrap_or(0),
            points.iter().map(|q| q.1).min().unwrap_or(0),
            points.iter().map(|q| q.0).max().unwrap_or(0),
            points.iter().map(|q| q.1).max().unwrap_or(0),
        )
    };
    mac.set_rect(p + 2, bbox);
    for (i, &(ph, pv)) in points.iter().enumerate() {
        let at = p + 10 + 4 * i as u32;
        mac.set_word(at, pv as u16);
        mac.set_word(at + 2, ph as u16);
    }
}

/// A polygon's points, each `(h, v)`.
fn poly_points(mac: &Mac, h: u32) -> Vec<(i16, i16)> {
    let p = mac.deref(h);
    let n = (u32::from(mac.word(p)).saturating_sub(10)) / 4;
    (0..n)
        .map(|i| {
            let at = p + 10 + 4 * i;
            (mac.word(at + 2) as i16, mac.word(at) as i16)
        })
        .collect()
}

/// `OpenPoly: PolyHandle` (`$A8CB`): a polygon begun; the lines drawn until
/// `ClosePoly` are its edges, not drawn.
pub fn open_poly(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    let h = mac
        .new_handle_of(10, true)
        .ok_or_else(|| Stop::Unsupported("OpenPoly: no room".into()))?;
    write_poly(mac, h, &[]);
    mac.open_poly = Some((h, Vec::new()));
    Ok(Answer::Long(h))
}

/// `ClosePoly` (`$A8CC`): the polygon ended.
pub fn close_poly(mac: &mut Mac, _args: &mut Args) -> Result<Answer, Stop> {
    if let Some((h, points)) = mac.open_poly.take() {
        write_poly(mac, h, &points);
    }
    Ok(Answer::Nothing)
}

/// `KillPoly(poly)` (`$A8CD`).
pub fn kill_poly(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    mac.dispose_handle_of(h);
    Ok(Answer::Nothing)
}

/// `OffsetPoly(poly, dh, dv)` (`$A8CE`).
pub fn offset_poly(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let h = args.long(mac);
    let (dh, dv) = (args.signed(mac), args.signed(mac));
    let points: Vec<(i16, i16)> = poly_points(mac, h)
        .into_iter()
        .map(|(ph, pv)| (ph.wrapping_add(dh), pv.wrapping_add(dv)))
        .collect();
    write_poly(mac, h, &points);
    Ok(Answer::Nothing)
}

/// A polygon's region: its edges, closed if its last point is not its
/// first, made a region as lines drawn into an open region make one
/// (`shapes::lines_region`) [inferred: QuickDraw fills a polygon by the
/// region its edges make; `rgnlines`].
fn poly_region(mac: &Mac, h: u32) -> Region {
    let mut points = poly_points(mac, h);
    if let (Some(&first), Some(&last)) = (points.first(), points.last())
        && first != last
    {
        points.push(first);
    }
    let lines: Vec<(i16, i16, i16, i16)> = points
        .windows(2)
        .map(|w| (w[0].0, w[0].1, w[1].0, w[1].1))
        .collect();
    shapes::lines_region(&lines)
}

/// A polygon acted on: framed by its lines drawn with the pen, the pen put
/// back after; or its region painted, erased, inverted or filled.
fn act_poly(mac: &mut Mac, args: &mut Args, verb: Verb) -> Result<Answer, Stop> {
    let h = args.long(mac);
    let pattern = if matches!(verb, Verb::Fill) {
        args.long(mac)
    } else {
        0
    };
    if matches!(verb, Verb::Frame) {
        let points = poly_points(mac, h);
        let saved = pen_location(mac);
        if let Some(&(ph, pv)) = points.first() {
            set_pen_location(mac, ph, pv);
            for &(ph, pv) in &points[1..] {
                line_to(mac, ph, pv)?;
            }
        }
        set_pen_location(mac, saved.0, saved.1);
        return Ok(Answer::Nothing);
    }
    let region = poly_region(mac, h);
    act_on(mac, verb, &region, &Region::empty(), pattern, true);
    Ok(Answer::Nothing)
}

/// `FramePoly(poly)` (`$A8C6`).
pub fn frame_poly(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    act_poly(mac, args, Verb::Frame)
}

/// `PaintPoly(poly)` (`$A8C7`).
pub fn paint_poly(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    act_poly(mac, args, Verb::Paint)
}

/// `ErasePoly(poly)` (`$A8C8`).
pub fn erase_poly(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    act_poly(mac, args, Verb::Erase)
}

/// `InvertPoly(poly)` (`$A8C9`).
pub fn invert_poly(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    act_poly(mac, args, Verb::Invert)
}

/// `FillPoly(poly, pat)` (`$A8CA`).
pub fn fill_poly(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    act_poly(mac, args, Verb::Fill)
}

/// The pixels white paint reaches, poured in at `seeds`, spreading to each
/// white pixel above, below, left or right of one it reached: the source's
/// bits, `rows` rows of `words` words, `row_bytes` apart.
fn pour(
    mac: &Mac,
    src: u32,
    row_bytes: u32,
    rows: usize,
    words: usize,
    seeds: &[(usize, usize)],
) -> Vec<bool> {
    let w = 16 * words;
    let black = |x: usize, y: usize| {
        let byte = mac.byte(src + y as u32 * row_bytes + (x / 8) as u32);
        byte & (0x80 >> (x % 8)) != 0
    };
    let mut reached = vec![false; w * rows];
    let mut stack: Vec<(usize, usize)> = seeds
        .iter()
        .copied()
        .filter(|&(x, y)| x < w && y < rows)
        .collect();
    while let Some((x, y)) = stack.pop() {
        if reached[y * w + x] || black(x, y) {
            continue;
        }
        reached[y * w + x] = true;
        if x > 0 {
            stack.push((x - 1, y));
        }
        if x + 1 < w {
            stack.push((x + 1, y));
        }
        if y > 0 {
            stack.push((x, y - 1));
        }
        if y + 1 < rows {
            stack.push((x, y + 1));
        }
    }
    reached
}

/// A mask written: a pixel set where `set` says, `rows` rows of `words`
/// words, `row_bytes` apart.
fn write_mask(
    mac: &mut Mac,
    dst: u32,
    row_bytes: u32,
    rows: usize,
    words: usize,
    set: impl Fn(usize) -> bool,
) {
    let w = 16 * words;
    for y in 0..rows {
        let mut row = vec![0u8; 2 * words];
        for x in 0..w {
            if set(y * w + x) {
                row[x / 8] |= 0x80 >> (x % 8);
            }
        }
        mac.set_bytes(dst + y as u32 * row_bytes, &row);
    }
}

/// `CalcMask(srcPtr, dstPtr, srcRow, dstRow, height, words)` (`$A838`): the
/// mask of what paint poured in from every edge cannot reach -- the black
/// pixels and what they enclose [documented: Inside Macintosh IV-24; not
/// yet probed: paint spreading to the four neighbours].
pub fn calc_mask(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (src, dst) = (args.long(mac), args.long(mac));
    let (src_row, dst_row) = (u32::from(args.word(mac)), u32::from(args.word(mac)));
    let rows = usize::from(args.word(mac));
    let words = usize::from(args.word(mac));
    let w = 16 * words;
    let mut seeds = Vec::new();
    for x in 0..w {
        seeds.push((x, 0));
        seeds.push((x, rows.saturating_sub(1)));
    }
    for y in 0..rows {
        seeds.push((0, y));
        seeds.push((w.saturating_sub(1), y));
    }
    let reached = pour(mac, src, src_row, rows, words, &seeds);
    write_mask(mac, dst, dst_row, rows, words, |i| !reached[i]);
    Ok(Answer::Nothing)
}

/// `SeedFill(srcPtr, dstPtr, srcRow, dstRow, height, words, seedH, seedV)`
/// (`$A839`): the mask of where paint poured at the seed spreads
/// [documented: Inside Macintosh IV-24; not yet probed].
pub fn seed_fill(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let (src, dst) = (args.long(mac), args.long(mac));
    let (src_row, dst_row) = (u32::from(args.word(mac)), u32::from(args.word(mac)));
    let rows = usize::from(args.word(mac));
    let words = usize::from(args.word(mac));
    let (h, v) = (args.signed(mac), args.signed(mac));
    let seeds = [(h.max(0) as usize, v.max(0) as usize)];
    let reached = pour(mac, src, src_row, rows, words, &seeds);
    write_mask(mac, dst, dst_row, rows, words, |i| reached[i]);
    Ok(Answer::Nothing)
}

/// `StdBits(srcBits, srcRect, dstRect, mode, maskRgn)` (`$A8EB`):
/// QuickDraw's own copy into the current port, which `CopyBits` calls
/// [documented: Inside Macintosh I-198] -- `CopyBits` to the port's bits.
pub fn std_bits(mac: &mut Mac, args: &mut Args) -> Result<Answer, Stop> {
    let src_at = args.long(mac);
    let src_rect = mac.rect(args.long(mac));
    let dst_rect = mac.rect(args.long(mac));
    let mode = args.word(mac);
    let mask = args.long(mac);
    let port = mac.the_port();
    mac.copy_bits_at(src_at, port + PORT_BITS, src_rect, dst_rect, mode, mask);
    Ok(Answer::Nothing)
}
