/*
 * xxHash - Fast Hash algorithm
 * Copyright (C) 2012-2016, Yann Collet
 *
 * BSD 2-Clause License (http://www.opensource.org/licenses/bsd-license.php)
 *
 * Redistribution and use in source and binary forms, with or without
 * modification, are permitted provided that the following conditions are met:
 *
 * 1. Redistributions of source code must retain the above copyright notice,
 *    this list of conditions and the following disclaimer.
 * 2. Redistributions in binary form must reproduce the above copyright notice,
 *    this list of conditions and the following disclaimer in the documentation
 *    and/or other materials provided with the distribution.
 *
 * THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
 * AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
 * IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
 * ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
 * LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
 * CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
 * SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
 * INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
 * CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
 * ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 * POSSIBILITY OF SUCH DAMAGE.
 *
 * xxHash homepage: http://www.xxhash.com
 * xxHash source repository: https://github.com/Cyan4973/xxHash
 */

#![crate_type = "cdylib"]
#![allow(non_camel_case_types, non_snake_case)]

use std::ffi::{c_uint, c_ulonglong, c_void};
use std::mem::size_of;
use std::ptr::{self, addr_of, addr_of_mut};

pub type XXH_errorcode = c_uint;
pub type XXH32_hash_t = c_uint;
pub type XXH64_hash_t = c_ulonglong;

pub const XXH_OK: XXH_errorcode = 0;
pub const XXH_ERROR: XXH_errorcode = 1;

#[repr(C)]
pub struct XXH32_state_s {
    pub total_len_32: u32,
    pub large_len: u32,
    pub v1: u32,
    pub v2: u32,
    pub v3: u32,
    pub v4: u32,
    pub mem32: [u32; 4],
    pub memsize: u32,
    pub reserved: u32,
}

#[repr(C)]
pub struct XXH64_state_s {
    pub total_len: u64,
    pub v1: u64,
    pub v2: u64,
    pub v3: u64,
    pub v4: u64,
    pub mem64: [u64; 4],
    pub memsize: u32,
    pub reserved: [u32; 2],
}

pub type XXH32_state_t = XXH32_state_s;
pub type XXH64_state_t = XXH64_state_s;

#[repr(C)]
pub struct XXH32_canonical_t {
    pub digest: [u8; 4],
}

#[repr(C)]
pub struct XXH64_canonical_t {
    pub digest: [u8; 8],
}

// Use the platform C allocator to preserve compatibility with malloc/free.
extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

const P32_1: u32 = 2_654_435_761;
const P32_2: u32 = 2_246_822_519;
const P32_3: u32 = 3_266_489_917;
const P32_4: u32 = 668_265_263;
const P32_5: u32 = 374_761_393;

const P64_1: u64 = 11_400_714_785_074_694_791;
const P64_2: u64 = 14_029_467_366_897_019_727;
const P64_3: u64 = 1_609_587_929_392_839_161;
const P64_4: u64 = 9_650_029_242_287_828_579;
const P64_5: u64 = 2_870_177_450_012_600_261;

#[inline]
unsafe fn read32(p: *const u8) -> u32 {
    u32::from_le(p.cast::<u32>().read_unaligned())
}

#[inline]
unsafe fn read64(p: *const u8) -> u64 {
    u64::from_le(p.cast::<u64>().read_unaligned())
}

#[inline]
fn seed32(seed: u32) -> [u32; 4] {
    [
        seed.wrapping_add(P32_1).wrapping_add(P32_2),
        seed.wrapping_add(P32_2),
        seed,
        seed.wrapping_sub(P32_1),
    ]
}

#[inline]
fn seed64(seed: u64) -> [u64; 4] {
    [
        seed.wrapping_add(P64_1).wrapping_add(P64_2),
        seed.wrapping_add(P64_2),
        seed,
        seed.wrapping_sub(P64_1),
    ]
}

#[inline]
fn round32(acc: u32, word: u32) -> u32 {
    acc.wrapping_add(word.wrapping_mul(P32_2))
        .rotate_left(13)
        .wrapping_mul(P32_1)
}

#[inline]
fn round64(acc: u64, word: u64) -> u64 {
    acc.wrapping_add(word.wrapping_mul(P64_2))
        .rotate_left(31)
        .wrapping_mul(P64_1)
}

#[inline]
unsafe fn stripe32(v: [u32; 4], p: *const u8) -> [u32; 4] {
    [
        round32(v[0], read32(p)),
        round32(v[1], read32(p.add(4))),
        round32(v[2], read32(p.add(8))),
        round32(v[3], read32(p.add(12))),
    ]
}

#[inline]
unsafe fn stripe64(v: [u64; 4], p: *const u8) -> [u64; 4] {
    [
        round64(v[0], read64(p)),
        round64(v[1], read64(p.add(8))),
        round64(v[2], read64(p.add(16))),
        round64(v[3], read64(p.add(24))),
    ]
}

#[inline]
fn combine32([v1, v2, v3, v4]: [u32; 4]) -> u32 {
    v1.rotate_left(1)
        .wrapping_add(v2.rotate_left(7))
        .wrapping_add(v3.rotate_left(12))
        .wrapping_add(v4.rotate_left(18))
}

#[inline]
fn combine64(v: [u64; 4]) -> u64 {
    let mut h = v[0]
        .rotate_left(1)
        .wrapping_add(v[1].rotate_left(7))
        .wrapping_add(v[2].rotate_left(12))
        .wrapping_add(v[3].rotate_left(18));

    for lane in v {
        h = (h ^ round64(0, lane))
            .wrapping_mul(P64_1)
            .wrapping_add(P64_4);
    }
    h
}

#[inline]
unsafe fn finalize32(mut h: u32, mut p: *const u8, len: usize) -> u32 {
    let mut remaining = len & 15;
    while remaining >= 4 {
        h = h
            .wrapping_add(read32(p).wrapping_mul(P32_3))
            .rotate_left(17)
            .wrapping_mul(P32_4);
        p = p.add(4);
        remaining -= 4;
    }
    while remaining != 0 {
        h = h
            .wrapping_add(u32::from(p.read()).wrapping_mul(P32_5))
            .rotate_left(11)
            .wrapping_mul(P32_1);
        p = p.add(1);
        remaining -= 1;
    }

    h ^= h >> 15;
    h = h.wrapping_mul(P32_2);
    h ^= h >> 13;
    h = h.wrapping_mul(P32_3);
    h ^ (h >> 16)
}

#[inline]
unsafe fn finalize64(mut h: u64, mut p: *const u8, len: usize) -> u64 {
    let mut remaining = len & 31;
    while remaining >= 8 {
        h ^= round64(0, read64(p));
        h = h.rotate_left(27).wrapping_mul(P64_1).wrapping_add(P64_4);
        p = p.add(8);
        remaining -= 8;
    }
    if remaining >= 4 {
        h ^= u64::from(read32(p)).wrapping_mul(P64_1);
        h = h.rotate_left(23).wrapping_mul(P64_2).wrapping_add(P64_3);
        p = p.add(4);
        remaining -= 4;
    }
    while remaining != 0 {
        h ^= u64::from(p.read()).wrapping_mul(P64_5);
        h = h.rotate_left(11).wrapping_mul(P64_1);
        p = p.add(1);
        remaining -= 1;
    }

    h ^= h >> 33;
    h = h.wrapping_mul(P64_2);
    h ^= h >> 29;
    h = h.wrapping_mul(P64_3);
    h ^ (h >> 32)
}

#[no_mangle]
pub extern "C" fn XXH_versionNumber() -> c_uint {
    605
}

/// # Safety
/// `input` must be readable for `len` initialized bytes when `len` is nonzero.
#[no_mangle]
pub unsafe extern "C" fn XXH32(
    input: *const c_void,
    len: usize,
    seed: XXH32_hash_t,
) -> XXH32_hash_t {
    let mut p = input.cast::<u8>();
    let mut remaining = len;
    let h = if remaining >= 16 {
        let mut v = seed32(seed);
        while remaining >= 16 {
            v = stripe32(v, p);
            p = p.add(16);
            remaining -= 16;
        }
        combine32(v)
    } else {
        seed.wrapping_add(P32_5)
    };
    finalize32(h.wrapping_add(len as u32), p, remaining)
}

/// # Safety
/// `input` must be readable for `len` initialized bytes when `len` is nonzero.
#[no_mangle]
pub unsafe extern "C" fn XXH64(
    input: *const c_void,
    len: usize,
    seed: XXH64_hash_t,
) -> XXH64_hash_t {
    let mut p = input.cast::<u8>();
    let mut remaining = len;
    let h = if remaining >= 32 {
        let mut v = seed64(seed);
        while remaining >= 32 {
            v = stripe64(v, p);
            p = p.add(32);
            remaining -= 32;
        }
        combine64(v)
    } else {
        seed.wrapping_add(P64_5)
    };
    finalize64(h.wrapping_add(len as u64), p, remaining)
}

#[no_mangle]
pub extern "C" fn XXH32_createState() -> *mut XXH32_state_t {
    unsafe { malloc(size_of::<XXH32_state_t>()).cast() }
}

#[no_mangle]
pub extern "C" fn XXH64_createState() -> *mut XXH64_state_t {
    unsafe { malloc(size_of::<XXH64_state_t>()).cast() }
}

/// # Safety
/// `state` must be null or a live allocation that can be released by C `free`.
#[no_mangle]
pub unsafe extern "C" fn XXH32_freeState(state: *mut XXH32_state_t) -> XXH_errorcode {
    free(state.cast());
    XXH_OK
}

/// # Safety
/// `state` must be null or a live allocation that can be released by C `free`.
#[no_mangle]
pub unsafe extern "C" fn XXH64_freeState(state: *mut XXH64_state_t) -> XXH_errorcode {
    free(state.cast());
    XXH_OK
}

/// # Safety
/// `src` must be readable and `dst` writable for a full state object.
#[no_mangle]
pub unsafe extern "C" fn XXH32_copyState(dst: *mut XXH32_state_t, src: *const XXH32_state_t) {
    ptr::copy(src.cast::<u8>(), dst.cast::<u8>(), size_of::<XXH32_state_t>());
}

/// # Safety
/// `src` must be readable and `dst` writable for a full state object.
#[no_mangle]
pub unsafe extern "C" fn XXH64_copyState(dst: *mut XXH64_state_t, src: *const XXH64_state_t) {
    ptr::copy(src.cast::<u8>(), dst.cast::<u8>(), size_of::<XXH64_state_t>());
}

/// # Safety
/// `state` must point to writable storage for a full state object.
#[no_mangle]
pub unsafe extern "C" fn XXH32_reset(
    state: *mut XXH32_state_t,
    seed: XXH32_hash_t,
) -> XXH_errorcode {
    let [v1, v2, v3, v4] = seed32(seed);
    ptr::write_bytes(
        state.cast::<u8>(),
        0,
        size_of::<XXH32_state_t>() - size_of::<u32>(),
    );
    addr_of_mut!((*state).v1).write_unaligned(v1);
    addr_of_mut!((*state).v2).write_unaligned(v2);
    addr_of_mut!((*state).v3).write_unaligned(v3);
    addr_of_mut!((*state).v4).write_unaligned(v4);
    XXH_OK
}

/// # Safety
/// `state` must point to writable storage for a full state object.
#[no_mangle]
pub unsafe extern "C" fn XXH64_reset(
    state: *mut XXH64_state_t,
    seed: XXH64_hash_t,
) -> XXH_errorcode {
    let [v1, v2, v3, v4] = seed64(seed);
    // Upstream uses sizeof(state) - sizeof(reserved), which includes
    // reserved[0] in the cleared prefix when the state has four tail pad bytes.
    ptr::write_bytes(
        state.cast::<u8>(),
        0,
        size_of::<XXH64_state_t>() - size_of::<[u32; 2]>(),
    );
    addr_of_mut!((*state).v1).write_unaligned(v1);
    addr_of_mut!((*state).v2).write_unaligned(v2);
    addr_of_mut!((*state).v3).write_unaligned(v3);
    addr_of_mut!((*state).v4).write_unaligned(v4);
    XXH_OK
}

// The caller handles updates that do not complete a stripe. Keep the bytes
// from a completed buffered stripe except where the new tail overwrites them.
#[inline]
unsafe fn consume_stripes<W: Copy, const STRIPE: usize>(
    mut v: [W; 4],
    buffer: *mut u8,
    buffered: usize,
    mut input: *const u8,
    mut len: usize,
    mut stripe: impl FnMut([W; 4], *const u8) -> [W; 4],
) -> ([W; 4], u32) {
    if buffered != 0 {
        let needed = STRIPE - buffered;
        ptr::copy_nonoverlapping(input, buffer.add(buffered), needed);
        v = stripe(v, buffer);
        input = input.add(needed);
        len -= needed;
    }

    while len >= STRIPE {
        v = stripe(v, input);
        input = input.add(STRIPE);
        len -= STRIPE;
    }

    if len != 0 {
        ptr::copy_nonoverlapping(input, buffer, len);
    }
    (v, len as u32)
}

/// # Safety
/// For nonnull `input`, `state` must be an aligned, writable state initialized
/// by reset or copied from a valid state, and `input` must be readable for
/// `len` initialized bytes without overlapping the state.
#[no_mangle]
pub unsafe extern "C" fn XXH32_update(
    state: *mut XXH32_state_t,
    input: *const c_void,
    len: usize,
) -> XXH_errorcode {
    if input.is_null() {
        return XXH_ERROR;
    }

    let total = (*state).total_len_32.wrapping_add(len as u32);
    (*state).total_len_32 = total;
    (*state).large_len |= u32::from(len >= 16 || total >= 16);

    let buffered = (*state).memsize as usize;
    let buffer = addr_of_mut!((*state).mem32).cast::<u8>();
    let input = input.cast::<u8>();

    if len < 16 - buffered {
        if len != 0 {
            ptr::copy_nonoverlapping(input, buffer.add(buffered), len);
        }
        (*state).memsize = (buffered + len) as u32;
    } else {
        let v = [(*state).v1, (*state).v2, (*state).v3, (*state).v4];
        let ([v1, v2, v3, v4], memsize) =
            consume_stripes::<u32, 16>(v, buffer, buffered, input, len, |v, p| stripe32(v, p));
        (*state).v1 = v1;
        (*state).v2 = v2;
        (*state).v3 = v3;
        (*state).v4 = v4;
        (*state).memsize = memsize;
    }
    XXH_OK
}

/// # Safety
/// For nonnull `input`, `state` must be an aligned, writable state initialized
/// by reset or copied from a valid state, and `input` must be readable for
/// `len` initialized bytes without overlapping the state.
#[no_mangle]
pub unsafe extern "C" fn XXH64_update(
    state: *mut XXH64_state_t,
    input: *const c_void,
    len: usize,
) -> XXH_errorcode {
    if input.is_null() {
        return XXH_ERROR;
    }

    (*state).total_len = (*state).total_len.wrapping_add(len as u64);

    let buffered = (*state).memsize as usize;
    let buffer = addr_of_mut!((*state).mem64).cast::<u8>();
    let input = input.cast::<u8>();

    if len < 32 - buffered {
        if len != 0 {
            ptr::copy_nonoverlapping(input, buffer.add(buffered), len);
        }
        (*state).memsize = (buffered + len) as u32;
    } else {
        let v = [(*state).v1, (*state).v2, (*state).v3, (*state).v4];
        let ([v1, v2, v3, v4], memsize) =
            consume_stripes::<u64, 32>(v, buffer, buffered, input, len, |v, p| stripe64(v, p));
        (*state).v1 = v1;
        (*state).v2 = v2;
        (*state).v3 = v3;
        (*state).v4 = v4;
        (*state).memsize = memsize;
    }
    XXH_OK
}

/// # Safety
/// `state` must point to an aligned, valid streaming state readable during the call.
#[no_mangle]
pub unsafe extern "C" fn XXH32_digest(state: *const XXH32_state_t) -> XXH32_hash_t {
    let h = if (*state).large_len != 0 {
        combine32([(*state).v1, (*state).v2, (*state).v3, (*state).v4])
    } else {
        (*state).v3.wrapping_add(P32_5)
    };

    finalize32(
        h.wrapping_add((*state).total_len_32),
        addr_of!((*state).mem32).cast(),
        (*state).memsize as usize,
    )
}

/// # Safety
/// `state` must point to an aligned, valid streaming state readable during the call.
#[no_mangle]
pub unsafe extern "C" fn XXH64_digest(state: *const XXH64_state_t) -> XXH64_hash_t {
    let total = (*state).total_len;
    let h = if total >= 32 {
        combine64([(*state).v1, (*state).v2, (*state).v3, (*state).v4])
    } else {
        (*state).v3.wrapping_add(P64_5)
    };

    finalize64(
        h.wrapping_add(total),
        addr_of!((*state).mem64).cast(),
        total as usize,
    )
}

/// # Safety
/// `dst` must be writable for four bytes.
#[no_mangle]
pub unsafe extern "C" fn XXH32_canonicalFromHash(
    dst: *mut XXH32_canonical_t,
    hash: XXH32_hash_t,
) {
    dst.write(XXH32_canonical_t {
        digest: hash.to_be_bytes(),
    });
}

/// # Safety
/// `src` must be readable for four initialized bytes.
#[no_mangle]
pub unsafe extern "C" fn XXH32_hashFromCanonical(src: *const XXH32_canonical_t) -> XXH32_hash_t {
    u32::from_be(src.cast::<u32>().read_unaligned())
}

/// # Safety
/// `dst` must be writable for eight bytes.
#[no_mangle]
pub unsafe extern "C" fn XXH64_canonicalFromHash(
    dst: *mut XXH64_canonical_t,
    hash: XXH64_hash_t,
) {
    dst.write(XXH64_canonical_t {
        digest: hash.to_be_bytes(),
    });
}

/// # Safety
/// `src` must be readable for eight initialized bytes.
#[no_mangle]
pub unsafe extern "C" fn XXH64_hashFromCanonical(src: *const XXH64_canonical_t) -> XXH64_hash_t {
    u64::from_be(src.cast::<u64>().read_unaligned())
}
