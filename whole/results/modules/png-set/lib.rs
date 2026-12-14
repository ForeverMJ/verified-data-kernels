#![crate_type = "cdylib"]
#![allow(non_snake_case, non_camel_case_types)]

use std::ffi::{c_char, c_int, c_void, CStr};
use std::mem::size_of;
use std::ptr::{self, addr_of_mut, null_mut};

#[cfg(not(all(target_pointer_width = "64", target_endian = "little")))]
compile_error!("This port requires the supplied 64-bit little-endian libpng ABI.");

#[repr(C)]
pub struct png_struct {
    _opaque: [u8; 0],
}

#[repr(C)]
pub struct png_info {
    _opaque: [u8; 0],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct png_color {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct png_color_16 {
    pub index: u8,
    pub red: u16,
    pub green: u16,
    pub blue: u16,
    pub gray: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct png_color_8 {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub gray: u8,
    pub alpha: u8,
}

#[repr(C)]
pub struct png_sPLT_entry {
    pub red: u16,
    pub green: u16,
    pub blue: u16,
    pub alpha: u16,
    pub frequency: u16,
}

#[repr(C)]
pub struct png_sPLT_t {
    pub name: *mut c_char,
    pub depth: u8,
    pub entries: *mut png_sPLT_entry,
    pub nentries: i32,
}

#[repr(C)]
pub struct png_text {
    pub compression: c_int,
    pub key: *mut c_char,
    pub text: *mut c_char,
    pub text_length: usize,
    pub itxt_length: usize,
    pub lang: *mut c_char,
    pub lang_key: *mut c_char,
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
pub struct png_unknown_chunk {
    pub name: [u8; 5],
    pub data: *mut u8,
    pub size: usize,
    pub location: u8,
}

pub type png_user_chunk_ptr =
    Option<unsafe extern "C" fn(*mut png_struct, *mut png_unknown_chunk) -> c_int>;

#[repr(C)]
struct PngXY([i32; 8]);

#[repr(C)]
struct PngXYZ([i32; 9]);

extern "C" {
    fn png_warning(p: *const png_struct, message: *const c_char);
    fn png_app_warning(p: *const png_struct, message: *const c_char);
    fn png_app_error(p: *const png_struct, message: *const c_char);
    fn png_benign_error(p: *const png_struct, message: *const c_char);
    fn png_error(p: *const png_struct, message: *const c_char) -> !;
    fn png_chunk_report(p: *const png_struct, message: *const c_char, level: c_int);
    fn png_warning_parameter(params: *mut c_char, number: c_int, value: *const c_char);
    fn png_warning_parameter_signed(
        params: *mut c_char,
        number: c_int,
        format: c_int,
        value: i32,
    );
    fn png_formatted_warning(p: *const png_struct, params: *mut c_char, format: *const c_char);
    fn png_malloc(p: *const png_struct, size: usize) -> *mut c_void;
    fn png_malloc_warn(p: *const png_struct, size: usize) -> *mut c_void;
    fn png_malloc_base(p: *const png_struct, size: usize) -> *mut c_void;
    fn png_calloc(p: *const png_struct, size: usize) -> *mut c_void;
    fn png_malloc_array(p: *const png_struct, count: c_int, size: usize) -> *mut c_void;
    fn png_realloc_array(
        p: *const png_struct,
        old: *const c_void,
        old_count: c_int,
        add_count: c_int,
        size: usize,
    ) -> *mut c_void;
    fn png_free(p: *const png_struct, allocation: *mut c_void);
    fn png_free_data(p: *const png_struct, i: *mut png_info, mask: u32, count: c_int);
    fn png_free_buffer_list(p: *mut png_struct, list: *mut *mut c_void);
    fn png_check_IHDR(
        p: *const png_struct,
        width: u32,
        height: u32,
        depth: c_int,
        color: c_int,
        interlace: c_int,
        compression: c_int,
        filter: c_int,
    );
    fn png_fixed(p: *const png_struct, value: f64, name: *const c_char) -> i32;
    fn png_fixed_ITU(p: *const png_struct, value: f64, name: *const c_char) -> u32;
    fn png_xy_from_XYZ(xy: *mut PngXY, xyz: *const PngXYZ) -> c_int;
    fn png_check_fp_string(string: *const c_char, len: usize) -> c_int;
    fn png_ascii_from_fp(
        p: *const png_struct,
        dst: *mut c_char,
        size: usize,
        value: f64,
        precision: c_uint,
    );
    fn png_ascii_from_fixed(p: *const png_struct, dst: *mut c_char, size: usize, value: i32);
    fn png_get_valid(p: *const png_struct, i: *const png_info, mask: u32) -> u32;
}

use std::ffi::c_uint;

const VALID: usize = 8;
const FREE_ME: usize = 252;
const MODE: usize = 300;
const READ_MODE: u32 = 0x8000;
const MAX_31: u32 = 0x7fff_ffff;

#[inline]
unsafe fn get<T: Copy>(base: *const impl Sized, offset: usize) -> T {
    base.cast::<u8>().add(offset).cast::<T>().read()
}

#[inline]
unsafe fn field<T>(base: *mut impl Sized, offset: usize) -> *mut T {
    base.cast::<u8>().add(offset).cast()
}

#[inline]
unsafe fn put<T>(base: *mut impl Sized, offset: usize, value: T) {
    field::<T>(base, offset).write(value);
}

#[inline]
fn missing(p: *const png_struct, i: *const png_info) -> bool {
    p.is_null() || i.is_null()
}

#[inline]
unsafe fn valid(i: *mut png_info, mask: u32) {
    put(i, VALID, get::<u32>(i, VALID) | mask);
}

#[inline]
unsafe fn owned(i: *mut png_info, mask: u32) {
    put(i, FREE_ME, get::<u32>(i, FREE_ME) | mask);
}

#[inline]
unsafe fn copy_bytes(dst: *mut u8, src: *const u8, len: usize) {
    if len != 0 {
        ptr::copy_nonoverlapping(src, dst, len);
    }
}

#[inline]
unsafe fn len(s: *const c_char) -> usize {
    CStr::from_ptr(s).to_bytes().len()
}

#[inline]
unsafe fn optional_len(s: *const c_char) -> usize {
    if s.is_null() { 0 } else { len(s) }
}

#[inline]
unsafe fn dup_warn(p: *const png_struct, src: *const c_char, bytes: usize) -> *mut c_char {
    let dst = png_malloc_warn(p, bytes).cast::<c_char>();
    if !dst.is_null() {
        copy_bytes(dst.cast(), src.cast(), bytes);
    }
    dst
}

#[inline]
unsafe fn write_string(dst: *mut c_char, src: *const c_char, length: usize) -> *mut c_char {
    copy_bytes(dst.cast(), src.cast(), length);
    dst.add(length).write(0);
    dst.add(length + 1)
}

#[no_mangle]
pub unsafe extern "C" fn png_permit_mng_features(p: *mut png_struct, features: u32) -> u32 {
    if p.is_null() {
        return 0;
    }
    let permitted = features & 0x05;
    put(p, 1008, permitted);
    permitted
}

#[no_mangle]
pub unsafe extern "C" fn png_set_IHDR(
    p: *const png_struct,
    i: *mut png_info,
    width: u32,
    height: u32,
    depth: c_int,
    color: c_int,
    interlace: c_int,
    compression: c_int,
    filter: c_int,
) {
    if missing(p, i) {
        return;
    }
    put(i, 0, width);
    put(i, 4, height);
    put(i, 36, depth as u8);
    put(i, 37, color as u8);
    put(i, 38, compression as u8);
    put(i, 39, filter as u8);
    put(i, 40, interlace as u8);
    png_check_IHDR(
        p, width, height, depth as u8 as c_int, color as u8 as c_int,
        interlace as u8 as c_int, compression as u8 as c_int, filter as u8 as c_int,
    );
    let color = get::<u8>(i, 37);
    let channels: u8 = (if color != 3 && color & 2 != 0 { 3 } else { 1 })
        + u8::from(color & 4 != 0);
    let pixel_depth = channels.wrapping_mul(get::<u8>(i, 36));
    let rowbytes = if pixel_depth >= 8 {
        width as usize * (usize::from(pixel_depth) >> 3)
    } else {
        (width as usize * usize::from(pixel_depth) + 7) >> 3
    };
    put(i, 41, channels);
    put(i, 42, pixel_depth);
    put(i, 16, rowbytes);
    put(i, 352, 1u32);
}

#[no_mangle]
pub unsafe extern "C" fn png_set_PLTE(
    p: *mut png_struct,
    i: *mut png_info,
    palette: *const png_color,
    count: c_int,
) {
    if missing(p, i) {
        return;
    }
    let indexed = get::<u8>(i, 37) == 3;
    let max_count = if indexed {
        1i32.checked_shl(u32::from(get::<u8>(i, 36))).unwrap_or(0)
    } else {
        256
    };
    if count < 0 || count > max_count || count > 256 {
        if indexed {
            png_error(p, c"Invalid palette length".as_ptr());
        }
        png_warning(p, c"Invalid palette length".as_ptr());
        return;
    }
    if (count > 0 && palette.is_null()) || (count == 0 && get::<u32>(p, 1008) & 1 == 0) {
        png_error(p, c"Invalid palette".as_ptr());
    }

    const PALETTE_BYTES: usize = 256 * size_of::<png_color>();
    let mut saved = [0u8; PALETTE_BYTES];
    let bytes = count as usize * size_of::<png_color>();
    copy_bytes(saved.as_mut_ptr(), palette.cast(), bytes);
    png_free_data(p, i, 0x1000, 0);
    png_free(p, get::<*mut c_void>(p, 600));
    put(p, 600, null_mut::<png_color>());
    let struct_palette = png_calloc(p, PALETTE_BYTES).cast::<png_color>();
    put(p, 600, struct_palette);
    let info_palette = png_calloc(p, PALETTE_BYTES).cast::<png_color>();
    put(i, 24, info_palette);
    put(i, 32, count as u16);
    put(p, 608, count as u16);
    copy_bytes(info_palette.cast(), saved.as_ptr(), bytes);
    copy_bytes(struct_palette.cast(), saved.as_ptr(), bytes);
    owned(i, 0x1000);
    valid(i, 0x0008);
}

#[no_mangle]
pub unsafe extern "C" fn png_set_acTL(
    p: *mut png_struct,
    i: *mut png_info,
    frames: u32,
    plays: u32,
) -> u32 {
    let message = if missing(p, i) {
        c"Ignoring call to png_set_acTL with NULL libpng object args"
    } else if frames == 0 {
        c"Ignoring attempt to set acTL with num_frames zero"
    } else if frames > MAX_31 {
        c"Ignoring attempt to set acTL with num_frames > 2^31-1"
    } else if plays > MAX_31 {
        c"Ignoring attempt to set acTL with num_plays > 2^31-1"
    } else {
        put(i, 352, frames);
        put(i, 356, plays);
        valid(i, 0x10_0000);
        return 1;
    };
    png_warning(p, message.as_ptr());
    0
}

#[no_mangle]
pub unsafe extern "C" fn png_set_bKGD(
    p: *const png_struct,
    i: *mut png_info,
    background: *const png_color_16,
) {
    if !missing(p, i) && !background.is_null() {
        ptr::copy(background, field::<png_color_16>(i, 162), 1);
        valid(i, 0x0020);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_benign_errors(p: *mut png_struct, allowed: c_int) {
    let flags = get::<u32>(p, 304);
    let flags = if allowed != 0 { flags | 0x70_0000 } else { flags & !0x70_0000 };
    put(p, 304, flags);
}

#[no_mangle]
pub unsafe extern "C" fn png_set_cHRM_fixed(
    p: *const png_struct, i: *mut png_info,
    wx: i32, wy: i32, rx: i32, ry: i32, gx: i32, gy: i32, bx: i32, by: i32,
) {
    if !missing(p, i) {
        put(i, 312, PngXY([rx, ry, gx, gy, bx, by, wx, wy]));
        valid(i, 0x0004);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_cHRM(
    p: *const png_struct, i: *mut png_info,
    wx: f64, wy: f64, rx: f64, ry: f64, gx: f64, gy: f64, bx: f64, by: f64,
) {
    png_set_cHRM_fixed(
        p, i,
        png_fixed(p, wx, c"cHRM White X".as_ptr()),
        png_fixed(p, wy, c"cHRM White Y".as_ptr()),
        png_fixed(p, rx, c"cHRM Red X".as_ptr()),
        png_fixed(p, ry, c"cHRM Red Y".as_ptr()),
        png_fixed(p, gx, c"cHRM Green X".as_ptr()),
        png_fixed(p, gy, c"cHRM Green Y".as_ptr()),
        png_fixed(p, bx, c"cHRM Blue X".as_ptr()),
        png_fixed(p, by, c"cHRM Blue Y".as_ptr()),
    );
}

#[no_mangle]
pub unsafe extern "C" fn png_set_cHRM_XYZ_fixed(
    p: *const png_struct, i: *mut png_info,
    rx: i32, ry: i32, rz: i32, gx: i32, gy: i32, gz: i32, bx: i32, by: i32, bz: i32,
) {
    if missing(p, i) {
        return;
    }
    let xyz = PngXYZ([rx, ry, rz, gx, gy, gz, bx, by, bz]);
    let mut xy = PngXY([0; 8]);
    if png_xy_from_XYZ(&mut xy, &xyz) == 0 {
        put(i, 312, xy);
        valid(i, 0x0004);
    } else {
        png_app_error(p, c"invalid cHRM XYZ".as_ptr());
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_cHRM_XYZ(
    p: *const png_struct, i: *mut png_info,
    rx: f64, ry: f64, rz: f64, gx: f64, gy: f64, gz: f64, bx: f64, by: f64, bz: f64,
) {
    png_set_cHRM_XYZ_fixed(
        p, i,
        png_fixed(p, rx, c"cHRM Red X".as_ptr()),
        png_fixed(p, ry, c"cHRM Red Y".as_ptr()),
        png_fixed(p, rz, c"cHRM Red Z".as_ptr()),
        png_fixed(p, gx, c"cHRM Green X".as_ptr()),
        png_fixed(p, gy, c"cHRM Green Y".as_ptr()),
        png_fixed(p, gz, c"cHRM Green Z".as_ptr()),
        png_fixed(p, bx, c"cHRM Blue X".as_ptr()),
        png_fixed(p, by, c"cHRM Blue Y".as_ptr()),
        png_fixed(p, bz, c"cHRM Blue Z".as_ptr()),
    );
}

#[no_mangle]
pub unsafe extern "C" fn png_set_cICP(
    p: *const png_struct, i: *mut png_info,
    primaries: u8, transfer: u8, matrix: u8, full_range: u8,
) {
    if missing(p, i) {
        return;
    }
    put(i, 52, [primaries, transfer, matrix, full_range]);
    if matrix != 0 {
        png_warning(p, c"Invalid cICP matrix coefficients".as_ptr());
        return;
    }
    valid(i, 0x2_0000);
}

#[no_mangle]
pub unsafe extern "C" fn png_set_cLLI_fixed(
    p: *const png_struct, i: *mut png_info, max_cll: u32, max_fall: u32,
) {
    if missing(p, i) {
        return;
    }
    if max_cll > MAX_31 || max_fall > MAX_31 {
        png_chunk_report(p, c"cLLI light level exceeds PNG limit".as_ptr(), 1);
        return;
    }
    put(i, 76, max_cll);
    put(i, 80, max_fall);
    valid(i, 0x4_0000);
}

#[no_mangle]
pub unsafe extern "C" fn png_set_cLLI(
    p: *const png_struct, i: *mut png_info, max_cll: f64, max_fall: f64,
) {
    png_set_cLLI_fixed(
        p, i,
        png_fixed_ITU(p, max_cll, c"png_set_cLLI(maxCLL)".as_ptr()),
        png_fixed_ITU(p, max_fall, c"png_set_cLLI(maxFALL)".as_ptr()),
    );
}

#[no_mangle]
pub unsafe extern "C" fn png_set_check_for_invalid_index(p: *mut png_struct, allowed: c_int) {
    put(p, 612, if allowed > 0 { 0i32 } else { -1i32 });
}

#[no_mangle]
pub unsafe extern "C" fn png_set_chunk_cache_max(p: *mut png_struct, limit: u32) {
    if !p.is_null() {
        put(p, 1124, limit);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_chunk_malloc_max(p: *mut png_struct, limit: usize) {
    if !p.is_null() {
        put(p, 1128, if limit == 0 { usize::MAX } else { limit });
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_compression_buffer_size(p: *mut png_struct, size: usize) {
    if p.is_null() {
        return;
    }
    if size == 0 || size > MAX_31 as usize {
        png_error(p, c"invalid compression buffer size".as_ptr());
    }
    if get::<u32>(p, MODE) & READ_MODE != 0 {
        put(p, 1192, size as u32);
        return;
    }
    if get::<u32>(p, 312) != 0 {
        png_warning(p, c"Compression buffer size cannot be changed because it is in use".as_ptr());
        return;
    }
    if size < 6 {
        png_warning(p, c"Compression buffer size cannot be reduced below 6".as_ptr());
        return;
    }
    if get::<u32>(p, 440) != size as u32 {
        png_free_buffer_list(p, field::<*mut c_void>(p, 432));
        put(p, 440, size as u32);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_eXIf_1(
    p: *const png_struct, i: *mut png_info, count: u32, exif: *mut u8,
) {
    if missing(p, i) || get::<u32>(p, MODE) & 0x4000 != 0 || exif.is_null() {
        return;
    }
    let data = png_malloc_warn(p, count as usize).cast::<u8>();
    if data.is_null() {
        png_warning(p, c"Insufficient memory for eXIf chunk data".as_ptr());
        return;
    }
    copy_bytes(data, exif, count as usize);
    png_free_data(p, i, 0x8000, 0);
    put(i, 196, count);
    put(i, 200, data);
    owned(i, 0x8000);
    valid(i, 0x1_0000);
}

#[no_mangle]
pub unsafe extern "C" fn png_set_first_frame_is_hidden(
    p: *mut png_struct, _i: *mut png_info, hidden: u8,
) -> u32 {
    if p.is_null() {
        return 0;
    }
    let flags = get::<u32>(p, 1016);
    put(p, 1016, (flags & !1) | u32::from(hidden != 0));
    1
}

#[no_mangle]
pub unsafe extern "C" fn png_set_gAMA_fixed(p: *const png_struct, i: *mut png_info, gamma: i32) {
    if !missing(p, i) {
        put(i, 344, gamma);
        valid(i, 0x0001);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_gAMA(p: *const png_struct, i: *mut png_info, gamma: f64) {
    png_set_gAMA_fixed(p, i, png_fixed(p, gamma, c"png_set_gAMA".as_ptr()));
}

#[no_mangle]
pub unsafe extern "C" fn png_set_hIST(p: *const png_struct, i: *mut png_info, hist: *const u16) {
    if missing(p, i) || hist.is_null() {
        return;
    }
    let count = usize::from(get::<u16>(i, 32));
    if count == 0 || count > 256 {
        png_warning(p, c"Invalid palette size, hIST allocation skipped".as_ptr());
        return;
    }
    let mut saved = [0u16; 256];
    ptr::copy_nonoverlapping(hist, saved.as_mut_ptr(), count);
    png_free_data(p, i, 0x0008, 0);
    let data = png_malloc_warn(p, size_of::<[u16; 256]>()).cast::<u16>();
    put(i, 208, data);
    if data.is_null() {
        png_warning(p, c"Insufficient memory for hIST chunk data".as_ptr());
        return;
    }
    ptr::copy_nonoverlapping(saved.as_ptr(), data, usize::from(get::<u16>(i, 32)));
    owned(i, 0x0008);
    valid(i, 0x0040);
}

#[no_mangle]
pub unsafe extern "C" fn png_set_iCCP(
    p: *const png_struct, i: *mut png_info, name: *const c_char,
    compression: c_int, profile: *const u8, profile_len: u32,
) {
    if missing(p, i) || name.is_null() || profile.is_null() {
        return;
    }
    if compression != 0 {
        png_app_error(p, c"Invalid iCCP compression method".as_ptr());
    }
    let name_copy = dup_warn(p, name, len(name) + 1);
    if name_copy.is_null() {
        png_benign_error(p, c"Insufficient memory to process iCCP chunk".as_ptr());
        return;
    }
    let profile_copy = png_malloc_warn(p, profile_len as usize).cast::<u8>();
    if profile_copy.is_null() {
        png_free(p, name_copy.cast());
        png_benign_error(p, c"Insufficient memory to process iCCP profile".as_ptr());
        return;
    }
    copy_bytes(profile_copy, profile, profile_len as usize);
    png_free_data(p, i, 0x0010, 0);
    put(i, 72, profile_len);
    put(i, 56, name_copy);
    put(i, 64, profile_copy);
    owned(i, 0x0010);
    valid(i, 0x1000);
}

#[no_mangle]
pub unsafe extern "C" fn png_set_invalid(p: *const png_struct, i: *mut png_info, mask: c_int) {
    if !missing(p, i) {
        put(i, VALID, get::<u32>(i, VALID) & !(mask as u32));
    }
}

const ANCILLARY_CHUNKS: &[u8] = b"acTL\0bKGD\0cHRM\0cICP\0cLLI\0eXIf\0fcTL\0fdAT\0gAMA\0hIST\0iCCP\0iTXt\0mDCV\0oFFs\0pCAL\0pHYs\0sBIT\0sCAL\0sPLT\0sTER\0sRGB\0tEXt\0tIME\0zTXt\0";

unsafe fn add_one_chunk(list: *mut u8, count: usize, name: *const u8, keep: u8) -> usize {
    for index in 0..count {
        let entry = list.add(5 * index);
        if entry.cast::<[u8; 4]>().read() == name.cast::<[u8; 4]>().read() {
            entry.add(4).write(keep);
            return count;
        }
    }
    if keep != 0 {
        let entry = list.add(5 * count);
        copy_bytes(entry, name, 4);
        entry.add(4).write(keep);
        count + 1
    } else {
        count
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_keep_unknown_chunks(
    p: *mut png_struct, keep: c_int, chunks: *const u8, count: c_int,
) {
    if p.is_null() {
        return;
    }
    if !(0..4).contains(&keep) {
        png_app_error(p, c"png_set_keep_unknown_chunks: invalid keep".as_ptr());
        return;
    }
    if count <= 0 {
        put(p, 984, keep);
        if count == 0 {
            return;
        }
    }
    let (chunks, count) = if count < 0 {
        (ANCILLARY_CHUNKS.as_ptr(), ANCILLARY_CHUNKS.len() / 5)
    } else if chunks.is_null() {
        png_app_error(p, c"png_set_keep_unknown_chunks: no chunk list".as_ptr());
        return;
    } else {
        (chunks, count as usize)
    };
    let old_list = get::<*mut u8>(p, 992);
    let mut old_count = if old_list.is_null() { 0 } else { get::<u32>(p, 988) as usize };
    if count + old_count > (u32::MAX / 5) as usize {
        png_app_error(p, c"png_set_keep_unknown_chunks: too many chunks".as_ptr());
        return;
    }
    let mut new_list = if keep != 0 {
        let list = png_malloc(p, 5 * (count + old_count)).cast::<u8>();
        copy_bytes(list, old_list, 5 * old_count);
        list
    } else if old_count != 0 {
        old_list
    } else {
        null_mut()
    };
    let mut remaining = 0;
    if !new_list.is_null() {
        for index in 0..count {
            old_count = add_one_chunk(new_list, old_count, chunks.add(5 * index), keep as u8);
        }
        for index in 0..old_count {
            let entry = new_list.add(5 * index);
            if entry.add(4).read() != 0 {
                if index != remaining {
                    copy_bytes(new_list.add(5 * remaining), entry, 5);
                }
                remaining += 1;
            }
        }
        if remaining == 0 {
            if old_list != new_list {
                png_free(p, new_list.cast());
            }
            new_list = null_mut();
        }
    }
    put(p, 988, remaining as u32);
    if old_list != new_list {
        if !old_list.is_null() {
            png_free(p, old_list.cast());
        }
        put(p, 992, new_list);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_mDCV_fixed(
    p: *const png_struct, i: *mut png_info,
    wx: i32, wy: i32, rx: i32, ry: i32, gx: i32, gy: i32, bx: i32, by: i32,
    max_dl: u32, min_dl: u32,
) {
    if missing(p, i) {
        return;
    }
    let mut scaled = [0u16; 8];
    for (out, input) in scaled.iter_mut().zip([rx, ry, gx, gy, bx, by, wx, wy]) {
        let value = input / 2;
        if !(0..=65535).contains(&value) {
            png_chunk_report(p, c"mDCV chromaticities outside representable range".as_ptr(), 1);
            return;
        }
        *out = value as u16;
    }
    if max_dl > MAX_31 || min_dl > MAX_31 {
        png_chunk_report(p, c"mDCV display light level exceeds PNG limit".as_ptr(), 1);
        return;
    }
    put(i, 84, scaled);
    put(i, 100, max_dl);
    put(i, 104, min_dl);
    valid(i, 0x8_0000);
}

#[no_mangle]
pub unsafe extern "C" fn png_set_mDCV(
    p: *const png_struct, i: *mut png_info,
    wx: f64, wy: f64, rx: f64, ry: f64, gx: f64, gy: f64, bx: f64, by: f64,
    max_dl: f64, min_dl: f64,
) {
    png_set_mDCV_fixed(
        p, i,
        png_fixed(p, wx, c"png_set_mDCV(white(x))".as_ptr()),
        png_fixed(p, wy, c"png_set_mDCV(white(y))".as_ptr()),
        png_fixed(p, rx, c"png_set_mDCV(red(x))".as_ptr()),
        png_fixed(p, ry, c"png_set_mDCV(red(y))".as_ptr()),
        png_fixed(p, gx, c"png_set_mDCV(green(x))".as_ptr()),
        png_fixed(p, gy, c"png_set_mDCV(green(y))".as_ptr()),
        png_fixed(p, bx, c"png_set_mDCV(blue(x))".as_ptr()),
        png_fixed(p, by, c"png_set_mDCV(blue(y))".as_ptr()),
        png_fixed_ITU(p, max_dl, c"png_set_mDCV(maxDL)".as_ptr()),
        png_fixed_ITU(p, min_dl, c"png_set_mDCV(minDL)".as_ptr()),
    );
}

#[no_mangle]
pub unsafe extern "C" fn png_ensure_fcTL_is_valid(
    p: *mut png_struct, width: u32, height: u32, x: u32, y: u32,
    _delay_num: u16, _delay_den: u16, dispose: u8, blend: u8,
) {
    if width == 0 || width > MAX_31 {
        png_error(p, c"Invalid frame width in fcTL".as_ptr());
    }
    if height == 0 || height > MAX_31 {
        png_error(p, c"Invalid frame height in fcTL".as_ptr());
    }
    if x > MAX_31 || y > MAX_31 {
        png_error(p, c"Invalid frame offset in fcTL".as_ptr());
    }
    if width + x > get::<u32>(p, 1024) || height + y > get::<u32>(p, 1028) {
        png_error(p, c"Oversized frame in fcTL".as_ptr());
    }
    if dispose > 2 {
        png_error(p, c"Invalid dispose_op in fcTL".as_ptr());
    }
    if blend > 1 {
        png_error(p, c"Invalid blend_op in fcTL".as_ptr());
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_next_frame_fcTL(
    p: *mut png_struct, i: *mut png_info, width: u32, height: u32, x: u32, y: u32,
    delay_num: u16, delay_den: u16, dispose: u8, mut blend: u8,
) -> u32 {
    if missing(p, i) {
        png_warning(p, c"Ignoring call to png_set_fcTL with NULL libpng object args".as_ptr());
        return 0;
    }
    png_ensure_fcTL_is_valid(p, width, height, x, y, delay_num, delay_den, dispose, blend);
    if blend == 1 && get::<u8>(p, 623) & 4 == 0 && png_get_valid(p, i, 0x0010) == 0 {
        png_warning(p, c"Ignoring wasteful fcTL BLEND_OP_OVER in opaque images".as_ptr());
        blend = 0;
    }
    put(i, 360, [width, height, x, y]);
    put(i, 376, [delay_num, delay_den]);
    put(i, 380, [dispose, blend]);
    valid(i, 0x20_0000);
    1
}

#[no_mangle]
pub unsafe extern "C" fn png_set_oFFs(
    p: *const png_struct, i: *mut png_info, x: i32, y: i32, unit: c_int,
) {
    if !missing(p, i) {
        put(i, 172, x);
        put(i, 176, y);
        put(i, 180, unit as u8);
        valid(i, 0x0100);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_pCAL(
    p: *const png_struct, i: *mut png_info, purpose: *const c_char,
    x0: i32, x1: i32, kind: c_int, nparams: c_int,
    units: *const c_char, params: *mut *mut c_char,
) {
    if missing(p, i) || purpose.is_null() || units.is_null() || (nparams > 0 && params.is_null()) {
        return;
    }
    let purpose_bytes = len(purpose) + 1;
    if !(0..=3).contains(&kind) {
        png_chunk_report(p, c"Invalid pCAL equation type".as_ptr(), 1);
        return;
    }
    if !(0..=255).contains(&nparams) {
        png_chunk_report(p, c"Invalid pCAL parameter count".as_ptr(), 1);
        return;
    }
    let count = nparams as usize;
    for index in 0..count {
        let value = params.add(index).read();
        if value.is_null() || png_check_fp_string(value, len(value)) == 0 {
            png_chunk_report(p, c"Invalid format for pCAL parameter".as_ptr(), 1);
            return;
        }
    }

    let purpose_dst = png_malloc_warn(p, purpose_bytes).cast::<c_char>();
    put(i, 216, purpose_dst);
    if purpose_dst.is_null() {
        png_chunk_report(p, c"Insufficient memory for pCAL purpose".as_ptr(), 1);
        return;
    }
    copy_bytes(purpose_dst.cast(), purpose.cast(), purpose_bytes);
    owned(i, 0x0080);
    put(i, 224, x0);
    put(i, 228, x1);
    put(i, 248, kind as u8);
    put(i, 249, nparams as u8);

    let units_bytes = len(units) + 1;
    let units_dst = png_malloc_warn(p, units_bytes).cast::<c_char>();
    put(i, 232, units_dst);
    if units_dst.is_null() {
        png_warning(p, c"Insufficient memory for pCAL units".as_ptr());
        return;
    }
    copy_bytes(units_dst.cast(), units.cast(), units_bytes);

    let dst = png_malloc_warn(p, (count + 1) * size_of::<*mut c_char>()).cast::<*mut c_char>();
    put(i, 240, dst);
    if dst.is_null() {
        png_warning(p, c"Insufficient memory for pCAL params".as_ptr());
        return;
    }
    ptr::write_bytes(dst, 0, count + 1);
    for index in 0..count {
        let value = params.add(index).read();
        let bytes = len(value) + 1;
        let value_dst = png_malloc_warn(p, bytes).cast::<c_char>();
        dst.add(index).write(value_dst);
        if value_dst.is_null() {
            png_warning(p, c"Insufficient memory for pCAL parameter".as_ptr());
            return;
        }
        copy_bytes(value_dst.cast(), value.cast(), bytes);
    }
    valid(i, 0x0400);
}

#[no_mangle]
pub unsafe extern "C" fn png_set_pHYs(
    p: *const png_struct, i: *mut png_info, x: u32, y: u32, unit: c_int,
) {
    if !missing(p, i) {
        put(i, 184, x);
        put(i, 188, y);
        put(i, 192, unit as u8);
        valid(i, 0x0080);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_read_user_chunk_fn(
    p: *mut png_struct, user: *mut c_void, callback: png_user_chunk_ptr,
) {
    if !p.is_null() {
        put(p, 976, callback);
        put(p, 968, user);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_rows(
    p: *const png_struct, i: *mut png_info, rows: *mut *mut u8,
) {
    if missing(p, i) {
        return;
    }
    let old = get::<*mut *mut u8>(i, 304);
    if !old.is_null() && old != rows {
        png_free_data(p, i, 0x0040, 0);
    }
    put(i, 304, rows);
    if !rows.is_null() {
        valid(i, 0x8000);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_sBIT(p: *const png_struct, i: *mut png_info, bits: *const png_color_8) {
    if !missing(p, i) && !bits.is_null() {
        put(i, 136, bits.read());
        valid(i, 0x0002);
    }
}

unsafe fn scal_len(p: *const png_struct, value: *const c_char, error: &CStr) -> usize {
    if value.is_null() {
        png_error(p, error.as_ptr());
    }
    let length = len(value);
    if length == 0 || value.read() == b'-' as c_char || png_check_fp_string(value, length) == 0 {
        png_error(p, error.as_ptr());
    }
    length
}

#[no_mangle]
pub unsafe extern "C" fn png_set_sCAL_s(
    p: *const png_struct, i: *mut png_info, unit: c_int,
    width: *const c_char, height: *const c_char,
) {
    if missing(p, i) {
        return;
    }
    if unit != 1 && unit != 2 {
        png_error(p, c"Invalid sCAL unit".as_ptr());
    }
    let width_bytes = scal_len(p, width, c"Invalid sCAL width") + 1;
    let height_bytes = scal_len(p, height, c"Invalid sCAL height") + 1;
    put(i, 284, unit as u8);

    let width_dst = png_malloc_warn(p, width_bytes).cast::<c_char>();
    put(i, 288, width_dst);
    let alloc_error = c"Memory allocation failed while processing sCAL";
    if width_dst.is_null() {
        png_warning(p, alloc_error.as_ptr());
        return;
    }
    copy_bytes(width_dst.cast(), width.cast(), width_bytes);
    let height_dst = png_malloc_warn(p, height_bytes).cast::<c_char>();
    put(i, 296, height_dst);
    if height_dst.is_null() {
        png_free(p, width_dst.cast());
        put(i, 288, null_mut::<c_char>());
        png_warning(p, alloc_error.as_ptr());
        return;
    }
    copy_bytes(height_dst.cast(), height.cast(), height_bytes);
    owned(i, 0x0100);
    valid(i, 0x4000);
}

#[no_mangle]
pub unsafe extern "C" fn png_set_sCAL(
    p: *const png_struct, i: *mut png_info, unit: c_int, width: f64, height: f64,
) {
    if width <= 0.0 {
        png_warning(p, c"Invalid sCAL width ignored".as_ptr());
    } else if height <= 0.0 {
        png_warning(p, c"Invalid sCAL height ignored".as_ptr());
    } else {
        let mut sw = [0 as c_char; 18];
        let mut sh = [0 as c_char; 18];
        png_ascii_from_fp(p, sw.as_mut_ptr(), sw.len(), width, 5);
        png_ascii_from_fp(p, sh.as_mut_ptr(), sh.len(), height, 5);
        png_set_sCAL_s(p, i, unit, sw.as_ptr(), sh.as_ptr());
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_sCAL_fixed(
    p: *const png_struct, i: *mut png_info, unit: c_int, width: i32, height: i32,
) {
    if width <= 0 {
        png_warning(p, c"Invalid sCAL width ignored".as_ptr());
    } else if height <= 0 {
        png_warning(p, c"Invalid sCAL height ignored".as_ptr());
    } else {
        let mut sw = [0 as c_char; 18];
        let mut sh = [0 as c_char; 18];
        png_ascii_from_fixed(p, sw.as_mut_ptr(), sw.len(), width);
        png_ascii_from_fixed(p, sh.as_mut_ptr(), sh.len(), height);
        png_set_sCAL_s(p, i, unit, sw.as_ptr(), sh.as_ptr());
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_sPLT(
    p: *const png_struct, i: *mut png_info, mut entries: *const png_sPLT_t, mut count: c_int,
) {
    if missing(p, i) || count <= 0 || entries.is_null() {
        return;
    }
    let old = get::<*mut png_sPLT_t>(i, 272);
    let old_count = get::<c_int>(i, 280);
    let array = png_realloc_array(p, old.cast(), old_count, count, size_of::<png_sPLT_t>())
        .cast::<png_sPLT_t>();
    if array.is_null() {
        png_chunk_report(p, c"too many sPLT chunks".as_ptr(), 1);
        return;
    }
    put(i, 272, array);
    owned(i, 0x0020);
    let mut dst = array.add(old_count as usize);
    while count > 0 {
        let name = (*entries).name;
        let samples = (*entries).entries;
        if name.is_null() || samples.is_null() {
            png_app_error(p, c"png_set_sPLT: invalid sPLT".as_ptr());
            // Upstream decrements the loop count without advancing the source here.
            count -= 1;
            continue;
        }

        addr_of_mut!((*dst).depth).write((*entries).depth);
        let bytes = len(name) + 1;
        let name_dst = png_malloc_base(p, bytes).cast::<c_char>();
        addr_of_mut!((*dst).name).write(name_dst);
        if name_dst.is_null() {
            break;
        }
        copy_bytes(name_dst.cast(), name.cast(), bytes);

        let sample_count = (*entries).nentries;
        let sample_dst = png_malloc_array(p, sample_count, size_of::<png_sPLT_entry>())
            .cast::<png_sPLT_entry>();
        addr_of_mut!((*dst).entries).write(sample_dst);
        if sample_dst.is_null() {
            png_free(p, name_dst.cast());
            addr_of_mut!((*dst).name).write(null_mut());
            break;
        }
        addr_of_mut!((*dst).nentries).write(sample_count);
        copy_bytes(
            sample_dst.cast(), samples.cast(), sample_count as usize * size_of::<png_sPLT_entry>(),
        );
        valid(i, 0x2000);
        put(i, 280, get::<c_int>(i, 280) + 1);
        dst = dst.add(1);
        entries = entries.add(1);
        count -= 1;
    }
    png_free(p, old.cast());
    if count > 0 {
        png_chunk_report(p, c"sPLT out of memory".as_ptr(), 1);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_sRGB(p: *const png_struct, i: *mut png_info, intent: c_int) {
    if !missing(p, i) {
        put(i, 348, intent);
        valid(i, 0x0800);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_sRGB_gAMA_and_cHRM(
    p: *const png_struct, i: *mut png_info, intent: c_int,
) {
    if !missing(p, i) {
        png_set_sRGB(p, i, intent);
        png_set_gAMA_fixed(p, i, 45455);
        png_set_cHRM_fixed(p, i, 31270, 32900, 64000, 33000, 30000, 60000, 15000, 6000);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_tIME(
    p: *const png_struct, i: *mut png_info, time: *const png_time,
) {
    if missing(p, i) || time.is_null() || get::<u32>(p, MODE) & 0x0200 != 0 {
        return;
    }
    if (*time).month == 0 || (*time).month > 12 || (*time).day == 0 || (*time).day > 31
        || (*time).hour > 23 || (*time).minute > 59 || (*time).second > 60
    {
        png_warning(p, c"Ignoring invalid time value".as_ptr());
        return;
    }
    ptr::copy(time, field::<png_time>(i, 128), 1);
    valid(i, 0x0200);
}

#[no_mangle]
pub unsafe extern "C" fn png_set_tRNS(
    p: *mut png_struct, i: *mut png_info, alpha: *const u8,
    mut count: c_int, color: *const png_color_16,
) {
    if missing(p, i) {
        return;
    }
    if !alpha.is_null() {
        let mut saved = [0u8; 256];
        let have_samples = (1..=256).contains(&count);
        if have_samples {
            copy_bytes(saved.as_mut_ptr(), alpha, count as usize);
        }
        png_free_data(p, i, 0x2000, 0);
        if have_samples {
            let info_alpha = png_malloc(p, 256).cast::<u8>();
            put(i, 144, info_alpha);
            ptr::write_bytes(info_alpha, 0xff, 256);
            copy_bytes(info_alpha, saved.as_ptr(), count as usize);
            owned(i, 0x2000);
            valid(i, 0x0010);
        }
        png_free(p, get::<*mut c_void>(p, 800));
        put(p, 800, null_mut::<u8>());
        if have_samples {
            let struct_alpha = png_malloc(p, 256).cast::<u8>();
            put(p, 800, struct_alpha);
            ptr::write_bytes(struct_alpha, 0xff, 256);
            copy_bytes(struct_alpha, saved.as_ptr(), count as usize);
        }
    }
    if !color.is_null() {
        let depth = get::<u8>(i, 36);
        if depth < 16 {
            let max = ((1u32 << depth) - 1) as u16;
            let out_of_range = match get::<u8>(i, 37) {
                0 => (*color).gray > max,
                2 => (*color).red > max || (*color).green > max || (*color).blue > max,
                _ => false,
            };
            if out_of_range {
                png_warning(p, c"tRNS chunk has out-of-range samples for bit_depth".as_ptr());
            }
        }
        ptr::copy(color, field::<png_color_16>(i, 152), 1);
        if count == 0 {
            count = 1;
        }
    }
    put(i, 34, count as u16);
    if count != 0 {
        owned(i, 0x2000);
        valid(i, 0x0010);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_text(
    p: *const png_struct, i: *mut png_info, text: *const png_text, count: c_int,
) {
    if png_set_text_2(p, i, text, count) != 0 {
        png_error(p, c"Insufficient memory to store text".as_ptr());
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_text_2(
    p: *const png_struct, i: *mut png_info, text: *const png_text, count: c_int,
) -> c_int {
    if missing(p, i) || count <= 0 || text.is_null() {
        return 0;
    }
    let mut old_text = null_mut::<png_text>();
    let old_count = get::<c_int>(i, 108);
    if count > get::<c_int>(i, 112) - old_count {
        let mut new_text = null_mut::<png_text>();
        let mut capacity = old_count;
        if let Some(required) = old_count.checked_add(count) {
            capacity = if required < c_int::MAX - 8 {
                (required + 8) & !7
            } else {
                c_int::MAX
            };
            new_text = png_realloc_array(
                p, get::<*mut png_text>(i, 120).cast(), old_count, capacity - old_count,
                size_of::<png_text>(),
            ).cast();
        }
        if new_text.is_null() {
            png_chunk_report(p, c"too many text chunks".as_ptr(), 1);
            return 1;
        }
        old_text = get(i, 120);
        put(i, 120, new_text);
        owned(i, 0x4000);
        put(i, 112, capacity);
    }

    for index in 0..count as usize {
        let src = text.add(index);
        let used = get::<c_int>(i, 108);
        let dst = get::<*mut png_text>(i, 120).add(used as usize);
        if (*src).key.is_null() {
            continue;
        }
        let compression = (*src).compression;
        if !(-1..3).contains(&compression) {
            png_chunk_report(p, c"text compression mode is out of range".as_ptr(), 1);
            continue;
        }
        let international = compression > 0;
        let key_len = len((*src).key);
        let (lang_len, translated_len) = if international {
            (optional_len((*src).lang), optional_len((*src).lang_key))
        } else {
            (0, 0)
        };
        let text_len = optional_len((*src).text);
        let stored_compression = if text_len == 0 {
            if international { 1 } else { -1 }
        } else {
            compression
        };
        addr_of_mut!((*dst).compression).write(stored_compression);

        let size = key_len.checked_add(text_len)
            .and_then(|v| v.checked_add(lang_len))
            .and_then(|v| v.checked_add(translated_len))
            .and_then(|v| v.checked_add(4));
        let buf = match size {
            Some(size) => png_malloc_base(p, size).cast::<c_char>(),
            None => null_mut(),
        };
        addr_of_mut!((*dst).key).write(buf);
        if buf.is_null() {
            png_chunk_report(p, c"text chunk: out of memory".as_ptr(), 1);
            png_free(p, old_text.cast());
            return 1;
        }

        let next = write_string(buf, (*src).key, key_len);
        let dst_text = if international {
            addr_of_mut!((*dst).lang).write(next);
            let translated = write_string(next, (*src).lang, lang_len);
            addr_of_mut!((*dst).lang_key).write(translated);
            write_string(translated, (*src).lang_key, translated_len)
        } else {
            addr_of_mut!((*dst).lang).write(null_mut());
            addr_of_mut!((*dst).lang_key).write(null_mut());
            next
        };
        addr_of_mut!((*dst).text).write(dst_text);
        write_string(dst_text, (*src).text, text_len);
        addr_of_mut!((*dst).text_length).write(if international { 0 } else { text_len });
        addr_of_mut!((*dst).itxt_length).write(if international { text_len } else { 0 });
        put(i, 108, get::<c_int>(i, 108) + 1);
    }
    png_free(p, old_text.cast());
    0
}

const LOCATION_MASK: c_int = 0x01 | 0x02 | 0x08;

unsafe fn check_location(p: *const png_struct, location: c_int) -> u8 {
    let mut location = location & LOCATION_MASK;
    if location == 0 && get::<u32>(p, MODE) & READ_MODE == 0 {
        png_app_warning(p, c"png_set_unknown_chunks now expects a valid location".as_ptr());
        location = (get::<u32>(p, MODE) & LOCATION_MASK as u32) as c_int;
    }
    if location == 0 {
        png_error(p, c"invalid location in png_set_unknown_chunks".as_ptr());
    }
    (1u32 << (31 - (location as u32).leading_zeros())) as u8
}

#[no_mangle]
pub unsafe extern "C" fn png_set_unknown_chunk_location(
    p: *const png_struct, i: *mut png_info, chunk: c_int, mut location: c_int,
) {
    if missing(p, i) || chunk < 0 || chunk >= get::<c_int>(i, 264) {
        return;
    }
    if location & LOCATION_MASK == 0 {
        png_app_error(p, c"invalid unknown chunk location".as_ptr());
        location = if location & 0x04 != 0 { 0x08 } else { 0x01 };
    }
    let location = check_location(p, location);
    let entry = get::<*mut png_unknown_chunk>(i, 256).add(chunk as usize);
    addr_of_mut!((*entry).location).write(location);
}

#[no_mangle]
pub unsafe extern "C" fn png_set_unknown_chunks(
    p: *const png_struct, i: *mut png_info, chunks: *const png_unknown_chunk, count: c_int,
) {
    if missing(p, i) || count <= 0 || chunks.is_null() {
        return;
    }
    let old = get::<*mut png_unknown_chunk>(i, 256);
    let old_count = get::<c_int>(i, 264);
    let array = png_realloc_array(
        p, old.cast(), old_count, count, size_of::<png_unknown_chunk>(),
    ).cast::<png_unknown_chunk>();
    if array.is_null() {
        png_chunk_report(p, c"too many unknown chunks".as_ptr(), 1);
        return;
    }
    put(i, 256, array);
    owned(i, 0x0200);
    let mut dst = array.add(old_count as usize);
    for index in 0..count as usize {
        let src = chunks.add(index);
        let mut name = (*src).name;
        name[4] = 0;
        addr_of_mut!((*dst).name).write(name);
        let location = check_location(p, c_int::from((*src).location));
        addr_of_mut!((*dst).location).write(location);

        let size = (*src).size;
        let data = if size == 0 { null_mut() } else { png_malloc_base(p, size).cast::<u8>() };
        addr_of_mut!((*dst).data).write(data);
        if size != 0 {
            if data.is_null() {
                png_chunk_report(p, c"unknown chunk: out of memory".as_ptr(), 1);
                continue;
            }
            copy_bytes(data, (*src).data, size);
        }
        addr_of_mut!((*dst).size).write(size);
        dst = dst.add(1);
        put(i, 264, get::<c_int>(i, 264) + 1);
    }
    png_free(p, old.cast());
}

#[no_mangle]
pub unsafe extern "C" fn png_set_user_limits(p: *mut png_struct, width: u32, height: u32) {
    if !p.is_null() {
        put(p, 1116, width);
        put(p, 1120, height);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_check_keyword(
    p: *mut png_struct, key: *const c_char, new_key: *mut u8,
) -> u32 {
    if key.is_null() {
        new_key.write(0);
        return 0;
    }
    let mut cursor = key.cast::<u8>();
    let mut length = 0usize;
    let mut bad = 0u8;
    let mut space = true;
    while cursor.read() != 0 && length < 79 {
        let ch = cursor.read();
        cursor = cursor.add(1);
        if (ch > 32 && ch <= 126) || ch >= 161 {
            new_key.add(length).write(ch);
            length += 1;
            space = false;
        } else if !space {
            new_key.add(length).write(b' ');
            length += 1;
            space = true;
            if ch != b' ' {
                bad = ch;
            }
        } else if bad == 0 {
            bad = ch;
        }
    }
    if length > 0 && space {
        length -= 1;
        if bad == 0 {
            bad = b' ';
        }
    }
    new_key.add(length).write(0);
    if length == 0 {
        return 0;
    }
    if cursor.read() != 0 {
        png_warning(p, c"keyword truncated".as_ptr());
    } else if bad != 0 {
        let mut params = [[0 as c_char; 32]; 8];
        let params = params.as_mut_ptr().cast::<c_char>();
        png_warning_parameter(params, 1, key);
        png_warning_parameter_signed(params, 2, 4, i32::from(bad));
        png_formatted_warning(p, params, c"keyword \"@1\": bad character '0x@2'".as_ptr());
    }
    length as u32
}
