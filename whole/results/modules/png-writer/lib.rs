#![crate_type = "cdylib"]
#![allow(non_camel_case_types)]

use std::ffi::{c_char, c_int, c_long, c_void};
use std::mem::size_of;
use std::ptr::{self, null_mut};

#[repr(C, align(8))]
pub struct png_struct {
    storage: [u8; 1248],
}

#[repr(C, align(8))]
pub struct png_info {
    storage: [u8; 384],
}

#[repr(C)]
pub struct png_time {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

#[repr(C)]
pub struct tm {
    tm_sec: c_int,
    tm_min: c_int,
    tm_hour: c_int,
    tm_mday: c_int,
    tm_mon: c_int,
    tm_year: c_int,
    tm_wday: c_int,
    tm_yday: c_int,
    tm_isdst: c_int,
    tm_gmtoff: c_long,
    tm_zone: *const c_char,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct png_color {
    red: u8,
    green: u8,
    blue: u8,
}

#[repr(C, align(2))]
struct png_color_16 {
    storage: [u8; 10],
}

#[repr(C)]
struct png_color_8 {
    storage: [u8; 5],
}

#[repr(C)]
struct png_xy {
    storage: [i32; 8],
}

#[repr(C, align(8))]
struct png_sPLT {
    storage: [u8; 32],
}

#[repr(C)]
struct png_text {
    compression: c_int,
    key: *const c_char,
    text: *const c_char,
    text_length: usize,
    itxt_length: usize,
    lang: *const c_char,
    lang_key: *const c_char,
}

#[repr(C)]
struct png_unknown_chunk {
    name: [u8; 5],
    data: *const u8,
    size: usize,
    location: u8,
}

#[repr(C)]
pub struct png_row_info {
    pub width: u32,
    pub rowbytes: usize,
    pub color_type: u8,
    pub bit_depth: u8,
    pub channels: u8,
    pub pixel_depth: u8,
}

#[repr(C)]
pub struct png_control {
    png_ptr: P,
    info_ptr: I,
    error_buf: *mut c_void,
    memory: *const u8,
    size: usize,
    flags: u32,
}

#[repr(C)]
pub struct png_image {
    pub opaque: *mut png_control,
    pub version: u32,
    pub width: u32,
    pub height: u32,
    pub format: u32,
    pub flags: u32,
    pub colormap_entries: u32,
    pub warning_or_error: u32,
    pub message: [c_char; 64],
}

pub type P = *mut png_struct;
pub type I = *mut png_info;
pub type ErrorFn = Option<unsafe extern "C" fn(P, *const c_char)>;
pub type MallocFn = Option<unsafe extern "C" fn(P, usize) -> *mut c_void>;
pub type FreeFn = Option<unsafe extern "C" fn(P, *mut c_void)>;
pub type WriteStatusFn = Option<unsafe extern "C" fn(P, u32, c_int)>;
pub type TransformFn = Option<unsafe extern "C" fn(P, *mut png_row_info, *mut u8)>;

type C = *const c_char;
type V = *mut c_void;
type B = *const u8;
type Q = *const png_info;
type WriteFn = Option<unsafe extern "C" fn(P, *mut u8, usize)>;
type FlushFn = Option<unsafe extern "C" fn(P)>;
type ImageFn = unsafe extern "C" fn(V) -> c_int;

const _: () = {
    assert!(size_of::<usize>() == 8);
    assert!(size_of::<c_long>() == 8);
    assert!(size_of::<png_struct>() == 1248);
    assert!(size_of::<png_info>() == 384);
    assert!(size_of::<png_time>() == 8);
    assert!(size_of::<png_row_info>() == 24);
    assert!(size_of::<png_control>() == 48);
    assert!(size_of::<png_text>() == 56);
    assert!(size_of::<png_unknown_chunk>() == 32);
};

extern "C" {
    fn gmtime(time: *const c_long) -> *mut tm;
    fn fopen(filename: C, mode: C) -> V;
    fn fflush(file: V) -> c_int;
    fn ferror(file: V) -> c_int;
    fn fclose(file: V) -> c_int;
    fn remove(filename: C) -> c_int;
    fn __errno_location() -> *mut c_int;
    fn strerror(errno: c_int) -> *mut c_char;

    fn png_create_png_struct(version: C, error_ptr: V, error: ErrorFn, warn: ErrorFn,
        mem_ptr: V, alloc: MallocFn, free: FreeFn) -> P;
    fn png_destroy_png_struct(p: P);
    fn png_create_info_struct(p: *const png_struct) -> I;
    fn png_destroy_info_struct(p: *const png_struct, info: *mut I);
    fn png_set_write_fn(p: P, io: V, write: WriteFn, flush: FlushFn);
    fn png_free_buffer_list(p: P, list: *mut V);
    fn png_malloc(p: *const png_struct, size: usize) -> V;
    fn png_malloc_warn(p: *const png_struct, size: usize) -> V;
    fn png_free(p: *const png_struct, data: V);
    fn png_error(p: *const png_struct, message: C) -> !;
    fn png_warning(p: *const png_struct, message: C);
    fn png_benign_error(p: *const png_struct, message: C);
    fn png_app_error(p: *const png_struct, message: C);
    fn png_app_warning(p: *const png_struct, message: C);

    fn png_handle_as_unknown(p: *const png_struct, name: B) -> c_int;
    fn png_write_chunk(p: P, name: B, data: B, size: usize);
    fn png_write_sig(p: P);
    fn png_write_IHDR(p: P, w: u32, h: u32, depth: c_int, color: c_int,
        compression: c_int, filter: c_int, interlace: c_int);
    fn png_write_acTL(p: P, frames: u32, plays: u32);
    fn png_write_sBIT(p: P, sbit: *const png_color_8, color: c_int);
    fn png_write_cLLI_fixed(p: P, max_cll: u32, max_fall: u32);
    fn png_write_mDCV_fixed(p: P, rx: u16, ry: u16, gx: u16, gy: u16,
        bx: u16, by: u16, wx: u16, wy: u16, max_dl: u32, min_dl: u32);
    fn png_write_cICP(p: P, primaries: u8, transfer: u8, matrix: u8, range: u8);
    fn png_write_iCCP(p: P, name: C, profile: B, len: u32);
    fn png_write_sRGB(p: P, intent: c_int);
    fn png_write_gAMA_fixed(p: P, gamma: i32);
    fn png_write_cHRM_fixed(p: P, xy: *const png_xy);
    fn png_write_PLTE(p: P, palette: *const png_color, entries: u32);
    fn png_write_tRNS(p: P, alpha: B, values: *const png_color_16, n: c_int, color: c_int);
    fn png_write_bKGD(p: P, values: *const png_color_16, color: c_int);
    fn png_write_eXIf(p: P, exif: *mut u8, len: c_int);
    fn png_write_hIST(p: P, hist: *const u16, n: c_int);
    fn png_write_oFFs(p: P, x: i32, y: i32, unit: c_int);
    fn png_write_pCAL(p: P, purpose: *mut c_char, x0: i32, x1: i32, kind: c_int,
        n: c_int, units: C, params: *mut *mut c_char);
    fn png_write_sCAL_s(p: P, unit: c_int, width: C, height: C);
    fn png_write_pHYs(p: P, x: u32, y: u32, unit: c_int);
    fn png_write_tIME(p: P, time: *const png_time);
    fn png_write_sPLT(p: P, palette: *const png_sPLT);
    fn png_write_iTXt(p: P, compression: c_int, key: C, lang: C, lang_key: C, text: C);
    fn png_write_zTXt(p: P, key: C, text: C, compression: c_int);
    fn png_write_tEXt(p: P, key: C, text: C, len: usize);
    fn png_write_IEND(p: P);

    fn png_set_interlace_handling(p: P) -> c_int;
    fn png_write_start_row(p: P);
    fn png_write_finish_row(p: P);
    fn png_do_write_interlace(row: *mut png_row_info, data: *mut u8, pass: c_int);
    fn png_do_write_transformations(p: P, row: *mut png_row_info);
    fn png_do_check_palette_indexes(p: P, row: *mut png_row_info);
    fn png_write_find_filter(p: P, row: *mut png_row_info);
    fn png_compress_IDAT(p: P, data: B, size: usize, flush: c_int);
    fn png_flush(p: P);

    fn png_set_invert_mono(p: P);
    fn png_set_shift(p: P, bits: *const png_color_8);
    fn png_set_packing(p: P);
    fn png_set_swap_alpha(p: P);
    fn png_set_filler(p: P, filler: u32, flags: c_int);
    fn png_set_bgr(p: P);
    fn png_set_swap(p: P);
    fn png_set_packswap(p: P);
    fn png_set_invert_alpha(p: P);

    fn png_write_reset(p: P);
    fn png_write_reinit(p: P, info: I, width: u32, height: u32);
    fn png_write_fcTL(p: P, width: u32, height: u32, x: u32, y: u32,
        delay_num: u16, delay_den: u16, dispose_op: u8, blend_op: u8);

    fn png_safe_error(p: P, message: C);
    fn png_safe_warning(p: P, message: C);
    fn png_safe_execute(image: *mut png_image, callback: ImageFn, arg: V) -> c_int;
    fn png_image_error(image: *mut png_image, message: C) -> c_int;
    fn png_image_free(image: *mut png_image);
    fn png_set_benign_errors(p: P, allowed: c_int);
    fn png_set_IHDR(p: *const png_struct, info: I, w: u32, h: u32, depth: c_int,
        color: c_int, interlace: c_int, compression: c_int, filter: c_int);
    fn png_set_PLTE(p: P, info: I, palette: *const png_color, n: c_int);
    fn png_set_tRNS(p: P, info: I, alpha: B, n: c_int, color: *const png_color_16);
    fn png_set_gAMA_fixed(p: *const png_struct, info: I, gamma: i32);
    fn png_set_cHRM_fixed(p: *const png_struct, info: I, wx: i32, wy: i32, rx: i32,
        ry: i32, gx: i32, gy: i32, bx: i32, by: i32);
    fn png_set_sRGB(p: *const png_struct, info: I, intent: c_int);
    fn png_get_rowbytes(p: *const png_struct, info: Q) -> usize;

    static png_sRGB_base: [u16; 512];
    static png_sRGB_delta: [u8; 512];
}

#[link(name = "z")]
extern "C" {
    fn deflateEnd(stream: V) -> c_int;
}

#[inline]
unsafe fn at<T, U>(base: *const U, offset: usize) -> *const T {
    base.cast::<u8>().add(offset).cast()
}

#[inline]
unsafe fn at_mut<T, U>(base: *mut U, offset: usize) -> *mut T {
    base.cast::<u8>().add(offset).cast()
}

#[inline]
unsafe fn get<T: Copy, U>(base: *const U, offset: usize) -> T {
    at::<T, U>(base, offset).read()
}

#[inline]
unsafe fn set<T, U>(base: *mut U, offset: usize, value: T) {
    at_mut::<T, U>(base, offset).write(value);
}

#[inline]
unsafe fn byte_int<U>(base: *const U, offset: usize) -> c_int {
    get::<u8, _>(base, offset) as c_int
}

#[inline]
unsafe fn short_int<U>(base: *const U, offset: usize) -> c_int {
    get::<u16, _>(base, offset) as c_int
}

#[inline]
unsafe fn mode(p: P) -> u32 {
    get(p, 300)
}

#[inline]
unsafe fn add_mode(p: P, mask: u32) {
    set(p, 300, mode(p) | mask);
}

#[inline]
fn rowbytes(depth: usize, width: u32) -> usize {
    if depth >= 8 {
        width as usize * (depth >> 3)
    } else {
        (width as usize * depth + 7) >> 3
    }
}

unsafe fn write_unknown_chunks(p: P, info: Q, location: u8) {
    let count: c_int = get(info, 264);
    if count <= 0 {
        return;
    }
    let chunks: *const png_unknown_chunk = get(info, 256);
    for index in 0..count as usize {
        let chunk = chunks.add(index);
        if (*chunk).location & location != 0 {
            let name = ptr::addr_of!((*chunk).name).cast::<u8>();
            let keep = png_handle_as_unknown(p, name);
            if keep != 1 && (*name.add(3) & 0x20 != 0 || keep == 3 ||
                (keep == 0 && get::<c_int, _>(p, 984) == 3))
            {
                let size = (*chunk).size;
                if size == 0 {
                    png_warning(p, c"Writing zero-length unknown chunk".as_ptr());
                }
                png_write_chunk(p, name, (*chunk).data, size);
            }
        }
    }
}

unsafe fn write_text(p: P, info: Q) {
    let mut index = 0;
    while index < get::<c_int, _>(info, 108) {
        let text = get::<*mut png_text, _>(info, 120).add(index as usize);
        let compression = (*text).compression;
        if compression > 0 {
            png_write_iTXt(p, compression, (*text).key, (*text).lang,
                (*text).lang_key, (*text).text);
            (*text).compression = if (*text).compression == -1 { -3 } else { -2 };
        } else if compression == 0 {
            png_write_zTXt(p, (*text).key, (*text).text, compression);
            (*text).compression = -2;
        } else if compression == -1 {
            png_write_tEXt(p, (*text).key, (*text).text, 0);
            (*text).compression = -3;
        }
        index += 1;
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_write_info_before_PLTE(p: P, info: Q) {
    if p.is_null() || info.is_null() || mode(p) & 0x400 != 0 {
        return;
    }
    png_write_sig(p);
    if mode(p) & 0x1000 != 0 && get::<u32, _>(p, 1008) != 0 {
        png_warning(p, c"MNG features are not allowed in a PNG datastream".as_ptr());
        set(p, 1008, 0u32);
    }
    png_write_IHDR(p, get(info, 0), get(info, 4), byte_int(info, 36), byte_int(info, 37),
        byte_int(info, 38), byte_int(info, 39), byte_int(info, 40));
    if valid(info, 0x100000) {
        png_write_acTL(p, get(info, 352), get(info, 356));
    }
    write_unknown_chunks(p, info, 0x01);
    if valid(info, 0x0002) {
        png_write_sBIT(p, at(info, 136), byte_int(info, 37));
    }
    if valid(info, 0x40000) {
        png_write_cLLI_fixed(p, get(info, 76), get(info, 80));
    }
    if valid(info, 0x80000) {
        png_write_mDCV_fixed(p, get(info, 84), get(info, 86), get(info, 88), get(info, 90),
            get(info, 92), get(info, 94), get(info, 96), get(info, 98),
            get(info, 100), get(info, 104));
    }
    if valid(info, 0x20000) {
        png_write_cICP(p, get(info, 52), get(info, 53), get(info, 54), get(info, 55));
    }
    if valid(info, 0x1000) {
        png_write_iCCP(p, get(info, 56), get(info, 64), get(info, 72));
    }
    if valid(info, 0x0800) {
        png_write_sRGB(p, get(info, 348));
    }
    if valid(info, 0x0001) {
        png_write_gAMA_fixed(p, get(info, 344));
    }
    if valid(info, 0x0004) {
        png_write_cHRM_fixed(p, at(info, 312));
    }
    add_mode(p, 0x400);
}

#[inline]
unsafe fn valid(info: Q, mask: u32) -> bool {
    get::<u32, _>(info, 8) & mask != 0
}

#[no_mangle]
pub unsafe extern "C" fn png_write_info(p: P, info: Q) {
    if p.is_null() || info.is_null() {
        return;
    }
    png_write_info_before_PLTE(p, info);
    if valid(info, 0x0008) {
        png_write_PLTE(p, get(info, 24), get::<u16, _>(info, 32) as u32);
    } else if byte_int(info, 37) == 3 {
        png_error(p, c"Valid palette required for paletted images".as_ptr());
    }
    if valid(info, 0x0010) {
        if get::<u32, _>(p, 308) & 0x80000 != 0 && byte_int(info, 37) == 3 {
            let n = get::<u16, _>(info, 34).min(256) as usize;
            for j in 0..n {
                let alpha = get::<*mut u8, _>(info, 144).add(j);
                *alpha = 255 - *alpha;
            }
        }
        png_write_tRNS(p, get(info, 144), at(info, 152), short_int(info, 34), byte_int(info, 37));
    }
    if valid(info, 0x0020) {
        png_write_bKGD(p, at(info, 162), byte_int(info, 37));
    }
    if valid(info, 0x10000) {
        png_write_eXIf(p, get(info, 200), get::<u32, _>(info, 196) as c_int);
        add_mode(p, 0x4000);
    }
    if valid(info, 0x0040) {
        png_write_hIST(p, get(info, 208), short_int(info, 32));
    }
    if valid(info, 0x0100) {
        png_write_oFFs(p, get(info, 172), get(info, 176), byte_int(info, 180));
    }
    if valid(info, 0x0400) {
        png_write_pCAL(p, get(info, 216), get(info, 224), get(info, 228),
            byte_int(info, 248), byte_int(info, 249), get(info, 232), get(info, 240));
    }
    if valid(info, 0x4000) {
        png_write_sCAL_s(p, byte_int(info, 284), get(info, 288), get(info, 296));
    }
    if valid(info, 0x0080) {
        png_write_pHYs(p, get(info, 184), get(info, 188), byte_int(info, 192));
    }
    if valid(info, 0x0200) {
        png_write_tIME(p, at(info, 128));
        add_mode(p, 0x200);
    }
    if valid(info, 0x2000) {
        let mut index = 0;
        while index < get::<c_int, _>(info, 280) {
            png_write_sPLT(p, get::<*const png_sPLT, _>(info, 272).add(index as usize));
            index += 1;
        }
    }
    write_text(p, info);
    write_unknown_chunks(p, info, 0x02);
}

#[no_mangle]
pub unsafe extern "C" fn png_write_end(p: P, info: I) {
    if p.is_null() {
        return;
    }
    if mode(p) & 0x04 == 0 {
        png_error(p, c"No IDATs written into file".as_ptr());
    }
    if byte_int(p, 623) == 3 && get::<c_int, _>(p, 612) >= short_int(p, 608) {
        png_benign_error(p, c"Wrote palette index exceeding num_palette".as_ptr());
    }
    if get::<u32, _>(p, 1060) != get::<u32, _>(p, 1056) {
        png_error(p, c"Not enough frames written".as_ptr());
    }
    if !info.is_null() {
        if valid(info, 0x0200) && mode(p) & 0x200 == 0 {
            png_write_tIME(p, at(info, 128));
        }
        write_text(p, info);
        if valid(info, 0x10000) && mode(p) & 0x4000 == 0 {
            png_write_eXIf(p, get(info, 200), get::<u32, _>(info, 196) as c_int);
        }
        write_unknown_chunks(p, info, 0x08);
    }
    add_mode(p, 0x08);
    png_write_IEND(p);
}

#[no_mangle]
pub unsafe extern "C" fn png_convert_from_struct_tm(ptime: *mut png_time, t: *const tm) {
    (*ptime).year = (*t).tm_year.wrapping_add(1900) as u16;
    (*ptime).month = (*t).tm_mon.wrapping_add(1) as u8;
    (*ptime).day = (*t).tm_mday as u8;
    (*ptime).hour = (*t).tm_hour as u8;
    (*ptime).minute = (*t).tm_min as u8;
    (*ptime).second = (*t).tm_sec as u8;
}

#[no_mangle]
pub unsafe extern "C" fn png_convert_from_time_t(ptime: *mut png_time, time: c_long) {
    let broken_down = gmtime(&time);
    if broken_down.is_null() {
        ptr::write_bytes(ptime.cast::<u8>(), 0, size_of::<png_time>());
    } else {
        png_convert_from_struct_tm(ptime, broken_down);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_create_write_struct(version: C, error_ptr: V, error: ErrorFn,
    warn: ErrorFn) -> P
{
    png_create_write_struct_2(version, error_ptr, error, warn, null_mut(), None, None)
}

#[no_mangle]
pub unsafe extern "C" fn png_create_write_struct_2(version: C, error_ptr: V, error: ErrorFn,
    warn: ErrorFn, mem_ptr: V, alloc: MallocFn, free: FreeFn) -> P
{
    let p = png_create_png_struct(version, error_ptr, error, warn, mem_ptr, alloc, free);
    if !p.is_null() {
        set(p, 440, 8192u32);
        set(p, 460, 1i32);
        set(p, 444, -1i32);
        set(p, 456, 8i32);
        set(p, 452, 15i32);
        set(p, 448, 8i32);
        set(p, 480, 0i32);
        set(p, 464, -1i32);
        set(p, 476, 8i32);
        set(p, 472, 15i32);
        set(p, 468, 8i32);
        png_set_write_fn(p, null_mut(), None, None);
    }
    p
}

#[no_mangle]
pub unsafe extern "C" fn png_destroy_write_struct(pp: *mut P, info: *mut I) {
    if pp.is_null() {
        return;
    }
    let p = *pp;
    if p.is_null() {
        return;
    }
    png_destroy_info_struct(p, info);
    *pp = null_mut();

    if get::<u32, _>(p, 304) & 0x0002 != 0 {
        deflateEnd(at_mut(p, 320));
    }
    png_free_buffer_list(p, at_mut(p, 432));
    png_free(p, get(p, 560));
    set(p, 560, null_mut::<u8>());
    for offset in [552, 568, 576] {
        png_free(p, get(p, offset));
    }
    for offset in [552, 568, 576] {
        set(p, offset, null_mut::<u8>());
    }
    for offset in [992, 800, 600] {
        png_free(p, get(p, offset));
        set(p, offset, null_mut::<u8>());
    }
    png_destroy_png_struct(p);
}

#[no_mangle]
pub unsafe extern "C" fn png_write_rows(p: P, rows: *mut *mut u8, n: u32) {
    if !p.is_null() {
        for i in 0..n as usize {
            png_write_row(p, *rows.add(i));
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_write_image(p: P, rows: *mut *mut u8) {
    if p.is_null() {
        return;
    }
    let passes = png_set_interlace_handling(p);
    for _ in 0..passes {
        let mut i = 0u32;
        while i < get::<u32, _>(p, 512) {
            png_write_row(p, *rows.add(i as usize));
            i += 1;
        }
    }
}

unsafe fn write_intrapixel(row: &png_row_info, bytes: *mut u8) {
    let channels = match row.color_type {
        2 => 3usize,
        6 => 4usize,
        _ => return,
    };
    match row.bit_depth {
        8 => {
            for i in 0..row.width as usize {
                let pixel = bytes.add(i * channels);
                let green = *pixel.add(1);
                *pixel = (*pixel).wrapping_sub(green);
                *pixel.add(2) = (*pixel.add(2)).wrapping_sub(green);
            }
        }
        16 => {
            for i in 0..row.width as usize {
                let pixel = bytes.add(i * channels * 2);
                let green = u16::from_be_bytes([*pixel.add(2), *pixel.add(3)]);
                for offset in [0usize, 4] {
                    let s = pixel.add(offset);
                    let value = u16::from_be_bytes([*s, *s.add(1)]).wrapping_sub(green);
                    let [hi, lo] = value.to_be_bytes();
                    *s = hi;
                    *s.add(1) = lo;
                }
            }
        }
        _ => {}
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_write_row(p: P, row: B) {
    if p.is_null() {
        return;
    }
    if get::<u32, _>(p, 540) == 0 && byte_int(p, 621) == 0 {
        if mode(p) & 0x400 == 0 {
            png_error(p, c"png_write_info was never called before png_write_row".as_ptr());
        }
        png_write_start_row(p);
    }
    if byte_int(p, 620) != 0 && get::<u32, _>(p, 308) & 0x0002 != 0 {
        let n: u32 = get(p, 540);
        let w: u32 = get(p, 508);
        let skip = match byte_int(p, 621) {
            0 => n & 7 != 0,
            1 => n & 7 != 0 || w < 5,
            2 => n & 7 != 4,
            3 => n & 3 != 0 || w < 3,
            4 => n & 3 != 2,
            5 => n & 1 != 0 || w < 2,
            6 => n & 1 == 0,
            _ => false,
        };
        if skip {
            png_write_finish_row(p);
            return;
        }
    }

    let width: u32 = get(p, 520);
    let channels: u8 = get(p, 628);
    let depth: u8 = get(p, 625);
    let pixel_depth = depth.wrapping_mul(channels);
    let mut info = png_row_info {
        width,
        rowbytes: rowbytes(pixel_depth as usize, width),
        color_type: get(p, 623),
        bit_depth: depth,
        channels,
        pixel_depth,
    };
    let data = get::<*mut u8, _>(p, 560).add(1);
    ptr::copy_nonoverlapping(row, data, info.rowbytes);

    if byte_int(p, 620) != 0 && byte_int(p, 621) < 6 && get::<u32, _>(p, 308) & 0x0002 != 0 {
        png_do_write_interlace(&mut info, data, byte_int(p, 621));
        if info.width == 0 {
            png_write_finish_row(p);
            return;
        }
    }
    if get::<u32, _>(p, 308) != 0 {
        png_do_write_transformations(p, &mut info);
    }
    if info.pixel_depth != get::<u8, _>(p, 626) || info.pixel_depth != get::<u8, _>(p, 631) {
        png_error(p, c"internal write transform logic error".as_ptr());
    }
    if get::<u32, _>(p, 1008) & 0x04 != 0 && byte_int(p, 1012) == 64 {
        write_intrapixel(&info, get::<*mut u8, _>(p, 560).add(1));
    }
    if info.color_type == 3 && get::<c_int, _>(p, 612) >= 0 {
        png_do_check_palette_indexes(p, &mut info);
    }
    png_write_find_filter(p, &mut info);
    if let Some(status) = get::<WriteStatusFn, _>(p, 832) {
        status(p, get(p, 540), byte_int(p, 621));
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_flush(p: P, nrows: c_int) {
    if !p.is_null() {
        set(p, 672, nrows.max(0) as u32);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_write_flush(p: P) {
    if p.is_null() || get::<u32, _>(p, 540) >= get::<u32, _>(p, 516) {
        return;
    }
    png_compress_IDAT(p, ptr::null(), 0, 2);
    set(p, 676, 0u32);
    png_flush(p);
}

#[no_mangle]
pub unsafe extern "C" fn png_set_filter(p: P, mut method: c_int, mut filters: c_int) {
    if p.is_null() {
        return;
    }
    if method == 64 && get::<u32, _>(p, 1008) & 0x04 != 0 {
        method = 0;
    }
    if method != 0 {
        png_error(p, c"Unknown custom filter method".as_ptr());
    }

    let initial = match filters & 0xff {
        0 => 0x08,
        1 => 0x10,
        2 => 0x20,
        3 => 0x40,
        4 => 0x80,
        5..=7 => {
            png_app_error(p, c"Unknown row filter for method 0".as_ptr());
            0x08
        }
        _ => filters as u8,
    };
    set(p, 622, initial);

    if !get::<*mut u8, _>(p, 560).is_null() {
        if get::<u32, _>(p, 512) == 1 {
            filters &= !(0x20 | 0x40 | 0x80);
        }
        if get::<u32, _>(p, 508) == 1 {
            filters &= !(0x10 | 0x40 | 0x80);
        }
        if filters & (0x20 | 0x40 | 0x80) != 0 && get::<*mut u8, _>(p, 552).is_null() {
            png_app_warning(p, c"png_set_filter: UP/AVG/PAETH cannot be added after start".as_ptr());
            filters &= !(0x20 | 0x40 | 0x80);
        }
        let count = (filters & (0x10 | 0x20 | 0x40 | 0x80)).count_ones();
        let depth = (byte_int(p, 628) * byte_int(p, 625)) as usize;
        let size = rowbytes(depth, get(p, 508)) + 1;
        if get::<*mut u8, _>(p, 568).is_null() {
            set(p, 568, png_malloc(p, size));
        }
        if count > 1 && get::<*mut u8, _>(p, 576).is_null() {
            set(p, 576, png_malloc(p, size));
        }
    }

    set(p, 622, filters as u8);
}

macro_rules! compression_setter {
    ($name:ident, $offset:expr) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(p: P, value: c_int) {
            if !p.is_null() {
                set(p, $offset, value);
            }
        }
    };
}

compression_setter!(png_set_compression_level, 444);
compression_setter!(png_set_compression_mem_level, 456);
compression_setter!(png_set_text_compression_level, 464);
compression_setter!(png_set_text_compression_mem_level, 476);
compression_setter!(png_set_text_compression_strategy, 480);

#[no_mangle]
pub unsafe extern "C" fn png_set_compression_strategy(p: P, strategy: c_int) {
    if !p.is_null() {
        set(p, 304, get::<u32, _>(p, 304) | 0x0001);
        set(p, 460, strategy);
    }
}

unsafe fn set_window_bits(p: P, bits: c_int, offset: usize) {
    if p.is_null() {
        return;
    }
    let bits = if bits > 15 {
        png_warning(p, c"Only compression windows <= 32k supported by PNG".as_ptr());
        15
    } else if bits < 8 {
        png_warning(p, c"Only compression windows >= 256 supported by PNG".as_ptr());
        8
    } else {
        bits
    };
    set(p, offset, bits);
}

#[no_mangle]
pub unsafe extern "C" fn png_set_compression_window_bits(p: P, bits: c_int) {
    set_window_bits(p, bits, 452);
}

#[no_mangle]
pub unsafe extern "C" fn png_set_text_compression_window_bits(p: P, bits: c_int) {
    set_window_bits(p, bits, 472);
}

unsafe fn set_method(p: P, method: c_int, offset: usize) {
    if !p.is_null() {
        if method != 8 {
            png_warning(p, c"Only compression method 8 is supported by PNG".as_ptr());
        }
        set(p, offset, method);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_compression_method(p: P, method: c_int) {
    set_method(p, method, 448);
}

#[no_mangle]
pub unsafe extern "C" fn png_set_text_compression_method(p: P, method: c_int) {
    set_method(p, method, 468);
}

#[no_mangle]
pub unsafe extern "C" fn png_set_write_status_fn(p: P, callback: WriteStatusFn) {
    if !p.is_null() {
        set(p, 832, callback);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_write_user_transform_fn(p: P, callback: TransformFn) {
    if !p.is_null() {
        set(p, 308, get::<u32, _>(p, 308) | 0x100000);
        set(p, 280, callback);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_write_png(p: P, info: I, transforms: c_int, _params: V) {
    if p.is_null() || info.is_null() {
        return;
    }
    if !valid(info, 0x8000) {
        png_app_error(p, c"no rows for png_write_image to write".as_ptr());
        return;
    }
    png_write_info(p, info);
    if transforms & 0x0020 != 0 {
        png_set_invert_mono(p);
    }
    if transforms & 0x0040 != 0 && valid(info, 0x0002) {
        png_set_shift(p, at(info, 136));
    }
    if transforms & 0x0004 != 0 {
        png_set_packing(p);
    }
    if transforms & 0x0100 != 0 {
        png_set_swap_alpha(p);
    }
    if transforms & 0x1000 != 0 {
        if transforms & 0x0800 != 0 {
            png_app_error(p, c"PNG_TRANSFORM_STRIP_FILLER: BEFORE+AFTER not supported".as_ptr());
        }
        png_set_filler(p, 0, 1);
    } else if transforms & 0x0800 != 0 {
        png_set_filler(p, 0, 0);
    }
    if transforms & 0x0080 != 0 {
        png_set_bgr(p);
    }
    if transforms & 0x0200 != 0 {
        png_set_swap(p);
    }
    if transforms & 0x0008 != 0 {
        png_set_packswap(p);
    }
    if transforms & 0x0400 != 0 {
        png_set_invert_alpha(p);
    }
    png_write_image(p, get(info, 304));
    png_write_end(p, info);
}

#[no_mangle]
pub unsafe extern "C" fn png_write_frame_head(p: P, info: I, _rows: *mut *mut u8,
    width: u32, height: u32, x: u32, y: u32, delay_num: u16, delay_den: u16,
    dispose_op: u8, blend_op: u8)
{
    if !valid(info, 0x100000) {
        png_error(p, c"Cannot write APNG frame: missing acTL".as_ptr());
    }
    png_write_reset(p);
    png_write_reinit(p, info, width, height);
    if get::<u32, _>(p, 1060) != 0 || get::<u32, _>(p, 1016) & 0x0001 == 0 {
        png_write_fcTL(p, width, height, x, y, delay_num, delay_den, dispose_op, blend_op);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_write_frame_tail(p: P, _info: I) {
    set(p, 1060, get::<u32, _>(p, 1060).wrapping_add(1));
}

#[repr(C)]
struct ImageWrite {
    image: *mut png_image,
    buffer: *const c_void,
    row_stride: i32,
    colormap: *const c_void,
    convert_to_8bit: c_int,
    first_row: B,
    local_row: *mut u8,
    row_step: isize,
    memory: *mut u8,
    memory_bytes: usize,
    output_bytes: usize,
}

impl ImageWrite {
    fn new(image: *mut png_image, convert: c_int, buffer: *const c_void, stride: i32,
        colormap: *const c_void) -> Self
    {
        Self {
            image,
            buffer,
            row_stride: stride,
            colormap,
            convert_to_8bit: convert,
            first_row: ptr::null(),
            local_row: null_mut(),
            row_step: 0,
            memory: null_mut(),
            memory_bytes: 0,
            output_bytes: 0,
        }
    }
}

unsafe fn image_write_init(image: *mut png_image) -> c_int {
    let mut p = png_create_write_struct(c"1.8.0.git".as_ptr(), image.cast(),
        Some(png_safe_error), Some(png_safe_warning));
    if !p.is_null() {
        let mut info = png_create_info_struct(p);
        if !info.is_null() {
            let control = png_malloc_warn(p, size_of::<png_control>()).cast::<png_control>();
            if !control.is_null() {
                ptr::write_bytes(control.cast::<u8>(), 0, size_of::<png_control>());
                (*control).png_ptr = p;
                (*control).info_ptr = info;
                (*control).flags = 1;
                (*image).opaque = control;
                return 1;
            }
            png_destroy_info_struct(p, &mut info);
        }
        png_destroy_write_struct(&mut p, null_mut());
    }
    png_image_error(image, c"png_image_write_: out of memory".as_ptr())
}

#[inline]
fn alpha_byte(alpha: u32) -> u8 {
    ((alpha * 255 + 32895) >> 16) as u8
}

#[inline]
fn reciprocal_8(alpha: u32, byte: u8) -> u32 {
    if byte > 0 && byte < 255 {
        (((65535 * 255) << 7) + (alpha >> 1)) / alpha
    } else {
        0
    }
}

#[inline]
unsafe fn srgb(component: u32) -> u8 {
    let index = (component >> 15) as usize;
    let base = ptr::addr_of!(png_sRGB_base).cast::<u16>().add(index).read() as u32;
    let delta = ptr::addr_of!(png_sRGB_delta).cast::<u8>().add(index).read() as u32;
    ((base + (((component & 0x7fff) * delta) >> 12)) >> 8) as u8
}

#[inline]
unsafe fn unpremultiply_8(mut component: u32, alpha: u32, reciprocal: u32) -> u8 {
    if component >= alpha || alpha < 128 {
        255
    } else if component == 0 {
        0
    } else {
        if alpha < 65407 {
            component = (component * reciprocal + 64) >> 7;
        } else {
            component *= 255;
        }
        srgb(component)
    }
}

unsafe extern "C" fn write_image_16bit(argument: V) -> c_int {
    let display = argument.cast::<ImageWrite>();
    let image = (*display).image;
    let p = (*(*image).opaque).png_ptr;
    let format = (*image).format;
    let channels = if format & 0x02 != 0 { 3usize } else { 1usize };
    if format & 0x01 == 0 {
        png_error(p, c"png_write_image: internal call error".as_ptr());
    }
    let first = usize::from(format & 0x20 != 0);
    let alpha_index = if first != 0 { 0 } else { channels };
    let mut input = (*display).first_row.cast::<u16>();
    let output = (*display).local_row.cast::<u16>();
    let row_end = ((*image).width as usize) * (channels + 1);
    let step = (*display).row_step / 2;
    let height = (*image).height;
    for _ in 0..height {
        for j in (0..row_end).step_by(channels + 1) {
            let alpha = input.add(j + alpha_index).read_unaligned() as u32;
            output.add(j + alpha_index).write(alpha as u16);
            let reciprocal = if alpha > 0 && alpha < 65535 {
                ((65535 << 15) + (alpha >> 1)) / alpha
            } else {
                0
            };
            for c in 0..channels {
                let index = j + first + c;
                let component = input.add(index).read_unaligned() as u32;
                let value = if component >= alpha {
                    65535
                } else if component > 0 && alpha < 65535 {
                    (component * reciprocal + 16384) >> 15
                } else {
                    component
                };
                output.add(index).write(value as u16);
            }
        }
        png_write_row(p, (*display).local_row);
        input = input.wrapping_offset(step);
    }
    1
}

unsafe extern "C" fn write_image_8bit(argument: V) -> c_int {
    let display = argument.cast::<ImageWrite>();
    let image = (*display).image;
    let p = (*(*image).opaque).png_ptr;
    let format = (*image).format;
    let channels = if format & 0x02 != 0 { 3usize } else { 1usize };
    let output = (*display).local_row;
    let mut input = (*display).first_row.cast::<u16>();
    let step = (*display).row_step / 2;
    let width = (*image).width as usize;
    let height = (*image).height;
    if format & 0x01 != 0 {
        let first = usize::from(format & 0x20 != 0);
        let alpha_index = if first != 0 { 0 } else { channels };
        for _ in 0..height {
            for j in (0..width * (channels + 1)).step_by(channels + 1) {
                let alpha = input.add(j + alpha_index).read_unaligned() as u32;
                let byte = alpha_byte(alpha);
                output.add(j + alpha_index).write(byte);
                let reciprocal = reciprocal_8(alpha, byte);
                for c in 0..channels {
                    let index = j + first + c;
                    let component = input.add(index).read_unaligned() as u32;
                    output.add(index).write(unpremultiply_8(component, alpha, reciprocal));
                }
            }
            png_write_row(p, (*display).local_row);
            input = input.wrapping_offset(step);
        }
    } else {
        for _ in 0..height {
            for j in 0..width * channels {
                let component = input.add(j).read_unaligned() as u32;
                output.add(j).write(srgb(component * 255));
            }
            png_write_row(p, output);
            input = input.wrapping_offset(step);
        }
    }
    1
}

unsafe fn image_set_palette(display: *mut ImageWrite) {
    let image = (*display).image;
    let map = (*display).colormap;
    let entries = (*image).colormap_entries.min(256) as usize;
    let format = (*image).format;
    let channels = ((format & 0x03) + 1) as usize;
    let alpha = format & 0x01 != 0;
    let first = usize::from(alpha && format & 0x20 != 0);
    let alpha_index = if first != 0 { 0 } else { channels - 1 };
    let bgr = if format & 0x10 != 0 { 2 } else { 0 };
    let mut palette = [png_color { red: 0, green: 0, blue: 0 }; 256];
    let mut trans = [255u8; 256];
    let mut ntrans = 0;
    for i in 0..entries {
        let mut convert = |k: usize| -> u8 {
            if format & 0x04 != 0 {
                let entry = map.cast::<u16>().add(i * channels);
                let component = entry.add(k).read_unaligned() as u32;
                if alpha {
                    let a = entry.add(alpha_index).read_unaligned() as u32;
                    let byte = alpha_byte(a);
                    trans[i] = byte;
                    unpremultiply_8(component, a, reciprocal_8(a, byte))
                } else {
                    srgb(component * 255)
                }
            } else {
                let entry = map.cast::<u8>().add(i * channels);
                if alpha {
                    trans[i] = *entry.add(alpha_index);
                }
                *entry.add(k)
            }
        };
        palette[i] = if channels >= 3 {
            let blue = convert(first + (2 ^ bgr));
            let green = convert(first + 1);
            let red = convert(first + bgr);
            png_color { red, green, blue }
        } else {
            let gray = convert(first);
            png_color { red: gray, green: gray, blue: gray }
        };
        if trans[i] < 255 {
            ntrans = i as c_int + 1;
        }
    }

    let control = (*image).opaque;
    png_set_PLTE((*control).png_ptr, (*control).info_ptr, palette.as_ptr(), entries as c_int);
    if ntrans > 0 {
        let control = (*image).opaque;
        png_set_tRNS((*control).png_ptr, (*control).info_ptr, trans.as_ptr(), ntrans, ptr::null());
    }
    (*image).colormap_entries = entries as u32;
}

unsafe extern "C" fn image_write_main(argument: V) -> c_int {
    let display = argument.cast::<ImageWrite>();
    let image = (*display).image;
    let p = (*(*image).opaque).png_ptr;
    let info = (*(*image).opaque).info_ptr;
    let mut format = (*image).format;
    let colormap = format & 0x08 != 0;
    let linear = !colormap && format & 0x04 != 0;
    let alpha = !colormap && format & 0x01 != 0;
    let write_16bit = linear && (*display).convert_to_8bit == 0;

    png_set_benign_errors(p, 0);
    let current_format = (*image).format;
    let channels = if current_format & 0x08 != 0 { 1 } else { (current_format & 0x03) + 1 };
    if (*image).width > 0x7fff_ffffu32 / channels {
        png_error((*(*image).opaque).png_ptr, c"image row stride too large".as_ptr());
    }
    let min_stride = (*image).width * channels;
    if (*display).row_stride == 0 {
        (*display).row_stride = min_stride as i32;
    }
    let stride = (*display).row_stride.unsigned_abs();
    if stride < min_stride {
        png_error((*(*image).opaque).png_ptr, c"supplied row stride too small".as_ptr());
    }
    let sample_bytes = if current_format & 0x08 != 0 { 1 } else { ((current_format & 4) >> 2) + 1 };
    if stride != 0 && (*image).height > u32::MAX / sample_bytes / stride {
        png_error((*(*image).opaque).png_ptr, c"memory image too large".as_ptr());
    }

    if colormap {
        let entries = (*image).colormap_entries;
        if (*display).colormap.is_null() || entries == 0 {
            png_error((*(*image).opaque).png_ptr, c"no color-map for color-mapped image".as_ptr());
        }
        let depth = if entries > 16 { 8 } else if entries > 4 { 4 }
            else if entries > 2 { 2 } else { 1 };
        png_set_IHDR(p, info, (*image).width, (*image).height, depth, 3, 0, 0, 0);
        image_set_palette(display);
    } else {
        let color = (format & 0x02) as c_int + (((format & 0x01) << 2) as c_int);
        png_set_IHDR(p, info, (*image).width, (*image).height,
            if write_16bit { 16 } else { 8 }, color, 0, 0, 0);
    }

    if write_16bit {
        png_set_gAMA_fixed(p, info, 100000);
        if (*image).flags & 0x01 == 0 {
            png_set_cHRM_fixed(p, info, 31270, 32900, 64000, 33000, 30000, 60000, 15000, 6000);
        }
    } else if (*image).flags & 0x01 == 0 {
        png_set_sRGB(p, info, 0);
    } else {
        png_set_gAMA_fixed(p, info, 45455);
    }
    png_write_info(p, info);

    if write_16bit && cfg!(target_endian = "little") {
        png_set_swap(p);
    }
    if format & 0x10 != 0 {
        if !colormap && format & 0x02 != 0 {
            png_set_bgr(p);
        }
        format &= !0x10;
    }
    if format & 0x20 != 0 {
        if !colormap && format & 0x01 != 0 {
            png_set_swap_alpha(p);
        }
        format &= !0x20;
    }
    if colormap && (*image).colormap_entries <= 16 {
        png_set_packing(p);
    }
    if format & !0x0f != 0 {
        png_error(p, c"png_write_image: unsupported transformation".as_ptr());
    }

    let mut row = (*display).buffer.cast::<u8>();
    let mut row_step = (*display).row_stride as isize;
    if linear {
        row_step *= 2;
    }
    if row_step < 0 {
        row = row.wrapping_add(((*image).height - 1) as usize * (-row_step) as usize);
    }
    (*display).first_row = row;
    (*display).row_step = row_step;

    if (*image).flags & 0x02 != 0 {
        png_set_filter(p, 0, 0);
        png_set_compression_level(p, 3);
    }
    if linear && (alpha || (*display).convert_to_8bit != 0) {
        let temp = png_malloc(p, png_get_rowbytes(p, info));
        (*display).local_row = temp.cast();
        let result = png_safe_execute(image, if write_16bit { write_image_16bit }
            else { write_image_8bit }, argument);
        (*display).local_row = null_mut();
        png_free(p, temp);
        if result == 0 {
            return 0;
        }
    } else {
        let height = (*image).height;
        for _ in 0..height {
            png_write_row(p, row);
            row = row.wrapping_offset(row_step);
        }
    }
    png_write_end(p, info);
    1
}

unsafe extern "C" fn image_memory_write(p: P, data: *mut u8, size: usize) {
    let display: *mut ImageWrite = get(p, 264);
    let offset = (*display).output_bytes;
    let Some(end) = offset.checked_add(size) else {
        png_error(p, c"png_image_write_to_memory: PNG too big".as_ptr());
    };
    if size != 0 {
        if (*display).memory_bytes >= end {
            ptr::copy_nonoverlapping(data, (*display).memory.add(offset), size);
        }
        (*display).output_bytes = end;
    }
}

unsafe extern "C" fn image_memory_flush(_p: P) {}

unsafe extern "C" fn image_write_memory(argument: V) -> c_int {
    let display = argument.cast::<ImageWrite>();
    let p = (*(*(*display).image).opaque).png_ptr;
    png_set_write_fn(p, argument, Some(image_memory_write), Some(image_memory_flush));
    image_write_main(argument)
}

#[no_mangle]
pub unsafe extern "C" fn png_image_write_to_memory(image: *mut png_image, memory: V,
    memory_bytes: *mut usize, convert_to_8bit: c_int, buffer: *const c_void,
    row_stride: i32, colormap: *const c_void) -> c_int
{
    if image.is_null() {
        return 0;
    }
    if (*image).version != 1 {
        return png_image_error(image,
            c"png_image_write_to_memory: incorrect PNG_IMAGE_VERSION".as_ptr());
    }
    if memory_bytes.is_null() || buffer.is_null() {
        return png_image_error(image, c"png_image_write_to_memory: invalid argument".as_ptr());
    }
    if memory.is_null() {
        *memory_bytes = 0;
    }
    if image_write_init(image) == 0 {
        return 0;
    }

    let mut display = ImageWrite::new(image, convert_to_8bit, buffer, row_stride, colormap);
    display.memory = memory.cast();
    display.memory_bytes = *memory_bytes;
    let mut result = png_safe_execute(image, image_write_memory, ptr::addr_of_mut!(display).cast());
    png_image_free(image);
    if result != 0 {
        if !memory.is_null() && display.output_bytes > *memory_bytes {
            result = 0;
        }
        *memory_bytes = display.output_bytes;
    }
    result
}

#[no_mangle]
pub unsafe extern "C" fn png_image_write_to_stdio(image: *mut png_image, file: V,
    convert_to_8bit: c_int, buffer: *const c_void, row_stride: i32,
    colormap: *const c_void) -> c_int
{
    if image.is_null() {
        return 0;
    }
    if (*image).version != 1 {
        return png_image_error(image,
            c"png_image_write_to_stdio: incorrect PNG_IMAGE_VERSION".as_ptr());
    }
    if file.is_null() || buffer.is_null() {
        return png_image_error(image, c"png_image_write_to_stdio: invalid argument".as_ptr());
    }
    if image_write_init(image) == 0 {
        return 0;
    }

    set((*(*image).opaque).png_ptr, 264, file);
    let mut display = ImageWrite::new(image, convert_to_8bit, buffer, row_stride, colormap);
    let result = png_safe_execute(image, image_write_main, ptr::addr_of_mut!(display).cast());
    png_image_free(image);
    result
}

#[no_mangle]
pub unsafe extern "C" fn png_image_write_to_file(image: *mut png_image, filename: C,
    convert_to_8bit: c_int, buffer: *const c_void, row_stride: i32,
    colormap: *const c_void) -> c_int
{
    if image.is_null() {
        return 0;
    }
    if (*image).version != 1 {
        return png_image_error(image,
            c"png_image_write_to_file: incorrect PNG_IMAGE_VERSION".as_ptr());
    }
    if filename.is_null() || buffer.is_null() {
        return png_image_error(image, c"png_image_write_to_file: invalid argument".as_ptr());
    }

    let file = fopen(filename, c"wb".as_ptr());
    if file.is_null() {
        return png_image_error(image, strerror(*__errno_location()));
    }
    if png_image_write_to_stdio(image, file, convert_to_8bit, buffer, row_stride, colormap) == 0 {
        fclose(file);
        remove(filename);
        return 0;
    }

    let error = if fflush(file) == 0 && ferror(file) == 0 {
        if fclose(file) == 0 {
            return 1;
        }
        *__errno_location()
    } else {
        let error = *__errno_location();
        fclose(file);
        error
    };
    remove(filename);
    png_image_error(image, strerror(error))
}
