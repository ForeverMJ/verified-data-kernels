/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 * All rights reserved.
 *
 * This source code is licensed under both the BSD-style license (found in the
 * LICENSE file in the root directory of this source tree) and the GPLv2 (found
 * in the COPYING file in the root directory of this source tree).
 * You may select, at your option, one of the above-listed licenses.
 */

#![crate_type = "cdylib"]

use std::ffi::{c_char, c_int, c_uint, CStr};

// The upstream Linux C enum has unsigned-int representation. A type alias
// preserves that ABI and accepts values outside the named discriminants.
#[allow(non_camel_case_types)]
pub type ZSTD_ErrorCode = c_uint;

const MAX_ERROR_CODE: ZSTD_ErrorCode = 120;
const ERROR_THRESHOLD: usize = (MAX_ERROR_CODE as usize).wrapping_neg();

#[no_mangle]
pub extern "C" fn ZSTD_versionNumber() -> c_uint {
    10_600
}

#[no_mangle]
pub extern "C" fn ZSTD_versionString() -> *const c_char {
    c"1.6.0".as_ptr()
}

#[no_mangle]
pub extern "C" fn ZSTD_isDeterministicBuild() -> c_int {
    1
}

#[inline]
fn is_error(code: usize) -> bool {
    code > ERROR_THRESHOLD
}

#[inline]
fn error_code(code: usize) -> ZSTD_ErrorCode {
    if is_error(code) {
        code.wrapping_neg() as ZSTD_ErrorCode
    } else {
        0
    }
}

fn error_string(code: ZSTD_ErrorCode) -> &'static CStr {
    match code {
        0 => c"No error detected",
        1 => c"Error (generic)",
        10 => c"Unknown frame descriptor",
        12 => c"Version not supported",
        14 => c"Unsupported frame parameter",
        16 => c"Frame requires too much memory for decoding",
        20 => c"Data corruption detected",
        22 => c"Restored data doesn't match checksum",
        24 => c"Header of Literals' block doesn't respect format specification",
        30 => c"Dictionary is corrupted",
        32 => c"Dictionary mismatch",
        34 => c"Cannot create Dictionary from provided samples",
        40 => c"Unsupported parameter",
        41 => c"Unsupported combination of parameters",
        42 => c"Parameter is out of bound",
        44 => c"tableLog requires too much memory : unsupported",
        46 => c"Unsupported max Symbol Value : too large",
        48 => c"Specified maxSymbolValue is too small",
        49 => c"This mode cannot generate an uncompressed block",
        50 => c"pledged buffer stability condition is not respected",
        60 => c"Operation not authorized at current processing stage",
        62 => c"Context should be init first",
        64 => c"Allocation error : not enough memory",
        66 => c"workSpace buffer is not large enough",
        70 => c"Destination buffer is too small",
        72 => c"Src size is incorrect",
        74 => c"Operation on NULL destination buffer",
        80 => c"Operation made no progress over multiple calls, due to output buffer being full",
        82 => c"Operation made no progress over multiple calls, due to input being empty",
        100 => c"Frame index is too large",
        102 => c"An I/O error occurred when reading/seeking",
        104 => c"Destination buffer is wrong",
        105 => c"Source buffer is wrong",
        106 => c"Block-level external sequence producer returned an error code",
        107 => c"External sequences are not valid",
        _ => c"Unspecified error code",
    }
}

#[no_mangle]
pub extern "C" fn ZSTD_isError(code: usize) -> c_uint {
    is_error(code) as c_uint
}

#[no_mangle]
pub extern "C" fn ZSTD_getErrorCode(code: usize) -> ZSTD_ErrorCode {
    error_code(code)
}

#[no_mangle]
pub extern "C" fn ZSTD_getErrorName(code: usize) -> *const c_char {
    error_string(error_code(code)).as_ptr()
}

#[no_mangle]
pub extern "C" fn ZSTD_getErrorString(code: ZSTD_ErrorCode) -> *const c_char {
    error_string(code).as_ptr()
}

#[no_mangle]
pub extern "C" fn ERR_getErrorString(code: ZSTD_ErrorCode) -> *const c_char {
    error_string(code).as_ptr()
}
