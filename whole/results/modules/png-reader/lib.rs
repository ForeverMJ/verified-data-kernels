#![crate_type = "cdylib"]
#![allow(non_camel_case_types, non_snake_case)]

use std::ffi::{c_char, c_int, c_void, CStr};
use std::mem::size_of;
use std::ptr::{copy, copy_nonoverlapping, null_mut, write_bytes};

#[repr(C, align(8))]
pub struct png_struct {
    storage: [u8; 1248],
}

#[repr(C, align(8))]
pub struct png_info {
    storage: [u8; 384],
}

#[repr(C)]
pub struct png_color {
    red: u8,
    green: u8,
    blue: u8,
}

#[repr(C)]
struct Color16 {
    index: u8,
    red: u16,
    green: u16,
    blue: u16,
    gray: u16,
}

impl Color16 {
    fn rgb(red: u32, green: u32, blue: u32) -> Self {
        Self {
            index: 0,
            red: red as u16,
            green: green as u16,
            blue: blue as u16,
            gray: green as u16,
        }
    }

    fn gray(value: u32) -> Self {
        Self::rgb(value, value, value)
    }
}

#[repr(C)]
struct RowInfo {
    width: u32,
    rowbytes: usize,
    color_type: u8,
    bit_depth: u8,
    channels: u8,
    pixel_depth: u8,
}

#[repr(C)]
struct Control {
    png_ptr: P,
    info_ptr: I,
    error_buf: *mut c_void,
    memory: *const u8,
    size: usize,
    flags: u32,
}

#[repr(C)]
pub struct png_image {
    opaque: *mut Control,
    version: u32,
    width: u32,
    height: u32,
    format: u32,
    flags: u32,
    colormap_entries: u32,
    warning_or_error: u32,
    message: [c_char; 64],
}

type P = *mut png_struct;
type I = *mut png_info;
type B = *mut u8;
type V = *mut c_void;
type ErrorFn = Option<unsafe extern "C-unwind" fn(P, *const c_char)>;
type ReadFn = Option<unsafe extern "C-unwind" fn(P, B, usize)>;
type MallocFn = Option<unsafe extern "C-unwind" fn(P, usize) -> V>;
type FreeFn = Option<unsafe extern "C-unwind" fn(P, V)>;
type StatusFn = Option<unsafe extern "C-unwind" fn(P, u32, c_int)>;
type InfoFn = Option<unsafe extern "C-unwind" fn(P, I)>;
type RowFn = Option<unsafe extern "C-unwind" fn(P, B, u32, c_int)>;
type FrameFn = Option<unsafe extern "C-unwind" fn(P, u32)>;
type SafeFn = unsafe extern "C-unwind" fn(V) -> c_int;

const _: () = {
    assert!(size_of::<usize>() == 8);
    assert!(size_of::<png_struct>() == 1248);
    assert!(size_of::<png_info>() == 384);
    assert!(size_of::<RowInfo>() == 24);
    assert!(size_of::<Control>() == 48);
};

macro_rules! at {
    ($p:expr, $offset:literal, $t:ty) => {
        *(($p).cast::<u8>().add($offset).cast::<$t>())
    };
}

macro_rules! fields {
    ($name:ident; $($field:ident : $t:ty = $off:literal),* $(,)?) => {
        macro_rules! $name {
            $(($p:expr, $field) => { at!($p, $off, $t) };)*
        }
    };
}

fields!(p;
    mode:u32=300, flags:u32=304, transforms:u32=308, zowner:u32=312,
    znext_in:B=320, zavail_in:u32=328, znext_out:B=344, zavail_out:u32=352,
    chunks:u32=504, width:u32=508, height:u32=512, num_rows:u32=516,
    rowbytes:usize=528, iwidth:u32=536, row_number:u32=540, chunk:u32=544,
    prev:B=552, row:B=560, idat:u32=592, palette:*mut png_color=600,
    num_palette:u16=608, palette_max:c_int=612, num_trans:u16=616,
    interlaced:u8=620, pass:u8=621, color:u8=623, depth:u8=624,
    pixel_depth:u8=626, channels:u8=627, sig_bytes:u8=629, max_depth:u8=630,
    transformed_depth:u8=631, screen_gamma:i32=716, default_gamma:i32=728,
    trans_alpha:B=800, trans_gray:u16=816, status:StatusFn=824,
    info_fn:InfoFn=840, row_fn:RowFn=848, end_fn:InfoFn=856,
    save_ptr:B=864, save:B=872, current_ptr:B=880, current:B=888,
    push_length:u32=896, save_size:usize=904, save_max:usize=912,
    buffer_size:usize=920, current_size:usize=928, process:c_int=936,
    mng:u32=1008, filter_type:u8=1012, apng:u32=1016, frames:u32=1032,
    frame_info:FrameFn=1040, frame_end:FrameFn=1048, idat_read_size:u32=1192,
    target:u32=1240, io:V=264, read_fn:ReadFn=256,
);

fields!(i;
    height:u32=4, valid:u32=8, rowbytes:usize=16, depth:u8=36, color:u8=37,
    free_me:u32=252, rows:*mut B=304, frames:u32=352,
);

extern "C-unwind" {
    fn png_create_png_struct(
        version: *const c_char, error: V, error_fn: ErrorFn, warning_fn: ErrorFn,
        mem: V, malloc_fn: MallocFn, free_fn: FreeFn,
    ) -> P;
    fn png_destroy_png_struct(png: P);
    fn png_target_init(png: P);
    fn png_set_option(png: P, option: c_int, on: c_int) -> c_int;
    fn png_set_read_fn(png: P, io: V, read_fn: ReadFn);
    fn png_read_sig(png: P, info: I);
    fn png_read_chunk_header(png: P) -> u32;
    fn png_chunk_error(png: *const png_struct, message: *const c_char) -> !;
    fn png_error(png: *const png_struct, message: *const c_char) -> !;
    fn png_chunk_benign_error(png: *const png_struct, message: *const c_char);
    fn png_benign_error(png: *const png_struct, message: *const c_char);
    fn png_app_error(png: *const png_struct, message: *const c_char);
    fn png_app_warning(png: *const png_struct, message: *const c_char);
    fn png_warning(png: *const png_struct, message: *const c_char);
    fn png_handle_chunk(png: P, info: I, length: u32) -> c_int;
    fn png_chunk_unknown_handling(png: *const png_struct, chunk: u32) -> c_int;
    fn png_handle_unknown(png: P, info: I, length: u32, keep: c_int) -> c_int;
    fn png_have_info(png: P, info: I);
    fn png_handle_acTL(png: P, info: I, length: u32);
    fn png_handle_fcTL(png: P, info: I, length: u32);
    fn png_handle_fdAT(png: P, info: I, length: u32);
    fn png_ensure_sequence_number(png: P, length: u32);
    fn png_read_reset(png: P);
    fn png_read_reinit(png: P, info: I);
    fn png_progressive_read_reset(png: P);
    fn png_crc_finish(png: P, skip: u32) -> c_int;
    fn png_crc_read(png: P, buffer: B, length: u32);
    fn png_reset_crc(png: P);
    fn png_calculate_crc(png: P, buffer: *const u8, length: usize);
    fn png_get_uint_31(png: *const png_struct, buffer: *const u8) -> u32;
    fn png_sig_cmp(signature: *const u8, start: usize, length: usize) -> c_int;
    fn png_read_start_row(png: P);
    fn png_read_transform_info(png: P, info: I);
    fn png_read_finish_row(png: P);
    fn png_read_finish_IDAT(png: P);
    fn png_read_IDAT_data(png: P, output: B, length: usize);
    fn png_zlib_inflate(png: P, flush: c_int) -> c_int;
    fn png_read_filter_row(png: P, info: *mut RowInfo, row: B, prev: *const u8, filter: c_int);
    fn png_do_read_transformations(png: P, info: *mut RowInfo);
    fn png_do_read_interlace(info: *mut RowInfo, row: B, pass: c_int, transforms: u32);
    fn png_combine_row(png: *const png_struct, row: B, display: c_int);
    fn png_set_interlace_handling(png: P) -> c_int;
    fn png_destroy_gamma_table(png: P);
    fn png_create_info_struct(png: *const png_struct) -> I;
    fn png_destroy_info_struct(png: *const png_struct, info: *mut I);
    fn png_malloc(png: *const png_struct, bytes: usize) -> V;
    fn png_malloc_warn(png: *const png_struct, bytes: usize) -> V;
    fn png_free(png: *const png_struct, memory: V);
    fn png_free_data(png: *const png_struct, info: I, mask: u32, num: c_int);
    fn png_set_scale_16(png: P);
    fn png_set_strip_16(png: P);
    fn png_set_strip_alpha(png: P);
    fn png_set_packing(png: P);
    fn png_set_packswap(png: P);
    fn png_set_expand(png: P);
    fn png_set_invert_mono(png: P);
    fn png_set_shift(png: P, bits: *const u8);
    fn png_set_bgr(png: P);
    fn png_set_swap_alpha(png: P);
    fn png_set_swap(png: P);
    fn png_set_invert_alpha(png: P);
    fn png_set_gray_to_rgb(png: P);
    fn png_set_expand_16(png: P);
    fn png_set_tRNS_to_alpha(png: P);
    fn png_set_benign_errors(png: P, allowed: c_int);
    fn png_set_keep_unknown_chunks(png: P, keep: c_int, list: *const u8, count: c_int);
    fn png_set_background_fixed(png: P, color: *const Color16, code: c_int, expand: c_int, gamma: i32);
    fn png_set_alpha_mode_fixed(png: P, mode: c_int, gamma: i32);
    fn png_set_rgb_to_gray_fixed(png: P, action: c_int, red: i32, green: i32);
    fn png_set_add_alpha(png: P, filler: u32, position: c_int);
    fn png_get_channels(png: *const png_struct, info: *const png_info) -> u8;
    fn png_get_rowbytes(png: *const png_struct, info: *const png_info) -> usize;
    fn png_resolve_file_gamma(png: *const png_struct) -> i32;
    fn png_gamma_significant(gamma: i32) -> c_int;
    fn png_reciprocal(value: i32) -> i32;
    fn png_gamma_16bit_correct(value: u32, gamma: i32) -> u16;
    fn png_muldiv(result: *mut i32, a: i32, times: i32, divisor: i32) -> c_int;
    static png_sRGB_table: [u16; 256];
    static png_sRGB_base: [u16; 512];
    static png_sRGB_delta: [u8; 512];
    fn png_safe_error(png: P, message: *const c_char);
    fn png_safe_warning(png: P, message: *const c_char);
    fn png_safe_execute(image: *mut png_image, function: SafeFn, argument: V) -> c_int;
    fn png_image_error(image: *mut png_image, message: *const c_char) -> c_int;
    fn png_image_free(image: *mut png_image);
}

#[link(name = "z")]
extern "C" {
    fn inflateEnd(stream: V) -> c_int;
}

extern "C" {
    fn fopen(path: *const c_char, mode: *const c_char) -> V;
    fn fclose(file: V) -> c_int;
    fn strerror(error: c_int) -> *mut c_char;
    fn __errno_location() -> *mut c_int;
}

const IHDR: u32 = u32::from_be_bytes(*b"IHDR");
const PLTE: u32 = u32::from_be_bytes(*b"PLTE");
const IDAT: u32 = u32::from_be_bytes(*b"IDAT");
const IEND: u32 = u32::from_be_bytes(*b"IEND");
const ACTL: u32 = u32::from_be_bytes(*b"acTL");
const FCTL: u32 = u32::from_be_bytes(*b"fcTL");
const FDAT: u32 = u32::from_be_bytes(*b"fdAT");

const HEADER: u32 = 1;
const PALETTE: u32 = 2;
const DATA: u32 = 4;
const AFTER_DATA: u32 = 8;
const END: u32 = 16;
const CHUNK_HEADER: u32 = 0x100;
const POST_DATA: u32 = 0x2000;
const ANIMATION: u32 = 0x10000;
const FRAME_CONTROL: u32 = 0x20000;
const ZDONE: u32 = 8;
const ROW_INIT: u32 = 0x40;
const INTERLACE: u32 = 2;

#[no_mangle]
pub unsafe extern "C" fn png_create_read_struct(
    version: *const c_char, error: V, error_fn: ErrorFn, warning_fn: ErrorFn,
) -> P {
    png_create_read_struct_2(version, error, error_fn, warning_fn, null_mut(), None, None)
}

#[no_mangle]
pub unsafe extern "C" fn png_create_read_struct_2(
    version: *const c_char, error: V, error_fn: ErrorFn, warning_fn: ErrorFn,
    mem: V, malloc_fn: MallocFn, free_fn: FreeFn,
) -> P {
    let png = png_create_png_struct(version, error, error_fn, warning_fn, mem, malloc_fn, free_fn);
    if !png.is_null() {
        p!(png, mode) = 0x8000;
        p!(png, idat_read_size) = 8192;
        p!(png, flags) |= 0x100000;
        png_target_init(png);
        if p!(png, target) != 0 {
            png_set_option(png, 0, 1);
        }
        png_set_read_fn(png, null_mut(), None);
    }
    png
}

#[no_mangle]
pub unsafe extern "C" fn png_destroy_read_struct(png: *mut P, info: *mut I, end: *mut I) {
    if png.is_null() || (*png).is_null() {
        return;
    }
    let pp = *png;
    png_destroy_info_struct(pp, end);
    png_destroy_info_struct(pp, info);
    *png = null_mut();
    png_destroy_gamma_table(pp);
    macro_rules! release {
        ($($off:literal),*) => {$(
            png_free(pp, at!(pp, $off, V));
            at!(pp, $off, V) = null_mut();
        )*};
    }
    release!(1088, 1200, 1176, 944, 952, 600, 800);
    inflateEnd(pp.cast::<u8>().add(320).cast());
    release!(872, 1144, 992);
    png_destroy_png_struct(pp);
}

#[no_mangle]
pub unsafe extern "C" fn png_read_info(png: P, info: I) {
    if png.is_null() || info.is_null() {
        return;
    }
    png_read_sig(png, info);
    loop {
        let length = png_read_chunk_header(png);
        let chunk = p!(png, chunk);
        if chunk == IDAT {
            if p!(png, mode) & HEADER == 0 {
                png_chunk_error(png, c"Missing IHDR before IDAT".as_ptr());
            } else if p!(png, color) == 3 && p!(png, mode) & PALETTE == 0 {
                png_chunk_error(png, c"Missing PLTE before IDAT".as_ptr());
            } else if p!(png, mode) & AFTER_DATA != 0 {
                png_chunk_benign_error(png, c"Too many IDATs found".as_ptr());
            }
            p!(png, mode) |= DATA;
        } else if p!(png, mode) & DATA != 0 {
            p!(png, mode) |= POST_DATA | AFTER_DATA;
        }
        if chunk == IHDR || chunk == IEND {
            png_handle_chunk(png, info, length);
            continue;
        }
        let keep = png_chunk_unknown_handling(png, chunk);
        if keep != 0 {
            png_handle_unknown(png, info, length, keep);
            if chunk == PLTE {
                p!(png, mode) |= PALETTE;
            } else if chunk == IDAT {
                p!(png, idat) = 0;
                return;
            }
            continue;
        }
        match chunk {
            IDAT => {
                png_have_info(png, info);
                p!(png, idat) = length;
                return;
            }
            ACTL => png_handle_acTL(png, info, length),
            FCTL => png_handle_fcTL(png, info, length),
            FDAT => png_handle_fdAT(png, info, length),
            _ => { png_handle_chunk(png, info, length); }
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_read_frame_head(png: P, info: I) {
    if p!(png, mode) & ANIMATION == 0 {
        png_error(png, c"Cannot read APNG frame: missing acTL".as_ptr());
    }
    if p!(png, frames) == 0 {
        return;
    }
    png_read_reset(png);
    p!(png, flags) &= !(ROW_INIT | ZDONE);
    p!(png, mode) &= !FRAME_CONTROL;
    let mut after = false;
    loop {
        let length = png_read_chunk_header(png);
        match p!(png, chunk) {
            IDAT => {
                if after || p!(png, frames) > 1 {
                    png_error(png, c"Misplaced IDAT in APNG stream".as_ptr());
                }
                png_crc_finish(png, length);
            }
            FCTL => {
                png_handle_fcTL(png, info, length);
                after = true;
            }
            FDAT => {
                png_ensure_sequence_number(png, length);
                if !after && p!(png, frames) > 1 {
                    png_crc_finish(png, length.wrapping_sub(4));
                } else if p!(png, mode) & FRAME_CONTROL != 0 {
                    p!(png, idat) = length.wrapping_sub(4);
                    p!(png, mode) |= DATA;
                    return;
                } else {
                    png_error(png, c"Misplaced fdAT in APNG stream".as_ptr());
                }
            }
            _ => {
                png_warning(png, c"Ignoring unexpected chunk in APNG sequence".as_ptr());
                png_crc_finish(png, length);
            }
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_read_update_info(png: P, info: I) {
    if !png.is_null() {
        if p!(png, flags) & ROW_INIT == 0 {
            png_read_start_row(png);
            png_read_transform_info(png, info);
        } else {
            png_app_error(png, c"png_read_update_info/png_start_read_image: duplicate call".as_ptr());
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_start_read_image(png: P) {
    if !png.is_null() {
        if p!(png, flags) & ROW_INIT == 0 {
            png_read_start_row(png);
        } else {
            png_app_error(png, c"png_start_read_image/png_read_update_info: duplicate call".as_ptr());
        }
    }
}

fn rowbytes(width: u32, depth: u8) -> usize {
    if depth >= 8 {
        width as usize * (depth as usize >> 3)
    } else {
        (width as usize * depth as usize + 7) >> 3
    }
}

unsafe fn row_info(png: P) -> RowInfo {
    RowInfo {
        width: p!(png, iwidth),
        rowbytes: rowbytes(p!(png, iwidth), p!(png, pixel_depth)),
        color_type: p!(png, color),
        bit_depth: p!(png, depth),
        channels: p!(png, channels),
        pixel_depth: p!(png, pixel_depth),
    }
}

unsafe fn filter_row(png: P, info: &mut RowInfo) {
    let row = p!(png, row);
    let filter = *row;
    if filter >= 5 {
        png_error(png, c"bad adaptive filter value".as_ptr());
    }
    if filter != 0 {
        png_read_filter_row(png, info, row.add(1), p!(png, prev).add(1), filter.into());
    }
    copy_nonoverlapping(row, p!(png, prev), info.rowbytes + 1);
}

unsafe fn intrapixel(info: &RowInfo, data: B) {
    if !matches!(info.color_type, 2 | 6) {
        return;
    }
    match info.bit_depth {
        8 => {
            for x in 0..info.width as usize {
                let px = data.add(x * info.channels as usize);
                let g = *px.add(1);
                *px = (*px).wrapping_add(g);
                *px.add(2) = (*px.add(2)).wrapping_add(g);
            }
        }
        16 => {
            for x in 0..info.width as usize {
                let px = data.add(x * info.channels as usize * 2);
                let g = u16::from_be_bytes([*px.add(2), *px.add(3)]);
                for offset in [0, 4] {
                    let sample = px.add(offset);
                    let value = u16::from_be_bytes([*sample, *sample.add(1)]);
                    let bytes = value.wrapping_add(g).to_be_bytes();
                    *sample = bytes[0];
                    *sample.add(1) = bytes[1];
                }
            }
        }
        _ => {}
    }
}

unsafe fn check_depth(png: P, depth: u8, overflow: &CStr, mismatch: &CStr) {
    if p!(png, transformed_depth) == 0 {
        p!(png, transformed_depth) = depth;
        if depth > p!(png, max_depth) {
            png_error(png, overflow.as_ptr());
        }
    } else if p!(png, transformed_depth) != depth {
        png_error(png, mismatch.as_ptr());
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_read_row(png: P, row: B, display: B) {
    if png.is_null() {
        return;
    }
    if p!(png, flags) & ROW_INIT == 0 {
        png_read_start_row(png);
    }
    let mut info = row_info(png);
    if p!(png, interlaced) != 0 && p!(png, transforms) & INTERLACE != 0 {
        let y = p!(png, row_number);
        let width = p!(png, width);
        let (skip, combine) = match p!(png, pass) {
            0 => (y & 7 != 0, true),
            1 => (y & 7 != 0 || width < 5, true),
            2 => (y & 7 != 4, y & 4 != 0),
            3 => (y & 3 != 0 || width < 3, true),
            4 => (y & 3 != 2, y & 2 != 0),
            5 => (y & 1 != 0 || width < 2, true),
            _ => (y & 1 == 0, false),
        };
        if skip {
            if combine && !display.is_null() {
                png_combine_row(png, display, 1);
            }
            png_read_finish_row(png);
            return;
        }
    }
    if p!(png, mode) & DATA == 0 {
        png_error(png, c"Invalid attempt to read row data".as_ptr());
    }
    *p!(png, row) = 255;
    png_read_IDAT_data(png, p!(png, row), info.rowbytes + 1);
    filter_row(png, &mut info);
    if p!(png, mng) & 4 != 0 && p!(png, filter_type) == 64 {
        intrapixel(&info, p!(png, row).add(1));
    }
    if p!(png, transforms) != 0 || p!(png, palette_max) >= 0 {
        png_do_read_transformations(png, &mut info);
    }
    check_depth(png, info.pixel_depth, c"sequential row overflow",
        c"internal sequential row size calculation error");
    if p!(png, interlaced) != 0 && p!(png, transforms) & INTERLACE != 0 {
        if p!(png, pass) < 6 {
            png_do_read_interlace(&mut info, p!(png, row).add(1), p!(png, pass).into(), p!(png, transforms));
        }
        if !display.is_null() {
            png_combine_row(png, display, 1);
        }
        if !row.is_null() {
            png_combine_row(png, row, 0);
        }
    } else {
        if !row.is_null() {
            png_combine_row(png, row, -1);
        }
        if !display.is_null() {
            png_combine_row(png, display, -1);
        }
    }
    png_read_finish_row(png);
    if let Some(callback) = p!(png, status) {
        callback(png, p!(png, row_number), p!(png, pass).into());
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_read_rows(png: P, row: *mut B, display: *mut B, count: u32) {
    if png.is_null() || (row.is_null() && display.is_null()) {
        return;
    }
    for n in 0..count as usize {
        let r = if row.is_null() { null_mut() } else { *row.add(n) };
        let d = if display.is_null() { null_mut() } else { *display.add(n) };
        png_read_row(png, r, d);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_read_image(png: P, rows: *mut B) {
    if png.is_null() {
        return;
    }
    let passes;
    if p!(png, flags) & ROW_INIT == 0 {
        passes = png_set_interlace_handling(png);
        png_start_read_image(png);
    } else {
        if p!(png, interlaced) != 0 && p!(png, transforms) & INTERLACE == 0 {
            png_warning(png, c"Interlace handling should be turned on when using png_read_image".as_ptr());
            p!(png, num_rows) = p!(png, height);
        }
        passes = png_set_interlace_handling(png);
    }
    let height = p!(png, height) as usize;
    for _ in 0..passes {
        for y in 0..height {
            png_read_row(png, *rows.add(y), null_mut());
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_read_end(png: P, info: I) {
    if png.is_null() {
        return;
    }
    if png_chunk_unknown_handling(png, IDAT) == 0 {
        png_read_finish_IDAT(png);
    }
    if p!(png, color) == 3 && p!(png, palette_max) >= c_int::from(p!(png, num_palette)) {
        png_benign_error(png, c"Read palette index exceeding num_palette".as_ptr());
    }
    loop {
        let length = png_read_chunk_header(png);
        let chunk = p!(png, chunk);
        if chunk != IDAT {
            p!(png, mode) |= POST_DATA | AFTER_DATA;
        }
        if chunk == IEND || chunk == IHDR {
            png_handle_chunk(png, info, length);
        } else if info.is_null() {
            png_crc_finish(png, length);
        } else {
            let keep = png_chunk_unknown_handling(png, chunk);
            if chunk == IDAT && ((length != 0 && p!(png, flags) & ZDONE == 0)
                || p!(png, mode) & POST_DATA != 0)
            {
                let msg = if keep != 0 { c".Too many IDATs found" } else { c"..Too many IDATs found" };
                png_benign_error(png, msg.as_ptr());
            }
            if keep != 0 {
                png_handle_unknown(png, info, length, keep);
                if chunk == PLTE {
                    p!(png, mode) |= PALETTE;
                }
            } else if chunk == IDAT {
                png_crc_finish(png, length);
            } else {
                png_handle_chunk(png, info, length);
            }
        }
        if p!(png, mode) & END != 0 {
            return;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_read_status_fn(png: P, callback: StatusFn) {
    if !png.is_null() {
        p!(png, status) = callback;
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_read_png(png: P, info: I, transforms: c_int, _params: V) {
    if png.is_null() || info.is_null() {
        return;
    }
    png_read_info(png, info);
    if i!(info, height) as usize > u32::MAX as usize / size_of::<B>() {
        png_error(png, c"Image is too high to process with png_read_png()".as_ptr());
    }
    macro_rules! apply {
        ($($flag:literal => $setter:ident),* $(,)?) => {$(
            if transforms & $flag != 0 { $setter(png); }
        )*};
    }
    apply!(0x8000 => png_set_scale_16, 1 => png_set_strip_16, 2 => png_set_strip_alpha,
        4 => png_set_packing, 8 => png_set_packswap, 16 => png_set_expand, 32 => png_set_invert_mono);
    if transforms & 64 != 0 && i!(info, valid) & 2 != 0 {
        png_set_shift(png, info.cast::<u8>().add(136));
    }
    apply!(0x80 => png_set_bgr, 0x100 => png_set_swap_alpha, 0x200 => png_set_swap,
        0x400 => png_set_invert_alpha, 0x2000 => png_set_gray_to_rgb, 0x4000 => png_set_expand_16);
    png_set_interlace_handling(png);
    png_read_update_info(png, info);
    png_free_data(png, info, 0x40, 0);
    if i!(info, rows).is_null() {
        let height = i!(info, height) as usize;
        i!(info, rows) = png_malloc(png, height * size_of::<B>()).cast();
        for y in 0..height {
            *i!(info, rows).add(y) = null_mut();
        }
        i!(info, free_me) |= 0x40;
        for y in 0..height {
            let row = png_malloc(png, i!(info, rowbytes)).cast();
            *i!(info, rows).add(y) = row;
        }
    }
    png_read_image(png, i!(info, rows));
    i!(info, valid) |= 0x8000;
    png_read_end(png, info);
}

const X_START: [u32; 7] = [0, 4, 0, 2, 0, 1, 0];
const X_STEP: [u32; 7] = [8, 8, 4, 4, 2, 2, 1];
const Y_START: [u32; 7] = [0, 0, 4, 0, 2, 0, 1];
const Y_STEP: [u32; 7] = [8, 8, 8, 4, 4, 2, 2];

#[no_mangle]
pub unsafe extern "C" fn png_set_progressive_read_fn(
    png: P, progressive: V, info: InfoFn, row: RowFn, end: InfoFn,
) {
    if !png.is_null() {
        p!(png, info_fn) = info;
        p!(png, row_fn) = row;
        p!(png, end_fn) = end;
        png_set_read_fn(png, progressive, Some(push_fill_callback));
    }
}

unsafe extern "C-unwind" fn push_fill_callback(png: P, buffer: B, length: usize) {
    png_push_fill_buffer(png, buffer, length);
}

#[no_mangle]
pub unsafe extern "C" fn png_set_progressive_frame_fn(png: P, info: FrameFn, end: FrameFn) {
    p!(png, frame_info) = info;
    p!(png, frame_end) = end;
    p!(png, apng) |= 2;
}

#[no_mangle]
pub unsafe extern "C" fn png_get_progressive_ptr(png: *const png_struct) -> V {
    if png.is_null() { null_mut() } else { p!(png, io) }
}

#[no_mangle]
pub unsafe extern "C" fn png_progressive_combine_row(png: *const png_struct, old: B, new: *const u8) {
    if !png.is_null() && !new.is_null() {
        png_combine_row(png, old, 1);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_process_data(png: P, info: I, buffer: B, length: usize) {
    if png.is_null() || info.is_null() {
        return;
    }
    png_push_restore_buffer(png, buffer, length);
    while p!(png, buffer_size) != 0 {
        png_process_some_data(png, info);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_process_data_pause(png: P, save: c_int) -> usize {
    if png.is_null() {
        return 0;
    }
    if save != 0 {
        png_push_save_buffer(png);
        0
    } else {
        let remaining = p!(png, buffer_size);
        p!(png, buffer_size) = 0;
        remaining.saturating_sub(p!(png, save_size))
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_process_data_skip(png: P) -> u32 {
    png_app_warning(png, c"png_process_data_skip is not implemented in any current version of libpng".as_ptr());
    0
}

#[no_mangle]
pub unsafe extern "C" fn png_process_some_data(png: P, info: I) {
    if !png.is_null() {
        match p!(png, process) {
            0 => png_push_read_sig(png, info),
            1 => png_push_read_chunk(png, info),
            2 => png_push_read_IDAT(png),
            _ => p!(png, buffer_size) = 0,
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_push_read_sig(png: P, info: I) {
    let checked = p!(png, sig_bytes) as usize;
    let count = 8usize.wrapping_sub(checked).min(p!(png, buffer_size));
    let signature = info.cast::<u8>().add(44);
    png_push_fill_buffer(png, signature.add(checked), count);
    p!(png, sig_bytes) = (checked + count) as u8;
    if png_sig_cmp(signature, checked, count) != 0 {
        if checked < 4 && png_sig_cmp(signature, checked, count.wrapping_sub(4)) != 0 {
            png_error(png, c"Not a PNG file".as_ptr());
        }
        png_error(png, c"PNG file corrupted by ASCII conversion".as_ptr());
    }
    if p!(png, sig_bytes) >= 8 {
        p!(png, process) = 1;
    }
}

unsafe fn need(png: P, count: usize) -> bool {
    if p!(png, buffer_size) < count {
        png_push_save_buffer(png);
        false
    } else {
        true
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_push_read_chunk(png: P, info: I) {
    if p!(png, mode) & CHUNK_HEADER == 0 {
        if !need(png, 8) {
            return;
        }
        p!(png, push_length) = png_read_chunk_header(png);
        p!(png, mode) |= CHUNK_HEADER;
    }
    let chunk = p!(png, chunk);
    let length = p!(png, push_length);
    let whole = length as usize + 4;
    if p!(png, frames) > 0 && p!(png, frames) < i!(info, frames) {
        match chunk {
            IDAT => {
                if p!(png, mode) & FRAME_CONTROL != 0 || p!(png, frames) > 1 {
                    png_error(png, c"Misplaced IDAT in APNG stream".as_ptr());
                }
                if !need(png, whole) { return; }
                png_crc_finish(png, length);
            }
            FDAT => {
                if p!(png, mode) & FRAME_CONTROL == 0 {
                    if p!(png, frames) < 2 {
                        png_error(png, c"Misplaced fdAT in APNG stream".as_ptr());
                    }
                    if !need(png, whole) { return; }
                    png_ensure_sequence_number(png, length);
                    png_crc_finish(png, length.wrapping_sub(4));
                } else {
                    if !need(png, 4) { return; }
                    png_ensure_sequence_number(png, length);
                    p!(png, idat) = length.wrapping_sub(4);
                    p!(png, mode) |= DATA;
                    p!(png, process) = 2;
                    return;
                }
            }
            FCTL => {
                if !need(png, whole) { return; }
                png_read_reset(png);
                p!(png, mode) &= !FRAME_CONTROL;
                png_handle_fcTL(png, info, length);
                if p!(png, mode) & FRAME_CONTROL == 0 {
                    png_error(png, c"Missing required fcTL chunk in APNG stream".as_ptr());
                }
                png_read_reinit(png, info);
                png_progressive_read_reset(png);
                if let Some(callback) = p!(png, frame_info) {
                    callback(png, p!(png, frames));
                }
            }
            _ => {
                if !need(png, whole) { return; }
                png_warning(png, c"Ignoring unexpected chunk in APNG sequence".as_ptr());
                png_crc_finish(png, length);
            }
        }
        p!(png, mode) &= !CHUNK_HEADER;
        return;
    }
    if chunk == IDAT {
        if p!(png, mode) & AFTER_DATA != 0 {
            p!(png, mode) |= POST_DATA;
        }
        if p!(png, mode) & HEADER == 0 {
            png_error(png, c"Missing IHDR before IDAT".as_ptr());
        } else if p!(png, color) == 3 && p!(png, mode) & PALETTE == 0 {
            png_error(png, c"Missing PLTE before IDAT".as_ptr());
        }
        p!(png, process) = 2;
        if p!(png, mode) & DATA != 0 && p!(png, mode) & POST_DATA == 0 && length == 0 {
            return;
        }
        p!(png, mode) |= DATA;
        if p!(png, mode) & AFTER_DATA != 0 {
            png_benign_error(png, c"Too many IDATs found".as_ptr());
        }
    } else if p!(png, mode) & DATA != 0 {
        p!(png, mode) |= POST_DATA | AFTER_DATA;
    }
    if chunk == IHDR {
        if length != 13 {
            png_error(png, c"Invalid IHDR length".as_ptr());
        }
        if !need(png, whole) { return; }
        png_handle_chunk(png, info, length);
    } else if chunk == IEND {
        if !need(png, whole) { return; }
        png_handle_chunk(png, info, length);
        p!(png, process) = 6;
        png_push_have_end(png, info);
    } else {
        let keep = png_chunk_unknown_handling(png, chunk);
        if keep != 0 {
            if !need(png, whole) { return; }
            png_handle_unknown(png, info, length, keep);
            if chunk == PLTE {
                p!(png, mode) |= PALETTE;
            }
        } else if chunk == IDAT {
            png_have_info(png, info);
            p!(png, idat) = length;
            p!(png, process) = 2;
            png_push_have_info(png, info);
            reset_zoutput(png);
            return;
        } else {
            if !need(png, whole) { return; }
            match chunk {
                ACTL => png_handle_acTL(png, info, length),
                FCTL => png_handle_fcTL(png, info, length),
                _ => { png_handle_chunk(png, info, length); }
            }
        }
    }
    p!(png, mode) &= !CHUNK_HEADER;
}

#[no_mangle]
pub unsafe extern "C" fn png_push_fill_buffer(png: P, mut destination: B, mut length: usize) {
    if png.is_null() {
        return;
    }
    let count = length.min(p!(png, save_size));
    if count != 0 {
        copy_nonoverlapping(p!(png, save_ptr), destination, count);
        destination = destination.add(count);
        length -= count;
        p!(png, buffer_size) = p!(png, buffer_size).wrapping_sub(count);
        p!(png, save_size) -= count;
        p!(png, save_ptr) = p!(png, save_ptr).add(count);
    }
    let count = length.min(p!(png, current_size));
    if count != 0 {
        copy_nonoverlapping(p!(png, current_ptr), destination, count);
        p!(png, buffer_size) = p!(png, buffer_size).wrapping_sub(count);
        p!(png, current_size) -= count;
        p!(png, current_ptr) = p!(png, current_ptr).add(count);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_push_save_buffer(png: P) {
    let saved = p!(png, save_size);
    if saved != 0 && p!(png, save_ptr) != p!(png, save) {
        copy(p!(png, save_ptr), p!(png, save), saved);
    }
    let current = p!(png, current_size);
    let Some(total) = saved.checked_add(current) else {
        png_error(png, c"Potential overflow of save_buffer".as_ptr());
    };
    if total > p!(png, save_max) {
        let Some(capacity) = total.checked_add(256) else {
            png_error(png, c"Potential overflow of save_buffer".as_ptr());
        };
        let old = p!(png, save);
        p!(png, save) = png_malloc_warn(png, capacity).cast();
        if p!(png, save).is_null() {
            png_free(png, old.cast());
            png_error(png, c"Insufficient memory for save_buffer".as_ptr());
        }
        if !old.is_null() {
            copy_nonoverlapping(old, p!(png, save), saved);
        } else if saved != 0 {
            png_error(png, c"save_buffer error".as_ptr());
        }
        png_free(png, old.cast());
        p!(png, save_max) = capacity;
    }
    if current != 0 {
        copy_nonoverlapping(p!(png, current_ptr), p!(png, save).add(saved), current);
        p!(png, save_size) = total;
        p!(png, current_size) = 0;
    }
    p!(png, save_ptr) = p!(png, save);
    p!(png, buffer_size) = 0;
}

#[no_mangle]
pub unsafe extern "C" fn png_push_restore_buffer(png: P, buffer: B, length: usize) {
    p!(png, current) = buffer;
    p!(png, current_size) = length;
    p!(png, buffer_size) = length.wrapping_add(p!(png, save_size));
    p!(png, current_ptr) = p!(png, current);
}

unsafe fn finish_progressive_frame(png: P) {
    p!(png, process) = 1;
    if let Some(callback) = p!(png, frame_end) {
        callback(png, p!(png, frames));
    }
    p!(png, frames) = p!(png, frames).wrapping_add(1);
}

#[no_mangle]
pub unsafe extern "C" fn png_push_read_IDAT(png: P) {
    if p!(png, mode) & CHUNK_HEADER == 0 {
        if !need(png, 12) { return; }
        let mut bytes = [0; 4];
        png_push_fill_buffer(png, bytes.as_mut_ptr(), 4);
        let length = png_get_uint_31(png, bytes.as_ptr());
        p!(png, push_length) = length;
        png_reset_crc(png);
        png_crc_read(png, bytes.as_mut_ptr(), 4);
        let chunk = u32::from_be_bytes(bytes);
        p!(png, chunk) = chunk;
        p!(png, mode) |= CHUNK_HEADER;
        if p!(png, frames) > 0 && chunk != FDAT {
            if p!(png, flags) & ZDONE != 0 {
                finish_progressive_frame(png);
            } else {
                if chunk == IEND {
                    png_error(png, c"Not enough image data".as_ptr());
                }
                if !need(png, length as usize + 4) { return; }
                png_warning(png, c"Ignoring unexpected chunk in APNG sequence".as_ptr());
                png_crc_finish(png, length);
                p!(png, mode) &= !CHUNK_HEADER;
            }
            return;
        }
        if p!(png, frames) == 0 && chunk != IDAT {
            p!(png, process) = 1;
            if p!(png, flags) & ZDONE == 0 {
                png_error(png, c"Not enough compressed data".as_ptr());
            }
            finish_progressive_frame(png);
            return;
        }
        p!(png, idat) = length;
        if p!(png, frames) > 0 {
            png_ensure_sequence_number(png, length);
            p!(png, idat) = p!(png, idat).wrapping_sub(4);
        }
    }
    macro_rules! feed {
        ($size:ident, $ptr:ident) => {
            let count = p!(png, $size).min(p!(png, idat) as usize);
            if count != 0 {
                let data = p!(png, $ptr);
                png_calculate_crc(png, data, count);
                png_process_IDAT_data(png, data, count);
                p!(png, idat) = p!(png, idat).wrapping_sub(count as u32);
                p!(png, buffer_size) = p!(png, buffer_size).wrapping_sub(count);
                p!(png, $size) = p!(png, $size).wrapping_sub(count);
                p!(png, $ptr) = p!(png, $ptr).wrapping_add(count);
            }
        };
    }
    feed!(save_size, save_ptr);
    feed!(current_size, current_ptr);
    if p!(png, idat) == 0 {
        if !need(png, 4) { return; }
        png_crc_finish(png, 0);
        p!(png, mode) &= !CHUNK_HEADER;
        p!(png, mode) |= AFTER_DATA;
        p!(png, zowner) = 0;
    }
}

unsafe fn reset_zoutput(png: P) {
    p!(png, zavail_out) = (rowbytes(p!(png, iwidth), p!(png, pixel_depth)) as u32).wrapping_add(1);
    p!(png, znext_out) = p!(png, row);
}

unsafe fn progressive_rows_done(png: P) -> bool {
    p!(png, row_number) >= p!(png, num_rows) || p!(png, pass) > 6
}

#[no_mangle]
pub unsafe extern "C" fn png_process_IDAT_data(png: P, buffer: B, length: usize) {
    if length == 0 || buffer.is_null() {
        png_error(png, c"No IDAT data (internal error)".as_ptr());
    }
    if p!(png, apng) & 2 == 0 && p!(png, frames) > 0 {
        p!(png, flags) |= ZDONE;
        return;
    }
    p!(png, znext_in) = buffer;
    p!(png, zavail_in) = length as u32;
    while p!(png, zavail_in) != 0 && p!(png, flags) & ZDONE == 0 {
        if p!(png, zavail_out) == 0 {
            reset_zoutput(png);
        }
        let result = png_zlib_inflate(png, 2);
        if result != 0 && result != 1 {
            p!(png, flags) |= ZDONE;
            p!(png, zowner) = 0;
            if progressive_rows_done(png) {
                png_warning(png, c"Truncated compressed data in IDAT".as_ptr());
            } else if result == -3 {
                png_benign_error(png, c"IDAT: ADLER32 checksum mismatch".as_ptr());
            } else {
                png_error(png, c"Decompression error in IDAT".as_ptr());
            }
            return;
        }
        if p!(png, znext_out) != p!(png, row) {
            if progressive_rows_done(png) {
                png_warning(png, c"Extra compressed data in IDAT".as_ptr());
                p!(png, flags) |= ZDONE;
                p!(png, zowner) = 0;
                return;
            }
            if p!(png, zavail_out) == 0 {
                png_push_process_row(png);
            }
        }
        if result == 1 {
            p!(png, flags) |= ZDONE;
        }
    }
    if p!(png, zavail_in) != 0 {
        png_warning(png, c"Extra compression data in IDAT".as_ptr());
    }
}

unsafe fn emit_row(png: P, row: B) {
    png_push_have_row(png, row);
    png_read_push_finish_row(png);
}

unsafe fn emit_while_pass(png: P, pass: u8, count: u8, present: bool) {
    for _ in 0..count {
        if p!(png, pass) != pass {
            break;
        }
        emit_row(png, if present { p!(png, row).add(1) } else { null_mut() });
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_push_process_row(png: P) {
    let mut info = row_info(png);
    filter_row(png, &mut info);
    if p!(png, transforms) != 0 {
        png_do_read_transformations(png, &mut info);
    }
    check_depth(png, info.pixel_depth, c"progressive row overflow",
        c"internal progressive row size calculation error");
    if p!(png, interlaced) == 0 || p!(png, transforms) & INTERLACE == 0 {
        emit_row(png, p!(png, row).add(1));
        return;
    }
    if p!(png, pass) < 6 {
        png_do_read_interlace(&mut info, p!(png, row).add(1), p!(png, pass).into(), p!(png, transforms));
    }
    match p!(png, pass) {
        0 => {
            emit_while_pass(png, 0, 8, true);
            emit_while_pass(png, 2, 4, false);
            if p!(png, pass) == 4 && p!(png, height) <= 4 {
                emit_while_pass(png, 4, 2, false);
            }
            if p!(png, pass) == 6 && p!(png, height) <= 4 {
                emit_row(png, null_mut());
            }
        }
        1 => {
            emit_while_pass(png, 1, 8, true);
            emit_while_pass(png, 2, 4, false);
        }
        2 => {
            emit_while_pass(png, 2, 4, true);
            emit_while_pass(png, 2, 4, false);
            emit_while_pass(png, 4, 2, false);
        }
        3 => {
            emit_while_pass(png, 3, 4, true);
            emit_while_pass(png, 4, 2, false);
        }
        4 => {
            emit_while_pass(png, 4, 2, true);
            emit_while_pass(png, 4, 2, false);
            emit_while_pass(png, 6, 1, false);
        }
        5 => {
            emit_while_pass(png, 5, 2, true);
            emit_while_pass(png, 6, 1, false);
        }
        _ => {
            emit_row(png, p!(png, row).add(1));
            emit_while_pass(png, 6, 1, false);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_read_push_finish_row(png: P) {
    p!(png, row_number) = p!(png, row_number).wrapping_add(1);
    if p!(png, row_number) < p!(png, num_rows) || p!(png, interlaced) == 0 {
        return;
    }
    p!(png, row_number) = 0;
    write_bytes(p!(png, prev), 0, p!(png, rowbytes) + 1);
    loop {
        p!(png, pass) = p!(png, pass).wrapping_add(1);
        let w = p!(png, width);
        match p!(png, pass) {
            1 if w < 5 => p!(png, pass) += 1,
            3 if w < 3 => p!(png, pass) += 1,
            5 if w < 2 => p!(png, pass) += 1,
            n if n > 7 => p!(png, pass) -= 1,
            _ => {}
        }
        let pass = p!(png, pass) as usize;
        if pass >= 7 {
            break;
        }
        p!(png, iwidth) = (w + X_STEP[pass] - 1 - X_START[pass]) / X_STEP[pass];
        if p!(png, transforms) & INTERLACE != 0 {
            break;
        }
        p!(png, num_rows) = (p!(png, height) + Y_STEP[pass] - 1 - Y_START[pass]) / Y_STEP[pass];
        if p!(png, iwidth) != 0 && p!(png, num_rows) != 0 {
            break;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_push_have_info(png: P, info: I) {
    if let Some(callback) = p!(png, info_fn) {
        callback(png, info);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_push_have_end(png: P, info: I) {
    if let Some(callback) = p!(png, end_fn) {
        callback(png, info);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_push_have_row(png: P, row: B) {
    if let Some(callback) = p!(png, row_fn) {
        callback(png, row, p!(png, row_number), p!(png, pass).into());
    }
}

const ALPHA: u32 = 1;
const COLOR: u32 = 2;
const LINEAR: u32 = 4;
const COLORMAP: u32 = 8;
const BGR: u32 = 16;
const ALPHA_FIRST: u32 = 32;
const ASSOCIATED: u32 = 64;

unsafe fn image_read_init(image: *mut png_image) -> c_int {
    if !(*image).opaque.is_null() {
        return png_image_error(image, c"png_image_read: opaque pointer not NULL".as_ptr());
    }
    let mut png = png_create_read_struct(c"1.8.0.git".as_ptr(), image.cast(), Some(png_safe_error), Some(png_safe_warning));
    write_bytes(image, 0, 1);
    (*image).version = 1;
    if !png.is_null() {
        let mut info = png_create_info_struct(png);
        if !info.is_null() {
            let control = png_malloc_warn(png, size_of::<Control>()).cast::<Control>();
            if !control.is_null() {
                write_bytes(control, 0, 1);
                (*control).png_ptr = png;
                (*control).info_ptr = info;
                (*image).opaque = control;
                return 1;
            }
            png_destroy_info_struct(png, &mut info);
        }
        png_destroy_read_struct(&mut png, null_mut(), null_mut());
    }
    png_image_error(image, c"png_image_read: out of memory".as_ptr())
}

unsafe fn image_format(png: P) -> u32 {
    let color = p!(png, color) as u32;
    let alpha = color & 4 != 0 || p!(png, num_trans) != 0;
    (color & COLOR) | u32::from(alpha) | (u32::from(p!(png, depth) == 16) * LINEAR)
        | ((color & 1) * COLORMAP)
}

unsafe fn image_is_not_srgb(png: P) -> bool {
    let chunks = p!(png, chunks);
    if chunks & ((1 << 7) | (1 << 16)) == 0
        && (chunks & (1 << 23) != 0 || chunks & (1 << 6) == 0)
    {
        return false;
    }
    let xy = png.cast::<u8>().add(680).cast::<i32>();
    for (index, srgb) in [64000, 33000, 30000, 60000, 15000, 6000, 31270, 32900].into_iter().enumerate() {
        if (*xy.add(index)).abs_diff(srgb) > 1000 {
            return true;
        }
    }
    false
}

unsafe extern "C-unwind" fn image_read_header(arg: V) -> c_int {
    let image = arg.cast::<png_image>();
    let control = (*image).opaque;
    let png = (*control).png_ptr;
    png_set_benign_errors(png, 1);
    png_read_info(png, (*control).info_ptr);
    (*image).width = p!(png, width);
    (*image).height = p!(png, height);
    let format = image_format(png);
    (*image).format = format;
    if format & COLOR != 0 && image_is_not_srgb(png) {
        (*image).flags |= 1;
    }
    (*image).colormap_entries = match p!(png, color) {
        0 => 1u32 << p!(png, depth),
        3 => p!(png, num_palette).into(),
        _ => 256,
    }.min(256);
    1
}

#[no_mangle]
pub unsafe extern "C" fn png_image_begin_read_from_stdio(image: *mut png_image, file: V) -> c_int {
    if image.is_null() { return 0; }
    if (*image).version != 1 {
        return png_image_error(image, c"png_image_begin_read_from_stdio: incorrect PNG_IMAGE_VERSION".as_ptr());
    }
    if file.is_null() {
        return png_image_error(image, c"png_image_begin_read_from_stdio: invalid argument".as_ptr());
    }
    if image_read_init(image) == 0 { return 0; }
    p!((*(*image).opaque).png_ptr, io) = file;
    png_safe_execute(image, image_read_header, image.cast())
}

#[no_mangle]
pub unsafe extern "C" fn png_image_begin_read_from_file(image: *mut png_image, path: *const c_char) -> c_int {
    if image.is_null() { return 0; }
    if (*image).version != 1 {
        return png_image_error(image, c"png_image_begin_read_from_file: incorrect PNG_IMAGE_VERSION".as_ptr());
    }
    if path.is_null() {
        return png_image_error(image, c"png_image_begin_read_from_file: invalid argument".as_ptr());
    }
    let file = fopen(path, c"rb".as_ptr());
    if file.is_null() {
        return png_image_error(image, strerror(*__errno_location()));
    }
    if image_read_init(image) == 0 {
        fclose(file);
        return 0;
    }
    let control = (*image).opaque;
    p!((*control).png_ptr, io) = file;
    (*control).flags |= 2;
    png_safe_execute(image, image_read_header, image.cast())
}

unsafe extern "C-unwind" fn image_memory_read(png: P, output: B, count: usize) {
    if !png.is_null() {
        let image = p!(png, io).cast::<png_image>();
        if !image.is_null() {
            let control = (*image).opaque;
            if !control.is_null() {
                let memory = (*control).memory;
                let size = (*control).size;
                if !memory.is_null() && size >= count {
                    if count != 0 {
                        copy_nonoverlapping(memory, output, count);
                    }
                    (*control).memory = memory.add(count);
                    (*control).size = size - count;
                    return;
                }
                png_error(png, c"read beyond end of data".as_ptr());
            }
        }
    }
    png_error(png, c"invalid memory read".as_ptr());
}

#[no_mangle]
pub unsafe extern "C" fn png_image_begin_read_from_memory(image: *mut png_image, memory: *const c_void, size: usize) -> c_int {
    if image.is_null() { return 0; }
    if (*image).version != 1 {
        return png_image_error(image, c"png_image_begin_read_from_memory: incorrect PNG_IMAGE_VERSION".as_ptr());
    }
    if memory.is_null() || size == 0 {
        return png_image_error(image, c"png_image_begin_read_from_memory: invalid argument".as_ptr());
    }
    if image_read_init(image) == 0 { return 0; }
    let control = (*image).opaque;
    (*control).memory = memory.cast();
    (*control).size = size;
    let png = (*control).png_ptr;
    p!(png, io) = image.cast();
    p!(png, read_fn) = Some(image_memory_read);
    png_safe_execute(image, image_read_header, image.cast())
}

#[repr(C)]
struct Display {
    image: *mut png_image,
    buffer: B,
    stride: i32,
    colormap: B,
    background: *const png_color,
    local_row: B,
    first_row: B,
    step: isize,
    encoding: c_int,
    gamma_to_linear: i32,
    processing: c_int,
}

unsafe fn skip_unused_chunks(png: P) {
    const KEEP: &[u8] = b"bKGD\0cHRM\0cICP\0gAMA\0mDCV\0sBIT\0sRGB\0";
    png_set_keep_unknown_chunks(png, 1, std::ptr::null(), -1);
    png_set_keep_unknown_chunks(png, 0, KEEP.as_ptr(), (KEEP.len() / 5) as c_int);
}

unsafe fn display_rows(d: *mut Display, bytes_per_component: isize) {
    let step = (*d).stride as isize * bytes_per_component;
    (*d).step = step;
    (*d).first_row = if step < 0 {
        (*d).buffer.offset(((*(*d).image).height.wrapping_sub(1) as isize) * -step)
    } else {
        (*d).buffer
    };
}

unsafe fn read_display_rows(d: *mut Display, png: P, passes: c_int) {
    let height = (*(*d).image).height;
    for _ in 0..passes {
        for y in 0..height {
            png_read_row(png, (*d).first_row.offset(y as isize * (*d).step), null_mut());
        }
    }
}

unsafe fn with_local_row(d: *mut Display, callback: SafeFn) -> c_int {
    let image = (*d).image;
    let control = (*image).opaque;
    let png = (*control).png_ptr;
    let row = png_malloc(png, png_get_rowbytes(png, (*control).info_ptr));
    (*d).local_row = row.cast();
    let result = png_safe_execute(image, callback, d.cast());
    (*d).local_row = null_mut();
    png_free(png, row);
    result
}

const ENC_SRGB: c_int = 1;
const ENC_LINEAR: c_int = 2;
const ENC_FILE: c_int = 3;
const ENC_LINEAR8: c_int = 4;

unsafe fn gamma_not_srgb(gamma: i32) -> bool {
    (1000..=10000000).contains(&gamma) && png_gamma_significant((gamma * 11 + 2) / 5) != 0
}

unsafe fn file_encoding(d: *mut Display) -> c_int {
    if (*d).encoding == 0 {
        let png = (*(*(*d).image).opaque).png_ptr;
        let gamma = png_resolve_file_gamma(png);
        if gamma == 0 {
            png_error(png, c"internal: default gamma not set".as_ptr());
        }
        (*d).encoding = if png_gamma_significant(gamma) == 0 {
            ENC_LINEAR8
        } else if gamma_not_srgb(gamma) {
            (*d).gamma_to_linear = png_reciprocal(gamma);
            ENC_FILE
        } else {
            ENC_SRGB
        };
    }
    (*d).encoding
}

unsafe fn srgb_decode(value: u32) -> u32 {
    u32::from(*std::ptr::addr_of!(png_sRGB_table).cast::<u16>().add(value as usize))
}

unsafe fn srgb_encode_scaled(value: u32) -> u32 {
    let index = (value >> 15) as usize;
    let base = u32::from(*std::ptr::addr_of!(png_sRGB_base).cast::<u16>().add(index));
    let delta = u32::from(*std::ptr::addr_of!(png_sRGB_delta).cast::<u8>().add(index));
    ((base + (((value & 0x7fff) * delta) >> 12)) >> 8) & 255
}

unsafe fn decode_gamma(d: *mut Display, value: u32, encoding: c_int) -> u32 {
    let encoding = if encoding == ENC_FILE || encoding == 0 { file_encoding(d) } else { encoding };
    match encoding {
        ENC_FILE => png_gamma_16bit_correct(value * 257, (*d).gamma_to_linear).into(),
        ENC_SRGB => srgb_decode(value),
        ENC_LINEAR => value,
        ENC_LINEAR8 => value * 257,
        _ => png_error((*(*(*d).image).opaque).png_ptr, c"unexpected encoding (internal error)".as_ptr()),
    }
}

fn scale_to_byte(value: u32) -> u32 {
    (value * 255 + 32895) >> 16
}

unsafe fn cmap_compose(d: *mut Display, foreground: u32, alpha: u32, background: u32, encoding: c_int) -> u32 {
    let f = decode_gamma(d, foreground, ENC_FILE) * alpha + decode_gamma(d, background, encoding) * (255 - alpha);
    if encoding == ENC_LINEAR {
        let f = f * 257;
        (f.wrapping_add(f >> 16).wrapping_add(32768)) >> 16
    } else {
        srgb_encode_scaled(f)
    }
}

unsafe fn cmap_entry(d: *mut Display, index: u32, mut rgb: [u32; 3], mut alpha: u32, mut encoding: c_int) {
    let image = (*d).image;
    let format = (*image).format;
    let output = if format & LINEAR != 0 { ENC_LINEAR } else { ENC_SRGB };
    let gray = format & COLOR == 0 && (rgb[0] != rgb[1] || rgb[1] != rgb[2]);
    if index > 255 {
        png_error((*(*image).opaque).png_ptr, c"color-map index out of range".as_ptr());
    }
    if encoding == ENC_FILE {
        encoding = file_encoding(d);
    }
    if encoding == ENC_FILE {
        for component in &mut rgb {
            *component = png_gamma_16bit_correct(*component * 257, (*d).gamma_to_linear).into();
        }
        if gray || output == ENC_LINEAR {
            alpha *= 257;
            encoding = ENC_LINEAR;
        } else {
            for component in &mut rgb {
                *component = srgb_encode_scaled(*component * 255);
            }
            encoding = ENC_SRGB;
        }
    } else if encoding == ENC_LINEAR8 {
        for component in &mut rgb {
            *component *= 257;
        }
        alpha *= 257;
        encoding = ENC_LINEAR;
    } else if encoding == ENC_SRGB && (gray || output == ENC_LINEAR) {
        for component in &mut rgb {
            *component = srgb_decode(*component);
        }
        alpha *= 257;
        encoding = ENC_LINEAR;
    }
    if encoding == ENC_LINEAR {
        if gray {
            let mut y = 6968 * rgb[0] + 23434 * rgb[1] + 2366 * rgb[2];
            if output == ENC_LINEAR {
                y = (y + 16384) >> 15;
            } else {
                y = srgb_encode_scaled(((((y + 128) >> 8) * 255) + 64) >> 7);
                alpha = scale_to_byte(alpha);
                encoding = ENC_SRGB;
            }
            rgb = [y; 3];
        } else if output == ENC_SRGB {
            for component in &mut rgb {
                *component = srgb_encode_scaled(*component * 255);
            }
            alpha = scale_to_byte(alpha);
            encoding = ENC_SRGB;
        }
    }
    if encoding != output {
        png_error((*(*image).opaque).png_ptr, c"bad encoding (internal error)".as_ptr());
    }
    let channels = ((format & (COLOR | ALPHA)) + 1) as usize;
    let afirst = usize::from(format & (ALPHA | ALPHA_FIRST) == (ALPHA | ALPHA_FIRST));
    let mut samples = [0u32; 4];
    if format & ALPHA != 0 {
        samples[if afirst == 1 { 0 } else { channels - 1 }] = alpha;
    }
    if output == ENC_LINEAR && alpha < 65535 {
        for component in &mut rgb {
            *component = (*component * alpha + 32767) / 65535;
        }
    }
    if format & COLOR == 0 {
        samples[afirst] = rgb[1];
    } else {
        let bgr = if format & BGR != 0 { 2 } else { 0 };
        samples[afirst + bgr] = rgb[0];
        samples[afirst + 1] = rgb[1];
        samples[afirst + (2 ^ bgr)] = rgb[2];
    }
    for channel in 0..channels {
        let offset = index as usize * channels + channel;
        if output == ENC_LINEAR {
            (*d).colormap.cast::<u16>().add(offset).write_unaligned(samples[channel] as u16);
        } else {
            *(*d).colormap.add(offset) = samples[channel] as u8;
        }
    }
}

unsafe fn gray_colormap(d: *mut Display, encoding: c_int) -> u32 {
    for n in 0..256 {
        cmap_entry(d, n, [n; 3], 255, encoding);
    }
    256
}

unsafe fn ga_colormap(d: *mut Display, background: [u32; 3], output: c_int, preserve_alpha: bool) -> u32 {
    for n in 0..231 {
        cmap_entry(d, n, [(n * 256 + 115) / 231; 3], 255, ENC_SRGB);
    }
    if preserve_alpha {
        cmap_entry(d, 231, [255; 3], 0, ENC_SRGB);
    } else {
        cmap_entry(d, 231, background, if output == ENC_LINEAR { 65535 } else { 255 }, output);
    }
    let back_linear = if output == ENC_LINEAR {
        background
    } else {
        [srgb_decode(background[0]), srgb_decode(background[1]), srgb_decode(background[2])]
    };
    let mut n = 232;
    for a in 1..5 {
        let alpha = a * 51;
        for g in 0..6 {
            let gray = g * 51;
            if preserve_alpha {
                cmap_entry(d, n, [gray; 3], alpha, ENC_SRGB);
            } else {
                let fg = srgb_decode(gray) * alpha;
                let rgb = back_linear.map(|component| srgb_encode_scaled(fg + (255 - alpha) * component));
                cmap_entry(d, n, rgb, 255, ENC_SRGB);
            }
            n += 1;
        }
    }
    n
}

unsafe fn rgb_colormap(d: *mut Display) -> u32 {
    let mut n = 0;
    for r in 0..6 {
        for g in 0..6 {
            for b in 0..6 {
                cmap_entry(d, n, [r * 51, g * 51, b * 51], 255, ENC_SRGB);
                n += 1;
            }
        }
    }
    n
}

fn cmap_quantize(value: u32) -> u32 {
    (value * 5 + 130) >> 8
}

fn cmap_rgb_index(rgb: [u32; 3]) -> u32 {
    36 * cmap_quantize(rgb[0]) + 6 * cmap_quantize(rgb[1]) + cmap_quantize(rgb[2])
}

unsafe fn require_entries(d: *mut Display, count: u32, message: &CStr) {
    let image = (*d).image;
    if count > (*image).colormap_entries {
        png_error((*(*image).opaque).png_ptr, message.as_ptr());
    }
}

unsafe fn set_gray_background(png: P, value: u32) {
    png_set_background_fixed(png, &Color16::gray(value), 1, 0, 0);
}

unsafe extern "C-unwind" fn image_read_colormap(arg: V) -> c_int {
    let d = arg.cast::<Display>();
    let image = (*d).image;
    let png = (*(*image).opaque).png_ptr;
    let format = (*image).format;
    let color = p!(png, color);
    let bit_depth = p!(png, depth);
    let have_alpha = color & 4 != 0 || p!(png, num_trans) > 0;
    let preserve_alpha = format & ALPHA != 0;
    let output = if format & LINEAR != 0 { ENC_LINEAR } else { ENC_SRGB };
    let opaque = if output == ENC_LINEAR { 65535 } else { 255 };
    let back = if have_alpha && !preserve_alpha {
        if output == ENC_LINEAR {
            [0; 3]
        } else {
            let bg = (*d).background;
            if bg.is_null() {
                png_error(png, c"background color must be supplied to remove alpha/transparency".as_ptr());
            }
            if format & COLOR != 0 {
                [(*bg).red.into(), (*bg).green.into(), (*bg).blue.into()]
            } else {
                [(*bg).green.into(); 3]
            }
        }
    } else {
        [opaque; 3]
    };
    let gray_back = back[0] == back[1] && back[1] == back[2];
    p!(png, default_gamma) = if bit_depth == 16 && (*image).flags & 4 == 0 { 100000 } else { 45455 };
    let mut entries;
    let mut processing = 0;
    let mut encoding = ENC_SRGB;
    let mut background_index = 256;
    let mut expand_trns = false;
    match color {
        0 if bit_depth <= 8 => {
            entries = 1 << bit_depth;
            require_entries(d, entries, c"gray[8] color-map: too few entries");
            let transparent = if p!(png, num_trans) > 0 { p!(png, trans_gray).into() } else { 256 };
            let step = 255 / (entries - 1);
            for n in 0..entries {
                if n != transparent {
                    cmap_entry(d, n, [n * step; 3], 255, ENC_FILE);
                } else {
                    cmap_entry(d, n, back, if preserve_alpha { 0 } else { opaque }, output);
                }
            }
            encoding = ENC_FILE;
            if bit_depth < 8 {
                png_set_packing(png);
            }
        }
        0 => {
            require_entries(d, 256, c"gray[16] color-map: too few entries");
            entries = gray_colormap(d, ENC_SRGB);
            if p!(png, num_trans) > 0 {
                if !preserve_alpha && gray_back {
                    let mut gray = back[1];
                    if output == ENC_LINEAR {
                        gray = srgb_encode_scaled(gray * 255);
                        cmap_entry(d, gray, back, 65535, ENC_LINEAR);
                    }
                    set_gray_background(png, gray);
                } else {
                    expand_trns = true;
                    processing = 2;
                    background_index = 254;
                    cmap_entry(d, 254, back, if preserve_alpha { 0 } else { opaque }, output);
                }
            }
        }
        4 => {
            if preserve_alpha {
                require_entries(d, 256, c"gray+alpha color-map: too few entries");
                entries = ga_colormap(d, back, output, true);
                processing = 1;
                background_index = 231;
            } else if format & COLOR == 0 || gray_back {
                require_entries(d, 256, c"gray-alpha color-map: too few entries");
                entries = gray_colormap(d, ENC_SRGB);
                let mut gray = back[1];
                if output == ENC_LINEAR {
                    gray = srgb_encode_scaled(gray * 255);
                    cmap_entry(d, gray, back, 65535, ENC_LINEAR);
                }
                set_gray_background(png, gray);
            } else {
                require_entries(d, 256, c"ga-alpha color-map: too few entries");
                entries = ga_colormap(d, back, output, false);
                processing = 1;
                background_index = 231;
            }
        }
        2 | 6 if format & COLOR == 0 => {
            png_set_rgb_to_gray_fixed(png, 1, -1, -1);
            if have_alpha && preserve_alpha {
                expand_trns = true;
                require_entries(d, 256, c"rgb[ga] color-map: too few entries");
                entries = ga_colormap(d, back, output, true);
                processing = 1;
                background_index = 231;
            } else {
                let gamma = png_resolve_file_gamma(png);
                require_entries(d, 256, c"rgb[gray] color-map: too few entries");
                if have_alpha && gamma_not_srgb(gamma) {
                    encoding = ENC_FILE;
                }
                entries = gray_colormap(d, encoding);
                if have_alpha {
                    let mut gray = back[1];
                    if encoding == ENC_FILE {
                        if output == ENC_SRGB {
                            gray = srgb_decode(gray);
                        }
                        gray = scale_to_byte(png_gamma_16bit_correct(gray, gamma).into());
                        cmap_entry(d, gray, [back[1]; 3], 0, output);
                    } else if output == ENC_LINEAR {
                        gray = srgb_encode_scaled(gray * 255);
                        cmap_entry(d, gray, [back[1]; 3], 0, ENC_LINEAR);
                    }
                    expand_trns = true;
                    set_gray_background(png, gray);
                }
            }
        }
        2 | 6 => {
            if !have_alpha {
                require_entries(d, 216, c"rgb color-map: too few entries");
                entries = rgb_colormap(d);
                processing = 3;
            } else {
                require_entries(d, 244, if preserve_alpha {
                    c"rgb+alpha color-map: too few entries"
                } else {
                    c"rgb-alpha color-map: too few entries"
                });
                entries = rgb_colormap(d);
                let mut add_alpha_entries = preserve_alpha;
                if preserve_alpha {
                    cmap_entry(d, entries, [255; 3], 0, ENC_SRGB);
                } else {
                    cmap_entry(d, entries, back, 0, output);
                    let srgb_back = if output == ENC_LINEAR {
                        back.map(|v| srgb_encode_scaled(v * 255))
                    } else {
                        back
                    };
                    let closest = cmap_rgb_index(srgb_back) as usize;
                    let sample_size = ((format & (COLOR | ALPHA)) + 1) as usize
                        * if output == ENC_LINEAR { 2 } else { 1 };
                    let cmap = (*d).colormap;
                    for n in 0..sample_size {
                        if *cmap.add(sample_size * entries as usize + n) != *cmap.add(sample_size * closest + n) {
                            add_alpha_entries = true;
                            break;
                        }
                    }
                }
                if add_alpha_entries {
                    background_index = entries;
                    entries += 1;
                    for r in [0, 127, 255] {
                        for g in [0, 127, 255] {
                            for b in [0, 127, 255] {
                                if preserve_alpha {
                                    cmap_entry(d, entries, [r, g, b], 128, ENC_SRGB);
                                } else {
                                    let rgb = [r, g, b].map(|v| {
                                        if output == ENC_LINEAR {
                                            let f = srgb_decode(v) * 128;
                                            let n = f * 257;
                                            n.wrapping_add(n >> 16).wrapping_add(32768) >> 16
                                        } else {
                                            srgb_encode_scaled(srgb_decode(v) * 128)
                                        }
                                    });
                                    let mut composed = rgb;
                                    for c in 0..3 {
                                        let f = srgb_decode([r, g, b][c]) * 128 + decode_gamma(d, back[c], output) * 127;
                                        composed[c] = if output == ENC_LINEAR {
                                            let n = f * 257;
                                            n.wrapping_add(n >> 16).wrapping_add(32768) >> 16
                                        } else {
                                            srgb_encode_scaled(f)
                                        };
                                    }
                                    cmap_entry(d, entries, composed, 0, output);
                                }
                                entries += 1;
                            }
                        }
                    }
                    expand_trns = true;
                    processing = 4;
                } else {
                    png_set_background_fixed(png, &Color16::rgb(back[0], back[1], back[2]), 1, 0, 0);
                    processing = 3;
                }
            }
        }
        3 => {
            let trans = if p!(png, num_trans) > 0 { p!(png, trans_alpha) } else { null_mut() };
            let num_trans = if trans.is_null() { 0 } else { p!(png, num_trans) as u32 };
            let palette = p!(png, palette);
            encoding = ENC_FILE;
            entries = u32::from(p!(png, num_palette)).min(256);
            require_entries(d, entries, c"palette color-map: too few entries");
            for n in 0..entries {
                let alpha = if n < num_trans { u32::from(*trans.add(n as usize)) } else { 255 };
                let color = palette.add(n as usize);
                let rgb = [(*color).red.into(), (*color).green.into(), (*color).blue.into()];
                if !preserve_alpha && alpha < 255 {
                    if alpha == 0 {
                        cmap_entry(d, n, back, 0, output);
                    } else {
                        let composed = [
                            cmap_compose(d, rgb[0], alpha, back[0], output),
                            cmap_compose(d, rgb[1], alpha, back[1], output),
                            cmap_compose(d, rgb[2], alpha, back[2], output),
                        ];
                        cmap_entry(d, n, composed, if output == ENC_LINEAR { alpha * 257 } else { alpha }, output);
                    }
                } else {
                    cmap_entry(d, n, rgb, alpha, ENC_FILE);
                }
            }
            if bit_depth < 8 {
                png_set_packing(png);
            }
        }
        _ => png_error(png, c"invalid PNG color type".as_ptr()),
    }
    if expand_trns && p!(png, num_trans) > 0 && color & 4 == 0 {
        png_set_tRNS_to_alpha(png);
    }
    match encoding {
        ENC_SRGB => png_set_alpha_mode_fixed(png, 0, 220000),
        ENC_FILE => {},
        _ => png_error(png, c"bad data option (internal error)".as_ptr()),
    }
    // The row mapper consumes byte samples even when the colormap entries are 16-bit.
    if p!(png, depth) > 8 {
        png_set_scale_16(png);
    }
    if entries > 256 || entries > (*image).colormap_entries {
        png_error(png, c"color map overflow (BAD internal error)".as_ptr());
    }
    (*image).colormap_entries = entries;
    let expected = match processing {
        0 | 3 => 256,
        1 => 231,
        2 if background_index < entries => 254,
        2 => 256,
        4 => 216,
        _ => png_error(png, c"bad processing option (internal error)".as_ptr()),
    };
    if background_index != expected {
        png_error(png, c"bad background index (internal error)".as_ptr());
    }
    (*d).processing = processing;
    1
}

unsafe fn pass_layout(png: P, pass: usize) -> (u32, u32, u32, u32) {
    if p!(png, interlaced) == 0 {
        (0, 1, 0, 1)
    } else {
        (X_START[pass], X_STEP[pass], Y_START[pass], Y_STEP[pass])
    }
}

unsafe fn image_passes(png: P) -> usize {
    match p!(png, interlaced) {
        0 => 1,
        1 => 7,
        _ => png_error(png, c"unknown interlace type".as_ptr()),
    }
}

unsafe extern "C-unwind" fn image_read_and_map(arg: V) -> c_int {
    let d = arg.cast::<Display>();
    let image = (*d).image;
    let png = (*(*image).opaque).png_ptr;
    let width = (*image).width;
    let height = (*image).height;
    let processing = (*d).processing;
    for pass in 0..image_passes(png) {
        let (x0, dx, mut y, dy) = pass_layout(png, pass);
        if x0 >= width { continue; }
        while y < height {
            let mut input = (*d).local_row;
            let out = (*d).first_row.offset(y as isize * (*d).step);
            png_read_row(png, input, null_mut());
            let mut x = x0;
            while x < width {
                let value = match processing {
                    1 => {
                        let gray = u32::from(*input);
                        let alpha = u32::from(*input.add(1));
                        input = input.add(2);
                        if alpha > 229 {
                            (231 * gray + 128) >> 8
                        } else if alpha < 26 {
                            231
                        } else {
                            226 + 6 * cmap_quantize(alpha) + cmap_quantize(gray)
                        }
                    }
                    2 => {
                        let gray = *input;
                        let alpha = *input.add(1);
                        input = input.add(2);
                        if alpha == 0 { 254 } else if gray == 254 { 255 } else { gray.into() }
                    }
                    3 | 4 => {
                        let rgb = [(*input).into(), (*input.add(1)).into(), (*input.add(2)).into()];
                        if processing == 3 {
                            input = input.add(3);
                            cmap_rgb_index(rgb)
                        } else {
                            let alpha = *input.add(3);
                            input = input.add(4);
                            if alpha >= 196 {
                                cmap_rgb_index(rgb)
                            } else if alpha < 64 {
                                216
                            } else {
                                let q = rgb.map(|v: u32| ((v >> 7) & 1) + ((v >> 6) & 1));
                                217 + 9 * q[0] + 3 * q[1] + q[2]
                            }
                        }
                    }
                    _ => break,
                };
                *out.add(x as usize) = value as u8;
                x += dx;
            }
            y += dy;
        }
    }
    1
}

unsafe extern "C-unwind" fn image_read_colormapped(arg: V) -> c_int {
    let d = arg.cast::<Display>();
    let image = (*d).image;
    let control = (*image).opaque;
    let png = (*control).png_ptr;
    let info = (*control).info_ptr;
    skip_unused_chunks(png);
    let passes = if (*d).processing == 0 { png_set_interlace_handling(png) } else { 0 };
    png_read_update_info(png, info);
    let color = i!(info, color);
    let gamma = p!(png, screen_gamma) == 220000;
    let count = (*image).colormap_entries;
    let valid = i!(info, depth) == 8 && match (*d).processing {
        0 => color == 3 || color == 0,
        1 | 2 => color == 4 && gamma && count == 256,
        3 => color == 2 && gamma && count == 216,
        4 => color == 6 && gamma && count == 244,
        _ => false,
    };
    if !valid {
        png_error(png, c"bad color-map processing (internal error)".as_ptr());
    }
    display_rows(d, 1);
    if passes == 0 {
        with_local_row(d, image_read_and_map)
    } else {
        read_display_rows(d, png, passes);
        1
    }
}

unsafe extern "C-unwind" fn image_read_direct_scaled(arg: V) -> c_int {
    let d = arg.cast::<Display>();
    let image = (*d).image;
    let control = (*image).opaque;
    let png = (*control).png_ptr;
    let count = png_get_rowbytes(png, (*control).info_ptr);
    for _ in 0..image_passes(png) {
        for y in 0..(*image).height {
            png_read_row(png, (*d).local_row, null_mut());
            copy_nonoverlapping((*d).local_row, (*d).first_row.offset(y as isize * (*d).step), count);
        }
    }
    1
}

unsafe extern "C-unwind" fn image_read_composite(arg: V) -> c_int {
    let d = arg.cast::<Display>();
    let image = (*d).image;
    let png = (*(*image).opaque).png_ptr;
    let channels = if (*image).format & COLOR != 0 { 3 } else { 1 };
    let optimize = p!(png, flags) & 0x2000 != 0;
    for pass in 0..image_passes(png) {
        let (x0, dx, mut y, dy) = pass_layout(png, pass);
        if x0 >= (*image).width { continue; }
        while y < (*image).height {
            let mut input = (*d).local_row;
            let out = (*d).first_row.offset(y as isize * (*d).step);
            png_read_row(png, input, null_mut());
            let mut x = x0;
            while x < (*image).width {
                let alpha = u32::from(*input.add(channels));
                if alpha != 0 {
                    let dest = out.add(x as usize * channels);
                    for c in 0..channels {
                        let mut component = u32::from(*input.add(c));
                        if alpha < 255 {
                            let background = u32::from(*dest.add(c));
                            component = if optimize {
                                let linear = component * (257 * 255) + (255 - alpha) * srgb_decode(background);
                                srgb_encode_scaled(linear.min(255 * 65535))
                            } else {
                                (component + ((255 - alpha) * background + 127) / 255).min(255)
                            };
                        }
                        *dest.add(c) = component as u8;
                    }
                }
                input = input.add(channels + 1);
                x += dx;
            }
            y += dy;
        }
    }
    1
}

unsafe extern "C-unwind" fn image_read_background(arg: V) -> c_int {
    let d = arg.cast::<Display>();
    let image = (*d).image;
    let control = (*image).opaque;
    let png = (*control).png_ptr;
    let info = (*control).info_ptr;
    let format = (*image).format;
    if p!(png, transforms) & 0x600000 == 0 {
        png_error(png, c"lost rgb to gray".as_ptr());
    }
    if p!(png, transforms) & 0x80 != 0 {
        png_error(png, c"unexpected compose".as_ptr());
    }
    if png_get_channels(png, info) != 2 {
        png_error(png, c"lost/gained channels".as_ptr());
    }
    if format & LINEAR == 0 && format & ALPHA != 0 {
        png_error(png, c"unexpected 8-bit transformation".as_ptr());
    }
    let passes = image_passes(png);
    let depth = i!(info, depth);
    if depth != 8 && depth != 16 {
        png_error(png, c"unexpected bit depth".as_ptr());
    }
    let preserve = format & ALPHA != 0;
    let afirst = usize::from(preserve && format & ALPHA_FIRST != 0);
    let background = (*d).background;
    for pass in 0..passes {
        let (x0, dx, mut y, dy) = pass_layout(png, pass);
        if x0 >= (*image).width { continue; }
        while y < (*image).height {
            let mut input = (*d).local_row;
            let out = (*d).first_row.offset(y as isize * (*d).step);
            png_read_row(png, input, null_mut());
            let mut x = x0;
            while x < (*image).width {
                if depth == 8 {
                    let dest = out.add(x as usize);
                    let alpha = u32::from(*input.add(1));
                    if alpha > 0 {
                        let mut component = u32::from(*input);
                        if alpha < 255 {
                            let bg = if background.is_null() { *dest } else { (*background).green };
                            component = srgb_encode_scaled(srgb_decode(component) * alpha
                                + srgb_decode(bg.into()) * (255 - alpha));
                        }
                        *dest = component as u8;
                    } else if !background.is_null() {
                        *dest = (*background).green;
                    }
                    input = input.add(2);
                } else {
                    let dest = out.cast::<u16>().add(x as usize * (1 + usize::from(preserve)));
                    let sample = input.cast::<u16>();
                    let component = u32::from(sample.read_unaligned());
                    let alpha = sample.add(1).read_unaligned();
                    let component = (component * u32::from(alpha) + 32767) / 65535;
                    dest.add(afirst).write_unaligned(component as u16);
                    if preserve {
                        dest.add(1 ^ afirst).write_unaligned(alpha);
                    }
                    input = input.add(4);
                }
                x += dx;
            }
            y += dy;
        }
    }
    1
}

unsafe extern "C-unwind" fn image_read_direct(arg: V) -> c_int {
    let d = arg.cast::<Display>();
    let image = (*d).image;
    let control = (*image).opaque;
    let png = (*control).png_ptr;
    let info = (*control).info_ptr;
    let mut format = (*image).format;
    let linear = format & LINEAR != 0;
    let mut local_compose = false;
    let mut local_background = 0;
    let mut local_scale = false;
    png_set_expand(png);
    let base = image_format(png) & !COLORMAP;
    let mut change = format ^ base;
    if change & COLOR != 0 {
        if format & COLOR != 0 {
            png_set_gray_to_rgb(png);
        } else {
            if base & ALPHA != 0 {
                local_background = 1;
            }
            png_set_rgb_to_gray_fixed(png, 1, -1, -1);
        }
        change &= !COLOR;
    }
    let input_gamma = if base & LINEAR != 0 && (*image).flags & 4 == 0 { 100000 } else { -1 };
    png_set_alpha_mode_fixed(png, 0, input_gamma);

    let output_gamma = if linear { 100000 } else { -1 };
    let mut mode = if linear && base & ALPHA != 0 { 1 } else { 0 };
    if change & ASSOCIATED != 0 {
        mode = 2;
        change &= !ASSOCIATED;
    }
    if local_background != 0 {
        let mut gamma = 0;
        if png_muldiv(&mut gamma, output_gamma, png_resolve_file_gamma(png), 100000) != 0
            && png_gamma_significant(gamma) == 0
        {
            local_background = 0;
        } else if mode == 1 {
            local_background = 2;
            mode = 0;
        }
    }
    if change & LINEAR != 0 {
        if linear {
            png_set_expand_16(png);
        } else {
            png_set_scale_16(png);
            local_scale = p!(png, interlaced) != 0;
        }
        change &= !LINEAR;
    }
    if change & ALPHA != 0 {
        if base & ALPHA != 0 {
            if local_background != 0 {
                local_background = 2;
            } else if linear {
                png_set_strip_alpha(png);
            } else if !(*d).background.is_null() {
                let bg = (*d).background;
                let bg = Color16::rgb((*bg).red.into(), (*bg).green.into(), (*bg).blue.into());
                png_set_background_fixed(png, &bg, 1, 0, 0);
            } else {
                local_compose = true;
                mode = 2;
            }
        } else {
            let filler = if linear { 65535 } else { 255 };
            let position = if format & ALPHA_FIRST != 0 {
                change &= !ALPHA_FIRST;
                0
            } else {
                1
            };
            png_set_add_alpha(png, filler, position);
        }
        change &= !ALPHA;
    }
    png_set_alpha_mode_fixed(png, mode, output_gamma);
    if change & BGR != 0 {
        if format & COLOR != 0 {
            png_set_bgr(png);
        } else {
            format &= !BGR;
        }
        change &= !BGR;
    }
    if change & ALPHA_FIRST != 0 {
        if format & ALPHA != 0 {
            if local_background != 2 {
                png_set_swap_alpha(png);
            }
        } else {
            format &= !ALPHA_FIRST;
        }
        change &= !ALPHA_FIRST;
    }
    if linear && cfg!(target_endian = "little") {
        png_set_swap(png);
    }
    if change != 0 {
        png_error(png, c"png_read_image: unsupported transformation".as_ptr());
    }
    skip_unused_chunks(png);
    let passes = if !local_compose && local_background != 2 {
        png_set_interlace_handling(png)
    } else {
        0
    };
    png_read_update_info(png, info);
    let mut info_format = u32::from(i!(info, color) & 2);
    if i!(info, color) & 4 != 0 {
        if !local_compose && (local_background != 2 || format & ALPHA != 0) {
            info_format |= ALPHA;
        }
    } else if local_compose {
        png_error(png, c"png_image_read: alpha channel lost".as_ptr());
    }
    info_format |= format & ASSOCIATED;
    if i!(info, depth) == 16 {
        info_format |= LINEAR;
    }
    if p!(png, transforms) & 1 != 0 {
        info_format |= BGR;
    }
    if local_background == 2 {
        info_format |= format & ALPHA_FIRST;
    }
    if p!(png, transforms) & 0x20000 != 0 ||
        (p!(png, transforms) & 0x1000000 != 0 && p!(png, flags) & 0x80 == 0)
    {
        if local_background == 2 {
            png_error(png, c"unexpected alpha swap transformation".as_ptr());
        }
        info_format |= ALPHA_FIRST;
    }
    if info_format != format {
        png_error(png, c"png_read_image: invalid transformations".as_ptr());
    }

    display_rows(d, if linear { 2 } else { 1 });
    if local_compose {
        with_local_row(d, image_read_composite)
    } else if local_background == 2 {
        with_local_row(d, image_read_background)
    } else if local_scale {
        with_local_row(d, image_read_direct_scaled)
    } else {
        read_display_rows(d, png, passes);
        1
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_image_finish_read(
    image: *mut png_image, background: *const png_color, buffer: V, mut stride: i32, colormap: V,
) -> c_int {
    if image.is_null() { return 0; }
    if (*image).version != 1 {
        return png_image_error(image, c"png_image_finish_read: damaged PNG_IMAGE_VERSION".as_ptr());
    }
    let format = (*image).format;
    let mapped = format & COLORMAP != 0;
    let channels = if mapped { 1 } else { (format & (COLOR | ALPHA)) + 1 };
    if (*image).width > i32::MAX as u32 / channels {
        return png_image_error(image, c"png_image_finish_read: row_stride too large".as_ptr());
    }
    let min_stride = (*image).width * channels;
    if stride == 0 {
        stride = min_stride as i32;
    }
    let abs_stride = stride.unsigned_abs();
    if (*image).opaque.is_null() || buffer.is_null() || abs_stride < min_stride || abs_stride == 0 {
        return png_image_error(image, c"png_image_finish_read: invalid argument".as_ptr());
    }
    let bytes = if !mapped && format & LINEAR != 0 { 2 } else { 1 };
    if (*image).height > u32::MAX / bytes / abs_stride {
        return png_image_error(image, c"png_image_finish_read: image too large".as_ptr());
    }
    if mapped && ((*image).colormap_entries == 0 || colormap.is_null()) {
        return png_image_error(image, c"png_image_finish_read[color-map]: no color-map".as_ptr());
    }
    let mut display = Display {
        image,
        buffer: buffer.cast(),
        stride,
        colormap: colormap.cast(),
        background,
        local_row: null_mut(),
        first_row: null_mut(),
        step: 0,
        encoding: 0,
        gamma_to_linear: 0,
        processing: 0,
    };
    let arg = std::ptr::addr_of_mut!(display).cast();
    let result = if mapped {
        c_int::from(png_safe_execute(image, image_read_colormap, arg) != 0
            && png_safe_execute(image, image_read_colormapped, arg) != 0)
    } else {
        png_safe_execute(image, image_read_direct, arg)
    };
    png_image_free(image);
    result
}
