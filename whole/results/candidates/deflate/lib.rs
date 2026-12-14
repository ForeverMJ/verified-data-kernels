#![crate_type = "cdylib"]

use std::ffi::{c_long, c_longlong, c_uchar, c_uint, c_ulong};

const BASE: c_ulong = 65_521;
const NMAX: usize = 5_552;

/// # Safety
/// If `buf` is non-null and `len` is nonzero, `buf` must be readable for
/// `len` bytes. A null buffer is permitted only when `len != 1`.
#[no_mangle]
pub unsafe extern "C" fn adler32_z(
    adler: c_ulong,
    mut buf: *const c_uchar,
    mut len: usize,
) -> c_ulong {
    let mut sum1 = adler & 0xffff;
    let mut sum2 = (adler >> 16) & 0xffff;

    // Upstream handles the one-byte case before checking for null.
    if len == 1 {
        sum1 += unsafe { *buf } as c_ulong;
        if sum1 >= BASE {
            sum1 -= BASE;
        }
        sum2 += sum1;
        if sum2 >= BASE {
            sum2 -= BASE;
            if sum2 >= BASE {
                sum2 -= BASE;
            }
        }
        return sum1 | (sum2 << 16);
    }

    if buf.is_null() {
        return 1;
    }

    if len < 16 {
        for _ in 0..len {
            unsafe {
                sum1 += *buf as c_ulong;
                buf = buf.add(1);
            }
            sum2 += sum1;
        }
        // Match upstream's single subtraction even for noncanonical seeds.
        if sum1 >= BASE {
            sum1 -= BASE;
        }
        return sum1 | ((sum2 % BASE) << 16);
    }

    while len != 0 {
        let block_len = len.min(NMAX);
        for _ in 0..block_len {
            unsafe {
                sum1 += *buf as c_ulong;
                buf = buf.add(1);
            }
            sum2 += sum1;
        }
        sum1 %= BASE;
        sum2 %= BASE;
        len -= block_len;
    }

    sum1 | (sum2 << 16)
}

/// # Safety
/// If `buf` is non-null and `len` is nonzero, `buf` must be readable for
/// `len` bytes. A null buffer is permitted only when `len != 1`.
#[no_mangle]
pub unsafe extern "C" fn adler32(
    adler: c_ulong,
    buf: *const c_uchar,
    len: c_uint,
) -> c_ulong {
    unsafe { adler32_z(adler, buf, len as usize) }
}

fn adler32_combine_impl(adler1: c_ulong, adler2: c_ulong, len2: i64) -> c_ulong {
    if len2 < 0 {
        return 0xffff_ffff;
    }

    let rem = (len2 as c_ulong) % BASE;
    let mut sum1 = adler1 & 0xffff;
    let mut sum2 = (rem * sum1) % BASE;

    sum1 += (adler2 & 0xffff) + BASE - 1;
    sum2 += ((adler1 >> 16) & 0xffff) + ((adler2 >> 16) & 0xffff) + BASE - rem;

    if sum1 >= BASE {
        sum1 -= BASE;
    }
    if sum1 >= BASE {
        sum1 -= BASE;
    }
    if sum2 >= 2 * BASE {
        sum2 -= 2 * BASE;
    }
    if sum2 >= BASE {
        sum2 -= BASE;
    }

    sum1 | (sum2 << 16)
}

#[no_mangle]
pub extern "C" fn adler32_combine(adler1: c_ulong, adler2: c_ulong, len2: c_long) -> c_ulong {
    adler32_combine_impl(adler1, adler2, len2)
}

#[no_mangle]
pub extern "C" fn adler32_combine64(
    adler1: c_ulong,
    adler2: c_ulong,
    len2: c_longlong,
) -> c_ulong {
    adler32_combine_impl(adler1, adler2, len2)
}
