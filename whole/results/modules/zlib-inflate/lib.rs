#![crate_type = "cdylib"]
#![allow(non_camel_case_types, non_snake_case)]

// Rust port of the zlib inflate algorithms, by Mark Adler.
// Copyright (C) 1995-2026 Mark Adler.
//
// This software is provided 'as-is', without any express or implied
// warranty. In no event will the authors be held liable for any damages
// arising from the use of this software.
//
// Permission is granted to anyone to use this software for any purpose,
// including commercial applications, and to alter it and redistribute it
// freely, subject to the following restrictions:
//
// 1. The origin of this software must not be misrepresented; you must not
//    claim that you wrote the original software. If you use this software
//    in a product, an acknowledgment in the product documentation would be
//    appreciated but is not required.
// 2. Altered source versions must be plainly marked as such, and must not be
//    misrepresented as being the original software.
// 3. This notice may not be removed or altered from any source distribution.

use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};
use std::mem::size_of;
use std::ptr::{self, null_mut};
use std::sync::OnceLock;

type Alloc = unsafe extern "C" fn(*mut c_void, c_uint, c_uint) -> *mut c_void;
type Free = unsafe extern "C" fn(*mut c_void, *mut c_void);
pub type in_func = Option<unsafe extern "C" fn(*mut c_void, *mut *mut u8) -> c_uint>;
pub type out_func = Option<unsafe extern "C" fn(*mut c_void, *mut u8, c_uint) -> c_int>;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct z_stream {
    pub next_in: *mut u8,
    pub avail_in: c_uint,
    pub total_in: c_ulong,
    pub next_out: *mut u8,
    pub avail_out: c_uint,
    pub total_out: c_ulong,
    pub msg: *mut c_char,
    pub state: *mut inflate_state,
    pub zalloc: Option<Alloc>,
    pub zfree: Option<Free>,
    pub opaque: *mut c_void,
    pub data_type: c_int,
    pub adler: c_ulong,
    pub reserved: c_ulong,
}

#[repr(C)]
pub struct gz_header {
    pub text: c_int,
    pub time: c_ulong,
    pub xflags: c_int,
    pub os: c_int,
    pub extra: *mut u8,
    pub extra_len: c_uint,
    pub extra_max: c_uint,
    pub name: *mut u8,
    pub name_max: c_uint,
    pub comment: *mut u8,
    pub comm_max: c_uint,
    pub hcrc: c_int,
    pub done: c_int,
}

const OK: c_int = 0;
const STREAM_END: c_int = 1;
const NEED_DICT: c_int = 2;
const STREAM_ERROR: c_int = -2;
const DATA_ERROR: c_int = -3;
const MEM_ERROR: c_int = -4;
const BUF_ERROR: c_int = -5;
const VERSION_ERROR: c_int = -6;
const FINISH: c_int = 4;
const BLOCK: c_int = 5;
const TREES: c_int = 6;

const HEAD: c_int = 16180;
const FLAGS: c_int = HEAD + 1;
const TIME: c_int = HEAD + 2;
const OS: c_int = HEAD + 3;
const EXLEN: c_int = HEAD + 4;
const EXTRA: c_int = HEAD + 5;
const NAME: c_int = HEAD + 6;
const COMMENT: c_int = HEAD + 7;
const HCRC: c_int = HEAD + 8;
const DICTID: c_int = HEAD + 9;
const DICT: c_int = HEAD + 10;
const TYPE: c_int = HEAD + 11;
const TYPEDO: c_int = HEAD + 12;
const STORED: c_int = HEAD + 13;
const COPY_: c_int = HEAD + 14;
const COPY: c_int = HEAD + 15;
const TABLE: c_int = HEAD + 16;
const LENLENS: c_int = HEAD + 17;
const CODELENS: c_int = HEAD + 18;
const LEN_: c_int = HEAD + 19;
const LEN: c_int = HEAD + 20;
const LENEXT: c_int = HEAD + 21;
const DIST: c_int = HEAD + 22;
const DISTEXT: c_int = HEAD + 23;
const MATCH: c_int = HEAD + 24;
const LIT: c_int = HEAD + 25;
const CHECK: c_int = HEAD + 26;
const LENGTH: c_int = HEAD + 27;
const DONE: c_int = HEAD + 28;
const BAD: c_int = HEAD + 29;
const MEM: c_int = HEAD + 30;
const SYNC: c_int = HEAD + 31;

#[repr(C)]
#[derive(Clone, Copy)]
struct Code {
    op: u8,
    bits: u8,
    val: u16,
}

const ZERO: Code = Code { op: 0, bits: 0, val: 0 };
const INVALID: Code = Code { op: 64, bits: 1, val: 0 };
const ENOUGH_LENS: usize = 1332;
const ENOUGH_DISTS: usize = 400;

#[repr(C)]
pub struct inflate_state {
    strm: *mut z_stream,
    mode: c_int,
    last: c_int,
    wrap: c_int,
    reqwrap: c_int,
    havedict: c_int,
    flags: c_int,
    dmax: c_uint,
    check: c_ulong,
    total: c_ulong,
    head: *mut gz_header,
    reqbits: c_uint,
    wbits: c_uint,
    wsize: c_uint,
    whave: c_uint,
    wnext: c_uint,
    window: *mut u8,
    hold: c_ulong,
    bits: c_uint,
    length: c_uint,
    offset: c_uint,
    extra: c_uint,
    lencode: *const Code,
    distcode: *const Code,
    lenbits: c_uint,
    distbits: c_uint,
    ncode: c_uint,
    nlen: c_uint,
    ndist: c_uint,
    have: c_uint,
    next: *mut Code,
    lens: [u16; 320],
    work: [u16; 288],
    codes: [Code; ENOUGH_LENS + ENOUGH_DISTS],
    sane: c_int,
    back: c_int,
    was: c_uint,
}

impl inflate_state {
    #[inline]
    fn active_table(&self, table: *const Code) -> *const Code {
        let base = self.codes.as_ptr();
        let offset = table.addr().wrapping_sub(base.addr());
        if offset < size_of::<[Code; ENOUGH_LENS + ENOUGH_DISTS]>() {
            // Reborrow inline storage from the current state reference.
            base.wrapping_add(offset / size_of::<Code>())
        } else {
            table
        }
    }
}

mod checksums {
    use super::{c_uint, c_ulong};

    const fn crc_table() -> [u32; 256] {
        let mut table = [0; 256];
        let mut n = 0;
        while n < 256 {
            let mut c = n as u32;
            let mut k = 0;
            while k < 8 {
                c = (c >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(c & 1));
                k += 1;
            }
            table[n] = c;
            n += 1;
        }
        table
    }

    static CRC_TABLE: [u32; 256] = crc_table();

    #[no_mangle]
    pub unsafe extern "C" fn crc32(crc: c_ulong, buf: *const u8, len: c_uint) -> c_ulong {
        if buf.is_null() {
            return 0;
        }
        if len == 0 {
            return crc;
        }
        let mut c = !(crc as u32);
        for i in 0..len as usize {
            c = (c >> 8) ^ CRC_TABLE[((c as u8) ^ *buf.add(i)) as usize];
        }
        (!c) as c_ulong
    }

    #[no_mangle]
    pub unsafe extern "C" fn adler32(adler: c_ulong, buf: *const u8, len: c_uint) -> c_ulong {
        if buf.is_null() {
            return 1;
        }
        const BASE: u32 = 65521;
        let mut a = adler as u32 & 0xffff;
        let mut b = (adler as u32) >> 16;
        let mut i = 0;
        while i < len as usize {
            let n = (len as usize - i).min(5552);
            for j in 0..n {
                a += *buf.add(i + j) as u32;
                b += a;
            }
            a %= BASE;
            b %= BASE;
            i += n;
        }
        if len == 0 {
            a %= BASE;
            b %= BASE;
        }
        ((b << 16) | a) as c_ulong
    }
}

mod allocation {
    use super::{c_uint, c_void, null_mut};
    use std::alloc::{alloc_zeroed, dealloc, Layout};

    // The prefix stores the allocation size without requiring a C allocator.
    const ALIGN: usize = std::mem::align_of::<u128>();

    #[no_mangle]
    pub unsafe extern "C" fn zcalloc(
        _: *mut c_void,
        items: c_uint,
        size: c_uint,
    ) -> *mut c_void {
        let Some(bytes) = (items as usize)
            .checked_mul(size as usize)
            .and_then(|n| n.max(1).checked_add(ALIGN))
        else {
            return null_mut();
        };
        let Ok(layout) = Layout::from_size_align(bytes, ALIGN) else {
            return null_mut();
        };
        let base = alloc_zeroed(layout);
        if base.is_null() {
            return null_mut();
        }
        base.cast::<usize>().write(bytes);
        base.add(ALIGN).cast()
    }

    #[no_mangle]
    pub unsafe extern "C" fn zcfree(_: *mut c_void, address: *mut c_void) {
        if !address.is_null() {
            let base = address.cast::<u8>().sub(ALIGN);
            let bytes = base.cast::<usize>().read();
            dealloc(base, Layout::from_size_align_unchecked(bytes, ALIGN));
        }
    }
}

pub use allocation::{zcalloc, zcfree};
pub use checksums::{adler32, crc32};

const CODES: u8 = 0;
const LENS: u8 = 1;
const DISTS: u8 = 2;

const LBASE: [u16; 31] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31,
    35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258, 0, 0,
];
const LEXT: [u8; 31] = [
    16, 16, 16, 16, 16, 16, 16, 16, 17, 17, 17, 17, 18, 18, 18, 18,
    19, 19, 19, 19, 20, 20, 20, 20, 21, 21, 21, 21, 16, 199, 192,
];
const DBASE: [u16; 32] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193,
    257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145,
    8193, 12289, 16385, 24577, 0, 0,
];
const DEXT: [u8; 32] = [
    16, 16, 16, 16, 17, 17, 18, 18, 19, 19, 20, 20, 21, 21, 22, 22,
    23, 23, 24, 24, 25, 25, 26, 26, 27, 27, 28, 28, 29, 29, 64, 64,
];

fn inflate_table(
    kind: u8,
    lens: &[u16],
    table: &mut [Code],
    bits: &mut c_uint,
    work: &mut [u16],
) -> Result<usize, ()> {
    let mut count = [0usize; 16];
    let mut offs = [0usize; 16];
    for &len in lens {
        count[len as usize] += 1;
    }
    let max = (1..=15).rev().find(|&n| count[n] != 0).unwrap_or(0);
    if max == 0 {
        table[..2].fill(INVALID);
        *bits = 1;
        return Ok(2);
    }
    let min = (1..=max).find(|&n| count[n] != 0).unwrap();
    let root = (*bits as usize).clamp(min, max);
    let mut left = 1i32;
    for &n in &count[1..] {
        left = (left << 1) - n as i32;
        if left < 0 {
            return Err(());
        }
    }
    if left > 0 && (kind == CODES || max != 1) {
        return Err(());
    }
    for len in 1..15 {
        offs[len + 1] = offs[len] + count[len];
    }
    for (sym, &len) in lens.iter().enumerate() {
        let len = len as usize;
        if len != 0 {
            work[offs[len]] = sym as u16;
            offs[len] += 1;
        }
    }

    let limit = match kind {
        LENS => ENOUGH_LENS,
        DISTS => ENOUGH_DISTS,
        _ => table.len(),
    }.min(table.len());
    let mut huff = 0usize;
    let mut sym = 0;
    let mut len = min;
    let mut next = 0;
    let mut curr = root;
    let mut drop = 0;
    let mut low = usize::MAX;
    let mut used = 1 << root;
    let mask = used - 1;
    if used > limit {
        return Err(());
    }
    loop {
        let symbol = work[sym] as usize;
        let (op, val) = match kind {
            CODES => (0, symbol as u16),
            LENS if symbol < 256 => (0, symbol as u16),
            LENS if symbol == 256 => (96, 0),
            LENS => (LEXT[symbol - 257], LBASE[symbol - 257]),
            _ => (DEXT[symbol], DBASE[symbol]),
        };
        let here = Code { op, bits: (len - drop) as u8, val };
        let step = 1 << (len - drop);
        let span = 1 << curr;
        let mut fill = span;
        loop {
            fill -= step;
            table[next + (huff >> drop) + fill] = here;
            if fill == 0 {
                break;
            }
        }

        let mut incr = 1 << (len - 1);
        while huff & incr != 0 {
            incr >>= 1;
        }
        huff = if incr == 0 { 0 } else { (huff & (incr - 1)) + incr };
        sym += 1;
        count[len] -= 1;
        if count[len] == 0 {
            if len == max {
                break;
            }
            len = lens[work[sym] as usize] as usize;
        }
        if len > root && huff & mask != low {
            drop = root;
            next += span;
            curr = len - drop;
            left = 1 << curr;
            while curr + drop < max {
                left -= count[curr + drop] as i32;
                if left <= 0 {
                    break;
                }
                curr += 1;
                left <<= 1;
            }
            used += 1 << curr;
            if used > limit {
                return Err(());
            }
            low = huff & mask;
            table[low] = Code { op: curr as u8, bits: root as u8, val: next as u16 };
        }
    }
    if huff != 0 {
        table[next + huff] = Code { bits: (len - drop) as u8, ..INVALID };
    }
    *bits = root as c_uint;
    Ok(used)
}

fn inflate_fixed(s: &mut inflate_state) {
    static FIXED: OnceLock<([Code; 512], [Code; 32])> = OnceLock::new();
    let (lit, dist) = FIXED.get_or_init(|| {
        let mut lens = [8; 288];
        lens[144..256].fill(9);
        lens[256..280].fill(7);
        let mut work = [0; 288];
        let mut lit = [ZERO; 512];
        let mut dist = [ZERO; 32];
        inflate_table(LENS, &lens, &mut lit, &mut 9, &mut work).unwrap();
        inflate_table(DISTS, &[5; 32], &mut dist, &mut 5, &mut work).unwrap();
        for code in &mut lit {
            if code.op & 64 != 0 && code.op & 32 == 0 {
                code.op = 64;
            }
        }
        (lit, dist)
    });
    s.lencode = lit.as_ptr();
    s.distcode = dist.as_ptr();
    s.lenbits = 9;
    s.distbits = 5;
}

unsafe fn state(z: *mut z_stream) -> *mut inflate_state {
    if z.is_null() || (*z).zalloc.is_none() || (*z).zfree.is_none() {
        return null_mut();
    }
    let s = (*z).state;
    if s.is_null() || (*s).strm != z || !(HEAD..=SYNC).contains(&(*s).mode) {
        return null_mut();
    }
    s
}

unsafe fn new_state(z: *mut z_stream) -> *mut inflate_state {
    (*z).msg = null_mut();
    if (*z).zalloc.is_none() {
        (*z).zalloc = Some(zcalloc);
        (*z).opaque = null_mut();
    }
    if (*z).zfree.is_none() {
        (*z).zfree = Some(zcfree);
    }
    let s = ((*z).zalloc.unwrap())((*z).opaque, 1, size_of::<inflate_state>() as c_uint)
        .cast::<inflate_state>();
    if !s.is_null() {
        s.write_bytes(0, 1);
        (*z).state = s;
    }
    s
}

unsafe fn free_window(z: *mut z_stream, s: *mut inflate_state) {
    if !(*s).window.is_null() {
        ((*z).zfree.unwrap())((*z).opaque, (*s).window.cast());
        (*s).window = null_mut();
    }
}

unsafe fn version_ok(version: *const c_char, stream_size: c_int) -> bool {
    !version.is_null() && *version == b'1' as c_char
        && stream_size == size_of::<z_stream>() as c_int
}

#[no_mangle]
pub unsafe extern "C" fn inflateResetKeep(z: *mut z_stream) -> c_int {
    let Some(s) = state(z).as_mut() else { return STREAM_ERROR };
    (*z).total_in = 0;
    (*z).total_out = 0;
    (*z).msg = null_mut();
    (*z).data_type = 0;
    if s.wrap != 0 {
        (*z).adler = (s.wrap & 1) as c_ulong;
    }
    s.total = 0;
    s.mode = HEAD;
    s.last = 0;
    s.havedict = 0;
    s.flags = -1;
    s.dmax = 32768;
    s.head = null_mut();
    s.hold = 0;
    s.bits = 0;
    s.next = s.codes.as_mut_ptr();
    s.lencode = s.next;
    s.distcode = s.next;
    s.sane = 1;
    s.back = -1;
    OK
}

#[no_mangle]
pub unsafe extern "C" fn inflateReset(z: *mut z_stream) -> c_int {
    let s = state(z);
    if s.is_null() {
        return STREAM_ERROR;
    }
    if (*s).wbits != (*s).reqbits {
        free_window(z, s);
        (*s).wbits = (*s).reqbits;
    }
    (*s).wrap = (*s).reqwrap;
    (*s).wsize = 0;
    (*s).whave = 0;
    (*s).wnext = 0;
    inflateResetKeep(z)
}

#[no_mangle]
pub unsafe extern "C" fn inflateReset2(z: *mut z_stream, mut window_bits: c_int) -> c_int {
    let s = state(z);
    if s.is_null() {
        return STREAM_ERROR;
    }
    let wrap = if window_bits < 0 {
        if window_bits < -15 {
            return STREAM_ERROR;
        }
        window_bits = -window_bits;
        0
    } else {
        let wrap = (window_bits >> 4) + 5;
        if window_bits < 48 {
            window_bits &= 15;
        }
        wrap
    };
    if window_bits != 0 && !(8..=15).contains(&window_bits) {
        return STREAM_ERROR;
    }
    let bits = window_bits as c_uint;
    if (*s).wbits != bits {
        free_window(z, s);
    }
    (*s).reqwrap = wrap;
    (*s).wrap = wrap;
    (*s).reqbits = bits;
    (*s).wbits = bits;
    inflateReset(z)
}

#[no_mangle]
pub unsafe extern "C" fn inflateInit2_(
    z: *mut z_stream,
    window_bits: c_int,
    version: *const c_char,
    stream_size: c_int,
) -> c_int {
    if !version_ok(version, stream_size) {
        return VERSION_ERROR;
    }
    if z.is_null() {
        return STREAM_ERROR;
    }
    let s = new_state(z);
    if s.is_null() {
        return MEM_ERROR;
    }
    (*s).strm = z;
    (*s).mode = HEAD;
    let ret = inflateReset2(z, window_bits);
    if ret != OK {
        ((*z).zfree.unwrap())((*z).opaque, s.cast());
        (*z).state = null_mut();
    }
    ret
}

#[no_mangle]
pub unsafe extern "C" fn inflateInit_(
    z: *mut z_stream,
    version: *const c_char,
    stream_size: c_int,
) -> c_int {
    inflateInit2_(z, 15, version, stream_size)
}

#[inline]
fn mask(n: c_uint) -> u64 {
    (1u64 << n) - 1
}

#[no_mangle]
pub unsafe extern "C" fn inflatePrime(z: *mut z_stream, bits: c_int, value: c_int) -> c_int {
    let Some(s) = state(z).as_mut() else { return STREAM_ERROR };
    if bits < 0 {
        s.hold = 0;
        s.bits = 0;
    } else if bits != 0 {
        if bits > 16 || s.bits + bits as c_uint > 32 {
            return STREAM_ERROR;
        }
        s.hold = s.hold.wrapping_add(((value as u64 & mask(bits as c_uint)) << s.bits) as c_ulong);
        s.bits += bits as c_uint;
    }
    OK
}

unsafe fn update_window(z: *mut z_stream, s: &mut inflate_state, end: *const u8, copy: c_uint) -> bool {
    if s.window.is_null() {
        s.window = ((*z).zalloc.unwrap())((*z).opaque, 1 << s.wbits, 1).cast();
        if s.window.is_null() {
            return false;
        }
    }
    if s.wsize == 0 {
        s.wsize = 1 << s.wbits;
        s.wnext = 0;
        s.whave = 0;
    }
    if copy >= s.wsize {
        ptr::copy_nonoverlapping(end.sub(s.wsize as usize), s.window, s.wsize as usize);
        s.wnext = 0;
        s.whave = s.wsize;
    } else {
        let first = (s.wsize - s.wnext).min(copy);
        if first != 0 {
            ptr::copy_nonoverlapping(end.sub(copy as usize), s.window.add(s.wnext as usize), first as usize);
        }
        let second = copy - first;
        if second != 0 {
            ptr::copy_nonoverlapping(end.sub(second as usize), s.window, second as usize);
            s.wnext = second;
            s.whave = s.wsize;
        } else {
            s.wnext += first;
            if s.wnext == s.wsize {
                s.wnext = 0;
            }
            if s.whave < s.wsize {
                s.whave += first;
            }
        }
    }
    true
}

#[no_mangle]
pub unsafe extern "C" fn inflateEnd(z: *mut z_stream) -> c_int {
    let s = state(z);
    if s.is_null() {
        return STREAM_ERROR;
    }
    free_window(z, s);
    ((*z).zfree.unwrap())((*z).opaque, s.cast());
    (*z).state = null_mut();
    OK
}

#[no_mangle]
pub unsafe extern "C" fn inflateGetDictionary(
    z: *mut z_stream,
    dictionary: *mut u8,
    dict_length: *mut c_uint,
) -> c_int {
    let Some(s) = state(z).as_ref() else { return STREAM_ERROR };
    if s.whave != 0 && !dictionary.is_null() {
        let first = (s.whave - s.wnext) as usize;
        ptr::copy_nonoverlapping(s.window.add(s.wnext as usize), dictionary, first);
        ptr::copy_nonoverlapping(s.window, dictionary.add(first), s.wnext as usize);
    }
    if !dict_length.is_null() {
        *dict_length = s.whave;
    }
    OK
}

#[no_mangle]
pub unsafe extern "C" fn inflateSetDictionary(
    z: *mut z_stream,
    dictionary: *const u8,
    dict_length: c_uint,
) -> c_int {
    let Some(s) = state(z).as_mut() else { return STREAM_ERROR };
    if dictionary.is_null() || (s.wrap != 0 && s.mode != DICT) {
        return STREAM_ERROR;
    }
    if s.mode == DICT && adler32(1, dictionary, dict_length) != s.check {
        return DATA_ERROR;
    }
    if !update_window(z, s, dictionary.add(dict_length as usize), dict_length) {
        s.mode = MEM;
        return MEM_ERROR;
    }
    s.havedict = 1;
    OK
}

#[no_mangle]
pub unsafe extern "C" fn inflateGetHeader(z: *mut z_stream, head: *mut gz_header) -> c_int {
    let Some(s) = state(z).as_mut() else { return STREAM_ERROR };
    if s.wrap & 2 == 0 || head.is_null() {
        return STREAM_ERROR;
    }
    s.head = head;
    (*head).done = 0;
    OK
}

unsafe fn sync_search(got: &mut c_uint, p: *const u8, len: c_uint) -> c_uint {
    let mut n = 0;
    while n < len && *got < 4 {
        let b = *p.add(n as usize);
        if b == if *got < 2 { 0 } else { 0xff } {
            *got += 1;
        } else if b != 0 {
            *got = 0;
        } else {
            *got = 4 - *got;
        }
        n += 1;
    }
    n
}

#[no_mangle]
pub unsafe extern "C" fn inflateSync(z: *mut z_stream) -> c_int {
    let s = state(z);
    if s.is_null() || ((*z).next_in.is_null() && (*z).avail_in != 0) {
        return STREAM_ERROR;
    }
    if (*z).avail_in == 0 && (*s).bits < 8 {
        return BUF_ERROR;
    }
    if (*s).mode != SYNC {
        (*s).mode = SYNC;
        (*s).hold >>= (*s).bits & 7;
        (*s).bits &= !7;
        let mut bytes = [0; 4];
        let mut n = 0;
        while (*s).bits >= 8 {
            bytes[n] = (*s).hold as u8;
            n += 1;
            (*s).hold >>= 8;
            (*s).bits -= 8;
        }
        (*s).have = 0;
        sync_search(&mut (*s).have, bytes.as_ptr(), n as c_uint);
    }
    let n = sync_search(&mut (*s).have, (*z).next_in, (*z).avail_in);
    (*z).next_in = (*z).next_in.wrapping_add(n as usize);
    (*z).avail_in -= n;
    (*z).total_in = (*z).total_in.wrapping_add(n as c_ulong);
    if (*s).have != 4 {
        return DATA_ERROR;
    }

    let flags = (*s).flags;
    let total_in = (*z).total_in;
    let total_out = (*z).total_out;
    inflateReset(z);
    (*z).total_in = total_in;
    (*z).total_out = total_out;
    (*s).flags = flags;
    if flags == -1 {
        (*s).wrap = 0;
    } else {
        (*s).wrap &= !4;
    }
    if (*s).wbits == 0 {
        free_window(z, s);
        (*s).wbits = 15;
    }
    (*s).mode = TYPE;
    OK
}

#[no_mangle]
pub unsafe extern "C" fn inflateSyncPoint(z: *mut z_stream) -> c_int {
    let Some(s) = state(z).as_ref() else { return STREAM_ERROR };
    (s.mode == STORED && s.bits == 0) as c_int
}

#[no_mangle]
pub unsafe extern "C" fn inflateCopy(dest: *mut z_stream, source: *mut z_stream) -> c_int {
    if dest.is_null() {
        return STREAM_ERROR;
    }
    let s = state(source);
    if s.is_null() {
        (*dest).state = null_mut();
        return STREAM_ERROR;
    }
    let alloc = (*source).zalloc.unwrap();
    let free = (*source).zfree.unwrap();
    let opaque = (*source).opaque;
    let copy = alloc(opaque, 1, size_of::<inflate_state>() as c_uint).cast::<inflate_state>();
    if copy.is_null() {
        (*dest).state = null_mut();
        return MEM_ERROR;
    }
    copy.write_bytes(0, 1);
    let mut window: *mut u8 = null_mut();
    if !(*s).window.is_null() {
        window = alloc(opaque, 1 << (*s).wbits, 1).cast();
        if window.is_null() {
            free(opaque, copy.cast());
            (*dest).state = null_mut();
            return MEM_ERROR;
        }
    }
    ptr::copy(source, dest, 1);
    ptr::copy_nonoverlapping(s, copy, 1);
    (*copy).strm = dest;
    let old_codes = ptr::addr_of!((*s).codes).cast::<Code>();
    let new_codes = ptr::addr_of_mut!((*copy).codes).cast::<Code>();
    if (*s).lencode == old_codes {
        (*copy).lencode = new_codes;
        (*copy).distcode = new_codes.add((*s).distcode.offset_from(old_codes) as usize);
    }
    (*copy).next = new_codes.add((*s).next.offset_from(old_codes) as usize);
    if !window.is_null() {
        ptr::copy_nonoverlapping((*s).window, window, (*s).whave as usize);
    }
    (*copy).window = window;
    (*dest).state = copy;
    OK
}

#[no_mangle]
pub unsafe extern "C" fn inflateUndermine(z: *mut z_stream, _subvert: c_int) -> c_int {
    let Some(s) = state(z).as_mut() else { return STREAM_ERROR };
    s.sane = 1;
    DATA_ERROR
}

#[no_mangle]
pub unsafe extern "C" fn inflateValidate(z: *mut z_stream, check: c_int) -> c_int {
    let Some(s) = state(z).as_mut() else { return STREAM_ERROR };
    for wrap in [&mut s.wrap, &mut s.reqwrap] {
        if check != 0 && *wrap != 0 {
            *wrap |= 4;
        } else {
            *wrap &= !4;
        }
    }
    OK
}

#[no_mangle]
pub unsafe extern "C" fn inflateMark(z: *mut z_stream) -> c_long {
    let Some(s) = state(z).as_ref() else { return -(1 << 16) };
    let low = match s.mode {
        COPY => s.length,
        MATCH => s.was - s.length,
        _ => 0,
    };
    ((s.back as c_long) << 16).wrapping_add(low as c_long)
}

#[no_mangle]
pub unsafe extern "C" fn inflateCodesUsed(z: *mut z_stream) -> c_ulong {
    let s = state(z);
    if s.is_null() {
        return c_ulong::MAX;
    }
    (*s).next.offset_from(ptr::addr_of!((*s).codes).cast::<Code>()) as c_ulong
}

struct Callbacks {
    input: unsafe extern "C" fn(*mut c_void, *mut *mut u8) -> c_uint,
    in_desc: *mut c_void,
    output: unsafe extern "C" fn(*mut c_void, *mut u8, c_uint) -> c_int,
    out_desc: *mut c_void,
}

struct Buffer {
    next: *mut u8,
    put: *mut u8,
    have: c_uint,
    left: c_uint,
    hold: u64,
    bits: c_uint,
}

impl Buffer {
    unsafe fn refill(&mut self, cb: Option<&Callbacks>) -> bool {
        if self.have != 0 {
            return true;
        }
        if let Some(cb) = cb {
            self.have = (cb.input)(cb.in_desc, &mut self.next);
            if self.have == 0 || self.next.is_null() {
                self.have = 0;
                self.next = null_mut();
                return false;
            }
            return true;
        }
        false
    }

    #[inline]
    unsafe fn pull(&mut self) {
        self.hold = self.hold.wrapping_add((*self.next as u64) << self.bits);
        self.bits += 8;
        self.next = self.next.add(1);
        self.have -= 1;
    }

    unsafe fn need(&mut self, n: c_uint, cb: Option<&Callbacks>) -> bool {
        while self.bits < n {
            if !self.refill(cb) {
                return false;
            }
            self.pull();
        }
        true
    }

    #[inline]
    fn drop_bits(&mut self, n: c_uint) {
        self.hold >>= n;
        self.bits -= n;
    }

    #[inline]
    fn take(&mut self, n: c_uint) -> c_uint {
        let value = (self.hold & mask(n)) as c_uint;
        self.drop_bits(n);
        value
    }

    fn clear(&mut self) {
        self.hold = 0;
        self.bits = 0;
    }

    unsafe fn put_byte(&mut self, value: u8) {
        self.put.write(value);
        self.put = self.put.add(1);
        self.left -= 1;
    }

    unsafe fn root(
        &mut self,
        table: *const Code,
        root: c_uint,
        cb: Option<&Callbacks>,
    ) -> Option<Code> {
        let mask = mask(root);
        loop {
            let here = *table.add((self.hold & mask) as usize);
            if here.bits as c_uint <= self.bits {
                return Some(here);
            }
            if !self.refill(cb) {
                return None;
            }
            self.pull();
        }
    }

    // Consume both table levels together, or leave the prefix buffered.
    unsafe fn symbol(
        &mut self,
        table: *const Code,
        root: c_uint,
        distance: bool,
        cb: Option<&Callbacks>,
    ) -> Option<(Code, c_uint)> {
        let mut here = self.root(table, root, cb)?;
        let mut prefix = 0;
        if (distance || here.op != 0) && here.op & 0xf0 == 0 {
            prefix = here.bits as c_uint;
            let submask = mask(here.op as c_uint);
            let base = table.add(here.val as usize);
            loop {
                here = *base.add(((self.hold >> prefix) & submask) as usize);
                if prefix + here.bits as c_uint <= self.bits {
                    break;
                }
                if !self.refill(cb) {
                    return None;
                }
                self.pull();
            }
        }
        let n = prefix + here.bits as c_uint;
        self.drop_bits(n);
        Some((here, n))
    }

    // Bytes read ahead by inflate_fast belong to the caller again.
    unsafe fn rewind_bytes(&mut self) {
        let n = self.bits >> 3;
        self.next = self.next.wrapping_sub(n as usize);
        self.have += n;
        self.bits &= 7;
        self.hold &= mask(self.bits);
    }

    #[inline]
    unsafe fn load_wide(&mut self) {
        let word = u64::from_le(self.next.cast::<u64>().read_unaligned());
        self.hold |= word << self.bits;
        let n = (63 - self.bits) >> 3;
        self.next = self.next.add(n as usize);
        self.have -= n;
        self.bits |= 56;
    }

    unsafe fn publish(&self, z: *mut z_stream, s: &mut inflate_state) {
        (*z).next_in = self.next;
        (*z).avail_in = self.have;
        (*z).next_out = self.put;
        (*z).avail_out = self.left;
        s.hold = self.hold as c_ulong;
        s.bits = self.bits;
    }
}

#[inline]
unsafe fn fail(z: *mut z_stream, s: &mut inflate_state, msg: &'static [u8]) {
    (*z).msg = msg.as_ptr() as *mut c_char;
    s.mode = BAD;
}

const BAD_LIT: &[u8] = b"invalid literal/length code\0";
const BAD_DIST: &[u8] = b"invalid distance code\0";
const TOO_FAR: &[u8] = b"invalid distance too far back\0";

#[inline]
unsafe fn fast_entry(b: &mut Buffer, table: *const Code, root: c_uint) -> Code {
    let mut here = *table.add((b.hold & mask(root)) as usize);
    b.drop_bits(here.bits as c_uint);
    while here.op != 0 && here.op & (16 | 64) == 0 {
        here = *table.add(here.val as usize + (b.hold & mask(here.op as c_uint)) as usize);
        b.drop_bits(here.bits as c_uint);
    }
    here
}

// Copy exactly the requested span, including forward propagation for overlap.
unsafe fn copy_back(mut put: *mut u8, dist: usize, mut len: usize) {
    if dist == 1 {
        put.write_bytes(*put.sub(1), len);
        return;
    }
    if len <= dist {
        ptr::copy_nonoverlapping(put.sub(dist), put, len);
        return;
    }
    let beg = put;
    ptr::copy_nonoverlapping(put.sub(dist), put, dist);
    put = put.add(dist);
    len -= dist;
    let mut made = dist;
    while len != 0 {
        let n = made.min(len);
        ptr::copy_nonoverlapping(beg, put, n);
        put = put.add(n);
        made += n;
        len -= n;
    }
}

unsafe fn fast_match(
    z: *mut z_stream,
    s: &mut inflate_state,
    b: &mut Buffer,
    start: c_uint,
    dist: c_uint,
    mut len: c_uint,
) {
    let made = start - b.left;
    if dist > made {
        let mut back = dist - made;
        if back > s.whave {
            fail(z, s, TOO_FAR);
            return;
        }
        while back != 0 && len != 0 {
            let index = s.wsize + s.wnext - back;
            let index = if index >= s.wsize { index - s.wsize } else { index };
            let n = len.min(back).min(s.wsize - index);
            let from = s.window.add(index as usize);
            if b.put.wrapping_add(b.left as usize) == s.window.wrapping_add(s.wsize as usize) {
                // inflateBack writes into its own history window.
                for i in 0..n as usize {
                    b.put.add(i).write(*from.add(i));
                }
            } else {
                ptr::copy_nonoverlapping(from, b.put, n as usize);
            }
            b.put = b.put.add(n as usize);
            b.left -= n;
            back -= n;
            len -= n;
        }
    }
    if len != 0 {
        copy_back(b.put, dist as usize, len as usize);
        b.put = b.put.add(len as usize);
        b.left -= len;
    }
}

unsafe fn fast_pair(
    z: *mut z_stream,
    s: &mut inflate_state,
    b: &mut Buffer,
    start: c_uint,
    here: Code,
    wide: bool,
) {
    if here.op == 0 {
        b.put_byte(here.val as u8);
    } else if here.op & 16 != 0 {
        let n = (here.op & 15) as c_uint;
        if !wide && b.bits < n {
            b.pull();
        }
        let len = here.val as c_uint + b.take(n);
        if !wide && b.bits < 15 {
            b.pull();
            b.pull();
        }
        let dist = fast_entry(b, s.active_table(s.distcode), s.distbits);
        if dist.op & 16 != 0 {
            let n = (dist.op & 15) as c_uint;
            if !wide {
                while b.bits < n {
                    b.pull();
                }
            }
            let offset = dist.val as c_uint + b.take(n);
            fast_match(z, s, b, start, offset, len);
        } else {
            fail(z, s, BAD_DIST);
        }
    } else if here.op & 32 != 0 {
        s.mode = TYPE;
    } else {
        fail(z, s, BAD_LIT);
    }
}

unsafe fn inflate_fast(z: *mut z_stream, s: &mut inflate_state, b: &mut Buffer, start: c_uint) {
    let back = !s.window.is_null()
        && b.put.wrapping_add(b.left as usize) == s.window.wrapping_add(s.wsize as usize);
    if !back && b.have >= 16 && b.left >= 275 {
        loop {
            b.load_wide();
            let lmask = mask(s.lenbits);
            let mut fast_lits = 0;
            while fast_lits < 3 {
                let here = *s.active_table(s.lencode).add((b.hold & lmask) as usize);
                if here.op != 0 {
                    break;
                }
                b.drop_bits(here.bits as c_uint);
                b.put_byte(here.val as u8);
                fast_lits += 1;
            }
            if fast_lits < 3 {
                if fast_lits != 0 {
                    b.load_wide();
                }
                let here = fast_entry(b, s.active_table(s.lencode), s.lenbits);
                fast_pair(z, s, b, start, here, true);
            }
            if s.mode != LEN || b.have < 16 || b.left < 275 {
                break;
            }
        }
        b.rewind_bytes();
        if s.mode != LEN || b.left < 258 {
            return;
        }
    }
    loop {
        if b.bits < 15 {
            b.pull();
            b.pull();
        }
        let here = fast_entry(b, s.active_table(s.lencode), s.lenbits);
        fast_pair(z, s, b, start, here, false);
        if s.mode != LEN || b.have < 6 || b.left < 258 {
            break;
        }
    }
    b.rewind_bytes();
}

#[inline]
unsafe fn header_crc(s: &mut inflate_state, p: *const u8, n: c_uint) {
    if s.flags & 0x0200 != 0 && s.wrap & 4 != 0 {
        s.check = crc32(s.check, p, n);
    }
}

#[inline]
unsafe fn header_word(s: &mut inflate_state, hold: u64, n: c_uint) {
    header_crc(s, (hold as u32).to_le_bytes().as_ptr(), n);
}

unsafe fn account_output(z: *mut z_stream, s: &mut inflate_state, put: *mut u8, n: c_uint) {
    (*z).total_out = (*z).total_out.wrapping_add(n as c_ulong);
    s.total = s.total.wrapping_add(n as c_ulong);
    if n != 0 && s.wrap & 4 != 0 {
        let p = put.sub(n as usize);
        s.check = if s.flags != 0 { crc32(s.check, p, n) } else { adler32(s.check, p, n) };
        (*z).adler = s.check;
    }
}

const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

unsafe fn run(
    z: *mut z_stream,
    s: &mut inflate_state,
    b: &mut Buffer,
    flush: c_int,
    cb: Option<&Callbacks>,
) -> c_int {
    let back = cb.is_some();
    let start_in = b.have;
    let mut start_out = b.left;
    let mut ret = OK;

    macro_rules! need {
        ($exit:lifetime, $n:expr) => {
            if !b.need($n, cb) {
                break $exit;
            }
        };
    }
    macro_rules! room {
        ($exit:lifetime) => {
            if b.left == 0 {
                if let Some(cb) = cb {
                    b.put = s.window;
                    b.left = s.wsize;
                    s.whave = s.wsize;
                    if (cb.output)(cb.out_desc, b.put, b.left) != 0 {
                        break $exit;
                    }
                } else {
                    break $exit;
                }
            }
        };
    }

    'decode: loop {
        match s.mode {
            HEAD => {
                if s.wrap == 0 {
                    s.mode = TYPEDO;
                    continue;
                }
                need!('decode, 16);
                if s.wrap & 2 != 0 && b.hold == 0x8b1f {
                    if s.wbits == 0 {
                        s.wbits = 15;
                    }
                    s.check = crc32(0, [0x1f, 0x8b].as_ptr(), 2);
                    b.clear();
                    s.mode = FLAGS;
                    continue;
                }
                if !s.head.is_null() {
                    (*s.head).done = -1;
                }
                if s.wrap & 1 == 0 || (((b.hold & 255) << 8) + (b.hold >> 8)) % 31 != 0 {
                    fail(z, s, b"incorrect header check\0");
                    continue;
                }
                if b.hold & 15 != 8 {
                    fail(z, s, b"unknown compression method\0");
                    continue;
                }
                b.drop_bits(4);
                let len = (b.hold as c_uint & 15) + 8;
                if len > 15 || (s.wbits != 0 && len > s.wbits) {
                    fail(z, s, b"invalid window size\0");
                    continue;
                }
                if s.wbits == 0 {
                    s.wbits = len;
                }
                s.dmax = 1 << len;
                s.flags = 0;
                s.check = 1;
                (*z).adler = s.check;
                s.mode = if b.hold & 0x200 != 0 { DICTID } else { TYPE };
                b.clear();
            }
            FLAGS => {
                need!('decode, 16);
                s.flags = b.hold as c_int;
                if s.flags & 255 != 8 {
                    fail(z, s, b"unknown compression method\0");
                    continue;
                }
                if s.flags & 0xe000 != 0 {
                    fail(z, s, b"unknown header flags set\0");
                    continue;
                }
                if !s.head.is_null() {
                    (*s.head).text = ((b.hold >> 8) & 1) as c_int;
                }
                header_word(s, b.hold, 2);
                b.clear();
                s.mode = TIME;
            }
            TIME => {
                need!('decode, 32);
                if !s.head.is_null() {
                    (*s.head).time = b.hold as c_ulong;
                }
                header_word(s, b.hold, 4);
                b.clear();
                s.mode = OS;
            }
            OS => {
                need!('decode, 16);
                if !s.head.is_null() {
                    (*s.head).xflags = (b.hold & 255) as c_int;
                    (*s.head).os = (b.hold >> 8) as c_int;
                }
                header_word(s, b.hold, 2);
                b.clear();
                s.mode = EXLEN;
            }
            EXLEN => {
                if s.flags & 0x0400 != 0 {
                    need!('decode, 16);
                    s.length = b.hold as c_uint;
                    if !s.head.is_null() {
                        (*s.head).extra_len = s.length;
                    }
                    header_word(s, b.hold, 2);
                    b.clear();
                } else if !s.head.is_null() {
                    (*s.head).extra = null_mut();
                }
                s.mode = EXTRA;
            }
            EXTRA => {
                if s.flags & 0x0400 != 0 {
                    let n = s.length.min(b.have);
                    if n != 0 {
                        if let Some(head) = s.head.as_mut() {
                            let pos = head.extra_len.wrapping_sub(s.length);
                            if !head.extra.is_null() && pos < head.extra_max {
                                ptr::copy_nonoverlapping(
                                    b.next,
                                    head.extra.add(pos as usize),
                                    n.min(head.extra_max - pos) as usize,
                                );
                            }
                        }
                        header_crc(s, b.next, n);
                        b.next = b.next.add(n as usize);
                        b.have -= n;
                        s.length -= n;
                    }
                    if s.length != 0 {
                        break;
                    }
                }
                s.length = 0;
                s.mode = NAME;
            }
            NAME | COMMENT => {
                let name = s.mode == NAME;
                let flag = if name { 0x0800 } else { 0x1000 };
                let head = s.head;
                if s.flags & flag != 0 {
                    if b.have == 0 {
                        break;
                    }
                    let (dest, max) = if head.is_null() {
                        (null_mut(), 0)
                    } else if name {
                        ((*head).name, (*head).name_max)
                    } else {
                        ((*head).comment, (*head).comm_max)
                    };
                    let mut n = 0;
                    let mut terminated = false;
                    while n < b.have {
                        let value = *b.next.add(n as usize);
                        n += 1;
                        if !dest.is_null() && s.length < max {
                            dest.add(s.length as usize).write(value);
                            s.length += 1;
                        }
                        if value == 0 {
                            terminated = true;
                            break;
                        }
                    }
                    header_crc(s, b.next, n);
                    b.next = b.next.add(n as usize);
                    b.have -= n;
                    if !terminated {
                        break;
                    }
                } else if !head.is_null() {
                    if name {
                        (*head).name = null_mut();
                    } else {
                        (*head).comment = null_mut();
                    }
                }
                if name {
                    s.length = 0;
                    s.mode = COMMENT;
                } else {
                    s.mode = HCRC;
                }
            }
            HCRC => {
                if s.flags & 0x0200 != 0 {
                    need!('decode, 16);
                    if s.wrap & 4 != 0 && b.hold != (s.check as u64 & 0xffff) {
                        fail(z, s, b"header crc mismatch\0");
                        continue;
                    }
                    b.clear();
                }
                if !s.head.is_null() {
                    (*s.head).hcrc = (s.flags >> 9) & 1;
                    (*s.head).done = 1;
                }
                s.check = 0;
                (*z).adler = 0;
                s.mode = TYPE;
            }
            DICTID => {
                need!('decode, 32);
                s.check = (b.hold as u32).swap_bytes() as c_ulong;
                (*z).adler = s.check;
                b.clear();
                s.mode = DICT;
            }
            DICT => {
                if s.havedict == 0 {
                    b.publish(z, s);
                    (*z).total_in = (*z).total_in.wrapping_add((start_in - b.have) as c_ulong);
                    return NEED_DICT;
                }
                s.check = 1;
                (*z).adler = 1;
                s.mode = TYPE;
            }
            TYPE | TYPEDO => {
                if s.mode == TYPE && (flush == BLOCK || flush == TREES) {
                    break;
                }
                if s.last != 0 {
                    b.drop_bits(b.bits & 7);
                    s.mode = if back { DONE } else { CHECK };
                    continue;
                }
                need!('decode, 3);
                s.last = b.take(1) as c_int;
                match b.take(2) {
                    0 => s.mode = STORED,
                    1 => {
                        inflate_fixed(s);
                        s.mode = if back { LEN } else { LEN_ };
                        if flush == TREES {
                            break;
                        }
                    }
                    2 => s.mode = TABLE,
                    _ => fail(z, s, b"invalid block type\0"),
                }
            }
            STORED => {
                b.drop_bits(b.bits & 7);
                need!('decode, 32);
                if b.hold & 0xffff != ((b.hold >> 16) ^ 0xffff) {
                    fail(z, s, b"invalid stored block lengths\0");
                    continue;
                }
                s.length = b.hold as c_uint & 0xffff;
                b.clear();
                s.mode = if back { COPY } else { COPY_ };
                if flush == TREES {
                    break;
                }
            }
            COPY_ | COPY => {
                s.mode = COPY;
                if s.length == 0 {
                    s.mode = TYPE;
                    continue;
                }
                if !b.refill(cb) {
                    break;
                }
                room!('decode);
                let n = s.length.min(b.have).min(b.left);
                ptr::copy_nonoverlapping(b.next, b.put, n as usize);
                b.next = b.next.add(n as usize);
                b.put = b.put.add(n as usize);
                b.have -= n;
                b.left -= n;
                s.length -= n;
            }
            TABLE => {
                need!('decode, 14);
                s.nlen = b.take(5) + 257;
                s.ndist = b.take(5) + 1;
                s.ncode = b.take(4) + 4;
                if s.nlen > 286 || s.ndist > 30 {
                    fail(z, s, b"too many length or distance symbols\0");
                    continue;
                }
                s.have = 0;
                s.mode = LENLENS;
            }
            LENLENS => {
                while s.have < s.ncode {
                    need!('decode, 3);
                    s.lens[ORDER[s.have as usize]] = b.take(3) as u16;
                    s.have += 1;
                }
                while s.have < 19 {
                    s.lens[ORDER[s.have as usize]] = 0;
                    s.have += 1;
                }
                s.next = s.codes.as_mut_ptr();
                s.lencode = s.next;
                if !back {
                    s.distcode = s.next;
                }
                s.lenbits = 7;
                let count = inflate_table(
                    CODES, &s.lens[..19], &mut s.codes, &mut s.lenbits, &mut s.work,
                );
                let Ok(count) = count else {
                    fail(z, s, b"invalid code lengths set\0");
                    continue;
                };
                s.next = s.codes.as_mut_ptr().add(count);
                s.have = 0;
                s.mode = CODELENS;
            }
            CODELENS => {
                let total = s.nlen + s.ndist;
                while s.have < total {
                    let Some(here) = b.root(s.active_table(s.lencode), s.lenbits, cb) else {
                        break 'decode;
                    };
                    if here.val < 16 {
                        b.drop_bits(here.bits as c_uint);
                        s.lens[s.have as usize] = here.val;
                        s.have += 1;
                        continue;
                    }
                    let (base, extra) = match here.val {
                        16 => (3, 2),
                        17 => (3, 3),
                        _ => (11, 7),
                    };
                    need!('decode, here.bits as c_uint + extra);
                    b.drop_bits(here.bits as c_uint);
                    let value = if here.val == 16 {
                        if s.have == 0 {
                            fail(z, s, b"invalid bit length repeat\0");
                            continue 'decode;
                        }
                        s.lens[s.have as usize - 1]
                    } else {
                        0
                    };
                    let count = base + b.take(extra);
                    if s.have + count > total {
                        fail(z, s, b"invalid bit length repeat\0");
                        continue 'decode;
                    }
                    s.lens[s.have as usize..(s.have + count) as usize].fill(value);
                    s.have += count;
                }

                if s.lens[256] == 0 {
                    fail(z, s, b"invalid code -- missing end-of-block\0");
                    continue;
                }
                s.next = s.codes.as_mut_ptr();
                s.lencode = s.next;
                s.lenbits = 10;
                let count = inflate_table(
                    LENS, &s.lens[..s.nlen as usize], &mut s.codes, &mut s.lenbits, &mut s.work,
                );
                let Ok(lit_count) = count else {
                    fail(z, s, b"invalid literal/lengths set\0");
                    continue;
                };
                s.next = s.codes.as_mut_ptr().add(lit_count);
                s.distcode = s.next;
                s.distbits = 8;
                let count = inflate_table(
                    DISTS, &s.lens[s.nlen as usize..total as usize],
                    &mut s.codes[lit_count..], &mut s.distbits, &mut s.work,
                );
                let Ok(dist_count) = count else {
                    fail(z, s, b"invalid distances set\0");
                    continue;
                };
                s.next = s.codes.as_mut_ptr().add(lit_count + dist_count);
                s.mode = if back { LEN } else { LEN_ };
                if flush == TREES {
                    break;
                }
            }
            LEN_ => s.mode = LEN,
            LEN => {
                if b.have >= 6 && b.left >= 258 && (back || b.bits < 8) {
                    if back {
                        b.publish(z, s);
                    }
                    inflate_fast(z, s, b, start_out);
                    if back {
                        b.publish(z, s);
                    } else if s.mode == TYPE {
                        s.back = -1;
                    }
                    continue;
                }
                if !back {
                    s.back = 0;
                }
                let Some((here, n)) = b.symbol(s.active_table(s.lencode), s.lenbits, false, cb) else {
                    break;
                };
                if !back {
                    s.back += n as c_int;
                }
                s.length = here.val as c_uint;
                if here.op == 0 {
                    s.mode = LIT;
                } else if here.op & 32 != 0 {
                    if !back {
                        s.back = -1;
                    }
                    s.mode = TYPE;
                } else if here.op & 64 != 0 {
                    fail(z, s, BAD_LIT);
                } else {
                    s.extra = (here.op & 15) as c_uint;
                    s.mode = LENEXT;
                }
            }
            LENEXT => {
                need!('decode, s.extra);
                s.length += b.take(s.extra);
                if !back {
                    s.back += s.extra as c_int;
                    s.was = s.length;
                }
                s.mode = DIST;
            }
            DIST => {
                let Some((here, n)) = b.symbol(s.active_table(s.distcode), s.distbits, true, cb) else {
                    break;
                };
                if !back {
                    s.back += n as c_int;
                }
                if here.op & 64 != 0 {
                    fail(z, s, BAD_DIST);
                    continue;
                }
                s.offset = here.val as c_uint;
                s.extra = (here.op & 15) as c_uint;
                s.mode = DISTEXT;
            }
            DISTEXT => {
                need!('decode, s.extra);
                s.offset += b.take(s.extra);
                if back {
                    let have = if s.whave < s.wsize { s.wsize - b.left } else { s.wsize };
                    if s.offset > have {
                        fail(z, s, TOO_FAR);
                        continue;
                    }
                } else {
                    s.back += s.extra as c_int;
                }
                s.mode = MATCH;
            }
            MATCH => {
                room!('decode);
                let (from, n) = if back {
                    let tail = s.wsize - s.offset;
                    if tail < b.left {
                        (b.put.add(tail as usize), s.length.min(b.left - tail))
                    } else {
                        (b.put.sub(s.offset as usize), s.length.min(b.left))
                    }
                } else {
                    let made = start_out - b.left;
                    if s.offset > made {
                        let dist = s.offset - made;
                        if dist > s.whave {
                            fail(z, s, TOO_FAR);
                            continue;
                        }
                        let (index, span) = if dist > s.wnext {
                            let span = dist - s.wnext;
                            (s.wsize - span, span)
                        } else {
                            (s.wnext - dist, dist)
                        };
                        (s.window.add(index as usize), s.length.min(span).min(b.left))
                    } else {
                        (b.put.sub(s.offset as usize), s.length.min(b.left))
                    }
                };
                for i in 0..n as usize {
                    b.put.add(i).write(*from.add(i));
                }
                b.put = b.put.add(n as usize);
                b.left -= n;
                s.length -= n;
                if s.length == 0 {
                    s.mode = LEN;
                }
            }
            LIT => {
                room!('decode);
                b.put_byte(s.length as u8);
                s.mode = LEN;
            }
            CHECK => {
                if s.wrap != 0 {
                    need!('decode, 32);
                    account_output(z, s, b.put, start_out - b.left);
                    start_out = b.left;
                    let expected = if s.flags != 0 {
                        b.hold
                    } else {
                        (b.hold as u32).swap_bytes() as u64
                    };
                    if s.wrap & 4 != 0 && expected != s.check as u64 {
                        fail(z, s, b"incorrect data check\0");
                        continue;
                    }
                    b.clear();
                }
                s.mode = LENGTH;
            }
            LENGTH => {
                if s.wrap != 0 && s.flags != 0 {
                    need!('decode, 32);
                    if s.wrap & 4 != 0 && b.hold != s.total as u32 as u64 {
                        fail(z, s, b"incorrect length check\0");
                        continue;
                    }
                    b.clear();
                }
                s.mode = DONE;
            }
            DONE => {
                ret = STREAM_END;
                break;
            }
            BAD => {
                ret = DATA_ERROR;
                break;
            }
            MEM if !back => return MEM_ERROR,
            _ if !back => return STREAM_ERROR,
            _ => {
                ret = STREAM_ERROR;
                break;
            }
        }
    }

    if let Some(cb) = cb {
        if ret == OK {
            ret = BUF_ERROR;
        }
        if b.left < s.wsize {
            let refused = (cb.output)(cb.out_desc, s.window, s.wsize - b.left);
            if refused != 0 && ret == STREAM_END {
                ret = BUF_ERROR;
            }
        }
        (*z).next_in = b.next;
        (*z).avail_in = b.have;
        return ret;
    }

    b.publish(z, s);
    let used = start_in - b.have;
    let made = start_out - b.left;
    if (s.wsize != 0 || (made != 0 && s.mode < BAD && (s.mode < CHECK || flush != FINISH)))
        && !update_window(z, s, b.put, made)
    {
        s.mode = MEM;
        return MEM_ERROR;
    }
    (*z).total_in = (*z).total_in.wrapping_add(used as c_ulong);
    account_output(z, s, b.put, made);
    (*z).data_type = s.bits as c_int
        + if s.last != 0 { 64 } else { 0 }
        + if s.mode == TYPE { 128 } else { 0 }
        + if s.mode == LEN_ || s.mode == COPY_ { 256 } else { 0 };
    if ret == OK && ((used == 0 && made == 0) || flush == FINISH) {
        BUF_ERROR
    } else {
        ret
    }
}

#[no_mangle]
pub unsafe extern "C" fn inflate(z: *mut z_stream, flush: c_int) -> c_int {
    let Some(s) = state(z).as_mut() else { return STREAM_ERROR };
    if (*z).next_out.is_null() || ((*z).next_in.is_null() && (*z).avail_in != 0) {
        return STREAM_ERROR;
    }
    if s.mode == TYPE {
        s.mode = TYPEDO;
    }
    let mut b = Buffer {
        next: (*z).next_in,
        put: (*z).next_out,
        have: (*z).avail_in,
        left: (*z).avail_out,
        hold: s.hold as u64,
        bits: s.bits,
    };
    run(z, s, &mut b, flush, None)
}

#[no_mangle]
pub unsafe extern "C" fn inflateBackInit_(
    z: *mut z_stream,
    window_bits: c_int,
    window: *mut u8,
    version: *const c_char,
    stream_size: c_int,
) -> c_int {
    if !version_ok(version, stream_size) {
        return VERSION_ERROR;
    }
    if z.is_null() || window.is_null() || !(8..=15).contains(&window_bits) {
        return STREAM_ERROR;
    }
    let s = new_state(z);
    if s.is_null() {
        return MEM_ERROR;
    }
    (*s).dmax = 32768;
    (*s).wbits = window_bits as c_uint;
    (*s).wsize = 1 << window_bits;
    (*s).window = window;
    (*s).sane = 1;
    OK
}

#[no_mangle]
pub unsafe extern "C" fn inflateBack(
    z: *mut z_stream,
    input: in_func,
    in_desc: *mut c_void,
    output: out_func,
    out_desc: *mut c_void,
) -> c_int {
    if z.is_null() {
        return STREAM_ERROR;
    }
    let Some(s) = (*z).state.as_mut() else { return STREAM_ERROR };
    let (Some(input), Some(output)) = (input, output) else { return STREAM_ERROR };
    let cb = Callbacks { input, in_desc, output, out_desc };
    (*z).msg = null_mut();
    s.mode = TYPE;
    s.last = 0;
    s.whave = 0;
    let mut b = Buffer {
        next: (*z).next_in,
        put: s.window,
        have: if (*z).next_in.is_null() { 0 } else { (*z).avail_in },
        left: s.wsize,
        hold: 0,
        bits: 0,
    };
    run(z, s, &mut b, 0, Some(&cb))
}

#[no_mangle]
pub unsafe extern "C" fn inflateBackEnd(z: *mut z_stream) -> c_int {
    if z.is_null() || (*z).state.is_null() {
        return STREAM_ERROR;
    }
    let Some(free) = (*z).zfree else { return STREAM_ERROR };
    free((*z).opaque, (*z).state.cast());
    (*z).state = null_mut();
    OK
}
