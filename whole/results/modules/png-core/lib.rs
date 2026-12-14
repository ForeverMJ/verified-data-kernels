#![crate_type = "cdylib"]
#![allow(non_snake_case, non_upper_case_globals)]

// Port of the configured png.c unit. The other libpng units supply the
// allocator, diagnostics, and read/write teardown entry points below.
#[cfg(not(all(
    target_arch = "x86_64",
    target_os = "linux",
    target_env = "gnu",
    target_pointer_width = "64"
)))]
compile_error!("the supplied libpng layouts require x86-64 Linux glibc");

use std::ffi::{c_char, c_int, c_ulong, c_void, CStr};
use std::mem::size_of;
use std::ptr::{self, null, null_mut};

#[repr(C, align(8))]
pub struct Png {
    bytes: [u8; 1248],
}

#[repr(C, align(8))]
pub struct Info {
    bytes: [u8; 384],
}

#[repr(C)]
pub struct Color {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

#[repr(C)]
pub struct Time {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

#[repr(C)]
pub struct Xy {
    pub values: [i32; 8],
}

#[repr(C)]
pub struct Xyz {
    pub values: [i32; 9],
}

#[repr(C)]
pub struct Control {
    png: *mut Png,
    info: *mut Info,
    error_buf: *mut c_void,
    memory: *const u8,
    size: usize,
    flags: u32,
}

#[repr(C)]
pub struct Image {
    pub opaque: *mut Control,
    pub version: u32,
    pub width: u32,
    pub height: u32,
    pub format: u32,
    pub flags: u32,
    pub colormap_entries: u32,
    pub warning_or_error: u32,
    pub message: [c_char; 64],
}

const _: () = {
    assert!(size_of::<Png>() == 1248);
    assert!(size_of::<Info>() == 384);
    assert!(size_of::<Control>() == 48);
    assert!(size_of::<Image>() == 104);
    assert!(size_of::<Time>() == 8);
    assert!(size_of::<Color>() == 3);
};

pub type ErrorFn = Option<unsafe extern "C" fn(*mut Png, *const c_char)>;
pub type MallocFn = Option<unsafe extern "C" fn(*mut Png, usize) -> *mut c_void>;
pub type FreeFn = Option<unsafe extern "C" fn(*mut Png, *mut c_void)>;

extern "C" {
    fn memcmp(a: *const c_void, b: *const c_void, len: usize) -> c_int;
    fn free(p: *mut c_void);
    fn fclose(file: *mut c_void) -> c_int;
    fn longjmp(env: *mut c_void, value: c_int) -> !;

    fn png_malloc_base(p: *const Png, size: usize) -> *mut c_void;
    fn png_malloc_warn(p: *const Png, size: usize) -> *mut c_void;
    fn png_malloc(p: *const Png, size: usize) -> *mut c_void;
    fn png_calloc(p: *const Png, size: usize) -> *mut c_void;
    fn png_free(p: *const Png, allocation: *mut c_void);
    fn png_error(p: *const Png, message: *const c_char) -> !;
    fn png_warning(p: *const Png, message: *const c_char);
    fn png_chunk_benign_error(p: *const Png, message: *const c_char);
    fn png_fixed_error(p: *const Png, name: *const c_char) -> !;
    fn png_set_error_fn(p: *mut Png, data: *mut c_void, error: ErrorFn, warning: ErrorFn);
    fn png_set_mem_fn(p: *mut Png, data: *mut c_void, alloc: MallocFn, dealloc: FreeFn);
    fn png_destroy_read_struct(p: *mut *mut Png, i: *mut *mut Info, end: *mut *mut Info);
    fn png_destroy_write_struct(p: *mut *mut Png, i: *mut *mut Info);
}

#[link(name = "z")]
extern "C" {
    fn inflateReset(z: *mut c_void) -> c_int;
    fn crc32(crc: c_ulong, data: *const u8, len: u32) -> c_ulong;
}

#[inline]
unsafe fn field<T, S>(p: *const S, offset: usize) -> *const T {
    p.cast::<u8>().add(offset).cast::<T>()
}

#[inline]
unsafe fn slot<T, S>(p: *mut S, offset: usize) -> *mut T {
    p.cast::<u8>().add(offset).cast::<T>()
}

#[inline]
unsafe fn get<T: Copy, S>(p: *const S, offset: usize) -> T {
    field::<T, S>(p, offset).read()
}

#[inline]
unsafe fn put<T, S>(p: *mut S, offset: usize, value: T) {
    slot::<T, S>(p, offset).write(value);
}

unsafe fn cat(buf: *mut u8, size: usize, mut pos: usize, s: *const c_char) -> usize {
    if pos < size {
        if !s.is_null() {
            let mut s = s.cast::<u8>();
            while pos + 1 < size {
                let ch = *s;
                if ch == 0 {
                    break;
                }
                *buf.add(pos) = ch;
                pos += 1;
                s = s.add(1);
            }
        }
        *buf.add(pos) = 0;
    }
    pos
}

const VERSION: &CStr = c"1.8.0.git";

#[no_mangle]
pub extern "C" fn png_access_version_number() -> u32 {
    10800
}

#[no_mangle]
pub extern "C" fn png_get_header_ver(_: *const Png) -> *const c_char {
    VERSION.as_ptr()
}

#[no_mangle]
pub extern "C" fn png_get_libpng_ver(p: *const Png) -> *const c_char {
    png_get_header_ver(p)
}

#[no_mangle]
pub extern "C" fn png_get_header_version(_: *const Png) -> *const c_char {
    c" libpng version 1.8.0.git\n\n".as_ptr()
}

#[no_mangle]
pub extern "C" fn png_get_copyright(_: *const Png) -> *const c_char {
    c"\nlibpng version 1.8.0.git\n\
Copyright (c) 2018-2026 Cosmin Truta\n\
Copyright (c) 1998-2002,2004,2006-2018 Glenn Randers-Pehrson\n\
Copyright (c) 1996-1997 Andreas Dilger\n\
Copyright (c) 1995-1996 Guy Eric Schalnat, Group 42, Inc.\n".as_ptr()
}

#[no_mangle]
pub unsafe extern "C" fn png_set_sig_bytes(p: *mut Png, n: c_int) {
    if !p.is_null() {
        if n > 8 {
            png_error(p, c"Too many bytes for PNG signature".as_ptr());
        }
        put(p, 629, n.max(0) as u8);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_sig_cmp(s: *const u8, start: usize, count: usize) -> c_int {
    static SIG: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
    if count == 0 || start > 7 {
        return -1;
    }
    memcmp(s.add(start).cast(), SIG.as_ptr().add(start).cast(), count.min(8 - start))
}

#[no_mangle]
pub unsafe extern "C" fn png_zalloc(p: *mut c_void, items: u32, size: u32) -> *mut c_void {
    if p.is_null() {
        return null_mut();
    }
    if size != 0 && items as usize >= usize::MAX / size as usize {
        png_warning(p.cast(), c"Potential overflow in png_zalloc()".as_ptr());
        return null_mut();
    }
    png_malloc_warn(p.cast(), size as usize * items as usize)
}

#[no_mangle]
pub unsafe extern "C" fn png_zfree(p: *mut c_void, allocation: *mut c_void) {
    png_free(p.cast(), allocation);
}

#[no_mangle]
pub unsafe extern "C" fn png_reset_crc(p: *mut Png) {
    put(p, 596, crc32(0, null(), 0) as u32);
}

#[no_mangle]
pub unsafe extern "C" fn png_calculate_crc(p: *mut Png, mut data: *const u8, mut len: usize) {
    let flags = get::<u32, _>(p, 304);
    let ancillary = get::<u32, _>(p, 544) & (1 << 29) != 0;
    if len == 0 || (ancillary && flags & 0x300 == 0x300) || (!ancillary && flags & 0x800 != 0) {
        return;
    }
    let mut crc = get::<u32, _>(p, 596) as c_ulong;
    while len != 0 {
        let n = match len as u32 {
            0 => u32::MAX,
            n => n,
        };
        crc = crc32(crc, data, n);
        data = data.add(n as usize);
        len -= n as usize;
    }
    put(p, 596, crc as u32);
}

#[no_mangle]
pub unsafe extern "C" fn png_reset_zstream(p: *mut Png) -> c_int {
    if p.is_null() {
        -2
    } else {
        inflateReset(slot(p, 320))
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_zstream_error(p: *mut Png, code: c_int) {
    let msg = slot::<*const c_char, _>(p, 368);
    if (*msg).is_null() {
        *msg = match code {
            1 => c"unexpected end of LZ stream",
            2 => c"missing LZ dictionary",
            -1 => c"zlib IO error",
            -2 => c"bad parameters to zlib",
            -3 => c"damaged LZ stream",
            -4 => c"insufficient memory",
            -5 => c"truncated",
            -6 => c"unsupported zlib version",
            -7 => c"unexpected zlib return",
            _ => c"unexpected zlib return code",
        }.as_ptr();
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_user_version_check(p: *mut Png, version: *const c_char) -> c_int {
    let flags = slot::<u32, _>(p, 304);
    if version.is_null() {
        *flags |= 0x20000;
    } else {
        let mut dots = 0;
        for (i, &expected) in VERSION.to_bytes_with_nul().iter().enumerate() {
            let actual = *version.add(i) as u8;
            if actual != expected {
                *flags |= 0x20000;
            }
            if actual == b'.' {
                dots += 1;
            }
            if dots == 2 || actual == 0 || expected == 0 {
                break;
            }
        }
    }
    if *flags & 0x20000 == 0 {
        return 1;
    }
    let mut message = [0u8; 128];
    let b = message.as_mut_ptr();
    let n = cat(b, 128, 0, c"Application built with libpng-".as_ptr());
    let n = cat(b, 128, n, version);
    let n = cat(b, 128, n, c" but running with ".as_ptr());
    cat(b, 128, n, VERSION.as_ptr());
    png_warning(p, b.cast());
    0
}

// _setjmp must execute in the frame to which longjmp will return. Keep
// that returns-twice frame in assembly rather than exposing it to rustc.
std::arch::global_asm!(
    ".text",
    ".hidden png_rust_create_guard",
    ".type png_rust_create_guard,@function",
    "png_rust_create_guard:",
    ".cfi_startproc",
    "sub rsp, 216",
    ".cfi_adjust_cfa_offset 216",
    "mov [rsp + 200], rdi",
    "mov [rsp + 208], rsi",
    "mov rdi, rsp",
    "call _setjmp@PLT",
    "test eax, eax",
    "jnz 2f",
    "mov rdi, [rsp + 200]",
    "mov rsi, [rsp + 208]",
    "mov rdx, rsp",
    "call {body}",
    "jmp 3f",
    "2:",
    "xor eax, eax",
    "3:",
    "add rsp, 216",
    ".cfi_adjust_cfa_offset -216",
    "ret",
    ".cfi_endproc",
    ".size png_rust_create_guard, .-png_rust_create_guard",
    body = sym create_body,
);

extern "C" {
    fn png_rust_create_guard(p: *mut Png, version: *const c_char) -> *mut Png;
}

unsafe extern "C" fn create_body(p: *mut Png, version: *const c_char, env: *mut c_void) -> *mut Png {
    put(p, 208, env);
    put(p, 216, 0usize);
    put(p, 200, longjmp as unsafe extern "C" fn(*mut c_void, c_int) -> !);
    if png_user_version_check(p, version) == 0 {
        return null_mut();
    }
    let result = png_malloc_warn(p, size_of::<Png>()).cast::<Png>();
    if !result.is_null() {
        put(p, 384, png_zalloc as unsafe extern "C" fn(*mut c_void, u32, u32) -> *mut c_void);
        put(p, 392, png_zfree as unsafe extern "C" fn(*mut c_void, *mut c_void));
        put(p, 400, result);
        put(p, 200, null_mut::<c_void>());
        put(p, 208, null_mut::<c_void>());
        put(p, 216, 0usize);
        ptr::copy_nonoverlapping(p, result, 1);
    }
    result
}

#[no_mangle]
pub unsafe extern "C" fn png_create_png_struct(
    version: *const c_char,
    error_data: *mut c_void,
    error: ErrorFn,
    warning: ErrorFn,
    mem_data: *mut c_void,
    alloc: MallocFn,
    dealloc: FreeFn,
) -> *mut Png {
    let mut create = Png { bytes: [0; 1248] };
    let p = ptr::addr_of_mut!(create);
    put(p, 1116, 1_000_000u32);
    put(p, 1120, 1_000_000u32);
    put(p, 1124, 1000u32);
    put(p, 1128, 8_000_000usize);
    png_set_mem_fn(p, mem_data, alloc, dealloc);
    png_set_error_fn(p, error_data, error, warning);
    png_rust_create_guard(p, version)
}

#[no_mangle]
pub unsafe extern "C" fn png_create_info_struct(p: *const Png) -> *mut Info {
    if p.is_null() {
        return null_mut();
    }
    let i = png_malloc_base(p, size_of::<Info>()).cast::<Info>();
    if !i.is_null() {
        i.write_bytes(0, 1);
    }
    i
}

#[no_mangle]
pub unsafe extern "C" fn png_destroy_info_struct(p: *const Png, ip: *mut *mut Info) {
    if p.is_null() || ip.is_null() {
        return;
    }
    let i = *ip;
    if !i.is_null() {
        *ip = null_mut();
        png_free_data(p, i, 0xffff, -1);
        i.write_bytes(0, 1);
        png_free(p, i.cast());
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_info_init_3(ip: *mut *mut Info, size: usize) {
    let mut i = *ip;
    if i.is_null() {
        return;
    }
    if size < size_of::<Info>() {
        *ip = null_mut();
        free(i.cast());
        i = png_malloc_base(null(), size_of::<Info>()).cast();
        if i.is_null() {
            return;
        }
        *ip = i;
    }
    i.write_bytes(0, 1);
}

#[no_mangle]
pub unsafe extern "C" fn png_data_freer(p: *const Png, i: *mut Info, freer: c_int, mask: u32) {
    if !p.is_null() && !i.is_null() {
        let owned = slot::<u32, _>(i, 252);
        match freer {
            1 => *owned |= mask,
            2 => *owned &= !mask,
            _ => png_error(p, c"Unknown freer parameter in png_data_freer".as_ptr()),
        }
    }
}

unsafe fn release<S>(p: *const Png, s: *mut S, offset: usize) {
    let q = slot::<*mut c_void, _>(s, offset);
    png_free(p, *q);
    *q = null_mut();
}

unsafe fn release_pair<S>(p: *const Png, s: *mut S, a: usize, b: usize) {
    let a = slot::<*mut c_void, _>(s, a);
    let b = slot::<*mut c_void, _>(s, b);
    png_free(p, *a);
    png_free(p, *b);
    *a = null_mut();
    *b = null_mut();
}

unsafe fn release_records(
    p: *const Png,
    i: *mut Info,
    array_offset: usize,
    count_offset: usize,
    stride: usize,
    first: usize,
    second: Option<usize>,
    index: c_int,
) -> bool {
    let base = slot::<*mut u8, _>(i, array_offset);
    if (*base).is_null() {
        return false;
    }
    if index == -1 {
        let count = slot::<c_int, _>(i, count_offset);
        let mut j = 0;
        while j < *count {
            let record = (*base).add(j as usize * stride);
            png_free(p, get(record, first));
            if let Some(second) = second {
                png_free(p, get((*base).add(j as usize * stride), second));
            }
            j += 1;
        }
        release(p, i, array_offset);
        *count = 0;
        true
    } else {
        let record = (*base).offset(index as isize * stride as isize);
        if let Some(second) = second {
            release_pair(p, record, first, second);
        } else {
            release(p, record, first);
        }
        false
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_free_data(p: *const Png, i: *mut Info, mut mask: u32, index: c_int) {
    if p.is_null() || i.is_null() {
        return;
    }
    let owned = slot::<u32, _>(i, 252);
    let valid = slot::<u32, _>(i, 8);

    if *owned & mask & 0x4000 != 0 && release_records(p, i, 120, 108, 56, 8, None, index) {
        put(i, 112, 0i32);
    }
    if *owned & mask & 0x2000 != 0 {
        *valid &= !0x0010;
        release(p, i, 144);
        put(i, 34, 0u16);
    }
    if *owned & mask & 0x0100 != 0 {
        release_pair(p, i, 288, 296);
        *valid &= !0x4000;
    }
    if *owned & mask & 0x0080 != 0 {
        release_pair(p, i, 216, 232);
        let params = slot::<*const *mut c_void, _>(i, 240);
        if !(*params).is_null() {
            let mut j = 0;
            while j < get::<u8, _>(i, 249) as usize {
                png_free(p, *(*params).add(j));
                j += 1;
            }
            release(p, i, 240);
        }
        *valid &= !0x0400;
    }
    if *owned & mask & 0x0010 != 0 {
        release_pair(p, i, 56, 64);
        *valid &= !0x1000;
    }
    if *owned & mask & 0x0020 != 0
        && release_records(p, i, 272, 280, 32, 0, Some(16), index)
    {
        *valid &= !0x2000;
    }
    if *owned & mask & 0x0200 != 0 {
        release_records(p, i, 256, 264, 32, 8, None, index);
    }
    if *owned & mask & 0x8000 != 0 {
        if !get::<*mut c_void, _>(i, 200).is_null() {
            release(p, i, 200);
        }
        *valid &= !0x10000;
    }
    if *owned & mask & 0x0008 != 0 {
        release(p, i, 208);
        *valid &= !0x0040;
    }
    if *owned & mask & 0x1000 != 0 {
        release(p, i, 24);
        *valid &= !0x0008;
        put(i, 32, 0u16);
    }
    if *owned & mask & 0x0040 != 0 {
        let rows = slot::<*const *mut c_void, _>(i, 304);
        if !(*rows).is_null() {
            let mut j = 0;
            while j < get::<u32, _>(i, 4) as usize {
                png_free(p, *(*rows).add(j));
                j += 1;
            }
            release(p, i, 304);
        }
        *valid &= !0x8000;
    }
    if index != -1 {
        mask &= !0x4220;
    }
    *owned &= !mask;
}

#[no_mangle]
pub unsafe extern "C" fn png_get_io_ptr(p: *const Png) -> *mut c_void {
    if p.is_null() { null_mut() } else { get(p, 264) }
}

#[no_mangle]
pub unsafe extern "C" fn png_init_io(p: *mut Png, file: *mut c_void) {
    if !p.is_null() {
        put(p, 264, file);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_save_int_32(buf: *mut u8, value: i32) {
    ptr::copy_nonoverlapping(value.to_be_bytes().as_ptr(), buf, 4);
}

unsafe fn decimal(mut value: u32, min_digits: usize, out: *mut u8) -> usize {
    let mut digits = [0; 10];
    let mut n = 0;
    loop {
        digits[n] = b'0' + (value % 10) as u8;
        n += 1;
        value /= 10;
        if value == 0 && n >= min_digits {
            break;
        }
    }
    for j in 0..n {
        *out.add(j) = digits[n - 1 - j];
    }
    n
}

#[no_mangle]
pub unsafe extern "C" fn png_convert_to_rfc1123_buffer(out: *mut c_char, time: *const Time) -> c_int {
    if out.is_null() {
        return 0;
    }
    let Time { year, month, day, hour, minute, second } = *time;
    if year > 9999 || !(1..=12).contains(&month) || !(1..=31).contains(&day)
        || hour > 23 || minute > 59 || second > 60
    {
        return 0;
    }
    const MONTHS: &[u8; 36] = b"JanFebMarAprMayJunJulAugSepOctNovDec";
    let out = out.cast::<u8>();
    let mut n = decimal(day as u32, 1, out);
    *out.add(n) = b' ';
    ptr::copy_nonoverlapping(MONTHS.as_ptr().add((month as usize - 1) * 3), out.add(n + 1), 3);
    n += 4;
    *out.add(n) = b' ';
    n += 1 + decimal(year as u32, 1, out.add(n + 1));
    for (separator, value) in [(b' ', hour), (b':', minute), (b':', second)] {
        *out.add(n) = separator;
        n += 1 + decimal(value as u32, 2, out.add(n + 1));
    }
    ptr::copy_nonoverlapping(b" +0000\0".as_ptr(), out.add(n), 7);
    1
}

#[no_mangle]
pub unsafe extern "C" fn png_build_grayscale_palette(depth: c_int, palette: *mut Color) {
    if palette.is_null() || !matches!(depth, 1 | 2 | 4 | 8) {
        return;
    }
    let count = 1usize << depth;
    let increment = 255 / (count - 1);
    for i in 0..count {
        let v = (i * increment) as u8;
        palette.add(i).write(Color { red: v, green: v, blue: v });
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_handle_as_unknown(p: *const Png, name: *const u8) -> c_int {
    if p.is_null() || name.is_null() {
        return 0;
    }
    let count = get::<u32, _>(p, 988);
    if count == 0 {
        return 0;
    }
    let list = get::<*const u8, _>(p, 992);
    let mut entry = list.add(count.wrapping_mul(5) as usize);
    loop {
        entry = entry.sub(5);
        if memcmp(name.cast(), entry.cast(), 4) == 0 {
            return *entry.add(4) as c_int;
        }
        if entry <= list {
            return 0;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_chunk_unknown_handling(p: *const Png, name: u32) -> c_int {
    let [a, b, c, d] = name.to_be_bytes();
    png_handle_as_unknown(p, [a, b, c, d, 0].as_ptr())
}

#[no_mangle]
pub unsafe extern "C" fn png_set_option(p: *mut Png, option: c_int, on: c_int) -> c_int {
    if p.is_null() || !(0..10).contains(&option) || option & 1 != 0 {
        return 1;
    }
    let options = slot::<u32, _>(p, 960);
    let old = *options;
    let mask = 3 << option;
    *options = (old & !mask) | ((2 + u32::from(on != 0)) << option);
    ((old & mask) >> option) as c_int
}

#[no_mangle]
pub unsafe extern "C" fn png_image_free(image: *mut Image) {
    if image.is_null() {
        return;
    }
    let cp = (*image).opaque;
    if cp.is_null() || !(*cp).error_buf.is_null() {
        return;
    }
    let p = (*cp).png;
    if !p.is_null() {
        if (*cp).flags & 2 != 0 {
            let io = slot::<*mut c_void, _>(p, 264);
            let file = *io;
            (*cp).flags &= !2;
            if !file.is_null() {
                *io = null_mut();
                fclose(file);
            }
        }
        let mut local = cp.read();
        (*image).opaque = ptr::addr_of_mut!(local);
        png_free(local.png, cp.cast());
        let p = ptr::addr_of_mut!(local.png);
        let i = ptr::addr_of_mut!(local.info);
        if local.flags & 1 != 0 {
            png_destroy_write_struct(p, i);
        } else {
            png_destroy_read_struct(p, i, null_mut());
        }
    }
    (*image).opaque = null_mut();
}

#[no_mangle]
pub unsafe extern "C" fn png_image_error(image: *mut Image, message: *const c_char) -> c_int {
    cat(ptr::addr_of_mut!((*image).message).cast(), 64, 0, message);
    (*image).warning_or_error |= 2;
    png_image_free(image);
    0
}

#[no_mangle]
pub unsafe extern "C" fn png_check_IHDR(
    p: *const Png,
    width: u32,
    height: u32,
    depth: c_int,
    color: c_int,
    interlace: c_int,
    compression: c_int,
    filter: c_int,
) {
    let mut error = false;
    macro_rules! check {
        ($condition:expr, $message:expr) => {
            if $condition {
                png_warning(p, $message.as_ptr());
                error = true;
            }
        };
    }
    check!(width == 0, c"Image width is zero in IHDR");
    check!(width > 0x7fff_ffff, c"Invalid image width in IHDR");
    check!(
        (width.wrapping_add(7) as usize & !7) > (usize::MAX - 49) / 8 - 1,
        c"Image width is too large for this architecture"
    );
    check!(width > get::<u32, _>(p, 1116), c"Image width exceeds user limit in IHDR");
    check!(height == 0, c"Image height is zero in IHDR");
    check!(height > 0x7fff_ffff, c"Invalid image height in IHDR");
    check!(height > get::<u32, _>(p, 1120), c"Image height exceeds user limit in IHDR");
    check!(!matches!(depth, 1 | 2 | 4 | 8 | 16), c"Invalid bit depth in IHDR");
    check!(!matches!(color, 0 | 2 | 3 | 4 | 6), c"Invalid color type in IHDR");
    check!(
        (color == 3 && depth > 8) || (matches!(color, 2 | 4 | 6) && depth < 8),
        c"Invalid color type/bit depth combination in IHDR"
    );
    check!(interlace >= 2, c"Unknown interlace method in IHDR");
    check!(compression != 0, c"Unknown compression method in IHDR");
    let in_png = || get::<u32, _>(p, 300) & 0x1000 != 0;
    if in_png() && get::<u32, _>(p, 1008) != 0 {
        png_warning(p, c"MNG features are not allowed in a PNG datastream".as_ptr());
    }
    if filter != 0 {
        check!(
            !(get::<u32, _>(p, 1008) & 4 != 0 && filter == 64 && !in_png()
                && matches!(color, 2 | 6)),
            c"Unknown filter method in IHDR"
        );
        if in_png() {
            check!(true, c"Invalid filter method in IHDR");
        }
    }
    if error {
        png_error(p, c"Invalid IHDR data".as_ptr());
    }
}

unsafe fn icc_error(p: *const Png, name: *const c_char, value: u32, reason: &CStr) -> c_int {
    let mut message = [0u8; 196];
    let b = message.as_mut_ptr();
    let n = cat(b, 196, 0, c"profile '".as_ptr());
    let n = cat(b, n + 79, n, name);
    let mut n = cat(b, 196, n, c"': ".as_ptr());
    let tag = value.to_be_bytes();
    if tag.iter().all(|&c| c == b' ' || c.is_ascii_alphanumeric()) {
        let quoted = [b'\'', tag[0], tag[1], tag[2], tag[3], b'\'', b':', b' '];
        ptr::copy_nonoverlapping(quoted.as_ptr(), b.add(n), quoted.len());
        n += quoted.len();
    } else {
        let mut shift = 28;
        while shift != 0 && value >> shift == 0 {
            shift -= 4;
        }
        loop {
            *b.add(n) = b"0123456789ABCDEF"[((value >> shift) & 15) as usize];
            n += 1;
            if shift == 0 {
                break;
            }
            shift -= 4;
        }
        n = cat(b, 196, n, c"h: ".as_ptr());
    }
    cat(b, 196, n, reason.as_ptr());
    png_chunk_benign_error(p, b.cast());
    0
}

#[inline]
unsafe fn be32(p: *const u8, offset: usize) -> u32 {
    u32::from_be(p.add(offset).cast::<u32>().read_unaligned())
}

#[no_mangle]
pub unsafe extern "C" fn png_icc_check_length(p: *const Png, name: *const c_char, len: u32) -> c_int {
    if len < 132 {
        return icc_error(p, name, len, c"too short");
    }
    if len as usize > get::<usize, _>(p, 1128) {
        return icc_error(p, name, len, c"profile too long");
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn png_icc_check_header(
    p: *const Png,
    name: *const c_char,
    len: u32,
    profile: *const u8,
    color: c_int,
) -> c_int {
    let error = |value, reason| icc_error(p, name, value, reason);
    let declared = be32(profile, 0);
    if declared != len {
        return error(declared, c"length does not match profile");
    }
    if *profile.add(8) > 3 && len & 3 != 0 {
        return error(len, c"invalid length");
    }
    let tags = be32(profile, 128);
    if tags > 357_913_930 || len < 132 + 12 * tags {
        return error(tags, c"tag count too large");
    }
    let intent = be32(profile, 64);
    if intent >= 0xffff {
        return error(intent, c"invalid rendering intent");
    }
    if intent >= 4 {
        error(intent, c"intent outside defined range");
    }
    let signature = be32(profile, 36);
    if signature != u32::from_be_bytes(*b"acsp") {
        return error(signature, c"invalid signature");
    }
    const D50: [u8; 12] = [0, 0, 0xf6, 0xd6, 0, 1, 0, 0, 0, 0, 0xd3, 0x2d];
    if memcmp(profile.add(68).cast(), D50.as_ptr().cast(), D50.len()) != 0 {
        error(0, c"PCS illuminant is not D50");
    }
    let space = be32(profile, 16);
    match &space.to_be_bytes() {
        b"RGB " if color & 2 == 0 => {
            return error(space, c"RGB color space not permitted on grayscale PNG");
        }
        b"GRAY" if color & 2 != 0 => {
            return error(space, c"Gray color space not permitted on RGB PNG");
        }
        b"RGB " | b"GRAY" => {}
        _ => return error(space, c"invalid ICC profile color space"),
    }
    let class = be32(profile, 12);
    match &class.to_be_bytes() {
        b"scnr" | b"mntr" | b"prtr" | b"spac" => {}
        b"abst" => return error(class, c"invalid embedded Abstract ICC profile"),
        b"link" => return error(class, c"unexpected DeviceLink ICC profile class"),
        b"nmcl" => { error(class, c"unexpected NamedColor ICC profile class"); }
        _ => { error(class, c"unrecognized ICC profile class"); }
    }
    let pcs = be32(profile, 20);
    match &pcs.to_be_bytes() {
        b"XYZ " | b"Lab " => 1,
        _ => error(pcs, c"unexpected ICC PCS encoding"),
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_icc_check_tag_table(
    p: *const Png,
    name: *const c_char,
    len: u32,
    profile: *const u8,
) -> c_int {
    let count = be32(profile, 128);
    for j in 0..count as usize {
        let tag = profile.add(132 + 12 * j);
        let id = be32(tag, 0);
        let start = be32(tag, 4);
        let size = be32(tag, 8);
        if start > len || size > len - start {
            return icc_error(p, name, id, c"ICC profile tag outside profile");
        }
        if start & 3 != 0 {
            icc_error(p, name, id, c"ICC profile tag start not a multiple of 4");
        }
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn png_check_fp_number(
    s: *const c_char,
    size: usize,
    state: *mut c_int,
    position: *mut usize,
) -> c_int {
    let mut st = *state;
    let mut i = *position;
    while i < size {
        let kind = match *s.add(i) as u8 {
            b'+' => 4,
            b'-' => 4 | 128,
            b'.' => 16,
            b'0' => 8,
            b'1'..=b'9' => 8 | 256,
            b'e' | b'E' => 32,
            _ => break,
        };
        match (st & 3) + (kind & 60) {
            4 if st & 60 == 0 => st |= kind,
            16 if st & 16 == 0 => {
                if st & 8 != 0 {
                    st |= kind;
                } else {
                    st = 1 | kind | (st & 448);
                }
            }
            8 => {
                if st & 16 != 0 {
                    st = 1 | 16 | (st & 448);
                }
                st |= kind | 64;
            }
            9 => st |= kind | 64,
            32 | 33 if st & 8 != 0 => st = 2 | (st & 448),
            6 if st & 60 == 0 => st |= 4,
            10 => st |= 8 | 64,
            _ => break,
        }
        i += 1;
    }
    *state = st;
    *position = i;
    (st & 8 != 0) as c_int
}

#[no_mangle]
pub unsafe extern "C" fn png_check_fp_string(s: *const c_char, size: usize) -> c_int {
    let mut state = 0;
    let mut i = 0;
    if png_check_fp_number(s, size, &mut state, &mut i) != 0 && (i == size || *s.add(i) == 0) {
        state
    } else {
        0
    }
}

fn pow10(mut power: i32) -> f64 {
    if power < -307 {
        return 0.0;
    }
    let reciprocal = power < 0;
    power = power.abs();
    let mut result = 1.0;
    let mut multiplier = 10.0;
    while power > 0 {
        if power & 1 != 0 {
            result *= multiplier;
        }
        multiplier *= multiplier;
        power >>= 1;
    }
    if reciprocal { 1.0 / result } else { result }
}

#[inline]
unsafe fn emit(out: &mut *mut u8, byte: u8) {
    **out = byte;
    *out = (*out).add(1);
}

#[no_mangle]
pub unsafe extern "C" fn png_ascii_from_fp(
    p: *const Png,
    ascii: *mut c_char,
    mut size: usize,
    mut fp: f64,
    precision: u32,
) {
    let precision = if precision == 0 { 15 } else { precision.min(16) };
    if size < precision as usize + 5 {
        png_error(p, c"ASCII conversion buffer too small".as_ptr());
    }
    let mut out = ascii.cast::<u8>();
    if fp < 0.0 {
        fp = -fp;
        emit(&mut out, b'-');
        size -= 1;
    }
    if !(fp >= f64::MIN_POSITIVE) {
        emit(&mut out, b'0');
        *out = 0;
        return;
    }
    if fp > f64::MAX {
        ptr::copy_nonoverlapping(b"inf\0".as_ptr(), out, 4);
        return;
    }
    let binary_exp = ((fp.to_bits() >> 52) & 0x7ff) as i32 - 1022;
    let mut exp = (binary_exp * 77) >> 8;
    let mut base = pow10(exp);
    while base < f64::MIN_POSITIVE || base < fp {
        let test = pow10(exp + 1);
        if test > f64::MAX {
            break;
        }
        exp += 1;
        base = test;
    }
    fp /= base;
    while fp >= 1.0 {
        fp /= 10.0;
        exp += 1;
    }

    let mut zeros = if exp < 0 && exp > -3 {
        let n = (-exp) as u32;
        exp = 0;
        n
    } else {
        0
    };
    let mut lead = zeros;
    let mut digits = 0u32;
    loop {
        fp *= 10.0;
        let mut digit;
        if digits + zeros + 1 < precision + lead {
            digit = fp.trunc() as i32;
            fp -= f64::from(digit);
        } else {
            digit = (fp + 0.5).floor() as i32;
            if digit > 9 {
                if zeros > 0 {
                    zeros -= 1;
                    digit = 1;
                    if digits == 0 {
                        lead -= 1;
                    }
                } else {
                    while digits > 0 && digit > 9 {
                        out = out.sub(1);
                        let mut ch = *out;
                        if exp != -1 {
                            exp += 1;
                        } else if ch == b'.' {
                            out = out.sub(1);
                            ch = *out;
                            size += 1;
                            exp = 1;
                        }
                        digits -= 1;
                        digit = i32::from(ch) - 47;
                    }
                    if digit > 9 {
                        if exp == -1 {
                            out = out.sub(1);
                            if *out == b'.' {
                                size += 1;
                                exp = 1;
                            }
                        } else {
                            exp += 1;
                        }
                        digit = 1;
                    }
                }
            }
            fp = 0.0;
        }
        if digit == 0 {
            zeros += 1;
            if digits == 0 {
                lead += 1;
            }
        } else {
            digits = digits.wrapping_add(zeros.wrapping_sub(lead));
            lead = 0;
            while zeros > 0 {
                if exp != -1 {
                    if exp == 0 {
                        emit(&mut out, b'.');
                        size -= 1;
                    }
                    exp -= 1;
                }
                emit(&mut out, b'0');
                zeros -= 1;
            }
            if exp != -1 {
                if exp == 0 {
                    emit(&mut out, b'.');
                    size -= 1;
                }
                exp -= 1;
            }
            emit(&mut out, (48 + digit) as u8);
            digits += 1;
        }
        if digits + zeros >= precision + lead || fp <= f64::MIN_POSITIVE {
            break;
        }
    }

    if (-1..=2).contains(&exp) {
        for _ in 0..exp {
            emit(&mut out, b'0');
        }
        *out = 0;
        return;
    }

    size -= digits as usize;
    emit(&mut out, b'E');
    size -= 1;
    if exp < 0 {
        emit(&mut out, b'-');
        size -= 1;
    }
    let mut exponent = [0u8; 10];
    let n = decimal(exp.unsigned_abs(), 1, exponent.as_mut_ptr());
    if size > n {
        ptr::copy_nonoverlapping(exponent.as_ptr(), out, n);
        *out.add(n) = 0;
        return;
    }
    png_error(p, c"ASCII conversion buffer too small".as_ptr());
}

#[no_mangle]
pub unsafe extern "C" fn png_ascii_from_fixed(
    p: *const Png,
    ascii: *mut c_char,
    size: usize,
    fp: i32,
) {
    if size <= 12 {
        png_error(p, c"ASCII conversion buffer too small".as_ptr());
    }
    let mut out = ascii.cast::<u8>();
    if fp < 0 {
        emit(&mut out, b'-');
    }
    let magnitude = fp.unsigned_abs();
    if magnitude == 0 || magnitude >= 100_000 {
        out = out.add(decimal(magnitude / 100_000, 1, out));
    }
    let mut fraction = magnitude % 100_000;
    if fraction != 0 {
        emit(&mut out, b'.');
        let mut divisor = 10_000;
        while fraction != 0 {
            emit(&mut out, b'0' + (fraction / divisor) as u8);
            fraction %= divisor;
            divisor /= 10;
        }
    }
    *out = 0;
}

#[no_mangle]
pub unsafe extern "C" fn png_fixed(p: *const Png, fp: f64, text: *const c_char) -> i32 {
    let r = (100_000.0 * fp + 0.5).floor();
    if r > 2147483647.0 || r < -2147483648.0 {
        png_fixed_error(p, text);
    }
    if r.is_nan() { i32::MIN } else { r as i32 }
}

#[no_mangle]
pub unsafe extern "C" fn png_fixed_ITU(p: *const Png, fp: f64, text: *const c_char) -> u32 {
    let r = (10_000.0 * fp + 0.5).floor();
    if r > 2147483647.0 || r < 0.0 {
        png_fixed_error(p, text);
    }
    r as u32
}

fn rounded_fixed(value: f64) -> Option<i32> {
    let r = (value + 0.5).floor();
    if (-2147483648.0..=2147483647.0).contains(&r) {
        Some(r as i32)
    } else {
        None
    }
}

fn muldiv(a: i32, times: i32, divisor: i32) -> Option<i32> {
    if divisor == 0 {
        None
    } else if a == 0 || times == 0 {
        Some(0)
    } else {
        rounded_fixed(f64::from(a) * f64::from(times) / f64::from(divisor))
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_muldiv(result: *mut i32, a: i32, times: i32, divisor: i32) -> c_int {
    if let Some(r) = muldiv(a, times, divisor) {
        *result = r;
        1
    } else {
        0
    }
}

#[no_mangle]
pub extern "C" fn png_reciprocal(a: i32) -> i32 {
    rounded_fixed(1e10 / f64::from(a)).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn png_reciprocal2(a: i32, b: i32) -> i32 {
    if a != 0 && b != 0 {
        rounded_fixed(1e15 / f64::from(a) / f64::from(b)).unwrap_or(0)
    } else {
        0
    }
}

fn fp_add(a: i32, b: i32) -> Option<i32> {
    if (a > 0 && i32::MAX - a < b) || (a < 0 && -i32::MAX - a > b) {
        None
    } else {
        Some(a.wrapping_add(b))
    }
}

fn fp_sub(a: i32, b: i32) -> Option<i32> {
    if (b > 0 && -i32::MAX + b > a) || (b < 0 && i32::MAX + b < a) {
        None
    } else {
        Some(a.wrapping_sub(b))
    }
}

fn sum3(a: i32, b: i32, c: i32) -> Option<i32> {
    fp_add(a, fp_add(b, c)?)
}

#[no_mangle]
pub unsafe extern "C" fn png_xy_from_XYZ(xy: *mut Xy, xyz: *const Xyz) -> c_int {
    let result = || -> Option<()> {
        let [rx, ry, rz, gx, gy, gz, bx, by, bz] = (*xyz).values;
        let out = xy.cast::<i32>();
        let rd = sum3(rx, ry, rz)?;
        out.write(muldiv(rx, 100_000, rd)?);
        out.add(1).write(muldiv(ry, 100_000, rd)?);
        let gd = sum3(gx, gy, gz)?;
        out.add(2).write(muldiv(gx, 100_000, gd)?);
        out.add(3).write(muldiv(gy, 100_000, gd)?);
        let bd = sum3(bx, by, bz)?;
        out.add(4).write(muldiv(bx, 100_000, bd)?);
        out.add(5).write(muldiv(by, 100_000, bd)?);
        let wd = sum3(bd, rd, gd)?;
        let wx = sum3(rx, gx, bx)?;
        let wy = sum3(ry, gy, by)?;
        out.add(6).write(muldiv(wx, 100_000, wd)?);
        out.add(7).write(muldiv(wy, 100_000, wd)?);
        Some(())
    };
    result().is_none() as c_int
}

#[no_mangle]
pub unsafe extern "C" fn png_XYZ_from_xy(xyz: *mut Xyz, xy: *const Xy) -> c_int {
    let result = || -> Option<()> {
        let [rx, ry, gx, gy, bx, by, wx, wy] = (*xy).values;
        for (x, y, minimum_y) in [(rx, ry, 0), (gx, gy, 0), (bx, by, 0), (wx, wy, 5)] {
            if !(0..=110_000).contains(&x) || !(minimum_y..=110_000 - x).contains(&y) {
                return None;
            }
        }
        let cross = |a, b, c, d| fp_sub(muldiv(a, b, 8)?, muldiv(c, d, 8)?);
        let denominator = cross(gx - bx, ry - by, gy - by, rx - bx)?;
        let ri = muldiv(wy, denominator, cross(gx - bx, wy - by, gy - by, wx - bx)?)?;
        if ri <= wy {
            return None;
        }
        let gi = muldiv(wy, denominator, cross(ry - by, wx - bx, rx - bx, wy - by)?)?;
        if gi <= wy {
            return None;
        }
        let bs = fp_sub(fp_sub(png_reciprocal(wy), png_reciprocal(ri))?, png_reciprocal(gi))?;
        if bs <= 0 {
            return None;
        }
        let out = xyz.cast::<i32>();
        for (j, (x, y, numerator, denominator)) in [
            (rx, ry, 100_000, ri),
            (gx, gy, 100_000, gi),
            (bx, by, bs, 100_000),
        ].into_iter().enumerate() {
            out.add(3 * j).write(muldiv(x, numerator, denominator)?);
            out.add(3 * j + 1).write(muldiv(y, numerator, denominator)?);
            out.add(3 * j + 2).write(muldiv(100_000 - x - y, numerator, denominator)?);
        }
        Some(())
    };
    result().is_none() as c_int
}

#[no_mangle]
pub unsafe extern "C" fn png_set_rgb_coefficients(p: *mut Png) {
    if get::<u8, _>(p, 1001) != 0 {
        return;
    }
    let chunks = get::<u32, _>(p, 504);
    let have_chromaticities = chunks & (1 << 16) != 0
        || (chunks & (1 << 23) == 0 && chunks & (1 << 6) != 0);
    let mut xyz = Xyz { values: [0; 9] };
    if !have_chromaticities || png_XYZ_from_xy(&mut xyz, field(p, 680)) != 0 {
        put(p, 1002, 6968u16);
        put(p, 1004, 23434u16);
        return;
    }
    let mut rgb = [xyz.values[1], xyz.values[4], xyz.values[7]];
    let total = rgb[0].wrapping_add(rgb[1]).wrapping_add(rgb[2]);
    if total <= 0 {
        return;
    }
    for v in &mut rgb {
        if *v < 0 {
            return;
        }
        match muldiv(*v, 32768, total) {
            Some(n) if (0..=32768).contains(&n) => *v = n,
            _ => return,
        }
    }
    let [r, g, b] = rgb;
    let sum = r + g + b;
    if sum > 32769 {
        return;
    }
    if sum != 32768 {
        let i = if g >= r && g >= b { 1 } else if r >= g && r >= b { 0 } else { 2 };
        rgb[i] += if sum > 32768 { -1 } else { 1 };
    }
    if rgb[0] + rgb[1] + rgb[2] != 32768 {
        png_error(p, c"internal error handling cHRM coefficients".as_ptr());
    }
    put(p, 1002, rgb[0] as u16);
    put(p, 1004, rgb[1] as u16);
}

#[no_mangle]
pub extern "C" fn png_gamma_significant(gamma: i32) -> c_int {
    (!(95_000..=105_000).contains(&gamma)) as c_int
}

fn gamma_sample(sample: f64, max: u32, gamma: i32) -> u32 {
    let corrected = (f64::from(max) * sample.powf(f64::from(gamma) * 0.00001) + 0.5).floor();
    // The callers narrow to a byte or a 16-bit sample.
    if corrected >= 0.0 && corrected < 2147483648.0 {
        corrected as u32
    } else {
        0
    }
}

#[no_mangle]
pub extern "C" fn png_gamma_8bit_correct(value: u32, gamma: i32) -> u8 {
    if value > 0 && value < 255 {
        gamma_sample(f64::from(value) / 255.0, 255, gamma) as u8
    } else {
        value as u8
    }
}

#[no_mangle]
pub extern "C" fn png_gamma_16bit_correct(value: u32, gamma: i32) -> u16 {
    if value > 0 && value < 65535 {
        gamma_sample(f64::from(value) / 65535.0, 65535, gamma) as u16
    } else {
        value as u16
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_gamma_correct(p: *mut Png, value: u32, gamma: i32) -> u16 {
    if get::<u8, _>(p, 624) == 8 {
        png_gamma_8bit_correct(value, gamma) as u16
    } else {
        png_gamma_16bit_correct(value, gamma)
    }
}

unsafe fn destroy_16bit(p: *mut Png, offset: usize) {
    let table = slot::<*const *mut c_void, _>(p, offset);
    if !(*table).is_null() {
        let count = 1usize << (8 - get::<i32, _>(p, 712));
        for j in 0..count {
            png_free(p, *(*table).add(j));
        }
        release(p, p, offset);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_destroy_gamma_table(p: *mut Png) {
    release(p, p, 736);
    destroy_16bit(p, 744);
    release(p, p, 752);
    release(p, p, 760);
    destroy_16bit(p, 768);
    destroy_16bit(p, 776);
}

unsafe fn build_8bit(p: *mut Png, offset: usize, gamma: i32) {
    let table = png_malloc(p, 256).cast::<u8>();
    put(p, offset, table);
    let correct = png_gamma_significant(gamma) != 0;
    for j in 0..256u32 {
        *table.add(j as usize) = if correct { png_gamma_8bit_correct(j, gamma) } else { j as u8 };
    }
}

unsafe fn build_16bit(p: *mut Png, offset: usize, shift: u32, gamma: i32, chop: bool) {
    let bits = 8 - shift;
    let count = 1u32 << bits;
    let max = (count << 8) - 1;
    let table = png_calloc(p, count as usize * size_of::<*mut u16>()).cast::<*mut u16>();
    put(p, offset, table);
    let correct = png_gamma_significant(gamma) != 0;
    let invmax = 1.0 / f64::from(max);
    for i in 0..count {
        let sub = png_malloc(p, 256 * size_of::<u16>()).cast::<u16>();
        *table.add(i as usize) = sub;
        if !chop {
            for j in 0..256u32 {
                let value = (j << bits) + i;
                *sub.add(j as usize) = if correct {
                    gamma_sample(f64::from(value) * invmax, 65535, gamma) as u16
                } else if shift != 0 {
                    ((value * 65535 + (1 << (15 - shift))) / max) as u16
                } else {
                    value as u16
                };
            }
        }
    }
    if chop {
        let mut last = 0;
        for i in 0..=255 {
            let out = i * 257;
            let bound = if i == 255 {
                count << 8
            } else {
                let corrected = u32::from(png_gamma_16bit_correct(out + 128, gamma));
                (corrected * max + 32768) / 65535 + 1
            };
            while last < bound {
                *(*table.add((last & (count - 1)) as usize)).add((last >> bits) as usize) = out as u16;
                last += 1;
            }
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_build_gamma_table(p: *mut Png, bit_depth: c_int) {
    if !get::<*mut c_void, _>(p, 736).is_null() || !get::<*mut c_void, _>(p, 744).is_null() {
        png_warning(p, c"gamma table being rebuilt".as_ptr());
        png_destroy_gamma_table(p);
    }
    let file = get::<i32, _>(p, 720);
    let screen = get::<i32, _>(p, 716);
    let to_linear = png_reciprocal(file);
    let (from_linear, correction) = if screen > 0 {
        (png_reciprocal(screen), png_reciprocal2(screen, file))
    } else {
        (file, 100_000)
    };
    if bit_depth <= 8 {
        build_8bit(p, 736, correction);
        if get::<u32, _>(p, 308) & 0x600080 != 0 {
            build_8bit(p, 760, to_linear);
            build_8bit(p, 752, from_linear);
        }
    } else {
        let sig = if get::<u8, _>(p, 623) & 2 != 0 {
            get::<u8, _>(p, 784).max(get::<u8, _>(p, 785)).max(get::<u8, _>(p, 786))
        } else {
            get::<u8, _>(p, 787)
        };
        let chop = get::<u32, _>(p, 308) & 0x04000400 != 0;
        let mut shift = if sig > 0 && sig < 16 { 16 - u32::from(sig) } else { 0 };
        if chop {
            shift = shift.max(5);
        }
        shift = shift.min(8);
        put(p, 712, shift as i32);
        build_16bit(p, 744, shift, if chop { png_reciprocal(correction) } else { correction }, chop);
        if get::<u32, _>(p, 308) & 0x600080 != 0 {
            build_16bit(p, 776, shift, to_linear, false);
            build_16bit(p, 768, shift, from_linear, false);
        }
    }
}

#[no_mangle]
pub static png_sRGB_table: [u16; 256] = [
    0,20,40,60,80,99,119,139,
    159,179,199,219,241,264,288,313,
    340,367,396,427,458,491,526,562,
    599,637,677,718,761,805,851,898,
    947,997,1048,1101,1156,1212,1270,1330,
    1391,1453,1517,1583,1651,1720,1790,1863,
    1937,2013,2090,2170,2250,2333,2418,2504,
    2592,2681,2773,2866,2961,3058,3157,3258,
    3360,3464,3570,3678,3788,3900,4014,4129,
    4247,4366,4488,4611,4736,4864,4993,5124,
    5257,5392,5530,5669,5810,5953,6099,6246,
    6395,6547,6700,6856,7014,7174,7335,7500,
    7666,7834,8004,8177,8352,8528,8708,8889,
    9072,9258,9445,9635,9828,10022,10219,10417,
    10619,10822,11028,11235,11446,11658,11873,12090,
    12309,12530,12754,12980,13209,13440,13673,13909,
    14146,14387,14629,14874,15122,15371,15623,15878,
    16135,16394,16656,16920,17187,17456,17727,18001,
    18277,18556,18837,19121,19407,19696,19987,20281,
    20577,20876,21177,21481,21787,22096,22407,22721,
    23038,23357,23678,24002,24329,24658,24990,25325,
    25662,26001,26344,26688,27036,27386,27739,28094,
    28452,28813,29176,29542,29911,30282,30656,31033,
    31412,31794,32179,32567,32957,33350,33745,34143,
    34544,34948,35355,35764,36176,36591,37008,37429,
    37852,38278,38706,39138,39572,40009,40449,40891,
    41337,41785,42236,42690,43147,43606,44069,44534,
    45002,45473,45947,46423,46903,47385,47871,48359,
    48850,49344,49841,50341,50844,51349,51858,52369,
    52884,53401,53921,54445,54971,55500,56032,56567,
    57105,57646,58190,58737,59287,59840,60396,60955,
    61517,62082,62650,63221,63795,64372,64952,65535,
];

#[no_mangle]
pub static png_sRGB_base: [u16; 512] = [
    128,1782,3383,4644,5675,6564,7357,8074,
    8732,9346,9921,10463,10977,11466,11935,12384,
    12816,13233,13634,14024,14402,14769,15125,15473,
    15812,16142,16466,16781,17090,17393,17690,17981,
    18266,18546,18822,19093,19359,19621,19879,20133,
    20383,20630,20873,21113,21349,21583,21813,22041,
    22265,22487,22707,22923,23138,23350,23559,23767,
    23972,24175,24376,24575,24772,24967,25160,25352,
    25542,25730,25916,26101,26284,26465,26645,26823,
    27000,27176,27350,27523,27695,27865,28034,28201,
    28368,28533,28697,28860,29021,29182,29341,29500,
    29657,29813,29969,30123,30276,30429,30580,30730,
    30880,31028,31176,31323,31469,31614,31758,31902,
    32045,32186,32327,32468,32607,32746,32884,33021,
    33158,33294,33429,33564,33697,33831,33963,34095,
    34226,34357,34486,34616,34744,34873,35000,35127,
    35253,35379,35504,35629,35753,35876,35999,36122,
    36244,36365,36486,36606,36726,36845,36964,37083,
    37201,37318,37435,37551,37668,37783,37898,38013,
    38127,38241,38354,38467,38580,38692,38803,38915,
    39026,39136,39246,39356,39465,39574,39682,39790,
    39898,40005,40112,40219,40325,40431,40537,40642,
    40747,40851,40955,41059,41163,41266,41369,41471,
    41573,41675,41777,41878,41979,42079,42179,42279,
    42379,42478,42577,42676,42775,42873,42971,43068,
    43165,43262,43359,43456,43552,43648,43743,43839,
    43934,44028,44123,44217,44311,44405,44499,44592,
    44685,44778,44870,44962,45054,45146,45238,45329,
    45420,45511,45601,45692,45782,45872,45961,46051,
    46140,46229,46318,46406,46494,46583,46670,46758,
    46846,46933,47020,47107,47193,47280,47366,47452,
    47538,47623,47709,47794,47879,47964,48048,48133,
    48217,48301,48385,48468,48552,48635,48718,48801,
    48884,48966,49048,49131,49213,49294,49376,49458,
    49539,49620,49701,49782,49862,49943,50023,50103,
    50183,50263,50342,50422,50501,50580,50659,50738,
    50816,50895,50973,51051,51129,51207,51285,51362,
    51439,51517,51594,51671,51747,51824,51900,51977,
    52053,52129,52205,52280,52356,52432,52507,52582,
    52657,52732,52807,52881,52956,53030,53104,53178,
    53252,53326,53400,53473,53546,53620,53693,53766,
    53839,53911,53984,54056,54129,54201,54273,54345,
    54417,54489,54560,54632,54703,54774,54845,54916,
    54987,55058,55129,55199,55269,55340,55410,55480,
    55550,55620,55689,55759,55828,55898,55967,56036,
    56105,56174,56243,56311,56380,56448,56517,56585,
    56653,56721,56789,56857,56924,56992,57059,57127,
    57194,57261,57328,57395,57462,57529,57595,57662,
    57728,57795,57861,57927,57993,58059,58125,58191,
    58256,58322,58387,58453,58518,58583,58648,58713,
    58778,58843,58908,58972,59037,59101,59165,59230,
    59294,59358,59422,59486,59549,59613,59677,59740,
    59804,59867,59930,59993,60056,60119,60182,60245,
    60308,60370,60433,60495,60558,60620,60682,60744,
    60806,60868,60930,60992,61054,61115,61177,61238,
    61300,61361,61422,61483,61544,61605,61666,61727,
    61788,61848,61909,61969,62030,62090,62150,62211,
    62271,62331,62391,62450,62510,62570,62630,62689,
    62749,62808,62867,62927,62986,63045,63104,63163,
    63222,63281,63340,63398,63457,63515,63574,63632,
    63691,63749,63807,63865,63923,63981,64039,64097,
    64155,64212,64270,64328,64385,64443,64500,64557,
    64614,64672,64729,64786,64843,64900,64956,65013,
    65070,65126,65183,65239,65296,65352,65409,65465,
];

#[no_mangle]
pub static png_sRGB_delta: [u8; 512] = [
    207,201,158,129,113,100,90,82,77,72,68,64,61,59,56,54,
    52,50,49,47,46,45,43,42,41,40,39,39,38,37,36,36,
    35,34,34,33,33,32,32,31,31,30,30,30,29,29,28,28,
    28,27,27,27,27,26,26,26,25,25,25,25,24,24,24,24,
    23,23,23,23,23,22,22,22,22,22,22,21,21,21,21,21,
    21,20,20,20,20,20,20,20,20,19,19,19,19,19,19,19,
    19,18,18,18,18,18,18,18,18,18,18,17,17,17,17,17,
    17,17,17,17,17,17,16,16,16,16,16,16,16,16,16,16,
    16,16,16,16,15,15,15,15,15,15,15,15,15,15,15,15,
    15,15,15,15,14,14,14,14,14,14,14,14,14,14,14,14,
    14,14,14,14,14,14,14,13,13,13,13,13,13,13,13,13,
    13,13,13,13,13,13,13,13,13,13,13,13,13,13,12,12,
    12,12,12,12,12,12,12,12,12,12,12,12,12,12,12,12,
    12,12,12,12,12,12,12,12,12,12,12,12,11,11,11,11,
    11,11,11,11,11,11,11,11,11,11,11,11,11,11,11,11,
    11,11,11,11,11,11,11,11,11,11,11,11,11,11,11,11,
    11,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,
    10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,
    10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,10,
    10,9,9,9,9,9,9,9,9,9,9,9,9,9,9,9,
    9,9,9,9,9,9,9,9,9,9,9,9,9,9,9,9,
    9,9,9,9,9,9,9,9,9,9,9,9,9,9,9,9,
    9,9,9,9,9,9,9,9,9,9,9,9,9,9,9,9,
    9,8,8,8,8,8,8,8,8,8,8,8,8,8,8,8,
    8,8,8,8,8,8,8,8,8,8,8,8,8,8,8,8,
    8,8,8,8,8,8,8,8,8,8,8,8,8,8,8,8,
    8,8,8,8,8,8,8,8,8,8,8,8,8,8,8,8,
    8,8,8,8,8,8,8,8,8,8,8,8,8,8,8,8,
    8,8,8,8,8,8,8,8,8,7,7,7,7,7,7,7,
    7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,
    7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,
    7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,
];
