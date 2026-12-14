#![crate_type = "cdylib"]
#![allow(non_camel_case_types, non_snake_case)]

use std::ffi::{c_char, c_void};
use std::ptr;

#[repr(C, align(8))]
pub struct png_struct {
    storage: [u8; 1248],
}

#[repr(C, align(8))]
pub struct png_info {
    storage: [u8; 384],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct png_color {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

#[repr(C)]
pub struct png_color_16 {
    pub index: u8,
    pub red: u16,
    pub green: u16,
    pub blue: u16,
    pub gray: u16,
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

pub type png_user_transform_ptr =
    Option<unsafe extern "C-unwind" fn(*mut png_struct, *mut png_row_info, *mut u8)>;

const _: () = {
    assert!(std::mem::size_of::<usize>() == 8);
    assert!(std::mem::size_of::<png_color>() == 3);
    assert!(std::mem::size_of::<png_color_16>() == 10);
    assert!(std::mem::size_of::<png_row_info>() == 24);
    assert!(std::mem::offset_of!(png_row_info, rowbytes) == 8);
    assert!(std::mem::offset_of!(png_row_info, color_type) == 16);
};

extern "C-unwind" {
    fn png_error(p: *const png_struct, msg: *const c_char) -> !;
    fn png_warning(p: *const png_struct, msg: *const c_char);
    fn png_app_error(p: *const png_struct, msg: *const c_char);
    fn png_app_warning(p: *const png_struct, msg: *const c_char);
    fn png_fixed_error(p: *const png_struct, msg: *const c_char) -> !;
    fn png_fixed(p: *const png_struct, value: f64, name: *const c_char) -> i32;
    fn png_malloc(p: *const png_struct, size: usize) -> *mut c_void;
    fn png_malloc_warn(p: *const png_struct, size: usize) -> *mut c_void;
    fn png_calloc(p: *const png_struct, size: usize) -> *mut c_void;
    fn png_free(p: *const png_struct, allocation: *mut c_void);
    fn png_muldiv(out: *mut i32, a: i32, b: i32, d: i32) -> i32;
    fn png_reciprocal(a: i32) -> i32;
    fn png_reciprocal2(a: i32, b: i32) -> i32;
    fn png_gamma_significant(gamma: i32) -> i32;
    fn png_gamma_correct(p: *mut png_struct, value: u32, gamma: i32) -> u16;
    fn png_gamma_8bit_correct(value: u32, gamma: i32) -> u8;
    fn png_build_gamma_table(p: *mut png_struct, depth: i32);
    fn png_set_rgb_coefficients(p: *mut png_struct);
    fn png_do_strip_channel(r: *mut png_row_info, row: *mut u8, at_start: i32);
    fn png_do_swap(r: *mut png_row_info, row: *mut u8);
    fn png_do_packswap(r: *mut png_row_info, row: *mut u8);
    fn png_do_invert(r: *mut png_row_info, row: *mut u8);
    fn png_do_bgr(r: *mut png_row_info, row: *mut u8);
    fn png_do_check_palette_indexes(p: *mut png_struct, r: *mut png_row_info);
}

const MODE: usize = 300;
const FLAGS: usize = 304;
const TRANSFORMS: usize = 308;
const WIDTH: usize = 508;
const ROW_BUF: usize = 560;
const INFO_ROWBYTES: usize = 584;
const PALETTE: usize = 600;
const NUM_PALETTE: usize = 608;
const PALETTE_MAX: usize = 612;
const NUM_TRANS: usize = 616;
const COLOR: usize = 623;
const DEPTH: usize = 624;
const FILLER_VALUE: usize = 634;
const BG_TYPE: usize = 636;
const BG_GAMMA: usize = 640;
const BACKGROUND: usize = 644;
const BACKGROUND_1: usize = 654;
const GAMMA_SHIFT: usize = 712;
const SCREEN_GAMMA: usize = 716;
const FILE_GAMMA: usize = 720;
const CHUNK_GAMMA: usize = 724;
const DEFAULT_GAMMA: usize = 728;
const GAMMA: usize = 736;
const GAMMA_16: usize = 744;
const FROM_1: usize = 752;
const TO_1: usize = 760;
const FROM_1_16: usize = 768;
const TO_1_16: usize = 776;
const SIG_BIT: usize = 784;
const SHIFT_BITS: usize = 789;
const TRANS_ALPHA: usize = 800;
const TRANS_COLOR: usize = 808;
const PALETTE_LOOKUP: usize = 944;
const QUANTIZE_INDEX: usize = 952;
const GRAY_STATUS: usize = 1000;
const GRAY_COEFF_SET: usize = 1001;
const RED_COEFF: usize = 1002;
const GREEN_COEFF: usize = 1004;
const INDEX_TO_PALETTE: usize = 1096;
const PALETTE_TO_INDEX: usize = 1104;
const USER_FN: usize = 272;
const USER_DEPTH: usize = 296;
const USER_CHANNELS: usize = 297;

const BGR: u32 = 0x00000001;
const PACK: u32 = 0x00000004;
const SHIFT: u32 = 0x00000008;
const SWAP: u32 = 0x00000010;
const INVERT_MONO: u32 = 0x00000020;
const QUANTIZE: u32 = 0x00000040;
const COMPOSE: u32 = 0x00000080;
const BG_EXPAND: u32 = 0x00000100;
const EXPAND_16: u32 = 0x00000200;
const STRIP_16: u32 = 0x00000400;
const EXPAND: u32 = 0x00001000;
const GAMMA_TRANSFORM: u32 = 0x00002000;
const GRAY_TO_RGB: u32 = 0x00004000;
const FILLER: u32 = 0x00008000;
const PACKSWAP: u32 = 0x00010000;
const SWAP_ALPHA: u32 = 0x00020000;
const STRIP_ALPHA: u32 = 0x00040000;
const INVERT_ALPHA: u32 = 0x00080000;
const USER_TRANSFORM: u32 = 0x00100000;
const RGB_GRAY_ERR: u32 = 0x00200000;
const RGB_GRAY_WARN: u32 = 0x00400000;
const RGB_TO_GRAY: u32 = RGB_GRAY_ERR | RGB_GRAY_WARN;
const ENCODE_ALPHA: u32 = 0x00800000;
const ADD_ALPHA: u32 = 0x01000000;
const EXPAND_TRNS: u32 = 0x02000000;
const SCALE_16: u32 = 0x04000000;

const HAVE_IHDR: u32 = 0x01;
const BACKGROUND_IS_GRAY: u32 = 0x800;
const ROW_INIT: u32 = 0x0040;
const FILLER_AFTER: u32 = 0x0080;
const OPTIMIZE_ALPHA: u32 = 0x2000;
const DETECT_UNINITIALIZED: u32 = 0x4000;

const GRAY: u8 = 0;
const RGB: u8 = 2;
const INDEXED: u8 = 3;
const ALPHA: u8 = 4;
const GRAY_ALPHA: u8 = 4;
const RGBA: u8 = 6;

#[inline]
unsafe fn field<T, S>(p: *const S, offset: usize) -> *const T {
    p.cast::<u8>().add(offset).cast()
}

#[inline]
unsafe fn get<T: Copy, S>(p: *const S, offset: usize) -> T {
    field::<T, S>(p, offset).read()
}

#[inline]
unsafe fn put<T, S>(p: *mut S, offset: usize, value: T) {
    field::<T, S>(p, offset).cast_mut().write(value);
}

#[inline]
unsafe fn bits(p: *mut png_struct, offset: usize, clear: u32, set: u32) {
    put(p, offset, (get::<u32, _>(p, offset) & !clear) | set);
}

#[inline]
unsafe fn has(p: *const png_struct, mask: u32) -> bool {
    get::<u32, _>(p, TRANSFORMS) & mask != 0
}

unsafe fn rtran_ok(p: *mut png_struct, need_ihdr: bool) -> bool {
    if p.is_null() {
        return false;
    }
    if get::<u32, _>(p, FLAGS) & ROW_INIT != 0 {
        png_app_error(p, c"invalid after png_start_read_image or png_read_update_info".as_ptr());
    } else if need_ihdr && get::<u32, _>(p, MODE) & HAVE_IHDR == 0 {
        png_app_error(p, c"invalid before the PNG header has been read".as_ptr());
    } else {
        bits(p, FLAGS, 0, DETECT_UNINITIALIZED);
        return true;
    }
    false
}

#[no_mangle]
pub unsafe extern "C" fn png_set_crc_action(p: *mut png_struct, critical: i32, ancillary: i32) {
    if p.is_null() {
        return;
    }
    match critical {
        5 => (),
        3 => bits(p, FLAGS, 0x0c00, 0x0400),
        4 => bits(p, FLAGS, 0x0c00, 0x0c00),
        _ => {
            if critical == 2 {
                png_warning(p, c"Can't discard critical data on CRC error".as_ptr());
            }
            bits(p, FLAGS, 0x0c00, 0);
        }
    }
    match ancillary {
        5 => (),
        3 => bits(p, FLAGS, 0x0300, 0x0100),
        4 => bits(p, FLAGS, 0x0300, 0x0300),
        1 => bits(p, FLAGS, 0x0300, 0x0200),
        _ => bits(p, FLAGS, 0x0300, 0),
    }
}

macro_rules! transform_setters {
    ($($name:ident => $mask:expr),+ $(,)?) => {$(
        #[no_mangle]
        pub unsafe extern "C" fn $name(p: *mut png_struct) {
            if rtran_ok(p, false) {
                bits(p, TRANSFORMS, 0, $mask);
            }
        }
    )+};
}

transform_setters! {
    png_set_scale_16 => SCALE_16,
    png_set_strip_16 => STRIP_16,
    png_set_strip_alpha => STRIP_ALPHA,
    png_set_expand => EXPAND | EXPAND_TRNS,
    png_set_palette_to_rgb => EXPAND | EXPAND_TRNS,
    png_set_expand_gray_1_2_4_to_8 => EXPAND,
    png_set_tRNS_to_alpha => EXPAND | EXPAND_TRNS,
    png_set_expand_16 => EXPAND_16 | EXPAND | EXPAND_TRNS,
}

#[no_mangle]
pub unsafe extern "C" fn png_set_gray_to_rgb(p: *mut png_struct) {
    if rtran_ok(p, false) {
        png_set_expand_gray_1_2_4_to_8(p);
        bits(p, TRANSFORMS, 0, GRAY_TO_RGB);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_background_fixed(
    p: *mut png_struct,
    color: *const png_color_16,
    gamma_code: i32,
    need_expand: i32,
    gamma: i32,
) {
    if !rtran_ok(p, false) || color.is_null() {
        return;
    }
    if gamma_code == 0 {
        png_warning(p, c"Application must supply a known background gamma".as_ptr());
        return;
    }
    bits(p, TRANSFORMS, ENCODE_ALPHA, COMPOSE | STRIP_ALPHA);
    bits(p, FLAGS, OPTIMIZE_ALPHA, 0);
    ptr::copy(color, field::<png_color_16, _>(p, BACKGROUND).cast_mut(), 1);
    put(p, BG_GAMMA, gamma);
    put(p, BG_TYPE, gamma_code as u8);
    bits(p, TRANSFORMS, BG_EXPAND, if need_expand != 0 { BG_EXPAND } else { 0 });
}

#[no_mangle]
pub unsafe extern "C" fn png_set_background(
    p: *mut png_struct,
    color: *const png_color_16,
    gamma_code: i32,
    need_expand: i32,
    gamma: f64,
) {
    let gamma = png_fixed(p, gamma, c"png_set_background".as_ptr());
    png_set_background_fixed(p, color, gamma_code, need_expand, gamma);
}

fn translate_gamma(value: i32, screen: bool) -> i32 {
    match (value, screen) {
        (-1 | -100000, true) => 220000,
        (-1 | -100000, false) => 45455,
        (-2 | -50000, true) => 151724,
        (-2 | -50000, false) => 65909,
        _ => value,
    }
}

unsafe fn convert_gamma(p: *mut png_struct, mut value: f64) -> i32 {
    if value > 0.0 && value < 128.0 {
        value *= 100000.0;
    }
    value = (value + 0.5).floor();
    if value > 2147483647.0 || value < -2147483647.0 {
        png_fixed_error(p, c"gamma value".as_ptr());
    }
    if value.is_nan() { i32::MIN } else { value as i32 }
}

unsafe fn unsupported_gamma(p: *mut png_struct, gamma: i32, warn: bool) -> bool {
    if (1000..=10000000).contains(&gamma) {
        return false;
    }
    if warn {
        png_app_warning(p, c"gamma out of supported range".as_ptr());
    } else {
        png_app_error(p, c"gamma out of supported range".as_ptr());
    }
    true
}

#[no_mangle]
pub unsafe extern "C" fn png_set_alpha_mode_fixed(
    p: *mut png_struct,
    mode: i32,
    output_gamma: i32,
) {
    if !rtran_ok(p, false) {
        return;
    }
    let output_gamma = translate_gamma(output_gamma, true);
    if unsupported_gamma(p, output_gamma, false) {
        return;
    }
    let mut file_gamma: i32 = get(p, DEFAULT_GAMMA);
    if file_gamma == 0 {
        file_gamma = png_reciprocal(output_gamma);
        put(p, DEFAULT_GAMMA, file_gamma);
    }
    if !(0..=3).contains(&mode) {
        png_error(p, c"invalid alpha mode".as_ptr());
    }
    bits(p, TRANSFORMS, ENCODE_ALPHA, if mode == 3 { ENCODE_ALPHA } else { 0 });
    bits(p, FLAGS, OPTIMIZE_ALPHA, if mode == 2 { OPTIMIZE_ALPHA } else { 0 });
    put(p, SCREEN_GAMMA, if mode == 1 { 100000 } else { output_gamma });
    if mode != 0 {
        field::<u8, _>(p, BACKGROUND).cast_mut().write_bytes(0, 10);
        put(p, BG_GAMMA, file_gamma);
        put(p, BG_TYPE, 2u8);
        bits(p, TRANSFORMS, BG_EXPAND, 0);
        if has(p, COMPOSE) {
            png_error(p, c"conflicting calls to set alpha mode and background".as_ptr());
        }
        bits(p, TRANSFORMS, 0, COMPOSE);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_alpha_mode(p: *mut png_struct, mode: i32, gamma: f64) {
    png_set_alpha_mode_fixed(p, mode, convert_gamma(p, gamma));
}

#[no_mangle]
pub unsafe extern "C" fn png_set_gamma_fixed(p: *mut png_struct, screen: i32, file: i32) {
    if !rtran_ok(p, false) {
        return;
    }
    let screen = translate_gamma(screen, true);
    let file = translate_gamma(file, false);
    if file <= 0 {
        png_app_error(p, c"invalid file gamma in png_set_gamma".as_ptr());
    }
    if screen <= 0 {
        png_app_error(p, c"invalid screen gamma in png_set_gamma".as_ptr());
    }
    if unsupported_gamma(p, file, true) || unsupported_gamma(p, screen, true) {
        return;
    }
    put(p, FILE_GAMMA, file);
    put(p, SCREEN_GAMMA, screen);
}

#[no_mangle]
pub unsafe extern "C" fn png_set_gamma(p: *mut png_struct, screen: f64, file: f64) {
    let file = convert_gamma(p, file);
    let screen = convert_gamma(p, screen);
    png_set_gamma_fixed(p, screen, file);
}

#[no_mangle]
pub unsafe extern "C" fn png_set_rgb_to_gray_fixed(
    p: *mut png_struct,
    action: i32,
    red: i32,
    green: i32,
) {
    if !rtran_ok(p, true) {
        return;
    }
    let mask = match action {
        1 => RGB_TO_GRAY,
        2 => RGB_GRAY_WARN,
        3 => RGB_GRAY_ERR,
        _ => png_error(p, c"invalid error action to rgb_to_gray".as_ptr()),
    };
    bits(p, TRANSFORMS, 0, mask);
    if get::<u8, _>(p, COLOR) == INDEXED {
        bits(p, TRANSFORMS, 0, EXPAND);
    }
    if red >= 0 && green >= 0 {
        if red as i64 + green as i64 <= 100000 {
            put(p, RED_COEFF, (red as u32 * 32768 / 100000) as u16);
            put(p, GREEN_COEFF, (green as u32 * 32768 / 100000) as u16);
            put(p, GRAY_COEFF_SET, 1u8);
        } else {
            png_app_warning(p, c"ignoring out of range rgb_to_gray coefficients".as_ptr());
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_rgb_to_gray(
    p: *mut png_struct,
    action: i32,
    red: f64,
    green: f64,
) {
    let green = png_fixed(p, green, c"rgb to gray green coefficient".as_ptr());
    let red = png_fixed(p, red, c"rgb to gray red coefficient".as_ptr());
    png_set_rgb_to_gray_fixed(p, action, red, green);
}

#[no_mangle]
pub unsafe extern "C" fn png_set_read_user_transform_fn(
    p: *mut png_struct,
    callback: png_user_transform_ptr,
) {
    bits(p, TRANSFORMS, 0, USER_TRANSFORM);
    put(p, USER_FN, callback);
}

#[repr(C)]
struct DistanceNode {
    next: *mut DistanceNode,
    left: u8,
    right: u8,
}

fn color_distance(a: png_color, b: png_color) -> usize {
    a.red.abs_diff(b.red) as usize
        + a.green.abs_diff(b.green) as usize
        + a.blue.abs_diff(b.blue) as usize
}

unsafe fn quantize_histogram(
    p: *mut png_struct,
    palette: *mut png_color,
    count: usize,
    limit: usize,
    histogram: *const u16,
    full: bool,
) {
    let sort = png_malloc(p, count).cast::<u8>();
    for i in 0..count {
        *sort.add(i) = i as u8;
    }
    for i in (limit..count).rev() {
        let mut done = true;
        for j in 0..i {
            let a = sort.add(j);
            let b = a.add(1);
            if *histogram.add(*a as usize) < *histogram.add(*b as usize) {
                ptr::swap(a, b);
                done = false;
            }
        }
        if done {
            break;
        }
    }

    let mut j = count;
    for i in 0..limit {
        if *sort.add(i) as usize >= limit {
            loop {
                j -= 1;
                if (*sort.add(j) as usize) < limit {
                    break;
                }
            }
            if full {
                *palette.add(i) = *palette.add(j);
            } else {
                ptr::swap(palette.add(i), palette.add(j));
                let map: *mut u8 = get(p, QUANTIZE_INDEX);
                *map.add(j) = i as u8;
                *map.add(i) = j as u8;
            }
        }
    }
    if !full {
        let map: *mut u8 = get(p, QUANTIZE_INDEX);
        for i in 0..count {
            let index = *map.add(i) as usize;
            if index >= limit {
                let color = *palette.add(index);
                let mut best = 0;
                let mut distance = color_distance(color, *palette);
                for k in 1..limit {
                    let d = color_distance(color, *palette.add(k));
                    if d < distance {
                        best = k;
                        distance = d;
                    }
                }
                *map.add(i) = best as u8;
            }
        }
    }
    png_free(p, sort.cast());
}

unsafe fn quantize_pairs(
    p: *mut png_struct,
    palette: *mut png_color,
    count: usize,
    limit: usize,
    full: bool,
) {
    let positions = png_malloc(p, count).cast::<u8>();
    put(p, INDEX_TO_PALETTE, positions);
    let indices = png_malloc(p, count).cast::<u8>();
    put(p, PALETTE_TO_INDEX, indices);
    for i in 0..count {
        *positions.add(i) = i as u8;
        *indices.add(i) = i as u8;
    }
    const BUCKETS: usize = 769;
    let buckets = png_calloc(p, BUCKETS * std::mem::size_of::<*mut DistanceNode>())
        .cast::<*mut DistanceNode>();
    let mut n = count;
    let mut max_distance = 96;
    let mut node: *mut DistanceNode = ptr::null_mut();

    while n > limit {
        for i in 0..n - 1 {
            for j in i + 1..n {
                let d = color_distance(*palette.add(i), *palette.add(j));
                if d <= max_distance {
                    node = png_malloc_warn(p, std::mem::size_of::<DistanceNode>()).cast();
                    if node.is_null() {
                        break;
                    }
                    node.write(DistanceNode {
                        next: *buckets.add(d),
                        left: *indices.add(i),
                        right: *indices.add(j),
                    });
                    *buckets.add(d) = node;
                }
            }
            if node.is_null() {
                break;
            }
        }

        if !node.is_null() {
            'buckets: for d in 0..=max_distance.min(BUCKETS - 1) {
                let mut item = *buckets.add(d);
                while !item.is_null() {
                    let left = (*item).left as usize;
                    let right = (*item).right as usize;
                    if (*positions.add(left) as usize) < n
                        && (*positions.add(right) as usize) < n
                    {
                        let (remove, keep) = if n & 1 != 0 { (left, right) } else { (right, left) };
                        n -= 1;
                        let removed_position = *positions.add(remove);
                        *palette.add(removed_position as usize) = *palette.add(n);
                        if !full {
                            let map: *mut u8 = get(p, QUANTIZE_INDEX);
                            for k in 0..count {
                                let m = map.add(k);
                                if *m == removed_position {
                                    *m = *positions.add(keep);
                                }
                                if *m as usize == n {
                                    *m = removed_position;
                                }
                            }
                        }
                        *positions.add(*indices.add(n) as usize) = removed_position;
                        *indices.add(removed_position as usize) = *indices.add(n);
                        *positions.add(remove) = n as u8;
                        *indices.add(n) = remove as u8;
                        if n <= limit {
                            break 'buckets;
                        }
                    }
                    item = (*item).next;
                }
            }
        }

        for i in 0..BUCKETS {
            let bucket = buckets.add(i);
            let mut item = *bucket;
            while !item.is_null() {
                node = (*item).next;
                png_free(p, item.cast());
                item = node;
            }
            *bucket = ptr::null_mut();
        }
        max_distance = (max_distance + 96).min(BUCKETS - 1);
    }
    png_free(p, buckets.cast());
    png_free(p, indices.cast());
    png_free(p, positions.cast());
    put(p, PALETTE_TO_INDEX, ptr::null_mut::<u8>());
    put(p, INDEX_TO_PALETTE, ptr::null_mut::<u8>());
}

unsafe fn build_palette_lookup(p: *mut png_struct, palette: *const png_color, count: usize) {
    const ENTRIES: usize = 1 << 15;
    let lookup = png_calloc(p, ENTRIES).cast::<u8>();
    put(p, PALETTE_LOOKUP, lookup);
    let distance = png_malloc(p, ENTRIES).cast::<u8>();
    distance.write_bytes(0xff, ENTRIES);
    for i in 0..count {
        let color = *palette.add(i);
        let r = color.red >> 3;
        let g = color.green >> 3;
        let b = color.blue >> 3;
        for ir in 0u8..32 {
            let dr = ir.abs_diff(r);
            for ig in 0u8..32 {
                let dg = ig.abs_diff(g);
                for ib in 0u8..32 {
                    let db = ib.abs_diff(b);
                    let d = dr.max(dg).max(db) + dr + dg + db;
                    let index = ((ir as usize) << 10) | ((ig as usize) << 5) | ib as usize;
                    if d < *distance.add(index) {
                        *distance.add(index) = d;
                        *lookup.add(index) = i as u8;
                    }
                }
            }
        }
    }
    png_free(p, distance.cast());
}

#[no_mangle]
pub unsafe extern "C" fn png_set_quantize(
    p: *mut png_struct,
    palette: *mut png_color,
    num_palette: i32,
    maximum_colors: i32,
    histogram: *const u16,
    full_quantize: i32,
) {
    if !rtran_ok(p, false) || palette.is_null() {
        return;
    }
    bits(p, TRANSFORMS, 0, QUANTIZE);
    let full = full_quantize != 0;
    if !full {
        png_free(p, get::<*mut c_void, _>(p, QUANTIZE_INDEX));
        put(p, QUANTIZE_INDEX, ptr::null_mut::<u8>());
        let map = png_malloc(p, 256).cast::<u8>();
        put(p, QUANTIZE_INDEX, map);
        for i in 0..256 {
            *map.add(i) = i as u8;
        }
    }
    let mut count = num_palette as usize;
    if num_palette > maximum_colors {
        let limit = maximum_colors as usize;
        if histogram.is_null() {
            quantize_pairs(p, palette, count, limit, full);
        } else {
            quantize_histogram(p, palette, count, limit, histogram, full);
        }
        count = limit;
    }
    if get::<*mut png_color, _>(p, PALETTE).is_null() {
        let dest = png_calloc(p, 256 * std::mem::size_of::<png_color>()).cast::<png_color>();
        put(p, PALETTE, dest);
        ptr::copy_nonoverlapping(palette, dest, count);
    }
    put(p, NUM_PALETTE, count as u16);
    if full {
        build_palette_lookup(p, palette, count);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_resolve_file_gamma(p: *const png_struct) -> i32 {
    for offset in [FILE_GAMMA, CHUNK_GAMMA, DEFAULT_GAMMA] {
        let gamma: i32 = get(p, offset);
        if gamma != 0 {
            return gamma;
        }
    }
    let screen: i32 = get(p, SCREEN_GAMMA);
    if screen != 0 { png_reciprocal(screen) } else { 0 }
}

unsafe fn init_gamma(p: *mut png_struct) {
    let mut file = png_resolve_file_gamma(p);
    let mut screen: i32 = get(p, SCREEN_GAMMA);
    let mut correct = false;
    if file > 0 {
        if screen > 0 {
            let mut product = 0;
            correct = png_muldiv(&mut product, file, screen, 100000) == 0
                || png_gamma_significant(product) != 0;
        } else {
            screen = png_reciprocal(file);
        }
    } else {
        file = 100000;
        screen = 100000;
    }
    put(p, FILE_GAMMA, file);
    put(p, SCREEN_GAMMA, screen);
    bits(p, TRANSFORMS, GAMMA_TRANSFORM, if correct { GAMMA_TRANSFORM } else { 0 });
}

#[inline]
unsafe fn rgb16(p: *const png_struct, offset: usize) -> [u16; 3] {
    get(p, offset + 2)
}

#[inline]
unsafe fn put_rgb16(p: *mut png_struct, offset: usize, rgb: [u16; 3]) {
    put(p, offset + 2, rgb);
}

#[inline]
fn components(color: png_color) -> [u8; 3] {
    [color.red, color.green, color.blue]
}

#[inline]
fn color([red, green, blue]: [u8; 3]) -> png_color {
    png_color { red, green, blue }
}

unsafe fn init_palette(p: *mut png_struct) {
    let n = get::<u16, _>(p, NUM_TRANS) as usize;
    let alpha: *mut u8 = get(p, TRANS_ALPHA);
    let mut transparent = false;
    let mut partial = false;
    for i in 0..n {
        match *alpha.add(i) {
            255 => (),
            0 => transparent = true,
            _ => {
                transparent = true;
                partial = true;
                break;
            }
        }
    }
    if !partial {
        bits(p, TRANSFORMS, ENCODE_ALPHA, 0);
        bits(p, FLAGS, OPTIMIZE_ALPHA, 0);
        if !transparent {
            bits(p, TRANSFORMS, COMPOSE | BG_EXPAND, 0);
        }
    }
    if has(p, BG_EXPAND) && has(p, EXPAND) {
        let index = get::<u8, _>(p, BACKGROUND) as usize;
        let palette: *const png_color = get(p, PALETTE);
        put_rgb16(p, BACKGROUND, components(*palette.add(index)).map(u16::from));
        if has(p, INVERT_ALPHA) && !has(p, EXPAND_TRNS) {
            for i in 0..n {
                *alpha.add(i) = 255 - *alpha.add(i);
            }
        }
    }
}

unsafe fn init_rgb(p: *mut png_struct, color_type: u8) {
    if color_type & ALPHA == 0 {
        bits(p, TRANSFORMS, ENCODE_ALPHA, 0);
        bits(p, FLAGS, OPTIMIZE_ALPHA, 0);
        if get::<u16, _>(p, NUM_TRANS) == 0 {
            bits(p, TRANSFORMS, COMPOSE | BG_EXPAND, 0);
        }
    }
    if has(p, BG_EXPAND) && has(p, EXPAND) && color_type & RGB == 0 {
        let scale = match get::<u8, _>(p, DEPTH) {
            1 => 255u16,
            2 => 85,
            4 => 17,
            _ => 1,
        };
        let gray = get::<u16, _>(p, BACKGROUND + 8).wrapping_mul(scale);
        put_rgb16(p, BACKGROUND, [gray; 3]);
        if !has(p, EXPAND_TRNS) {
            let trans = get::<u16, _>(p, TRANS_COLOR + 8).wrapping_mul(scale);
            put_rgb16(p, TRANS_COLOR, [trans; 3]);
        }
    }
}

#[inline]
fn blend(v: u16, alpha: u16, back: u16, depth: u8) -> u16 {
    let max = if depth == 16 { 65535u32 } else { 255u32 };
    let a = alpha as u32;
    let t = (v as u32 * a)
        .wrapping_add(back as u32 * (max - a))
        .wrapping_add((max + 1) / 2);
    let t = if depth == 16 { t } else { t & 0xffff };
    (t.wrapping_add(t >> depth) >> depth) as u16 & max as u16
}

unsafe fn background_exponents(p: *mut png_struct, palette: bool) -> (i32, i32) {
    let screen = get(p, SCREEN_GAMMA);
    match get::<u8, _>(p, BG_TYPE) {
        1 => (screen, 100000),
        2 | 3 => {
            let offset = if get::<u8, _>(p, BG_TYPE) == 2 { FILE_GAMMA } else { BG_GAMMA };
            let gamma = get(p, offset);
            (png_reciprocal(gamma), png_reciprocal2(gamma, screen))
        }
        _ if palette => (100000, 100000),
        _ => png_error(p, c"invalid background gamma type".as_ptr()),
    }
}

unsafe fn compose_palette_gamma(p: *mut png_struct) {
    let palette: *mut png_color = get(p, PALETTE);
    let count = get::<u16, _>(p, NUM_PALETTE) as usize;
    let num_trans = get::<u16, _>(p, NUM_TRANS) as usize;
    let alpha: *const u8 = get(p, TRANS_ALPHA);
    let table: *const u8 = get(p, GAMMA);
    let to_linear: *const u8 = get(p, TO_1);
    let from_linear: *const u8 = get(p, FROM_1);
    let bg = rgb16(p, BACKGROUND);
    let (back, linear) = if get::<u8, _>(p, BG_TYPE) == 2 {
        (bg.map(|v| *table.add(v as usize)), bg.map(|v| *to_linear.add(v as usize)))
    } else {
        let (g, gs) = background_exponents(p, true);
        let back = if png_gamma_significant(gs) != 0 {
            bg.map(|v| png_gamma_8bit_correct(v as u32, gs))
        } else {
            bg.map(|v| v as u8)
        };
        let linear = if png_gamma_significant(g) != 0 {
            bg.map(|v| png_gamma_8bit_correct(v as u32, g))
        } else {
            bg.map(|v| v as u8)
        };
        (back, linear)
    };
    for i in 0..count {
        let a = if i < num_trans { *alpha.add(i) } else { 255 };
        let entry = palette.add(i);
        if a == 0 {
            *entry = color(back);
        } else if a == 255 {
            *entry = color(components(*entry).map(|v| *table.add(v as usize)));
        } else {
            let v = components(*entry);
            let mut out = [0; 3];
            for c in 0..3 {
                let sample = *to_linear.add(v[c] as usize);
                let w = if get::<u32, _>(p, FLAGS) & OPTIMIZE_ALPHA != 0 {
                    (sample as usize * a as usize + 128) / 255
                } else {
                    blend(sample as u16, a as u16, linear[c] as u16, 8) as usize
                };
                out[c] = *from_linear.add(w);
            }
            *entry = color(out);
        }
    }
    bits(p, TRANSFORMS, COMPOSE | GAMMA_TRANSFORM, 0);
    bits(p, FLAGS, OPTIMIZE_ALPHA, 0);
}

unsafe fn correct_background(p: *mut png_struct) {
    let (g, gs) = background_exponents(p, false);
    let g_sig = png_gamma_significant(g) != 0;
    let gs_sig = png_gamma_significant(gs) != 0;
    let mut gray: u16 = get(p, BACKGROUND + 8);
    if g_sig {
        put(p, BACKGROUND_1 + 8, png_gamma_correct(p, gray as u32, g));
    }
    if gs_sig {
        gray = png_gamma_correct(p, gray as u32, gs);
        put(p, BACKGROUND + 8, gray);
    }
    let rgb = rgb16(p, BACKGROUND);
    if rgb != [gray; 3] {
        if g_sig {
            put_rgb16(p, BACKGROUND_1, rgb.map(|v| png_gamma_correct(p, v as u32, g)));
        }
        if gs_sig {
            put_rgb16(p, BACKGROUND, rgb.map(|v| png_gamma_correct(p, v as u32, gs)));
        }
    } else {
        put_rgb16(p, BACKGROUND_1, [get(p, BACKGROUND_1 + 8); 3]);
        put_rgb16(p, BACKGROUND, [gray; 3]);
    }
    put(p, BG_TYPE, 1u8);
}

unsafe fn compose_palette_plain(p: *mut png_struct) {
    let palette: *mut png_color = get(p, PALETTE);
    let alpha: *const u8 = get(p, TRANS_ALPHA);
    let back = rgb16(p, BACKGROUND).map(|v| v as u8);
    for i in 0..get::<u16, _>(p, NUM_TRANS) as usize {
        let a = *alpha.add(i);
        if a == 0 {
            *palette.add(i) = color(back);
        } else if a != 255 {
            let mut v = components(*palette.add(i));
            for c in 0..3 {
                v[c] = blend(v[c] as u16, a as u16, back[c] as u16, 8) as u8;
            }
            *palette.add(i) = color(v);
        }
    }
    bits(p, TRANSFORMS, COMPOSE, 0);
}

#[no_mangle]
pub unsafe extern "C" fn png_init_read_transformations(p: *mut png_struct) {
    init_gamma(p);
    if has(p, STRIP_ALPHA) && !has(p, COMPOSE) {
        bits(p, TRANSFORMS, BG_EXPAND | ENCODE_ALPHA | EXPAND_TRNS, 0);
        bits(p, FLAGS, OPTIMIZE_ALPHA, 0);
        put(p, NUM_TRANS, 0u16);
    }
    if png_gamma_significant(get(p, SCREEN_GAMMA)) == 0 {
        bits(p, TRANSFORMS, ENCODE_ALPHA, 0);
        bits(p, FLAGS, OPTIMIZE_ALPHA, 0);
    }
    if has(p, RGB_TO_GRAY) {
        png_set_rgb_coefficients(p);
    }
    let color_type: u8 = get(p, COLOR);
    if has(p, BG_EXPAND) {
        if color_type & RGB == 0 {
            bits(p, MODE, 0, BACKGROUND_IS_GRAY);
        }
    } else if has(p, COMPOSE) && has(p, GRAY_TO_RGB) {
        let [r, g, b] = rgb16(p, BACKGROUND);
        if r == g && r == b {
            bits(p, MODE, 0, BACKGROUND_IS_GRAY);
            put(p, BACKGROUND + 8, r);
        }
    }
    if color_type == INDEXED {
        init_palette(p);
    } else {
        init_rgb(p, color_type);
    }
    let depth: u8 = get(p, DEPTH);
    if has(p, COMPOSE) && !has(p, BG_EXPAND) {
        if depth != 16 && has(p, EXPAND_16) {
            for c in [2, 4, 6, 8] {
                let v = get::<u16, _>(p, BACKGROUND + c) as u32;
                put(p, BACKGROUND + c, ((v * 255 + 32895) >> 16) as u16);
            }
        }
        if depth == 16 && has(p, SCALE_16 | STRIP_16) {
            for c in [2, 4, 6, 8] {
                let v = get::<u16, _>(p, BACKGROUND + c);
                put(p, BACKGROUND + c, v.wrapping_mul(257));
            }
        }
    }
    ptr::copy_nonoverlapping(
        field::<png_color_16, _>(p, BACKGROUND),
        field::<png_color_16, _>(p, BACKGROUND_1).cast_mut(),
        1,
    );

    let sig_file_or_screen = || {
        png_gamma_significant(get(p, FILE_GAMMA)) != 0
            || png_gamma_significant(get(p, SCREEN_GAMMA)) != 0
    };
    if has(p, GAMMA_TRANSFORM)
        || (has(p, RGB_TO_GRAY) && sig_file_or_screen())
        || (has(p, COMPOSE)
            && (sig_file_or_screen()
                || (get::<u8, _>(p, BG_TYPE) == 3
                    && png_gamma_significant(get(p, BG_GAMMA)) != 0)))
        || (has(p, ENCODE_ALPHA) && png_gamma_significant(get(p, SCREEN_GAMMA)) != 0)
    {
        png_build_gamma_table(p, depth as i32);
        if has(p, COMPOSE) {
            if has(p, RGB_TO_GRAY) {
                png_warning(p, c"libpng does not support gamma+background+rgb_to_gray".as_ptr());
            }
            if get::<u8, _>(p, COLOR) == INDEXED {
                compose_palette_gamma(p);
            } else {
                correct_background(p);
            }
        } else if get::<u8, _>(p, COLOR) == INDEXED && (!has(p, EXPAND) || !has(p, RGB_TO_GRAY)) {
            let palette: *mut png_color = get(p, PALETTE);
            let table: *const u8 = get(p, GAMMA);
            for i in 0..get::<u16, _>(p, NUM_PALETTE) as usize {
                let entry = palette.add(i);
                *entry = color(components(*entry).map(|v| *table.add(v as usize)));
            }
            bits(p, TRANSFORMS, GAMMA_TRANSFORM, 0);
        }
    } else if has(p, COMPOSE) && color_type == INDEXED {
        compose_palette_plain(p);
    }

    if has(p, SHIFT) && !has(p, EXPAND) && get::<u8, _>(p, COLOR) == INDEXED {
        bits(p, TRANSFORMS, SHIFT, 0);
        let palette: *mut png_color = get(p, PALETTE);
        let count = get::<u16, _>(p, NUM_PALETTE) as usize;
        for c in 0..3 {
            let sig = get::<u8, _>(p, SIG_BIT + c);
            if (1..8).contains(&sig) {
                for i in 0..count {
                    *palette.add(i).cast::<u8>().add(c) >>= 8 - sig;
                }
            }
        }
    }
}

#[inline]
fn rowbytes(width: u32, pixel_depth: u8) -> usize {
    let w = width as usize;
    let d = pixel_depth as usize;
    if d >= 8 { w * (d >> 3) } else { (w * d + 7) >> 3 }
}

#[no_mangle]
pub unsafe extern "C" fn png_read_transform_info(p: *mut png_struct, info: *mut png_info) {
    let mut ct = get::<u8, _>(info, 37);
    let mut depth = get::<u8, _>(info, 36);
    let palette: *const png_color = get(p, PALETTE);
    if ct == INDEXED {
        let dest: *mut png_color = get(info, 24);
        if !dest.is_null() && !palette.is_null() {
            ptr::copy(palette, dest, 256);
        }
    }
    if has(p, EXPAND) {
        let trans = get::<u16, _>(p, NUM_TRANS) != 0;
        if ct == INDEXED {
            ct = if trans { RGBA } else { RGB };
            depth = 8;
            put(info, 37, ct);
            put(info, 36, depth);
            put(info, 34, 0u16);
            if palette.is_null() {
                png_error(p, c"Palette is NULL in indexed image".as_ptr());
            }
        } else {
            if trans && has(p, EXPAND_TRNS) {
                ct |= ALPHA;
            }
            depth = depth.max(8);
            put(info, 34, 0u16);
        }
    }
    if has(p, COMPOSE) {
        ptr::copy_nonoverlapping(
            field::<png_color_16, _>(p, BACKGROUND),
            field::<png_color_16, _>(info, 162).cast_mut(),
            1,
        );
    }
    put(info, 344, get::<i32, _>(p, FILE_GAMMA));
    if depth == 16 && has(p, SCALE_16 | STRIP_16) {
        depth = 8;
    }
    if has(p, GRAY_TO_RGB) {
        ct |= RGB;
    }
    if has(p, RGB_TO_GRAY) {
        ct &= !RGB;
    }
    if has(p, QUANTIZE)
        && matches!(ct, RGB | RGBA)
        && !get::<*const u8, _>(p, PALETTE_LOOKUP).is_null()
        && depth == 8
    {
        ct = INDEXED;
    }
    if has(p, EXPAND_16) && depth == 8 && ct != INDEXED {
        depth = 16;
    }
    if has(p, PACK) && depth < 8 {
        depth = 8;
    }
    let mut channels: u8 = if ct != INDEXED && ct & RGB != 0 { 3 } else { 1 };
    if has(p, STRIP_ALPHA) {
        ct &= !ALPHA;
        put(info, 34, 0u16);
    }
    if ct & ALPHA != 0 {
        channels += 1;
    }
    if has(p, FILLER) && matches!(ct, RGB | GRAY) {
        channels += 1;
        if has(p, ADD_ALPHA) {
            ct |= ALPHA;
        }
    }
    if has(p, USER_TRANSFORM) {
        let ud: u8 = get(p, USER_DEPTH);
        let uc: u8 = get(p, USER_CHANNELS);
        if ud != 0 {
            depth = ud;
        }
        if uc != 0 {
            channels = uc;
        }
    }
    let pixel_depth = channels.wrapping_mul(depth);
    put(info, 36, depth);
    put(info, 37, ct);
    put(info, 41, channels);
    put(info, 42, pixel_depth);
    put(info, 16, rowbytes(get(info, 0), pixel_depth));
    put(p, INFO_ROWBYTES, rowbytes(get(p, WIDTH), pixel_depth));
}

#[inline]
fn update_row(r: &mut png_row_info) {
    r.pixel_depth = r.channels.wrapping_mul(r.bit_depth);
    r.rowbytes = rowbytes(r.width, r.pixel_depth);
}

#[inline]
unsafe fn sample(row: *const u8, i: usize, depth: u8) -> u16 {
    if depth == 16 {
        let q = row.add(i * 2);
        u16::from_be_bytes([*q, *q.add(1)])
    } else {
        *row.add(i) as u16
    }
}

#[inline]
unsafe fn store(row: *mut u8, i: usize, depth: u8, value: u16) {
    if depth == 16 {
        let q = row.add(i * 2);
        let [hi, lo] = value.to_be_bytes();
        *q = hi;
        *q.add(1) = lo;
    } else {
        *row.add(i) = value as u8;
    }
}

#[inline]
fn packed_position(i: usize, depth: u8) -> (usize, u8, u8) {
    let start = i * depth as usize;
    (start >> 3, (8 - depth) - (start & 7) as u8, ((1u16 << depth) - 1) as u8)
}

unsafe fn unpack(r: &mut png_row_info, row: *mut u8, scale: bool) {
    let d = r.bit_depth;
    if d >= 8 {
        return;
    }
    if matches!(d, 1 | 2 | 4) {
        for i in (0..r.width as usize).rev() {
            let (byte, shift, mask) = packed_position(i, d);
            let v = (*row.add(byte) >> shift) & mask;
            *row.add(i) = if scale { v * (255 / mask) } else { v };
        }
    }
    r.bit_depth = 8;
    update_row(r);
}

unsafe fn expand_palette(p: *mut png_struct, r: &mut png_row_info, row: *mut u8) {
    if r.bit_depth < 8 {
        unpack(r, row, false);
    }
    if r.bit_depth != 8 {
        return;
    }
    let palette: *const png_color = get(p, PALETTE);
    let alpha: *const u8 = get(p, TRANS_ALPHA);
    let n = get::<u16, _>(p, NUM_TRANS) as usize;
    let channels = if n > 0 { 4 } else { 3 };
    for i in (0..r.width as usize).rev() {
        let index = *row.add(i) as usize;
        let dest = row.add(i * channels);
        if n > 0 {
            *dest.add(3) = if index < n { *alpha.add(index) } else { 255 };
        }
        dest.cast::<png_color>().write(*palette.add(index));
    }
    r.color_type = if n > 0 { RGBA } else { RGB };
    r.channels = channels as u8;
    update_row(r);
}

unsafe fn expand_samples(p: *mut png_struct, r: &mut png_row_info, row: *mut u8) {
    let d = r.bit_depth;
    let trns = get::<u16, _>(p, NUM_TRANS) != 0 && has(p, EXPAND_TRNS);
    if r.color_type == GRAY && d < 8 {
        unpack(r, row, true);
    }
    if !trns || !matches!(r.color_type, GRAY | RGB) {
        return;
    }
    let n = if r.color_type == GRAY { 1 } else { 3 };
    let mut key = if n == 1 { [get(p, TRANS_COLOR + 8), 0, 0] } else { rgb16(p, TRANS_COLOR) };
    if n == 1 && matches!(d, 1 | 2 | 4) {
        let max = (1u16 << d) - 1;
        key[0] = (key[0] & max) * (255 / max);
    }
    let d = r.bit_depth;
    let opaque = if d == 16 { 65535 } else { 255 };
    for i in (0..r.width as usize).rev() {
        let mut values = [0; 3];
        let mut equal = true;
        for j in 0..n {
            values[j] = sample(row, i * n + j, d);
            equal &= values[j] == (key[j] & opaque);
        }
        let dest = i * (n + 1);
        store(row, dest + n, d, if equal { 0 } else { opaque });
        for j in 0..n {
            store(row, dest + j, d, values[j]);
        }
    }
    r.color_type |= ALPHA;
    r.channels = (n + 1) as u8;
    update_row(r);
}

unsafe fn gray_to_rgb(r: &mut png_row_info, row: *mut u8) {
    if r.bit_depth < 8 || r.color_type & RGB != 0 {
        return;
    }
    let alpha = r.color_type == GRAY_ALPHA;
    let src_channels = if alpha { 2 } else { 1 };
    let dst_channels = src_channels + 2;
    for i in (0..r.width as usize).rev() {
        let src = i * src_channels;
        let dst = i * dst_channels;
        let v = sample(row, src, r.bit_depth);
        if alpha {
            let a = sample(row, src + 1, r.bit_depth);
            store(row, dst + 3, r.bit_depth, a);
        }
        for j in 0..3 {
            store(row, dst + j, r.bit_depth, v);
        }
    }
    r.channels = r.channels.wrapping_add(2);
    r.color_type |= RGB;
    update_row(r);
}

#[derive(Clone, Copy)]
enum GammaTable {
    Byte(*const u8),
    Word(*const *const u16, u32),
}

impl GammaTable {
    unsafe fn load(p: *const png_struct, d: u8, byte: usize, word: usize) -> Self {
        if d == 16 {
            Self::Word(get(p, word), get::<i32, _>(p, GAMMA_SHIFT) as u32)
        } else {
            Self::Byte(get(p, byte))
        }
    }

    fn present(self) -> bool {
        match self {
            Self::Byte(t) => !t.is_null(),
            Self::Word(t, _) => !t.is_null(),
        }
    }

    unsafe fn map(self, v: u16) -> u16 {
        match self {
            Self::Byte(t) if !t.is_null() => *t.add(v as usize) as u16,
            Self::Word(t, shift) if !t.is_null() => {
                *(*t.add(((v & 255) >> shift) as usize)).add((v >> 8) as usize)
            }
            _ => v,
        }
    }
}

unsafe fn rgb_to_gray(p: *mut png_struct, r: &mut png_row_info, row: *mut u8) -> bool {
    if r.color_type & 1 != 0 || r.color_type & RGB == 0 {
        return false;
    }
    let red = get::<u16, _>(p, RED_COEFF) as u32;
    let green = get::<u16, _>(p, GREEN_COEFF) as u32;
    let blue = 32768u32.wrapping_sub(red).wrapping_sub(green);
    let d = r.bit_depth;
    let gamma = GammaTable::load(p, d, GAMMA, GAMMA_16);
    let linear = GammaTable::load(p, d, TO_1, TO_1_16);
    let encoded = GammaTable::load(p, d, FROM_1, FROM_1_16);
    let with_gamma = linear.present() && encoded.present();
    let alpha = r.color_type & ALPHA != 0;
    let step = if alpha { 4 } else { 3 };
    let mut error = false;
    for i in 0..r.width as usize {
        let src = i * step;
        let dst = i * (step - 2);
        let v = [sample(row, src, d), sample(row, src + 1, d), sample(row, src + 2, d)];
        let equal = v == [v[0]; 3];
        error |= !equal;
        let gray = if equal && (with_gamma || d == 8) {
            if with_gamma { gamma.map(v[0]) } else { v[0] }
        } else {
            let [a, b, c] = if with_gamma { v.map(|s| linear.map(s)) } else { v };
            let bias = if with_gamma || d == 16 { 16384 } else { 0 };
            let w = (red.wrapping_mul(a as u32)
                .wrapping_add(green.wrapping_mul(b as u32))
                .wrapping_add(blue.wrapping_mul(c as u32))
                .wrapping_add(bias) >> 15) as u16;
            if with_gamma { encoded.map(w) } else { w }
        };
        store(row, dst, d, gray);
        if alpha {
            let a = sample(row, src + 3, d);
            store(row, dst + 1, d, a);
        }
    }
    r.channels -= 2;
    r.color_type &= !RGB;
    update_row(r);
    error
}

unsafe fn compose_row(p: *mut png_struct, r: &png_row_info, row: *mut u8) {
    if !matches!(r.color_type, GRAY | RGB | GRAY_ALPHA | RGBA) {
        return;
    }
    let d = r.bit_depth;
    let gamma = GammaTable::load(p, d, GAMMA, GAMMA_16);
    if d < 8 {
        if r.color_type == GRAY && matches!(d, 1 | 2 | 4) {
            let key: u16 = get(p, TRANS_COLOR + 8);
            let back: u16 = get(p, BACKGROUND + 8);
            for i in 0..r.width as usize {
                let (byte, shift, mask) = packed_position(i, d);
                let q = row.add(byte);
                let v = (*q >> shift) & mask;
                let out = if v as u16 == key {
                    back
                } else if d != 1 && gamma.present() {
                    gamma.map((v * (255 / mask)) as u16) >> (8 - d)
                } else {
                    continue;
                };
                *q = (*q & !(mask << shift)) | ((out << shift) as u8);
            }
        }
        return;
    }

    let rgb = r.color_type & RGB != 0;
    let alpha = r.color_type & ALPHA != 0;
    let n = if rgb { 3 } else { 1 };
    let bg = if rgb { rgb16(p, BACKGROUND) } else { [get(p, BACKGROUND + 8); 3] };
    let linear_bg = if rgb { rgb16(p, BACKGROUND_1) } else { [get(p, BACKGROUND_1 + 8); 3] };
    let key = if rgb { rgb16(p, TRANS_COLOR) } else { [get(p, TRANS_COLOR + 8); 3] };
    let linear = GammaTable::load(p, d, TO_1, TO_1_16);
    let encoded = GammaTable::load(p, d, FROM_1, FROM_1_16);
    let with_gamma = gamma.present() && linear.present() && encoded.present();
    let optimize = get::<u32, _>(p, FLAGS) & OPTIMIZE_ALPHA != 0;
    let max = if d == 16 { 65535 } else { 255 };
    let step = n + usize::from(alpha);

    for i in 0..r.width as usize {
        let start = i * step;
        let mut v = [0; 3];
        let mut transparent = true;
        for c in 0..n {
            v[c] = sample(row, start + c, d);
            transparent &= v[c] == key[c];
        }
        let a = if alpha { sample(row, start + n, d) } else { max };
        for c in 0..n {
            let out = if !alpha {
                if transparent { bg[c] } else { gamma.map(v[c]) }
            } else if a == 0 {
                bg[c]
            } else if a == max {
                if with_gamma { gamma.map(v[c]) } else { v[c] }
            } else if with_gamma {
                let w = blend(linear.map(v[c]), a, linear_bg[c], d);
                if optimize { w } else { encoded.map(w) }
            } else {
                blend(v[c], a, bg[c], d)
            };
            store(row, start + c, d, out);
        }
    }
}

unsafe fn gamma_row(p: *mut png_struct, r: &png_row_info, row: *mut u8) {
    if !matches!(r.color_type, GRAY | GRAY_ALPHA | RGB | RGBA) {
        return;
    }
    let d = r.bit_depth;
    let table = GammaTable::load(p, d, GAMMA, GAMMA_16);
    if !table.present() {
        return;
    }
    if d >= 8 {
        let n = if r.color_type & RGB != 0 { 3 } else { 1 };
        let step = n + usize::from(r.color_type & ALPHA != 0);
        for i in 0..r.width as usize {
            for c in 0..n {
                let index = i * step + c;
                store(row, index, d, table.map(sample(row, index, d)));
            }
        }
    } else if r.color_type == GRAY && matches!(d, 2 | 4) {
        let mask = ((1u16 << d) - 1) as u8;
        for i in 0..rowbytes(r.width, d) {
            let q = row.add(i);
            let v = *q;
            let mut out = 0;
            for shift in (0..8).step_by(d as usize) {
                let sample = ((v >> shift) & mask) * (255 / mask);
                out |= ((table.map(sample as u16) as u8) >> (8 - d)) << shift;
            }
            *q = out;
        }
    }
}

unsafe fn encode_alpha(p: *mut png_struct, r: &png_row_info, row: *mut u8) {
    let d = r.bit_depth;
    if r.color_type & ALPHA != 0 && matches!(d, 8 | 16) {
        let table = GammaTable::load(p, d, FROM_1, FROM_1_16);
        if table.present() {
            let channels = if r.color_type & RGB != 0 { 4 } else { 2 };
            for i in 0..r.width as usize {
                let index = i * channels + channels - 1;
                store(row, index, d, table.map(sample(row, index, d)));
            }
            return;
        }
    }
    png_warning(p, c"png_do_encode_alpha: unexpected call".as_ptr());
}

unsafe fn reduce_16(r: &mut png_row_info, row: *mut u8, scale: bool) {
    if r.bit_depth != 16 {
        return;
    }
    for i in 0..r.rowbytes / 2 {
        let v = row.add(i * 2);
        let hi = *v as i32;
        *row.add(i) = if scale {
            (hi + (((*v.add(1) as i32 - hi + 128) * 65535) >> 24)) as u8
        } else {
            hi as u8
        };
    }
    r.bit_depth = 8;
    update_row(r);
}

unsafe fn quantize_row(p: *mut png_struct, r: &mut png_row_info, row: *mut u8) {
    if r.bit_depth != 8 {
        return;
    }
    let lookup: *const u8 = get(p, PALETTE_LOOKUP);
    let map: *const u8 = get(p, QUANTIZE_INDEX);
    match r.color_type {
        RGB | RGBA if !lookup.is_null() => {
            let step = if r.color_type == RGB { 3 } else { 4 };
            for i in 0..r.width as usize {
                let src = row.add(i * step);
                let index = (((*src as usize) >> 3) << 10)
                    | (((*src.add(1) as usize) >> 3) << 5)
                    | ((*src.add(2) as usize) >> 3);
                *row.add(i) = *lookup.add(index);
            }
            r.color_type = INDEXED;
            r.channels = 1;
            update_row(r);
        }
        INDEXED if !map.is_null() => {
            for i in 0..r.width as usize {
                let q = row.add(i);
                *q = *map.add(*q as usize);
            }
        }
        _ => (),
    }
}

unsafe fn expand_16(r: &mut png_row_info, row: *mut u8) {
    if r.bit_depth == 8 && r.color_type != INDEXED {
        for i in (0..r.rowbytes).rev() {
            let v = *row.add(i);
            *row.add(2 * i) = v;
            *row.add(2 * i + 1) = v;
        }
        r.rowbytes *= 2;
        r.bit_depth = 16;
        r.pixel_depth = r.channels.wrapping_mul(16);
    }
}

unsafe fn unshift(p: *mut png_struct, r: &png_row_info, row: *mut u8) {
    if r.color_type == INDEXED {
        return;
    }
    let d = r.bit_depth;
    let mut shifts = [0u8; 4];
    let mut n = if r.color_type & RGB != 0 { 3 } else { 1 };
    let shift = |i| {
        let sig: u8 = get(p, SHIFT_BITS + i);
        if sig > 0 && sig < d { d - sig } else { 0 }
    };
    if n == 3 {
        for c in 0..3 {
            shifts[c] = shift(c);
        }
    } else {
        shifts[0] = shift(3);
    }
    if r.color_type & ALPHA != 0 {
        shifts[n] = shift(4);
        n += 1;
    }
    if shifts == [0; 4] {
        return;
    }
    match d {
        2 => {
            for i in 0..r.rowbytes {
                *row.add(i) = (*row.add(i) >> 1) & 0x55;
            }
        }
        4 => {
            let mask = 0x0f >> shifts[0];
            let mask = mask | (mask << 4);
            for i in 0..r.rowbytes {
                *row.add(i) = (*row.add(i) >> shifts[0]) & mask;
            }
        }
        8 | 16 => {
            for i in 0..(r.rowbytes / (d as usize >> 3)) {
                store(row, i, d, sample(row, i, d) >> shifts[i % n]);
            }
        }
        _ => (),
    }
}

unsafe fn add_filler(p: *mut png_struct, r: &mut png_row_info, row: *mut u8) {
    if !matches!(r.color_type, GRAY | RGB) || !matches!(r.bit_depth, 8 | 16) {
        return;
    }
    let filler = get::<u16, _>(p, FILLER_VALUE);
    let after = get::<u32, _>(p, FLAGS) & FILLER_AFTER != 0;
    let n = if r.color_type == GRAY { 1 } else { 3 };
    let d = r.bit_depth;
    let bytes = (d >> 3) as usize;
    for i in (0..r.width as usize).rev() {
        let src = i * n;
        let dst = i * (n + 1);
        let color_start = dst + usize::from(!after);
        if color_start != src {
            ptr::copy(row.add(src * bytes), row.add(color_start * bytes), n * bytes);
        }
        store(row, if after { dst + n } else { dst }, d, filler);
    }
    r.channels = (n + 1) as u8;
    update_row(r);
}

unsafe fn invert_alpha(r: &png_row_info, row: *mut u8) {
    let channels = match r.color_type {
        GRAY_ALPHA => 2,
        RGBA => 4,
        _ => return,
    };
    let d = if r.bit_depth == 8 { 8 } else { 16 };
    let max = if d == 8 { 255 } else { 65535 };
    for i in 0..r.width as usize {
        let index = i * channels + channels - 1;
        store(row, index, d, max - sample(row, index, d));
    }
}

unsafe fn swap_alpha(r: &png_row_info, row: *mut u8) {
    let channels = match r.color_type {
        GRAY_ALPHA => 2,
        RGBA => 4,
        _ => return,
    };
    let d = if r.bit_depth == 8 { 8 } else { 16 };
    for i in 0..r.width as usize {
        let start = i * channels;
        let alpha = sample(row, start + channels - 1, d);
        for j in (1..channels).rev() {
            store(row, start + j, d, sample(row, start + j - 1, d));
        }
        store(row, start, d, alpha);
    }
}

#[inline]
unsafe fn row_data(p: *mut png_struct) -> *mut u8 {
    get::<*mut u8, _>(p, ROW_BUF).add(1)
}

#[no_mangle]
pub unsafe extern "C" fn png_do_read_transformations(p: *mut png_struct, r: *mut png_row_info) {
    if get::<*mut u8, _>(p, ROW_BUF).is_null() {
        png_error(p, c"NULL row buffer".as_ptr());
    }
    let flags = get::<u32, _>(p, FLAGS);
    if flags & DETECT_UNINITIALIZED != 0 && flags & ROW_INIT == 0 {
        png_error(p, c"Uninitialized row".as_ptr());
    }

    if has(p, EXPAND) {
        if (*r).color_type == INDEXED {
            expand_palette(p, &mut *r, row_data(p));
        } else {
            expand_samples(p, &mut *r, row_data(p));
        }
    }
    if has(p, STRIP_ALPHA) && !has(p, COMPOSE) && matches!((*r).color_type, RGBA | GRAY_ALPHA) {
        png_do_strip_channel(r, row_data(p), 0);
    }
    if has(p, RGB_TO_GRAY) && rgb_to_gray(p, &mut *r, row_data(p)) {
        put(p, GRAY_STATUS, 1u8);
        if get::<u32, _>(p, TRANSFORMS) & RGB_TO_GRAY == RGB_GRAY_WARN {
            png_warning(p, c"png_do_rgb_to_gray found nongray pixel".as_ptr());
        }
        if get::<u32, _>(p, TRANSFORMS) & RGB_TO_GRAY == RGB_GRAY_ERR {
            png_error(p, c"png_do_rgb_to_gray found nongray pixel".as_ptr());
        }
    }
    if has(p, GRAY_TO_RGB) && get::<u32, _>(p, MODE) & BACKGROUND_IS_GRAY == 0 {
        gray_to_rgb(&mut *r, row_data(p));
    }
    if has(p, COMPOSE) {
        compose_row(p, &*r, row_data(p));
    }
    if has(p, GAMMA_TRANSFORM)
        && !has(p, RGB_TO_GRAY)
        && !(has(p, COMPOSE) && (get::<u16, _>(p, NUM_TRANS) != 0 || get::<u8, _>(p, COLOR) & ALPHA != 0))
        && get::<u8, _>(p, COLOR) != INDEXED
    {
        gamma_row(p, &*r, row_data(p));
    }
    if has(p, STRIP_ALPHA) && has(p, COMPOSE) && matches!((*r).color_type, RGBA | GRAY_ALPHA) {
        png_do_strip_channel(r, row_data(p), 0);
    }
    if has(p, ENCODE_ALPHA) && (*r).color_type & ALPHA != 0 {
        encode_alpha(p, &*r, row_data(p));
    }
    if has(p, SCALE_16) {
        reduce_16(&mut *r, row_data(p), true);
    }
    if has(p, STRIP_16) {
        reduce_16(&mut *r, row_data(p), false);
    }
    if has(p, QUANTIZE) {
        quantize_row(p, &mut *r, row_data(p));
    }
    if has(p, EXPAND_16) {
        expand_16(&mut *r, row_data(p));
    }
    if has(p, GRAY_TO_RGB) && get::<u32, _>(p, MODE) & BACKGROUND_IS_GRAY != 0 {
        gray_to_rgb(&mut *r, row_data(p));
    }
    if has(p, INVERT_MONO) {
        png_do_invert(r, row_data(p));
    }
    if has(p, INVERT_ALPHA) {
        invert_alpha(&*r, row_data(p));
    }
    if has(p, SHIFT) {
        unshift(p, &*r, row_data(p));
    }
    if has(p, PACK) {
        unpack(&mut *r, row_data(p), false);
    }
    if (*r).color_type == INDEXED && get::<i32, _>(p, PALETTE_MAX) >= 0 {
        png_do_check_palette_indexes(p, r);
    }
    if has(p, BGR) {
        png_do_bgr(r, row_data(p));
    }
    if has(p, PACKSWAP) {
        png_do_packswap(r, row_data(p));
    }
    if has(p, FILLER) {
        add_filler(p, &mut *r, row_data(p));
    }
    if has(p, SWAP_ALPHA) {
        swap_alpha(&*r, row_data(p));
    }
    if has(p, SWAP) {
        png_do_swap(r, row_data(p));
    }
    if has(p, USER_TRANSFORM) {
        if let Some(callback) = get::<png_user_transform_ptr, _>(p, USER_FN) {
            callback(p, r, row_data(p));
        }
        let depth: u8 = get(p, USER_DEPTH);
        let channels: u8 = get(p, USER_CHANNELS);
        if depth != 0 {
            (*r).bit_depth = depth;
        }
        if channels != 0 {
            (*r).channels = channels;
        }
        update_row(&mut *r);
    }
}
