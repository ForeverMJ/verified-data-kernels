#![crate_type = "cdylib"]

use std::arch::x86_64::*;
use std::ffi::{c_char, c_int, c_uint, c_void};
use std::mem::{offset_of, size_of, MaybeUninit};
use std::ptr;

type Opaque<const N: usize> = [MaybeUninit<u8>; N];
type UserTransform = unsafe extern "C" fn(*mut PngStruct, *mut PngRowInfo, *mut u8);
type ReadFilter = unsafe extern "C" fn(*mut PngRowInfo, *mut u8, *const u8);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PngColor8 {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub gray: u8,
    pub alpha: u8,
}

#[repr(C)]
pub struct PngRowInfo {
    pub width: u32,
    pub rowbytes: usize,
    pub color_type: u8,
    pub bit_depth: u8,
    pub channels: u8,
    pub pixel_depth: u8,
}

// Fields owned by other compilation units are left opaque. This unit never
// constructs, copies, or takes a Rust reference to a complete png_struct.
#[repr(C)]
pub struct PngStruct {
    _before_write_user_transform_fn: Opaque<280>,
    write_user_transform_fn: Option<UserTransform>,
    user_transform_ptr: *mut c_void,
    user_transform_depth: u8,
    user_transform_channels: u8,
    _before_mode: Opaque<2>,
    mode: u32,
    flags: u32,
    transformations: u32,
    _before_row_number: Opaque<228>,
    row_number: u32,
    _before_row_buf: Opaque<16>,
    row_buf: *mut u8,
    _before_num_palette: Opaque<40>,
    num_palette: u16,
    _before_num_palette_max: Opaque<2>,
    num_palette_max: c_int,
    _before_interlaced: Opaque<4>,
    interlaced: u8,
    pass: u8,
    _before_color_type: Opaque<1>,
    color_type: u8,
    bit_depth: u8,
    usr_bit_depth: u8,
    _before_usr_channels: Opaque<2>,
    usr_channels: u8,
    _before_filler: Opaque<5>,
    filler: u16,
    _before_shift: Opaque<153>,
    shift: PngColor8,
    _before_options: Opaque<166>,
    options: u32,
    _before_read_filter: Opaque<244>,
    read_filter: [Option<ReadFilter>; 4],
    target_state: u32,
}

const _: () = {
    assert!(size_of::<PngColor8>() == 5);
    assert!(size_of::<PngRowInfo>() == 24);
    assert!(offset_of!(PngRowInfo, width) == 0);
    assert!(offset_of!(PngRowInfo, rowbytes) == 8);
    assert!(offset_of!(PngRowInfo, color_type) == 16);
    assert!(offset_of!(PngRowInfo, bit_depth) == 17);
    assert!(offset_of!(PngRowInfo, channels) == 18);
    assert!(offset_of!(PngRowInfo, pixel_depth) == 19);
    assert!(size_of::<PngStruct>() == 1248);
    assert!(offset_of!(PngStruct, write_user_transform_fn) == 280);
    assert!(offset_of!(PngStruct, user_transform_ptr) == 288);
    assert!(offset_of!(PngStruct, user_transform_depth) == 296);
    assert!(offset_of!(PngStruct, user_transform_channels) == 297);
    assert!(offset_of!(PngStruct, mode) == 300);
    assert!(offset_of!(PngStruct, flags) == 304);
    assert!(offset_of!(PngStruct, transformations) == 308);
    assert!(offset_of!(PngStruct, row_number) == 540);
    assert!(offset_of!(PngStruct, row_buf) == 560);
    assert!(offset_of!(PngStruct, num_palette) == 608);
    assert!(offset_of!(PngStruct, num_palette_max) == 612);
    assert!(offset_of!(PngStruct, interlaced) == 620);
    assert!(offset_of!(PngStruct, pass) == 621);
    assert!(offset_of!(PngStruct, color_type) == 623);
    assert!(offset_of!(PngStruct, bit_depth) == 624);
    assert!(offset_of!(PngStruct, usr_bit_depth) == 625);
    assert!(offset_of!(PngStruct, usr_channels) == 628);
    assert!(offset_of!(PngStruct, filler) == 634);
    assert!(offset_of!(PngStruct, shift) == 789);
    assert!(offset_of!(PngStruct, options) == 960);
    assert!(offset_of!(PngStruct, read_filter) == 1208);
    assert!(offset_of!(PngStruct, target_state) == 1240);
};

extern "C" {
    fn png_app_error(png_ptr: *const PngStruct, message: *const c_char);
}

const GRAY: u8 = 0;
const RGB: u8 = 2;
const PALETTE: u8 = 3;
const GRAY_ALPHA: u8 = 4;
const RGBA: u8 = 6;
const COLOR_MASK_COLOR: u8 = 2;
const COLOR_MASK_ALPHA: u8 = 4;

const IS_READ_STRUCT: u32 = 0x8000;
const ROW_INIT: u32 = 0x0040;
const FILLER_AFTER_FLAG: u32 = 0x0080;
const FILLER_AFTER: c_int = 1;

const BGR: u32 = 0x0001;
const INTERLACE: u32 = 0x0002;
const PACK: u32 = 0x0004;
const SHIFT: u32 = 0x0008;
const SWAP_BYTES: u32 = 0x0010;
const INVERT_MONO: u32 = 0x0020;
const FILLER: u32 = 0x8000;
const PACKSWAP: u32 = 0x10000;
const SWAP_ALPHA: u32 = 0x20000;
const INVERT_ALPHA: u32 = 0x80000;
const USER_TRANSFORM: u32 = 0x100000;
const ADD_ALPHA: u32 = 0x1000000;

#[no_mangle]
pub unsafe extern "C" fn png_get_current_pass_number(png_ptr: *const PngStruct) -> u8 {
    if png_ptr.is_null() {
        8
    } else {
        (*png_ptr).pass
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_get_current_row_number(png_ptr: *const PngStruct) -> u32 {
    if png_ptr.is_null() {
        u32::MAX
    } else {
        (*png_ptr).row_number
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_get_user_transform_ptr(png_ptr: *const PngStruct) -> *mut c_void {
    if png_ptr.is_null() {
        ptr::null_mut()
    } else {
        (*png_ptr).user_transform_ptr
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_user_transform_info(
    png_ptr: *mut PngStruct,
    user_transform_ptr: *mut c_void,
    user_transform_depth: c_int,
    user_transform_channels: c_int,
) {
    if png_ptr.is_null() {
        return;
    }
    if (*png_ptr).mode & IS_READ_STRUCT != 0 && (*png_ptr).flags & ROW_INIT != 0 {
        png_app_error(
            png_ptr,
            c"info change after png_start_read_image or png_read_update_info".as_ptr(),
        );
        return;
    }
    (*png_ptr).user_transform_ptr = user_transform_ptr;
    (*png_ptr).user_transform_depth = user_transform_depth as u8;
    (*png_ptr).user_transform_channels = user_transform_channels as u8;
}

macro_rules! flag_setter {
    ($name:ident, $flag:ident) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(png_ptr: *mut PngStruct) {
            if !png_ptr.is_null() {
                (*png_ptr).transformations |= $flag;
            }
        }
    };
}

flag_setter!(png_set_bgr, BGR);
flag_setter!(png_set_swap_alpha, SWAP_ALPHA);
flag_setter!(png_set_invert_alpha, INVERT_ALPHA);
flag_setter!(png_set_invert_mono, INVERT_MONO);

#[no_mangle]
pub unsafe extern "C" fn png_set_swap(png_ptr: *mut PngStruct) {
    if !png_ptr.is_null() && (*png_ptr).bit_depth == 16 {
        (*png_ptr).transformations |= SWAP_BYTES;
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_packing(png_ptr: *mut PngStruct) {
    if !png_ptr.is_null() && (*png_ptr).bit_depth < 8 {
        (*png_ptr).transformations |= PACK;
        (*png_ptr).usr_bit_depth = 8;
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_packswap(png_ptr: *mut PngStruct) {
    if !png_ptr.is_null() && (*png_ptr).bit_depth < 8 {
        (*png_ptr).transformations |= PACKSWAP;
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_shift(png_ptr: *mut PngStruct, true_bits: *const PngColor8) {
    if png_ptr.is_null() || true_bits.is_null() {
        return;
    }
    let depth = (*png_ptr).bit_depth;
    let color = (*png_ptr).color_type;
    let bits = *true_bits;
    let valid = |value: u8| value != 0 && value <= depth;

    let valid_color = if color & COLOR_MASK_COLOR != 0 {
        valid(bits.red) && valid(bits.green) && valid(bits.blue)
    } else {
        valid(bits.gray)
    };
    if !valid_color || (color & COLOR_MASK_ALPHA != 0 && !valid(bits.alpha)) {
        png_app_error(png_ptr, c"png_set_shift: invalid shift values".as_ptr());
        return;
    }
    (*png_ptr).transformations |= SHIFT;
    (*png_ptr).shift = bits;
}

#[no_mangle]
pub unsafe extern "C" fn png_set_interlace_handling(png_ptr: *mut PngStruct) -> c_int {
    if !png_ptr.is_null() && (*png_ptr).interlaced != 0 {
        (*png_ptr).transformations |= INTERLACE;
        7
    } else {
        1
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_filler(png_ptr: *mut PngStruct, filler: u32, filler_loc: c_int) {
    if png_ptr.is_null() {
        return;
    }
    if (*png_ptr).mode & IS_READ_STRUCT != 0 {
        (*png_ptr).filler = filler as u16;
    } else {
        match (*png_ptr).color_type {
            RGB => (*png_ptr).usr_channels = 4,
            GRAY if (*png_ptr).bit_depth >= 8 => (*png_ptr).usr_channels = 2,
            GRAY => {
                png_app_error(
                    png_ptr,
                    c"png_set_filler is invalid for low bit depth gray output".as_ptr(),
                );
                return;
            }
            _ => {
                png_app_error(png_ptr, c"png_set_filler: inappropriate color type".as_ptr());
                return;
            }
        }
    }
    (*png_ptr).transformations |= FILLER;
    if filler_loc == FILLER_AFTER {
        (*png_ptr).flags |= FILLER_AFTER_FLAG;
    } else {
        (*png_ptr).flags &= !FILLER_AFTER_FLAG;
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_add_alpha(
    png_ptr: *mut PngStruct,
    filler: u32,
    filler_loc: c_int,
) {
    if png_ptr.is_null() {
        return;
    }
    png_set_filler(png_ptr, filler, filler_loc);
    if (*png_ptr).transformations & FILLER != 0 {
        (*png_ptr).transformations |= ADD_ALPHA;
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_do_invert(row_info: *mut PngRowInfo, row: *mut u8) {
    let (stride, count) = match ((*row_info).color_type, (*row_info).bit_depth) {
        (GRAY, _) => (1, 1),
        (GRAY_ALPHA, 8) => (2, 1),
        (GRAY_ALPHA, 16) => (4, 2),
        _ => return,
    };
    for i in (0..(*row_info).rowbytes).step_by(stride) {
        for j in 0..count {
            let p = row.add(i + j);
            *p = !*p;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_do_swap(row_info: *mut PngRowInfo, row: *mut u8) {
    if (*row_info).bit_depth == 16 {
        let count = (*row_info).width.wrapping_mul((*row_info).channels as u32);
        for i in 0..count as usize {
            let p = row.add(i * 2);
            ptr::swap(p, p.add(1));
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_do_packswap(row_info: *mut PngRowInfo, row: *mut u8) {
    let depth = (*row_info).bit_depth;
    if !matches!(depth, 1 | 2 | 4) {
        return;
    }
    for i in 0..(*row_info).rowbytes {
        let p = row.add(i);
        let v = *p;
        *p = match depth {
            1 => v.reverse_bits(),
            2 => ((v & 0x03) << 6) | ((v & 0x0c) << 2) | ((v & 0x30) >> 2) | (v >> 6),
            _ => v.rotate_left(4),
        };
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_do_strip_channel(
    row_info: *mut PngRowInfo,
    row: *mut u8,
    at_start: c_int,
) {
    let channels = (*row_info).channels;
    if !matches!(channels, 2 | 4) {
        return;
    }
    let depth = (*row_info).bit_depth;
    let sample_bytes = match depth {
        8 => 1,
        16 => 2,
        _ => return,
    };
    let stride = channels as usize * sample_bytes;
    let kept = stride - sample_bytes;
    let end = (*row_info).rowbytes;
    let (mut src, mut dst) = if at_start != 0 {
        (sample_bytes, 0)
    } else {
        (stride, kept)
    };
    while src < end {
        ptr::copy(row.add(src), row.add(dst), kept);
        src += stride;
        dst += kept;
    }

    (*row_info).pixel_depth = depth * (channels - 1);
    (*row_info).channels = channels - 1;
    match (channels, (*row_info).color_type) {
        (2, GRAY_ALPHA) => (*row_info).color_type = GRAY,
        (4, RGBA) => (*row_info).color_type = RGB,
        _ => {}
    }
    (*row_info).rowbytes = dst;
}

#[no_mangle]
pub unsafe extern "C" fn png_do_bgr(row_info: *mut PngRowInfo, row: *mut u8) {
    let channels = match (*row_info).color_type {
        RGB => 3,
        RGBA => 4,
        _ => return,
    };
    let sample_bytes = match (*row_info).bit_depth {
        8 => 1,
        16 => 2,
        _ => return,
    };
    for i in 0..(*row_info).width as usize {
        let p = row.add(i * channels * sample_bytes);
        for j in 0..sample_bytes {
            ptr::swap(p.add(j), p.add(2 * sample_bytes + j));
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_do_check_palette_indexes(
    png_ptr: *mut PngStruct,
    row_info: *mut PngRowInfo,
) {
    let depth = (*row_info).bit_depth;
    if !matches!(depth, 1 | 2 | 4 | 8) {
        return;
    }
    let num_palette = u32::from((*png_ptr).num_palette);
    if num_palette == 0 || num_palette >= (1u32 << depth) {
        return;
    }

    let row = (*png_ptr).row_buf;
    let mut padding =
        (8 - (u32::from((*row_info).pixel_depth) * ((*row_info).width % 8)) % 8) % 8;
    let mask = (1u32 << depth) - 1;
    // Byte zero is the filter byte. Padding is removed only from the last byte.
    for i in (1..=(*row_info).rowbytes).rev() {
        let value = u32::from(*row.add(i));
        match depth {
            1 => {
                if value >> padding != 0 {
                    (*png_ptr).num_palette_max = 1;
                }
            }
            8 => {
                if value as c_int > (*png_ptr).num_palette_max {
                    (*png_ptr).num_palette_max = value as c_int;
                }
            }
            _ => {
                let value = value >> padding;
                for shift in (0..8).step_by(depth as usize) {
                    let index = ((value >> shift) & mask) as c_int;
                    if index > (*png_ptr).num_palette_max {
                        (*png_ptr).num_palette_max = index;
                    }
                }
            }
        }
        padding = 0;
    }
}

unsafe fn do_pack(row_info: *mut PngRowInfo, row: *mut u8, depth: u32) {
    if (*row_info).bit_depth != 8 || (*row_info).channels != 1 {
        return;
    }

    let width = (*row_info).width as usize;
    if matches!(depth, 1 | 2 | 4) {
        let depth = depth as usize;
        let per_byte = 8 / depth;
        let mask = (1u8 << depth) - 1;
        let mut acc = 0u8;
        let mut shift = 8 - depth;
        for i in 0..width {
            let sample = *row.add(i);
            let sample = if depth == 1 {
                u8::from(sample != 0)
            } else {
                sample & mask
            };
            acc |= sample << shift;
            if shift == 0 {
                *row.add(i / per_byte) = acc;
                acc = 0;
                shift = 8 - depth;
            } else {
                shift -= depth;
            }
        }
        if shift != 8 - depth {
            *row.add(width / per_byte) = acc;
        }
    }

    (*row_info).bit_depth = depth as u8;
    let pixel_depth = depth.wrapping_mul(u32::from((*row_info).channels)) as u8;
    (*row_info).pixel_depth = pixel_depth;
    let pixel_depth = pixel_depth as usize;
    (*row_info).rowbytes = if pixel_depth >= 8 {
        width * (pixel_depth >> 3)
    } else {
        (width * pixel_depth + 7) >> 3
    };
}

fn replicate_sample(value: u32, depth: u8, significant: u8, right_mask: u32) -> u32 {
    let significant = i32::from(significant);
    let mut shift = i32::from(depth) - significant;
    let mut out = 0;
    while shift > -significant {
        if shift > 0 {
            out |= value.wrapping_shl(shift as u32);
        } else {
            out |= value.wrapping_shr((-shift) as u32) & right_mask;
        }
        shift -= significant;
    }
    out
}

unsafe fn do_shift(row_info: *mut PngRowInfo, row: *mut u8, bits: *const PngColor8) {
    let color = (*row_info).color_type;
    if color == PALETTE {
        return;
    }

    let bits = *bits;
    let mut significant = [0u8; 4];
    let mut channels = if color & COLOR_MASK_COLOR != 0 {
        significant[0] = bits.red;
        significant[1] = bits.green;
        significant[2] = bits.blue;
        3usize
    } else {
        significant[0] = bits.gray;
        1usize
    };
    if color & COLOR_MASK_ALPHA != 0 {
        significant[channels] = bits.alpha;
        channels += 1;
    }

    let depth = (*row_info).bit_depth;
    if depth < 8 {
        let mask = match (depth, bits.gray) {
            (2, 1) => 0x55,
            (4, 3) => 0x11,
            _ => 0xff,
        };
        for i in 0..(*row_info).rowbytes {
            let p = row.add(i);
            *p = replicate_sample(u32::from(*p), depth, significant[0], mask) as u8;
        }
    } else {
        let count = (*row_info).width.wrapping_mul(channels as u32) as usize;
        if depth == 8 {
            for i in 0..count {
                let p = row.add(i);
                *p = replicate_sample(u32::from(*p), depth, significant[i % channels], u32::MAX)
                    as u8;
            }
        } else {
            for i in 0..count {
                let p = row.add(i * 2);
                let value = u32::from(u16::from_be_bytes([*p, *p.add(1)]));
                let out =
                    replicate_sample(value, depth, significant[i % channels], u32::MAX) as u16;
                let [hi, lo] = out.to_be_bytes();
                *p = hi;
                *p.add(1) = lo;
            }
        }
    }
}

unsafe fn do_write_swap_alpha(row_info: *mut PngRowInfo, row: *mut u8) {
    let channels = match (*row_info).color_type {
        RGBA => 4,
        GRAY_ALPHA => 2,
        _ => return,
    };
    let sample_bytes = if (*row_info).bit_depth == 8 { 1 } else { 2 };
    let stride = channels * sample_bytes;
    let color_bytes = stride - sample_bytes;

    for i in 0..(*row_info).width as usize {
        let p = row.add(i * stride);
        let alpha0 = *p;
        let alpha1 = if sample_bytes == 2 { *p.add(1) } else { 0 };
        ptr::copy(p.add(sample_bytes), p, color_bytes);
        *p.add(color_bytes) = alpha0;
        if sample_bytes == 2 {
            *p.add(color_bytes + 1) = alpha1;
        }
    }
}

unsafe fn do_write_invert_alpha(row_info: *mut PngRowInfo, row: *mut u8) {
    let channels = match (*row_info).color_type {
        RGBA => 4,
        GRAY_ALPHA => 2,
        _ => return,
    };
    let sample_bytes = if (*row_info).bit_depth == 8 { 1 } else { 2 };
    let stride = channels * sample_bytes;

    for i in 0..(*row_info).width as usize {
        let p = row.add(i * stride + stride - sample_bytes);
        *p = !*p;
        if sample_bytes == 2 {
            *p.add(1) = !*p.add(1);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_do_write_transformations(
    png_ptr: *mut PngStruct,
    row_info: *mut PngRowInfo,
) {
    if png_ptr.is_null() {
        return;
    }

    if (*png_ptr).transformations & USER_TRANSFORM != 0 {
        if let Some(transform) = (*png_ptr).write_user_transform_fn {
            transform(png_ptr, row_info, (*png_ptr).row_buf.add(1));
        }
    }
    if (*png_ptr).transformations & FILLER != 0 {
        png_do_strip_channel(
            row_info,
            (*png_ptr).row_buf.add(1),
            c_int::from((*png_ptr).flags & FILLER_AFTER_FLAG == 0),
        );
    }
    if (*png_ptr).transformations & PACKSWAP != 0 {
        png_do_packswap(row_info, (*png_ptr).row_buf.add(1));
    }
    if (*png_ptr).transformations & PACK != 0 {
        do_pack(row_info, (*png_ptr).row_buf.add(1), u32::from((*png_ptr).bit_depth));
    }
    if (*png_ptr).transformations & SWAP_BYTES != 0 {
        png_do_swap(row_info, (*png_ptr).row_buf.add(1));
    }
    if (*png_ptr).transformations & SHIFT != 0 {
        do_shift(row_info, (*png_ptr).row_buf.add(1), ptr::addr_of!((*png_ptr).shift));
    }
    if (*png_ptr).transformations & SWAP_ALPHA != 0 {
        do_write_swap_alpha(row_info, (*png_ptr).row_buf.add(1));
    }
    if (*png_ptr).transformations & INVERT_ALPHA != 0 {
        do_write_invert_alpha(row_info, (*png_ptr).row_buf.add(1));
    }
    if (*png_ptr).transformations & BGR != 0 {
        png_do_bgr(row_info, (*png_ptr).row_buf.add(1));
    }
    if (*png_ptr).transformations & INVERT_MONO != 0 {
        png_do_invert(row_info, (*png_ptr).row_buf.add(1));
    }
}

const FILTER_SUB: usize = 1;
const FILTER_AVG: usize = 3;
const FILTER_PAETH: usize = 4;

#[inline]
unsafe fn load_pixel(p: *const u8, load_four: bool) -> __m128i {
    let value = if load_four {
        p.cast::<i32>().read_unaligned()
    } else {
        i32::from_le_bytes([*p, *p.add(1), *p.add(2), 0])
    };
    _mm_cvtsi32_si128(value)
}

#[inline]
unsafe fn store_pixel<const BPP: usize>(p: *mut u8, pixel: __m128i) {
    let value = _mm_cvtsi128_si32(pixel);
    if BPP == 4 {
        p.cast::<i32>().write_unaligned(value);
    } else {
        let [r, g, b, _] = value.to_le_bytes();
        *p = r;
        *p.add(1) = g;
        *p.add(2) = b;
    }
}

#[inline]
unsafe fn abs_i16(x: __m128i, zero: __m128i) -> __m128i {
    let negative = _mm_cmplt_epi16(x, zero);
    _mm_sub_epi16(_mm_xor_si128(x, negative), negative)
}

#[inline]
unsafe fn select(mask: __m128i, yes: __m128i, no: __m128i) -> __m128i {
    _mm_or_si128(_mm_and_si128(mask, yes), _mm_andnot_si128(mask, no))
}

#[target_feature(enable = "sse2")]
unsafe fn read_filter_sse2<const BPP: usize, const FILTER: usize>(
    row_info: *mut PngRowInfo,
    mut row: *mut u8,
    mut prev: *const u8,
) {
    let mut remaining = (*row_info).rowbytes;
    if BPP == 4 {
        remaining = remaining.wrapping_add(4);
    }
    let zero = _mm_setzero_si128();
    let mut left = zero;
    let mut above = zero;

    while if BPP == 4 { remaining > 4 } else { remaining != 0 } {
        let load_four = BPP == 4 || remaining >= 4;
        let encoded = load_pixel(row, load_four);
        if FILTER == FILTER_SUB {
            left = _mm_add_epi8(encoded, left);
            store_pixel::<BPP>(row, left);
        } else if FILTER == FILTER_AVG {
            let b = load_pixel(prev, load_four);
            let odd = _mm_and_si128(_mm_xor_si128(left, b), _mm_set1_epi8(1));
            let avg = _mm_sub_epi8(_mm_avg_epu8(left, b), odd);
            left = _mm_add_epi8(encoded, avg);
            store_pixel::<BPP>(row, left);
        } else {
            let c = above;
            above = _mm_unpacklo_epi8(load_pixel(prev, load_four), zero);
            let pa = _mm_sub_epi16(above, c);
            let pb = _mm_sub_epi16(left, c);
            let pc = abs_i16(_mm_add_epi16(pa, pb), zero);
            let pa = abs_i16(pa, zero);
            let pb = abs_i16(pb, zero);
            let smallest = _mm_min_epi16(pc, _mm_min_epi16(pa, pb));
            let nearest = select(
                _mm_cmpeq_epi16(smallest, pa),
                left,
                select(_mm_cmpeq_epi16(smallest, pb), above, c),
            );
            left = _mm_add_epi8(_mm_unpacklo_epi8(encoded, zero), nearest);
            store_pixel::<BPP>(row, _mm_packus_epi16(left, left));
        }

        // A final RGB pixel uses a three-byte load and is processed only once.
        if BPP == 3 && !load_four {
            break;
        }
        remaining -= BPP;
        row = row.wrapping_add(BPP);
        if FILTER != FILTER_SUB {
            prev = prev.wrapping_add(BPP);
        }
    }
}

macro_rules! filter_callback {
    ($name:ident, $bpp:literal, $filter:ident) => {
        unsafe extern "C" fn $name(
            row_info: *mut PngRowInfo,
            row: *mut u8,
            prev: *const u8,
        ) {
            read_filter_sse2::<$bpp, $filter>(row_info, row, prev);
        }
    };
}

filter_callback!(png_read_filter_row_sub3_sse2, 3, FILTER_SUB);
filter_callback!(png_read_filter_row_sub4_sse2, 4, FILTER_SUB);
filter_callback!(png_read_filter_row_avg3_sse2, 3, FILTER_AVG);
filter_callback!(png_read_filter_row_avg4_sse2, 4, FILTER_AVG);
filter_callback!(png_read_filter_row_paeth3_sse2, 3, FILTER_PAETH);
filter_callback!(png_read_filter_row_paeth4_sse2, 4, FILTER_PAETH);

#[no_mangle]
pub unsafe extern "C" fn png_target_init(png_ptr: *mut PngStruct) {
    (*png_ptr).target_state = 1;
}

#[no_mangle]
pub unsafe extern "C" fn png_target_init_filter_functions(png_ptr: *mut PngStruct, bpp: c_uint) {
    if (*png_ptr).options & 3 != 3 || (*png_ptr).target_state & 1 == 0 {
        return;
    }

    let (sub, avg, paeth): (ReadFilter, ReadFilter, ReadFilter) = match bpp {
        3 => (
            png_read_filter_row_sub3_sse2,
            png_read_filter_row_avg3_sse2,
            png_read_filter_row_paeth3_sse2,
        ),
        4 => (
            png_read_filter_row_sub4_sse2,
            png_read_filter_row_avg4_sse2,
            png_read_filter_row_paeth4_sse2,
        ),
        _ => return,
    };

    (*png_ptr).read_filter[FILTER_SUB - 1] = Some(sub);
    (*png_ptr).read_filter[FILTER_AVG - 1] = Some(avg);
    (*png_ptr).read_filter[FILTER_PAETH - 1] = Some(paeth);
}
