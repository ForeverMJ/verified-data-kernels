#![allow(non_camel_case_types, non_snake_case)]

use std::ffi::{c_uint, c_void};
use std::mem::size_of;
use std::ptr;

pub type XXH_errorcode = c_uint;
pub type XXH32_hash_t = u32;
pub type XXH64_hash_t = u64;

const XXH_OK: XXH_errorcode = 0;

#[repr(C)]
pub struct XXH32_state_t {
    pub total_len_32: u32,
    pub large_len: u32,
    pub v: [u32; 4],
    pub mem32: [u32; 4],
    pub memsize: u32,
    pub reserved: u32,
}

#[repr(C)]
pub struct XXH64_state_t {
    pub total_len: u64,
    pub v: [u64; 4],
    pub mem64: [u64; 4],
    pub memsize: u32,
    pub reserved32: u32,
    pub reserved64: u64,
}

#[repr(C)]
pub struct XXH32_canonical_t {
    pub digest: [u8; 4],
}

#[repr(C)]
pub struct XXH64_canonical_t {
    pub digest: [u8; 8],
}

const _: [(); 48] = [(); size_of::<XXH32_state_t>()];
const _: [(); 88] = [(); size_of::<XXH64_state_t>()];

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

const P32_1: u32 = 0x9E37_79B1;
const P32_2: u32 = 0x85EB_CA77;
const P32_3: u32 = 0xC2B2_AE3D;
const P32_4: u32 = 0x27D4_EB2F;
const P32_5: u32 = 0x1656_67B1;

const P64_1: u64 = 0x9E37_79B1_85EB_CA87;
const P64_2: u64 = 0xC2B2_AE3D_27D4_EB4F;
const P64_3: u64 = 0x1656_67B1_9E37_79F9;
const P64_4: u64 = 0x85EB_CA77_C2B2_AE63;
const P64_5: u64 = 0x27D4_EB2F_1656_67C5;

#[inline(always)]
unsafe fn read_le32(p: *const u8) -> u32 {
    u32::from_le(p.cast::<u32>().read_unaligned())
}

#[inline(always)]
unsafe fn read_le64(p: *const u8) -> u64 {
    u64::from_le(p.cast::<u64>().read_unaligned())
}

#[inline]
fn init32(seed: u32) -> [u32; 4] {
    [
        seed.wrapping_add(P32_1).wrapping_add(P32_2),
        seed.wrapping_add(P32_2),
        seed,
        seed.wrapping_sub(P32_1),
    ]
}

#[inline]
fn init64(seed: u64) -> [u64; 4] {
    [
        seed.wrapping_add(P64_1).wrapping_add(P64_2),
        seed.wrapping_add(P64_2),
        seed,
        seed.wrapping_sub(P64_1),
    ]
}

#[inline(always)]
fn round32(acc: u32, input: u32) -> u32 {
    acc.wrapping_add(input.wrapping_mul(P32_2))
        .rotate_left(13)
        .wrapping_mul(P32_1)
}

#[inline(always)]
fn round64(acc: u64, input: u64) -> u64 {
    acc.wrapping_add(input.wrapping_mul(P64_2))
        .rotate_left(31)
        .wrapping_mul(P64_1)
}

#[inline(always)]
unsafe fn stripe32(v: *mut [u32; 4], p: *const u8) {
    let v = v.cast::<u32>();
    for i in 0..4 {
        let lane = v.add(i);
        lane.write(round32(lane.read(), read_le32(p.add(i * 4))));
    }
}

#[inline(always)]
unsafe fn stripe64(v: *mut [u64; 4], p: *const u8) {
    let v = v.cast::<u64>();
    for i in 0..4 {
        let lane = v.add(i);
        lane.write(round64(lane.read(), read_le64(p.add(i * 8))));
    }
}

#[inline]
fn combine32(v: [u32; 4]) -> u32 {
    v[0].rotate_left(1)
        .wrapping_add(v[1].rotate_left(7))
        .wrapping_add(v[2].rotate_left(12))
        .wrapping_add(v[3].rotate_left(18))
}

#[inline]
fn combine64(v: [u64; 4]) -> u64 {
    let mut h = v[0].rotate_left(1)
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
        h = h.wrapping_add(read_le32(p).wrapping_mul(P32_3))
            .rotate_left(17)
            .wrapping_mul(P32_4);
        p = p.add(4);
        remaining -= 4;
    }
    while remaining != 0 {
        h = h.wrapping_add(u32::from(p.read()).wrapping_mul(P32_5))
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
        h ^= round64(0, read_le64(p));
        h = h.rotate_left(27).wrapping_mul(P64_1).wrapping_add(P64_4);
        p = p.add(8);
        remaining -= 8;
    }
    if remaining >= 4 {
        h ^= u64::from(read_le32(p)).wrapping_mul(P64_1);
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

#[inline(always)]
unsafe fn update_stripes<const N: usize, V, F>(
    v: *mut V,
    buffer: *mut u8,
    memsize: *mut u32,
    mut p: *const u8,
    mut remaining: usize,
    mut stripe: F,
) where
    F: FnMut(*mut V, *const u8),
{
    let buffered = memsize.read() as usize;
    let needed = N - buffered;
    if remaining < needed {
        if remaining != 0 {
            ptr::copy_nonoverlapping(p, buffer.add(buffered), remaining);
        }
        memsize.write((buffered + remaining) as u32);
        return;
    }

    if buffered != 0 {
        ptr::copy_nonoverlapping(p, buffer.add(buffered), needed);
        stripe(v, buffer);
        p = p.add(needed);
        remaining -= needed;
        memsize.write(0);
    }

    while remaining >= N {
        stripe(v, p);
        p = p.add(N);
        remaining -= N;
    }

    if remaining != 0 {
        ptr::copy_nonoverlapping(p, buffer, remaining);
        memsize.write(remaining as u32);
    }
}

#[no_mangle]
pub extern "C" fn ZSTD_XXH_versionNumber() -> c_uint {
    802
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_XXH32(
    input: *const c_void,
    len: usize,
    seed: XXH32_hash_t,
) -> XXH32_hash_t {
    let mut p = input.cast::<u8>();
    let h = if len >= 16 {
        let mut v = init32(seed);
        for _ in 0..len / 16 {
            stripe32(&mut v, p);
            p = p.add(16);
        }
        combine32(v)
    } else {
        seed.wrapping_add(P32_5)
    };
    finalize32(h.wrapping_add(len as u32), p, len)
}

#[no_mangle]
pub extern "C" fn ZSTD_XXH32_createState() -> *mut XXH32_state_t {
    unsafe { malloc(size_of::<XXH32_state_t>()).cast() }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_XXH32_freeState(state: *mut XXH32_state_t) -> XXH_errorcode {
    free(state.cast());
    XXH_OK
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_XXH32_copyState(
    dst: *mut XXH32_state_t,
    src: *const XXH32_state_t,
) {
    ptr::copy(src, dst, 1);
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_XXH32_reset(
    state: *mut XXH32_state_t,
    seed: XXH32_hash_t,
) -> XXH_errorcode {
    state.write_bytes(0, 1);
    ptr::addr_of_mut!((*state).v).write(init32(seed));
    XXH_OK
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_XXH32_update(
    state: *mut XXH32_state_t,
    input: *const c_void,
    len: usize,
) -> XXH_errorcode {
    if input.is_null() {
        return XXH_OK;
    }

    let total = (*state).total_len_32.wrapping_add(len as u32);
    (*state).total_len_32 = total;
    (*state).large_len |= ((len >= 16) | (total >= 16)) as u32;

    update_stripes::<16, _, _>(
        ptr::addr_of_mut!((*state).v),
        ptr::addr_of_mut!((*state).mem32).cast::<u8>(),
        ptr::addr_of_mut!((*state).memsize),
        input.cast(),
        len,
        |v, p| stripe32(v, p),
    );
    XXH_OK
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_XXH32_digest(state: *const XXH32_state_t) -> XXH32_hash_t {
    let h = if (*state).large_len != 0 {
        combine32((*state).v)
    } else {
        (*state).v[2].wrapping_add(P32_5)
    };
    finalize32(
        h.wrapping_add((*state).total_len_32),
        ptr::addr_of!((*state).mem32).cast::<u8>(),
        (*state).memsize as usize,
    )
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_XXH32_canonicalFromHash(
    dst: *mut XXH32_canonical_t,
    hash: XXH32_hash_t,
) {
    dst.write(XXH32_canonical_t {
        digest: hash.to_be_bytes(),
    });
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_XXH32_hashFromCanonical(
    src: *const XXH32_canonical_t,
) -> XXH32_hash_t {
    u32::from_be((*src).digest.as_ptr().cast::<u32>().read_unaligned())
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_XXH64(
    input: *const c_void,
    len: usize,
    seed: XXH64_hash_t,
) -> XXH64_hash_t {
    let mut p = input.cast::<u8>();
    let h = if len >= 32 {
        let mut v = init64(seed);
        for _ in 0..len / 32 {
            stripe64(&mut v, p);
            p = p.add(32);
        }
        combine64(v)
    } else {
        seed.wrapping_add(P64_5)
    };
    finalize64(h.wrapping_add(len as u64), p, len)
}

#[no_mangle]
pub extern "C" fn ZSTD_XXH64_createState() -> *mut XXH64_state_t {
    unsafe { malloc(size_of::<XXH64_state_t>()).cast() }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_XXH64_freeState(state: *mut XXH64_state_t) -> XXH_errorcode {
    free(state.cast());
    XXH_OK
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_XXH64_copyState(
    dst: *mut XXH64_state_t,
    src: *const XXH64_state_t,
) {
    ptr::copy(src, dst, 1);
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_XXH64_reset(
    state: *mut XXH64_state_t,
    seed: XXH64_hash_t,
) -> XXH_errorcode {
    state.write_bytes(0, 1);
    ptr::addr_of_mut!((*state).v).write(init64(seed));
    XXH_OK
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_XXH64_update(
    state: *mut XXH64_state_t,
    input: *const c_void,
    len: usize,
) -> XXH_errorcode {
    if input.is_null() {
        return XXH_OK;
    }

    (*state).total_len = (*state).total_len.wrapping_add(len as u64);
    update_stripes::<32, _, _>(
        ptr::addr_of_mut!((*state).v),
        ptr::addr_of_mut!((*state).mem64).cast::<u8>(),
        ptr::addr_of_mut!((*state).memsize),
        input.cast(),
        len,
        |v, p| stripe64(v, p),
    );
    XXH_OK
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_XXH64_digest(state: *const XXH64_state_t) -> XXH64_hash_t {
    let total = (*state).total_len;
    let h = if total >= 32 {
        combine64((*state).v)
    } else {
        (*state).v[2].wrapping_add(P64_5)
    };
    finalize64(
        h.wrapping_add(total),
        ptr::addr_of!((*state).mem64).cast::<u8>(),
        total as usize,
    )
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_XXH64_canonicalFromHash(
    dst: *mut XXH64_canonical_t,
    hash: XXH64_hash_t,
) {
    dst.write(XXH64_canonical_t {
        digest: hash.to_be_bytes(),
    });
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_XXH64_hashFromCanonical(
    src: *const XXH64_canonical_t,
) -> XXH64_hash_t {
    u64::from_be((*src).digest.as_ptr().cast::<u64>().read_unaligned())
}
