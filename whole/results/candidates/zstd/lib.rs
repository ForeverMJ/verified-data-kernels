use std::ffi::{c_uint, c_ulonglong, c_void};
use std::slice;

const FRAME_MAGIC: u32 = 0xfd2f_b528;
const DICT_MAGIC: u32 = 0xec30_a437;
const SKIPPABLE_MAGIC: u32 = 0x184d_2a50;
const SKIPPABLE_MASK: u32 = 0xffff_fff0;

const FRAME_PREFIX_SIZE: usize = 5;
const SKIPPABLE_HEADER_SIZE: usize = 8;
const DICT_HEADER_SIZE: usize = 8;
const DICT_ID_WIDTHS: [usize; 4] = [0, 1, 2, 4];
const FCS_WIDTHS: [usize; 4] = [0, 2, 4, 8];

const CONTENT_SIZE_UNKNOWN: c_ulonglong = c_ulonglong::MAX;
const CONTENT_SIZE_ERROR: c_ulonglong = c_ulonglong::MAX - 1;
const WINDOW_LOG_MAX: u8 = if usize::BITS == 32 { 30 } else { 31 };

enum FrameMetadata {
    Normal { dict_id: u32, content_size: u64 },
    Skippable,
}

fn read_le(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .rev()
        .fold(0, |value, &byte| (value << 8) | u64::from(byte))
}

unsafe fn frame_metadata(src: *const c_void, src_size: usize) -> Option<FrameMetadata> {
    if src_size < FRAME_PREFIX_SIZE || src.is_null() {
        return None;
    }

    let ptr = src.cast::<u8>();
    let prefix = unsafe { slice::from_raw_parts(ptr, FRAME_PREFIX_SIZE) };
    let magic = read_le(&prefix[..4]) as u32;

    if magic != FRAME_MAGIC {
        return if (magic & SKIPPABLE_MASK) == SKIPPABLE_MAGIC
            && src_size >= SKIPPABLE_HEADER_SIZE
        {
            Some(FrameMetadata::Skippable)
        } else {
            None
        };
    }

    let descriptor = prefix[4];
    let single_segment = descriptor & 0x20 != 0;
    let dict_width = DICT_ID_WIDTHS[usize::from(descriptor & 3)];
    let fcs_code = usize::from(descriptor >> 6);
    let fcs_width = if single_segment && fcs_code == 0 {
        1
    } else {
        FCS_WIDTHS[fcs_code]
    };

    let dict_offset = FRAME_PREFIX_SIZE + usize::from(!single_segment);
    let fcs_offset = dict_offset + dict_width;
    let header_size = fcs_offset + fcs_width;
    if src_size < header_size || descriptor & 0x08 != 0 {
        return None;
    }

    let header = unsafe { slice::from_raw_parts(ptr, header_size) };
    if !single_segment {
        let window_log = (header[FRAME_PREFIX_SIZE] >> 3) + 10;
        if window_log > WINDOW_LOG_MAX {
            return None;
        }
    }

    let dict_id = read_le(&header[dict_offset..fcs_offset]) as u32;
    let content_size = if fcs_width == 0 {
        CONTENT_SIZE_UNKNOWN
    } else {
        let encoded = read_le(&header[fcs_offset..header_size]);
        if encoded >= CONTENT_SIZE_ERROR {
            return None;
        }
        if fcs_width == 2 {
            encoded + 256
        } else {
            encoded
        }
    };

    Some(FrameMetadata::Normal {
        dict_id,
        content_size,
    })
}

/// Returns the dictionary ID stored in a Zstandard dictionary, or zero.
///
/// # Safety
/// When `dict` is non-null and `dict_size` is at least eight, `dict` must
/// point to at least eight initialized bytes readable for this call.
#[no_mangle]
pub unsafe extern "C" fn ZSTD_getDictID_fromDict(
    dict: *const c_void,
    dict_size: usize,
) -> c_uint {
    if dict_size < DICT_HEADER_SIZE || dict.is_null() {
        return 0;
    }

    let header = unsafe { slice::from_raw_parts(dict.cast::<u8>(), DICT_HEADER_SIZE) };
    if read_le(&header[..4]) as u32 != DICT_MAGIC {
        return 0;
    }

    read_le(&header[4..]) as c_uint
}

/// Returns the dictionary ID required by a Zstandard frame, or zero.
///
/// # Safety
/// When `src` is non-null, it must point to initialized bytes readable for
/// this call through the end of the frame header or `src_size`, whichever
/// comes first.
#[no_mangle]
pub unsafe extern "C" fn ZSTD_getDictID_fromFrame(src: *const c_void, src_size: usize) -> c_uint {
    match unsafe { frame_metadata(src, src_size) } {
        Some(FrameMetadata::Normal { dict_id, .. }) => dict_id,
        Some(FrameMetadata::Skippable) | None => 0,
    }
}

/// Returns the declared decompressed size, zero for a skippable frame,
/// `ULLONG_MAX` for an unknown size, or `ULLONG_MAX - 1` for a header error.
///
/// # Safety
/// When `src` is non-null, it must point to initialized bytes readable for
/// this call through the end of the frame header or `src_size`, whichever
/// comes first.
#[no_mangle]
pub unsafe extern "C" fn ZSTD_getFrameContentSize(
    src: *const c_void,
    src_size: usize,
) -> c_ulonglong {
    match unsafe { frame_metadata(src, src_size) } {
        Some(FrameMetadata::Normal { content_size, .. }) => content_size,
        Some(FrameMetadata::Skippable) => 0,
        None => CONTENT_SIZE_ERROR,
    }
}
