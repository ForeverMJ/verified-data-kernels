// Derived from zlib's compress.c, uncompr.c, and zutil.c.
// Copyright (C) 1995-2026 Jean-loup Gailly, Mark Adler
// This is an altered source version: a Rust port for the default Linux x86_64 build.
//
// This software is provided 'as-is', without any express or implied
// warranty. In no event will the authors be held liable for any damages
// arising from the use of this software.
//
// Permission is granted to anyone to use this software for any purpose,
// including commercial applications, and to alter it and redistribute it
// freely, subject to the following restrictions:
//
// 1. The origin of this software must not be misrepresented; you must not
//    claim that you wrote the original software. If you use this software
//    in a product, an acknowledgment in the product documentation would be
//    appreciated but is not required.
// 2. Altered source versions must be plainly marked as such, and must not be
//    misrepresented as being the original software.
// 3. This notice may not be removed or altered from any source distribution.

#![crate_type = "cdylib"]

use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};
use std::mem::size_of;
use std::ptr;

const Z_NO_FLUSH: c_int = 0;
const Z_FINISH: c_int = 4;
const Z_OK: c_int = 0;
const Z_STREAM_END: c_int = 1;
const Z_NEED_DICT: c_int = 2;
const Z_STREAM_ERROR: c_int = -2;
const Z_DATA_ERROR: c_int = -3;
const Z_BUF_ERROR: c_int = -5;
const Z_DEFAULT_COMPRESSION: c_int = -1;

type AllocFunc = unsafe extern "C" fn(*mut c_void, c_uint, c_uint) -> *mut c_void;
type FreeFunc = unsafe extern "C" fn(*mut c_void, *mut c_void);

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
    zalloc: Option<AllocFunc>,
    zfree: Option<FreeFunc>,
    opaque: *mut c_void,
    data_type: c_int,
    adler: c_ulong,
    reserved: c_ulong,
}

impl ZStream {
    fn new() -> Self {
        Self {
            next_in: ptr::null(),
            avail_in: 0,
            total_in: 0,
            next_out: ptr::null_mut(),
            avail_out: 0,
            total_out: 0,
            msg: ptr::null(),
            state: ptr::null_mut(),
            zalloc: None,
            zfree: None,
            opaque: ptr::null_mut(),
            data_type: 0,
            adler: 0,
            reserved: 0,
        }
    }
}

extern "C" {
    fn deflateInit_(
        stream: *mut ZStream,
        level: c_int,
        version: *const c_char,
        stream_size: c_int,
    ) -> c_int;
    fn deflate(stream: *mut ZStream, flush: c_int) -> c_int;
    fn deflateEnd(stream: *mut ZStream) -> c_int;

    fn inflateInit_(
        stream: *mut ZStream,
        version: *const c_char,
        stream_size: c_int,
    ) -> c_int;
    fn inflate(stream: *mut ZStream, flush: c_int) -> c_int;
    fn inflateEnd(stream: *mut ZStream) -> c_int;

    fn adler32_simd_built() -> c_int;
    fn crc32_hw_built() -> c_int;

    fn malloc(size: usize) -> *mut c_void;
    fn free(address: *mut c_void);
}

#[inline]
fn take_chunk(remaining: &mut usize) -> c_uint {
    let count = (*remaining).min(c_uint::MAX as usize);
    *remaining -= count;
    count as c_uint
}

#[no_mangle]
pub unsafe extern "C" fn compress2_z(
    dest: *mut u8,
    dest_len: *mut usize,
    source: *const u8,
    mut source_len: usize,
    level: c_int,
) -> c_int {
    if (source_len != 0 && source.is_null())
        || dest_len.is_null()
        || (*dest_len != 0 && dest.is_null())
    {
        return Z_STREAM_ERROR;
    }

    let mut left = *dest_len;
    *dest_len = 0;

    let mut storage = ZStream::new();
    let stream = &raw mut storage;
    let mut err = deflateInit_(stream, level, zlibVersion(), size_of::<ZStream>() as c_int);
    if err != Z_OK {
        return err;
    }

    (*stream).next_out = dest;
    (*stream).avail_out = 0;
    (*stream).next_in = source;
    (*stream).avail_in = 0;

    loop {
        if (*stream).avail_out == 0 {
            (*stream).avail_out = take_chunk(&mut left);
        }
        if (*stream).avail_in == 0 {
            (*stream).avail_in = take_chunk(&mut source_len);
        }

        let flush = if source_len == 0 { Z_FINISH } else { Z_NO_FLUSH };
        err = deflate(stream, flush);
        if err != Z_OK {
            break;
        }
    }

    // Address subtraction also handles the zero-capacity case where both
    // pointers can be null, without requiring an in-allocation offset.
    *dest_len = (*stream).next_out.addr().wrapping_sub(dest.addr());
    deflateEnd(stream);

    if err == Z_STREAM_END { Z_OK } else { err }
}

#[no_mangle]
pub unsafe extern "C" fn compress2(
    dest: *mut u8,
    dest_len: *mut c_ulong,
    source: *const u8,
    source_len: c_ulong,
    level: c_int,
) -> c_int {
    let mut got = *dest_len as usize;
    let ret = compress2_z(dest, &mut got, source, source_len as usize, level);
    *dest_len = got as c_ulong;
    ret
}

#[no_mangle]
pub unsafe extern "C" fn compress_z(
    dest: *mut u8,
    dest_len: *mut usize,
    source: *const u8,
    source_len: usize,
) -> c_int {
    compress2_z(dest, dest_len, source, source_len, Z_DEFAULT_COMPRESSION)
}

#[no_mangle]
pub unsafe extern "C" fn compress(
    dest: *mut u8,
    dest_len: *mut c_ulong,
    source: *const u8,
    source_len: c_ulong,
) -> c_int {
    compress2(dest, dest_len, source, source_len, Z_DEFAULT_COMPRESSION)
}

#[no_mangle]
pub extern "C" fn compressBound_z(source_len: usize) -> usize {
    let bound = source_len
        .wrapping_add(source_len >> 12)
        .wrapping_add(source_len >> 14)
        .wrapping_add(source_len >> 25)
        .wrapping_add(13);

    if bound < source_len { usize::MAX } else { bound }
}

#[no_mangle]
pub extern "C" fn compressBound(source_len: c_ulong) -> c_ulong {
    let bound = compressBound_z(source_len as usize);
    let result = bound as c_ulong;
    if result as usize != bound { c_ulong::MAX } else { result }
}

#[no_mangle]
pub unsafe extern "C" fn uncompress2_z(
    mut dest: *mut u8,
    dest_len: *mut usize,
    source: *const u8,
    source_len: *mut usize,
) -> c_int {
    if source_len.is_null()
        || (*source_len != 0 && source.is_null())
        || dest_len.is_null()
        || (*dest_len != 0 && dest.is_null())
    {
        return Z_STREAM_ERROR;
    }

    let mut len = *source_len;
    let mut left = *dest_len;
    let mut storage = ZStream::new();
    let stream = &raw mut storage;

    if left == 0 && dest.is_null() {
        // Inflate requires non-null next_out even when avail_out is zero.
        dest = (&raw mut (*stream).reserved).cast();
    }

    (*stream).next_in = source;
    (*stream).avail_in = 0;

    let mut err = inflateInit_(stream, zlibVersion(), size_of::<ZStream>() as c_int);
    if err != Z_OK {
        return err;
    }

    (*stream).next_out = dest;
    (*stream).avail_out = 0;

    loop {
        if (*stream).avail_out == 0 {
            (*stream).avail_out = take_chunk(&mut left);
        }
        if (*stream).avail_in == 0 {
            (*stream).avail_in = take_chunk(&mut len);
        }

        err = inflate(stream, Z_NO_FLUSH);
        if err != Z_OK {
            break;
        }
    }

    len = len.wrapping_add((*stream).avail_in as usize);
    left = left.wrapping_add((*stream).avail_out as usize);
    *source_len = (*source_len).wrapping_sub(len);
    *dest_len = (*dest_len).wrapping_sub(left);

    inflateEnd(stream);

    match err {
        Z_STREAM_END => Z_OK,
        Z_NEED_DICT => Z_DATA_ERROR,
        Z_BUF_ERROR if len == 0 => Z_DATA_ERROR,
        _ => err,
    }
}

#[no_mangle]
pub unsafe extern "C" fn uncompress2(
    dest: *mut u8,
    dest_len: *mut c_ulong,
    source: *const u8,
    source_len: *mut c_ulong,
) -> c_int {
    let mut got = *dest_len as usize;
    let mut used = *source_len as usize;
    let ret = uncompress2_z(dest, &mut got, source, &mut used);
    *source_len = used as c_ulong;
    *dest_len = got as c_ulong;
    ret
}

#[no_mangle]
pub unsafe extern "C" fn uncompress_z(
    dest: *mut u8,
    dest_len: *mut usize,
    source: *const u8,
    source_len: usize,
) -> c_int {
    let mut used = source_len;
    uncompress2_z(dest, dest_len, source, &mut used)
}

#[no_mangle]
pub unsafe extern "C" fn uncompress(
    dest: *mut u8,
    dest_len: *mut c_ulong,
    source: *const u8,
    source_len: c_ulong,
) -> c_int {
    let mut used = source_len;
    uncompress2(dest, dest_len, source, &mut used)
}

#[repr(transparent)]
pub struct ErrorMessages([*const c_char; 10]);

// The table is immutable and every entry points to an immutable C string.
unsafe impl Sync for ErrorMessages {}

#[no_mangle]
pub static z_errmsg: ErrorMessages = ErrorMessages([
    c"need dictionary".as_ptr(),
    c"stream end".as_ptr(),
    c"".as_ptr(),
    c"file error".as_ptr(),
    c"stream error".as_ptr(),
    c"data error".as_ptr(),
    c"insufficient memory".as_ptr(),
    c"buffer error".as_ptr(),
    c"incompatible version".as_ptr(),
    c"".as_ptr(),
]);

#[no_mangle]
pub extern "C" fn zError(err: c_int) -> *const c_char {
    let index = if (-6..=2).contains(&err) {
        (2 - err) as usize
    } else {
        9
    };
    z_errmsg.0[index]
}

#[no_mangle]
pub extern "C" fn zlibVersion() -> *const c_char {
    c"1.4.0.1-motley".as_ptr()
}

const fn size_flag(size: usize) -> c_ulong {
    match size {
        2 => 0,
        4 => 1,
        8 => 2,
        _ => 3,
    }
}

#[no_mangle]
pub extern "C" fn zlibCompileFlags() -> c_ulong {
    // In the pinned default Linux x86_64 shared build, z_off_t is off_t
    // (long), vsnprintf returns int, and the optional configuration bits
    // other than the checksum build bits are clear.
    let flags = size_flag(size_of::<c_uint>())
        | (size_flag(size_of::<c_ulong>()) << 2)
        | (size_flag(size_of::<*mut c_void>()) << 4)
        | (size_flag(size_of::<c_long>()) << 6);

    unsafe {
        flags + ((adler32_simd_built() as c_ulong) << 14)
            + ((crc32_hw_built() as c_ulong) << 15)
    }
}

#[no_mangle]
pub extern "C" fn zcalloc(_opaque: *mut c_void, items: c_uint, size: c_uint) -> *mut c_void {
    // The default implementation uses malloc when uInt is wider than 16 bits.
    let bytes = (items as usize).wrapping_mul(size as usize);
    unsafe { malloc(bytes) }
}

#[no_mangle]
pub unsafe extern "C" fn zcfree(_opaque: *mut c_void, address: *mut c_void) {
    free(address);
}
