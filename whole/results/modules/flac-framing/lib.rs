#![crate_type = "cdylib"]
#![allow(non_camel_case_types, non_snake_case)]

use std::ffi::{c_char, c_int, CStr};
use std::ptr;

const DIFFERENCE: [[i64; 5]; 5] = [
    [1, 0, 0, 0, 0],
    [1, -1, 0, 0, 0],
    [1, -2, 1, 0, 0],
    [1, -3, 3, -1, 0],
    [1, -4, 6, -4, 1],
];

#[inline]
unsafe fn difference<T: Copy + Into<i64>>(data: *const T, i: isize, order: usize) -> i64 {
    let mut value = (*data.offset(i)).into();
    for j in 1..=order {
        value = value.wrapping_add(
            (*data.offset(i - j as isize))
                .into()
                .wrapping_mul(DIFFERENCE[order][j]),
        );
    }
    value
}

#[inline]
fn residual_bits(error: u64, len: u32) -> f32 {
    if error == 0 {
        0.0
    } else {
        const LN_2: f64 = std::f64::consts::LN_2;
        ((LN_2 * error as f64 / len as f64).ln() / LN_2) as f32
    }
}

unsafe fn finish_predictor(
    totals: [u64; 5],
    peaks: Option<[u64; 5]>,
    len: u32,
    bits: *mut f32,
) -> u32 {
    let mut best = u64::MAX;
    let mut order = 0;
    for k in 0..5 {
        let error = totals[k];
        let estimate = match peaks {
            Some(p) if p[k] > i32::MAX as u64 || error >= best => 34.0,
            _ => {
                if error < best {
                    best = error;
                    order = k as u32;
                }
                residual_bits(error, len)
            }
        };
        bits.add(k).write(estimate);
    }
    order
}

unsafe fn accumulate_32<const WIDE: bool>(
    data: *const i32,
    start: isize,
    end: isize,
    totals: &mut [u64; 5],
) {
    for i in start..end {
        for k in 0..5 {
            let error = (difference(data, i, k) as i32).unsigned_abs();
            totals[k] = if WIDE {
                totals[k].wrapping_add(error as u64)
            } else {
                (totals[k] as u32).wrapping_add(error) as u64
            };
        }
    }
}

unsafe fn accumulate_limited<T: Copy + Into<i64>>(
    data: *const T,
    start: isize,
    end: isize,
    totals: &mut [u64; 5],
    peaks: &mut [u64; 5],
) {
    for i in start..end {
        for k in 0..=(i + 4).min(4) as usize {
            let error = difference(data, i, k).unsigned_abs();
            totals[k] = totals[k].wrapping_add(error);
            peaks[k] = peaks[k].max(error);
        }
    }
}

unsafe fn predictor_scalar<const WIDE: bool>(data: *const i32, len: u32, bits: *mut f32) -> u32 {
    let mut totals = [0; 5];
    accumulate_32::<WIDE>(data, 0, len as i32 as isize, &mut totals);
    finish_predictor(totals, None, len, bits)
}

unsafe fn predictor_limited_scalar<T: Copy + Into<i64>>(
    data: *const T,
    len: u32,
    bits: *mut f32,
) -> u32 {
    let mut totals = [0; 5];
    let mut peaks = [0; 5];
    accumulate_limited(data, -4, len as i32 as isize, &mut totals, &mut peaks);
    finish_predictor(totals, Some(peaks), len, bits)
}

#[cfg(target_arch = "x86_64")]
mod x86 {
    use super::*;
    use std::arch::x86_64::*;

    // Each vector holds consecutive samples. Taking adjacent differences
    // across the shifted vectors gives the next predictor order.
    macro_rules! differences {
        ($data:expr, $i:expr, $load:ident, $sub:ident) => {{
            let x0 = $load($data.offset($i));
            let x1 = $load($data.offset($i - 1));
            let x2 = $load($data.offset($i - 2));
            let x3 = $load($data.offset($i - 3));
            let x4 = $load($data.offset($i - 4));
            let d0 = $sub(x0, x1);
            let d1 = $sub(x1, x2);
            let d2 = $sub(x2, x3);
            let d3 = $sub(x3, x4);
            let e0 = $sub(d0, d1);
            let e1 = $sub(d1, d2);
            let e2 = $sub(d2, d3);
            let f0 = $sub(e0, e1);
            let f1 = $sub(e1, e2);
            [x0, d0, e0, f0, $sub(f0, f1)]
        }};
    }

    #[target_feature(enable = "sse2")]
    unsafe fn load_128(p: *const i32) -> __m128i {
        _mm_loadu_si128(p.cast())
    }

    #[target_feature(enable = "sse2")]
    unsafe fn abs_sse2(x: __m128i) -> __m128i {
        let sign = _mm_srai_epi32::<31>(x);
        _mm_sub_epi32(_mm_xor_si128(x, sign), sign)
    }

    macro_rules! narrow {
        ($name:ident, $isa:literal, $abs:ident) => {
            #[no_mangle]
            #[target_feature(enable = $isa)]
            pub unsafe extern "C" fn $name(data: *const i32, len: u32, bits: *mut f32) -> u32 {
                let end = (len as i32).max(0) as isize;
                let mut i = 0;
                let mut sums = [_mm_setzero_si128(); 5];
                while end - i >= 4 {
                    let delta = differences!(data, i, load_128, _mm_sub_epi32);
                    for k in 0..5 {
                        sums[k] = _mm_add_epi32(sums[k], $abs(delta[k]));
                    }
                    i += 4;
                }
                let mut totals = [0; 5];
                for k in 0..5 {
                    let mut lanes = [0u32; 4];
                    _mm_storeu_si128(lanes.as_mut_ptr().cast(), sums[k]);
                    totals[k] = lanes.into_iter().fold(0u32, u32::wrapping_add) as u64;
                }
                accumulate_32::<false>(data, i, end, &mut totals);
                finish_predictor(totals, None, len, bits)
            }
        };
    }

    narrow!(FLAC__fixed_compute_best_predictor_intrin_sse2, "sse2", abs_sse2);
    narrow!(FLAC__fixed_compute_best_predictor_intrin_ssse3, "ssse3", _mm_abs_epi32);

    #[target_feature(enable = "avx2")]
    unsafe fn load_256(p: *const i32) -> __m256i {
        _mm256_loadu_si256(p.cast())
    }

    #[no_mangle]
    #[target_feature(enable = "avx2")]
    pub unsafe extern "C" fn FLAC__fixed_compute_best_predictor_wide_intrin_avx2(
        data: *const i32,
        len: u32,
        bits: *mut f32,
    ) -> u32 {
        let end = (len as i32).max(0) as isize;
        let mut i = 0;
        let zero = _mm256_setzero_si256();
        let mut sums = [zero; 5];
        while end - i >= 8 {
            let delta = differences!(data, i, load_256, _mm256_sub_epi32);
            for k in 0..5 {
                let mag = _mm256_abs_epi32(delta[k]);
                let lo = _mm256_unpacklo_epi32(mag, zero);
                let hi = _mm256_unpackhi_epi32(mag, zero);
                sums[k] = _mm256_add_epi64(sums[k], _mm256_add_epi64(lo, hi));
            }
            i += 8;
        }
        let mut totals = [0; 5];
        for k in 0..5 {
            let mut lanes = [0u64; 4];
            _mm256_storeu_si256(lanes.as_mut_ptr().cast(), sums[k]);
            totals[k] = lanes.into_iter().fold(0, u64::wrapping_add);
        }
        accumulate_32::<true>(data, i, end, &mut totals);
        finish_predictor(totals, None, len, bits)
    }

    #[target_feature(enable = "sse4.2")]
    unsafe fn load_wide_128(p: *const i32) -> __m128i {
        _mm_cvtepi32_epi64(_mm_loadl_epi64(p.cast()))
    }

    #[target_feature(enable = "avx2")]
    unsafe fn load_wide_256(p: *const i32) -> __m256i {
        _mm256_cvtepi32_epi64(_mm_loadu_si128(p.cast()))
    }

    macro_rules! limited {
        ($name:ident, $isa:literal, $lanes:literal, $load:ident,
         $zero:ident, $splat:ident, $cmp:ident, $xor:ident, $sub:ident,
         $add:ident, $or:ident, $store:ident) => {
            #[no_mangle]
            #[target_feature(enable = $isa)]
            pub unsafe extern "C" fn $name(data: *const i32, len: u32, bits: *mut f32) -> u32 {
                let end = len as i32 as isize;
                let mut totals = [0; 5];
                let mut peaks = [0; 5];
                accumulate_limited(data, -4, end.min(0), &mut totals, &mut peaks);

                let mut i = 0;
                let zero = $zero();
                let max = $splat(i32::MAX as i64);
                let mut sums = [zero; 5];
                let mut invalid = [zero; 5];
                while end - i >= $lanes {
                    let delta = differences!(data, i, $load, $sub);
                    for k in 0..5 {
                        let sign = $cmp(zero, delta[k]);
                        let mag = $sub($xor(delta[k], sign), sign);
                        sums[k] = $add(sums[k], mag);
                        invalid[k] = $or(invalid[k], $cmp(mag, max));
                    }
                    i += $lanes;
                }
                for k in 0..5 {
                    let mut lanes = [0u64; $lanes];
                    $store(lanes.as_mut_ptr().cast(), sums[k]);
                    totals[k] = lanes.into_iter().fold(totals[k], u64::wrapping_add);
                    $store(lanes.as_mut_ptr().cast(), invalid[k]);
                    if lanes.into_iter().any(|v| v != 0) {
                        peaks[k] = u64::MAX;
                    }
                }
                accumulate_limited(data, i, end, &mut totals, &mut peaks);
                finish_predictor(totals, Some(peaks), len, bits)
            }
        };
    }

    limited!(
        FLAC__fixed_compute_best_predictor_limit_residual_intrin_sse42,
        "sse4.2", 2, load_wide_128, _mm_setzero_si128, _mm_set1_epi64x,
        _mm_cmpgt_epi64, _mm_xor_si128, _mm_sub_epi64, _mm_add_epi64,
        _mm_or_si128, _mm_storeu_si128
    );
    limited!(
        FLAC__fixed_compute_best_predictor_limit_residual_intrin_avx2,
        "avx2", 4, load_wide_256, _mm256_setzero_si256, _mm256_set1_epi64x,
        _mm256_cmpgt_epi64, _mm256_xor_si256, _mm256_sub_epi64, _mm256_add_epi64,
        _mm256_or_si256, _mm256_storeu_si256
    );
}

#[cfg(target_arch = "x86_64")]
pub use x86::*;

#[no_mangle]
pub unsafe extern "C" fn FLAC__fixed_compute_best_predictor(
    data: *const i32,
    len: u32,
    bits: *mut f32,
) -> u32 {
    #[cfg(target_arch = "x86_64")]
    if len as i32 >= 4 {
        if std::is_x86_feature_detected!("ssse3") {
            return FLAC__fixed_compute_best_predictor_intrin_ssse3(data, len, bits);
        }
        return FLAC__fixed_compute_best_predictor_intrin_sse2(data, len, bits);
    }
    predictor_scalar::<false>(data, len, bits)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__fixed_compute_best_predictor_wide(
    data: *const i32,
    len: u32,
    bits: *mut f32,
) -> u32 {
    #[cfg(target_arch = "x86_64")]
    if len as i32 >= 8 && std::is_x86_feature_detected!("avx2") {
        return FLAC__fixed_compute_best_predictor_wide_intrin_avx2(data, len, bits);
    }
    predictor_scalar::<true>(data, len, bits)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__fixed_compute_best_predictor_limit_residual(
    data: *const i32,
    len: u32,
    bits: *mut f32,
) -> u32 {
    #[cfg(target_arch = "x86_64")]
    {
        if len as i32 >= 4 && std::is_x86_feature_detected!("avx2") {
            return FLAC__fixed_compute_best_predictor_limit_residual_intrin_avx2(data, len, bits);
        }
        if len as i32 >= 2 && std::is_x86_feature_detected!("sse4.2") {
            return FLAC__fixed_compute_best_predictor_limit_residual_intrin_sse42(data, len, bits);
        }
    }
    predictor_limited_scalar(data, len, bits)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__fixed_compute_best_predictor_limit_residual_33bit(
    data: *const i64,
    len: u32,
    bits: *mut f32,
) -> u32 {
    predictor_limited_scalar(data, len, bits)
}

trait FixedSample: Copy + Into<i64> {
    fn from_i64(x: i64) -> Self;
}

impl FixedSample for i32 {
    #[inline]
    fn from_i64(x: i64) -> Self {
        x as i32
    }
}

impl FixedSample for i64 {
    #[inline]
    fn from_i64(x: i64) -> Self {
        x
    }
}

unsafe fn compute_residual<T: Copy + Into<i64>>(
    data: *const T,
    len: u32,
    order: u32,
    residual: *mut i32,
) {
    if order <= 4 {
        for i in 0..len as i32 as isize {
            residual.offset(i).write(difference(data, i, order as usize) as i32);
        }
    }
}

unsafe fn restore_signal<T: FixedSample>(
    residual: *const i32,
    len: u32,
    order: u32,
    data: *mut T,
) {
    if order <= 4 {
        for i in 0..len as i32 as isize {
            let mut value = *residual.offset(i) as i64;
            for j in 1..=order as usize {
                value = value.wrapping_sub(
                    (*data.offset(i - j as isize))
                        .into()
                        .wrapping_mul(DIFFERENCE[order as usize][j]),
                );
            }
            data.offset(i).write(T::from_i64(value));
        }
    }
}

// Narrow and wide arithmetic yield the same low 32 bits at each store.
macro_rules! fixed_i32 {
    ($compute:ident, $restore:ident) => {
        #[no_mangle]
        pub unsafe extern "C" fn $compute(data: *const i32, len: u32, order: u32, residual: *mut i32) {
            if order == 0 {
                if len != 0 {
                    ptr::copy_nonoverlapping(data, residual, len as usize);
                }
            } else {
                compute_residual(data, len, order, residual);
            }
        }

        #[no_mangle]
        pub unsafe extern "C" fn $restore(residual: *const i32, len: u32, order: u32, data: *mut i32) {
            if order == 0 {
                if len != 0 {
                    ptr::copy_nonoverlapping(residual, data, len as usize);
                }
            } else {
                restore_signal(residual, len, order, data);
            }
        }
    };
}

fixed_i32!(FLAC__fixed_compute_residual, FLAC__fixed_restore_signal);
fixed_i32!(FLAC__fixed_compute_residual_wide, FLAC__fixed_restore_signal_wide);

#[no_mangle]
pub unsafe extern "C" fn FLAC__fixed_compute_residual_wide_33bit(
    data: *const i64,
    len: u32,
    order: u32,
    residual: *mut i32,
) {
    compute_residual(data, len, order, residual);
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__fixed_restore_signal_wide_33bit(
    residual: *const i32,
    len: u32,
    order: u32,
    data: *mut i64,
) {
    restore_signal(residual, len, order, data);
}

pub type FLAC__bool = c_int;

#[repr(C)]
pub struct FLAC__BitWriter {
    _opaque: [u8; 0],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__EntropyCodingMethod_PartitionedRiceContents {
    pub parameters: *mut u32,
    pub raw_bits: *mut u32,
    pub capacity_by_order: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__EntropyCodingMethod_PartitionedRice {
    pub order: u32,
    pub contents: *const FLAC__EntropyCodingMethod_PartitionedRiceContents,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union FLAC__EntropyCodingMethodData {
    pub partitioned_rice: FLAC__EntropyCodingMethod_PartitionedRice,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__EntropyCodingMethod {
    pub r#type: u32,
    pub data: FLAC__EntropyCodingMethodData,
}

#[repr(C)]
pub struct FLAC__Subframe_Constant {
    pub value: i64,
}

#[repr(C)]
pub union FLAC__Subframe_VerbatimData {
    pub int32: *const i32,
    pub int64: *const i64,
}

#[repr(C)]
pub struct FLAC__Subframe_Verbatim {
    pub data: FLAC__Subframe_VerbatimData,
    pub data_type: u32,
}

#[repr(C)]
pub struct FLAC__Subframe_Fixed {
    pub entropy_coding_method: FLAC__EntropyCodingMethod,
    pub order: u32,
    pub warmup: [i64; 4],
    pub residual: *const i32,
}

#[repr(C)]
pub struct FLAC__Subframe_LPC {
    pub entropy_coding_method: FLAC__EntropyCodingMethod,
    pub order: u32,
    pub qlp_coeff_precision: u32,
    pub quantization_level: c_int,
    pub qlp_coeff: [i32; 32],
    pub warmup: [i64; 32],
    pub residual: *const i32,
}

#[repr(C)]
pub union FLAC__FrameHeaderNumber {
    pub frame_number: u32,
    pub sample_number: u64,
}

#[repr(C)]
pub struct FLAC__FrameHeader {
    pub blocksize: u32,
    pub sample_rate: u32,
    pub channels: u32,
    pub channel_assignment: u32,
    pub bits_per_sample: u32,
    pub number_type: u32,
    pub number: FLAC__FrameHeaderNumber,
    pub crc: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__StreamMetadata_StreamInfo {
    pub min_blocksize: u32,
    pub max_blocksize: u32,
    pub min_framesize: u32,
    pub max_framesize: u32,
    pub sample_rate: u32,
    pub channels: u32,
    pub bits_per_sample: u32,
    pub total_samples: u64,
    pub md5sum: [u8; 16],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__StreamMetadata_Padding {
    pub dummy: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__StreamMetadata_Application {
    pub id: [u8; 4],
    pub data: *mut u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__StreamMetadata_SeekPoint {
    pub sample_number: u64,
    pub stream_offset: u64,
    pub frame_samples: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__StreamMetadata_SeekTable {
    pub num_points: u32,
    pub points: *mut FLAC__StreamMetadata_SeekPoint,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__StreamMetadata_VorbisComment_Entry {
    pub length: u32,
    pub entry: *mut u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__StreamMetadata_VorbisComment {
    pub vendor_string: FLAC__StreamMetadata_VorbisComment_Entry,
    pub num_comments: u32,
    pub comments: *mut FLAC__StreamMetadata_VorbisComment_Entry,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__StreamMetadata_CueSheet_Index {
    pub offset: u64,
    pub number: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__StreamMetadata_CueSheet_Track {
    pub offset: u64,
    pub number: u8,
    pub isrc: [c_char; 13],
    // The two unsigned-int bitfields share this byte in the native C layout.
    pub flags: u8,
    pub num_indices: u8,
    pub indices: *mut FLAC__StreamMetadata_CueSheet_Index,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__StreamMetadata_CueSheet {
    pub media_catalog_number: [c_char; 129],
    pub lead_in: u64,
    pub is_cd: FLAC__bool,
    pub num_tracks: u32,
    pub tracks: *mut FLAC__StreamMetadata_CueSheet_Track,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__StreamMetadata_Picture {
    pub r#type: u32,
    pub mime_type: *mut c_char,
    pub description: *mut u8,
    pub width: u32,
    pub height: u32,
    pub depth: u32,
    pub colors: u32,
    pub data_length: u32,
    pub data: *mut u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__StreamMetadata_Unknown {
    pub data: *mut u8,
}

#[repr(C)]
pub union FLAC__StreamMetadataData {
    pub stream_info: FLAC__StreamMetadata_StreamInfo,
    pub padding: FLAC__StreamMetadata_Padding,
    pub application: FLAC__StreamMetadata_Application,
    pub seek_table: FLAC__StreamMetadata_SeekTable,
    pub vorbis_comment: FLAC__StreamMetadata_VorbisComment,
    pub cue_sheet: FLAC__StreamMetadata_CueSheet,
    pub picture: FLAC__StreamMetadata_Picture,
    pub unknown: FLAC__StreamMetadata_Unknown,
}

#[repr(C)]
pub struct FLAC__StreamMetadata {
    pub r#type: u32,
    pub is_last: FLAC__bool,
    pub length: u32,
    pub data: FLAC__StreamMetadataData,
}

extern "C" {
    static FLAC__VENDOR_STRING: *const c_char;

    fn FLAC__bitwriter_get_input_bits_unconsumed(bw: *const FLAC__BitWriter) -> u32;
    fn FLAC__bitwriter_get_write_crc8(bw: *mut FLAC__BitWriter, crc: *mut u8) -> FLAC__bool;
    fn FLAC__bitwriter_write_zeroes(bw: *mut FLAC__BitWriter, bits: u32) -> FLAC__bool;
    fn FLAC__bitwriter_write_raw_uint32(bw: *mut FLAC__BitWriter, val: u32, bits: u32) -> FLAC__bool;
    fn FLAC__bitwriter_write_raw_int32(bw: *mut FLAC__BitWriter, val: i32, bits: u32) -> FLAC__bool;
    fn FLAC__bitwriter_write_raw_uint64(bw: *mut FLAC__BitWriter, val: u64, bits: u32) -> FLAC__bool;
    fn FLAC__bitwriter_write_raw_int64(bw: *mut FLAC__BitWriter, val: i64, bits: u32) -> FLAC__bool;
    fn FLAC__bitwriter_write_raw_uint32_little_endian(bw: *mut FLAC__BitWriter, val: u32) -> FLAC__bool;
    fn FLAC__bitwriter_write_byte_block(bw: *mut FLAC__BitWriter, bytes: *const u8, len: u32) -> FLAC__bool;
    fn FLAC__bitwriter_write_unary_unsigned(bw: *mut FLAC__BitWriter, val: u32) -> FLAC__bool;
    fn FLAC__bitwriter_write_rice_signed_block(
        bw: *mut FLAC__BitWriter,
        vals: *const i32,
        len: u32,
        parameter: u32,
    ) -> FLAC__bool;
    fn FLAC__bitwriter_write_utf8_uint32(bw: *mut FLAC__BitWriter, val: u32) -> FLAC__bool;
    fn FLAC__bitwriter_write_utf8_uint64(bw: *mut FLAC__BitWriter, val: u64) -> FLAC__bool;
}

use self::{
    FLAC__bitwriter_write_byte_block as bytes,
    FLAC__bitwriter_write_raw_int32 as i32bits,
    FLAC__bitwriter_write_raw_int64 as i64bits,
    FLAC__bitwriter_write_raw_uint32 as u32bits,
    FLAC__bitwriter_write_raw_uint32_little_endian as le32,
    FLAC__bitwriter_write_raw_uint64 as u64bits,
    FLAC__bitwriter_write_zeroes as zeroes,
};

macro_rules! check {
    ($($call:expr),+ $(,)?) => {
        $(if $call == 0 { return 0; })+
    };
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__add_metadata_block(
    metadata: *const FLAC__StreamMetadata,
    bw: *mut FLAC__BitWriter,
    update_vendor_string: FLAC__bool,
) -> FLAC__bool {
    let vendor = FLAC__VENDOR_STRING;
    let vendor_len = CStr::from_ptr(vendor).to_bytes().len() as u32;
    let start_bits = FLAC__bitwriter_get_input_bits_unconsumed(bw);
    let kind = (*metadata).r#type;
    check!(u32bits(bw, (*metadata).is_last as u32, 1), u32bits(bw, kind, 7));

    let original_len = (*metadata).length;
    let update = update_vendor_string != 0;
    let mut len = original_len;
    if kind == 4 && update {
        len = len
            .wrapping_sub((*metadata).data.vorbis_comment.vendor_string.length)
            .wrapping_add(vendor_len);
    }
    if len >= 1 << 24 {
        return 0;
    }
    check!(u32bits(bw, len, 24));

    match kind {
        0 => {
            let info = ptr::addr_of!((*metadata).data.stream_info);
            check!(
                u32bits(bw, (*info).min_blocksize, 16),
                u32bits(bw, (*info).max_blocksize, 16),
                u32bits(bw, (*info).min_framesize, 24),
                u32bits(bw, (*info).max_framesize, 24),
                u32bits(bw, (*info).sample_rate, 20),
                u32bits(bw, (*info).channels.wrapping_sub(1), 3),
                u32bits(bw, (*info).bits_per_sample.wrapping_sub(1), 5),
            );
            let total = (*info).total_samples;
            check!(
                u64bits(bw, if total < 1 << 36 { total } else { 0 }, 36),
                bytes(bw, ptr::addr_of!((*info).md5sum).cast(), 16),
            );
        }
        1 => check!(zeroes(bw, original_len.wrapping_mul(8))),
        2 => {
            let app = ptr::addr_of!((*metadata).data.application);
            check!(
                bytes(bw, ptr::addr_of!((*app).id).cast(), 4),
                bytes(bw, (*app).data, original_len.wrapping_sub(4)),
            );
        }
        3 => {
            let table = ptr::addr_of!((*metadata).data.seek_table);
            for i in 0..(*table).num_points as usize {
                let p = (*table).points.add(i);
                check!(
                    u64bits(bw, (*p).sample_number, 64),
                    u64bits(bw, (*p).stream_offset, 64),
                    u32bits(bw, (*p).frame_samples, 16),
                );
            }
        }
        4 => {
            let comment = ptr::addr_of!((*metadata).data.vorbis_comment);
            if update {
                check!(le32(bw, vendor_len), bytes(bw, vendor.cast(), vendor_len));
            } else {
                let entry = ptr::addr_of!((*comment).vendor_string);
                check!(
                    le32(bw, (*entry).length),
                    bytes(bw, (*entry).entry, (*entry).length),
                );
            }
            check!(le32(bw, (*comment).num_comments));
            for i in 0..(*comment).num_comments as usize {
                let entry = (*comment).comments.add(i);
                check!(
                    le32(bw, (*entry).length),
                    bytes(bw, (*entry).entry, (*entry).length),
                );
            }
        }
        5 => {
            let cue = ptr::addr_of!((*metadata).data.cue_sheet);
            check!(
                bytes(bw, ptr::addr_of!((*cue).media_catalog_number).cast(), 128),
                u64bits(bw, (*cue).lead_in, 64),
                u32bits(bw, ((*cue).is_cd != 0) as u32, 1),
                zeroes(bw, 2071),
                u32bits(bw, (*cue).num_tracks, 8),
            );
            for i in 0..(*cue).num_tracks as usize {
                let track = (*cue).tracks.add(i);
                #[cfg(target_endian = "little")]
                let (type_shift, emphasis_shift) = (0, 1);
                #[cfg(target_endian = "big")]
                let (type_shift, emphasis_shift) = (7, 6);
                check!(
                    u64bits(bw, (*track).offset, 64),
                    u32bits(bw, (*track).number as u32, 8),
                    bytes(bw, ptr::addr_of!((*track).isrc).cast(), 12),
                    u32bits(bw, (((*track).flags >> type_shift) & 1) as u32, 1),
                    u32bits(bw, (((*track).flags >> emphasis_shift) & 1) as u32, 1),
                    zeroes(bw, 110),
                    u32bits(bw, (*track).num_indices as u32, 8),
                );
                for j in 0..(*track).num_indices as usize {
                    let index = (*track).indices.add(j);
                    check!(
                        u64bits(bw, (*index).offset, 64),
                        u32bits(bw, (*index).number as u32, 8),
                        zeroes(bw, 24),
                    );
                }
            }
        }
        6 => {
            let picture = ptr::addr_of!((*metadata).data.picture);
            check!(u32bits(bw, (*picture).r#type, 32));
            let mime = (*picture).mime_type;
            let mime_len = CStr::from_ptr(mime).to_bytes().len() as u32;
            check!(u32bits(bw, mime_len, 32), bytes(bw, mime.cast(), mime_len));
            let description = (*picture).description;
            let description_len = CStr::from_ptr(description.cast()).to_bytes().len() as u32;
            check!(
                u32bits(bw, description_len, 32),
                bytes(bw, description, description_len),
                u32bits(bw, (*picture).width, 32),
                u32bits(bw, (*picture).height, 32),
                u32bits(bw, (*picture).depth, 32),
                u32bits(bw, (*picture).colors, 32),
                u32bits(bw, (*picture).data_length, 32),
                bytes(bw, (*picture).data, (*picture).data_length),
            );
        }
        _ => check!(bytes(bw, (*metadata).data.unknown.data, original_len)),
    }

    let end_bits = FLAC__bitwriter_get_input_bits_unconsumed(bw);
    (end_bits >= start_bits && end_bits.wrapping_sub(start_bits) == len * 8 + 32) as FLAC__bool
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__frame_add_header(
    header: *const FLAC__FrameHeader,
    bw: *mut FLAC__BitWriter,
) -> FLAC__bool {
    check!(
        u32bits(bw, 0x3ffe, 14),
        u32bits(bw, 0, 1),
        u32bits(bw, ((*header).number_type != 0) as u32, 1),
    );

    let blocksize = (*header).blocksize;
    let block_code = match blocksize {
        192 => 1,
        576 => 2,
        1152 => 3,
        2304 => 4,
        4608 => 5,
        256 => 8,
        512 => 9,
        1024 => 10,
        2048 => 11,
        4096 => 12,
        8192 => 13,
        16384 => 14,
        32768 => 15,
        n if n <= 256 => 6,
        _ => 7,
    };
    check!(u32bits(bw, block_code, 4));

    let rate = (*header).sample_rate;
    let rate_code = match rate {
        88200 => 1,
        176400 => 2,
        192000 => 3,
        8000 => 4,
        16000 => 5,
        22050 => 6,
        24000 => 7,
        32000 => 8,
        44100 => 9,
        48000 => 10,
        96000 => 11,
        n if n <= 255000 && n % 1000 == 0 => 12,
        n if n <= 655350 && n % 10 == 0 => 14,
        n if n <= 0xffff => 13,
        _ => 0,
    };
    check!(u32bits(bw, rate_code, 4));

    let assignment = match (*header).channel_assignment {
        0 => (*header).channels.wrapping_sub(1),
        1 => 8,
        2 => 9,
        3 => 10,
        _ => rate_code,
    };
    check!(u32bits(bw, assignment, 4));

    let sample_size = match (*header).bits_per_sample {
        8 => 1,
        12 => 2,
        16 => 4,
        20 => 5,
        24 => 6,
        32 => 7,
        _ => 0,
    };
    check!(u32bits(bw, sample_size, 3), u32bits(bw, 0, 1));

    if (*header).number_type == 0 {
        check!(FLAC__bitwriter_write_utf8_uint32(bw, (*header).number.frame_number));
    } else {
        check!(FLAC__bitwriter_write_utf8_uint64(bw, (*header).number.sample_number));
    }
    match block_code {
        6 => check!(u32bits(bw, blocksize.wrapping_sub(1), 8)),
        7 => check!(u32bits(bw, blocksize.wrapping_sub(1), 16)),
        _ => {}
    }
    match rate_code {
        12 => check!(u32bits(bw, rate / 1000, 8)),
        13 => check!(u32bits(bw, rate, 16)),
        14 => check!(u32bits(bw, rate / 10, 16)),
        _ => {}
    }

    let mut crc = 0;
    check!(
        FLAC__bitwriter_get_write_crc8(bw, &mut crc),
        u32bits(bw, crc as u32, 8),
    );
    1
}

unsafe fn add_subframe_header(bw: *mut FLAC__BitWriter, mask: u32, wasted: u32) -> FLAC__bool {
    check!(u32bits(bw, mask | (wasted != 0) as u32, 8));
    if wasted != 0 {
        check!(FLAC__bitwriter_write_unary_unsigned(bw, wasted - 1));
    }
    1
}

unsafe fn add_entropy_coding_method_(
    bw: *mut FLAC__BitWriter,
    method: *const FLAC__EntropyCodingMethod,
) -> FLAC__bool {
    let kind = (*method).r#type;
    check!(u32bits(bw, kind, 2));
    if kind <= 1 {
        check!(u32bits(bw, (*method).data.partitioned_rice.order, 4));
    }
    1
}

unsafe fn add_residual_partitioned_rice_(
    bw: *mut FLAC__BitWriter,
    residual: *const i32,
    residual_samples: u32,
    predictor_order: u32,
    rice_parameters: *const u32,
    raw_bits: *const u32,
    partition_order: u32,
    extended: bool,
) -> FLAC__bool {
    let plen = if extended { 5 } else { 4 };
    let escape = (1 << plen) - 1;
    let partitions = 1u32.wrapping_shl(partition_order);
    let nominal = residual_samples
        .wrapping_add(predictor_order)
        .wrapping_shr(partition_order);
    let mut start = 0u32;

    for i in 0..partitions {
        let count = if partition_order == 0 {
            residual_samples
        } else if i == 0 {
            nominal.wrapping_sub(predictor_order)
        } else {
            nominal
        };
        let end = start.wrapping_add(count);
        let width = *raw_bits.add(i as usize);
        if width == 0 {
            let parameter = *rice_parameters.add(i as usize);
            check!(
                u32bits(bw, parameter, plen),
                FLAC__bitwriter_write_rice_signed_block(
                    bw,
                    residual.wrapping_add(start as usize),
                    end.wrapping_sub(start),
                    parameter,
                ),
            );
        } else {
            check!(u32bits(bw, escape, plen), u32bits(bw, width, 5));
            for j in start..end {
                check!(i32bits(bw, *residual.add(j as usize), width));
            }
        }
        start = end;
    }
    1
}

unsafe fn add_predictive_residual(
    bw: *mut FLAC__BitWriter,
    method: *const FLAC__EntropyCodingMethod,
    residual: *const i32,
    residual_samples: u32,
    predictor_order: u32,
) -> FLAC__bool {
    check!(add_entropy_coding_method_(bw, method));
    let kind = (*method).r#type;
    if kind <= 1 {
        let rice = ptr::addr_of!((*method).data.partitioned_rice);
        let contents = (*rice).contents;
        check!(add_residual_partitioned_rice_(
            bw,
            residual,
            residual_samples,
            predictor_order,
            (*contents).parameters,
            (*contents).raw_bits,
            (*rice).order,
            kind == 1,
        ));
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__subframe_add_constant(
    subframe: *const FLAC__Subframe_Constant,
    subframe_bps: u32,
    wasted_bits: u32,
    bw: *mut FLAC__BitWriter,
) -> FLAC__bool {
    check!(
        add_subframe_header(bw, 0, wasted_bits),
        i64bits(bw, (*subframe).value, subframe_bps),
    );
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__subframe_add_fixed(
    subframe: *const FLAC__Subframe_Fixed,
    residual_samples: u32,
    subframe_bps: u32,
    wasted_bits: u32,
    bw: *mut FLAC__BitWriter,
) -> FLAC__bool {
    let order = (*subframe).order;
    check!(add_subframe_header(bw, 0x10 | (order << 1), wasted_bits));
    let warmup = ptr::addr_of!((*subframe).warmup).cast::<i64>();
    for i in 0..order as usize {
        check!(i64bits(bw, *warmup.add(i), subframe_bps));
    }
    add_predictive_residual(
        bw,
        ptr::addr_of!((*subframe).entropy_coding_method),
        (*subframe).residual,
        residual_samples,
        order,
    )
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__subframe_add_lpc(
    subframe: *const FLAC__Subframe_LPC,
    residual_samples: u32,
    subframe_bps: u32,
    wasted_bits: u32,
    bw: *mut FLAC__BitWriter,
) -> FLAC__bool {
    let order = (*subframe).order;
    check!(add_subframe_header(bw, 0x40 | (order.wrapping_sub(1) << 1), wasted_bits));
    let warmup = ptr::addr_of!((*subframe).warmup).cast::<i64>();
    for i in 0..order as usize {
        check!(i64bits(bw, *warmup.add(i), subframe_bps));
    }
    let precision = (*subframe).qlp_coeff_precision;
    check!(
        u32bits(bw, precision.wrapping_sub(1), 4),
        i32bits(bw, (*subframe).quantization_level, 5),
    );
    let coeff = ptr::addr_of!((*subframe).qlp_coeff).cast::<i32>();
    for i in 0..order as usize {
        check!(i32bits(bw, *coeff.add(i), precision));
    }
    add_predictive_residual(
        bw,
        ptr::addr_of!((*subframe).entropy_coding_method),
        (*subframe).residual,
        residual_samples,
        order,
    )
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__subframe_add_verbatim(
    subframe: *const FLAC__Subframe_Verbatim,
    samples: u32,
    subframe_bps: u32,
    wasted_bits: u32,
    bw: *mut FLAC__BitWriter,
) -> FLAC__bool {
    check!(add_subframe_header(bw, 2, wasted_bits));
    if (*subframe).data_type == 0 {
        let signal = (*subframe).data.int32;
        for i in 0..samples as usize {
            check!(i32bits(bw, *signal.add(i), subframe_bps));
        }
    } else {
        let signal = (*subframe).data.int64;
        for i in 0..samples as usize {
            check!(i64bits(bw, *signal.add(i), subframe_bps));
        }
    }
    1
}
