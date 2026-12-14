#![crate_type = "cdylib"]
#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

use std::ffi::{c_int, c_void};
use std::mem::size_of;
use std::ptr::{self, addr_of, addr_of_mut};

pub type FLAC__bool = c_int;
pub type FLAC__byte = u8;
pub type FLAC__real = f32;

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn realloc(ptr: *mut c_void, size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

// bitmath

const fn make_byte_to_unary_table() -> [u8; 256] {
    let mut table = [0; 256];
    let mut i = 0;
    while i < table.len() {
        table[i] = (i as u8).leading_zeros() as u8;
        i += 1;
    }
    table
}

#[allow(dead_code)]
static BYTE_TO_UNARY_TABLE: [u8; 256] = make_byte_to_unary_table();

#[allow(dead_code)]
#[inline]
fn FLAC__clz_soft_uint32(word: u32) -> u32 {
    let shift = if word > 0x00ff_ffff {
        24
    } else if word > 0x0000_ffff {
        16
    } else if word > 0x0000_00ff {
        8
    } else {
        0
    };
    BYTE_TO_UNARY_TABLE[(word >> shift) as usize] as u32 + 24 - shift
}

#[inline]
fn FLAC__clz_uint32(v: u32) -> u32 {
    v.leading_zeros()
}

#[allow(dead_code)]
#[inline]
fn FLAC__clz_soft_uint64(word: u64) -> u32 {
    let hi = (word >> 32) as u32;
    if hi != 0 {
        FLAC__clz_uint32(hi)
    } else {
        32 + FLAC__clz_uint32(word as u32)
    }
}

#[inline]
fn FLAC__clz_uint64(v: u64) -> u32 {
    v.leading_zeros()
}

#[allow(dead_code)]
#[inline]
fn FLAC__clz2_uint32(v: u32) -> u32 {
    FLAC__clz_uint32(v)
}

#[allow(dead_code)]
#[inline]
fn FLAC__clz2_uint64(v: u64) -> u32 {
    FLAC__clz_uint64(v)
}

#[inline]
fn FLAC__bitmath_ilog2(v: u32) -> u32 {
    FLAC__clz_uint32(v) ^ 31
}

#[inline]
fn FLAC__bitmath_ilog2_wide(v: u64) -> u32 {
    FLAC__clz_uint64(v) ^ 63
}

#[no_mangle]
pub extern "C" fn FLAC__bitmath_silog2(v: i64) -> u32 {
    match v {
        0 => 0,
        -1 => 2,
        _ => {
            let magnitude = if v < 0 { -(v + 1) } else { v };
            FLAC__bitmath_ilog2_wide(magnitude as u64) + 2
        }
    }
}

#[no_mangle]
pub extern "C" fn FLAC__bitmath_extra_mulbits_unsigned(v: u32) -> u32 {
    if v == 0 {
        return 0;
    }
    let log = FLAC__bitmath_ilog2(v);
    log + u32::from(v != (1u32 << log))
}

// cpu

pub type FLAC__CPUInfo_Type = c_int;
pub const FLAC__CPUINFO_TYPE_IA32: FLAC__CPUInfo_Type = 0;
pub const FLAC__CPUINFO_TYPE_X86_64: FLAC__CPUInfo_Type = 1;
pub const FLAC__CPUINFO_TYPE_UNKNOWN: FLAC__CPUInfo_Type = 2;

#[repr(C)]
pub struct FLAC__CPUInfo_x86 {
    pub intel: FLAC__bool,
    pub cmov: FLAC__bool,
    pub mmx: FLAC__bool,
    pub sse: FLAC__bool,
    pub sse2: FLAC__bool,
    pub sse3: FLAC__bool,
    pub ssse3: FLAC__bool,
    pub sse41: FLAC__bool,
    pub sse42: FLAC__bool,
    pub avx: FLAC__bool,
    pub avx2: FLAC__bool,
    pub fma: FLAC__bool,
    pub bmi2: FLAC__bool,
}

#[repr(C)]
pub struct FLAC__CPUInfo {
    pub use_asm: FLAC__bool,
    pub r#type: FLAC__CPUInfo_Type,
    pub x86: FLAC__CPUInfo_x86,
}

#[cfg(target_arch = "x86_64")]
unsafe fn cpuinfo_x86(leaf: u32) -> std::arch::x86_64::CpuidResult {
    use std::arch::x86_64::{__cpuid_count, CpuidResult};

    if __cpuid_count(leaf & 0x8000_0000, 0).eax >= leaf {
        __cpuid_count(leaf, 0)
    } else {
        CpuidResult {
            eax: 0,
            ebx: 0,
            ecx: 0,
            edx: 0,
        }
    }
}

#[cfg(target_arch = "x86_64")]
unsafe fn x86_cpu_info(info: &mut FLAC__CPUInfo) {
    use std::arch::x86_64::_xgetbv;

    info.use_asm = 1;

    let vendor = cpuinfo_x86(0);
    let basic = cpuinfo_x86(1);
    let extended = cpuinfo_x86(7);
    let flag = |register: u32, mask: u32| (register & mask != 0) as c_int;

    let x86 = &mut info.x86;
    x86.intel = (vendor.ebx == 0x756e_6547
        && vendor.edx == 0x4965_6e69
        && vendor.ecx == 0x6c65_746e) as c_int;
    x86.cmov = flag(basic.edx, 0x0000_8000);
    x86.mmx = flag(basic.edx, 0x0080_0000);
    x86.sse = flag(basic.edx, 0x0200_0000);
    x86.sse2 = flag(basic.edx, 0x0400_0000);
    x86.sse3 = flag(basic.ecx, 0x0000_0001);
    x86.ssse3 = flag(basic.ecx, 0x0000_0200);
    x86.sse41 = flag(basic.ecx, 0x0008_0000);
    x86.sse42 = flag(basic.ecx, 0x0010_0000);
    x86.avx = flag(basic.ecx, 0x1000_0000);
    x86.fma = flag(basic.ecx, 0x0000_1000);
    x86.avx2 = flag(extended.ebx, 0x0000_0020);
    x86.bmi2 = flag(extended.ebx, 0x0000_0100);

    let os_avx = x86.avx != 0 && basic.ecx & 0x0800_0000 != 0 && (_xgetbv(0) & 6) == 6;
    if !os_avx {
        x86.avx = 0;
        x86.avx2 = 0;
        x86.fma = 0;
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__cpu_info(info: *mut FLAC__CPUInfo) {
    ptr::write_bytes(info.cast::<u8>(), 0, size_of::<FLAC__CPUInfo>());
    #[cfg(target_arch = "x86_64")]
    {
        (*info).r#type = FLAC__CPUINFO_TYPE_X86_64;
        x86_cpu_info(&mut *info);
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        (*info).r#type = FLAC__CPUINFO_TYPE_UNKNOWN;
    }
}

// crc

const fn make_crc8_table() -> [u8; 256] {
    let mut table = [0; 256];
    let mut i = 0;
    while i < table.len() {
        let mut crc = i as u8;
        let mut bit = 0;
        while bit < 8 {
            let poly = if crc & 0x80 != 0 { 0x07 } else { 0 };
            crc = (crc << 1) ^ poly;
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
}

const fn make_crc16_table() -> [[u16; 256]; 8] {
    let mut table = [[0u16; 256]; 8];
    let mut i = 0;
    while i < 256 {
        let mut crc = (i as u16) << 8;
        let mut bit = 0;
        while bit < 8 {
            let poly = if crc & 0x8000 != 0 { 0x8005 } else { 0 };
            crc = (crc << 1) ^ poly;
            bit += 1;
        }
        table[0][i] = crc;
        i += 1;
    }

    let mut row = 1;
    while row < 8 {
        i = 0;
        while i < 256 {
            let crc = table[row - 1][i];
            table[row][i] = (crc << 8) ^ table[0][(crc >> 8) as usize];
            i += 1;
        }
        row += 1;
    }
    table
}

#[no_mangle]
pub static FLAC__crc8_table: [u8; 256] = make_crc8_table();

#[no_mangle]
pub static FLAC__crc16_table: [[u16; 256]; 8] = make_crc16_table();

#[inline]
fn crc16_word<const N: usize>(word: u64, crc: u16) -> u16 {
    let word = word ^ ((crc as u64) << ((N - 2) * 8));
    let mut result = 0;
    let mut i = 0;
    while i < N {
        let byte = (word >> (8 * i)) as u8;
        result ^= FLAC__crc16_table[i][byte as usize];
        i += 1;
    }
    result
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__crc8(mut data: *const u8, len: u32) -> u8 {
    let mut crc = 0;
    for _ in 0..len {
        crc = FLAC__crc8_table[(crc ^ data.read()) as usize];
        data = data.add(1);
    }
    crc
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__crc16(mut data: *const u8, mut len: u32) -> u16 {
    let mut crc = 0;
    while len >= 8 {
        let word = u64::from_be(data.cast::<u64>().read_unaligned());
        crc = crc16_word::<8>(word, crc);
        data = data.add(8);
        len -= 8;
    }
    for _ in 0..len {
        let index = ((crc >> 8) as u8 ^ data.read()) as usize;
        crc = (crc << 8) ^ FLAC__crc16_table[0][index];
        data = data.add(1);
    }
    crc
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__crc16_update_words32(
    mut words: *const u32,
    mut len: u32,
    mut crc: u16,
) -> u16 {
    while len >= 2 {
        let word = ((words.read() as u64) << 32) | words.add(1).read() as u64;
        crc = crc16_word::<8>(word, crc);
        words = words.add(2);
        len -= 2;
    }
    if len != 0 {
        crc = crc16_word::<4>(words.read() as u64, crc);
    }
    crc
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__crc16_update_words64(
    mut words: *const u64,
    len: u32,
    mut crc: u16,
) -> u16 {
    for _ in 0..len {
        crc = crc16_word::<8>(words.read(), crc);
        words = words.add(1);
    }
    crc
}

// memory

#[inline]
unsafe fn safe_malloc(size: usize) -> *mut c_void {
    malloc(size.max(1))
}

#[inline]
unsafe fn safe_realloc(old: *mut c_void, size: usize) -> *mut c_void {
    let new = realloc(old, size);
    if size != 0 && new.is_null() {
        free(old);
    }
    new
}

#[no_mangle]
pub unsafe extern "C" fn safe_malloc_mul_2op_p(size1: usize, size2: usize) -> *mut c_void {
    match size1.checked_mul(size2) {
        Some(size) => safe_malloc(size),
        None => ptr::null_mut(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__memory_alloc_aligned(
    bytes: usize,
    aligned_address: *mut *mut c_void,
) -> *mut c_void {
    let allocation = safe_malloc(bytes);
    aligned_address.write(allocation);
    allocation
}

unsafe fn alloc_aligned_array<T>(
    elements: usize,
    unaligned_pointer: *mut *mut T,
    aligned_pointer: *mut *mut T,
) -> FLAC__bool {
    let Some(bytes) = elements.checked_mul(size_of::<T>()) else {
        return 0;
    };
    let mut aligned = ptr::null_mut();
    let allocation = FLAC__memory_alloc_aligned(bytes, &mut aligned);
    if allocation.is_null() {
        return 0;
    }

    let old = unaligned_pointer.read();
    if !old.is_null() {
        free(old.cast());
    }
    unaligned_pointer.write(allocation.cast());
    aligned_pointer.write(aligned.cast());
    1
}

macro_rules! aligned_array_exports {
    ($($name:ident: $element:ty),+ $(,)?) => {
        $(
            #[no_mangle]
            pub unsafe extern "C" fn $name(
                elements: usize,
                unaligned_pointer: *mut *mut $element,
                aligned_pointer: *mut *mut $element,
            ) -> FLAC__bool {
                alloc_aligned_array(elements, unaligned_pointer, aligned_pointer)
            }
        )+
    };
}

aligned_array_exports! {
    FLAC__memory_alloc_aligned_int32_array: i32,
    FLAC__memory_alloc_aligned_uint32_array: u32,
    FLAC__memory_alloc_aligned_int64_array: i64,
    FLAC__memory_alloc_aligned_uint64_array: u64,
    FLAC__memory_alloc_aligned_real_array: FLAC__real,
}

// md5

#[repr(C)]
pub union FLAC__multibyte {
    pub p8: *mut u8,
    pub p16: *mut i16,
    pub p32: *mut i32,
}

#[repr(C)]
pub struct FLAC__MD5Context {
    pub r#in: [u32; 16],
    pub buf: [u32; 4],
    pub bytes: [u32; 2],
    pub internal_buf: FLAC__multibyte,
    pub capacity: usize,
}

const MD5_INITIAL: [u32; 4] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476];

const MD5_ROTATION: [[u32; 4]; 4] = [
    [7, 12, 17, 22],
    [5, 9, 14, 20],
    [4, 11, 16, 23],
    [6, 10, 15, 21],
];

const MD5_K: [u32; 64] = [
    0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee,
    0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
    0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be,
    0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
    0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa,
    0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
    0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
    0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
    0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c,
    0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
    0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05,
    0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
    0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039,
    0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
    0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1,
    0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
];

unsafe fn md5_transform(ctx: *mut FLAC__MD5Context) {
    let block = addr_of!((*ctx).r#in).cast::<u32>();
    let state = addr_of_mut!((*ctx).buf);
    let initial = state.read();
    let [mut a, mut b, mut c, mut d] = initial;

    for (i, &k) in MD5_K.iter().enumerate() {
        let round = i >> 4;
        let (f, g) = match round {
            0 => (d ^ (b & (c ^ d)), i),
            1 => (c ^ (d & (b ^ c)), (5 * i + 1) & 15),
            2 => (b ^ c ^ d, (3 * i + 5) & 15),
            _ => (c ^ (b | !d), (7 * i) & 15),
        };
        let next_b = a
            .wrapping_add(f)
            .wrapping_add(u32::from_le(block.add(g).read()))
            .wrapping_add(k)
            .rotate_left(MD5_ROTATION[round][i & 3])
            .wrapping_add(b);
        a = d;
        d = c;
        c = b;
        b = next_b;
    }

    state.write([
        initial[0].wrapping_add(a),
        initial[1].wrapping_add(b),
        initial[2].wrapping_add(c),
        initial[3].wrapping_add(d),
    ]);
}

unsafe fn md5_update(ctx: *mut FLAC__MD5Context, mut input: *const u8, len: u32) {
    if len == 0 {
        return;
    }

    let [lo, hi] = addr_of!((*ctx).bytes).read();
    let (new_lo, carry) = lo.overflowing_add(len);
    addr_of_mut!((*ctx).bytes).write([new_lo, hi.wrapping_add(u32::from(carry))]);

    let block = addr_of_mut!((*ctx).r#in).cast::<u8>();
    let used = (lo & 63) as usize;
    let fill = 64 - used;
    let mut remaining = len as usize;

    if remaining < fill {
        ptr::copy_nonoverlapping(input, block.add(used), remaining);
        return;
    }

    ptr::copy_nonoverlapping(input, block.add(used), fill);
    md5_transform(ctx);
    input = input.add(fill);
    remaining -= fill;

    while remaining >= 64 {
        ptr::copy_nonoverlapping(input, block, 64);
        md5_transform(ctx);
        input = input.add(64);
        remaining -= 64;
    }

    if remaining != 0 {
        ptr::copy_nonoverlapping(input, block, remaining);
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__MD5Init(ctx: *mut FLAC__MD5Context) {
    addr_of_mut!((*ctx).buf).write(MD5_INITIAL);
    addr_of_mut!((*ctx).bytes).write([0, 0]);
    addr_of_mut!((*ctx).internal_buf).write(FLAC__multibyte { p8: ptr::null_mut() });
    addr_of_mut!((*ctx).capacity).write(0);
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__MD5Final(digest: *mut u8, ctx: *mut FLAC__MD5Context) {
    let [lo, hi] = addr_of!((*ctx).bytes).read();
    let block = addr_of_mut!((*ctx).r#in).cast::<u8>();
    let used = (lo & 63) as usize;

    block.add(used).write(0x80);
    if used >= 56 {
        ptr::write_bytes(block.add(used + 1), 0, 63 - used);
        md5_transform(ctx);
        ptr::write_bytes(block, 0, 56);
    } else {
        ptr::write_bytes(block.add(used + 1), 0, 55 - used);
    }

    block.add(56).cast::<u32>().write((lo << 3).to_le());
    block.add(60).cast::<u32>().write(((hi << 3) | (lo >> 29)).to_le());
    md5_transform(ctx);

    let state = addr_of!((*ctx).buf).read();
    for (i, word) in state.into_iter().enumerate() {
        digest.add(4 * i).cast::<u32>().write_unaligned(word.to_le());
    }

    let allocation = (*ctx).internal_buf.p8;
    if !allocation.is_null() {
        free(allocation.cast());
    }
    ptr::write_bytes(ctx.cast::<u8>(), 0, size_of::<FLAC__MD5Context>());
}

#[inline(always)]
unsafe fn store_sample<const WIDTH: usize>(dst: *mut u8, value: i32) -> *mut u8 {
    match WIDTH {
        1 => dst.write(value as u8),
        2 => dst.cast::<u16>().write_unaligned((value as u16).to_le()),
        3 => {
            dst.cast::<u16>().write_unaligned((value as u16).to_le());
            dst.add(2).write((value >> 16) as u8);
        }
        4 => dst.cast::<i32>().write_unaligned(value.to_le()),
        _ => unreachable!(),
    }
    dst.add(WIDTH)
}

#[inline]
unsafe fn format_fixed<const WIDTH: usize, const CHANNELS: usize>(
    mut dst: *mut u8,
    signal: *const *const i32,
    samples: usize,
) {
    if samples == 0 {
        return;
    }
    let mut planes = [ptr::null::<i32>(); CHANNELS];
    for (ch, plane) in planes.iter_mut().enumerate() {
        *plane = signal.add(ch).read();
    }
    for sample in 0..samples {
        for &plane in &planes {
            dst = store_sample::<WIDTH>(dst, plane.add(sample).read());
        }
    }
}

#[inline]
unsafe fn format_generic<const WIDTH: usize>(
    mut dst: *mut u8,
    signal: *const *const i32,
    channels: usize,
    samples: usize,
) {
    for sample in 0..samples {
        for ch in 0..channels {
            dst = store_sample::<WIDTH>(dst, signal.add(ch).read().add(sample).read());
        }
    }
}

unsafe fn format_input(
    dst: *mut u8,
    signal: *const *const i32,
    channels: u32,
    samples: u32,
    width: u32,
) {
    let count = samples as usize;
    match width.wrapping_mul(100).wrapping_add(channels) {
        101 => format_fixed::<1, 1>(dst, signal, count),
        102 => format_fixed::<1, 2>(dst, signal, count),
        104 => format_fixed::<1, 4>(dst, signal, count),
        106 => format_fixed::<1, 6>(dst, signal, count),
        108 => format_fixed::<1, 8>(dst, signal, count),
        201 => format_fixed::<2, 1>(dst, signal, count),
        202 => format_fixed::<2, 2>(dst, signal, count),
        204 => format_fixed::<2, 4>(dst, signal, count),
        206 => format_fixed::<2, 6>(dst, signal, count),
        208 => format_fixed::<2, 8>(dst, signal, count),
        301 => format_fixed::<3, 1>(dst, signal, count),
        302 => format_fixed::<3, 2>(dst, signal, count),
        401 => format_fixed::<4, 1>(dst, signal, count),
        402 => format_fixed::<4, 2>(dst, signal, count),
        404 => format_fixed::<4, 4>(dst, signal, count),
        406 => format_fixed::<4, 6>(dst, signal, count),
        408 => format_fixed::<4, 8>(dst, signal, count),
        _ => match width {
            1 => format_generic::<1>(dst, signal, channels as usize, count),
            2 => format_generic::<2>(dst, signal, channels as usize, count),
            3 => format_generic::<3>(dst, signal, channels as usize, count),
            4 => format_generic::<4>(dst, signal, channels as usize, count),
            _ => {}
        },
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__MD5Accumulate(
    ctx: *mut FLAC__MD5Context,
    signal: *const *const i32,
    channels: u32,
    samples: u32,
    bytes_per_sample: u32,
) -> FLAC__bool {
    let Some(bytes_needed) = (channels as usize)
        .checked_mul(bytes_per_sample as usize)
        .and_then(|frame_size| frame_size.checked_mul(samples as usize))
    else {
        return 0;
    };

    if bytes_needed == 0 {
        return 1;
    }

    if (*ctx).capacity < bytes_needed {
        let mut allocation = safe_realloc((*ctx).internal_buf.p8.cast(), bytes_needed);
        if allocation.is_null() {
            allocation = safe_malloc(bytes_needed);
        }
        addr_of_mut!((*ctx).internal_buf).write(FLAC__multibyte { p8: allocation.cast() });
        if allocation.is_null() {
            addr_of_mut!((*ctx).capacity).write(0);
            return 0;
        }
        addr_of_mut!((*ctx).capacity).write(bytes_needed);
    }

    let buffer = (*ctx).internal_buf.p8;
    format_input(buffer, signal, channels, samples, bytes_per_sample);
    md5_update(ctx, buffer, bytes_needed as u32);
    1
}
