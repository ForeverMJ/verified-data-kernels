#![crate_type = "cdylib"]

use std::ffi::c_uint;

/// Reads a big-endian unsigned 16-bit integer.
///
/// # Safety
/// `buf` must be valid for reading two initialized bytes.
#[no_mangle]
pub unsafe extern "C" fn png_get_uint_16(buf: *const u8) -> u16 {
    u16::from_be_bytes(unsafe { buf.cast::<[u8; 2]>().read() })
}

/// Reads a big-endian unsigned 32-bit integer.
///
/// # Safety
/// `buf` must be valid for reading four initialized bytes.
#[no_mangle]
pub unsafe extern "C" fn png_get_uint_32(buf: *const u8) -> u32 {
    u32::from_be_bytes(unsafe { buf.cast::<[u8; 4]>().read() })
}

/// Reads a big-endian signed 32-bit integer, mapping the minimum value to zero.
///
/// # Safety
/// `buf` must be valid for reading four initialized bytes.
#[no_mangle]
pub unsafe extern "C" fn png_get_int_32(buf: *const u8) -> i32 {
    let value = unsafe { png_get_uint_32(buf) } as i32;
    if value == i32::MIN {
        0
    } else {
        value
    }
}

/// Writes the low 16 bits of `value` in big-endian order.
///
/// # Safety
/// `buf` must be valid for writing two bytes.
#[no_mangle]
pub unsafe extern "C" fn png_save_uint_16(buf: *mut u8, value: c_uint) {
    unsafe { buf.cast::<[u8; 2]>().write((value as u16).to_be_bytes()) };
}

/// Writes an unsigned 32-bit integer in big-endian order.
///
/// # Safety
/// `buf` must be valid for writing four bytes.
#[no_mangle]
pub unsafe extern "C" fn png_save_uint_32(buf: *mut u8, value: u32) {
    unsafe { buf.cast::<[u8; 4]>().write(value.to_be_bytes()) };
}

/// Writes a signed 32-bit integer in big-endian two's-complement form.
///
/// # Safety
/// `buf` must be valid for writing four bytes.
#[no_mangle]
pub unsafe extern "C" fn png_save_int_32(buf: *mut u8, value: i32) {
    unsafe { buf.cast::<[u8; 4]>().write(value.to_be_bytes()) };
}
