#![crate_type = "cdylib"]

use std::os::raw::{c_int, c_long, c_uchar, c_uint, c_ulong};

const POLY: u32 = 0xedb8_8320;
const IDENTITY: u32 = 1 << 31;

const fn step(value: u32) -> u32 {
    (value >> 1) ^ (POLY & 0u32.wrapping_sub(value & 1))
}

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

#[cfg(target_arch = "x86_64")]
mod hardware {
    use std::arch::x86_64::*;

    // Reflected factors for folding by 128, 256, 384, and 512 bits.
    const K1: [u64; 2] = [0x1751997d0, 0x0ccaa009e];
    const K2: [u64; 2] = [0x0f1da05aa, 0x15a546366];
    const K3: [u64; 2] = [0x03db1ecdc, 0x174359406];
    const K4: [u64; 2] = [0x154442bd4, 0x1c6e41596];

    // Starting at r: shift right r bytes. Starting at 16 + r:
    // move the first r bytes to the top and zero the other bytes.
    static SHIFT: [u8; 48] = [
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
        0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
        0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
    ];

    #[inline]
    #[target_feature(enable = "pclmulqdq,ssse3")]
    unsafe fn fold(value: __m128i, k: [u64; 2]) -> __m128i {
        let k = _mm_set_epi64x(k[1] as i64, k[0] as i64);
        _mm_xor_si128(
            _mm_clmulepi64_si128::<0x00>(value, k),
            _mm_clmulepi64_si128::<0x11>(value, k),
        )
    }

    #[inline]
    #[target_feature(enable = "pclmulqdq,ssse3")]
    unsafe fn reduce(value: __m128i) -> u32 {
        let k1 = _mm_set_epi64x(K1[1] as i64, K1[0] as i64);
        let k = _mm_set_epi64x(0x1f7011641, 0x163cd6124);
        let polynomial = _mm_set_epi64x(0, 0x1db710641);
        let mask = _mm_cvtsi32_si128(-1);

        // Fold 128 bits to 96, then 96 to 64, before Barrett reduction.
        let value = _mm_xor_si128(
            _mm_clmulepi64_si128::<0x10>(value, k1),
            _mm_srli_si128::<8>(value),
        );
        let value = _mm_xor_si128(
            _mm_clmulepi64_si128::<0x00>(_mm_and_si128(value, mask), k),
            _mm_srli_si128::<4>(value),
        );
        let quotient = _mm_clmulepi64_si128::<0x10>(_mm_and_si128(value, mask), k);
        let correction =
            _mm_clmulepi64_si128::<0x00>(_mm_and_si128(quotient, mask), polynomial);
        _mm_cvtsi128_si32(_mm_srli_si128::<4>(_mm_xor_si128(value, correction))) as u32
    }

    #[inline]
    #[target_feature(enable = "sse2")]
    unsafe fn load(ptr: *const u8) -> __m128i {
        unsafe { _mm_loadu_si128(ptr.cast()) }
    }

    // The caller provides at least five readable bytes and checks CPU features.
    #[target_feature(enable = "pclmulqdq,ssse3")]
    unsafe fn update_inner(state: u32, buf: *const u8, len: usize) -> u32 {
        unsafe {
            let seed = _mm_cvtsi32_si128(state as i32);
            if len < 16 {
                let mut bytes = [0u8; 16];
                std::ptr::copy_nonoverlapping(buf, bytes.as_mut_ptr(), len);
                let value = _mm_xor_si128(load(bytes.as_ptr()), seed);
                let mask = load(SHIFT.as_ptr().add(16 + len));
                return reduce(_mm_shuffle_epi8(value, mask));
            }

            let mut x0 = _mm_xor_si128(load(buf), seed);
            let mut offset = 16;

            if len >= 64 {
                let mut x1 = load(buf.add(16));
                let mut x2 = load(buf.add(32));
                let mut x3 = load(buf.add(48));
                offset = 64;

                while len - offset >= 64 {
                    x0 = _mm_xor_si128(fold(x0, K4), load(buf.add(offset)));
                    x1 = _mm_xor_si128(fold(x1, K4), load(buf.add(offset + 16)));
                    x2 = _mm_xor_si128(fold(x2, K4), load(buf.add(offset + 32)));
                    x3 = _mm_xor_si128(fold(x3, K4), load(buf.add(offset + 48)));
                    offset += 64;
                }

                x0 = _mm_xor_si128(
                    _mm_xor_si128(fold(x0, K3), fold(x1, K2)),
                    _mm_xor_si128(fold(x2, K1), x3),
                );
            }

            while len - offset >= 16 {
                x0 = _mm_xor_si128(fold(x0, K1), load(buf.add(offset)));
                offset += 16;
            }

            let tail = len - offset;
            if tail != 0 {
                let down = load(SHIFT.as_ptr().add(tail));
                let top = load(SHIFT.as_ptr().add(16 + tail));
                let tail_mask = _mm_cmpgt_epi8(top, _mm_set1_epi8(-1));
                let last = _mm_and_si128(load(buf.add(len - 16)), tail_mask);

                x0 = _mm_xor_si128(
                    fold(_mm_shuffle_epi8(x0, top), K1),
                    _mm_or_si128(_mm_shuffle_epi8(x0, down), last),
                );
            }

            reduce(x0)
        }
    }

    pub(super) unsafe fn update(state: u32, buf: *const u8, len: usize) -> Option<u32> {
        if len >= 5
            && std::is_x86_feature_detected!("pclmulqdq")
            && std::is_x86_feature_detected!("ssse3")
        {
            Some(unsafe { update_inner(state, buf, len) })
        } else {
            None
        }
    }
}

#[no_mangle]
pub extern "C" fn crc32_hw_built() -> c_int {
    cfg!(target_arch = "x86_64") as c_int
}

#[no_mangle]
pub extern "C" fn get_crc_table() -> *const u32 {
    CRC_TABLE.as_ptr()
}

/// # Safety
/// If `buf` is non-null and `len` is nonzero, it must point to `len`
/// initialized bytes valid for reading for the duration of this call.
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

    #[cfg(target_arch = "x86_64")]
    if let Some(state) = unsafe { hardware::update(state, buf, len) } {
        return c_ulong::from(!state);
    }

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
/// If `buf` is non-null and `len` is nonzero, it must point to `len`
/// initialized bytes valid for reading for the duration of this call.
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
