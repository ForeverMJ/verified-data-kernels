#![crate_type = "cdylib"]
#![allow(non_snake_case)]

use std::ffi::{c_char, c_int, c_void};
use std::ptr::{null, null_mut, read_unaligned};

// The caller supplies objects with the pinned Linux x86-64 layout. Pointers
// returned from those objects borrow their storage; no getter allocates it.
macro_rules! opaque {
    ($($name:ident),+ $(,)?) => {
        $(
            #[repr(C)]
            pub struct $name {
                _opaque: [u8; 0],
            }
        )+
    };
}

opaque!(
    PngStruct,
    PngInfo,
    PngColor,
    PngColor8,
    PngColor16,
    PngTime,
    PngText,
    PngSplt,
    PngUnknownChunk,
);

type Png = *const PngStruct;
type Info = *const PngInfo;
type PngMut = *mut PngStruct;
type InfoMut = *mut PngInfo;

const GAMA: u32 = 0x000001;
const SBIT: u32 = 0x000002;
const CHRM: u32 = 0x000004;
const PLTE: u32 = 0x000008;
const TRNS: u32 = 0x000010;
const BKGD: u32 = 0x000020;
const HIST: u32 = 0x000040;
const PHYS: u32 = 0x000080;
const OFFS: u32 = 0x000100;
const TIME: u32 = 0x000200;
const PCAL: u32 = 0x000400;
const SRGB: u32 = 0x000800;
const ICCP: u32 = 0x001000;
const SCAL: u32 = 0x004000;
const EXIF: u32 = 0x010000;
const CICP: u32 = 0x020000;
const CLLI: u32 = 0x040000;
const MDCV: u32 = 0x080000;
const ACTL: u32 = 0x100000;
const FCTL: u32 = 0x200000;

#[repr(C)]
struct Xy {
    red_x: i32,
    red_y: i32,
    green_x: i32,
    green_y: i32,
    blue_x: i32,
    blue_y: i32,
    white_x: i32,
    white_y: i32,
}

#[repr(C)]
struct Xyz {
    values: [i32; 9],
}

// Companion symbols are resolved by the host; this library has no libpng
// link directive and does not import any C getters.
extern "C" {
    fn png_XYZ_from_xy(xyz: *mut Xyz, xy: *const Xy) -> c_int;
    fn png_check_IHDR(
        png: Png,
        width: u32,
        height: u32,
        bit_depth: c_int,
        color_type: c_int,
        interlace_type: c_int,
        compression_type: c_int,
        filter_type: c_int,
    );
    fn png_fixed(png: Png, value: f64, name: *const c_char) -> i32;
    fn png_muldiv(result: *mut i32, a: i32, times: i32, divisor: i32) -> c_int;
    fn png_warning(png: Png, message: *const c_char);
    fn atof(value: *const c_char) -> f64;
}

#[inline]
unsafe fn field<T: Copy>(base: *const impl Sized, offset: usize) -> T {
    read_unaligned(base.cast::<u8>().add(offset).cast::<T>())
}

#[inline]
fn present(p: Png, i: Info) -> bool {
    !p.is_null() && !i.is_null()
}

#[inline]
unsafe fn valid(p: Png, i: Info, flag: u32) -> bool {
    present(p, i) && field::<u32>(i, 8) & flag != 0
}

macro_rules! put_field {
    ($out:ident, $base:expr, $offset:expr) => {
        if !$out.is_null() {
            $out.write(field($base, $offset));
        }
    };
}

macro_rules! put_byte_as_int {
    ($out:ident, $base:expr, $offset:expr) => {
        if !$out.is_null() {
            $out.write(field::<u8>($base, $offset) as c_int);
        }
    };
}

macro_rules! info_getters {
    ($mutability:tt; $($name:ident: $ty:ty = $offset:literal, $default:expr;)+) => {
        $(
            #[no_mangle]
            pub unsafe extern "C" fn $name(
                p: *$mutability PngStruct,
                i: *$mutability PngInfo,
            ) -> $ty {
                if present(p, i) { field(i, $offset) } else { $default }
            }
        )+
    };
}

info_getters! {
    const;
    png_get_image_width: u32 = 0, 0;
    png_get_image_height: u32 = 4, 0;
    png_get_rowbytes: usize = 16, 0;
    png_get_rows: *mut *mut u8 = 304, null_mut();
    png_get_bit_depth: u8 = 36, 0;
    png_get_color_type: u8 = 37, 0;
    png_get_compression_type: u8 = 38, 0;
    png_get_filter_type: u8 = 39, 0;
    png_get_interlace_type: u8 = 40, 0;
    png_get_channels: u8 = 41, 0;
}

info_getters! {
    mut;
    png_get_num_frames: u32 = 352, 0;
    png_get_num_plays: u32 = 356, 0;
    png_get_next_frame_width: u32 = 360, 0;
    png_get_next_frame_height: u32 = 364, 0;
    png_get_next_frame_x_offset: u32 = 368, 0;
    png_get_next_frame_y_offset: u32 = 372, 0;
    png_get_next_frame_delay_num: u16 = 376, 0;
    png_get_next_frame_delay_den: u16 = 378, 0;
    png_get_next_frame_dispose_op: u8 = 380, 0;
    png_get_next_frame_blend_op: u8 = 381, 0;
}

macro_rules! struct_getters {
    ($($name:ident: $ty:ty = $offset:literal, $default:expr;)+) => {
        $(
            #[no_mangle]
            pub unsafe extern "C" fn $name(p: Png) -> $ty {
                if p.is_null() { $default } else { field(p, $offset) }
            }
        )+
    };
}

struct_getters! {
    png_get_rgb_to_gray_status: u8 = 1000, 0;
    png_get_user_chunk_ptr: *mut c_void = 968, null_mut();
    png_get_user_width_max: u32 = 1116, 0;
    png_get_user_height_max: u32 = 1120, 0;
    png_get_chunk_cache_max: u32 = 1124, 0;
    png_get_chunk_malloc_max: usize = 1128, 0;
}

#[no_mangle]
pub unsafe extern "C" fn png_get_valid(p: Png, i: Info, flag: u32) -> u32 {
    if !present(p, i) || (flag == TRNS && field::<u16>(p, 616) == 0) {
        return 0;
    }
    field::<u32>(i, 8) & flag
}

#[no_mangle]
pub unsafe extern "C" fn png_get_signature(p: Png, i: Info) -> *const u8 {
    if present(p, i) { i.cast::<u8>().add(44) } else { null() }
}

#[no_mangle]
pub unsafe extern "C" fn png_get_IHDR(
    p: Png,
    i: Info,
    width: *mut u32,
    height: *mut u32,
    bit_depth: *mut c_int,
    color_type: *mut c_int,
    interlace_type: *mut c_int,
    compression_type: *mut c_int,
    filter_type: *mut c_int,
) -> u32 {
    if !present(p, i) {
        return 0;
    }
    put_field!(width, i, 0);
    put_field!(height, i, 4);
    put_byte_as_int!(bit_depth, i, 36);
    put_byte_as_int!(color_type, i, 37);
    put_byte_as_int!(compression_type, i, 38);
    put_byte_as_int!(filter_type, i, 39);
    put_byte_as_int!(interlace_type, i, 40);
    png_check_IHDR(
        p,
        field(i, 0),
        field(i, 4),
        field::<u8>(i, 36) as c_int,
        field::<u8>(i, 37) as c_int,
        field::<u8>(i, 40) as c_int,
        field::<u8>(i, 38) as c_int,
        field::<u8>(i, 39) as c_int,
    );
    1
}

#[no_mangle]
pub unsafe extern "C" fn png_get_PLTE(
    p: Png,
    i: InfoMut,
    palette: *mut *mut PngColor,
    num_palette: *mut c_int,
) -> u32 {
    if !valid(p, i, PLTE) || palette.is_null() {
        return 0;
    }
    palette.write(field(i, 24));
    num_palette.write(field::<u16>(i, 32) as c_int);
    PLTE
}

#[no_mangle]
pub unsafe extern "C" fn png_get_palette_max(p: Png, i: Info) -> c_int {
    if present(p, i) { field(p, 612) } else { -1 }
}

macro_rules! embedded_getter {
    ($name:ident, $ty:ty, $flag:ident, $offset:literal) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(p: Png, i: InfoMut, out: *mut *mut $ty) -> u32 {
            if !valid(p, i, $flag) || out.is_null() {
                return 0;
            }
            out.write(i.cast::<u8>().add($offset).cast::<$ty>());
            $flag
        }
    };
}

embedded_getter!(png_get_bKGD, PngColor16, BKGD, 162);
embedded_getter!(png_get_sBIT, PngColor8, SBIT, 136);
embedded_getter!(png_get_tIME, PngTime, TIME, 128);

#[no_mangle]
pub unsafe extern "C" fn png_get_hIST(p: Png, i: InfoMut, hist: *mut *mut u16) -> u32 {
    if !valid(p, i, HIST) || hist.is_null() {
        return 0;
    }
    hist.write(field(i, 208));
    HIST
}

#[no_mangle]
pub unsafe extern "C" fn png_get_eXIf_1(
    p: Png,
    i: Info,
    num_exif: *mut u32,
    exif: *mut *mut u8,
) -> u32 {
    if !valid(p, i, EXIF) || exif.is_null() {
        return 0;
    }
    num_exif.write(field(i, 196));
    exif.write(field(i, 200));
    EXIF
}

#[no_mangle]
pub unsafe extern "C" fn png_get_tRNS(
    p: Png,
    i: InfoMut,
    trans_alpha: *mut *mut u8,
    num_trans: *mut c_int,
    trans_color: *mut *mut PngColor16,
) -> u32 {
    if !valid(p, i, TRNS) {
        return 0;
    }
    let mut result = 0;
    if field::<u8>(i, 37) == 3 {
        if !trans_alpha.is_null() {
            trans_alpha.write(field(i, 144));
            result = TRNS;
        }
        if !trans_color.is_null() {
            trans_color.write(i.cast::<u8>().add(152).cast());
        }
    } else {
        if !trans_color.is_null() {
            trans_color.write(i.cast::<u8>().add(152).cast());
            result = TRNS;
        }
        if !trans_alpha.is_null() {
            trans_alpha.write(null_mut());
        }
    }
    if !num_trans.is_null() {
        num_trans.write(field::<u16>(i, 34) as c_int);
        result = TRNS;
    }
    result
}

#[no_mangle]
pub unsafe extern "C" fn png_get_text(
    p: Png,
    i: InfoMut,
    text: *mut *mut PngText,
    num_text: *mut c_int,
) -> c_int {
    if present(p, i) && field::<c_int>(i, 108) > 0 {
        put_field!(text, i, 120);
        put_field!(num_text, i, 108);
        return field(i, 108);
    }
    if !num_text.is_null() {
        num_text.write(0);
    }
    0
}

macro_rules! counted_array_getter {
    ($name:ident, $ty:ty, $array:literal, $count:literal) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(p: Png, i: InfoMut, out: *mut *mut $ty) -> c_int {
            if !present(p, i) || out.is_null() {
                return 0;
            }
            out.write(field(i, $array));
            field(i, $count)
        }
    };
}

counted_array_getter!(png_get_sPLT, PngSplt, 272, 280);
counted_array_getter!(png_get_unknown_chunks, PngUnknownChunk, 256, 264);

#[no_mangle]
pub unsafe extern "C" fn png_get_iCCP(
    p: Png,
    i: InfoMut,
    name: *mut *mut c_char,
    compression_type: *mut c_int,
    profile: *mut *mut u8,
    proflen: *mut u32,
) -> u32 {
    if !valid(p, i, ICCP) || name.is_null() || profile.is_null() || proflen.is_null() {
        return 0;
    }
    name.write(field(i, 56));
    profile.write(field(i, 64));
    let stored_profile: *const u8 = field::<*mut u8>(i, 64);
    proflen.write(u32::from_be_bytes(read_unaligned(stored_profile.cast::<[u8; 4]>())));
    if !compression_type.is_null() {
        compression_type.write(0);
    }
    ICCP
}

#[no_mangle]
pub unsafe extern "C" fn png_get_cICP(
    p: Png,
    i: Info,
    primaries: *mut u8,
    transfer: *mut u8,
    matrix: *mut u8,
    full_range: *mut u8,
) -> u32 {
    if !valid(p, i, CICP)
        || primaries.is_null()
        || transfer.is_null()
        || matrix.is_null()
        || full_range.is_null()
    {
        return 0;
    }
    primaries.write(field(i, 52));
    transfer.write(field(i, 53));
    matrix.write(field(i, 54));
    full_range.write(field(i, 55));
    CICP
}

macro_rules! component_getter {
    ($name:ident, $flag:ident; $($out:ident: $ty:ty = $offset:literal => $convert:expr),+ $(,)?) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(p: Png, i: Info, $($out: *mut $ty),+) -> u32 {
            if !valid(p, i, $flag) {
                return 0;
            }
            $(
                if !$out.is_null() {
                    $out.write(($convert)(field(i, $offset)));
                }
            )+
            $flag
        }
    };
}

fn identity<T>(x: T) -> T {
    x
}

fn scaled_fixed(x: i32) -> f64 {
    0.00001 * f64::from(x)
}

fn scaled_luminance(x: u32) -> f64 {
    f64::from(x) * 0.0001
}

fn mastering_xy_fixed(x: u16) -> i32 {
    i32::from(x) * 2
}

fn mastering_xy(x: u16) -> f64 {
    f64::from(x) * 0.00002
}

component_getter!(png_get_gAMA_fixed, GAMA; gamma: i32 = 344 => identity);
component_getter!(png_get_gAMA, GAMA; gamma: f64 = 344 => scaled_fixed);
component_getter!(png_get_sRGB, SRGB; intent: c_int = 348 => identity);

component_getter! {
    png_get_cHRM_fixed, CHRM;
    white_x: i32 = 336 => identity,
    white_y: i32 = 340 => identity,
    red_x: i32 = 312 => identity,
    red_y: i32 = 316 => identity,
    green_x: i32 = 320 => identity,
    green_y: i32 = 324 => identity,
    blue_x: i32 = 328 => identity,
    blue_y: i32 = 332 => identity,
}

component_getter! {
    png_get_cHRM, CHRM;
    white_x: f64 = 336 => scaled_fixed,
    white_y: f64 = 340 => scaled_fixed,
    red_x: f64 = 312 => scaled_fixed,
    red_y: f64 = 316 => scaled_fixed,
    green_x: f64 = 320 => scaled_fixed,
    green_y: f64 = 324 => scaled_fixed,
    blue_x: f64 = 328 => scaled_fixed,
    blue_y: f64 = 332 => scaled_fixed,
}

macro_rules! xyz_getter {
    ($name:ident, $ty:ty, $convert:expr) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(
            p: Png,
            i: Info,
            red_x: *mut $ty,
            red_y: *mut $ty,
            red_z: *mut $ty,
            green_x: *mut $ty,
            green_y: *mut $ty,
            green_z: *mut $ty,
            blue_x: *mut $ty,
            blue_y: *mut $ty,
            blue_z: *mut $ty,
        ) -> u32 {
            if !valid(p, i, CHRM) {
                return 0;
            }
            let mut xyz = Xyz { values: [0; 9] };
            if png_XYZ_from_xy(&mut xyz, i.cast::<u8>().add(312).cast()) != 0 {
                return 0;
            }
            let outputs = [
                red_x, red_y, red_z, green_x, green_y, green_z, blue_x, blue_y, blue_z,
            ];
            for (out, value) in outputs.into_iter().zip(xyz.values) {
                if !out.is_null() {
                    out.write(($convert)(value));
                }
            }
            CHRM
        }
    };
}

xyz_getter!(png_get_cHRM_XYZ, f64, scaled_fixed);
xyz_getter!(png_get_cHRM_XYZ_fixed, i32, identity);

component_getter! {
    png_get_cLLI_fixed, CLLI;
    max_cll: u32 = 76 => identity,
    max_fall: u32 = 80 => identity,
}

component_getter! {
    png_get_cLLI, CLLI;
    max_cll: f64 = 76 => scaled_luminance,
    max_fall: f64 = 80 => scaled_luminance,
}

component_getter! {
    png_get_mDCV_fixed, MDCV;
    white_x: i32 = 96 => mastering_xy_fixed,
    white_y: i32 = 98 => mastering_xy_fixed,
    red_x: i32 = 84 => mastering_xy_fixed,
    red_y: i32 = 86 => mastering_xy_fixed,
    green_x: i32 = 88 => mastering_xy_fixed,
    green_y: i32 = 90 => mastering_xy_fixed,
    blue_x: i32 = 92 => mastering_xy_fixed,
    blue_y: i32 = 94 => mastering_xy_fixed,
    max_dl: u32 = 100 => identity,
    min_dl: u32 = 104 => identity,
}

component_getter! {
    png_get_mDCV, MDCV;
    white_x: f64 = 96 => mastering_xy,
    white_y: f64 = 98 => mastering_xy,
    red_x: f64 = 84 => mastering_xy,
    red_y: f64 = 86 => mastering_xy,
    green_x: f64 = 88 => mastering_xy,
    green_y: f64 = 90 => mastering_xy,
    blue_x: f64 = 92 => mastering_xy,
    blue_y: f64 = 94 => mastering_xy,
    max_dl: f64 = 100 => scaled_luminance,
    min_dl: f64 = 104 => scaled_luminance,
}

unsafe fn get_phys(
    p: Png,
    i: Info,
    res_x: *mut u32,
    res_y: *mut u32,
    unit: *mut c_int,
    dpi: bool,
) -> u32 {
    if !valid(p, i, PHYS) {
        return 0;
    }
    let mut result = 0;
    if !res_x.is_null() {
        res_x.write(field(i, 184));
        result = PHYS;
    }
    if !res_y.is_null() {
        res_y.write(field(i, 188));
        result = PHYS;
    }
    if !unit.is_null() {
        unit.write(field::<u8>(i, 192) as c_int);
        result = PHYS;
        if dpi && unit.read() == 1 {
            if !res_x.is_null() {
                res_x.write((f64::from(res_x.read()) * 0.0254 + 0.50) as u32);
            }
            if !res_y.is_null() {
                res_y.write((f64::from(res_y.read()) * 0.0254 + 0.50) as u32);
            }
        }
    }
    result
}

#[no_mangle]
pub unsafe extern "C" fn png_get_pHYs(
    p: Png,
    i: Info,
    res_x: *mut u32,
    res_y: *mut u32,
    unit: *mut c_int,
) -> u32 {
    get_phys(p, i, res_x, res_y, unit, false)
}

#[no_mangle]
pub unsafe extern "C" fn png_get_pHYs_dpi(
    p: Png,
    i: Info,
    res_x: *mut u32,
    res_y: *mut u32,
    unit: *mut c_int,
) -> u32 {
    get_phys(p, i, res_x, res_y, unit, true)
}

#[no_mangle]
pub unsafe extern "C" fn png_get_pixels_per_meter(p: Png, i: Info) -> u32 {
    if valid(p, i, PHYS) && field::<u8>(i, 192) == 1 {
        let x = field::<u32>(i, 184);
        if x == field::<u32>(i, 188) {
            return x;
        }
    }
    0
}

macro_rules! unit_getter {
    ($name:ident, $ty:ty, $flag:ident, $unit_offset:literal, $unit:literal, $value:literal) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(p: Png, i: Info) -> $ty {
            if valid(p, i, $flag) && field::<u8>(i, $unit_offset) == $unit {
                field(i, $value)
            } else {
                0
            }
        }
    };
}

unit_getter!(png_get_x_pixels_per_meter, u32, PHYS, 192, 1, 184);
unit_getter!(png_get_y_pixels_per_meter, u32, PHYS, 192, 1, 188);
unit_getter!(png_get_x_offset_microns, i32, OFFS, 180, 1, 172);
unit_getter!(png_get_y_offset_microns, i32, OFFS, 180, 1, 176);
unit_getter!(png_get_x_offset_pixels, i32, OFFS, 180, 0, 172);
unit_getter!(png_get_y_offset_pixels, i32, OFFS, 180, 0, 176);

unsafe fn ppi_from_ppm(ppm: u32) -> u32 {
    let mut result = 0;
    if ppm <= i32::MAX as u32 && png_muldiv(&mut result, ppm as i32, 127, 5000) != 0 {
        return result as u32;
    }
    0
}

macro_rules! ppi_getter {
    ($name:ident, $ppm:ident) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(p: Png, i: Info) -> u32 {
            ppi_from_ppm($ppm(p, i))
        }
    };
}

ppi_getter!(png_get_pixels_per_inch, png_get_pixels_per_meter);
ppi_getter!(png_get_x_pixels_per_inch, png_get_x_pixels_per_meter);
ppi_getter!(png_get_y_pixels_per_inch, png_get_y_pixels_per_meter);

#[no_mangle]
pub unsafe extern "C" fn png_get_pixel_aspect_ratio(p: Png, i: Info) -> f32 {
    if valid(p, i, PHYS) {
        let x = field::<u32>(i, 184);
        if x != 0 {
            return field::<u32>(i, 188) as f32 / x as f32;
        }
    }
    0.0
}

#[no_mangle]
pub unsafe extern "C" fn png_get_pixel_aspect_ratio_fixed(p: Png, i: Info) -> i32 {
    if valid(p, i, PHYS) {
        let x = field::<u32>(i, 184);
        if x != 0 {
            let y = field::<u32>(i, 188);
            if y != 0 && x <= i32::MAX as u32 && y <= i32::MAX as u32 {
                let mut result = 0;
                if png_muldiv(&mut result, y as i32, 100000, x as i32) != 0 {
                    return result;
                }
            }
        }
    }
    0
}

unsafe fn fixed_inches_from_microns(p: Png, microns: i32) -> i32 {
    let mut result = 0;
    if png_muldiv(&mut result, microns, 500, 127) != 0 {
        return result;
    }
    png_warning(p, c"fixed point overflow ignored".as_ptr());
    0
}

macro_rules! inch_offset_getters {
    ($float:ident, $fixed:ident, $microns:ident) => {
        #[no_mangle]
        pub unsafe extern "C" fn $float(p: Png, i: Info) -> f32 {
            (f64::from($microns(p, i)) * 0.00003937) as f32
        }

        #[no_mangle]
        pub unsafe extern "C" fn $fixed(p: Png, i: Info) -> i32 {
            fixed_inches_from_microns(p, $microns(p, i))
        }
    };
}

inch_offset_getters!(
    png_get_x_offset_inches,
    png_get_x_offset_inches_fixed,
    png_get_x_offset_microns
);
inch_offset_getters!(
    png_get_y_offset_inches,
    png_get_y_offset_inches_fixed,
    png_get_y_offset_microns
);

#[no_mangle]
pub unsafe extern "C" fn png_get_oFFs(
    p: Png,
    i: Info,
    offset_x: *mut i32,
    offset_y: *mut i32,
    unit: *mut c_int,
) -> u32 {
    if !valid(p, i, OFFS) || offset_x.is_null() || offset_y.is_null() || unit.is_null() {
        return 0;
    }
    offset_x.write(field(i, 172));
    offset_y.write(field(i, 176));
    unit.write(field::<u8>(i, 180) as c_int);
    OFFS
}

#[no_mangle]
pub unsafe extern "C" fn png_get_pCAL(
    p: Png,
    i: InfoMut,
    purpose: *mut *mut c_char,
    x0: *mut i32,
    x1: *mut i32,
    calibration_type: *mut c_int,
    nparams: *mut c_int,
    units: *mut *mut c_char,
    params: *mut *mut *mut c_char,
) -> u32 {
    if !valid(p, i, PCAL)
        || purpose.is_null()
        || x0.is_null()
        || x1.is_null()
        || calibration_type.is_null()
        || nparams.is_null()
        || units.is_null()
        || params.is_null()
    {
        return 0;
    }
    purpose.write(field(i, 216));
    x0.write(field(i, 224));
    x1.write(field(i, 228));
    calibration_type.write(field::<u8>(i, 248) as c_int);
    nparams.write(field::<u8>(i, 249) as c_int);
    units.write(field(i, 232));
    params.write(field(i, 240));
    PCAL
}

#[no_mangle]
pub unsafe extern "C" fn png_get_sCAL(
    p: Png,
    i: Info,
    unit: *mut c_int,
    width: *mut f64,
    height: *mut f64,
) -> u32 {
    if !valid(p, i, SCAL) {
        return 0;
    }
    unit.write(field::<u8>(i, 284) as c_int);
    width.write(atof(field(i, 288)));
    height.write(atof(field(i, 296)));
    SCAL
}

#[no_mangle]
pub unsafe extern "C" fn png_get_sCAL_fixed(
    p: Png,
    i: Info,
    unit: *mut c_int,
    width: *mut i32,
    height: *mut i32,
) -> u32 {
    if !valid(p, i, SCAL) {
        return 0;
    }
    unit.write(field::<u8>(i, 284) as c_int);
    width.write(png_fixed(p, atof(field(i, 288)), c"sCAL width".as_ptr()));
    height.write(png_fixed(p, atof(field(i, 296)), c"sCAL height".as_ptr()));
    SCAL
}

#[no_mangle]
pub unsafe extern "C" fn png_get_sCAL_s(
    p: Png,
    i: Info,
    unit: *mut c_int,
    width: *mut *mut c_char,
    height: *mut *mut c_char,
) -> u32 {
    if !valid(p, i, SCAL) {
        return 0;
    }
    unit.write(field::<u8>(i, 284) as c_int);
    width.write(field(i, 288));
    height.write(field(i, 296));
    SCAL
}

#[no_mangle]
pub unsafe extern "C" fn png_get_compression_buffer_size(p: Png) -> usize {
    if p.is_null() {
        return 0;
    }
    let offset = if field::<u32>(p, 300) & 0x8000 != 0 { 1192 } else { 440 };
    field::<u32>(p, offset) as usize
}

#[no_mangle]
pub unsafe extern "C" fn png_get_io_state(p: Png) -> u32 {
    field(p, 1196)
}

#[no_mangle]
pub unsafe extern "C" fn png_get_io_chunk_type(p: Png) -> u32 {
    field(p, 544)
}

#[no_mangle]
pub unsafe extern "C" fn png_get_acTL(
    p: PngMut,
    i: InfoMut,
    num_frames: *mut u32,
    num_plays: *mut u32,
) -> u32 {
    if !valid(p, i, ACTL) || num_frames.is_null() || num_plays.is_null() {
        return 0;
    }
    num_frames.write(field(i, 352));
    num_plays.write(field(i, 356));
    1
}

#[no_mangle]
pub unsafe extern "C" fn png_get_next_frame_fcTL(
    p: PngMut,
    i: InfoMut,
    width: *mut u32,
    height: *mut u32,
    x_offset: *mut u32,
    y_offset: *mut u32,
    delay_num: *mut u16,
    delay_den: *mut u16,
    dispose_op: *mut u8,
    blend_op: *mut u8,
) -> u32 {
    if !valid(p, i, FCTL)
        || width.is_null()
        || height.is_null()
        || x_offset.is_null()
        || y_offset.is_null()
        || delay_num.is_null()
        || delay_den.is_null()
        || dispose_op.is_null()
        || blend_op.is_null()
    {
        return 0;
    }
    width.write(field(i, 360));
    height.write(field(i, 364));
    x_offset.write(field(i, 368));
    y_offset.write(field(i, 372));
    delay_num.write(field(i, 376));
    delay_den.write(field(i, 378));
    dispose_op.write(field(i, 380));
    blend_op.write(field(i, 381));
    1
}

#[no_mangle]
pub unsafe extern "C" fn png_get_first_frame_is_hidden(p: PngMut, _i: InfoMut) -> u8 {
    if p.is_null() {
        return 0;
    }
    (field::<u32>(p, 1016) & 1) as u8
}
