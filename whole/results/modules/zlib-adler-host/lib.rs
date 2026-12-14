/*
 * Rust port of zlib's Adler-32 implementation.
 * Original C implementation Copyright (C) 1995-2026 Mark Adler.
 * This source is an altered version of the original.
 *
 * This software is provided 'as-is', without any express or implied
 * warranty. In no event will the authors be held liable for any damages
 * arising from the use of this software.
 *
 * Permission is granted to anyone to use this software for any purpose,
 * including commercial applications, and to alter it and redistribute it
 * freely, subject to the following restrictions:
 *
 * 1. The origin of this software must not be misrepresented; you must not
 *    claim that you wrote the original software. If you use this software
 *    in a product, an acknowledgment in the product documentation would be
 *    appreciated but is not required.
 * 2. Altered source versions must be plainly marked as such, and must not be
 *    misrepresented as being the original software.
 * 3. This notice may not be removed or altered from any source distribution.
 */

#![crate_type = "cdylib"]

use std::ffi::{c_int, c_long, c_uint, c_ulong};

#[cfg(target_arch = "x86")]
use std::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;

const BASE: c_ulong = 65_521;
const NMAX: usize = 5_552;

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[inline]
#[target_feature(enable = "sse2")]
unsafe fn sad_sum(v: __m128i) -> u32 {
    _mm_cvtsi128_si32(_mm_add_epi32(v, _mm_shuffle_epi32::<0x4e>(v))) as u32
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[inline]
#[target_feature(enable = "sse2")]
unsafe fn lane_sum(v: __m128i) -> u32 {
    let pair = _mm_add_epi32(v, _mm_shuffle_epi32::<0x4e>(v));
    _mm_cvtsi128_si32(_mm_add_epi32(pair, _mm_shuffle_epi32::<0xb1>(pair))) as u32
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[inline(never)]
#[target_feature(enable = "ssse3")]
unsafe fn adler32_ssse3(adler: c_ulong, mut buf: *const u8, mut len: usize) -> c_ulong {
    const ALIGN_MIN: usize = 8192;
    const MODULUS: u32 = BASE as u32;
    static MASK: [u8; 32] = [
        255, 255, 255, 255, 255, 255, 255, 255,
        255, 255, 255, 255, 255, 255, 255, 255,
        0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0,
    ];

    let taps = _mm_setr_epi8(16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1);
    let ones = _mm_set1_epi16(1);
    let zero = _mm_setzero_si128();
    let mut s1 = (adler & 0xffff) as u32;
    let mut s2 = (adler >> 16) as u32;

    let prefix = (buf as usize).wrapping_neg() & 15;
    if len >= ALIGN_MIN && prefix != 0 {
        let mask = _mm_loadu_si128(MASK.as_ptr().add(16 - prefix).cast::<__m128i>());
        let x = _mm_and_si128(_mm_loadu_si128(buf.cast::<__m128i>()), mask);
        let bytes = sad_sum(_mm_sad_epu8(x, zero));
        let weighted = lane_sum(_mm_madd_epi16(_mm_maddubs_epi16(x, taps), ones));
        s2 += s1 * prefix as u32 + weighted - (16 - prefix) as u32 * bytes;
        s1 += bytes;
        s1 %= MODULUS;
        s2 %= MODULUS;
        buf = buf.add(prefix);
        len -= prefix;
    }

    while len != 0 {
        let n = len.min(NMAX);
        len -= n;
        s2 += s1 * (n & !15) as u32;

        let mut vs1 = zero;
        let mut vps = zero;
        let mut vs2 = zero;

        for _ in 0..(n >> 6) {
            let mut w = zero;
            for offset in [0, 16, 32, 48] {
                let x = _mm_loadu_si128(buf.add(offset).cast::<__m128i>());
                vps = _mm_add_epi32(vps, vs1);
                vs1 = _mm_add_epi32(vs1, _mm_sad_epu8(x, zero));
                w = _mm_add_epi16(w, _mm_maddubs_epi16(x, taps));
            }
            buf = buf.add(64);
            vs2 = _mm_add_epi32(vs2, _mm_madd_epi16(w, ones));
        }

        let vectors = (n >> 4) & 3;
        if vectors != 0 {
            let mut w = zero;
            for _ in 0..vectors {
                let x = _mm_loadu_si128(buf.cast::<__m128i>());
                buf = buf.add(16);
                vps = _mm_add_epi32(vps, vs1);
                vs1 = _mm_add_epi32(vs1, _mm_sad_epu8(x, zero));
                w = _mm_add_epi16(w, _mm_maddubs_epi16(x, taps));
            }
            vs2 = _mm_add_epi32(vs2, _mm_madd_epi16(w, ones));
        }

        s1 += sad_sum(vs1);
        s2 += lane_sum(_mm_add_epi32(vs2, _mm_slli_epi32::<4>(vps)));
        for _ in 0..(n & 15) {
            s1 += *buf as u32;
            s2 += s1;
            buf = buf.add(1);
        }
        s1 %= MODULUS;
        s2 %= MODULUS;
    }

    (s1 as c_ulong) | ((s2 as c_ulong) << 16)
}

/// Updates an Adler-32 checksum, or returns its initial value for a null buffer.
///
/// # Safety
/// If `buf` is non-null and `len` is nonzero, `buf` must be readable for `len`
/// consecutive bytes within one allocation.
#[no_mangle]
pub unsafe extern "C" fn adler32_z(adler: c_ulong, mut buf: *const u8, mut len: usize) -> c_ulong {
    if buf.is_null() {
        return 1;
    }

    let mut s1 = adler & 0xffff;
    let mut s2 = (adler >> 16) & 0xffff;

    if len == 1 {
        s1 += *buf as c_ulong;
        if s1 >= BASE {
            s1 -= BASE;
        }
        s2 += s1;
        if s2 >= BASE {
            s2 -= BASE;
            if s2 >= BASE {
                s2 -= BASE;
            }
        }
        return s1 | (s2 << 16);
    }

    if len < 16 {
        for i in 0..len {
            s1 += *buf.add(i) as c_ulong;
            s2 += s1;
        }
        if s1 >= BASE {
            s1 -= BASE;
        }
        s2 %= BASE;
        return s1 | (s2 << 16);
    }

    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    if len >= 32 && std::arch::is_x86_feature_detected!("ssse3") {
        if s1 >= BASE {
            s1 -= BASE;
        }
        if s2 >= BASE {
            s2 -= BASE;
        }
        return adler32_ssse3(s1 | (s2 << 16), buf, len);
    }

    while len != 0 {
        let n = len.min(NMAX);
        len -= n;
        for _ in 0..(n / 16) {
            for i in 0..16 {
                s1 = s1.wrapping_add(*buf.add(i) as c_ulong);
                s2 = s2.wrapping_add(s1);
            }
            buf = buf.add(16);
        }
        for _ in 0..(n & 15) {
            s1 = s1.wrapping_add(*buf as c_ulong);
            s2 = s2.wrapping_add(s1);
            buf = buf.add(1);
        }
        s1 %= BASE;
        s2 %= BASE;
    }

    s1 | (s2 << 16)
}

/// # Safety
/// If `buf` is non-null and `len` is nonzero, `buf` must be readable for `len`
/// consecutive bytes within one allocation.
#[no_mangle]
pub unsafe extern "C" fn adler32(adler: c_ulong, buf: *const u8, len: c_uint) -> c_ulong {
    adler32_z(adler, buf, len as usize)
}

#[inline]
fn combine(adler1: c_ulong, adler2: c_ulong, len2: i64) -> c_ulong {
    if len2 < 0 {
        return 0xffff_ffff;
    }

    let rem = (len2 % BASE as i64) as c_ulong;
    let mut s1 = adler1 & 0xffff;
    let mut s2 = (rem * s1) % BASE;
    s1 += (adler2 & 0xffff) + BASE - 1;
    s2 += ((adler1 >> 16) & 0xffff) + ((adler2 >> 16) & 0xffff) + BASE - rem;

    if s1 >= BASE {
        s1 -= BASE;
    }
    if s1 >= BASE {
        s1 -= BASE;
    }
    if s2 >= (BASE << 1) {
        s2 -= BASE << 1;
    }
    if s2 >= BASE {
        s2 -= BASE;
    }

    s1 | (s2 << 16)
}

#[no_mangle]
pub extern "C" fn adler32_combine(adler1: c_ulong, adler2: c_ulong, len2: c_long) -> c_ulong {
    combine(adler1, adler2, i64::from(len2))
}

#[no_mangle]
pub extern "C" fn adler32_combine64(adler1: c_ulong, adler2: c_ulong, len2: i64) -> c_ulong {
    combine(adler1, adler2, len2)
}

#[no_mangle]
pub extern "C" fn adler32_simd_built() -> c_int {
    cfg!(any(target_arch = "x86", target_arch = "x86_64")) as c_int
}
