#![crate_type = "cdylib"]
#![allow(non_snake_case)]

use std::ffi::{c_char, c_int, c_ulong, c_void, CStr};
use std::mem::{offset_of, size_of};
use std::ptr::{addr_of, addr_of_mut, copy, copy_nonoverlapping, null, null_mut, read_unaligned, write_bytes};

type Filter = unsafe extern "C" fn(*mut PngRowInfo, *mut u8, *const u8);
type UserChunk = unsafe extern "C-unwind" fn(*mut PngStruct, *mut UnknownChunk) -> c_int;

#[repr(C)]
struct ZStream {
    next_in: *const u8,
    avail_in: u32,
    total_in: c_ulong,
    next_out: *mut u8,
    avail_out: u32,
    total_out: c_ulong,
    msg: *const c_char,
    state: *mut c_void,
    zalloc: Option<unsafe extern "C" fn(*mut c_void, u32, u32) -> *mut c_void>,
    zfree: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    opaque: *mut c_void,
    data_type: c_int,
    adler: c_ulong,
    reserved: c_ulong,
}

#[repr(C)]
struct UnknownChunk {
    name: [u8; 5],
    data: *mut u8,
    size: usize,
    location: u8,
}

#[repr(C)]
struct Color16 {
    index: u8,
    red: u16,
    green: u16,
    blue: u16,
    gray: u16,
}

#[repr(C)]
struct PngTime {
    year: u16,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
}

#[repr(C)]
struct PngText {
    compression: c_int,
    key: *mut c_char,
    text: *mut c_char,
    text_length: usize,
    itxt_length: usize,
    lang: *mut c_char,
    lang_key: *mut c_char,
}

#[repr(C)]
struct Splt {
    name: *mut c_char,
    depth: u8,
    entries: *mut [u16; 5],
    nentries: i32,
}

#[repr(C)]
pub struct PngRowInfo {
    width: u32,
    rowbytes: usize,
    color_type: u8,
    bit_depth: u8,
    channels: u8,
    pixel_depth: u8,
}

#[repr(C, align(8))]
pub struct PngStruct {
    _prefix: [u8; 296],
    user_transform_depth: u8,
    user_transform_channels: u8,
    mode: u32,
    flags: u32,
    transformations: u32,
    zowner: u32,
    zstream: ZStream,
    _compression: [u8; 72],
    chunks: u32,
    width: u32,
    height: u32,
    num_rows: u32,
    _usr_width: u32,
    rowbytes: usize,
    iwidth: u32,
    row_number: u32,
    chunk_name: u32,
    prev_row: *mut u8,
    row_buf: *mut u8,
    _write_rows: [u8; 16],
    info_rowbytes: usize,
    idat_size: u32,
    crc: u32,
    palette: *mut [u8; 3],
    num_palette: u16,
    _num_palette_max: c_int,
    num_trans: u16,
    _compression_byte: u8,
    _filter: u8,
    interlaced: u8,
    pass: u8,
    _do_filter: u8,
    color_type: u8,
    bit_depth: u8,
    _usr_bit_depth: u8,
    pixel_depth: u8,
    channels: u8,
    _usr_channels: u8,
    sig_bytes: u8,
    maximum_pixel_depth: u8,
    transformed_pixel_depth: u8,
    zstream_start: u8,
    _background_and_flush: [u8; 47],
    chromaticities: [i32; 8],
    _gamma_values: [u8; 12],
    chunk_gamma: i32,
    _gamma_tables: [u8; 56],
    sig_bit: [u8; 5],
    _shift_and_alpha: [u8; 19],
    trans_color: Color16,
    _progressive_and_quantize: [u8; 142],
    options: u32,
    _free_me_and_user_ptr: [u8; 12],
    read_user_chunk_fn: Option<UserChunk>,
    unknown_default: c_int,
    _chunk_list_and_mng: [u8; 24],
    filter_type: u8,
    apng_flags: u32,
    next_seq_num: u32,
    first_frame_width: u32,
    first_frame_height: u32,
    num_frames_read: u32,
    _apng_and_allocators: [u8; 52],
    big_row_buf: *mut u8,
    _target_palette: [u8; 16],
    compression_type: u8,
    _user_dimensions: [u8; 11],
    user_chunk_cache_max: u32,
    user_chunk_malloc_max: usize,
    unknown_chunk: UnknownChunk,
    old_big_row_buf_size: usize,
    read_buffer: *mut u8,
    read_buffer_size: usize,
    IDAT_read_size: u32,
    io_state: u32,
    big_prev_row: *mut u8,
    read_filter: [Option<Filter>; 4],
    _target_state: u32,
}

#[repr(C, align(8))]
pub struct PngInfo {
    width: u32,
    height: u32,
    valid: u32,
    _image_fields: [u8; 20],
    num_palette: u16,
    _format: [u8; 8],
    pixel_depth: u8,
    _spare: u8,
    signature: [u8; 8],
    _cicp: [u8; 4],
    iccp_name: *mut c_char,
    iccp_profile: *mut u8,
    iccp_proflen: u32,
    _metadata: [u8; 176],
    free_me: u32,
    _metadata_tail: [u8; 96],
    num_frames: u32,
    _num_plays: u32,
    next_frame_width: u32,
    next_frame_height: u32,
    _frame_tail: [u8; 16],
}

macro_rules! layout {
    ($ty:ty, $size:expr; $($field:ident = $offset:expr),* $(,)?) => {
        const _: () = {
            assert!(size_of::<$ty>() == $size);
            $(assert!(offset_of!($ty, $field) == $offset);)*
        };
    };
}

layout!(PngStruct, 1248;
    user_transform_depth = 296, user_transform_channels = 297,
    mode = 300, flags = 304, transformations = 308, zowner = 312, zstream = 320,
    chunks = 504, width = 508, height = 512, num_rows = 516,
    rowbytes = 528, iwidth = 536, row_number = 540, chunk_name = 544,
    prev_row = 552, row_buf = 560, info_rowbytes = 584, idat_size = 592,
    crc = 596, palette = 600, num_palette = 608, num_trans = 616,
    interlaced = 620, pass = 621, color_type = 623, bit_depth = 624,
    pixel_depth = 626, channels = 627, sig_bytes = 629, maximum_pixel_depth = 630,
    transformed_pixel_depth = 631, zstream_start = 632, chromaticities = 680,
    chunk_gamma = 724, sig_bit = 784, trans_color = 808, options = 960,
    read_user_chunk_fn = 976, unknown_default = 984, filter_type = 1012,
    apng_flags = 1016, next_seq_num = 1020, first_frame_width = 1024,
    first_frame_height = 1028, num_frames_read = 1032, big_row_buf = 1088,
    compression_type = 1112, user_chunk_cache_max = 1124,
    user_chunk_malloc_max = 1128, unknown_chunk = 1136,
    old_big_row_buf_size = 1168, read_buffer = 1176, read_buffer_size = 1184,
    IDAT_read_size = 1192, io_state = 1196, big_prev_row = 1200,
    read_filter = 1208, _target_state = 1240,
);
layout!(PngInfo, 384;
    width = 0, height = 4, valid = 8, num_palette = 32, pixel_depth = 42,
    signature = 44, iccp_name = 56, iccp_profile = 64, iccp_proflen = 72,
    free_me = 252, num_frames = 352, next_frame_width = 360, next_frame_height = 364,
);
layout!(ZStream, 112;
    next_in = 0, avail_in = 8, total_in = 16, next_out = 24, avail_out = 32,
    total_out = 40, msg = 48, state = 56, zalloc = 64, zfree = 72,
    opaque = 80, data_type = 88, adler = 96, reserved = 104,
);
layout!(PngRowInfo, 24; width = 0, rowbytes = 8, pixel_depth = 19);
layout!(UnknownChunk, 32; name = 0, data = 8, size = 16, location = 24);
layout!(Color16, 10; index = 0, red = 2, green = 4, blue = 6, gray = 8);
layout!(PngTime, 8; year = 0, second = 6);
layout!(PngText, 56; compression = 0, key = 8, text = 16, text_length = 24,
    itxt_length = 32, lang = 40, lang_key = 48);
layout!(Splt, 32; name = 0, depth = 8, entries = 16, nentries = 24);

#[link(name = "z")]
extern "C-unwind" {
    fn inflate(z: *mut ZStream, flush: c_int) -> c_int;
    fn inflateReset(z: *mut ZStream) -> c_int;
    fn inflateReset2(z: *mut ZStream, window: c_int) -> c_int;
    fn inflateInit2_(z: *mut ZStream, window: c_int, version: *const c_char, size: c_int) -> c_int;
}

extern "C-unwind" {
    fn png_error(p: *const PngStruct, message: *const c_char) -> !;
    fn png_warning(p: *const PngStruct, message: *const c_char);
    fn png_chunk_error(p: *const PngStruct, message: *const c_char) -> !;
    fn png_chunk_warning(p: *const PngStruct, message: *const c_char);
    fn png_chunk_benign_error(p: *const PngStruct, message: *const c_char);
    fn png_app_warning(p: *const PngStruct, message: *const c_char);
    fn png_read_data(p: *mut PngStruct, buf: *mut u8, len: usize);
    fn png_sig_cmp(sig: *const u8, start: usize, len: usize) -> c_int;
    fn png_reset_crc(p: *mut PngStruct);
    fn png_calculate_crc(p: *mut PngStruct, buf: *const u8, len: usize);
    fn png_malloc_base(p: *const PngStruct, len: usize) -> *mut c_void;
    fn png_malloc_warn(p: *const PngStruct, len: usize) -> *mut c_void;
    fn png_malloc(p: *const PngStruct, len: usize) -> *mut c_void;
    fn png_calloc(p: *const PngStruct, len: usize) -> *mut c_void;
    fn png_free(p: *const PngStruct, ptr: *mut c_void);
    fn png_free_data(p: *const PngStruct, i: *mut PngInfo, mask: u32, num: c_int);
    fn png_zstream_error(p: *mut PngStruct, ret: c_int);
    fn png_set_IHDR(p: *const PngStruct, i: *mut PngInfo, w: u32, h: u32,
        depth: c_int, color: c_int, interlace: c_int, compression: c_int, filter: c_int);
    fn png_set_PLTE(p: *mut PngStruct, i: *mut PngInfo, data: *const [u8; 3], n: c_int);
    fn png_set_gAMA_fixed(p: *const PngStruct, i: *mut PngInfo, gamma: i32);
    fn png_set_sBIT(p: *const PngStruct, i: *mut PngInfo, bits: *const [u8; 5]);
    fn png_set_cHRM_fixed(p: *const PngStruct, i: *mut PngInfo, wx: i32, wy: i32,
        rx: i32, ry: i32, gx: i32, gy: i32, bx: i32, by: i32);
    fn png_set_sRGB(p: *const PngStruct, i: *mut PngInfo, intent: c_int);
    fn png_icc_check_length(p: *const PngStruct, name: *const c_char, n: u32) -> c_int;
    fn png_icc_check_header(p: *const PngStruct, name: *const c_char, n: u32,
        profile: *const u8, color: c_int) -> c_int;
    fn png_icc_check_tag_table(p: *const PngStruct, name: *const c_char,
        n: u32, profile: *const u8) -> c_int;
    fn png_set_sPLT(p: *const PngStruct, i: *mut PngInfo, entry: *const Splt, n: c_int);
    fn png_set_tRNS(p: *mut PngStruct, i: *mut PngInfo, data: *const u8, n: c_int, color: *const Color16);
    fn png_set_bKGD(p: *const PngStruct, i: *mut PngInfo, color: *const Color16);
    fn png_set_cICP(p: *const PngStruct, i: *mut PngInfo, a: u8, b: u8, c: u8, d: u8);
    fn png_set_cLLI_fixed(p: *const PngStruct, i: *mut PngInfo, cll: u32, fall: u32);
    fn png_set_mDCV_fixed(p: *const PngStruct, i: *mut PngInfo, wx: i32, wy: i32,
        rx: i32, ry: i32, gx: i32, gy: i32, bx: i32, by: i32, max: u32, min: u32);
    fn png_set_eXIf_1(p: *const PngStruct, i: *mut PngInfo, n: u32, data: *mut u8);
    fn png_set_hIST(p: *const PngStruct, i: *mut PngInfo, hist: *const u16);
    fn png_set_pHYs(p: *const PngStruct, i: *mut PngInfo, x: u32, y: u32, unit: c_int);
    fn png_set_oFFs(p: *const PngStruct, i: *mut PngInfo, x: i32, y: i32, unit: c_int);
    fn png_set_pCAL(p: *const PngStruct, i: *mut PngInfo, purpose: *const c_char,
        x0: i32, x1: i32, kind: c_int, n: c_int, units: *const c_char, params: *mut *mut c_char);
    fn png_check_fp_number(s: *const c_char, len: usize, state: *mut c_int, at: *mut usize) -> c_int;
    fn png_set_sCAL_s(p: *const PngStruct, i: *mut PngInfo, unit: c_int,
        width: *const c_char, height: *const c_char);
    fn png_set_tIME(p: *const PngStruct, i: *mut PngInfo, time: *const PngTime);
    fn png_set_text_2(p: *const PngStruct, i: *mut PngInfo, text: *const PngText, count: c_int) -> c_int;
    fn png_set_acTL(p: *mut PngStruct, i: *mut PngInfo, frames: u32, plays: u32) -> u32;
    fn png_set_next_frame_fcTL(p: *mut PngStruct, i: *mut PngInfo, w: u32, h: u32,
        x: u32, y: u32, num: u16, den: u16, dispose: u8, blend: u8) -> u32;
    fn png_set_unknown_chunks(p: *const PngStruct, i: *mut PngInfo, chunk: *const UnknownChunk, n: c_int);
    fn png_init_read_transformations(p: *mut PngStruct);
    fn png_target_init_filter_functions(p: *mut PngStruct, bpp: u32);
}

const IHDR: u32 = 1;
const PLTE: u32 = 2;
const IDAT: u32 = 4;
const AFTER_IDAT: u32 = 8;
const IEND: u32 = 16;
const HAVE_ACTL: u32 = 0x10000;
const HAVE_FCTL: u32 = 0x20000;
const ZSTREAM_INITIALIZED: u32 = 2;
const ZSTREAM_ENDED: u32 = 8;
const ROW_INITIALIZED: u32 = 0x40;
const INTERLACE: u32 = 2;
const PACKSWAP: u32 = 0x10000;
const IDAT_NAME: u32 = u32::from_be_bytes(*b"IDAT");
const FDAT_NAME: u32 = u32::from_be_bytes(*b"fdAT");
const IEND_NAME: u32 = u32::from_be_bytes(*b"IEND");

const ERROR: c_int = 0;
const DISCARDED: c_int = 1;
const SAVED: c_int = 2;
const OK: c_int = 3;

const XSTART: [u32; 7] = [0, 4, 0, 2, 0, 1, 0];
const XINC: [u32; 7] = [8, 8, 4, 4, 2, 2, 1];
const YSTART: [u32; 7] = [0, 0, 4, 0, 2, 0, 1];
const YINC: [u32; 7] = [8, 8, 8, 4, 4, 2, 2];

#[inline]
fn rowbytes(depth: usize, width: usize) -> usize {
    if depth >= 8 { width * (depth >> 3) } else { (width * depth + 7) >> 3 }
}

#[inline]
fn pass_size(size: u32, start: u32, step: u32) -> u32 {
    size.wrapping_add(step - 1).wrapping_sub(start) / step
}

#[inline]
fn ancillary(name: u32) -> bool {
    name & 0x2000_0000 != 0
}

#[no_mangle]
pub unsafe extern "C" fn png_get_uint_32(buf: *const u8) -> u32 {
    u32::from_be(read_unaligned(buf.cast()))
}

#[no_mangle]
pub unsafe extern "C" fn png_get_uint_16(buf: *const u8) -> u16 {
    u16::from_be(read_unaligned(buf.cast()))
}

#[no_mangle]
pub unsafe extern "C" fn png_get_int_32(buf: *const u8) -> i32 {
    let n = png_get_uint_32(buf) as i32;
    if n == i32::MIN { 0 } else { n }
}

#[no_mangle]
pub unsafe extern "C" fn png_get_uint_31(p: *const PngStruct, buf: *const u8) -> u32 {
    let n = png_get_uint_32(buf);
    if n > 0x7fff_ffff {
        png_error(p, c"PNG unsigned integer out of range".as_ptr());
    }
    n
}

#[no_mangle]
pub unsafe extern "C" fn png_read_sig(p: *mut PngStruct, i: *mut PngInfo) {
    let checked = (*p).sig_bytes as usize;
    if checked >= 8 { return; }
    let count = 8 - checked;
    let sig = addr_of_mut!((*i).signature).cast::<u8>();
    (*p).io_state = 0x11;
    png_read_data(p, sig.add(checked), count);
    (*p).sig_bytes = 8;
    if png_sig_cmp(sig, checked, count) != 0 {
        if checked < 4 && png_sig_cmp(sig, checked, count - 4) != 0 {
            png_error(p, c"Not a PNG file".as_ptr());
        }
        png_error(p, c"PNG file corrupted by ASCII conversion".as_ptr());
    }
    if checked < 3 { (*p).mode |= 0x1000; }
}

fn check_chunk_name(mut name: u32) -> bool {
    name &= !0x2020_0020;
    let mut t = (name & !0x1f1f_1f1f) ^ 0x4040_4040;
    name = name.wrapping_sub(0x4141_4141);
    t |= name;
    name = name.wrapping_sub(0x1919_191a);
    t |= !name;
    t & 0xe0e0_e0e0 == 0
}

#[no_mangle]
pub unsafe extern "C" fn png_read_chunk_header(p: *mut PngStruct) -> u32 {
    let mut buf = [0; 8];
    (*p).io_state = 0x21;
    png_read_data(p, buf.as_mut_ptr(), 8);
    let len = png_get_uint_31(p, buf.as_ptr());
    let name = png_get_uint_32(buf.as_ptr().add(4));
    (*p).chunk_name = name;
    png_reset_crc(p);
    png_calculate_crc(p, buf.as_ptr().add(4), 4);
    if buf[0] >= 0x80 {
        png_chunk_error(p, c"bad header (invalid length)".as_ptr());
    }
    if !check_chunk_name(name) {
        png_chunk_error(p, c"bad header (invalid type)".as_ptr());
    }
    (*p).io_state = 0x41;
    len
}

#[no_mangle]
pub unsafe extern "C" fn png_crc_read(p: *mut PngStruct, buf: *mut u8, len: u32) {
    if !p.is_null() {
        png_read_data(p, buf, len as usize);
        png_calculate_crc(p, buf, len as usize);
    }
}

unsafe fn crc_finish(p: *mut PngStruct, mut skip: u32, mut as_ancillary: bool) -> c_int {
    let mut tmp = [0; 1024];
    while skip != 0 {
        let n = skip.min(tmp.len() as u32);
        skip -= n;
        png_crc_read(p, tmp.as_mut_ptr(), n);
    }
    if (*p).flags & 0x0800 != 0 { as_ancillary = false; }
    let need_crc = if as_ancillary || ancillary((*p).chunk_name) {
        (*p).flags & 0x0300 != 0x0300
    } else {
        (*p).flags & 0x0800 == 0
    };
    let mut crc = [0; 4];
    (*p).io_state = 0x81;
    png_read_data(p, crc.as_mut_ptr(), 4);
    if need_crc && u32::from_be_bytes(crc) != (*p).crc {
        let warn = if as_ancillary || ancillary((*p).chunk_name) {
            (*p).flags & 0x0200 == 0
        } else {
            (*p).flags & 0x0400 != 0
        };
        if !warn { png_chunk_error(p, c"CRC error".as_ptr()); }
        png_chunk_warning(p, c"CRC error".as_ptr());
        return 1;
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn png_crc_finish(p: *mut PngStruct, skip: u32) -> c_int {
    crc_finish(p, skip, false)
}

unsafe fn read_buffer(p: *mut PngStruct, size: usize) -> *mut u8 {
    if size > (*p).user_chunk_malloc_max { return null_mut(); }
    let mut b = (*p).read_buffer;
    if !b.is_null() && size > (*p).read_buffer_size {
        (*p).read_buffer = null_mut();
        (*p).read_buffer_size = 0;
        png_free(p, b.cast());
        b = null_mut();
    }
    if b.is_null() {
        b = png_malloc_base(p, size).cast();
        if !b.is_null() {
            write_bytes(b, 0, size);
            (*p).read_buffer = b;
            (*p).read_buffer_size = size;
        }
    }
    b
}

#[inline]
unsafe fn zstream(p: *mut PngStruct) -> *mut ZStream {
    addr_of_mut!((*p).zstream)
}

unsafe fn detach(p: *mut PngStruct) {
    let z = zstream(p);
    (*z).next_in = null();
    (*z).avail_in = 0;
    (*z).next_out = null_mut();
    (*z).avail_out = 0;
}

unsafe fn inflate_claim(p: *mut PngStruct, owner: u32) -> c_int {
    if (*p).zowner != 0 {
        let mut msg = [0u8; 64];
        msg[..4].copy_from_slice(&(*p).zowner.to_be_bytes());
        msg[4..18].copy_from_slice(b" using zstream");
        png_chunk_error(p, msg.as_ptr().cast());
    }
    let window = if ((*p).options >> 4) & 3 == 3 {
        (*p).zstream_start = 0;
        15
    } else {
        (*p).zstream_start = 1;
        0
    };
    detach(p);
    let z = zstream(p);
    let ret = if (*p).flags & ZSTREAM_INITIALIZED != 0 {
        inflateReset2(z, window)
    } else {
        let ret = inflateInit2_(z, window, c"1.3".as_ptr(), size_of::<ZStream>() as c_int);
        if ret == 0 { (*p).flags |= ZSTREAM_INITIALIZED; }
        ret
    };
    if ret == 0 { (*p).zowner = owner; } else { png_zstream_error(p, ret); }
    ret
}

#[no_mangle]
pub unsafe extern "C" fn png_zlib_inflate(p: *mut PngStruct, flush: c_int) -> c_int {
    let z = zstream(p);
    if (*p).zstream_start != 0 && (*z).avail_in != 0 {
        if *(*z).next_in >> 4 > 7 {
            (*z).msg = c"invalid window size (libpng)".as_ptr();
            return -3;
        }
        (*p).zstream_start = 0;
    }
    inflate(z, flush)
}

unsafe fn inflate_memory(
    p: *mut PngStruct, owner: u32, input: *const u8, input_size: &mut u32,
    output: *mut u8, output_size: &mut usize,
) -> c_int {
    let z = zstream(p);
    if (*p).zowner != owner {
        (*z).msg = c"zstream unclaimed".as_ptr();
        return -2;
    }
    let mut left_out = *output_size;
    let mut scratch = [0u8; 1024];
    (*z).next_in = input;
    (*z).avail_in = *input_size;
    (*z).avail_out = 0;
    if !output.is_null() { (*z).next_out = output; }
    let ret = loop {
        left_out += (*z).avail_out as usize;
        let limit = if output.is_null() {
            (*z).next_out = scratch.as_mut_ptr();
            scratch.len()
        } else {
            u32::MAX as usize
        };
        let offered = left_out.min(limit);
        (*z).avail_out = offered as u32;
        left_out -= offered;
        let ret = png_zlib_inflate(p, if left_out != 0 { 0 } else { 4 });
        if ret != 0 { break ret; }
    };
    if output.is_null() { (*z).next_out = null_mut(); }
    *input_size -= (*z).avail_in;
    *output_size -= left_out + (*z).avail_out as usize;
    png_zstream_error(p, ret);
    ret
}

unsafe fn decompress_chunk(p: *mut PngStruct, len: u32, prefix: u32, new_len: &mut usize) -> c_int {
    let overhead = prefix as usize + 1;
    let limit = (*p).user_chunk_malloc_max;
    if limit < overhead {
        png_zstream_error(p, -4);
        return -4;
    }
    *new_len = (*new_len).min(limit - overhead);
    let owner = (*p).chunk_name;
    let mut ret = inflate_claim(p, owner);
    if ret != 0 { return if ret == 1 { -7 } else { ret }; }

    let mut compressed = len - prefix;
    let input = (*p).read_buffer.add(prefix as usize);
    ret = inflate_memory(p, owner, input, &mut compressed, null_mut(), new_len);
    if ret == 1 {
        if inflateReset(zstream(p)) == 0 {
            let measured = *new_len;
            let size = overhead + measured;
            let mut text: *mut u8 = png_malloc_base(p, size).cast();
            if text.is_null() {
                ret = -4;
                png_zstream_error(p, ret);
            } else {
                write_bytes(text, 0, size);
                ret = inflate_memory(p, owner, input, &mut compressed, text.add(prefix as usize), new_len);
                if ret == 1 {
                    if measured == *new_len {
                        *text.add(prefix as usize + *new_len) = 0;
                        if prefix != 0 {
                            copy_nonoverlapping((*p).read_buffer, text, prefix as usize);
                        }
                        let old = (*p).read_buffer;
                        (*p).read_buffer = text;
                        (*p).read_buffer_size = size;
                        text = old;
                    } else {
                        ret = -7;
                    }
                } else if ret == 0 {
                    ret = -7;
                }
                png_free(p, text.cast());
                if ret == 1 && len - prefix != compressed {
                    png_chunk_benign_error(p, c"extra compressed data".as_ptr());
                }
            }
        } else {
            png_zstream_error(p, ret);
            ret = -7;
        }
    } else if ret == 0 {
        ret = -7;
    }
    detach(p);
    (*p).zowner = 0;
    ret
}

unsafe fn inflate_read(
    p: *mut PngStruct, scratch: &mut [u8; 1024], remaining: &mut u32,
    output: *mut u8, out_size: &mut usize, finish: bool,
) {
    let z = zstream(p);
    if (*p).zowner != (*p).chunk_name {
        (*z).msg = c"zstream unclaimed".as_ptr();
        return;
    }
    (*z).next_out = output;
    (*z).avail_out = 0;
    let buffer = scratch.as_mut_ptr();
    let mut n = scratch.len() as u32;
    let ret = loop {
        if (*z).avail_in == 0 {
            n = n.min(*remaining);
            *remaining -= n;
            if n != 0 { png_crc_read(p, buffer, n); }
            (*z).next_in = buffer;
            (*z).avail_in = n;
        }
        if (*z).avail_out == 0 {
            let offered = (*out_size).min(u32::MAX as usize);
            *out_size -= offered;
            (*z).avail_out = offered as u32;
        }
        let flush = if *remaining != 0 { 0 } else if finish { 4 } else { 2 };
        let ret = png_zlib_inflate(p, flush);
        if ret != 0 || (*out_size == 0 && (*z).avail_out == 0) { break ret; }
    };
    *out_size += (*z).avail_out as usize;
    (*z).avail_out = 0;
    png_zstream_error(p, ret);
}

unsafe fn bad(p: *mut PngStruct, msg: &CStr) -> c_int {
    png_chunk_benign_error(p, msg.as_ptr());
    ERROR
}

unsafe fn skip_bad(p: *mut PngStruct, len: u32, msg: &CStr) -> c_int {
    png_crc_finish(p, len);
    bad(p, msg)
}

unsafe fn read_fixed<const N: usize>(p: *mut PngStruct) -> Option<[u8; N]> {
    let mut b = [0; N];
    png_crc_read(p, b.as_mut_ptr(), N as u32);
    if png_crc_finish(p, 0) == 0 { Some(b) } else { None }
}

unsafe fn read_variable(p: *mut PngStruct, len: u32, extra: bool) -> *mut u8 {
    let b = read_buffer(p, len as usize + usize::from(extra));
    if b.is_null() {
        skip_bad(p, len, c"out of memory");
        return null_mut();
    }
    png_crc_read(p, b, len);
    if png_crc_finish(p, 0) != 0 { return null_mut(); }
    if extra { *b.add(len as usize) = 0; }
    b
}

unsafe fn handle_ihdr(p: *mut PngStruct, i: *mut PngInfo) -> c_int {
    (*p).mode |= IHDR;
    let mut b = [0; 13];
    png_crc_read(p, b.as_mut_ptr(), 13);
    png_crc_finish(p, 0);
    let w = png_get_uint_31(p, b.as_ptr());
    let h = png_get_uint_31(p, b.as_ptr().add(4));
    (*p).first_frame_width = w;
    (*p).first_frame_height = h;
    (*p).width = w;
    (*p).height = h;
    (*p).bit_depth = b[8];
    (*p).interlaced = b[12];
    (*p).color_type = b[9];
    (*p).filter_type = b[11];
    (*p).compression_type = b[10];
    (*p).channels = match b[9] { 2 => 3, 4 => 2, 6 => 4, _ => 1 };
    (*p).pixel_depth = b[8].wrapping_mul((*p).channels);
    (*p).rowbytes = rowbytes((*p).pixel_depth as usize, w as usize);
    png_set_IHDR(p, i, w, h, b[8].into(), b[9].into(), b[12].into(), b[10].into(), b[11].into());
    OK
}

unsafe fn handle_plte(p: *mut PngStruct, i: *mut PngInfo, len: u32) -> c_int {
    let indexed = (*p).color_type == 3;
    let msg = if (*p).mode & PLTE != 0 {
        c"duplicate"
    } else if (*p).mode & IDAT != 0 {
        c"out of place"
    } else if (*p).color_type & 2 == 0 {
        c"ignored in grayscale PNG"
    } else if len > 768 || len % 3 != 0 {
        c"invalid"
    } else if !indexed && (*p).chunks & ((1 << 26) | (1 << 5)) != 0 {
        c"out of place"
    } else {
        let max = if indexed { 1u32 << (*p).bit_depth } else { 256 };
        let n = (len / 3).min(max);
        let mut input = [0u8; 768];
        png_crc_read(p, input.as_mut_ptr(), n * 3);
        crc_finish(p, len - n * 3, !indexed);
        let mut palette = [[0u8; 3]; 256];
        copy_nonoverlapping(input.as_ptr(), palette.as_mut_ptr().cast(), n as usize * 3);
        (*p).mode |= PLTE;
        png_set_PLTE(p, i, palette.as_ptr(), n as c_int);
        return OK;
    };
    if indexed {
        png_crc_finish(p, len);
        png_chunk_error(p, msg.as_ptr());
    }
    crc_finish(p, len, true);
    bad(p, msg)
}

unsafe fn handle_sbit(p: *mut PngStruct, i: *mut PngInfo, len: u32) -> c_int {
    let (n, depth) = if (*p).color_type == 3 { (3, 8) }
        else { ((*p).channels as u32, (*p).bit_depth) };
    if len != n { return skip_bad(p, len, c"bad length"); }
    let mut b = [depth; 4];
    png_crc_read(p, b.as_mut_ptr(), n);
    if png_crc_finish(p, 0) != 0 { return ERROR; }
    if b[..n as usize].iter().any(|&v| v == 0 || v > depth) {
        return bad(p, c"invalid");
    }
    if (*p).color_type & 2 != 0 {
        (*p).sig_bit[0] = b[0];
        (*p).sig_bit[1] = b[1];
        (*p).sig_bit[2] = b[2];
        (*p).sig_bit[4] = b[3];
    } else {
        (*p).sig_bit = [b[0], b[0], b[0], b[0], b[1]];
    }
    png_set_sBIT(p, i, addr_of!((*p).sig_bit));
    OK
}

unsafe fn handle_trns(p: *mut PngStruct, i: *mut PngInfo, len: u32) -> c_int {
    let mut palette = [0u8; 256];
    match (*p).color_type {
        0 => {
            if len != 2 { return skip_bad(p, len, c"invalid"); }
            let mut b = [0; 2];
            png_crc_read(p, b.as_mut_ptr(), 2);
            (*p).num_trans = 1;
            (*p).trans_color.gray = u16::from_be_bytes(b);
        }
        2 => {
            if len != 6 { return skip_bad(p, len, c"invalid"); }
            let mut b = [0; 6];
            png_crc_read(p, b.as_mut_ptr(), 6);
            (*p).num_trans = 1;
            (*p).trans_color.red = png_get_uint_16(b.as_ptr());
            (*p).trans_color.green = png_get_uint_16(b.as_ptr().add(2));
            (*p).trans_color.blue = png_get_uint_16(b.as_ptr().add(4));
        }
        3 => {
            if (*p).mode & PLTE == 0 { return skip_bad(p, len, c"out of place"); }
            if len == 0 || len > (*p).num_palette as u32 || len > 256 {
                return skip_bad(p, len, c"invalid");
            }
            png_crc_read(p, palette.as_mut_ptr(), len);
            (*p).num_trans = len as u16;
        }
        _ => return skip_bad(p, len, c"invalid with alpha channel"),
    }
    if png_crc_finish(p, 0) != 0 {
        (*p).num_trans = 0;
        return ERROR;
    }
    png_set_tRNS(p, i, palette.as_ptr(), (*p).num_trans.into(), addr_of!((*p).trans_color));
    OK
}

unsafe fn handle_bkgd(p: *mut PngStruct, i: *mut PngInfo, len: u32) -> c_int {
    let color = (*p).color_type;
    let n = if color == 3 {
        if (*p).mode & PLTE == 0 { return skip_bad(p, len, c"out of place"); }
        1
    } else if color & 2 != 0 { 6 } else { 2 };
    if len != n { return skip_bad(p, len, c"invalid"); }
    let mut b = [0; 6];
    png_crc_read(p, b.as_mut_ptr(), n);
    if png_crc_finish(p, 0) != 0 { return ERROR; }
    let mut bg = Color16 { index: 0, red: 0, green: 0, blue: 0, gray: 0 };
    if color == 3 {
        bg.index = b[0];
        if !i.is_null() && (*i).num_palette != 0 {
            if u16::from(bg.index) >= (*i).num_palette { return bad(p, c"invalid index"); }
            let [r, g, bl] = *(*p).palette.add(bg.index as usize);
            bg.red = r.into();
            bg.green = g.into();
            bg.blue = bl.into();
        }
    } else if color & 2 == 0 {
        if (*p).bit_depth <= 8 && (b[0] != 0 || u32::from(b[1]) >= 1 << (*p).bit_depth) {
            return bad(p, c"invalid gray level");
        }
        let gray = png_get_uint_16(b.as_ptr());
        bg = Color16 { index: 0, red: gray, green: gray, blue: gray, gray };
    } else {
        if (*p).bit_depth <= 8 && (b[0] != 0 || b[2] != 0 || b[4] != 0) {
            return bad(p, c"invalid color");
        }
        bg.red = png_get_uint_16(b.as_ptr());
        bg.green = png_get_uint_16(b.as_ptr().add(2));
        bg.blue = png_get_uint_16(b.as_ptr().add(4));
    }
    png_set_bKGD(p, i, &bg);
    OK
}

unsafe fn handle_iccp(p: *mut PngStruct, i: *mut PngInfo, mut len: u32) -> c_int {
    let mut keyword = [0u8; 81];
    let take = len.min(81);
    png_crc_read(p, keyword.as_mut_ptr(), take);
    len -= take;
    if len < 11 { return skip_bad(p, len, c"too short"); }

    let key_len = nul_offset(keyword.as_ptr(), 0, (take as usize).min(80));
    let key = keyword.as_ptr().cast::<c_char>();
    let mut finished = false;
    let msg = if !(1..=79).contains(&key_len) {
        c"bad keyword".as_ptr()
    } else if key_len + 1 >= take as usize || keyword[key_len + 1] != 0 {
        c"bad compression method".as_ptr()
    } else if inflate_claim(p, u32::from_be_bytes(*b"iCCP")) != 0 {
        (*p).zstream.msg
    } else {
        let z = zstream(p);
        let mut header = [0u8; 132];
        let mut scratch = [0u8; 1024];
        (*z).next_in = keyword.as_ptr().add(key_len + 2);
        (*z).avail_in = take - (key_len as u32 + 2);
        let mut size = header.len();
        inflate_read(p, &mut scratch, &mut len, header.as_mut_ptr(), &mut size, false);

        let msg = 'profile: {
            if size != 0 { break 'profile (*z).msg; }
            let profile_len = png_get_uint_32(header.as_ptr());
            if png_icc_check_length(p, key, profile_len) == 0 ||
                png_icc_check_header(p, key, profile_len, header.as_ptr(), (*p).color_type.into()) == 0
            {
                break 'profile null();
            }
            let tags = png_get_uint_32(header.as_ptr().add(128)) as usize;
            let offset = header.len() + 12 * tags;
            if offset > profile_len as usize { break 'profile c"invalid".as_ptr(); }
            let profile = read_buffer(p, profile_len as usize);
            if profile.is_null() { break 'profile c"out of memory".as_ptr(); }

            copy_nonoverlapping(header.as_ptr(), profile, header.len());
            size = 12 * tags;
            inflate_read(p, &mut scratch, &mut len, profile.add(header.len()), &mut size, false);
            if size != 0 { break 'profile (*z).msg; }
            if png_icc_check_tag_table(p, key, profile_len, profile) == 0 {
                break 'profile null();
            }
            size = profile_len as usize - offset;
            inflate_read(p, &mut scratch, &mut len, profile.add(offset), &mut size, true);
            if len != 0 && (*p).flags & 0x100000 == 0 {
                break 'profile c"extra compressed data".as_ptr();
            }
            if size != 0 { break 'profile (*z).msg; }
            if len != 0 { png_chunk_warning(p, c"extra compressed data".as_ptr()); }
            png_crc_finish(p, len);
            finished = true;
            if !i.is_null() {
                png_free_data(p, i, 0x0010, 0);
                (*i).iccp_name = png_malloc_base(p, key_len + 1).cast();
                if (*i).iccp_name.is_null() { break 'profile c"out of memory".as_ptr(); }
                copy_nonoverlapping(key, (*i).iccp_name, key_len + 1);
                (*i).iccp_proflen = profile_len;
                (*i).iccp_profile = profile;
                (*p).read_buffer = null_mut();
                (*i).free_me |= 0x0010;
                (*i).valid |= 0x1000;
            }
            detach(p);
            (*p).zowner = 0;
            return OK;
        };
        detach(p);
        (*p).zowner = 0;
        msg
    };
    if !finished { png_crc_finish(p, len); }
    if !msg.is_null() { png_chunk_benign_error(p, msg); }
    ERROR
}

unsafe fn cache_space(p: *mut PngStruct, len: u32, splt: bool) -> bool {
    match (*p).user_chunk_cache_max {
        0 => return true,
        1 => { png_crc_finish(p, len); return false; }
        n => {
            (*p).user_chunk_cache_max = n - 1;
            if n != 2 { return true; }
        }
    }
    if splt {
        png_warning(p, c"No space in chunk cache for sPLT".as_ptr());
        png_crc_finish(p, len);
    } else {
        skip_bad(p, len, c"no space in chunk cache");
    }
    false
}

unsafe fn nul_offset(buf: *const u8, mut at: usize, end: usize) -> usize {
    while at < end && *buf.add(at) != 0 { at += 1; }
    at
}

unsafe fn handle_splt(p: *mut PngStruct, i: *mut PngInfo, len: u32) -> c_int {
    if !cache_space(p, len, true) { return ERROR; }
    let b = read_variable(p, len, true);
    if b.is_null() { return ERROR; }
    let len = len as usize;
    let mut at = nul_offset(b, 0, len) + 1;
    if len < 2 || at > len - 2 {
        png_warning(p, c"malformed sPLT chunk".as_ptr());
        return ERROR;
    }
    let depth = *b.add(at);
    at += 1;
    let entry_size = if depth == 8 { 6 } else { 10 };
    let data_len = len - at;
    if data_len % entry_size != 0 {
        png_warning(p, c"sPLT chunk has bad length".as_ptr());
        return ERROR;
    }
    let count = data_len / entry_size;
    let Some(bytes) = count.checked_mul(size_of::<[u16; 5]>()) else {
        png_warning(p, c"sPLT chunk too long".as_ptr());
        return ERROR;
    };
    let entries: *mut [u16; 5] = png_malloc_warn(p, bytes).cast();
    if entries.is_null() {
        png_warning(p, c"sPLT chunk requires too much memory".as_ptr());
        return ERROR;
    }
    for n in 0..count {
        let mut entry = [0u16; 5];
        for v in &mut entry[..4] {
            if depth == 8 {
                *v = u16::from(*b.add(at));
                at += 1;
            } else {
                *v = png_get_uint_16(b.add(at));
                at += 2;
            }
        }
        entry[4] = png_get_uint_16(b.add(at));
        at += 2;
        entries.add(n).write(entry);
    }
    let palette = Splt { name: b.cast(), depth, entries, nentries: count as i32 };
    png_set_sPLT(p, i, &palette, 1);
    png_free(p, entries.cast());
    OK
}

unsafe fn handle_pcal(p: *mut PngStruct, i: *mut PngInfo, len: u32) -> c_int {
    let b = read_variable(p, len, true);
    if b.is_null() { return ERROR; }
    let end = len as usize;
    let key = nul_offset(b, 0, end);
    if end - key <= 12 { return bad(p, c"invalid"); }
    let x0 = png_get_int_32(b.add(key + 1));
    let x1 = png_get_int_32(b.add(key + 5));
    let kind = *b.add(key + 9);
    let n = *b.add(key + 10);
    let units = key + 11;
    if kind < 4 {
        if n != [2, 3, 3, 4][kind as usize] { return bad(p, c"invalid parameter count"); }
    } else {
        png_chunk_benign_error(p, c"unrecognized equation type".as_ptr());
    }
    let mut at = nul_offset(b, units, end);
    let params: *mut *mut c_char = png_malloc_warn(p, n as usize * size_of::<*mut c_char>()).cast();
    if params.is_null() { return bad(p, c"out of memory"); }
    for index in 0..n as usize {
        at += 1;
        if at > end {
            png_free(p, params.cast());
            return bad(p, c"invalid data");
        }
        params.add(index).write(b.add(at).cast());
        at = nul_offset(b, at, end);
    }
    png_set_pCAL(p, i, b.cast(), x0, x1, kind.into(), n.into(), b.add(units).cast(), params);
    png_free(p, params.cast());
    OK
}

unsafe fn handle_scal(p: *mut PngStruct, i: *mut PngInfo, len: u32) -> c_int {
    let end = len as usize;
    let b = read_buffer(p, end + 1);
    if b.is_null() { return skip_bad(p, len, c"out of memory"); }
    png_crc_read(p, b, len);
    *b.add(end) = 0;
    if png_crc_finish(p, 0) != 0 { return ERROR; }
    let unit = *b;
    if unit != 1 && unit != 2 { return bad(p, c"invalid unit"); }

    let mut at = 1;
    let mut state = 0;
    if png_check_fp_number(b.cast(), end, &mut state, &mut at) == 0 || at >= end || *b.add(at) != 0 {
        return bad(p, c"bad width format");
    }
    at += 1;
    if state & (8 | 128 | 256) != (8 | 256) { return bad(p, c"non-positive width"); }
    let height = at;
    state = 0;
    if png_check_fp_number(b.cast(), end, &mut state, &mut at) == 0 || at != end {
        return bad(p, c"bad height format");
    }
    if state & (8 | 128 | 256) != (8 | 256) { return bad(p, c"non-positive height"); }
    png_set_sCAL_s(p, i, unit.into(), b.add(1).cast(), b.add(height).cast());
    OK
}

unsafe fn handle_text(p: *mut PngStruct, i: *mut PngInfo, len: u32, kind: usize) -> c_int {
    if !cache_space(p, len, false) { return ERROR; }
    let mut b = read_variable(p, len, kind != 27);
    if b.is_null() { return ERROR; }
    let end = len as usize;
    let key = nul_offset(b, 0, end);
    let mut text = PngText {
        compression: -1, key: b.cast(), text: null_mut(),
        text_length: 0, itxt_length: 0, lang: null_mut(), lang_key: null_mut(),
    };
    if kind == 24 {
        let start = key + usize::from(key != end);
        text.text = b.add(start).cast();
        text.text_length = nul_offset(b, start, end) - start;
    } else {
        if !(1..=79).contains(&key) { return bad(p, c"bad keyword"); }
        if kind == 27 {
            if key + 3 > end { return bad(p, c"truncated"); }
            if *b.add(key + 1) != 0 { return bad(p, c"unknown compression type"); }
            let prefix = key + 2;
            let mut size = usize::MAX;
            if decompress_chunk(p, len, prefix as u32, &mut size) != 1 {
                png_chunk_benign_error(p, (*p).zstream.msg);
                return ERROR;
            }
            b = (*p).read_buffer;
            if b.is_null() { return bad(p, c"Read failure in png_handle_zTXt"); }
            *b.add(prefix + size) = 0;
            text.compression = 0;
            text.key = b.cast();
            text.text = b.add(prefix).cast();
            text.text_length = size;
        } else {
            if key + 5 > end { return bad(p, c"truncated"); }
            let flag = *b.add(key + 1);
            if flag != 0 && (flag != 1 || *b.add(key + 2) != 0) {
                return bad(p, c"bad compression info");
            }
            let lang = key + 3;
            let translated = nul_offset(b, lang, end) + 1;
            let prefix = nul_offset(b, translated, end) + 1;
            let size = if flag == 0 && prefix <= end {
                end - prefix
            } else if flag != 0 && prefix < end {
                let mut expanded = usize::MAX;
                if decompress_chunk(p, len, prefix as u32, &mut expanded) != 1 {
                    let msg = (*p).zstream.msg;
                    if !msg.is_null() { png_chunk_benign_error(p, msg); }
                    return ERROR;
                }
                b = (*p).read_buffer;
                expanded
            } else {
                return bad(p, c"truncated");
            };
            *b.add(prefix + size) = 0;
            text.compression = if flag == 0 { 1 } else { 2 };
            text.key = b.cast();
            text.lang = b.add(lang).cast();
            text.lang_key = b.add(translated).cast();
            text.text = b.add(prefix).cast();
            text.itxt_length = size;
        }
    }
    if png_set_text_2(p, i, &text, 1) == 0 { OK } else { bad(p, c"out of memory") }
}

#[no_mangle]
pub unsafe extern "C" fn png_ensure_sequence_number(p: *mut PngStruct, len: u32) {
    if len < 4 { png_error(p, c"Invalid fcTL or fdAT chunk".as_ptr()); }
    let mut b = [0; 4];
    png_crc_read(p, b.as_mut_ptr(), 4);
    if png_get_uint_31(p, b.as_ptr()) != (*p).next_seq_num {
        png_error(p, c"Out-of-order sequence number in fcTL or fdAT".as_ptr());
    }
    (*p).next_seq_num = (*p).next_seq_num.wrapping_add(1);
}

#[no_mangle]
pub unsafe extern "C" fn png_handle_acTL(p: *mut PngStruct, i: *mut PngInfo, len: u32) {
    let mode = (*p).mode;
    if mode & IHDR == 0 { png_error(p, c"Missing IHDR before acTL".as_ptr()); }
    let warning = if mode & IDAT != 0 {
        c"Ignoring misplaced acTL after IDAT"
    } else if mode & HAVE_ACTL != 0 {
        c"Ignoring duplicate acTL"
    } else if len != 8 {
        c"Ignoring acTL with incorrect length"
    } else {
        let mut b = [0; 8];
        png_crc_read(p, b.as_mut_ptr(), 8);
        png_crc_finish(p, 0);
        let frames = png_get_uint_31(p, b.as_ptr());
        let plays = png_get_uint_31(p, b.as_ptr().add(4));
        if png_set_acTL(p, i, frames, plays) != 0 { (*p).mode |= HAVE_ACTL; }
        return;
    };
    png_warning(p, warning.as_ptr());
    png_crc_finish(p, len);
}

#[no_mangle]
pub unsafe extern "C" fn png_handle_fcTL(p: *mut PngStruct, i: *mut PngInfo, len: u32) {
    png_ensure_sequence_number(p, len);
    let mode = (*p).mode;
    if mode & IHDR == 0 { png_error(p, c"Missing IHDR before fcTL".as_ptr()); }
    let warning = if mode & IDAT != 0 {
        Some(c"Ignoring invalid fcTL after IDAT")
    } else if mode & HAVE_FCTL != 0 {
        Some(c"Ignoring duplicate fcTL within one frame")
    } else if len != 26 {
        Some(c"Ignoring fcTL with incorrect length")
    } else {
        None
    };
    if let Some(warning) = warning {
        png_warning(p, warning.as_ptr());
        png_crc_finish(p, len - 4);
        return;
    }
    let mut b = [0; 22];
    png_crc_read(p, b.as_mut_ptr(), 22);
    png_crc_finish(p, 0);
    let w = png_get_uint_31(p, b.as_ptr());
    let h = png_get_uint_31(p, b.as_ptr().add(4));
    let x = png_get_uint_31(p, b.as_ptr().add(8));
    let y = png_get_uint_31(p, b.as_ptr().add(12));
    let num = png_get_uint_16(b.as_ptr().add(16));
    let den = png_get_uint_16(b.as_ptr().add(18));
    if (*p).num_frames_read == 0 && (x != 0 || y != 0) {
        png_warning(p, c"Ignoring leading fcTL with non-zero frame offset".as_ptr());
        return;
    }
    if !i.is_null() {
        if (*p).num_frames_read == 0 && (w != (*i).width || h != (*i).height) {
            png_warning(p, c"Ignoring leading fcTL with incorrect frame size".as_ptr());
            return;
        }
        png_set_next_frame_fcTL(p, i, w, h, x, y, num, den, b[20], b[21]);
        png_read_reinit(p, i);
        (*p).mode |= HAVE_FCTL;
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_handle_fdAT(p: *mut PngStruct, _i: *mut PngInfo, len: u32) {
    png_ensure_sequence_number(p, len);
    png_warning(p, c"Ignoring fdAT chunk".as_ptr());
    png_crc_finish(p, len - 4);
}

#[no_mangle]
pub unsafe extern "C" fn png_have_info(p: *mut PngStruct, i: *mut PngInfo) {
    if (*i).valid & 0x300000 == 0x100000 {
        (*p).apng_flags |= 1;
        (*i).num_frames = (*i).num_frames.wrapping_add(1);
    }
}

unsafe fn cache_unknown(p: *mut PngStruct, len: u32) -> bool {
    let limit = (*p).user_chunk_malloc_max;
    let u = addr_of_mut!((*p).unknown_chunk);
    if !(*u).data.is_null() {
        png_free(p, (*u).data.cast());
        (*u).data = null_mut();
    }
    if len as usize <= limit {
        let [a, b, c, d] = (*p).chunk_name.to_be_bytes();
        (*u).name = [a, b, c, d, 0];
        (*u).size = len as usize;
        (*u).location = (*p).mode as u8;
        (*u).data = if len == 0 { null_mut() } else { png_malloc_warn(p, len as usize).cast() };
    }
    if len != 0 {
        if (*u).data.is_null() {
            skip_bad(p, len, c"unknown chunk exceeds memory limits");
            return false;
        }
        png_crc_read(p, (*u).data, len);
    }
    png_crc_finish(p, 0);
    true
}

unsafe fn keep_unknown(p: *const PngStruct, keep: c_int) -> bool {
    keep == 3 || (keep == 2 && ancillary((*p).chunk_name))
}

#[no_mangle]
pub unsafe extern "C" fn png_handle_unknown(
    p: *mut PngStruct, i: *mut PngInfo, len: u32, mut keep: c_int,
) -> c_int {
    let mut handled = DISCARDED;
    let u = addr_of_mut!((*p).unknown_chunk);
    if (*p).read_user_chunk_fn.is_some() {
        if cache_unknown(p, len) {
            let callback = (*p).read_user_chunk_fn.unwrap_unchecked();
            let ret = callback(p, u);
            if ret < 0 {
                png_chunk_error(p, c"error in user chunk".as_ptr());
            } else if ret == 0 {
                if keep < 2 {
                    if (*p).unknown_default < 2 {
                        png_chunk_warning(p, c"Saving unknown chunk:".as_ptr());
                        png_app_warning(p, c"forcing save of an unhandled chunk; please call png_set_keep_unknown_chunks".as_ptr());
                    }
                    keep = 2;
                }
            } else {
                handled = OK;
                keep = 1;
            }
        } else {
            keep = 1;
        }
    } else {
        if keep == 0 { keep = (*p).unknown_default; }
        if keep_unknown(p, keep) {
            if !cache_unknown(p, len) { keep = 1; }
        } else {
            png_crc_finish(p, len);
        }
    }

    if keep_unknown(p, keep) {
        match (*p).user_chunk_cache_max {
            2 => {
                (*p).user_chunk_cache_max = 1;
                png_chunk_benign_error(p, c"no space in chunk cache".as_ptr());
            }
            1 => {}
            n => {
                if n != 0 { (*p).user_chunk_cache_max = n - 1; }
                png_set_unknown_chunks(p, i, u, 1);
                handled = SAVED;
            }
        }
    }
    if !(*u).data.is_null() { png_free(p, (*u).data.cast()); }
    (*u).data = null_mut();
    if handled < SAVED && !ancillary((*p).chunk_name) {
        png_chunk_error(p, c"unhandled critical chunk".as_ptr());
    }
    handled
}

// Entries use the pinned chunk indices, including entries with no generic handler.
const CHUNKS: [([u8; 4], u32, u32, u32, u32, bool); 28] = [
    (*b"IHDR", 13,    13, IHDR,        0,          false),
    (*b"PLTE", 0x801,  0, 0,           IHDR,       true),
    (*b"IDAT", 0x801,  0, AFTER_IDAT,  IHDR,       true),
    (*b"IEND", 0x801,  0, 0,           AFTER_IDAT, false),
    (*b"acTL", 8,      8, IDAT,        IHDR,       false),
    (*b"bKGD", 6,      1, IDAT,        IHDR,       false),
    (*b"cHRM", 32,    32, PLTE | IDAT, IHDR,       false),
    (*b"cICP", 4,      4, PLTE | IDAT, IHDR,       false),
    (*b"cLLI", 8,      8, PLTE | IDAT, IHDR,       false),
    (*b"eXIf", 0x802,  4, 0,           IHDR,       false),
    (*b"fcTL", 25,    26, 0,           IHDR,       true),
    (*b"fdAT", 0x802,  4, IDAT,        IHDR,       true),
    (*b"gAMA", 4,      4, PLTE | IDAT, IHDR,       false),
    (*b"hIST", 1024,   0, IDAT,        PLTE,       false),
    (*b"iCCP", 0x801, 14, PLTE | IDAT, IHDR,       false),
    (*b"iTXt", 0x801,  6, 0,           IHDR,       true),
    (*b"mDCV", 24,    24, PLTE | IDAT, IHDR,       false),
    (*b"oFFs", 9,      9, IDAT,        IHDR,       false),
    (*b"pCAL", 0x801, 14, IDAT,        IHDR,       false),
    (*b"pHYs", 9,      9, IDAT,        IHDR,       false),
    (*b"sBIT", 4,      1, PLTE | IDAT, IHDR,       false),
    (*b"sCAL", 0x802,  4, IDAT,        IHDR,       false),
    (*b"sPLT", 0x801,  3, IDAT,        IHDR,       true),
    (*b"sRGB", 1,      1, PLTE | IDAT, IHDR,       false),
    (*b"tEXt", 0x801,  2, 0,           IHDR,       true),
    (*b"tIME", 7,      7, 0,           IHDR,       false),
    (*b"tRNS", 256,    0, IDAT,        IHDR,       false),
    (*b"zTXt", 0x802, 14, 0,           IHDR,       true),
];

unsafe fn handle_known(p: *mut PngStruct, i: *mut PngInfo, len: u32, index: usize) -> c_int {
    macro_rules! fixed {
        ($n:literal) => {
            match read_fixed::<$n>(p) { Some(b) => b, None => return ERROR }
        };
    }
    match index {
        0 => handle_ihdr(p, i),
        1 => handle_plte(p, i, len),
        3 => {
            (*p).mode |= AFTER_IDAT | IEND;
            if len != 0 { png_chunk_benign_error(p, c"invalid".as_ptr()); }
            crc_finish(p, len, true);
            OK
        }
        5 => handle_bkgd(p, i, len),
        6 => {
            let b = fixed!(32);
            let mut xy = [0i32; 8];
            for at in 0..8 {
                xy[(at + 6) & 7] = png_get_uint_32(b.as_ptr().add(at * 4)) as i32;
            }
            if xy.contains(&i32::MIN) { return bad(p, c"invalid"); }
            png_set_cHRM_fixed(p, i, xy[6], xy[7], xy[0], xy[1], xy[2], xy[3], xy[4], xy[5]);
            if (*p).chunks & (1 << 16) == 0 { (*p).chromaticities = xy; }
            OK
        }
        7 => {
            let b = fixed!(4);
            png_set_cICP(p, i, b[0], b[1], b[2], b[3]);
            OK
        }
        8 => {
            let b = fixed!(8);
            png_set_cLLI_fixed(p, i, png_get_uint_32(b.as_ptr()), png_get_uint_32(b.as_ptr().add(4)));
            OK
        }
        9 => {
            let b = read_variable(p, len, false);
            if b.is_null() { return ERROR; }
            if !matches!(png_get_uint_32(b), 0x4949_2a00 | 0x4d4d_002a) { return bad(p, c"invalid"); }
            png_set_eXIf_1(p, i, len, b);
            OK
        }
        12 => {
            let gamma = u32::from_be_bytes(fixed!(4));
            if gamma > i32::MAX as u32 { return bad(p, c"invalid"); }
            png_set_gAMA_fixed(p, i, gamma as i32);
            if (*p).chunk_gamma == 0 { (*p).chunk_gamma = gamma as i32; }
            OK
        }
        13 => {
            let n = len / 2;
            if len != n * 2 || n != u32::from((*p).num_palette) || n > 256 {
                return skip_bad(p, len, c"invalid");
            }
            let mut hist = [0u16; 256];
            for value in &mut hist[..n as usize] {
                let mut b = [0; 2];
                png_crc_read(p, b.as_mut_ptr(), 2);
                *value = u16::from_be_bytes(b);
            }
            if png_crc_finish(p, 0) != 0 { return ERROR; }
            png_set_hIST(p, i, hist.as_ptr());
            OK
        }
        14 => handle_iccp(p, i, len),
        15 | 24 | 27 => handle_text(p, i, len, index),
        16 => {
            let b = fixed!(24);
            let mut xy = [0i32; 8];
            for (at, value) in xy.iter_mut().enumerate() {
                *value = i32::from(png_get_uint_16(b.as_ptr().add(at * 2))) << 1;
            }
            png_set_mDCV_fixed(p, i, xy[6], xy[7], xy[0], xy[1], xy[2], xy[3], xy[4], xy[5],
                png_get_uint_32(b.as_ptr().add(16)), png_get_uint_32(b.as_ptr().add(20)));
            (*p).chromaticities = xy;
            OK
        }
        17 => {
            let b = fixed!(9);
            png_set_oFFs(p, i, png_get_int_32(b.as_ptr()), png_get_int_32(b.as_ptr().add(4)), b[8].into());
            OK
        }
        18 => handle_pcal(p, i, len),
        19 => {
            let b = fixed!(9);
            png_set_pHYs(p, i, png_get_uint_32(b.as_ptr()), png_get_uint_32(b.as_ptr().add(4)), b[8].into());
            OK
        }
        20 => handle_sbit(p, i, len),
        21 => handle_scal(p, i, len),
        22 => handle_splt(p, i, len),
        23 => {
            let b = fixed!(1);
            if b[0] > 3 { return bad(p, c"invalid"); }
            png_set_sRGB(p, i, b[0].into());
            if (*p).chunks & (1 << 7) == 0 || (*p).chunk_gamma == 0 { (*p).chunk_gamma = 45455; }
            OK
        }
        25 => {
            if (*p).mode & IDAT != 0 { (*p).mode |= AFTER_IDAT; }
            let b = fixed!(7);
            let time = PngTime {
                year: png_get_uint_16(b.as_ptr()), month: b[2], day: b[3],
                hour: b[4], minute: b[5], second: b[6],
            };
            png_set_tIME(p, i, &time);
            OK
        }
        26 => handle_trns(p, i, len),
        _ => unreachable!(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_handle_chunk(p: *mut PngStruct, i: *mut PngInfo, len: u32) -> c_int {
    let name = (*p).chunk_name;
    let bytes = name.to_be_bytes();
    let Some(index) = CHUNKS.iter().position(|entry| entry.0 == bytes) else {
        return png_handle_unknown(p, i, len, 0);
    };
    let bit = 1 << index;
    let handled = if matches!(index, 2 | 4 | 10 | 11) {
        png_handle_unknown(p, i, len, 0)
    } else {
        if index != 0 && (*p).mode & IHDR == 0 {
            png_chunk_error(p, c"missing IHDR".as_ptr());
        }
        let (_, max, min, before, after, multiple) = CHUNKS[index];
        let msg = if (*p).mode & before != 0 || (*p).mode & after != after {
            Some(c"out of place")
        } else if !multiple && (*p).chunks & bit != 0 {
            Some(c"duplicate")
        } else if len < min {
            Some(c"too short")
        } else if max == 0x802 && len as usize > (*p).user_chunk_malloc_max {
            Some(c"length exceeds libpng limit")
        } else if max != 0x801 && max != 0x802 && len > max {
            Some(c"too long")
        } else {
            None
        };
        if let Some(msg) = msg {
            if !ancillary(name) { png_chunk_error(p, msg.as_ptr()); }
            return skip_bad(p, len, msg);
        }
        handle_known(p, i, len, index)
    };
    if handled >= SAVED { (*p).chunks |= bit; }
    handled
}

#[inline]
fn packed_shift(x: usize, depth: usize, swapped: bool) -> usize {
    let offset = x * depth & 7;
    if swapped { offset } else { 8 - depth - offset }
}

#[no_mangle]
pub unsafe extern "C" fn png_combine_row(p: *const PngStruct, row: *mut u8, display: c_int) {
    let depth = (*p).transformed_pixel_depth as usize;
    let width = (*p).width as usize;
    if depth == 0 { png_error(p, c"internal row logic error".as_ptr()); }
    let size = rowbytes(depth, width);
    if (*p).info_rowbytes != 0 && (*p).info_rowbytes != size {
        png_error(p, c"internal row size calculation error".as_ptr());
    }
    if width == 0 { png_error(p, c"internal row width error".as_ptr()); }

    let source = (*p).row_buf.add(1);
    let pass = (*p).pass as usize;
    let swapped = (*p).transformations & PACKSWAP != 0;
    let tail = depth * width & 7;
    let (end, old, preserve) = if tail == 0 {
        (null_mut(), 0, 0)
    } else {
        let end = row.add(size - 1);
        let mask = if swapped { 0xffu8 << tail } else { 0xffu8 >> tail };
        (end, *end, mask)
    };
    let selective = (*p).interlaced != 0 && (*p).transformations & INTERLACE != 0 &&
        pass < 6 && (display == 0 || (display == 1 && pass & 1 != 0));

    if !selective {
        copy(source, row, size);
    } else {
        let start = XSTART[pass] as usize;
        if width <= start { return; }
        if depth < 8 {
            let mask_depth = match depth { 1 | 2 => depth, _ => 4 };
            let pixels_per_byte = 8 / depth;
            let group = 8 / mask_depth;
            let pixel_mask = (1u8 << mask_depth) - 1;
            let pattern = if display == 0 {
                [0x80u8, 0x08, 0x88, 0x22, 0xaa, 0x55][pass]
            } else {
                [0x0fu8, 0x33, 0x55][pass >> 1]
            };
            let mut left = width;
            let mut byte = 0;
            loop {
                let mut mask = 0;
                for pix in 0..group {
                    let x = (byte * group + pix) & 7;
                    if pattern & (0x80 >> x) != 0 {
                        mask |= pixel_mask << packed_shift(pix, mask_depth, swapped);
                    }
                }
                if mask == 0xff {
                    *row.add(byte) = *source.add(byte);
                } else if mask != 0 {
                    let out = row.add(byte);
                    *out = (*out & !mask) | (*source.add(byte) & mask);
                }
                if left <= pixels_per_byte { break; }
                left -= pixels_per_byte;
                byte += 1;
            }
        } else {
            if depth & 7 != 0 { png_error(p, c"invalid user transform pixel depth".as_ptr()); }
            let pixel = depth >> 3;
            let step = XINC[pass] as usize;
            let repeat = if display != 0 { 1usize << ((6 - pass) >> 1) } else { 1 };
            let mut x = start;
            while x < width {
                copy(source.add(x * pixel), row.add(x * pixel), repeat.min(width - x) * pixel);
                x += step;
            }
            return;
        }
    }
    if !end.is_null() { *end = (old & preserve) | (*end & !preserve); }
}

#[no_mangle]
pub unsafe extern "C" fn png_do_read_interlace(
    info: *mut PngRowInfo, row: *mut u8, pass: c_int, transformations: u32,
) {
    if row.is_null() || info.is_null() { return; }
    let Some(&step) = XINC.get(pass as usize) else { return; };
    let width = (*info).width;
    let final_width = width.wrapping_mul(step);
    let step = step as usize;
    let depth = (*info).pixel_depth as usize;
    if matches!(depth, 1 | 2 | 4) {
        let swapped = transformations & PACKSWAP != 0;
        let mask = (1u8 << depth) - 1;
        for x in (0..width as usize).rev() {
            let sample = (*row.add(x * depth / 8) >> packed_shift(x, depth, swapped)) & mask;
            for sub in (0..step).rev() {
                let dest = x * step + sub;
                let out = row.add(dest * depth / 8);
                let shift = packed_shift(dest, depth, swapped);
                *out = (*out & !(mask << shift)) | (sample << shift);
            }
        }
    } else {
        let bytes = depth >> 3;
        if bytes != 0 && step != 1 {
            let mut pixel = [0; 31];
            for x in (0..width as usize).rev() {
                copy_nonoverlapping(row.add(x * bytes), pixel.as_mut_ptr(), bytes);
                for sub in (0..step).rev() {
                    copy_nonoverlapping(pixel.as_ptr(), row.add((x * step + sub) * bytes), bytes);
                }
            }
        }
    }
    (*info).width = final_width;
    (*info).rowbytes = rowbytes(depth, final_width as usize);
}

#[inline]
fn paeth(a: i32, b: i32, c: i32) -> u8 {
    let p = b - c;
    let q = a - c;
    let pa = p.abs();
    let pb = q.abs();
    let pc = (p + q).abs();
    (if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c }) as u8
}

unsafe extern "C" fn filter_sub(info: *mut PngRowInfo, row: *mut u8, _prev: *const u8) {
    let bpp = (usize::from((*info).pixel_depth) + 7) >> 3;
    for i in bpp..(*info).rowbytes {
        let r = row.add(i);
        *r = (*r).wrapping_add(*row.add(i - bpp));
    }
}

unsafe extern "C" fn filter_up(info: *mut PngRowInfo, row: *mut u8, prev: *const u8) {
    for i in 0..(*info).rowbytes {
        let r = row.add(i);
        *r = (*r).wrapping_add(*prev.add(i));
    }
}

unsafe extern "C" fn filter_avg(info: *mut PngRowInfo, row: *mut u8, prev: *const u8) {
    let bpp = (usize::from((*info).pixel_depth) + 7) >> 3;
    for i in 0..(*info).rowbytes {
        let r = row.add(i);
        let a = if i < bpp { 0 } else { u16::from(*row.add(i - bpp)) };
        let b = u16::from(*prev.add(i));
        *r = (*r).wrapping_add(((a + b) >> 1) as u8);
    }
}

unsafe fn filter_paeth(info: *mut PngRowInfo, row: *mut u8, prev: *const u8, bpp: usize) {
    for i in 0..(*info).rowbytes {
        let r = row.add(i);
        let b = *prev.add(i);
        let predictor = if i < bpp {
            b
        } else {
            paeth((*row.add(i - bpp)).into(), b.into(), (*prev.add(i - bpp)).into())
        };
        *r = (*r).wrapping_add(predictor);
    }
}

unsafe extern "C" fn filter_paeth_one(info: *mut PngRowInfo, row: *mut u8, prev: *const u8) {
    filter_paeth(info, row, prev, 1);
}

unsafe extern "C" fn filter_paeth_many(info: *mut PngRowInfo, row: *mut u8, prev: *const u8) {
    filter_paeth(info, row, prev, (usize::from((*info).pixel_depth) + 7) >> 3);
}

#[no_mangle]
pub unsafe extern "C" fn png_read_filter_row(
    p: *mut PngStruct, info: *mut PngRowInfo, row: *mut u8, prev: *const u8, filter: c_int,
) {
    if (1..=4).contains(&filter) {
        if (*p).read_filter[0].is_none() {
            let bpp = (u32::from((*p).pixel_depth) + 7) >> 3;
            let paeth: Filter = if bpp == 1 { filter_paeth_one } else { filter_paeth_many };
            (*p).read_filter = [Some(filter_sub), Some(filter_up), Some(filter_avg), Some(paeth)];
            png_target_init_filter_functions(p, bpp);
        }
        let f = (*p).read_filter[(filter - 1) as usize].unwrap_unchecked();
        f(info, row, prev);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_read_IDAT_data(p: *mut PngStruct, output: *mut u8, mut avail_out: usize) {
    let z = zstream(p);
    let discard = output.is_null();
    (*z).next_out = output;
    (*z).avail_out = 0;
    if discard { avail_out = 0; }
    let mut tmp = [0; 1024];
    loop {
        if (*z).avail_in == 0 {
            let mut skip = 0;
            while (*p).idat_size == 0 || skip != 0 {
                png_crc_finish(p, skip);
                skip = 0;
                (*p).idat_size = png_read_chunk_header(p);
                let name = (*p).chunk_name;
                if (*p).num_frames_read == 0 {
                    if name != IDAT_NAME { png_error(p, c"Not enough image data".as_ptr()); }
                } else {
                    if name == IEND_NAME { png_error(p, c"Not enough image data".as_ptr()); }
                    if name != FDAT_NAME {
                        png_warning(p, c"Ignoring unexpected chunk in APNG sequence".as_ptr());
                        skip = (*p).idat_size;
                        continue;
                    }
                    png_ensure_sequence_number(p, (*p).idat_size);
                    (*p).idat_size -= 4;
                }
            }
            let n = ((*p).IDAT_read_size.min((*p).idat_size) as usize).min((*p).user_chunk_malloc_max);
            let b = read_buffer(p, n);
            if b.is_null() { png_chunk_error(p, c"out of memory".as_ptr()); }
            png_crc_read(p, b, n as u32);
            (*p).idat_size -= n as u32;
            (*z).next_in = b;
            (*z).avail_in = n as u32;
        }
        if discard {
            (*z).next_out = tmp.as_mut_ptr();
            (*z).avail_out = tmp.len() as u32;
        } else {
            let out = avail_out.min(u32::MAX as usize);
            avail_out -= out;
            (*z).avail_out = out as u32;
        }
        let ret = png_zlib_inflate(p, 0);
        if discard {
            avail_out = avail_out.wrapping_add(tmp.len() - (*z).avail_out as usize);
        } else {
            avail_out += (*z).avail_out as usize;
        }
        (*z).avail_out = 0;

        if ret == 1 {
            (*z).next_out = null_mut();
            (*p).mode |= AFTER_IDAT;
            (*p).flags |= ZSTREAM_ENDED;
            if (*z).avail_in != 0 || (*p).idat_size != 0 {
                png_chunk_benign_error(p, c"Extra compressed data".as_ptr());
            }
            break;
        } else if ret != 0 {
            png_zstream_error(p, ret);
            if !discard { png_chunk_error(p, (*z).msg); }
            png_chunk_benign_error(p, (*z).msg);
            return;
        }
        if avail_out == 0 { break; }
    }
    if avail_out != 0 {
        if !discard { png_error(p, c"Not enough image data".as_ptr()); }
        png_chunk_benign_error(p, c"Too much image data".as_ptr());
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_read_finish_IDAT(p: *mut PngStruct) {
    if (*p).flags & ZSTREAM_ENDED == 0 {
        png_read_IDAT_data(p, null_mut(), 0);
        (*p).zstream.next_out = null_mut();
        if (*p).flags & ZSTREAM_ENDED == 0 {
            (*p).mode |= AFTER_IDAT;
            (*p).flags |= ZSTREAM_ENDED;
        }
    }
    if (*p).zowner == IDAT_NAME {
        detach(p);
        (*p).zowner = 0;
        png_crc_finish(p, (*p).idat_size);
        (*p).num_frames_read = (*p).num_frames_read.wrapping_add(1);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_read_finish_row(p: *mut PngStruct) {
    (*p).row_number = (*p).row_number.wrapping_add(1);
    if (*p).row_number < (*p).num_rows { return; }
    if (*p).interlaced != 0 {
        (*p).row_number = 0;
        write_bytes((*p).prev_row, 0, (*p).rowbytes + 1);
        loop {
            (*p).pass = (*p).pass.wrapping_add(1);
            let pass = (*p).pass as usize;
            if pass >= 7 { break; }
            (*p).iwidth = pass_size((*p).width, XSTART[pass], XINC[pass]);
            if (*p).transformations & INTERLACE != 0 { return; }
            (*p).num_rows = pass_size((*p).height, YSTART[pass], YINC[pass]);
            if (*p).num_rows != 0 && (*p).iwidth != 0 { return; }
        }
    }
    png_read_finish_IDAT(p);
}

unsafe fn set_pass_dimensions(p: *mut PngStruct) {
    if (*p).interlaced != 0 {
        (*p).num_rows = if (*p).transformations & INTERLACE == 0 {
            pass_size((*p).height, YSTART[0], YINC[0])
        } else {
            (*p).height
        };
        let pass = (*p).pass as usize;
        (*p).iwidth = pass_size((*p).width, XSTART[pass], XINC[pass]);
    } else {
        (*p).num_rows = (*p).height;
        (*p).iwidth = (*p).width;
    }
}

unsafe fn aligned_row(base: *mut u8) -> *mut u8 {
    let inside = base.add(32);
    inside.sub((inside as usize & 15) + 1)
}

#[no_mangle]
pub unsafe extern "C" fn png_read_start_row(p: *mut PngStruct) {
    png_init_read_transformations(p);
    set_pass_dimensions(p);
    let tr = (*p).transformations;
    let color = (*p).color_type;
    let depth = (*p).bit_depth;
    let trans = (*p).num_trans != 0;
    let mut max_depth = usize::from((*p).pixel_depth);
    if tr & 0x0004 != 0 && depth < 8 { max_depth = 8; }
    if tr & 0x1000 != 0 {
        match color {
            3 => max_depth = if trans { 32 } else { 24 },
            0 => {
                max_depth = max_depth.max(8);
                if trans { max_depth *= 2; }
            }
            2 if trans => max_depth = max_depth * 4 / 3,
            _ => {}
        }
    }
    if tr & 0x0200 != 0 {
        if tr & 0x1000 != 0 {
            if depth < 16 { max_depth *= 2; }
        } else {
            (*p).transformations &= !0x0200;
        }
    }
    if tr & 0x8000 != 0 {
        match color {
            0 => max_depth = if max_depth <= 8 { 16 } else { 32 },
            2 | 3 => max_depth = if max_depth <= 32 { 32 } else { 64 },
            _ => {}
        }
    }
    if tr & 0x4000 != 0 {
        max_depth = if (trans && tr & 0x1000 != 0) || tr & 0x8000 != 0 || color == 4 {
            if max_depth <= 16 { 32 } else { 64 }
        } else if max_depth <= 8 {
            if color == 6 { 32 } else { 24 }
        } else if color == 6 { 64 } else { 48 };
    }
    if tr & 0x100000 != 0 {
        max_depth = max_depth.max(
            usize::from((*p).user_transform_depth) * usize::from((*p).user_transform_channels),
        );
    }
    (*p).maximum_pixel_depth = max_depth as u8;
    (*p).transformed_pixel_depth = 0;
    let width = ((*p).width.wrapping_add(7) & !7) as usize;
    let allocation = rowbytes(max_depth, width) + 1 + ((max_depth + 7) >> 3) + 48;
    if allocation > (*p).old_big_row_buf_size {
        png_free(p, (*p).big_row_buf.cast());
        png_free(p, (*p).big_prev_row.cast());
        (*p).big_prev_row = null_mut();
        (*p).big_row_buf = null_mut();
        (*p).big_row_buf = if (*p).interlaced != 0 {
            png_calloc(p, allocation).cast()
        } else {
            png_malloc(p, allocation).cast()
        };
        (*p).big_prev_row = png_malloc(p, allocation).cast();
        (*p).row_buf = aligned_row((*p).big_row_buf);
        (*p).prev_row = aligned_row((*p).big_prev_row);
        (*p).old_big_row_buf_size = allocation;
    }
    if (*p).rowbytes == usize::MAX {
        png_error(p, c"Row has too many bytes to allocate in memory".as_ptr());
    }
    write_bytes((*p).prev_row, 0, (*p).rowbytes + 1);
    if !(*p).read_buffer.is_null() {
        let b = (*p).read_buffer;
        (*p).read_buffer_size = 0;
        (*p).read_buffer = null_mut();
        png_free(p, b.cast());
    }
    if inflate_claim(p, IDAT_NAME) != 0 { png_error(p, (*p).zstream.msg); }
    (*p).flags |= ROW_INITIALIZED;
}

#[no_mangle]
pub unsafe extern "C" fn png_read_reset(p: *mut PngStruct) {
    (*p).mode &= !(IDAT | AFTER_IDAT);
    (*p).row_number = 0;
    (*p).pass = 0;
}

#[no_mangle]
pub unsafe extern "C" fn png_read_reinit(p: *mut PngStruct, i: *mut PngInfo) {
    (*p).width = (*i).next_frame_width;
    (*p).height = (*i).next_frame_height;
    (*p).rowbytes = rowbytes((*p).pixel_depth as usize, (*p).width as usize);
    if (*p).info_rowbytes != 0 {
        (*p).info_rowbytes = rowbytes((*i).pixel_depth as usize, (*p).width as usize);
    }
    if !(*p).prev_row.is_null() { write_bytes((*p).prev_row, 0, (*p).rowbytes + 1); }
}

#[no_mangle]
pub unsafe extern "C" fn png_progressive_read_reset(p: *mut PngStruct) {
    set_pass_dimensions(p);
    (*p).flags &= !ZSTREAM_ENDED;
    let z = zstream(p);
    if inflateReset(z) != 0 { png_error(p, c"inflateReset failed".as_ptr()); }
    (*z).avail_in = 0;
    (*z).next_in = null();
    (*z).next_out = (*p).row_buf;
    (*z).avail_out = (rowbytes((*p).pixel_depth as usize, (*p).iwidth as usize) as u32).wrapping_add(1);
}
