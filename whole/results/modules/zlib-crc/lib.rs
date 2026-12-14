#![crate_type = "cdylib"]

use std::os::raw::{c_long, c_uchar, c_uint, c_ulong};

const POLY: u32 = 0xedb8_8320;
const IDENTITY: u32 = 1 << 31;

const fn step(value: u32) -> u32 {
    if value & 1 != 0 {
        (value >> 1) ^ POLY
    } else {
        value >> 1
    }
}

// Multiply reflected polynomials modulo the CRC-32 polynomial.
const fn multmodp(mut a: u32, mut b: u32) -> u32 {
    let mut product = 0;
    while a != 0 {
        if a & IDENTITY != 0 {
            product ^= b;
        }
        a <<= 1;
        b = step(b);
    }
    product
}

const fn make_crc_table() -> [u32; 256] {
    let mut table = [0; 256];
    let mut i = 0;
    while i < table.len() {
        let mut value = i as u32;
        let mut bit = 0;
        while bit < 8 {
            value = step(value);
            bit += 1;
        }
        table[i] = value;
        i += 1;
    }
    table
}

const fn make_x2n_table() -> [u32; 32] {
    let mut table = [0; 32];
    table[0] = 1 << 30;
    let mut i = 1;
    while i < table.len() {
        let prev = table[i - 1];
        table[i] = multmodp(prev, prev);
        i += 1;
    }
    table
}

static CRC_TABLE: [u32; 256] = make_crc_table();
const X2N_TABLE: [u32; 32] = make_x2n_table();

#[no_mangle]
pub extern "C" fn get_crc_table() -> *const u32 {
    CRC_TABLE.as_ptr()
}

/// # Safety
/// If `buf` is non-null and `len` is nonzero, `buf` must point to
/// `len` initialized bytes valid for reading for the duration of the call.
#[no_mangle]
pub unsafe extern "C" fn crc32_z(
    crc: c_ulong,
    mut buf: *const c_uchar,
    mut len: usize,
) -> c_ulong {
    if buf.is_null() {
        return 0;
    }

    let mut state = !(crc as u32);
    while len != 0 {
        let byte = unsafe { *buf };
        let index = ((state ^ u32::from(byte)) & 0xff) as usize;
        state = (state >> 8) ^ CRC_TABLE[index];
        buf = unsafe { buf.add(1) };
        len -= 1;
    }
    c_ulong::from(!state)
}

/// # Safety
/// If `buf` is non-null and `len` is nonzero, `buf` must point to
/// `len` initialized bytes valid for reading for the duration of the call.
#[no_mangle]
pub unsafe extern "C" fn crc32(crc: c_ulong, buf: *const c_uchar, len: c_uint) -> c_ulong {
    unsafe { crc32_z(crc, buf, len as usize) }
}

#[no_mangle]
pub extern "C" fn crc32_combine_gen64(len2: i64) -> c_ulong {
    if len2 < 0 {
        return 0;
    }

    let mut n = len2 as u64;
    let mut k = 3;
    let mut op = IDENTITY;
    while n != 0 {
        if n & 1 != 0 {
            op = multmodp(X2N_TABLE[k & 31], op);
        }
        n >>= 1;
        k += 1;
    }
    c_ulong::from(op)
}

#[no_mangle]
pub extern "C" fn crc32_combine_gen(len2: c_long) -> c_ulong {
    crc32_combine_gen64(len2 as i64)
}

#[no_mangle]
pub extern "C" fn crc32_combine_op(crc1: c_ulong, crc2: c_ulong, op: c_ulong) -> c_ulong {
    if op == 0 {
        return 0;
    }
    c_ulong::from(multmodp(op as u32, crc1 as u32) ^ (crc2 as u32))
}

#[no_mangle]
pub extern "C" fn crc32_combine64(crc1: c_ulong, crc2: c_ulong, len2: i64) -> c_ulong {
    crc32_combine_op(crc1, crc2, crc32_combine_gen64(len2))
}

#[no_mangle]
pub extern "C" fn crc32_combine(crc1: c_ulong, crc2: c_ulong, len2: c_long) -> c_ulong {
    crc32_combine64(crc1, crc2, len2 as i64)
}
