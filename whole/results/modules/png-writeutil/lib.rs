#![crate_type = "cdylib"]
#![allow(non_snake_case)]

use std::ffi::{c_char, c_int, c_uint, c_ulong, c_void};
use std::mem::{offset_of, size_of};
use std::ptr::{self, addr_of_mut, null, null_mut};

#[repr(C)]
struct ZStream {
    next_in: *const u8,
    avail_in: c_uint,
    total_in: c_ulong,
    next_out: *mut u8,
    avail_out: c_uint,
    total_out: c_ulong,
    msg: *const c_char,
    state: *mut c_void,
    zalloc: Option<unsafe extern "C" fn(*mut c_void, c_uint, c_uint) -> *mut c_void>,
    zfree: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    opaque: *mut c_void,
    data_type: c_int,
    adler: c_ulong,
    reserved: c_ulong,
}

#[repr(C)]
pub struct PngCompressionBuffer {
    next: *mut PngCompressionBuffer,
    output: [u8; 1],
}

#[repr(C)]
pub struct PngStruct {
    _prefix: [u8; 300],
    mode: u32,
    flags: u32,
    transformations: u32,
    zowner: u32,
    zstream: ZStream,
    zbuffer_list: *mut PngCompressionBuffer,
    zbuffer_size: u32,
    zlib_level: c_int,
    zlib_method: c_int,
    zlib_window_bits: c_int,
    zlib_mem_level: c_int,
    zlib_strategy: c_int,
    zlib_text_level: c_int,
    zlib_text_method: c_int,
    zlib_text_window_bits: c_int,
    zlib_text_mem_level: c_int,
    zlib_text_strategy: c_int,
    zlib_set_level: c_int,
    zlib_set_method: c_int,
    zlib_set_window_bits: c_int,
    zlib_set_mem_level: c_int,
    zlib_set_strategy: c_int,
    _chunks: u32,
    width: u32,
    height: u32,
    num_rows: u32,
    usr_width: u32,
    rowbytes: usize,
    _iwidth: u32,
    row_number: u32,
    chunk_name: u32,
    prev_row: *mut u8,
    row_buf: *mut u8,
    try_row: *mut u8,
    tst_row: *mut u8,
    _info_rowbytes_and_idat_size: [u8; 12],
    crc: u32,
    _palette: *mut c_void,
    num_palette: u16,
    _palette_and_compression_state: [u8; 10],
    interlaced: u8,
    pass: u8,
    do_filter: u8,
    color_type: u8,
    bit_depth: u8,
    usr_bit_depth: u8,
    pixel_depth: u8,
    channels: u8,
    usr_channels: u8,
    sig_bytes: u8,
    maximum_pixel_depth: u8,
    transformed_pixel_depth: u8,
    _background_and_flush_callback: [u8; 40],
    flush_dist: u32,
    flush_rows: u32,
    _read_and_transform_state: [u8; 328],
    mng_features_permitted: u32,
    filter_type: u8,
    apng_flags: u32,
    next_seq_num: u32,
    first_frame_width: u32,
    first_frame_height: u32,
    _read_frame_state: [u8; 24],
    num_frames_to_write: u32,
    num_frames_written: u32,
    _allocator_and_target_state: [u8; 48],
    compression_type: u8,
    _limits_and_read_state: [u8; 83],
    io_state: u32,
    _trailer: [u8; 48],
}

#[repr(C, align(8))]
pub struct PngInfo {
    _prefix: [u8; 36],
    bit_depth: u8,
    color_type: u8,
    compression_type: u8,
    filter_type: u8,
    interlace_type: u8,
    _trailer: [u8; 343],
}

#[repr(C)]
pub struct PngColor {
    red: u8,
    green: u8,
    blue: u8,
}

#[repr(C)]
pub struct PngColor16 {
    index: u8,
    red: u16,
    green: u16,
    blue: u16,
    gray: u16,
}

#[repr(C)]
pub struct PngColor8 {
    red: u8,
    green: u8,
    blue: u8,
    gray: u8,
    alpha: u8,
}

#[repr(C)]
pub struct PngSpltEntry {
    red: u16,
    green: u16,
    blue: u16,
    alpha: u16,
    frequency: u16,
}

#[repr(C)]
pub struct PngSplt {
    name: *mut c_char,
    depth: u8,
    entries: *mut PngSpltEntry,
    nentries: i32,
}

#[repr(C)]
pub struct PngTime {
    year: u16,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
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

#[repr(C)]
pub struct PngXy {
    redx: i32,
    redy: i32,
    greenx: i32,
    greeny: i32,
    bluex: i32,
    bluey: i32,
    whitex: i32,
    whitey: i32,
}

const _: () = {
    assert!(size_of::<ZStream>() == 112);
    assert!(size_of::<PngStruct>() == 1248);
    assert!(offset_of!(PngStruct, zstream) == 320);
    assert!(offset_of!(PngStruct, zbuffer_list) == 432);
    assert!(offset_of!(PngStruct, width) == 508);
    assert!(offset_of!(PngStruct, rowbytes) == 528);
    assert!(offset_of!(PngStruct, prev_row) == 552);
    assert!(offset_of!(PngStruct, crc) == 596);
    assert!(offset_of!(PngStruct, num_palette) == 608);
    assert!(offset_of!(PngStruct, sig_bytes) == 629);
    assert!(offset_of!(PngStruct, flush_dist) == 672);
    assert!(offset_of!(PngStruct, mng_features_permitted) == 1008);
    assert!(offset_of!(PngStruct, apng_flags) == 1016);
    assert!(offset_of!(PngStruct, num_frames_to_write) == 1056);
    assert!(offset_of!(PngStruct, compression_type) == 1112);
    assert!(offset_of!(PngStruct, io_state) == 1196);
    assert!(size_of::<PngInfo>() == 384);
    assert!(offset_of!(PngInfo, bit_depth) == 36);
    assert!(size_of::<PngRowInfo>() == 24);
    assert!(offset_of!(PngRowInfo, rowbytes) == 8);
    assert!(offset_of!(PngRowInfo, pixel_depth) == 19);
    assert!(offset_of!(PngCompressionBuffer, output) == 8);
    assert!(size_of::<PngSplt>() == 32);
};

extern "C" {
    fn png_write_data(p: *mut PngStruct, data: *const u8, len: usize);
    fn png_reset_crc(p: *mut PngStruct);
    fn png_calculate_crc(p: *mut PngStruct, data: *const u8, len: usize);
    fn png_error(p: *const PngStruct, message: *const c_char) -> !;
    fn png_warning(p: *const PngStruct, message: *const c_char);
    fn png_app_warning(p: *const PngStruct, message: *const c_char);
    fn png_malloc(p: *const PngStruct, len: usize) -> *mut c_void;
    fn png_malloc_base(p: *const PngStruct, len: usize) -> *mut c_void;
    fn png_calloc(p: *const PngStruct, len: usize) -> *mut c_void;
    fn png_free(p: *const PngStruct, data: *mut c_void);
    fn png_zstream_error(p: *mut PngStruct, ret: c_int);
    fn png_check_keyword(p: *mut PngStruct, key: *const c_char, new_key: *mut u8) -> u32;
    fn png_ensure_fcTL_is_valid(
        p: *mut PngStruct, width: u32, height: u32, x: u32, y: u32,
        delay_num: u16, delay_den: u16, dispose: u8, blend: u8,
    );
    fn png_set_IHDR(
        p: *const PngStruct, info: *mut PngInfo, width: u32, height: u32,
        depth: c_int, color: c_int, interlace: c_int, compression: c_int, filter: c_int,
    );
    fn png_write_flush(p: *mut PngStruct);
    fn strlen(s: *const c_char) -> usize;
}

#[link(name = "z")]
extern "C" {
    fn deflateInit2_(
        z: *mut ZStream, level: c_int, method: c_int, window: c_int,
        mem_level: c_int, strategy: c_int, version: *const c_char, stream_size: c_int,
    ) -> c_int;
    fn deflateReset(z: *mut ZStream) -> c_int;
    fn deflateEnd(z: *mut ZStream) -> c_int;
    fn deflate(z: *mut ZStream, flush: c_int) -> c_int;
}

type P = *mut PngStruct;

const MAX_CHUNK: u32 = 0x7fff_ffff;
const IDAT: u32 = u32::from_be_bytes(*b"IDAT");
const CUSTOM_STRATEGY: u32 = 1;
const ZSTREAM_INITIALIZED: u32 = 2;
const HAVE_IHDR: u32 = 1;
const HAVE_PLTE: u32 = 2;
const HAVE_IDAT: u32 = 4;
const AFTER_IDAT: u32 = 8;
const HAVE_IEND: u32 = 16;
const HAVE_PNG_SIGNATURE: u32 = 0x1000;
const TRANSFORM_INTERLACE: u32 = 2;
const FILTER_NONE: u8 = 0x08;
const FILTER_SUB: u8 = 0x10;
const FILTER_UP: u8 = 0x20;
const FILTER_AVG: u8 = 0x40;
const FILTER_PAETH: u8 = 0x80;
const NEED_PREV: u8 = FILTER_UP | FILTER_AVG | FILTER_PAETH;
const PASS_START: [u32; 7] = [0, 4, 0, 2, 0, 1, 0];
const PASS_INC: [u32; 7] = [8, 8, 4, 4, 2, 2, 1];
const PASS_YSTART: [u32; 7] = [0, 0, 4, 0, 2, 0, 1];
const PASS_YINC: [u32; 7] = [8, 8, 8, 4, 4, 2, 2];

macro_rules! emit {
    ($p:expr, $name:literal, $bytes:expr) => {{
        let mut bytes = $bytes;
        let len = bytes.len();
        complete_chunk($p, u32::from_be_bytes(*$name), bytes.as_mut_ptr(), len);
    }};
}

#[no_mangle]
pub unsafe extern "C" fn png_save_uint_16(buf: *mut u8, value: c_uint) {
    *buf = (value >> 8) as u8;
    *buf.add(1) = value as u8;
}

#[no_mangle]
pub unsafe extern "C" fn png_save_uint_32(buf: *mut u8, value: u32) {
    *buf = (value >> 24) as u8;
    *buf.add(1) = (value >> 16) as u8;
    *buf.add(2) = (value >> 8) as u8;
    *buf.add(3) = value as u8;
}

#[no_mangle]
pub unsafe extern "C" fn png_write_sig(p: P) {
    let mut signature = [137, 80, 78, 71, 13, 10, 26, 10];
    (*p).io_state = 0x12;
    let skip = (*p).sig_bytes as usize;
    png_write_data(p, signature.as_mut_ptr().add(skip), 8 - skip);
    if (*p).sig_bytes < 3 {
        (*p).mode |= HAVE_PNG_SIGNATURE;
    }
}

unsafe fn chunk_header(p: P, name: u32, len: u32) {
    if p.is_null() {
        return;
    }
    (*p).io_state = 0x22;
    let mut buf = [0u8; 8];
    buf[..4].copy_from_slice(&len.to_be_bytes());
    buf[4..].copy_from_slice(&name.to_be_bytes());
    let b = buf.as_mut_ptr();
    png_write_data(p, b, 8);
    (*p).chunk_name = name;
    png_reset_crc(p);
    png_calculate_crc(p, b.add(4), 4);
    (*p).io_state = 0x42;
}

#[no_mangle]
pub unsafe extern "C" fn png_write_chunk_start(p: P, name: *const u8, len: u32) {
    chunk_header(p, u32::from_be_bytes(name.cast::<[u8; 4]>().read()), len);
}

#[no_mangle]
pub unsafe extern "C" fn png_write_chunk_data(p: P, data: *const u8, len: usize) {
    if !p.is_null() && !data.is_null() && len != 0 {
        png_write_data(p, data, len);
        png_calculate_crc(p, data, len);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_write_chunk_end(p: P) {
    if !p.is_null() {
        (*p).io_state = 0x82;
        let mut buf = (*p).crc.to_be_bytes();
        png_write_data(p, buf.as_mut_ptr(), 4);
    }
}

unsafe fn complete_chunk(p: P, name: u32, data: *const u8, len: usize) {
    if p.is_null() {
        return;
    }
    if len > MAX_CHUNK as usize {
        png_error(p, c"length exceeds PNG maximum".as_ptr());
    }
    chunk_header(p, name, len as u32);
    png_write_chunk_data(p, data, len);
    png_write_chunk_end(p);
}

#[no_mangle]
pub unsafe extern "C" fn png_write_chunk(p: P, name: *const u8, data: *const u8, len: usize) {
    complete_chunk(p, u32::from_be_bytes(name.cast::<[u8; 4]>().read()), data, len);
}

fn rowbytes(depth: usize, width: u32) -> usize {
    if depth >= 8 {
        width as usize * (depth >> 3)
    } else {
        (width as usize * depth + 7) >> 3
    }
}

fn pass_extent(full: u32, start: u32, step: u32) -> u32 {
    full.wrapping_add(step - 1 - start) / step
}

unsafe fn image_size(p: P) -> usize {
    let h = (*p).height;
    if (*p).rowbytes >= 32768 || h >= 32768 {
        return 0xffff_ffff;
    }
    if (*p).interlaced == 0 {
        return ((*p).rowbytes + 1) * h as usize;
    }
    let mut size = 0;
    for pass in 0..7 {
        let w = pass_extent((*p).width, PASS_START[pass], PASS_INC[pass]);
        if w != 0 {
            let ph = pass_extent(h, PASS_YSTART[pass], PASS_YINC[pass]);
            size += (rowbytes((*p).pixel_depth as usize, w) + 1) * ph as usize;
        }
    }
    size
}

unsafe fn optimize_cmf(data: *mut u8, size: usize) {
    if size > 16384 {
        return;
    }
    let mut cmf = *data as u32;
    if cmf & 0x0f == 8 && cmf & 0xf0 <= 0x70 {
        let mut cinfo = cmf >> 4;
        let mut half = 1usize << (cinfo + 7);
        if size <= half {
            loop {
                half >>= 1;
                cinfo = cinfo.wrapping_sub(1);
                if cinfo == 0 || size > half {
                    break;
                }
            }
            cmf = (cmf & 0x0f) | (cinfo << 4);
            *data = cmf as u8;
            let flg = (*data.add(1) & 0xe0) as u32;
            *data.add(1) = (flg + 31 - ((cmf << 8) + flg) % 31) as u8;
        }
    }
}

unsafe fn deflate_claim(p: P, owner: u32, size: usize) -> c_int {
    if (*p).zowner != 0 {
        let mut msg = [0u8; 64];
        msg[..4].copy_from_slice(&owner.to_be_bytes());
        msg[4..6].copy_from_slice(b": ");
        msg[6..10].copy_from_slice(&(*p).zowner.to_be_bytes());
        msg[10..24].copy_from_slice(b" using zstream");
        png_error(p, msg.as_ptr().cast());
    }

    let (level, method, mut window, mem_level, strategy) = if owner == IDAT {
        let strategy = if (*p).flags & CUSTOM_STRATEGY != 0 {
            (*p).zlib_strategy
        } else {
            c_int::from((*p).do_filter != FILTER_NONE)
        };
        ((*p).zlib_level, (*p).zlib_method, (*p).zlib_window_bits, (*p).zlib_mem_level, strategy)
    } else {
        (
            (*p).zlib_text_level, (*p).zlib_text_method, (*p).zlib_text_window_bits,
            (*p).zlib_text_mem_level, (*p).zlib_text_strategy,
        )
    };

    if size <= 16384 {
        let mut half = 1u32.wrapping_shl(window.wrapping_sub(1) as u32);
        while size + 262 <= half as usize {
            half >>= 1;
            window -= 1;
        }
    }

    let z = addr_of_mut!((*p).zstream);
    if (*p).flags & ZSTREAM_INITIALIZED != 0
        && ((*p).zlib_set_level != level
            || (*p).zlib_set_method != method
            || (*p).zlib_set_window_bits != window
            || (*p).zlib_set_mem_level != mem_level
            || (*p).zlib_set_strategy != strategy)
    {
        if deflateEnd(z) != 0 {
            png_warning(p, c"deflateEnd failed (ignored)".as_ptr());
        }
        (*p).flags &= !ZSTREAM_INITIALIZED;
    }

    (*z).next_in = null();
    (*z).avail_in = 0;
    (*z).next_out = null_mut();
    (*z).avail_out = 0;
    let ret = if (*p).flags & ZSTREAM_INITIALIZED != 0 {
        deflateReset(z)
    } else {
        let ret = deflateInit2_(
            z, level, method, window, mem_level, strategy, c"1.3".as_ptr(),
            size_of::<ZStream>() as c_int,
        );
        if ret == 0 {
            (*p).flags |= ZSTREAM_INITIALIZED;
        }
        ret
    };
    if ret == 0 {
        (*p).zowner = owner;
    } else {
        png_zstream_error(p, ret);
    }
    ret
}

#[no_mangle]
pub unsafe extern "C" fn png_free_buffer_list(p: P, listp: *mut *mut PngCompressionBuffer) {
    let mut list = *listp;
    if !list.is_null() {
        *listp = null_mut();
        while !list.is_null() {
            let next = (*list).next;
            png_free(p, list.cast());
            list = next;
        }
    }
}

unsafe fn buffer_output(buffer: *mut PngCompressionBuffer) -> *mut u8 {
    addr_of_mut!((*buffer).output).cast()
}

struct CompressionState {
    input: *const u8,
    input_len: usize,
    output_len: u32,
    output: [u8; 1024],
}

impl CompressionState {
    fn new(input: *const u8, input_len: usize) -> Self {
        Self { input, input_len, output_len: 0, output: [0; 1024] }
    }
}

unsafe fn text_compress(p: P, name: u32, comp: *mut CompressionState, prefix: u32) -> c_int {
    let mut ret = deflate_claim(p, name, (*comp).input_len);
    if ret != 0 {
        return ret;
    }
    let z = addr_of_mut!((*p).zstream);
    let mut end = addr_of_mut!((*p).zbuffer_list);
    let mut input_len = (*comp).input_len;
    let first_out = addr_of_mut!((*comp).output).cast::<u8>();
    (*z).next_in = (*comp).input;
    (*z).avail_in = 0;
    (*z).next_out = first_out;
    (*z).avail_out = 1024;
    let mut output_len = (*z).avail_out;
    loop {
        let avail = input_len.min(u32::MAX as usize) as u32;
        input_len -= avail as usize;
        (*z).avail_in = avail;
        if (*z).avail_out == 0 {
            if output_len.wrapping_add(prefix) > MAX_CHUNK {
                ret = -4;
                break;
            }
            let mut next = *end;
            if next.is_null() {
                next = png_malloc_base(
                    p, offset_of!(PngCompressionBuffer, output) + (*p).zbuffer_size as usize,
                ).cast();
                if next.is_null() {
                    ret = -4;
                    break;
                }
                (*next).next = null_mut();
                *end = next;
            }
            (*z).next_out = buffer_output(next);
            (*z).avail_out = (*p).zbuffer_size;
            output_len = output_len.wrapping_add((*z).avail_out);
            end = addr_of_mut!((*next).next);
        }
        ret = deflate(z, if input_len > 0 { 0 } else { 4 });
        input_len += (*z).avail_in as usize;
        (*z).avail_in = 0;
        if ret != 0 {
            break;
        }
    }

    output_len = output_len.wrapping_sub((*z).avail_out);
    (*z).avail_out = 0;
    (*comp).output_len = output_len;
    if output_len.wrapping_add(prefix) >= MAX_CHUNK {
        (*z).msg = c"compressed data too long".as_ptr();
        ret = -4;
    } else {
        png_zstream_error(p, ret);
    }
    (*p).zowner = 0;
    if ret == 1 && input_len == 0 {
        optimize_cmf(first_out, (*comp).input_len);
        0
    } else {
        ret
    }
}

unsafe fn write_compressed_data(p: P, comp: *mut CompressionState) {
    let mut len = (*comp).output_len;
    let mut output = addr_of_mut!((*comp).output).cast::<u8>();
    let mut avail = 1024;
    let mut next = (*p).zbuffer_list;
    loop {
        let n = avail.min(len);
        png_write_chunk_data(p, output, n as usize);
        len -= n;
        if len == 0 || next.is_null() {
            break;
        }
        avail = (*p).zbuffer_size;
        output = buffer_output(next);
        next = (*next).next;
    }
    if len > 0 {
        png_error(p, c"error writing ancillary chunked compressed data".as_ptr());
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_write_IHDR(
    p: P, width: u32, height: u32, depth: c_int, color: c_int,
    mut compression: c_int, mut filter: c_int, mut interlace: c_int,
) {
    let channels = match color {
        0 if matches!(depth, 1 | 2 | 4 | 8 | 16) => 1,
        2 if matches!(depth, 8 | 16) => 3,
        3 if matches!(depth, 1 | 2 | 4 | 8) => 1,
        4 if matches!(depth, 8 | 16) => 2,
        6 if matches!(depth, 8 | 16) => 4,
        0 => png_error(p, c"Invalid bit depth for grayscale image".as_ptr()),
        2 => png_error(p, c"Invalid bit depth for RGB image".as_ptr()),
        3 => png_error(p, c"Invalid bit depth for paletted image".as_ptr()),
        4 => png_error(p, c"Invalid bit depth for grayscale+alpha image".as_ptr()),
        6 => png_error(p, c"Invalid bit depth for RGBA image".as_ptr()),
        _ => png_error(p, c"Invalid image color type specified".as_ptr()),
    };
    (*p).channels = channels;
    if compression != 0 {
        png_warning(p, c"Invalid compression type specified".as_ptr());
        compression = 0;
    }
    if filter != 0
        && !(filter == 64 && (*p).mng_features_permitted & 4 != 0
            && (*p).mode & HAVE_PNG_SIGNATURE == 0 && matches!(color, 2 | 6))
    {
        png_warning(p, c"Invalid filter type specified".as_ptr());
        filter = 0;
    }
    if !matches!(interlace, 0 | 1) {
        png_warning(p, c"Invalid interlace type specified".as_ptr());
        interlace = 1;
    }
    (*p).bit_depth = depth as u8;
    (*p).color_type = color as u8;
    (*p).interlaced = interlace as u8;
    (*p).filter_type = filter as u8;
    (*p).compression_type = compression as u8;
    (*p).width = width;
    (*p).height = height;
    (*p).pixel_depth = (depth as u8).wrapping_mul((*p).channels);
    (*p).rowbytes = rowbytes((*p).pixel_depth as usize, width);
    (*p).usr_width = (*p).width;
    (*p).usr_bit_depth = (*p).bit_depth;
    (*p).usr_channels = (*p).channels;

    let mut buf = [0u8; 13];
    buf[..4].copy_from_slice(&width.to_be_bytes());
    buf[4..8].copy_from_slice(&height.to_be_bytes());
    buf[8..].copy_from_slice(&[depth as u8, color as u8, compression as u8, filter as u8, interlace as u8]);
    complete_chunk(p, u32::from_be_bytes(*b"IHDR"), buf.as_mut_ptr(), buf.len());
    (*p).first_frame_width = width;
    (*p).first_frame_height = height;
    if (*p).do_filter == 0 {
        (*p).do_filter = if (*p).color_type == 3 || (*p).bit_depth < 8 {
            FILTER_NONE
        } else {
            FILTER_NONE | FILTER_SUB | NEED_PREV
        };
    }
    (*p).mode = HAVE_IHDR;
}

#[no_mangle]
pub unsafe extern "C" fn png_write_PLTE(p: P, palette: *const PngColor, count: u32) {
    let max = if (*p).color_type == 3 { 1u32 << (*p).bit_depth } else { 256 };
    if (count == 0 && (*p).mng_features_permitted & 1 == 0) || count > max {
        if (*p).color_type == 3 {
            png_error(p, c"Invalid number of colors in palette".as_ptr());
        }
        png_warning(p, c"Invalid number of colors in palette".as_ptr());
        return;
    }
    if (*p).color_type & 2 == 0 {
        png_warning(p, c"Ignoring request to write a PLTE chunk in grayscale PNG".as_ptr());
        return;
    }
    (*p).num_palette = count as u16;
    chunk_header(p, u32::from_be_bytes(*b"PLTE"), count * 3);
    let mut buf = [0u8; 3];
    for i in 0..count as usize {
        let pal = palette.add(i);
        buf = [(*pal).red, (*pal).green, (*pal).blue];
        png_write_chunk_data(p, buf.as_mut_ptr(), 3);
    }
    png_write_chunk_end(p);
    (*p).mode |= HAVE_PLTE;
}

unsafe fn emit_image_data(p: P, data: *mut u8, size: u32) {
    if (*p).mode & HAVE_IDAT == 0 && (*p).compression_type == 0 {
        optimize_cmf(data, image_size(p));
    }
    if size > 0 {
        if (*p).num_frames_written == 0 {
            complete_chunk(p, IDAT, data, size as usize);
        } else {
            png_write_fdAT(p, data, size as usize);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_compress_IDAT(p: P, input: *const u8, mut input_len: usize, flush: c_int) {
    let z = addr_of_mut!((*p).zstream);
    if (*p).zowner != IDAT {
        if (*p).zbuffer_list.is_null() {
            (*p).zbuffer_list = png_malloc(
                p, offset_of!(PngCompressionBuffer, output) + (*p).zbuffer_size as usize,
            ).cast();
            (*(*p).zbuffer_list).next = null_mut();
        } else {
            png_free_buffer_list(p, addr_of_mut!((*(*p).zbuffer_list).next));
        }
        if deflate_claim(p, IDAT, image_size(p)) != 0 {
            png_error(p, (*z).msg);
        }
        (*z).next_out = buffer_output((*p).zbuffer_list);
        (*z).avail_out = (*p).zbuffer_size;
    }
    (*z).next_in = input;
    (*z).avail_in = 0;
    loop {
        let avail = input_len.min(u32::MAX as usize) as u32;
        (*z).avail_in = avail;
        input_len -= avail as usize;
        let ret = deflate(z, if input_len > 0 { 0 } else { flush });
        input_len += (*z).avail_in as usize;
        (*z).avail_in = 0;
        if (*z).avail_out == 0 {
            let data = buffer_output((*p).zbuffer_list);
            let size = (*p).zbuffer_size;
            emit_image_data(p, data, size);
            (*p).mode |= HAVE_IDAT;
            (*z).next_out = data;
            (*z).avail_out = size;
            if ret == 0 && flush != 0 {
                continue;
            }
        }
        if ret == 0 {
            if input_len == 0 {
                if flush == 4 {
                    png_error(p, c"Z_OK on Z_FINISH with output space".as_ptr());
                }
                return;
            }
        } else if ret == 1 && flush == 4 {
            let data = buffer_output((*p).zbuffer_list);
            let size = (*p).zbuffer_size.wrapping_sub((*z).avail_out);
            emit_image_data(p, data, size);
            (*z).avail_out = 0;
            (*z).next_out = null_mut();
            (*p).mode |= HAVE_IDAT | AFTER_IDAT;
            (*p).zowner = 0;
            return;
        } else {
            png_zstream_error(p, ret);
            png_error(p, (*z).msg);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_write_IEND(p: P) {
    complete_chunk(p, u32::from_be_bytes(*b"IEND"), null(), 0);
    (*p).mode |= HAVE_IEND;
}

#[no_mangle]
pub unsafe extern "C" fn png_write_gAMA_fixed(p: P, gamma: i32) {
    emit!(p, b"gAMA", gamma.to_be_bytes());
}

#[no_mangle]
pub unsafe extern "C" fn png_write_sRGB(p: P, intent: c_int) {
    if intent >= 4 {
        png_warning(p, c"Invalid sRGB rendering intent specified".as_ptr());
    }
    emit!(p, b"sRGB", [intent as u8]);
}

#[no_mangle]
pub unsafe extern "C" fn png_write_iCCP(p: P, name: *const c_char, profile: *const u8, len: u32) {
    if profile.is_null() {
        png_error(p, c"No profile for iCCP chunk".as_ptr());
    }
    if len < 132 {
        png_error(p, c"ICC profile too short".as_ptr());
    }
    if u32::from_be_bytes(profile.cast::<[u8; 4]>().read()) != len {
        png_error(p, c"Incorrect data in iCCP".as_ptr());
    }
    if *profile.add(8) > 3 && len & 3 != 0 {
        png_error(p, c"ICC profile length invalid (not a multiple of 4)".as_ptr());
    }
    if u32::from_be_bytes(profile.cast::<[u8; 4]>().read()) != len {
        png_error(p, c"Profile length does not match profile".as_ptr());
    }
    let mut new_name = [0u8; 81];
    let n = png_check_keyword(p, name, new_name.as_mut_ptr());
    if n == 0 {
        png_error(p, c"iCCP: invalid keyword".as_ptr());
    }
    new_name[n as usize + 1] = 0;
    let prefix = n + 2;
    let mut comp = CompressionState::new(profile, len as usize);
    let cp = addr_of_mut!(comp);
    let tag = u32::from_be_bytes(*b"iCCP");
    if text_compress(p, tag, cp, prefix) != 0 {
        png_error(p, (*p).zstream.msg);
    }
    chunk_header(p, tag, prefix.wrapping_add((*cp).output_len));
    png_write_chunk_data(p, new_name.as_mut_ptr(), prefix as usize);
    write_compressed_data(p, cp);
    png_write_chunk_end(p);
}

#[no_mangle]
pub unsafe extern "C" fn png_write_sPLT(p: P, palette: *const PngSplt) {
    let mut name = [0u8; 80];
    let mut buf = [0u8; 10];
    let entry_size = if (*palette).depth == 8 { 6usize } else { 10 };
    let palette_size = entry_size.wrapping_mul((*palette).nentries as usize);
    let n = png_check_keyword(p, (*palette).name, name.as_mut_ptr());
    if n == 0 {
        png_error(p, c"sPLT: invalid keyword".as_ptr());
    }
    chunk_header(p, u32::from_be_bytes(*b"sPLT"), (n + 2).wrapping_add(palette_size as u32));
    png_write_chunk_data(p, name.as_mut_ptr(), n as usize + 1);
    png_write_chunk_data(p, ptr::addr_of!((*palette).depth), 1);
    let mut entry = (*palette).entries;
    while entry < (*palette).entries.wrapping_offset((*palette).nentries as isize) {
        let rgba = [(*entry).red, (*entry).green, (*entry).blue, (*entry).alpha];
        if (*palette).depth == 8 {
            for (out, value) in buf[..4].iter_mut().zip(rgba) {
                *out = value as u8;
            }
            buf[4..6].copy_from_slice(&(*entry).frequency.to_be_bytes());
        } else {
            for (out, value) in buf[..8].chunks_exact_mut(2).zip(rgba) {
                out.copy_from_slice(&value.to_be_bytes());
            }
            buf[8..10].copy_from_slice(&(*entry).frequency.to_be_bytes());
        }
        png_write_chunk_data(p, buf.as_mut_ptr(), entry_size);
        entry = entry.add(1);
    }
    png_write_chunk_end(p);
}

#[no_mangle]
pub unsafe extern "C" fn png_write_sBIT(p: P, sbit: *const PngColor8, color: c_int) {
    let mut buf = [0u8; 4];
    let mut len;
    if color & 2 != 0 {
        let max = if color == 3 { 8 } else { (*p).usr_bit_depth };
        let rgb = [(*sbit).red, (*sbit).green, (*sbit).blue];
        if rgb.into_iter().any(|v| v == 0 || v > max) {
            png_warning(p, c"Invalid sBIT depth specified".as_ptr());
            return;
        }
        buf[..3].copy_from_slice(&rgb);
        len = 3;
    } else {
        let gray = (*sbit).gray;
        if gray == 0 || gray > (*p).usr_bit_depth {
            png_warning(p, c"Invalid sBIT depth specified".as_ptr());
            return;
        }
        buf[0] = gray;
        len = 1;
    }
    if color & 4 != 0 {
        let alpha = (*sbit).alpha;
        if alpha == 0 || alpha > (*p).usr_bit_depth {
            png_warning(p, c"Invalid sBIT depth specified".as_ptr());
            return;
        }
        buf[len] = alpha;
        len += 1;
    }
    complete_chunk(p, u32::from_be_bytes(*b"sBIT"), buf.as_mut_ptr(), len);
}

#[no_mangle]
pub unsafe extern "C" fn png_write_cHRM_fixed(p: P, xy: *const PngXy) {
    let mut buf = [0u8; 32];
    let values = [
        (*xy).whitex, (*xy).whitey, (*xy).redx, (*xy).redy,
        (*xy).greenx, (*xy).greeny, (*xy).bluex, (*xy).bluey,
    ];
    for (out, value) in buf.chunks_exact_mut(4).zip(values) {
        out.copy_from_slice(&value.to_be_bytes());
    }
    complete_chunk(p, u32::from_be_bytes(*b"cHRM"), buf.as_mut_ptr(), 32);
}

unsafe fn rgb16(color: *const PngColor16) -> [u8; 6] {
    let [r0, r1] = (*color).red.to_be_bytes();
    let [g0, g1] = (*color).green.to_be_bytes();
    let [b0, b1] = (*color).blue.to_be_bytes();
    [r0, r1, g0, g1, b0, b1]
}

#[no_mangle]
pub unsafe extern "C" fn png_write_tRNS(
    p: P, trans_alpha: *const u8, values: *const PngColor16, count: c_int, color: c_int,
) {
    match color {
        3 => {
            if count <= 0 || count > (*p).num_palette as c_int {
                png_app_warning(p, c"Invalid number of transparent colors specified".as_ptr());
                return;
            }
            complete_chunk(p, u32::from_be_bytes(*b"tRNS"), trans_alpha, count as usize);
        }
        0 => {
            if (*values).gray as u32 >= 1u32 << (*p).bit_depth {
                png_app_warning(p, c"Ignoring attempt to write tRNS chunk out-of-range for bit_depth".as_ptr());
                return;
            }
            emit!(p, b"tRNS", (*values).gray.to_be_bytes());
        }
        2 => {
            let buf = rgb16(values);
            if (*p).bit_depth == 8 && (buf[0] | buf[2] | buf[4]) != 0 {
                png_app_warning(p, c"Ignoring attempt to write 16-bit tRNS chunk when bit_depth is 8".as_ptr());
                return;
            }
            emit!(p, b"tRNS", buf);
        }
        _ => png_app_warning(p, c"Can't write tRNS with an alpha channel".as_ptr()),
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_write_bKGD(p: P, back: *const PngColor16, color: c_int) {
    if color == 3 {
        if ((*p).num_palette != 0 || (*p).mng_features_permitted & 1 == 0)
            && (*back).index as u16 >= (*p).num_palette
        {
            png_warning(p, c"Invalid background palette index".as_ptr());
            return;
        }
        emit!(p, b"bKGD", [(*back).index]);
    } else if color & 2 != 0 {
        let buf = rgb16(back);
        if (*p).bit_depth == 8 && (buf[0] | buf[2] | buf[4]) != 0 {
            png_warning(p, c"Ignoring attempt to write 16-bit bKGD chunk when bit_depth is 8".as_ptr());
            return;
        }
        emit!(p, b"bKGD", buf);
    } else {
        if (*back).gray as u32 >= 1u32 << (*p).bit_depth {
            png_warning(p, c"Ignoring attempt to write bKGD chunk out-of-range for bit_depth".as_ptr());
            return;
        }
        emit!(p, b"bKGD", (*back).gray.to_be_bytes());
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_write_cICP(p: P, primaries: u8, transfer: u8, matrix: u8, full_range: u8) {
    chunk_header(p, u32::from_be_bytes(*b"cICP"), 4);
    let mut buf = [primaries, transfer, matrix, full_range];
    png_write_chunk_data(p, buf.as_mut_ptr(), 4);
    png_write_chunk_end(p);
}

#[no_mangle]
pub unsafe extern "C" fn png_write_cLLI_fixed(p: P, max_cll: u32, max_fall: u32) {
    let mut buf = [0u8; 8];
    buf[..4].copy_from_slice(&max_cll.to_be_bytes());
    buf[4..].copy_from_slice(&max_fall.to_be_bytes());
    complete_chunk(p, u32::from_be_bytes(*b"cLLI"), buf.as_mut_ptr(), 8);
}

#[no_mangle]
pub unsafe extern "C" fn png_write_mDCV_fixed(
    p: P, red_x: u16, red_y: u16, green_x: u16, green_y: u16,
    blue_x: u16, blue_y: u16, white_x: u16, white_y: u16, max_dl: u32, min_dl: u32,
) {
    let mut buf = [0u8; 24];
    let xy = [red_x, red_y, green_x, green_y, blue_x, blue_y, white_x, white_y];
    for (out, value) in buf[..16].chunks_exact_mut(2).zip(xy) {
        out.copy_from_slice(&value.to_be_bytes());
    }
    buf[16..20].copy_from_slice(&max_dl.to_be_bytes());
    buf[20..24].copy_from_slice(&min_dl.to_be_bytes());
    complete_chunk(p, u32::from_be_bytes(*b"mDCV"), buf.as_mut_ptr(), 24);
}

#[no_mangle]
pub unsafe extern "C" fn png_write_eXIf(p: P, exif: *mut u8, count: c_int) {
    chunk_header(p, u32::from_be_bytes(*b"eXIf"), count as u32);
    let mut buf = [0u8; 1];
    for i in 0..count {
        buf[0] = *exif.add(i as usize);
        png_write_chunk_data(p, buf.as_mut_ptr(), 1);
    }
    png_write_chunk_end(p);
}

#[no_mangle]
pub unsafe extern "C" fn png_write_hIST(p: P, hist: *const u16, count: c_int) {
    if count > (*p).num_palette as c_int {
        png_warning(p, c"Invalid number of histogram entries specified".as_ptr());
        return;
    }
    chunk_header(p, u32::from_be_bytes(*b"hIST"), (count as u32).wrapping_mul(2));
    let mut buf = [0u8; 3];
    for i in 0..count {
        png_save_uint_16(buf.as_mut_ptr(), *hist.add(i as usize) as c_uint);
        png_write_chunk_data(p, buf.as_mut_ptr(), 2);
    }
    png_write_chunk_end(p);
}

#[no_mangle]
pub unsafe extern "C" fn png_write_tEXt(p: P, key: *const c_char, text: *const c_char, _text_len: usize) {
    let mut new_key = [0u8; 80];
    let n = png_check_keyword(p, key, new_key.as_mut_ptr());
    if n == 0 {
        png_error(p, c"tEXt: invalid keyword".as_ptr());
    }
    let len = if text.is_null() || *text == 0 { 0 } else { strlen(text) };
    let prefix = n as usize + 1;
    if len > MAX_CHUNK as usize - prefix {
        png_error(p, c"tEXt: text too long".as_ptr());
    }
    chunk_header(p, u32::from_be_bytes(*b"tEXt"), (prefix + len) as u32);
    png_write_chunk_data(p, new_key.as_mut_ptr(), prefix);
    if len != 0 {
        png_write_chunk_data(p, text.cast(), len);
    }
    png_write_chunk_end(p);
}

#[no_mangle]
pub unsafe extern "C" fn png_write_zTXt(p: P, key: *const c_char, text: *const c_char, compression: c_int) {
    if compression == -1 {
        png_write_tEXt(p, key, text, 0);
        return;
    }
    if compression != 0 {
        png_error(p, c"zTXt: invalid compression type".as_ptr());
    }
    let mut new_key = [0u8; 81];
    let n = png_check_keyword(p, key, new_key.as_mut_ptr());
    if n == 0 {
        png_error(p, c"zTXt: invalid keyword".as_ptr());
    }
    new_key[n as usize + 1] = 0;
    let prefix = n + 2;
    let mut comp = CompressionState::new(text.cast(), if text.is_null() { 0 } else { strlen(text) });
    let cp = addr_of_mut!(comp);
    let tag = u32::from_be_bytes(*b"zTXt");
    if text_compress(p, tag, cp, prefix) != 0 {
        png_error(p, (*p).zstream.msg);
    }
    chunk_header(p, tag, prefix.wrapping_add((*cp).output_len));
    png_write_chunk_data(p, new_key.as_mut_ptr(), prefix as usize);
    write_compressed_data(p, cp);
    png_write_chunk_end(p);
}

#[no_mangle]
pub unsafe extern "C" fn png_write_iTXt(
    p: P, compression: c_int, key: *const c_char,
    lang: *const c_char, lang_key: *const c_char, text: *const c_char,
) {
    let mut new_key = [0u8; 82];
    let n = png_check_keyword(p, key, new_key.as_mut_ptr());
    if n == 0 {
        png_error(p, c"iTXt: invalid keyword".as_ptr());
    }
    let flag = match compression {
        1 | -1 => 0,
        0 | 2 => 1,
        _ => png_error(p, c"iTXt: invalid compression".as_ptr()),
    };
    new_key[n as usize + 1] = flag;
    new_key[n as usize + 2] = 0;
    let key_len = n + 3;
    let lang = if lang.is_null() { c"".as_ptr() } else { lang };
    let lang_key = if lang_key.is_null() { c"".as_ptr() } else { lang_key };
    let text = if text.is_null() { c"".as_ptr() } else { text };
    let lang_len = strlen(lang) + 1;
    let lang_key_len = strlen(lang_key) + 1;
    let mut prefix = key_len;
    prefix += lang_len.min((MAX_CHUNK - prefix) as usize) as u32;
    prefix += lang_key_len.min((MAX_CHUNK - prefix) as usize) as u32;

    let mut comp = CompressionState::new(text.cast(), strlen(text));
    let cp = addr_of_mut!(comp);
    let tag = u32::from_be_bytes(*b"iTXt");
    if flag != 0 {
        if text_compress(p, tag, cp, prefix) != 0 {
            png_error(p, (*p).zstream.msg);
        }
    } else {
        if (*cp).input_len > (MAX_CHUNK - prefix) as usize {
            png_error(p, c"iTXt: uncompressed text too long".as_ptr());
        }
        (*cp).output_len = (*cp).input_len as u32;
    }
    chunk_header(p, tag, prefix.wrapping_add((*cp).output_len));
    png_write_chunk_data(p, new_key.as_mut_ptr(), key_len as usize);
    png_write_chunk_data(p, lang.cast(), lang_len);
    png_write_chunk_data(p, lang_key.cast(), lang_key_len);
    if flag != 0 {
        write_compressed_data(p, cp);
    } else {
        png_write_chunk_data(p, text.cast(), (*cp).output_len as usize);
    }
    png_write_chunk_end(p);
}

unsafe fn write_unit_chunk(p: P, tag: u32, x: u32, y: u32, unit: c_int) {
    let mut buf = [0u8; 9];
    buf[..4].copy_from_slice(&x.to_be_bytes());
    buf[4..8].copy_from_slice(&y.to_be_bytes());
    buf[8] = unit as u8;
    complete_chunk(p, tag, buf.as_mut_ptr(), 9);
}

#[no_mangle]
pub unsafe extern "C" fn png_write_oFFs(p: P, x: i32, y: i32, unit: c_int) {
    if unit >= 2 {
        png_warning(p, c"Unrecognized unit type for oFFs chunk".as_ptr());
    }
    write_unit_chunk(p, u32::from_be_bytes(*b"oFFs"), x as u32, y as u32, unit);
}

#[no_mangle]
pub unsafe extern "C" fn png_write_pCAL(
    p: P, purpose: *mut c_char, x0: i32, x1: i32,
    equation: c_int, count: c_int, units: *const c_char, params: *mut *mut c_char,
) {
    if equation >= 4 {
        png_error(p, c"Unrecognized equation type for pCAL chunk".as_ptr());
    }
    let mut new_purpose = [0u8; 80];
    let n = png_check_keyword(p, purpose, new_purpose.as_mut_ptr());
    if n == 0 {
        png_error(p, c"pCAL: invalid keyword".as_ptr());
    }
    let purpose_len = n as usize + 1;
    let units_len = strlen(units) + usize::from(count != 0);
    let mut total = purpose_len.wrapping_add(units_len).wrapping_add(10);
    let lengths = png_malloc(p, (count as usize).wrapping_mul(size_of::<usize>())).cast::<usize>();
    for i in 0..count {
        let n = strlen(*params.add(i as usize)) + usize::from(i != count - 1);
        *lengths.add(i as usize) = n;
        total = total.wrapping_add(n);
    }
    chunk_header(p, u32::from_be_bytes(*b"pCAL"), total as u32);
    png_write_chunk_data(p, new_purpose.as_mut_ptr(), purpose_len);
    let mut buf = [0u8; 10];
    buf[..4].copy_from_slice(&x0.to_be_bytes());
    buf[4..8].copy_from_slice(&x1.to_be_bytes());
    buf[8] = equation as u8;
    buf[9] = count as u8;
    png_write_chunk_data(p, buf.as_mut_ptr(), 10);
    png_write_chunk_data(p, units.cast(), units_len);
    for i in 0..count as usize * usize::from(count > 0) {
        png_write_chunk_data(p, (*params.add(i)).cast(), *lengths.add(i));
    }
    png_free(p, lengths.cast());
    png_write_chunk_end(p);
}

#[no_mangle]
pub unsafe extern "C" fn png_write_sCAL_s(p: P, unit: c_int, width: *const c_char, height: *const c_char) {
    let wlen = strlen(width);
    let hlen = strlen(height);
    let total = wlen + hlen + 2;
    if total > 64 {
        png_warning(p, c"Can't write sCAL (buffer too small)".as_ptr());
        return;
    }
    let mut buf = [0u8; 64];
    buf[0] = unit as u8;
    let b = buf.as_mut_ptr();
    ptr::copy_nonoverlapping(width.cast::<u8>(), b.add(1), wlen + 1);
    ptr::copy_nonoverlapping(height.cast::<u8>(), b.add(wlen + 2), hlen);
    complete_chunk(p, u32::from_be_bytes(*b"sCAL"), b, total);
}

#[no_mangle]
pub unsafe extern "C" fn png_write_pHYs(p: P, x: u32, y: u32, unit: c_int) {
    if unit >= 2 {
        png_warning(p, c"Unrecognized unit type for pHYs chunk".as_ptr());
    }
    write_unit_chunk(p, u32::from_be_bytes(*b"pHYs"), x, y, unit);
}

#[no_mangle]
pub unsafe extern "C" fn png_write_tIME(p: P, time: *const PngTime) {
    if !(1..=12).contains(&(*time).month)
        || !(1..=31).contains(&(*time).day)
        || (*time).hour > 23 || (*time).second > 60
    {
        png_warning(p, c"Invalid time specified for tIME chunk".as_ptr());
        return;
    }
    let [hi, lo] = (*time).year.to_be_bytes();
    emit!(p, b"tIME", [hi, lo, (*time).month, (*time).day, (*time).hour, (*time).minute, (*time).second]);
}

#[no_mangle]
pub unsafe extern "C" fn png_write_acTL(p: P, mut frames: u32, plays: u32) {
    (*p).num_frames_to_write = frames;
    if (*p).apng_flags & 1 != 0 {
        frames = frames.wrapping_sub(1);
    }
    let mut buf = [0u8; 8];
    buf[..4].copy_from_slice(&frames.to_be_bytes());
    buf[4..].copy_from_slice(&plays.to_be_bytes());
    complete_chunk(p, u32::from_be_bytes(*b"acTL"), buf.as_mut_ptr(), 8);
}

#[no_mangle]
pub unsafe extern "C" fn png_write_fcTL(
    p: P, width: u32, height: u32, x: u32, y: u32,
    delay_num: u16, delay_den: u16, dispose: u8, blend: u8,
) {
    if (*p).num_frames_written == 0 && (x != 0 || y != 0) {
        png_error(p, c"Non-zero frame offset in leading fcTL".as_ptr());
    }
    if (*p).num_frames_written == 0 && (width != (*p).first_frame_width || height != (*p).first_frame_height) {
        png_error(p, c"Incorrect frame size in leading fcTL".as_ptr());
    }
    png_ensure_fcTL_is_valid(p, width, height, x, y, delay_num, delay_den, dispose, blend);
    let mut buf = [0u8; 26];
    let values = [(*p).next_seq_num, width, height, x, y];
    for (out, value) in buf[..20].chunks_exact_mut(4).zip(values) {
        out.copy_from_slice(&value.to_be_bytes());
    }
    buf[20..22].copy_from_slice(&delay_num.to_be_bytes());
    buf[22..24].copy_from_slice(&delay_den.to_be_bytes());
    buf[24] = dispose;
    buf[25] = blend;
    complete_chunk(p, u32::from_be_bytes(*b"fcTL"), buf.as_mut_ptr(), 26);
    (*p).next_seq_num = (*p).next_seq_num.wrapping_add(1);
}

#[no_mangle]
pub unsafe extern "C" fn png_write_fdAT(p: P, data: *const u8, len: usize) {
    chunk_header(p, u32::from_be_bytes(*b"fdAT"), (len as u32).wrapping_add(4));
    let mut buf = (*p).next_seq_num.to_be_bytes();
    png_write_chunk_data(p, buf.as_mut_ptr(), 4);
    png_write_chunk_data(p, data, len);
    png_write_chunk_end(p);
    (*p).next_seq_num = (*p).next_seq_num.wrapping_add(1);
}

unsafe fn set_pass_dimensions(p: P, pass: usize) {
    (*p).usr_width = pass_extent((*p).width, PASS_START[pass], PASS_INC[pass]);
    (*p).num_rows = pass_extent((*p).height, PASS_YSTART[pass], PASS_YINC[pass]);
}

unsafe fn user_pixel_depth(p: P) -> usize {
    (*p).usr_channels as usize * (*p).usr_bit_depth as usize
}

#[no_mangle]
pub unsafe extern "C" fn png_write_start_row(p: P) {
    let depth = user_pixel_depth(p);
    let size = rowbytes(depth, (*p).width) + 1;
    (*p).transformed_pixel_depth = (*p).pixel_depth;
    (*p).maximum_pixel_depth = depth as u8;
    (*p).row_buf = png_malloc(p, size).cast();
    *(*p).row_buf = 0;

    let mut filters = (*p).do_filter;
    if (*p).height == 1 {
        filters &= !NEED_PREV;
    }
    if (*p).width == 1 {
        filters &= !(FILTER_SUB | FILTER_AVG | FILTER_PAETH);
    }
    if filters == 0 {
        filters = FILTER_NONE;
    }
    (*p).do_filter = filters;
    let predictive = filters & (FILTER_SUB | NEED_PREV);
    if predictive != 0 && (*p).try_row.is_null() {
        (*p).try_row = png_malloc(p, size).cast();
        if predictive.count_ones() > 1 {
            (*p).tst_row = png_malloc(p, size).cast();
        }
    }
    if filters & NEED_PREV != 0 {
        (*p).prev_row = png_calloc(p, size).cast();
    }
    if (*p).interlaced != 0 && (*p).transformations & TRANSFORM_INTERLACE == 0 {
        set_pass_dimensions(p, 0);
    } else {
        (*p).num_rows = (*p).height;
        (*p).usr_width = (*p).width;
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_write_finish_row(p: P) {
    (*p).row_number = (*p).row_number.wrapping_add(1);
    if (*p).row_number < (*p).num_rows {
        return;
    }
    if (*p).interlaced != 0 {
        (*p).row_number = 0;
        if (*p).transformations & TRANSFORM_INTERLACE != 0 {
            (*p).pass = (*p).pass.wrapping_add(1);
        } else {
            loop {
                (*p).pass = (*p).pass.wrapping_add(1);
                if (*p).pass >= 7 {
                    break;
                }
                set_pass_dimensions(p, (*p).pass as usize);
                if (*p).transformations & TRANSFORM_INTERLACE != 0
                    || ((*p).usr_width != 0 && (*p).num_rows != 0)
                {
                    break;
                }
            }
        }
        if (*p).pass < 7 {
            if !(*p).prev_row.is_null() {
                let size = rowbytes(user_pixel_depth(p), (*p).width) + 1;
                ptr::write_bytes((*p).prev_row, 0, size);
            }
            return;
        }
    }
    png_compress_IDAT(p, null(), 0, 4);
}

#[no_mangle]
pub unsafe extern "C" fn png_do_write_interlace(info: *mut PngRowInfo, row: *mut u8, pass: c_int) {
    if !(0..6).contains(&pass) {
        return;
    }
    let pass = pass as usize;
    let start = PASS_START[pass];
    let step = PASS_INC[pass];
    let depth = (*info).pixel_depth as usize;
    let width = (*info).width;
    if matches!(depth, 1 | 2 | 4) {
        let mask = (1u8 << depth) - 1;
        let mut out = 0u8;
        let mut used = 0;
        let mut dst = row;
        for i in (start..width).step_by(step as usize) {
            let bit = i as usize * depth;
            let sample = (*row.add(bit >> 3) >> (8 - depth - (bit & 7))) & mask;
            used += depth;
            out |= sample << (8 - used);
            if used == 8 {
                *dst = out;
                dst = dst.add(1);
                out = 0;
                used = 0;
            }
        }
        if used != 0 {
            *dst = out;
        }
    } else {
        let pixel_bytes = depth >> 3;
        let mut dst = row;
        for i in (start..width).step_by(step as usize) {
            let src = row.add(i as usize * pixel_bytes);
            if dst != src {
                ptr::copy_nonoverlapping(src, dst, pixel_bytes);
            }
            dst = dst.add(pixel_bytes);
        }
    }
    (*info).width = pass_extent(width, start, step);
    (*info).rowbytes = rowbytes(depth, (*info).width);
}

fn magnitude(value: u8) -> usize {
    if value < 128 { value as usize } else { 256 - value as usize }
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let bc = b as i32 - c as i32;
    let ac = a as i32 - c as i32;
    let pa = bc.abs();
    let pb = ac.abs();
    let pc = (bc + ac).abs();
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

unsafe fn setup_filter(
    p: P, filter: u8, bpp: usize, len: usize, score: bool, limit: usize,
) -> usize {
    let src = (*p).row_buf.add(1);
    let dst = (*p).try_row;
    *dst = filter;
    let dst = dst.add(1);
    let prev = (*p).prev_row;
    let first = if filter == 2 { 0 } else { bpp };
    let mut sum = 0usize;
    for i in 0..len.max(first) {
        let left = if i >= bpp && filter != 2 { *src.add(i - bpp) } else { 0 };
        let up = if filter != 1 { *prev.add(i + 1) } else { 0 };
        let predictor = match filter {
            1 => left,
            2 => up,
            3 => ((left as u16 + up as u16) / 2) as u8,
            _ if i < bpp => up,
            _ => paeth(left, up, *prev.add(i - bpp + 1)),
        };
        let value = (*src.add(i)).wrapping_sub(predictor);
        *dst.add(i) = value;
        if score {
            sum += magnitude(value);
            if i >= first && sum > limit {
                break;
            }
        }
    }
    sum
}

#[no_mangle]
pub unsafe extern "C" fn png_write_find_filter(p: P, info: *mut PngRowInfo) {
    let mut filters = (*p).do_filter;
    let bpp = ((*info).pixel_depth as usize + 7) >> 3;
    let len = (*info).rowbytes;
    let row = (*p).row_buf;
    let mut best = row;
    let mut min = usize::MAX - 256;
    if len >= usize::MAX / 128 {
        filters &= 0u8.wrapping_sub(filters);
    } else if filters & FILTER_NONE != 0 && filters != FILTER_NONE {
        min = 0;
        for i in 0..len {
            min += magnitude(*row.add(i + 1));
        }
    }

    for (mask, filter) in [(FILTER_SUB, 1), (FILTER_UP, 2), (FILTER_AVG, 3), (FILTER_PAETH, 4)] {
        if filters == mask {
            setup_filter(p, filter, bpp, len, false, 0);
            best = (*p).try_row;
        } else if filters & mask != 0 {
            let sum = setup_filter(p, filter, bpp, len, true, min);
            if sum < min {
                min = sum;
                best = (*p).try_row;
                if !(*p).tst_row.is_null() {
                    (*p).try_row = (*p).tst_row;
                    (*p).tst_row = best;
                }
            }
        }
    }

    png_compress_IDAT(p, best, (*info).rowbytes.wrapping_add(1), 0);
    if !(*p).prev_row.is_null() {
        let prev = (*p).prev_row;
        (*p).prev_row = (*p).row_buf;
        (*p).row_buf = prev;
    }
    png_write_finish_row(p);
    (*p).flush_rows = (*p).flush_rows.wrapping_add(1);
    if (*p).flush_dist > 0 && (*p).flush_rows >= (*p).flush_dist {
        png_write_flush(p);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_write_reset(p: P) {
    (*p).row_number = 0;
    (*p).pass = 0;
    (*p).mode &= !HAVE_IDAT;
}

#[no_mangle]
pub unsafe extern "C" fn png_write_reinit(p: P, info: *mut PngInfo, width: u32, height: u32) {
    if (*p).num_frames_written == 0 && (width != (*p).first_frame_width || height != (*p).first_frame_height) {
        png_error(p, c"Incorrect frame size in leading fcTL".as_ptr());
    }
    if width > (*p).first_frame_width || height > (*p).first_frame_height {
        png_error(p, c"Oversized frame in fcTL".as_ptr());
    }
    png_set_IHDR(
        p, info, width, height, (*info).bit_depth as c_int, (*info).color_type as c_int,
        (*info).interlace_type as c_int, (*info).compression_type as c_int, (*info).filter_type as c_int,
    );
    (*p).width = width;
    (*p).height = height;
    (*p).rowbytes = rowbytes((*p).pixel_depth as usize, width);
    (*p).usr_width = (*p).width;
}
