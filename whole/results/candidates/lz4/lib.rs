use core::ffi::{c_char, c_int};
use core::ptr;

const MAX_INPUT_SIZE: c_int = 0x7e00_0000;
const LENGTH_MASK: usize = 15;
const MIN_MATCH: usize = 4;
const LAST_LITERALS: usize = 5;
const MATCH_FIND_LIMIT: usize = 12;
const MATCH_INPUT_MARGIN: usize = 2 + 1 + LAST_LITERALS;

#[no_mangle]
pub extern "C" fn LZ4_compressBound(input_size: c_int) -> c_int {
    if !(0..=MAX_INPUT_SIZE).contains(&input_size) {
        return 0;
    }
    input_size + input_size / 255 + 16
}

#[inline]
fn decode_error(consumed: usize) -> c_int {
    -1 - consumed as c_int
}

// A literal extension must start before its limit. Both kinds of
// extension check their limit after consuming each byte.
unsafe fn extended_length(
    src: *const u8,
    src_len: usize,
    input: &mut usize,
    limit: usize,
    check_start: bool,
) -> Option<usize> {
    if check_start && *input >= limit {
        return None;
    }

    let mut length = LENGTH_MASK;
    loop {
        if *input >= src_len {
            return None;
        }
        let byte = unsafe { src.add(*input).read() };
        *input += 1;
        if *input > limit {
            return None;
        }
        length = length.checked_add(byte as usize)?;
        if byte != 255 {
            return Some(length);
        }
    }
}

/// Decode a single LZ4 block without a dictionary.
///
/// # Safety
///
/// For positive sizes, `src` and `dst` must describe valid buffers of
/// `compressed_size` readable bytes and `dst_capacity` writable bytes,
/// respectively. If the buffers overlap, their placement must satisfy LZ4's
/// in-place decompression requirements.
#[no_mangle]
pub unsafe extern "C" fn LZ4_decompress_safe(
    src: *const c_char,
    dst: *mut c_char,
    compressed_size: c_int,
    dst_capacity: c_int,
) -> c_int {
    if src.is_null() || compressed_size <= 0 || dst_capacity < 0 {
        return -1;
    }

    let src = src.cast::<u8>();
    if dst_capacity == 0 {
        return if compressed_size == 1 && unsafe { src.read() } == 0 {
            0
        } else {
            -1
        };
    }
    if dst.is_null() {
        return -1;
    }

    let dst = dst.cast::<u8>();
    let src_len = compressed_size as usize;
    let dst_len = dst_capacity as usize;
    let mut input = 0;
    let mut output = 0;

    loop {
        if input == src_len {
            return decode_error(input);
        }
        let token = unsafe { src.add(input).read() } as usize;
        input += 1;

        let mut literals = token >> 4;
        if literals == LENGTH_MASK {
            let limit = src_len.saturating_sub(LENGTH_MASK);
            let Some(length) =
                (unsafe { extended_length(src, src_len, &mut input, limit, true) })
            else {
                return decode_error(input);
            };
            literals = length;
        }

        let input_left = src_len - input;
        let output_left = dst_len - output;
        if literals > input_left || literals > output_left {
            return decode_error(input);
        }

        let final_sequence = input_left - literals < MATCH_INPUT_MARGIN
            || output_left - literals < MATCH_FIND_LIMIT;
        if final_sequence && literals != input_left {
            return decode_error(input);
        }

        if literals != 0 {
            unsafe { ptr::copy(src.add(input), dst.add(output), literals) };
        }
        input += literals;
        output += literals;
        if final_sequence {
            return output as c_int;
        }

        let offset = unsafe {
            u16::from_le_bytes([src.add(input).read(), src.add(input + 1).read()])
        } as usize;
        input += 2;

        let mut match_length = token & LENGTH_MASK;
        if match_length == LENGTH_MASK {
            let limit = src_len - LAST_LITERALS + 1;
            let Some(length) =
                (unsafe { extended_length(src, src_len, &mut input, limit, false) })
            else {
                return decode_error(input);
            };
            match_length = length;
        }
        let Some(match_length) = match_length.checked_add(MIN_MATCH) else {
            return decode_error(input);
        };
        if offset > output || match_length > (dst_len - output).saturating_sub(LAST_LITERALS) {
            return decode_error(input);
        }

        if offset == 0 {
            // Preserve the legacy zero-offset behavior without reading unwritten bytes.
            unsafe { ptr::write_bytes(dst.add(output), 0, match_length) };
        } else {
            let first = match_length.min(offset);
            unsafe {
                ptr::copy_nonoverlapping(dst.add(output - offset), dst.add(output), first);
            }

            // Once one period is initialized, repeat it using disjoint copies.
            let mut copied = first;
            while copied < match_length {
                let count = copied.min(match_length - copied);
                unsafe {
                    ptr::copy_nonoverlapping(dst.add(output), dst.add(output + copied), count);
                }
                copied += count;
            }
        }
        output += match_length;
    }
}
