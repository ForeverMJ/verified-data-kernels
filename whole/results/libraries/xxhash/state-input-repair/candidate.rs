#![allow(non_snake_case, non_camel_case_types)]

// Scalar xxHash, based on xxHash 0.8.5 by Yann Collet.
// Copyright (c) 2012-2021 Yann Collet. All rights reserved.
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions are met:
//
// * Redistributions of source code must retain the above copyright notice,
//   this list of conditions and the following disclaimer.
// * Redistributions in binary form must reproduce the above copyright notice,
//   this list of conditions and the following disclaimer in the documentation
//   and/or other materials provided with the distribution.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
// AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
// IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
// ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE
// LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
// CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
// SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
// INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
// CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
// ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
// POSSIBILITY OF SUCH DAMAGE.

use std::{
    alloc::{alloc, dealloc, Layout},
    ffi::{c_int, c_uint, c_void},
    mem::offset_of,
    num::Wrapping as W,
    ptr, slice,
};

pub type XXH_errorcode = c_int;
pub type XXH32_hash_t = u32;
pub type XXH64_hash_t = u64;
pub const XXH_OK: XXH_errorcode = 0;
pub const XXH_ERROR: XXH_errorcode = 1;

#[repr(C)]
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct XXH128_hash_t {
    pub low64: u64,
    pub high64: u64,
}

#[repr(C)]
pub struct XXH32_state_s {
    pub total_len_32: u32,
    pub large_len: u32,
    pub acc: [u32; 4],
    pub buffer: [u8; 16],
    pub bufferedSize: u32,
    pub reserved: u32,
}
pub type XXH32_state_t = XXH32_state_s;

#[repr(C)]
pub struct XXH64_state_s {
    pub total_len: u64,
    pub acc: [u64; 4],
    pub buffer: [u8; 32],
    pub bufferedSize: u32,
    pub reserved32: u32,
    pub reserved64: u64,
}
pub type XXH64_state_t = XXH64_state_s;

#[repr(C, align(64))]
pub struct XXH3_state_s {
    pub acc: [u64; 8],
    pub customSecret: [u8; 192],
    pub buffer: [u8; 256],
    pub bufferedSize: u32,
    pub useSeed: u32,
    pub nbStripesSoFar: usize,
    pub totalLen: u64,
    pub nbStripesPerBlock: usize,
    pub secretLimit: usize,
    pub seed: u64,
    pub reserved64: u64,
    pub extSecret: *const u8,
}
pub type XXH3_state_t = XXH3_state_s;

#[no_mangle]
pub extern "C" fn XXH_versionNumber() -> c_uint {
    805
}

// As in C, nonempty buffers must be valid for the stated length. In particular,
// an external streaming secret is borrowed until the state is reset or freed.
#[inline]
unsafe fn bytes<'a>(p: *const u8, n: usize) -> &'a [u8] {
    if n == 0 { &[] } else { slice::from_raw_parts(p, n) }
}

#[inline]
fn r32(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}

type U = W<u64>;

#[inline]
fn r64(b: &[u8], i: usize) -> U {
    W(u64::from_le_bytes(b[i..i + 8].try_into().unwrap()))
}

#[inline]
fn put64(b: &mut [u8], i: usize, v: U) {
    b[i..i + 8].copy_from_slice(&v.0.to_le_bytes());
}

#[inline]
fn new_state<T>() -> *mut T {
    unsafe { alloc(Layout::new::<T>()).cast() }
}

#[inline]
unsafe fn free_state<T>(p: *mut T) -> XXH_errorcode {
    if !p.is_null() {
        dealloc(p.cast(), Layout::new::<T>());
    }
    XXH_OK
}

macro_rules! state_ops {
    ($ty:ty, $free:ident, $copy:ident) => {
        #[no_mangle]
        pub unsafe extern "C" fn $free(p: *mut $ty) -> XXH_errorcode {
            free_state(p)
        }
        #[no_mangle]
        pub unsafe extern "C" fn $copy(dst: *mut $ty, src: *const $ty) {
            ptr::copy(src, dst, 1);
        }
    };
}

macro_rules! canonical {
    ($ty:ident, $word:ty, $n:expr, $to:ident, $from:ident) => {
        #[repr(C)]
        pub struct $ty {
            pub digest: [u8; $n],
        }
        #[no_mangle]
        pub unsafe extern "C" fn $to(dst: *mut $ty, h: $word) {
            dst.write($ty { digest: h.to_be_bytes() });
        }
        #[no_mangle]
        pub unsafe extern "C" fn $from(src: *const $ty) -> $word {
            <$word>::from_be_bytes((*src).digest)
        }
    };
}

canonical!(XXH32_canonical_t, u32, 4, XXH32_canonicalFromHash, XXH32_hashFromCanonical);
canonical!(XXH64_canonical_t, u64, 8, XXH64_canonicalFromHash, XXH64_hashFromCanonical);

#[repr(C)]
pub struct XXH128_canonical_t {
    pub digest: [u8; 16],
}

fn canonical128(h: XXH128_hash_t) -> XXH128_canonical_t {
    let mut digest = [0; 16];
    digest[..8].copy_from_slice(&h.high64.to_be_bytes());
    digest[8..].copy_from_slice(&h.low64.to_be_bytes());
    XXH128_canonical_t { digest }
}

#[no_mangle]
pub unsafe extern "C" fn XXH128_canonicalFromHash(dst: *mut XXH128_canonical_t, h: XXH128_hash_t) {
    dst.write(canonical128(h));
}

#[no_mangle]
pub unsafe extern "C" fn XXH128_hashFromCanonical(src: *const XXH128_canonical_t) -> XXH128_hash_t {
    let d = &(*src).digest;
    XXH128_hash_t {
        low64: u64::from_be_bytes(d[8..].try_into().unwrap()),
        high64: u64::from_be_bytes(d[..8].try_into().unwrap()),
    }
}

#[no_mangle]
pub extern "C" fn XXH128_isEqual(a: XXH128_hash_t, b: XXH128_hash_t) -> c_int {
    (a == b) as c_int
}

#[no_mangle]
pub unsafe extern "C" fn XXH128_cmp(a: *const c_void, b: *const c_void) -> c_int {
    let a = a.cast::<XXH128_hash_t>().read_unaligned();
    let b = b.cast::<XXH128_hash_t>().read_unaligned();
    use std::cmp::Ordering::*;
    match (a.high64, a.low64).cmp(&(b.high64, b.low64)) {
        Less => -1,
        Equal => 0,
        Greater => 1,
    }
}

const Q1: W<u32> = W(0x9E3779B1);
const Q2: W<u32> = W(0x85EBCA77);
const Q3: W<u32> = W(0xC2B2AE3D);
const Q4: W<u32> = W(0x27D4EB2F);
const Q5: W<u32> = W(0x165667B1);
const P1: U = W(0x9E3779B185EBCA87);
const P2: U = W(0xC2B2AE3D27D4EB4F);
const P3: U = W(0x165667B19E3779F9);
const P4: U = W(0x85EBCA77C2B2AE63);
const P5: U = W(0x27D4EB2F165667C5);
const MX1: U = W(0x165667919E3779F9);
const MX2: U = W(0x9FB21C651E98DF25);

#[inline]
fn round32(a: u32, v: u32) -> u32 {
    (W((W(a) + W(v) * Q2).0.rotate_left(13)) * Q1).0
}

#[inline]
fn finish32(a: u32, mut b: &[u8]) -> u32 {
    let mut h = W(a);
    while b.len() >= 4 {
        h += W(r32(b, 0)) * Q3;
        h = W(h.0.rotate_left(17)) * Q4;
        b = &b[4..];
    }
    for &v in b {
        h += W(v as u32) * Q5;
        h = W(h.0.rotate_left(11)) * Q1;
    }
    h = (h ^ (h >> 15)) * Q2;
    h = (h ^ (h >> 13)) * Q3;
    (h ^ (h >> 16)).0
}

#[inline]
fn round64(a: u64, v: u64) -> u64 {
    (W((W(a) + W(v) * P2).0.rotate_left(31)) * P1).0
}

#[inline]
fn avalanche64(mut h: U) -> U {
    h = (h ^ (h >> 33)) * P2;
    h = (h ^ (h >> 29)) * P3;
    h ^ (h >> 32)
}

#[inline]
fn finish64(a: u64, mut b: &[u8]) -> u64 {
    let mut h = W(a);
    while b.len() >= 8 {
        h ^= W(round64(0, r64(b, 0).0));
        h = W(h.0.rotate_left(27)) * P1 + P4;
        b = &b[8..];
    }
    if b.len() >= 4 {
        h ^= W(r32(b, 0) as u64) * P1;
        h = W(h.0.rotate_left(23)) * P2 + P3;
        b = &b[4..];
    }
    for &v in b {
        h ^= W(v as u64) * P5;
        h = W(h.0.rotate_left(11)) * P1;
    }
    avalanche64(h).0
}

macro_rules! legacy {
    ($ty:ty, $word:ty, $block:expr, $p1:expr, $p2:expr, $short:expr,
     $read:expr, $round:ident, $finish:ident, $merge:expr,
     $total:ident, $add_len:expr, $is_large:expr, $tail:expr,
     $hash:ident, $create:ident, $free:ident, $copy:ident,
     $reset:ident, $update:ident, $digest:ident) => {
        state_ops!($ty, $free, $copy);

        #[no_mangle]
        pub extern "C" fn $create() -> *mut $ty {
            new_state()
        }

        #[no_mangle]
        pub unsafe extern "C" fn $reset(p: *mut $ty, seed: $word) -> XXH_errorcode {
            if p.is_null() {
                return XXH_ERROR;
            }
            p.write_bytes(0, 1);
            let seed = W(seed);
            (*p).acc = [(seed + $p1 + $p2).0, (seed + $p2).0, seed.0, (seed - $p1).0];
            XXH_OK
        }

        #[no_mangle]
        pub unsafe extern "C" fn $update(p: *mut $ty, input: *const c_void, n: usize) -> XXH_errorcode {
            if input.is_null() {
                return XXH_OK;
            }
            ($add_len)(p, n);
            // The input may point into the state. Keep both pointers raw and
            // read each input range only when the C update would read it.
            let mut src = input.cast::<u8>();
            let buffer = core::ptr::addr_of_mut!((*p).buffer).cast::<u8>();
            let buffered_size = core::ptr::addr_of_mut!((*p).bufferedSize);
            let used = buffered_size.read() as usize;
            let needed = $block - used;
            if n < needed {
                core::ptr::copy_nonoverlapping(src, buffer.add(used), n);
                buffered_size.write((used + n) as u32);
                return XXH_OK;
            }

            let acc = core::ptr::addr_of_mut!((*p).acc);
            let consume = |src: *const u8, len: usize| {
                // On the pinned ABI, consumeLong stores the lanes only after
                // reading all the complete stripes in this call.
                let mut lanes = acc.read();
                for offset in (0..len).step_by($block) {
                    for (i, lane) in lanes.iter_mut().enumerate() {
                        let word = src.add(offset + i * ($block / 4)).cast::<$word>();
                        *lane = $round(*lane, <$word>::from_le(word.read_unaligned()));
                    }
                }
                acc.write(lanes);
            };

            let mut remaining = n;
            if used != 0 {
                core::ptr::copy_nonoverlapping(src, buffer.add(used), needed);
                src = src.add(needed);
                remaining -= needed;
                consume(buffer, $block);
                buffered_size.write(0);
            }
            let whole = remaining - remaining % $block;
            if whole != 0 {
                consume(src, whole);
                src = src.add(whole);
                remaining -= whole;
            }
            if remaining != 0 {
                core::ptr::copy_nonoverlapping(src, buffer, remaining);
                buffered_size.write(remaining as u32);
            }
            XXH_OK
        }

        #[no_mangle]
        pub unsafe extern "C" fn $digest(p: *const $ty) -> $word {
            let s = &*p;
            let h = if ($is_large)(s) {
                let a = s.acc;
                let sum = W(a[0].rotate_left(1)) + W(a[1].rotate_left(7))
                    + W(a[2].rotate_left(12)) + W(a[3].rotate_left(18));
                ($merge)(sum, &a)
            } else {
                W(s.acc[2]) + $short
            };
            $finish((h + W(s.$total)).0, &s.buffer[..($tail)(s)])
        }

        #[no_mangle]
        pub unsafe extern "C" fn $hash(input: *const c_void, n: usize, seed: $word) -> $word {
            let seed = W(seed);
            let b = bytes(input.cast(), n);
            let mut h = seed + $short;
            let mut blocks = b.chunks_exact($block);
            if n >= $block {
                let mut a = [(seed + $p1 + $p2).0, (seed + $p2).0, seed.0, (seed - $p1).0];
                for b in &mut blocks {
                    for i in 0..4 {
                        a[i] = $round(a[i], ($read)(b, i * ($block / 4)));
                    }
                }
                let sum = W(a[0].rotate_left(1)) + W(a[1].rotate_left(7))
                    + W(a[2].rotate_left(12)) + W(a[3].rotate_left(18));
                h = ($merge)(sum, &a);
            }
            $finish((h + W(n as $word)).0, blocks.remainder())
        }
    };
}

legacy!(
    XXH32_state_t, u32, 16, Q1, Q2, Q5, r32, round32, finish32,
    |h: W<u32>, _: &[u32; 4]| h,
    total_len_32,
    |p: *mut XXH32_state_t, n: usize| {
        let total = (*p).total_len_32.wrapping_add(n as u32);
        (*p).total_len_32 = total;
        (*p).large_len |= ((n >= 16) | (total >= 16)) as u32;
    },
    |s: &XXH32_state_t| s.large_len != 0,
    |s: &XXH32_state_t| (s.bufferedSize as usize) & 15,
    XXH32, XXH32_createState, XXH32_freeState, XXH32_copyState,
    XXH32_reset, XXH32_update, XXH32_digest
);

legacy!(
    XXH64_state_t, u64, 32, P1, P2, P5, |b: &[u8], i| r64(b, i).0, round64, finish64,
    |h: U, a: &[u64; 4]| a.iter().fold(h, |h, &v| (h ^ W(round64(0, v))) * P1 + P4),
    total_len,
    |p: *mut XXH64_state_t, n: usize| {
        (*p).total_len = (*p).total_len.wrapping_add(n as u64);
    },
    |s: &XXH64_state_t| s.total_len >= 32,
    |s: &XXH64_state_t| (s.total_len as usize) & 31,
    XXH64, XXH64_createState, XXH64_freeState, XXH64_copyState,
    XXH64_reset, XXH64_update, XXH64_digest
);

#[repr(align(64))]
struct AlignedSecret([u8; 192]);

static DEFAULT_SECRET: AlignedSecret = AlignedSecret([
    0xb8, 0xfe, 0x6c, 0x39, 0x23, 0xa4, 0x4b, 0xbe, 0x7c, 0x01, 0x81, 0x2c, 0xf7, 0x21, 0xad, 0x1c,
    0xde, 0xd4, 0x6d, 0xe9, 0x83, 0x90, 0x97, 0xdb, 0x72, 0x40, 0xa4, 0xa4, 0xb7, 0xb3, 0x67, 0x1f,
    0xcb, 0x79, 0xe6, 0x4e, 0xcc, 0xc0, 0xe5, 0x78, 0x82, 0x5a, 0xd0, 0x7d, 0xcc, 0xff, 0x72, 0x21,
    0xb8, 0x08, 0x46, 0x74, 0xf7, 0x43, 0x24, 0x8e, 0xe0, 0x35, 0x90, 0xe6, 0x81, 0x3a, 0x26, 0x4c,
    0x3c, 0x28, 0x52, 0xbb, 0x91, 0xc3, 0x00, 0xcb, 0x88, 0xd0, 0x65, 0x8b, 0x1b, 0x53, 0x2e, 0xa3,
    0x71, 0x64, 0x48, 0x97, 0xa2, 0x0d, 0xf9, 0x4e, 0x38, 0x19, 0xef, 0x46, 0xa9, 0xde, 0xac, 0xd8,
    0xa8, 0xfa, 0x76, 0x3f, 0xe3, 0x9c, 0x34, 0x3f, 0xf9, 0xdc, 0xbb, 0xc7, 0xc7, 0x0b, 0x4f, 0x1d,
    0x8a, 0x51, 0xe0, 0x4b, 0xcd, 0xb4, 0x59, 0x31, 0xc8, 0x9f, 0x7e, 0xc9, 0xd9, 0x78, 0x73, 0x64,
    0xea, 0xc5, 0xac, 0x83, 0x34, 0xd3, 0xeb, 0xc3, 0xc5, 0x81, 0xa0, 0xff, 0xfa, 0x13, 0x63, 0xeb,
    0x17, 0x0d, 0xdd, 0x51, 0xb7, 0xf0, 0xda, 0x49, 0xd3, 0x16, 0x55, 0x26, 0x29, 0xd4, 0x68, 0x9e,
    0x2b, 0x16, 0xbe, 0x58, 0x7d, 0x47, 0xa1, 0xfc, 0x8f, 0xf8, 0xb8, 0xd1, 0x7a, 0xd0, 0x31, 0xce,
    0x45, 0xcb, 0x3a, 0x8f, 0x95, 0x16, 0x04, 0x28, 0xaf, 0xd7, 0xfb, 0xca, 0xbb, 0x4b, 0x40, 0x7e,
]);

const INIT_ACC: [u64; 8] = [Q3.0 as u64, P1.0, P2.0, P3.0, P4.0, Q2.0 as u64, P5.0, Q1.0 as u64];
const SECRET_MIN: usize = 136;
const MIDSIZE_MAX: usize = 240;

#[inline]
fn avalanche3(h: U) -> U {
    let h = (h ^ (h >> 37)) * MX1;
    h ^ (h >> 32)
}

#[inline]
fn product(a: U, b: U) -> (U, U) {
    let p = a.0 as u128 * b.0 as u128;
    (W(p as u64), W((p >> 64) as u64))
}

#[inline]
fn fold(a: U, b: U) -> U {
    let (lo, hi) = product(a, b);
    lo ^ hi
}

#[inline]
fn hash128(lo: U, hi: U) -> XXH128_hash_t {
    XXH128_hash_t { low64: lo.0, high64: hi.0 }
}

#[inline]
fn mix16(b: &[u8], i: usize, s: &[u8], j: usize, seed: U) -> U {
    fold(
        r64(b, i) ^ (r64(s, j) + seed),
        r64(b, i + 8) ^ (r64(s, j + 8) - seed),
    )
}

#[inline]
fn mix32(a: (U, U), b: &[u8], i: usize, j: usize, s: &[u8], k: usize, seed: U) -> (U, U) {
    (
        (a.0 + mix16(b, i, s, k, seed)) ^ (r64(b, j) + r64(b, j + 8)),
        (a.1 + mix16(b, j, s, k + 16, seed)) ^ (r64(b, i) + r64(b, i + 8)),
    )
}

#[inline]
fn combine_small(b: &[u8]) -> u32 {
    (b[0] as u32) << 16 | (b[b.len() / 2] as u32) << 24
        | b[b.len() - 1] as u32 | (b.len() as u32) << 8
}

#[inline]
fn flip32(s: &[u8], i: usize) -> U {
    W((r32(s, i) ^ r32(s, i + 4)) as u64)
}

#[inline]
fn flip64(s: &[u8], i: usize) -> U {
    r64(s, i) ^ r64(s, i + 8)
}

#[inline]
fn swap_seed(seed: U) -> U {
    seed ^ W(((seed.0 as u32).swap_bytes() as u64) << 32)
}

fn short64(b: &[u8], s: &[u8], seed: U) -> u64 {
    let n = b.len();
    let len = W(n as u64);
    match n {
        0 => avalanche64(seed ^ flip64(s, 56)).0,
        1..=3 => avalanche64(W(combine_small(b) as u64) ^ (flip32(s, 0) + seed)).0,
        4..=8 => {
            let v = W((r32(b, 0) as u64) << 32 | r32(b, n - 4) as u64);
            let mut h = v ^ (flip64(s, 8) - swap_seed(seed));
            h ^= W(h.0.rotate_left(49) ^ h.0.rotate_left(24));
            h *= MX2;
            h ^= (h >> 35) + len;
            h *= MX2;
            (h ^ (h >> 28)).0
        }
        9..=16 => {
            let lo = r64(b, 0) ^ (flip64(s, 24) + seed);
            let hi = r64(b, n - 8) ^ (flip64(s, 40) - seed);
            avalanche3(len + W(lo.0.swap_bytes()) + hi + fold(lo, hi)).0
        }
        17..=128 => {
            let mut a = len * P1;
            for i in (0..=(n - 1) / 32).rev() {
                a += mix16(b, 16 * i, s, 32 * i, seed);
                a += mix16(b, n - 16 * (i + 1), s, 32 * i + 16, seed);
            }
            avalanche3(a).0
        }
        _ => {
            let mut a = len * P1;
            for i in (0..128).step_by(16) {
                a += mix16(b, i, s, i, seed);
            }
            let mut end = mix16(b, n - 16, s, SECRET_MIN - 17, seed);
            for i in 8..n / 16 {
                end += mix16(b, 16 * i, s, 16 * (i - 8) + 3, seed);
            }
            avalanche3(avalanche3(a) + end).0
        }
    }
}

fn short128(b: &[u8], s: &[u8], seed: U) -> XXH128_hash_t {
    let n = b.len();
    let len = W(n as u64);
    match n {
        0 => hash128(avalanche64(seed ^ flip64(s, 64)), avalanche64(seed ^ flip64(s, 80))),
        1..=3 => {
            let c = combine_small(b);
            hash128(
                avalanche64(W(c as u64) ^ (flip32(s, 0) + seed)),
                avalanche64(W(c.swap_bytes().rotate_left(13) as u64) ^ (flip32(s, 8) - seed)),
            )
        }
        4..=8 => {
            let v = W(r32(b, 0) as u64 | (r32(b, n - 4) as u64) << 32);
            let (mut lo, mut hi) = product(v ^ (flip64(s, 16) + swap_seed(seed)), P1 + (len << 2));
            hi += lo << 1;
            lo ^= hi >> 3;
            lo = (lo ^ (lo >> 35)) * MX2;
            hash128(lo ^ (lo >> 28), avalanche3(hi))
        }
        9..=16 => {
            let input_hi = r64(b, n - 8);
            let (mut lo, mut hi) = product(r64(b, 0) ^ input_hi ^ (flip64(s, 32) - seed), P1);
            lo += (len - W(1)) << 54;
            let input_hi = input_hi ^ (flip64(s, 48) + seed);
            hi += input_hi + W(input_hi.0 as u32 as u64) * W((Q2.0 - 1) as u64);
            lo ^= W(hi.0.swap_bytes());
            let (lo2, hi2) = product(lo, P2);
            hash128(avalanche3(lo2), avalanche3(hi2 + hi * P2))
        }
        _ => {
            let mut a = (len * P1, W(0));
            if n <= 128 {
                for i in (0..=(n - 1) / 32).rev() {
                    a = mix32(a, b, 16 * i, n - 16 * (i + 1), s, 32 * i, seed);
                }
            } else {
                for i in (0..128).step_by(32) {
                    a = mix32(a, b, i, i + 16, s, i, seed);
                }
                a = (avalanche3(a.0), avalanche3(a.1));
                for i in (160..=n).step_by(32) {
                    a = mix32(a, b, i - 32, i - 16, s, i - 160 + 3, seed);
                }
                a = mix32(a, b, n - 16, n - 32, s, SECRET_MIN - 17 - 16, W(0) - seed);
            }
            hash128(
                avalanche3(a.0 + a.1),
                W(0) - avalanche3(a.0 * P1 + a.1 * P4 + (len - seed) * P2),
            )
        }
    }
}

#[inline]
fn stripe(a: &mut [u64; 8], b: &[u8], s: &[u8]) {
    let b = &b[..64];
    let s = &s[..64];
    for i in 0..8 {
        let v = r64(b, 8 * i).0;
        let k = v ^ r64(s, 8 * i).0;
        a[i ^ 1] = a[i ^ 1].wrapping_add(v);
        a[i] = a[i].wrapping_add((k as u32 as u64) * (k >> 32));
    }
}

#[inline]
fn scramble(a: &mut [u64; 8], s: &[u8]) {
    let s = &s[..64];
    for i in 0..8 {
        a[i] = (a[i] ^ (a[i] >> 47) ^ r64(s, 8 * i).0).wrapping_mul(Q1.0 as u64);
    }
}

// b contains only complete regular stripes. The special last stripe is separate.
fn consume(a: &mut [u64; 8], so_far: &mut usize, per_block: usize, mut b: &[u8], s: &[u8]) {
    let mut pos = *so_far;
    while !b.is_empty() {
        let count = (b.len() / 64).min(per_block - pos);
        let (run, rest) = b.split_at(count * 64);
        for (i, chunk) in run.chunks_exact(64).enumerate() {
            stripe(a, chunk, &s[8 * (pos + i)..]);
        }
        b = rest;
        pos += count;
        if pos == per_block {
            scramble(a, &s[s.len() - 64..]);
            pos = 0;
        }
    }
    *so_far = pos;
}

fn long_acc(b: &[u8], s: &[u8]) -> [u64; 8] {
    let mut a = INIT_ACC;
    let n = b.len();
    let mut pos = 0;
    consume(&mut a, &mut pos, (s.len() - 64) / 8, &b[..(n - 1) / 64 * 64], s);
    stripe(&mut a, &b[n - 64..], &s[s.len() - 71..]);
    a
}

#[inline]
fn merge3(a: &[u64; 8], s: &[u8], mut h: U) -> U {
    for i in 0..4 {
        h += fold(W(a[2 * i]) ^ r64(s, 16 * i), W(a[2 * i + 1]) ^ r64(s, 16 * i + 8));
    }
    avalanche3(h)
}

fn long64(a: &[u64; 8], s: &[u8], n: u64) -> u64 {
    merge3(a, &s[11..], W(n) * P1).0
}

fn long128(a: &[u64; 8], s: &[u8], n: u64) -> XXH128_hash_t {
    hash128(merge3(a, &s[11..], W(n) * P1), merge3(a, &s[s.len() - 75..], !(W(n) * P2)))
}

fn custom_secret(seed: u64) -> [u8; 192] {
    let mut d = [0; 192];
    let s = &DEFAULT_SECRET.0;
    for i in (0..192).step_by(16) {
        put64(&mut d, i, r64(s, i) + W(seed));
        put64(&mut d, i + 8, r64(s, i + 8) - W(seed));
    }
    d
}

macro_rules! oneshot3 {
    ($ret:ty, $short:ident, $long:ident, $plain:ident, $seeded:ident, $secret:ident, $both:ident) => {
        #[no_mangle]
        pub unsafe extern "C" fn $plain(input: *const c_void, n: usize) -> $ret {
            $seeded(input, n, 0)
        }

        #[no_mangle]
        pub unsafe extern "C" fn $seeded(input: *const c_void, n: usize, seed: u64) -> $ret {
            let b = bytes(input.cast(), n);
            let default = &DEFAULT_SECRET.0;
            if n <= MIDSIZE_MAX {
                return $short(b, default, W(seed));
            }
            let key;
            let s = if seed == 0 { default } else { key = custom_secret(seed); &key };
            $long(&long_acc(b, s), s, n as u64)
        }

        #[no_mangle]
        pub unsafe extern "C" fn $secret(input: *const c_void, n: usize, secret: *const c_void, size: usize) -> $ret {
            let b = bytes(input.cast(), n);
            let s = bytes(secret.cast(), size);
            if n <= MIDSIZE_MAX {
                $short(b, s, W(0))
            } else {
                $long(&long_acc(b, s), s, n as u64)
            }
        }

        #[no_mangle]
        pub unsafe extern "C" fn $both(
            input: *const c_void, n: usize, secret: *const c_void, size: usize, seed: u64,
        ) -> $ret {
            if n <= MIDSIZE_MAX {
                $short(bytes(input.cast(), n), &DEFAULT_SECRET.0, W(seed))
            } else {
                $secret(input, n, secret, size)
            }
        }
    };
}

oneshot3!(
    u64, short64, long64, XXH3_64bits, XXH3_64bits_withSeed,
    XXH3_64bits_withSecret, XXH3_64bits_withSecretandSeed
);
oneshot3!(
    XXH128_hash_t, short128, long128, XXH3_128bits, XXH3_128bits_withSeed,
    XXH3_128bits_withSecret, XXH3_128bits_withSecretandSeed
);

#[no_mangle]
pub unsafe extern "C" fn XXH128(input: *const c_void, n: usize, seed: u64) -> XXH128_hash_t {
    XXH3_128bits_withSeed(input, n, seed)
}

fn xor_secret_segment(d: &mut [u8], h: XXH128_hash_t) {
    let lo = r64(d, 0) ^ W(h.low64);
    let hi = r64(d, 8) ^ W(h.high64);
    put64(d, 0, lo);
    put64(d, 8, hi);
}

#[no_mangle]
pub unsafe extern "C" fn XXH3_generateSecret(
    dst: *mut c_void, n: usize, seed: *const c_void, seed_len: usize,
) -> XXH_errorcode {
    if dst.is_null() || n < SECRET_MIN || (seed_len != 0 && seed.is_null()) {
        return XXH_ERROR;
    }
    let default_seed = &DEFAULT_SECRET.0;
    let (seed, seed_len) = if seed_len == 0 {
        (default_seed.as_ptr(), default_seed.len())
    } else {
        (seed.cast::<u8>(), seed_len)
    };
    let d = dst.cast::<u8>();
    // Each copy reads the current seed bytes, which earlier copies may have changed.
    let mut pos = 0;
    while pos < n {
        let count = seed_len.min(n - pos);
        ptr::copy(seed, d.add(pos), count);
        pos += count;
    }
    let h = XXH128(seed.cast(), seed_len, 0);
    let d = slice::from_raw_parts_mut(d, n);
    let c = canonical128(h);
    for (i, chunk) in d.chunks_exact_mut(16).enumerate() {
        xor_secret_segment(chunk, short128(&c.digest, &DEFAULT_SECRET.0, W(i as u64)));
    }
    xor_secret_segment(&mut d[n - 16..], h);
    XXH_OK
}

#[no_mangle]
pub unsafe extern "C" fn XXH3_generateSecret_fromSeed(dst: *mut c_void, seed: u64) {
    ptr::copy_nonoverlapping(custom_secret(seed).as_ptr(), dst.cast::<u8>(), 192);
}

state_ops!(XXH3_state_t, XXH3_freeState, XXH3_copyState);

#[no_mangle]
pub extern "C" fn XXH3_createState() -> *mut XXH3_state_t {
    let p = new_state::<XXH3_state_t>();
    if !p.is_null() {
        unsafe {
            (&raw mut (*p).seed).write(0);
            (&raw mut (*p).extSecret).write(ptr::null());
        }
    }
    p
}

// Do not form a reference to the whole state: reset intentionally leaves
// unused buffer bytes, reserved fields, and sometimes customSecret untouched.
unsafe fn reset3(p: *mut XXH3_state_t, seed: u64, s: *const u8, n: usize, use_seed: bool) {
    const START: usize = offset_of!(XXH3_state_t, bufferedSize);
    const END: usize = offset_of!(XXH3_state_t, nbStripesPerBlock);
    p.cast::<u8>().add(START).write_bytes(0, END - START);
    (&raw mut (*p).acc).write(INIT_ACC);
    (&raw mut (*p).useSeed).write(use_seed as u32);
    (&raw mut (*p).seed).write(seed);
    (&raw mut (*p).extSecret).write(s);
    (&raw mut (*p).secretLimit).write(n - 64);
    (&raw mut (*p).nbStripesPerBlock).write((n - 64) / 8);
}

#[no_mangle]
pub unsafe extern "C" fn XXH3_64bits_reset(p: *mut XXH3_state_t) -> XXH_errorcode {
    if p.is_null() {
        return XXH_ERROR;
    }
    reset3(p, 0, DEFAULT_SECRET.0.as_ptr(), 192, false);
    XXH_OK
}

#[no_mangle]
pub unsafe extern "C" fn XXH3_64bits_reset_withSeed(p: *mut XXH3_state_t, seed: u64) -> XXH_errorcode {
    if p.is_null() {
        return XXH_ERROR;
    }
    if seed == 0 {
        return XXH3_64bits_reset(p);
    }
    if seed != (*p).seed || !(*p).extSecret.is_null() {
        (&raw mut (*p).customSecret).write(custom_secret(seed));
    }
    reset3(p, seed, ptr::null(), 192, true);
    XXH_OK
}

#[no_mangle]
pub unsafe extern "C" fn XXH3_64bits_reset_withSecret(
    p: *mut XXH3_state_t, s: *const c_void, n: usize,
) -> XXH_errorcode {
    if p.is_null() || s.is_null() || n < SECRET_MIN {
        return XXH_ERROR;
    }
    reset3(p, 0, s.cast(), n, false);
    XXH_OK
}

#[no_mangle]
pub unsafe extern "C" fn XXH3_64bits_reset_withSecretandSeed(
    p: *mut XXH3_state_t, s: *const c_void, n: usize, seed: u64,
) -> XXH_errorcode {
    if p.is_null() || s.is_null() || n < SECRET_MIN {
        return XXH_ERROR;
    }
    reset3(p, seed, s.cast(), n, true);
    XXH_OK
}

#[inline]
unsafe fn state_secret<'a>(p: *const XXH3_state_t) -> &'a [u8] {
    let s = (*p).extSecret;
    if s.is_null() {
        &*(&raw const (*p).customSecret)
    } else {
        bytes(s, (*p).secretLimit + 64)
    }
}

#[no_mangle]
pub unsafe extern "C" fn XXH3_64bits_update(
    p: *mut XXH3_state_t, input: *const c_void, n: usize,
) -> XXH_errorcode {
    if input.is_null() {
        return XXH_OK;
    }
    (*p).totalLen = (*p).totalLen.wrapping_add(n as u64);
    let buf = (&raw mut (*p).buffer).cast::<u8>();
    let used = (*p).bufferedSize as usize;
    let mut b = bytes(input.cast(), n);
    let space = 256 - used;
    if n <= space {
        ptr::copy_nonoverlapping(b.as_ptr(), buf.add(used), n);
        (*p).bufferedSize = (used + n) as u32;
        return XXH_OK;
    }
    let s = state_secret(p);
    let mut acc = (*p).acc;
    let mut pos = (*p).nbStripesSoFar;
    let per_block = (*p).nbStripesPerBlock;
    if used != 0 {
        ptr::copy_nonoverlapping(b.as_ptr(), buf.add(used), space);
        b = &b[space..];
        consume(&mut acc, &mut pos, per_block, bytes(buf, 256), s);
    }
    if b.len() > 256 {
        let count = (b.len() - 1) / 64 * 64;
        consume(&mut acc, &mut pos, per_block, &b[..count], s);
        ptr::copy_nonoverlapping(b.as_ptr().add(count - 64), buf.add(192), 64);
        b = &b[count..];
    }
    ptr::copy_nonoverlapping(b.as_ptr(), buf, b.len());
    (*p).bufferedSize = b.len() as u32;
    (*p).nbStripesSoFar = pos;
    (*p).acc = acc;
    XXH_OK
}

unsafe fn digest_acc(p: *const XXH3_state_t, s: &[u8]) -> [u64; 8] {
    let mut acc = (*p).acc;
    let buf = (&raw const (*p).buffer).cast::<u8>();
    let used = (*p).bufferedSize as usize;
    let last_secret = &s[(*p).secretLimit - 7..];
    if used >= 64 {
        let mut pos = (*p).nbStripesSoFar;
        let b = bytes(buf, used);
        consume(&mut acc, &mut pos, (*p).nbStripesPerBlock, &b[..(used - 1) / 64 * 64], s);
        stripe(&mut acc, &b[used - 64..], last_secret);
    } else {
        let mut last = [0; 64];
        let catchup = 64 - used;
        last[..catchup].copy_from_slice(bytes(buf.add(256 - catchup), catchup));
        last[catchup..].copy_from_slice(bytes(buf, used));
        stripe(&mut acc, &last, last_secret);
    }
    acc
}

macro_rules! digest3 {
    ($name:ident, $ret:ty, $short:ident, $long:ident) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(p: *const XXH3_state_t) -> $ret {
            let n = (*p).totalLen;
            if n > MIDSIZE_MAX as u64 {
                let s = state_secret(p);
                return $long(&digest_acc(p, s), s, n);
            }
            let b = bytes((&raw const (*p).buffer).cast::<u8>(), n as usize);
            if (*p).useSeed != 0 {
                $short(b, &DEFAULT_SECRET.0, W((*p).seed))
            } else {
                $short(b, state_secret(p), W(0))
            }
        }
    };
}

digest3!(XXH3_64bits_digest, u64, short64, long64);
digest3!(XXH3_128bits_digest, XXH128_hash_t, short128, long128);

macro_rules! alias3 {
    ($a:ident, $b:ident $(, $arg:ident : $ty:ty)*) => {
        #[no_mangle]
        pub unsafe extern "C" fn $a(p: *mut XXH3_state_t $(, $arg: $ty)*) -> XXH_errorcode {
            $b(p $(, $arg)*)
        }
    };
}

alias3!(XXH3_128bits_reset, XXH3_64bits_reset);
alias3!(XXH3_128bits_reset_withSeed, XXH3_64bits_reset_withSeed, seed: u64);
alias3!(XXH3_128bits_reset_withSecret, XXH3_64bits_reset_withSecret, s: *const c_void, n: usize);
alias3!(
    XXH3_128bits_reset_withSecretandSeed, XXH3_64bits_reset_withSecretandSeed,
    s: *const c_void, n: usize, seed: u64
);
alias3!(XXH3_128bits_update, XXH3_64bits_update, input: *const c_void, n: usize);
