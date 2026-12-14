#![allow(non_camel_case_types, non_snake_case)]

use std::ffi::{c_int, c_void};
use std::mem::size_of;
use std::ptr;

type FlacBool = c_int;
pub type FLAC__BitReaderReadCallback =
    Option<unsafe extern "C" fn(*mut u8, *mut usize, *mut c_void) -> FlacBool>;

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn calloc(count: usize, size: usize) -> *mut c_void;
    fn realloc(p: *mut c_void, size: usize) -> *mut c_void;
    fn free(p: *mut c_void);

    static FLAC__crc16_table: [[u16; 256]; 8];
    static FLAC__STREAM_METADATA_LENGTH_LEN: u32;
    fn FLAC__crc16_update_words64(words: *const u64, len: u32, crc: u16) -> u16;
    fn FLAC__crc16(data: *const u8, len: u32) -> u16;
    fn FLAC__crc8(data: *const u8, len: u32) -> u8;
}

const READER_CAPACITY: u32 = 65536 / 64;
const WRITER_CAPACITY: u32 = 32768 / 8;
const UNSET: u32 = u32::MAX;

#[repr(C)]
pub struct FLAC__BitReader {
    buffer: *mut u64,
    capacity: u32,
    words: u32,
    bytes: u32,
    consumed_words: u32,
    consumed_bits: u32,
    read_crc16: u32,
    crc16_offset: u32,
    crc16_align: u32,
    read_limit_set: FlacBool,
    read_limit: u32,
    last_seen_framesync: u32,
    read_callback: FLAC__BitReaderReadCallback,
    client_data: *mut c_void,
}

#[repr(C)]
pub struct FLAC__BitWriter {
    buffer: *mut u64,
    accum: u64,
    capacity: u32,
    words: u32,
    bits: u32,
}

#[inline]
fn crc16_byte(crc: u32, byte: u8) -> u32 {
    ((crc << 8) & 0xffff)
        ^ unsafe { FLAC__crc16_table[0][((crc >> 8) ^ u32::from(byte)) as usize] as u32 }
}

unsafe fn reader_crc_block(br: *mut FLAC__BitReader) {
    if (*br).consumed_words > (*br).crc16_offset && (*br).crc16_align != 0 {
        let word = *(*br).buffer.add((*br).crc16_offset as usize);
        (*br).crc16_offset += 1;
        while (*br).crc16_align < 64 {
            let shift = 56u32.wrapping_sub((*br).crc16_align);
            let byte = word.checked_shr(shift).unwrap_or(0) as u8;
            (*br).read_crc16 = crc16_byte((*br).read_crc16, byte);
            (*br).crc16_align += 8;
        }
        (*br).crc16_align = 0;
    }
    if (*br).consumed_words > (*br).crc16_offset {
        (*br).read_crc16 = FLAC__crc16_update_words64(
            (*br).buffer.add((*br).crc16_offset as usize),
            (*br).consumed_words - (*br).crc16_offset,
            (*br).read_crc16 as u16,
        ) as u32;
    }
    (*br).crc16_offset = 0;
}

unsafe fn reader_refill(br: *mut FLAC__BitReader) -> bool {
    if (*br).consumed_words != 0 {
        (*br).last_seen_framesync = UNSET;
        reader_crc_block(br);
        let start = (*br).consumed_words;
        let end = (*br).words + u32::from((*br).bytes != 0);
        ptr::copy(
            (*br).buffer.add(start as usize),
            (*br).buffer,
            (end - start) as usize,
        );
        (*br).words -= start;
        (*br).consumed_words = 0;
    }

    let start = (*br).words as usize;
    let tail = (*br).bytes as usize;
    let room = ((*br).capacity as usize - start) * 8 - tail;
    if room == 0 {
        return false;
    }
    let Some(callback) = (*br).read_callback else {
        return false;
    };

    let first = (*br).buffer.add(start);
    let backup = first.read();
    if tail != 0 {
        first.write(backup.swap_bytes());
    }
    let mut count = room;
    if callback(first.cast::<u8>().add(tail), &mut count, (*br).client_data) == 0
        || count > room
    {
        first.write(backup);
        return false;
    }

    let end = start * 8 + tail + count;
    for i in start..end.div_ceil(8) {
        let p = (*br).buffer.add(i);
        p.write(p.read().swap_bytes());
    }
    (*br).words = (end / 8) as u32;
    (*br).bytes = (end % 8) as u32;
    true
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_new() -> *mut FLAC__BitReader {
    calloc(1, size_of::<FLAC__BitReader>()).cast()
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_delete(br: *mut FLAC__BitReader) {
    FLAC__bitreader_free(br);
    free(br.cast());
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_init(
    br: *mut FLAC__BitReader,
    callback: FLAC__BitReaderReadCallback,
    client_data: *mut c_void,
) -> FlacBool {
    (*br).words = 0;
    (*br).bytes = 0;
    (*br).consumed_words = 0;
    (*br).consumed_bits = 0;
    (*br).capacity = READER_CAPACITY;
    (*br).buffer = malloc(READER_CAPACITY as usize * size_of::<u64>()).cast();
    if (*br).buffer.is_null() {
        return 0;
    }
    // Refill backs up and swaps whole words, including a short read's unused bytes.
    ptr::write_bytes((*br).buffer, 0, READER_CAPACITY as usize);
    (*br).read_callback = callback;
    (*br).client_data = client_data;
    (*br).read_limit_set = 0;
    (*br).read_limit = UNSET;
    (*br).last_seen_framesync = UNSET;
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_free(br: *mut FLAC__BitReader) {
    free((*br).buffer.cast());
    (*br).buffer = ptr::null_mut();
    (*br).capacity = 0;
    (*br).read_callback = None;
    (*br).client_data = ptr::null_mut();
    FLAC__bitreader_clear(br);
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_clear(br: *mut FLAC__BitReader) -> FlacBool {
    (*br).words = 0;
    (*br).bytes = 0;
    (*br).consumed_words = 0;
    (*br).consumed_bits = 0;
    (*br).read_limit_set = 0;
    (*br).read_limit = UNSET;
    (*br).last_seen_framesync = UNSET;
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_set_framesync_location(br: *mut FLAC__BitReader) {
    (*br).last_seen_framesync = (*br).consumed_words * 8 + (*br).consumed_bits / 8;
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_rewind_to_after_last_seen_framesync(
    br: *mut FLAC__BitReader,
) -> FlacBool {
    let sync = (*br).last_seen_framesync;
    if sync == UNSET {
        (*br).consumed_words = 0;
        (*br).consumed_bits = 0;
        return 0;
    }
    (*br).consumed_words = (sync + 1) / 8;
    (*br).consumed_bits = ((sync + 1) % 8) * 8;
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_reset_read_crc16(br: *mut FLAC__BitReader, seed: u16) {
    (*br).read_crc16 = u32::from(seed);
    (*br).crc16_offset = (*br).consumed_words;
    (*br).crc16_align = (*br).consumed_bits;
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_get_read_crc16(br: *mut FLAC__BitReader) -> u16 {
    reader_crc_block(br);
    if (*br).consumed_bits != 0 {
        let tail = *(*br).buffer.add((*br).consumed_words as usize);
        while (*br).crc16_align < (*br).consumed_bits {
            let shift = 56u32.wrapping_sub((*br).crc16_align);
            let byte = tail.checked_shr(shift).unwrap_or(0) as u8;
            (*br).read_crc16 = crc16_byte((*br).read_crc16, byte);
            (*br).crc16_align += 8;
        }
    }
    (*br).read_crc16 as u16
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_is_consumed_byte_aligned(
    br: *const FLAC__BitReader,
) -> FlacBool {
    FlacBool::from((*br).consumed_bits & 7 == 0)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_bits_left_for_byte_alignment(
    br: *const FLAC__BitReader,
) -> u32 {
    8 - ((*br).consumed_bits & 7)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_get_input_bits_unconsumed(
    br: *const FLAC__BitReader,
) -> u32 {
    (*br).words
        .wrapping_sub((*br).consumed_words)
        .wrapping_mul(64)
        .wrapping_add((*br).bytes * 8)
        .wrapping_sub((*br).consumed_bits)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_set_limit(br: *mut FLAC__BitReader, limit: u32) {
    (*br).read_limit = limit;
    (*br).read_limit_set = 1;
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_remove_limit(br: *mut FLAC__BitReader) {
    (*br).read_limit_set = 0;
    (*br).read_limit = UNSET;
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_limit_remaining(br: *mut FLAC__BitReader) -> u32 {
    (*br).read_limit
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_limit_invalidate(br: *mut FLAC__BitReader) {
    (*br).read_limit = UNSET;
}

#[inline]
unsafe fn reader_check_limit(br: *mut FLAC__BitReader, bits: u32) -> bool {
    if (*br).read_limit_set != 0 && (*br).read_limit != UNSET && (*br).read_limit < bits {
        (*br).read_limit = UNSET;
        return false;
    }
    true
}

#[inline]
unsafe fn reader_uint32(br: *mut FLAC__BitReader, bits: u32) -> Option<u32> {
    if bits == 0 {
        return Some(0);
    }
    if bits > 32 || !reader_check_limit(br, bits) {
        return None;
    }
    if (*br).read_limit_set != 0 && (*br).read_limit != UNSET {
        (*br).read_limit -= bits;
    }
    while FLAC__bitreader_get_input_bits_unconsumed(br) < bits {
        if !reader_refill(br) {
            return None;
        }
    }

    let word = *(*br).buffer.add((*br).consumed_words as usize);
    let offset = (*br).consumed_bits;
    let left = 64 - offset;
    if bits < left {
        (*br).consumed_bits += bits;
        return Some(((word << offset) >> (64 - bits)) as u32);
    }

    let mut value = (word << offset) >> offset;
    (*br).consumed_words += 1;
    let extra = bits - left;
    (*br).consumed_bits = extra;
    if extra != 0 {
        let next = *(*br).buffer.add((*br).consumed_words as usize);
        value = (value << extra) | (next >> (64 - extra));
    }
    Some(value as u32)
}

#[inline]
unsafe fn reader_uint64(br: *mut FLAC__BitReader, bits: u32) -> Option<u64> {
    if bits <= 32 {
        return Some(u64::from(reader_uint32(br, bits)?));
    }
    let hi = u64::from(reader_uint32(br, bits - 32)?);
    let lo = u64::from(reader_uint32(br, 32)?);
    Some((hi << 32) | lo)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_read_raw_uint32(
    br: *mut FLAC__BitReader,
    val: *mut u32,
    bits: u32,
) -> FlacBool {
    let Some(value) = reader_uint32(br, bits) else {
        return 0;
    };
    val.write(value);
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_read_raw_int32(
    br: *mut FLAC__BitReader,
    val: *mut i32,
    bits: u32,
) -> FlacBool {
    if bits == 0 {
        return 0;
    }
    let Some(value) = reader_uint32(br, bits) else {
        return 0;
    };
    let sign = 1u32 << (bits - 1);
    val.write((value ^ sign).wrapping_sub(sign) as i32);
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_read_raw_uint64(
    br: *mut FLAC__BitReader,
    val: *mut u64,
    bits: u32,
) -> FlacBool {
    let Some(value) = reader_uint64(br, bits) else {
        return 0;
    };
    val.write(value);
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_read_raw_int64(
    br: *mut FLAC__BitReader,
    val: *mut i64,
    bits: u32,
) -> FlacBool {
    if bits == 0 {
        return 0;
    }
    let Some(value) = reader_uint64(br, bits) else {
        return 0;
    };
    let sign = 1u64 << (bits - 1);
    val.write((value ^ sign).wrapping_sub(sign) as i64);
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_read_uint32_little_endian(
    br: *mut FLAC__BitReader,
    val: *mut u32,
) -> FlacBool {
    let mut bytes = [0; 4];
    for byte in &mut bytes {
        let Some(x) = reader_uint32(br, 8) else {
            return 0;
        };
        *byte = x as u8;
    }
    val.write(u32::from_le_bytes(bytes));
    1
}

unsafe fn reader_byte_block(
    br: *mut FLAC__BitReader,
    mut out: Option<*mut u8>,
    mut count: u32,
) -> FlacBool {
    if !reader_check_limit(br, count.wrapping_mul(8)) {
        return 0;
    }

    while count != 0 && (*br).consumed_bits != 0 {
        let Some(x) = reader_uint32(br, 8) else {
            return 0;
        };
        if let Some(p) = out {
            p.write(x as u8);
            out = Some(p.add(1));
        }
        count -= 1;
    }

    while count >= 8 {
        if (*br).consumed_words == (*br).words {
            if !reader_refill(br) {
                return 0;
            }
            continue;
        }
        let index = (*br).consumed_words as usize;
        (*br).consumed_words += 1;
        if let Some(p) = out {
            p.cast::<u64>()
                .write_unaligned((*(*br).buffer.add(index)).to_be());
            out = Some(p.add(8));
        }
        count -= 8;
        if (*br).read_limit_set != 0 {
            (*br).read_limit = (*br).read_limit.wrapping_sub(64);
        }
    }

    while count != 0 {
        let Some(x) = reader_uint32(br, 8) else {
            return 0;
        };
        if let Some(p) = out {
            p.write(x as u8);
            out = Some(p.add(1));
        }
        count -= 1;
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_skip_byte_block_aligned_no_crc(
    br: *mut FLAC__BitReader,
    nvals: u32,
) -> FlacBool {
    reader_byte_block(br, None, nvals)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_read_byte_block_aligned_no_crc(
    br: *mut FLAC__BitReader,
    val: *mut u8,
    nvals: u32,
) -> FlacBool {
    reader_byte_block(br, Some(val), nvals)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_skip_bits_no_crc(
    br: *mut FLAC__BitReader,
    mut bits: u32,
) -> FlacBool {
    if bits == 0 {
        return 1;
    }
    let misalignment = (*br).consumed_bits & 7;
    if misalignment != 0 {
        let head = bits.min(8 - misalignment);
        if reader_uint32(br, head).is_none() {
            return 0;
        }
        bits -= head;
    }
    if bits >= 8 && reader_byte_block(br, None, bits / 8) == 0 {
        return 0;
    }
    FlacBool::from(reader_uint32(br, bits % 8).is_some())
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_read_unary_unsigned(
    br: *mut FLAC__BitReader,
    val: *mut u32,
) -> FlacBool {
    val.write(0);
    loop {
        while (*br).consumed_words < (*br).words {
            let offset = (*br).consumed_bits;
            let word = *(*br).buffer.add((*br).consumed_words as usize);
            let shifted = word.checked_shl(offset).unwrap_or(0);
            if shifted != 0 {
                let zeros = shifted.leading_zeros();
                val.write(val.read().wrapping_add(zeros));
                (*br).consumed_bits += zeros + 1;
                if (*br).consumed_bits >= 64 {
                    (*br).consumed_words += 1;
                    (*br).consumed_bits = 0;
                }
                return 1;
            }
            val.write(val.read().wrapping_add(64 - offset));
            (*br).consumed_words += 1;
            (*br).consumed_bits = 0;
        }

        let end = (*br).bytes * 8;
        let offset = (*br).consumed_bits;
        if end > offset {
            let word = *(*br).buffer.add((*br).consumed_words as usize);
            let shifted = (word & (u64::MAX << (64 - end))) << offset;
            if shifted != 0 {
                let zeros = shifted.leading_zeros();
                val.write(val.read().wrapping_add(zeros));
                (*br).consumed_bits += zeros + 1;
                return 1;
            }
            val.write(val.read().wrapping_add(end - offset));
            (*br).consumed_bits = end;
        }
        if !reader_refill(br) {
            return 0;
        }
    }
}

#[inline]
unsafe fn reader_rice_block(
    br: *mut FLAC__BitReader,
    vals: *mut c_int,
    nvals: u32,
    parameter: u32,
) -> FlacBool {
    if parameter >= 32 {
        return 0;
    }
    for i in 0..nvals as usize {
        let mut quotient = 0;
        if FLAC__bitreader_read_unary_unsigned(br, &mut quotient) == 0 {
            return 0;
        }
        let Some(remainder) = reader_uint32(br, parameter) else {
            return 0;
        };
        if quotient > (u32::MAX >> parameter) {
            return 0;
        }
        let folded = (quotient << parameter) | remainder;
        vals.add(i)
            .write((folded >> 1) as i32 ^ -((folded & 1) as i32));
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_read_rice_signed_block(
    br: *mut FLAC__BitReader,
    vals: *mut c_int,
    nvals: u32,
    parameter: u32,
) -> FlacBool {
    reader_rice_block(br, vals, nvals, parameter)
}

#[no_mangle]
#[target_feature(enable = "bmi2")]
pub unsafe extern "C" fn FLAC__bitreader_read_rice_signed_block_bmi2(
    br: *mut FLAC__BitReader,
    vals: *mut c_int,
    nvals: u32,
    parameter: u32,
) -> FlacBool {
    reader_rice_block(br, vals, nvals, parameter)
}

#[inline]
unsafe fn reader_utf8_byte(
    br: *mut FLAC__BitReader,
    raw: *mut u8,
    rawlen: *mut u32,
) -> Option<u8> {
    let byte = reader_uint32(br, 8)? as u8;
    if !raw.is_null() {
        let len = rawlen.read();
        rawlen.write(len.wrapping_add(1));
        raw.add(len as usize).write(byte);
    }
    Some(byte)
}

unsafe fn reader_utf8(
    br: *mut FLAC__BitReader,
    raw: *mut u8,
    rawlen: *mut u32,
    wide: bool,
) -> Option<u64> {
    let first = reader_utf8_byte(br, raw, rawlen)?;
    let width = first.leading_ones();
    if width == 0 {
        return Some(u64::from(first));
    }
    if !(2..=if wide { 7 } else { 6 }).contains(&width) {
        return Some(u64::MAX);
    }
    let mut value = u64::from(first & (0x7fu8 >> width));
    for _ in 1..width {
        let byte = reader_utf8_byte(br, raw, rawlen)?;
        if byte & 0xc0 != 0x80 {
            return Some(u64::MAX);
        }
        value = (value << 6) | u64::from(byte & 0x3f);
    }
    Some(value)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_read_utf8_uint32(
    br: *mut FLAC__BitReader,
    val: *mut u32,
    raw: *mut u8,
    rawlen: *mut u32,
) -> FlacBool {
    let Some(value) = reader_utf8(br, raw, rawlen, false) else {
        return 0;
    };
    val.write(value as u32);
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitreader_read_utf8_uint64(
    br: *mut FLAC__BitReader,
    val: *mut u64,
    raw: *mut u8,
    rawlen: *mut u32,
) -> FlacBool {
    let Some(value) = reader_utf8(br, raw, rawlen, true) else {
        return 0;
    };
    val.write(value);
    1
}

unsafe fn writer_grow(bw: *mut FLAC__BitWriter, bits_to_add: u64) -> bool {
    let len = FLAC__STREAM_METADATA_LENGTH_LEN;
    let max_capacity = (((1u64 << len) - 1) * 8 + u64::from(len)).div_ceil(64);
    let capacity = u64::from((*bw).capacity);
    let required = u64::from((*bw).words) + (u64::from((*bw).bits) + bits_to_add).div_ceil(64);
    if required <= capacity {
        return true;
    }
    if required > max_capacity {
        return false;
    }
    let new_capacity = required.max(capacity + (capacity >> 2));
    let p = realloc((*bw).buffer.cast(), new_capacity as usize * size_of::<u64>());
    if p.is_null() {
        return false;
    }
    (*bw).buffer = p.cast();
    (*bw).capacity = new_capacity as u32;
    true
}

#[inline]
unsafe fn writer_push_word(bw: *mut FLAC__BitWriter, word: u64) {
    (*bw).buffer.add((*bw).words as usize).write(word.to_be());
    (*bw).words += 1;
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitwriter_new() -> *mut FLAC__BitWriter {
    calloc(1, size_of::<FLAC__BitWriter>()).cast()
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitwriter_delete(bw: *mut FLAC__BitWriter) {
    FLAC__bitwriter_free(bw);
    free(bw.cast());
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitwriter_init(bw: *mut FLAC__BitWriter) -> FlacBool {
    (*bw).words = 0;
    (*bw).bits = 0;
    (*bw).capacity = WRITER_CAPACITY;
    (*bw).buffer = malloc(WRITER_CAPACITY as usize * size_of::<u64>()).cast();
    FlacBool::from(!(*bw).buffer.is_null())
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitwriter_free(bw: *mut FLAC__BitWriter) {
    free((*bw).buffer.cast());
    (*bw).buffer = ptr::null_mut();
    (*bw).capacity = 0;
    FLAC__bitwriter_clear(bw);
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitwriter_clear(bw: *mut FLAC__BitWriter) {
    (*bw).words = 0;
    (*bw).bits = 0;
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitwriter_is_byte_aligned(bw: *const FLAC__BitWriter) -> FlacBool {
    FlacBool::from((*bw).bits & 7 == 0)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitwriter_get_input_bits_unconsumed(bw: *const FLAC__BitWriter) -> u32 {
    (*bw).words.wrapping_mul(64).wrapping_add((*bw).bits)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitwriter_get_buffer(
    bw: *mut FLAC__BitWriter,
    buffer: *mut *const u8,
    bytes: *mut usize,
) -> FlacBool {
    if (*bw).bits & 7 != 0 {
        return 0;
    }
    if (*bw).bits != 0 {
        if (*bw).words == (*bw).capacity && !writer_grow(bw, 64) {
            return 0;
        }
        let tail = (*bw).accum << (64 - (*bw).bits);
        (*bw).buffer.add((*bw).words as usize).write(tail.to_be());
    }
    buffer.write((*bw).buffer.cast());
    bytes.write(((*bw).words as usize * 8) + ((*bw).bits >> 3) as usize);
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitwriter_release_buffer(_bw: *mut FLAC__BitWriter) {}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitwriter_get_write_crc16(
    bw: *mut FLAC__BitWriter,
    crc: *mut u16,
) -> FlacBool {
    let mut buffer = ptr::null();
    let mut bytes = 0;
    if FLAC__bitwriter_get_buffer(bw, &mut buffer, &mut bytes) == 0 {
        return 0;
    }
    crc.write(FLAC__crc16(buffer, bytes as u32));
    FLAC__bitwriter_release_buffer(bw);
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitwriter_get_write_crc8(
    bw: *mut FLAC__BitWriter,
    crc: *mut u8,
) -> FlacBool {
    let mut buffer = ptr::null();
    let mut bytes = 0;
    if FLAC__bitwriter_get_buffer(bw, &mut buffer, &mut bytes) == 0 {
        return 0;
    }
    crc.write(FLAC__crc8(buffer, bytes as u32));
    FLAC__bitwriter_release_buffer(bw);
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitwriter_write_zeroes(
    bw: *mut FLAC__BitWriter,
    mut bits: u32,
) -> FlacBool {
    if bits == 0 {
        return 1;
    }
    if u64::from((*bw).capacity) <= u64::from((*bw).words) + u64::from(bits)
        && !writer_grow(bw, u64::from(bits))
    {
        return 0;
    }
    if (*bw).bits != 0 {
        let take = bits.min(64 - (*bw).bits);
        (*bw).accum <<= take;
        (*bw).bits += take;
        bits -= take;
        if (*bw).bits != 64 {
            return 1;
        }
        writer_push_word(bw, (*bw).accum);
        (*bw).bits = 0;
    }
    let words = bits / 64;
    if words != 0 {
        ptr::write_bytes((*bw).buffer.add((*bw).words as usize), 0, words as usize);
        (*bw).words += words;
    }
    bits %= 64;
    if bits != 0 {
        (*bw).accum = 0;
        (*bw).bits = bits;
    }
    1
}

#[inline]
unsafe fn writer_uint32(bw: *mut FLAC__BitWriter, val: u32, bits: u32) -> FlacBool {
    if bw.is_null() || (*bw).buffer.is_null() || bits > 32 {
        return 0;
    }
    if bits == 0 {
        return 1;
    }
    if (*bw).capacity <= (*bw).words + bits && !writer_grow(bw, u64::from(bits)) {
        return 0;
    }

    let left = 64 - (*bw).bits;
    if bits < left {
        (*bw).accum = ((*bw).accum << bits) | u64::from(val);
        (*bw).bits += bits;
    } else {
        (*bw).bits = bits - left;
        (*bw).accum = ((*bw).accum << left) | u64::from(val >> (*bw).bits);
        writer_push_word(bw, (*bw).accum);
        (*bw).accum = u64::from(val);
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitwriter_write_raw_uint32(
    bw: *mut FLAC__BitWriter,
    val: u32,
    bits: u32,
) -> FlacBool {
    if bits < 32 && val >> bits != 0 {
        return 0;
    }
    writer_uint32(bw, val, bits)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitwriter_write_raw_int32(
    bw: *mut FLAC__BitWriter,
    val: i32,
    bits: u32,
) -> FlacBool {
    let mut val = val as u32;
    if bits < 32 {
        val &= !(u32::MAX << bits);
    }
    writer_uint32(bw, val, bits)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitwriter_write_raw_uint64(
    bw: *mut FLAC__BitWriter,
    val: u64,
    bits: u32,
) -> FlacBool {
    if bits <= 32 {
        return FLAC__bitwriter_write_raw_uint32(bw, val as u32, bits);
    }
    if FLAC__bitwriter_write_raw_uint32(bw, (val >> 32) as u32, bits - 32) == 0 {
        return 0;
    }
    writer_uint32(bw, val as u32, 32)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitwriter_write_raw_int64(
    bw: *mut FLAC__BitWriter,
    val: i64,
    bits: u32,
) -> FlacBool {
    let mut val = val as u64;
    if bits < 64 {
        val &= !(u64::MAX << bits);
    }
    FLAC__bitwriter_write_raw_uint64(bw, val, bits)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitwriter_write_raw_uint32_little_endian(
    bw: *mut FLAC__BitWriter,
    val: u32,
) -> FlacBool {
    for byte in val.to_le_bytes() {
        if writer_uint32(bw, u32::from(byte), 8) == 0 {
            return 0;
        }
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitwriter_write_byte_block(
    bw: *mut FLAC__BitWriter,
    vals: *const u8,
    nvals: u32,
) -> FlacBool {
    if (*bw).capacity <= (*bw).words + nvals / 8 + 1
        && !writer_grow(bw, u64::from(nvals) * 8)
    {
        return 0;
    }
    for i in 0..nvals as usize {
        if writer_uint32(bw, u32::from(vals.add(i).read()), 8) == 0 {
            return 0;
        }
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitwriter_write_unary_unsigned(
    bw: *mut FLAC__BitWriter,
    val: u32,
) -> FlacBool {
    if val < 32 {
        return writer_uint32(bw, 1, val + 1);
    }
    if FLAC__bitwriter_write_zeroes(bw, val) == 0 {
        return 0;
    }
    writer_uint32(bw, 1, 1)
}

#[inline]
unsafe fn writer_rice_flush(bw: *mut FLAC__BitWriter, wide: &mut u64, bitpointer: &mut u32) {
    let high = *wide >> 32;
    if (*bw).bits == 0 {
        (*bw).accum = high;
        (*bw).bits = 32;
    } else {
        (*bw).accum = ((*bw).accum << 32) | high;
        writer_push_word(bw, (*bw).accum);
        (*bw).bits = 0;
    }
    *wide <<= 32;
    *bitpointer += 32;
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitwriter_write_rice_signed_block(
    bw: *mut FLAC__BitWriter,
    mut vals: *const i32,
    mut nvals: u32,
    parameter: u32,
) -> FlacBool {
    if parameter >= 32 {
        return 0;
    }
    let mask1 = u32::MAX << parameter;
    let mask2 = u32::MAX >> (31 - parameter);
    let lsbits = 1 + parameter;
    let mut wide = 0u64;
    let mut bitpointer = 64u32;

    if (*bw).bits != 0 && (*bw).bits < 32 {
        bitpointer -= (*bw).bits;
        wide = (*bw).accum << bitpointer;
        (*bw).bits = 0;
    } else if (*bw).bits > 32 {
        let extra = (*bw).bits - 32;
        bitpointer -= extra;
        wide = (*bw).accum << bitpointer;
        (*bw).accum >>= extra;
        (*bw).bits = 32;
    }

    let capacity_bits = |capacity: u32| u64::from(capacity) * 64;
    let block_bits = u64::from(nvals) * 64;
    if capacity_bits((*bw).capacity)
        <= capacity_bits((*bw).words) + block_bits + u64::from((*bw).bits)
        && !writer_grow(bw, block_bits)
    {
        return 0;
    }

    while nvals != 0 {
        let value = vals.read();
        let folded = ((value as u32) << 1) ^ ((value >> 31) as u32);
        let mut msbits = folded >> parameter;
        let total_bits = u64::from(lsbits) + u64::from(msbits);
        let code = u64::from((folded | mask1) & mask2);

        if total_bits <= u64::from(bitpointer) {
            bitpointer -= total_bits as u32;
            wide |= code << bitpointer;
            if bitpointer <= 32 {
                writer_rice_flush(bw, &mut wide, &mut bitpointer);
            }
        } else {
            if total_bits > 64 {
                let needed = u64::from(nvals) * 64 + (total_bits - 64);
                if capacity_bits((*bw).capacity)
                    <= capacity_bits((*bw).words) + u64::from((*bw).bits) + needed
                    && !writer_grow(bw, needed)
                {
                    return 0;
                }
            }

            if msbits > bitpointer {
                msbits -= bitpointer - 32;
                bitpointer = 32;
                writer_rice_flush(bw, &mut wide, &mut bitpointer);
                while msbits > bitpointer {
                    writer_rice_flush(bw, &mut wide, &mut bitpointer);
                    bitpointer -= 32;
                    msbits -= 32;
                }
            }
            bitpointer -= msbits;
            if bitpointer <= 32 {
                writer_rice_flush(bw, &mut wide, &mut bitpointer);
            }

            bitpointer -= lsbits;
            wide |= code << bitpointer;
            if bitpointer <= 32 {
                writer_rice_flush(bw, &mut wide, &mut bitpointer);
            }
        }

        vals = vals.add(1);
        nvals -= 1;
    }

    if bitpointer < 64 {
        let remaining = 64 - bitpointer;
        if (*bw).bits == 0 {
            (*bw).accum = wide >> bitpointer;
            (*bw).bits = remaining;
        } else {
            (*bw).accum = ((*bw).accum << remaining) | (wide >> bitpointer);
            (*bw).bits = 32 + remaining;
        }
    }
    1
}

unsafe fn writer_utf8(bw: *mut FLAC__BitWriter, val: u64) -> FlacBool {
    let width = match val {
        0..=0x7f => return writer_uint32(bw, val as u32, 8),
        0x80..=0x7ff => 2,
        0x800..=0xffff => 3,
        0x10000..=0x1fffff => 4,
        0x200000..=0x3ffffff => 5,
        0x4000000..=0x7fffffff => 6,
        _ => 7,
    };
    let prefix = (0xffu32 << (8 - width)) & 0xff;
    let mut shift = (width - 1) * 6;
    let mut ok = writer_uint32(bw, prefix | (val >> shift) as u32, 8);
    while shift != 0 {
        shift -= 6;
        ok &= writer_uint32(bw, 0x80 | (((val >> shift) as u32) & 0x3f), 8);
    }
    ok
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitwriter_write_utf8_uint32(
    bw: *mut FLAC__BitWriter,
    val: u32,
) -> FlacBool {
    if val >= 1 << 31 {
        return 0;
    }
    writer_utf8(bw, u64::from(val))
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitwriter_write_utf8_uint64(
    bw: *mut FLAC__BitWriter,
    val: u64,
) -> FlacBool {
    if val >= 1 << 36 {
        return 0;
    }
    writer_utf8(bw, val)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__bitwriter_zero_pad_to_byte_boundary(
    bw: *mut FLAC__BitWriter,
) -> FlacBool {
    let misalignment = (*bw).bits & 7;
    if misalignment == 0 {
        return 1;
    }
    FLAC__bitwriter_write_zeroes(bw, 8 - misalignment)
}
