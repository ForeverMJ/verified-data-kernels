#![crate_type = "cdylib"]

use std::{ffi::c_void, slice};

const PRIME32_1: u32 = 0x9E37_79B1;
const PRIME32_2: u32 = 0x85EB_CA77;
const PRIME32_3: u32 = 0xC2B2_AE3D;
const PRIME32_4: u32 = 0x27D4_EB2F;
const PRIME32_5: u32 = 0x1656_67B1;

const PRIME64_1: u64 = 0x9E37_79B1_85EB_CA87;
const PRIME64_2: u64 = 0xC2B2_AE3D_27D4_EB4F;
const PRIME64_3: u64 = 0x1656_67B1_9E37_79F9;
const PRIME64_4: u64 = 0x85EB_CA77_C2B2_AE63;
const PRIME64_5: u64 = 0x27D4_EB2F_1656_67C5;

#[inline]
fn read_le32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[..4].try_into().unwrap())
}

#[inline]
fn read_le64(bytes: &[u8]) -> u64 {
    u64::from_le_bytes(bytes[..8].try_into().unwrap())
}

#[inline]
fn round32(acc: u32, word: u32) -> u32 {
    acc.wrapping_add(word.wrapping_mul(PRIME32_2))
        .rotate_left(13)
        .wrapping_mul(PRIME32_1)
}

#[inline]
fn round64(acc: u64, word: u64) -> u64 {
    acc.wrapping_add(word.wrapping_mul(PRIME64_2))
        .rotate_left(31)
        .wrapping_mul(PRIME64_1)
}

/// Computes the XXH32 hash of `len` bytes using `seed`.
///
/// # Safety
/// If `len` is nonzero, `input` must point to `len` initialized, readable bytes
/// within a single allocation, `len` must not exceed `isize::MAX`, and the bytes
/// must not be mutated during the call. No alignment is required. When `len`
/// is zero, `input` may be null.
#[no_mangle]
pub unsafe extern "C" fn XXH32(input: *const c_void, len: usize, seed: u32) -> u32 {
    let bytes = if len == 0 {
        &[][..]
    } else {
        unsafe { slice::from_raw_parts(input.cast::<u8>(), len) }
    };

    let mut stripes = bytes.chunks_exact(16);
    let mut hash = if len >= 16 {
        let mut a0 = seed.wrapping_add(PRIME32_1).wrapping_add(PRIME32_2);
        let mut a1 = seed.wrapping_add(PRIME32_2);
        let mut a2 = seed;
        let mut a3 = seed.wrapping_sub(PRIME32_1);

        for stripe in &mut stripes {
            a0 = round32(a0, read_le32(stripe));
            a1 = round32(a1, read_le32(&stripe[4..]));
            a2 = round32(a2, read_le32(&stripe[8..]));
            a3 = round32(a3, read_le32(&stripe[12..]));
        }

        a0.rotate_left(1)
            .wrapping_add(a1.rotate_left(7))
            .wrapping_add(a2.rotate_left(12))
            .wrapping_add(a3.rotate_left(18))
    } else {
        seed.wrapping_add(PRIME32_5)
    };

    hash = hash.wrapping_add(len as u32);

    let mut words = stripes.remainder().chunks_exact(4);
    for word in &mut words {
        hash = hash
            .wrapping_add(read_le32(word).wrapping_mul(PRIME32_3))
            .rotate_left(17)
            .wrapping_mul(PRIME32_4);
    }
    for &byte in words.remainder() {
        hash = hash
            .wrapping_add(u32::from(byte).wrapping_mul(PRIME32_5))
            .rotate_left(11)
            .wrapping_mul(PRIME32_1);
    }

    hash ^= hash >> 15;
    hash = hash.wrapping_mul(PRIME32_2);
    hash ^= hash >> 13;
    hash = hash.wrapping_mul(PRIME32_3);
    hash ^ (hash >> 16)
}

/// Computes the XXH64 hash of `len` bytes using `seed`.
///
/// # Safety
/// If `len` is nonzero, `input` must point to `len` initialized, readable bytes
/// within a single allocation, `len` must not exceed `isize::MAX`, and the bytes
/// must not be mutated during the call. No alignment is required. When `len`
/// is zero, `input` may be null.
#[no_mangle]
pub unsafe extern "C" fn XXH64(input: *const c_void, len: usize, seed: u64) -> u64 {
    let bytes = if len == 0 {
        &[][..]
    } else {
        unsafe { slice::from_raw_parts(input.cast::<u8>(), len) }
    };

    let mut stripes = bytes.chunks_exact(32);
    let mut hash = if len >= 32 {
        let mut a0 = seed.wrapping_add(PRIME64_1).wrapping_add(PRIME64_2);
        let mut a1 = seed.wrapping_add(PRIME64_2);
        let mut a2 = seed;
        let mut a3 = seed.wrapping_sub(PRIME64_1);

        for stripe in &mut stripes {
            a0 = round64(a0, read_le64(stripe));
            a1 = round64(a1, read_le64(&stripe[8..]));
            a2 = round64(a2, read_le64(&stripe[16..]));
            a3 = round64(a3, read_le64(&stripe[24..]));
        }

        let mut merged = a0
            .rotate_left(1)
            .wrapping_add(a1.rotate_left(7))
            .wrapping_add(a2.rotate_left(12))
            .wrapping_add(a3.rotate_left(18));
        for acc in [a0, a1, a2, a3] {
            merged = (merged ^ round64(0, acc))
                .wrapping_mul(PRIME64_1)
                .wrapping_add(PRIME64_4);
        }
        merged
    } else {
        seed.wrapping_add(PRIME64_5)
    };

    hash = hash.wrapping_add(len as u64);

    let mut words = stripes.remainder().chunks_exact(8);
    for word in &mut words {
        hash ^= round64(0, read_le64(word));
        hash = hash
            .rotate_left(27)
            .wrapping_mul(PRIME64_1)
            .wrapping_add(PRIME64_4);
    }

    let mut tail = words.remainder();
    if tail.len() >= 4 {
        hash ^= u64::from(read_le32(tail)).wrapping_mul(PRIME64_1);
        hash = hash
            .rotate_left(23)
            .wrapping_mul(PRIME64_2)
            .wrapping_add(PRIME64_3);
        tail = &tail[4..];
    }
    for &byte in tail {
        hash ^= u64::from(byte).wrapping_mul(PRIME64_5);
        hash = hash.rotate_left(11).wrapping_mul(PRIME64_1);
    }

    hash ^= hash >> 33;
    hash = hash.wrapping_mul(PRIME64_2);
    hash ^= hash >> 29;
    hash = hash.wrapping_mul(PRIME64_3);
    hash ^ (hash >> 32)
}
