#![allow(non_snake_case, non_upper_case_globals, non_camel_case_types)]

use std::alloc::{alloc, dealloc, Layout};
use std::ffi::{c_char, c_int, c_long, c_void, CStr};
use std::mem;
use std::ptr::{self, null, null_mut};
use std::slice;
use std::sync::{Condvar, Mutex};

const OK: c_int = 0;
const UNINITIALIZED: c_int = 1;
const VERIFY_DECODER_ERROR: c_int = 3;
const VERIFY_MISMATCH: c_int = 4;
const CLIENT_ERROR: c_int = 5;
const IO_ERROR: c_int = 6;
const FRAMING_ERROR: c_int = 7;
const MEMORY_ERROR: c_int = 8;
const MAX_SAMPLES: u64 = (1 << 36) - 1;
const TASK_SLOTS: usize = 129;

#[repr(transparent)]
pub struct StatusString(pub *const c_char);
unsafe impl Sync for StatusString {}

macro_rules! strings {
    ($name:ident, $prefix:literal, $count:literal; $($suffix:literal),+ $(,)?) => {
        #[no_mangle]
        pub static $name: [StatusString; $count] = [
            $(StatusString(concat!($prefix, $suffix, "\0").as_ptr().cast())),+
        ];
    };
}

strings!(FLAC__StreamEncoderStateString, "FLAC__STREAM_ENCODER_", 9;
    "OK", "UNINITIALIZED", "OGG_ERROR", "VERIFY_DECODER_ERROR",
    "VERIFY_MISMATCH_IN_AUDIO_DATA", "CLIENT_ERROR", "IO_ERROR", "FRAMING_ERROR",
    "MEMORY_ALLOCATION_ERROR");
strings!(FLAC__StreamEncoderInitStatusString, "FLAC__STREAM_ENCODER_INIT_STATUS_", 14;
    "OK", "ENCODER_ERROR", "UNSUPPORTED_CONTAINER", "INVALID_CALLBACKS",
    "INVALID_NUMBER_OF_CHANNELS", "INVALID_BITS_PER_SAMPLE", "INVALID_SAMPLE_RATE",
    "INVALID_BLOCK_SIZE", "INVALID_MAX_LPC_ORDER", "INVALID_QLP_COEFF_PRECISION",
    "BLOCK_SIZE_TOO_SMALL_FOR_LPC_ORDER", "NOT_STREAMABLE", "INVALID_METADATA",
    "ALREADY_INITIALIZED");
strings!(FLAC__StreamEncoderReadStatusString, "FLAC__STREAM_ENCODER_READ_STATUS_", 4;
    "CONTINUE", "END_OF_STREAM", "ABORT", "UNSUPPORTED");
strings!(FLAC__StreamEncoderWriteStatusString, "FLAC__STREAM_ENCODER_WRITE_STATUS_", 2;
    "OK", "FATAL_ERROR");
strings!(FLAC__StreamEncoderSeekStatusString, "FLAC__STREAM_ENCODER_SEEK_STATUS_", 3;
    "OK", "ERROR", "UNSUPPORTED");
strings!(FLAC__StreamEncoderTellStatusString, "FLAC__STREAM_ENCODER_TELL_STATUS_", 3;
    "OK", "ERROR", "UNSUPPORTED");

#[repr(C)]
#[derive(Clone, Copy)]
struct StreamInfo {
    min_blocksize: u32,
    max_blocksize: u32,
    min_framesize: u32,
    max_framesize: u32,
    sample_rate: u32,
    channels: u32,
    bits_per_sample: u32,
    total_samples: u64,
    md5sum: [u8; 16],
}

#[repr(C)]
struct SeekPoint {
    sample_number: u64,
    stream_offset: u64,
    frame_samples: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct SeekTable {
    num_points: u32,
    points: *mut SeekPoint,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VorbisEntry {
    length: u32,
    entry: *mut u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VorbisComment {
    vendor_string: VorbisEntry,
    num_comments: u32,
    comments: *mut VorbisEntry,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CueSheet {
    catalog: [c_char; 129],
    lead_in: u64,
    is_cd: c_int,
    num_tracks: u32,
    tracks: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Picture {
    kind: c_int,
    mime_type: *mut c_char,
    description: *mut u8,
    width: u32,
    height: u32,
    depth: u32,
    colors: u32,
    data_length: u32,
    data: *mut u8,
}

#[repr(C)]
union MetadataData {
    stream_info: StreamInfo,
    seek_table: SeekTable,
    comment: VorbisComment,
    cue_sheet: CueSheet,
    picture: Picture,
}

#[repr(C)]
pub struct FLAC__StreamMetadata {
    kind: c_int,
    is_last: c_int,
    length: u32,
    data: MetadataData,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FrameHeader {
    blocksize: u32,
    sample_rate: u32,
    channels: u32,
    assignment: c_int,
    bits_per_sample: u32,
    number_type: c_int,
    number: u64,
    crc: u8,
}

#[repr(C)]
struct RiceContents {
    parameters: *mut u32,
    raw_bits: *mut u32,
    capacity_by_order: u32,
}

#[repr(C)]
struct PartitionedRice {
    order: u32,
    contents: *const RiceContents,
}

#[repr(C)]
struct Entropy {
    kind: c_int,
    rice: PartitionedRice,
}

#[repr(C)]
struct Constant {
    value: i64,
}

#[repr(C)]
struct Verbatim {
    data: *const c_void,
    data_type: c_int,
}

#[repr(C)]
struct Fixed {
    entropy: Entropy,
    order: u32,
    warmup: [i64; 4],
    residual: *const i32,
}

#[repr(C)]
struct Lpc {
    entropy: Entropy,
    order: u32,
    precision: u32,
    shift: c_int,
    coefficients: [i32; 32],
    warmup: [i64; 32],
    residual: *const i32,
}

#[repr(C)]
struct Md5 {
    input: [u32; 16],
    buf: [u32; 4],
    bytes: [u32; 2],
    internal_buf: *mut c_void,
    capacity: usize,
}

#[repr(C)]
struct CpuInfo {
    use_asm: c_int,
    kind: c_int,
    x86: [c_int; 13],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Apodization {
    kind: c_int,
    p: f32,
    arg: u32,
    end: f32,
}

impl Apodization {
    const TUKEY: Self = Self { kind: 13, p: 0.5, arg: 0, end: 0.0 };
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Protected {
    state: c_int,
    verify: c_int,
    streamable_subset: c_int,
    do_md5: c_int,
    do_mid_side_stereo: c_int,
    loose_mid_side_stereo: c_int,
    channels: u32,
    bits_per_sample: u32,
    sample_rate: u32,
    blocksize: u32,
    num_apodizations: u32,
    apodizations: [Apodization; 32],
    max_lpc_order: u32,
    qlp_coeff_precision: u32,
    do_qlp_coeff_prec_search: c_int,
    do_exhaustive_model_search: c_int,
    do_escape_coding: c_int,
    min_residual_partition_order: u32,
    max_residual_partition_order: u32,
    rice_parameter_search_dist: u32,
    total_samples_estimate: u64,
    limit_min_bitrate: c_int,
    metadata: *mut *mut FLAC__StreamMetadata,
    num_metadata_blocks: u32,
    num_threads: u32,
    streaminfo_offset: u64,
    seektable_offset: u64,
    audio_offset: u64,
}

impl Protected {
    fn defaults(state: c_int) -> Self {
        let mut s: Self = unsafe { mem::zeroed() };
        s.state = state;
        s.streamable_subset = 1;
        s.do_md5 = 1;
        s.channels = 2;
        s.bits_per_sample = 16;
        s.sample_rate = 44100;
        s.num_apodizations = 1;
        s.apodizations[0] = Apodization::TUKEY;
        s.num_threads = 1;
        if state == UNINITIALIZED {
            s.compression(5);
        }
        s
    }

    fn compression(&mut self, level: u32) {
        let l = level.min(8) as usize;
        self.do_mid_side_stereo = (l != 0 && l != 3) as c_int;
        self.loose_mid_side_stereo = (l == 1 || l == 4) as c_int;
        self.max_lpc_order = [0, 0, 0, 6, 8, 8, 8, 12, 12][l];
        self.max_residual_partition_order = [3, 3, 3, 4, 4, 5, 6, 6, 6][l];
        self.qlp_coeff_precision = 0;
        self.do_qlp_coeff_prec_search = 0;
        self.do_exhaustive_model_search = 0;
        self.min_residual_partition_order = 0;
        self.num_apodizations = 1;
        self.apodizations[0] = if l < 6 {
            Apodization::TUKEY
        } else {
            let parts = if l == 8 { 3 } else { 2 };
            Apodization { kind: 16, p: 0.5 / parts as f32, arg: parts, end: 0.0 }
        };
    }
}

#[repr(C)]
pub struct FLAC__StreamEncoder {
    protected_: *mut Protected,
    private_: *mut Private,
}

type Encoder = FLAC__StreamEncoder;
type Decoder = c_void;
type BitWriter = c_void;
type File = c_void;
pub type ReadCallback = Option<unsafe extern "C" fn(*const Encoder, *mut u8, *mut usize, *mut c_void) -> c_int>;
pub type WriteCallback = Option<unsafe extern "C" fn(*const Encoder, *const u8, usize, u32, u32, *mut c_void) -> c_int>;
pub type SeekCallback = Option<unsafe extern "C" fn(*const Encoder, u64, *mut c_void) -> c_int>;
pub type TellCallback = Option<unsafe extern "C" fn(*const Encoder, *mut u64, *mut c_void) -> c_int>;
pub type MetadataCallback = Option<unsafe extern "C" fn(*const Encoder, *const FLAC__StreamMetadata, *mut c_void)>;
pub type ProgressCallback = Option<unsafe extern "C" fn(*const Encoder, u64, u64, u32, u32, *mut c_void)>;

type Autocorrelation = unsafe extern "C" fn(*const f32, u32, u32, *mut f64);
type FixedPredictor = unsafe extern "C" fn(*const i32, u32, *mut f32) -> u32;
type Residual = unsafe extern "C" fn(*const i32, u32, *const i32, u32, c_int, *mut i32);

extern "C" {
    static mut stdout: *mut File;
    fn fopen(path: *const c_char, mode: *const c_char) -> *mut File;
    fn fclose(file: *mut File) -> c_int;
    fn fwrite(data: *const c_void, size: usize, count: usize, file: *mut File) -> usize;
    fn fseeko(file: *mut File, offset: i64, whence: c_int) -> c_int;
    fn ftello(file: *mut File) -> i64;
    fn malloc(size: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn posix_memalign(p: *mut *mut c_void, alignment: usize, size: usize) -> c_int;
    fn strtod(p: *const c_char, end: *mut *mut c_char) -> f64;
    fn pthread_create(thread: *mut usize, attr: *const c_void,
        entry: unsafe extern "C" fn(*mut c_void) -> *mut c_void, arg: *mut c_void) -> c_int;
    fn pthread_join(thread: usize, result: *mut *mut c_void) -> c_int;

    fn FLAC__format_sample_rate_is_valid(rate: u32) -> c_int;
    fn FLAC__format_sample_rate_is_subset(rate: u32) -> c_int;
    fn FLAC__format_blocksize_is_subset(block: u32, rate: u32) -> c_int;
    fn FLAC__format_seektable_is_legal(table: *const SeekTable) -> c_int;
    fn FLAC__format_seektable_sort(table: *mut SeekTable) -> u32;
    fn FLAC__format_cuesheet_is_legal(cue: *const CueSheet, cd: c_int, violation: *mut *const c_char) -> c_int;
    fn FLAC__format_picture_is_legal(picture: *const Picture, violation: *mut *const c_char) -> c_int;

    fn FLAC__bitwriter_new() -> *mut BitWriter;
    fn FLAC__bitwriter_delete(bw: *mut BitWriter);
    fn FLAC__bitwriter_init(bw: *mut BitWriter) -> c_int;
    fn FLAC__bitwriter_clear(bw: *mut BitWriter);
    fn FLAC__bitwriter_get_buffer(bw: *mut BitWriter, data: *mut *const u8, bytes: *mut usize) -> c_int;
    fn FLAC__bitwriter_release_buffer(bw: *mut BitWriter);
    fn FLAC__bitwriter_write_raw_uint32(bw: *mut BitWriter, value: u32, bits: u32) -> c_int;
    fn FLAC__bitwriter_zero_pad_to_byte_boundary(bw: *mut BitWriter) -> c_int;
    fn FLAC__bitwriter_get_write_crc16(bw: *mut BitWriter, crc: *mut u16) -> c_int;
    fn FLAC__add_metadata_block(metadata: *const FLAC__StreamMetadata, bw: *mut BitWriter, update_vendor: c_int) -> c_int;
    fn FLAC__frame_add_header(header: *const FrameHeader, bw: *mut BitWriter) -> c_int;
    fn FLAC__subframe_add_constant(subframe: *const Constant, bps: u32, wasted: u32, bw: *mut BitWriter) -> c_int;
    fn FLAC__subframe_add_verbatim(subframe: *const Verbatim, n: u32, bps: u32, wasted: u32, bw: *mut BitWriter) -> c_int;
    fn FLAC__subframe_add_fixed(subframe: *const Fixed, n: u32, bps: u32, wasted: u32, bw: *mut BitWriter) -> c_int;
    fn FLAC__subframe_add_lpc(subframe: *const Lpc, n: u32, bps: u32, wasted: u32, bw: *mut BitWriter) -> c_int;

    fn FLAC__MD5Init(ctx: *mut Md5);
    fn FLAC__MD5Final(digest: *mut u8, ctx: *mut Md5);
    fn FLAC__MD5Accumulate(ctx: *mut Md5, signal: *const *const i32, channels: u32, n: u32, bps: u32) -> c_int;

    fn FLAC__stream_decoder_new() -> *mut Decoder;
    fn FLAC__stream_decoder_delete(decoder: *mut Decoder);
    fn FLAC__stream_decoder_get_state(decoder: *const Decoder) -> c_int;
    fn FLAC__stream_decoder_get_resolved_state_string(decoder: *const Decoder) -> *const c_char;
    fn FLAC__stream_decoder_process_single(decoder: *mut Decoder) -> c_int;
    fn FLAC__stream_decoder_finish(decoder: *mut Decoder) -> c_int;
    fn FLAC__stream_decoder_init_stream(
        decoder: *mut Decoder,
        read: Option<unsafe extern "C" fn(*const Decoder, *mut u8, *mut usize, *mut c_void) -> c_int>,
        seek: Option<unsafe extern "C" fn(*const Decoder, u64, *mut c_void) -> c_int>,
        tell: Option<unsafe extern "C" fn(*const Decoder, *mut u64, *mut c_void) -> c_int>,
        length: Option<unsafe extern "C" fn(*const Decoder, *mut u64, *mut c_void) -> c_int>,
        eof: Option<unsafe extern "C" fn(*const Decoder, *mut c_void) -> c_int>,
        write: Option<unsafe extern "C" fn(*const Decoder, *const FrameHeader, *const *const i32, *mut c_void) -> c_int>,
        metadata: Option<unsafe extern "C" fn(*const Decoder, *const FLAC__StreamMetadata, *mut c_void)>,
        error: Option<unsafe extern "C" fn(*const Decoder, c_int, *mut c_void)>,
        client: *mut c_void,
    ) -> c_int;

    fn FLAC__cpu_info(info: *mut CpuInfo);
    fn FLAC__fixed_compute_best_predictor(data: *const i32, n: u32, bits: *mut f32) -> u32;
    fn FLAC__fixed_compute_best_predictor_wide(data: *const i32, n: u32, bits: *mut f32) -> u32;
    fn FLAC__fixed_compute_best_predictor_limit_residual(data: *const i32, n: u32, bits: *mut f32) -> u32;
    fn FLAC__fixed_compute_best_predictor_limit_residual_33bit(data: *const i64, n: u32, bits: *mut f32) -> u32;
    fn FLAC__fixed_compute_best_predictor_intrin_sse2(data: *const i32, n: u32, bits: *mut f32) -> u32;
    fn FLAC__fixed_compute_best_predictor_intrin_ssse3(data: *const i32, n: u32, bits: *mut f32) -> u32;
    fn FLAC__fixed_compute_best_predictor_limit_residual_intrin_sse42(data: *const i32, n: u32, bits: *mut f32) -> u32;
    fn FLAC__fixed_compute_best_predictor_wide_intrin_avx2(data: *const i32, n: u32, bits: *mut f32) -> u32;
    fn FLAC__fixed_compute_best_predictor_limit_residual_intrin_avx2(data: *const i32, n: u32, bits: *mut f32) -> u32;
    fn FLAC__fixed_compute_residual(data: *const i32, n: u32, order: u32, residual: *mut i32);
    fn FLAC__fixed_compute_residual_wide(data: *const i32, n: u32, order: u32, residual: *mut i32);
    fn FLAC__fixed_compute_residual_wide_33bit(data: *const i64, n: u32, order: u32, residual: *mut i32);

    fn FLAC__lpc_window_data(data: *const i32, window: *const f32, out: *mut f32, n: u32);
    fn FLAC__lpc_window_data_wide(data: *const i64, window: *const f32, out: *mut f32, n: u32);
    fn FLAC__lpc_window_data_partial(data: *const i32, window: *const f32, out: *mut f32, n: u32, part: u32, shift: u32);
    fn FLAC__lpc_window_data_partial_wide(data: *const i64, window: *const f32, out: *mut f32, n: u32, part: u32, shift: u32);
    fn FLAC__lpc_compute_autocorrelation(data: *const f32, n: u32, lag: u32, out: *mut f64);
    fn FLAC__lpc_compute_autocorrelation_intrin_sse2_lag_8(data: *const f32, n: u32, lag: u32, out: *mut f64);
    fn FLAC__lpc_compute_autocorrelation_intrin_sse2_lag_10(data: *const f32, n: u32, lag: u32, out: *mut f64);
    fn FLAC__lpc_compute_autocorrelation_intrin_sse2_lag_14(data: *const f32, n: u32, lag: u32, out: *mut f64);
    fn FLAC__lpc_compute_autocorrelation_intrin_fma_lag_8(data: *const f32, n: u32, lag: u32, out: *mut f64);
    fn FLAC__lpc_compute_autocorrelation_intrin_fma_lag_12(data: *const f32, n: u32, lag: u32, out: *mut f64);
    fn FLAC__lpc_compute_autocorrelation_intrin_fma_lag_16(data: *const f32, n: u32, lag: u32, out: *mut f64);
    fn FLAC__lpc_compute_lp_coefficients(autoc: *const f64, max_order: *mut u32, coefficients: *mut [f32; 32], error: *mut f64);
    fn FLAC__lpc_compute_best_order(error: *const f64, max_order: u32, n: u32, overhead: u32) -> u32;
    fn FLAC__lpc_compute_expected_bits_per_residual_sample(error: f64, n: u32) -> f64;
    fn FLAC__lpc_quantize_coefficients(coefficients: *const f32, order: u32, precision: u32, qlp: *mut i32, shift: *mut c_int) -> c_int;
    fn FLAC__lpc_max_residual_bps(bps: u32, qlp: *const i32, order: u32, shift: c_int) -> u32;
    fn FLAC__lpc_max_prediction_before_shift_bps(bps: u32, qlp: *const i32, order: u32) -> u32;
    fn FLAC__lpc_compute_residual_from_qlp_coefficients(data: *const i32, n: u32, qlp: *const i32, order: u32, shift: c_int, out: *mut i32);
    fn FLAC__lpc_compute_residual_from_qlp_coefficients_wide(data: *const i32, n: u32, qlp: *const i32, order: u32, shift: c_int, out: *mut i32);
    fn FLAC__lpc_compute_residual_from_qlp_coefficients_16_intrin_sse2(data: *const i32, n: u32, qlp: *const i32, order: u32, shift: c_int, out: *mut i32);
    fn FLAC__lpc_compute_residual_from_qlp_coefficients_intrin_sse41(data: *const i32, n: u32, qlp: *const i32, order: u32, shift: c_int, out: *mut i32);
    fn FLAC__lpc_compute_residual_from_qlp_coefficients_16_intrin_avx2(data: *const i32, n: u32, qlp: *const i32, order: u32, shift: c_int, out: *mut i32);
    fn FLAC__lpc_compute_residual_from_qlp_coefficients_intrin_avx2(data: *const i32, n: u32, qlp: *const i32, order: u32, shift: c_int, out: *mut i32);
    fn FLAC__lpc_compute_residual_from_qlp_coefficients_wide_intrin_avx2(data: *const i32, n: u32, qlp: *const i32, order: u32, shift: c_int, out: *mut i32);
    fn FLAC__lpc_compute_residual_from_qlp_coefficients_limit_residual(data: *const i32, n: u32, qlp: *const i32, order: u32, shift: c_int, out: *mut i32) -> c_int;
    fn FLAC__lpc_compute_residual_from_qlp_coefficients_limit_residual_33bit(data: *const i64, n: u32, qlp: *const i32, order: u32, shift: c_int, out: *mut i32) -> c_int;

    fn FLAC__window_bartlett(w: *mut f32, n: i32);
    fn FLAC__window_bartlett_hann(w: *mut f32, n: i32);
    fn FLAC__window_blackman(w: *mut f32, n: i32);
    fn FLAC__window_blackman_harris_4term_92db_sidelobe(w: *mut f32, n: i32);
    fn FLAC__window_connes(w: *mut f32, n: i32);
    fn FLAC__window_flattop(w: *mut f32, n: i32);
    fn FLAC__window_gauss(w: *mut f32, n: i32, p: f32);
    fn FLAC__window_hamming(w: *mut f32, n: i32);
    fn FLAC__window_hann(w: *mut f32, n: i32);
    fn FLAC__window_kaiser_bessel(w: *mut f32, n: i32);
    fn FLAC__window_nuttall(w: *mut f32, n: i32);
    fn FLAC__window_rectangle(w: *mut f32, n: i32);
    fn FLAC__window_triangle(w: *mut f32, n: i32);
    fn FLAC__window_tukey(w: *mut f32, n: i32, p: f32);
    fn FLAC__window_partial_tukey(w: *mut f32, n: i32, p: f32, start: f32, end: f32);
    fn FLAC__window_punchout_tukey(w: *mut f32, n: i32, p: f32, start: f32, end: f32);
    fn FLAC__window_welch(w: *mut f32, n: i32);
}

#[derive(Clone, Copy)]
struct Dispatch {
    autoc: Autocorrelation,
    fixed: FixedPredictor,
    fixed_wide: FixedPredictor,
    fixed_limit: FixedPredictor,
    residual: Residual,
    residual16: Residual,
    residual_wide: Residual,
}

impl Dispatch {
    const SCALAR: Self = Self {
        autoc: FLAC__lpc_compute_autocorrelation,
        fixed: FLAC__fixed_compute_best_predictor,
        fixed_wide: FLAC__fixed_compute_best_predictor_wide,
        fixed_limit: FLAC__fixed_compute_best_predictor_limit_residual,
        residual: FLAC__lpc_compute_residual_from_qlp_coefficients,
        residual16: FLAC__lpc_compute_residual_from_qlp_coefficients,
        residual_wide: FLAC__lpc_compute_residual_from_qlp_coefficients_wide,
    };

    unsafe fn select(order: u32, disabled: c_int) -> Self {
        let mut out = Self::SCALAR;
        let mut cpu: CpuInfo = mem::zeroed();
        FLAC__cpu_info(&mut cpu);
        if cpu.use_asm == 0 {
            return out;
        }
        let enabled = |i: usize, mask| cpu.x86[i] != 0 && disabled & mask == 0;
        if enabled(4, 2) {
            out.fixed = FLAC__fixed_compute_best_predictor_intrin_sse2;
            out.residual16 = FLAC__lpc_compute_residual_from_qlp_coefficients_16_intrin_sse2;
            out.autoc = match order {
                0..=7 => FLAC__lpc_compute_autocorrelation_intrin_sse2_lag_8,
                8..=9 => FLAC__lpc_compute_autocorrelation_intrin_sse2_lag_10,
                10..=13 => FLAC__lpc_compute_autocorrelation_intrin_sse2_lag_14,
                _ => out.autoc,
            };
        }
        if enabled(6, 4) {
            out.fixed = FLAC__fixed_compute_best_predictor_intrin_ssse3;
        }
        if enabled(7, 8) {
            out.residual = FLAC__lpc_compute_residual_from_qlp_coefficients_intrin_sse41;
        }
        if enabled(8, 64) {
            out.fixed_limit = FLAC__fixed_compute_best_predictor_limit_residual_intrin_sse42;
        }
        if enabled(10, 16) {
            out.fixed_wide = FLAC__fixed_compute_best_predictor_wide_intrin_avx2;
            out.fixed_limit = FLAC__fixed_compute_best_predictor_limit_residual_intrin_avx2;
            out.residual = FLAC__lpc_compute_residual_from_qlp_coefficients_intrin_avx2;
            out.residual16 = FLAC__lpc_compute_residual_from_qlp_coefficients_16_intrin_avx2;
            out.residual_wide = FLAC__lpc_compute_residual_from_qlp_coefficients_wide_intrin_avx2;
        }
        if enabled(11, 32) {
            out.autoc = match order {
                0..=7 => FLAC__lpc_compute_autocorrelation_intrin_fma_lag_8,
                8..=11 => FLAC__lpc_compute_autocorrelation_intrin_fma_lag_12,
                12..=15 => FLAC__lpc_compute_autocorrelation_intrin_fma_lag_16,
                _ => out.autoc,
            };
        }
        out
    }
}

struct Writer(*mut BitWriter);

impl Writer {
    unsafe fn new() -> Option<Self> {
        let p = FLAC__bitwriter_new();
        if p.is_null() { None } else { Some(Self(p)) }
    }

    unsafe fn initialized() -> Result<Self, c_int> {
        let w = Self::new().ok_or(MEMORY_ERROR)?;
        if FLAC__bitwriter_init(w.0) == 0 { Err(MEMORY_ERROR) } else { Ok(w) }
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        unsafe { FLAC__bitwriter_delete(self.0) }
    }
}

fn filled<T: Copy>(n: usize, value: T) -> Result<Vec<T>, c_int> {
    let mut v = Vec::new();
    v.try_reserve_exact(n).map_err(|_| MEMORY_ERROR)?;
    v.resize(n, value);
    Ok(v)
}

struct Aligned<T> {
    data: *mut T,
    len: usize,
}

impl<T: Copy> Aligned<T> {
    fn new(n: usize, value: T) -> Result<Self, c_int> {
        let bytes = n.checked_mul(mem::size_of::<T>()).ok_or(MEMORY_ERROR)?;
        let mut p = null_mut();
        unsafe {
            if posix_memalign(&mut p, 32.max(mem::align_of::<T>()), bytes.max(1)) != 0 {
                return Err(MEMORY_ERROR);
            }
            let data = p.cast::<T>();
            for i in 0..n {
                data.add(i).write(value);
            }
            Ok(Self { data, len: n })
        }
    }
}

impl<T> std::ops::Deref for Aligned<T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        unsafe { slice::from_raw_parts(self.data, self.len) }
    }
}

impl<T> std::ops::DerefMut for Aligned<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        unsafe { slice::from_raw_parts_mut(self.data, self.len) }
    }
}

impl<T> Drop for Aligned<T> {
    fn drop(&mut self) {
        unsafe { free(self.data.cast()) }
    }
}

#[derive(Clone, Copy, Default)]
struct ErrorStats {
    absolute: u64,
    frame: u32,
    channel: u32,
    sample: u32,
    expected: i32,
    got: i32,
}

struct Verify {
    decoder: *mut Decoder,
    fifo: [Vec<i32>; 8],
    data: *const u8,
    bytes: usize,
    magic: usize,
    stats: ErrorStats,
}

struct Work {
    pending: [Option<FLAC__StreamEncoderThreadTask>; TASK_SLOTS],
    completed: [Option<Result<Writer, c_int>>; TASK_SLOTS],
    md5_fifo: [Vec<i32>; 8],
    md5_error: bool,
    head: usize,
    tail: usize,
    stopped: bool,
}

impl Work {
    fn new() -> Self {
        Self {
            pending: std::array::from_fn(|_| None),
            completed: std::array::from_fn(|_| None),
            md5_fifo: std::array::from_fn(|_| Vec::new()),
            md5_error: false,
            head: 0,
            tail: 0,
            stopped: false,
        }
    }
}

struct Workers {
    work: Mutex<Work>,
    available: Condvar,
    done: Condvar,
}

struct Private {
    header_writer: Writer,
    dispatch: Dispatch,
    disable_instruction: c_int,
    disable_constant: c_int,
    disable_fixed: c_int,
    disable_verbatim: c_int,
    write: WriteCallback,
    seek: SeekCallback,
    tell: TellCallback,
    metadata: MetadataCallback,
    progress: ProgressCallback,
    client: *mut c_void,
    file: *mut File,
    streaminfo: FLAC__StreamMetadata,
    seektable: *mut SeekTable,
    first_seekpoint: u32,
    md5: Md5,
    md5_initialized: bool,
    verify: Verify,
    input: Vec<i32>,
    input_samples: usize,
    current_frame: u32,
    bytes_written: u64,
    samples_written: u64,
    frames_written: u32,
    total_frames_estimate: u32,
    workers: Workers,
    threads: [usize; 63],
    num_workers: usize,
    submitted: usize,
    emitted: usize,
    deleting: bool,
}

impl Private {
    fn new(header_writer: Writer) -> Self {
        Self {
            header_writer,
            dispatch: Dispatch::SCALAR,
            disable_instruction: 0,
            disable_constant: 0,
            disable_fixed: 0,
            disable_verbatim: 0,
            write: None,
            seek: None,
            tell: None,
            metadata: None,
            progress: None,
            client: null_mut(),
            file: null_mut(),
            streaminfo: unsafe { mem::zeroed() },
            seektable: null_mut(),
            first_seekpoint: 0,
            md5: unsafe { mem::zeroed() },
            md5_initialized: false,
            verify: Verify {
                decoder: null_mut(),
                fifo: std::array::from_fn(|_| Vec::new()),
                data: null(),
                bytes: 0,
                magic: 0,
                stats: ErrorStats::default(),
            },
            input: Vec::new(),
            input_samples: 0,
            current_frame: 0,
            bytes_written: 0,
            samples_written: 0,
            frames_written: 0,
            total_frames_estimate: 0,
            workers: Workers {
                work: Mutex::new(Work::new()),
                available: Condvar::new(),
                done: Condvar::new(),
            },
            threads: [0; 63],
            num_workers: 0,
            submitted: 0,
            emitted: 0,
            deleting: false,
        }
    }
}

#[no_mangle]
pub extern "C" fn FLAC__stream_encoder_new() -> *mut Encoder {
    unsafe {
        let e = alloc(Layout::new::<Encoder>()).cast::<Encoder>();
        if e.is_null() {
            return e;
        }
        let s = alloc(Layout::new::<Protected>()).cast::<Protected>();
        if s.is_null() {
            dealloc(e.cast(), Layout::new::<Encoder>());
            return null_mut();
        }
        let p = alloc(Layout::new::<Private>()).cast::<Private>();
        if p.is_null() {
            dealloc(s.cast(), Layout::new::<Protected>());
            dealloc(e.cast(), Layout::new::<Encoder>());
            return null_mut();
        }
        let Some(w) = Writer::new() else {
            dealloc(p.cast(), Layout::new::<Private>());
            dealloc(s.cast(), Layout::new::<Protected>());
            dealloc(e.cast(), Layout::new::<Encoder>());
            return null_mut();
        };
        s.write(Protected::defaults(UNINITIALIZED));
        p.write(Private::new(w));
        e.write(Encoder { protected_: s, private_: p });
        e
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_encoder_delete(e: *mut Encoder) {
    if e.is_null() {
        return;
    }
    let p = (*e).private_;
    (*p).deleting = true;
    FLAC__stream_encoder_finish(e);
    if !(*p).verify.decoder.is_null() {
        FLAC__stream_decoder_delete((*p).verify.decoder);
    }
    ptr::drop_in_place(p);
    dealloc(p.cast(), Layout::new::<Private>());
    dealloc((*e).protected_.cast(), Layout::new::<Protected>());
    dealloc(e.cast(), Layout::new::<Encoder>());
}

macro_rules! setting {
    ($get:ident, $set:ident, $field:ident, $ty:ty) => {
        #[no_mangle]
        pub unsafe extern "C" fn $get(e: *const Encoder) -> $ty {
            (*(*e).protected_).$field
        }
        #[no_mangle]
        pub unsafe extern "C" fn $set(e: *mut Encoder, value: $ty) -> c_int {
            let s = (*e).protected_;
            if (*s).state != UNINITIALIZED {
                return 0;
            }
            (*s).$field = value;
            1
        }
    };
}

setting!(FLAC__stream_encoder_get_verify, FLAC__stream_encoder_set_verify, verify, c_int);
setting!(FLAC__stream_encoder_get_streamable_subset, FLAC__stream_encoder_set_streamable_subset, streamable_subset, c_int);
setting!(FLAC__stream_encoder_get_do_md5, FLAC__stream_encoder_set_do_md5, do_md5, c_int);
setting!(FLAC__stream_encoder_get_channels, FLAC__stream_encoder_set_channels, channels, u32);
setting!(FLAC__stream_encoder_get_bits_per_sample, FLAC__stream_encoder_set_bits_per_sample, bits_per_sample, u32);
setting!(FLAC__stream_encoder_get_sample_rate, FLAC__stream_encoder_set_sample_rate, sample_rate, u32);
setting!(FLAC__stream_encoder_get_blocksize, FLAC__stream_encoder_set_blocksize, blocksize, u32);
setting!(FLAC__stream_encoder_get_do_mid_side_stereo, FLAC__stream_encoder_set_do_mid_side_stereo, do_mid_side_stereo, c_int);
setting!(FLAC__stream_encoder_get_loose_mid_side_stereo, FLAC__stream_encoder_set_loose_mid_side_stereo, loose_mid_side_stereo, c_int);
setting!(FLAC__stream_encoder_get_max_lpc_order, FLAC__stream_encoder_set_max_lpc_order, max_lpc_order, u32);
setting!(FLAC__stream_encoder_get_qlp_coeff_precision, FLAC__stream_encoder_set_qlp_coeff_precision, qlp_coeff_precision, u32);
setting!(FLAC__stream_encoder_get_do_qlp_coeff_prec_search, FLAC__stream_encoder_set_do_qlp_coeff_prec_search, do_qlp_coeff_prec_search, c_int);
setting!(FLAC__stream_encoder_get_do_exhaustive_model_search, FLAC__stream_encoder_set_do_exhaustive_model_search, do_exhaustive_model_search, c_int);
setting!(FLAC__stream_encoder_get_min_residual_partition_order, FLAC__stream_encoder_set_min_residual_partition_order, min_residual_partition_order, u32);
setting!(FLAC__stream_encoder_get_max_residual_partition_order, FLAC__stream_encoder_set_max_residual_partition_order, max_residual_partition_order, u32);
setting!(FLAC__stream_encoder_get_limit_min_bitrate, FLAC__stream_encoder_set_limit_min_bitrate, limit_min_bitrate, c_int);

macro_rules! obsolete_setting {
    ($get:ident, $set:ident, $field:ident, $ty:ty) => {
        #[no_mangle]
        pub unsafe extern "C" fn $get(e: *const Encoder) -> $ty {
            (*(*e).protected_).$field
        }
        #[no_mangle]
        pub unsafe extern "C" fn $set(e: *mut Encoder, _: $ty) -> c_int {
            ((*(*e).protected_).state == UNINITIALIZED) as c_int
        }
    };
}

obsolete_setting!(FLAC__stream_encoder_get_do_escape_coding, FLAC__stream_encoder_set_do_escape_coding, do_escape_coding, c_int);
obsolete_setting!(FLAC__stream_encoder_get_rice_parameter_search_dist, FLAC__stream_encoder_set_rice_parameter_search_dist, rice_parameter_search_dist, u32);

macro_rules! disable {
    ($name:ident, $field:ident) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(e: *mut Encoder, value: c_int) -> c_int {
            if (*(*e).protected_).state != UNINITIALIZED {
                return 0;
            }
            (*(*e).private_).$field = value;
            1
        }
    };
}

disable!(FLAC__stream_encoder_disable_instruction_set, disable_instruction);
disable!(FLAC__stream_encoder_disable_constant_subframes, disable_constant);
disable!(FLAC__stream_encoder_disable_fixed_subframes, disable_fixed);
disable!(FLAC__stream_encoder_disable_verbatim_subframes, disable_verbatim);

#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_encoder_set_ogg_serial_number(_: *mut Encoder, _: c_long) -> c_int {
    0
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_encoder_set_compression_level(e: *mut Encoder, level: u32) -> c_int {
    let s = &mut *(*e).protected_;
    if s.state != UNINITIALIZED {
        return 0;
    }
    s.compression(level);
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_encoder_get_num_threads(e: *const Encoder) -> u32 {
    (*(*e).protected_).num_threads
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_encoder_set_num_threads(e: *mut Encoder, n: u32) -> u32 {
    let s = &mut *(*e).protected_;
    if s.state != UNINITIALIZED {
        return 2;
    }
    if n > 64 {
        return 3;
    }
    s.num_threads = n.max(1);
    0
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_encoder_get_total_samples_estimate(e: *const Encoder) -> u64 {
    (*(*e).protected_).total_samples_estimate
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_encoder_set_total_samples_estimate(e: *mut Encoder, n: u64) -> c_int {
    let s = &mut *(*e).protected_;
    if s.state != UNINITIALIZED {
        return 0;
    }
    s.total_samples_estimate = n.min(MAX_SAMPLES);
    1
}

unsafe fn clear_metadata(s: *mut Protected) {
    free((*s).metadata.cast());
    (*s).metadata = null_mut();
    (*s).num_metadata_blocks = 0;
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_encoder_set_metadata(
    e: *mut Encoder, metadata: *mut *mut FLAC__StreamMetadata, count: u32,
) -> c_int {
    let s = (*e).protected_;
    if (*s).state != UNINITIALIZED {
        return 0;
    }
    clear_metadata(s);
    if !metadata.is_null() && count != 0 {
        let Some(size) = (count as usize).checked_mul(mem::size_of::<*mut FLAC__StreamMetadata>()) else {
            return 0;
        };
        let m = malloc(size).cast::<*mut FLAC__StreamMetadata>();
        if m.is_null() {
            return 0;
        }
        ptr::copy_nonoverlapping(metadata, m, count as usize);
        (*s).metadata = m;
        (*s).num_metadata_blocks = count;
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_encoder_set_apodization(e: *mut Encoder, spec: *const c_char) -> c_int {
    let s = &mut *(*e).protected_;
    if s.state != UNINITIALIZED || spec.is_null() {
        return 0;
    }
    let input = CStr::from_ptr(spec).to_bytes();
    let mut count = 0usize;
    let mut offset = 0usize;
    for word in input.split(|&b| b == b';') {
        let mut a = Apodization { kind: -1, p: 0.0, arg: 0, end: 0.0 };
        let tail = &input[offset..];
        let number = |i| strtod(spec.add(offset + i), null_mut()) as f32;
        let slash1 = tail.iter().position(|&b| b == b'/');
        let slash2 = slash1.and_then(|i| tail[i + 1..].iter().position(|&b| b == b'/').map(|j| i + 1 + j));
        a.kind = match word {
            b"bartlett" => 0,
            b"bartlett_hann" => 1,
            b"blackman" => 2,
            b"blackman_harris_4term_92db" => 3,
            b"connes" => 4,
            b"flattop" => 5,
            b"hamming" => 7,
            b"hann" => 8,
            b"kaiser_bessel" => 9,
            b"nuttall" => 10,
            b"rectangle" => 11,
            b"triangle" => 12,
            b"welch" => 17,
            _ => -1,
        };
        if word.len() > 7 && word.starts_with(b"gauss(") {
            a.p = number(6);
            if a.p > 0.0 && a.p <= 0.5 { a.kind = 6; }
        } else if word.len() > 7 && word.starts_with(b"tukey(") {
            a.p = number(6);
            if (0.0..=1.0).contains(&a.p) { a.kind = 13; }
        } else if (word.len() > 15 && word.starts_with(b"partial_tukey("))
            || (word.len() > 16 && word.starts_with(b"punchout_tukey("))
        {
            let punch = word[1] == b'u';
            let prefix = if punch { 15 } else { 14 };
            let parts = strtod(spec.add(offset + prefix), null_mut()) as i32;
            let overlap = slash1.map_or(if punch { 0.2 } else { 0.1 }, |i| number(i + 1).min(0.99));
            let overlap_units = 1.0 / (1.0 - overlap) - 1.0;
            a.p = slash2.map_or(0.2, |i| number(i + 1));
            if parts <= 1 {
                a.kind = 13;
            } else if parts as usize + count < 32 {
                for m in 0..parts {
                    s.apodizations[count] = Apodization {
                        kind: if punch { 15 } else { 14 },
                        p: a.p,
                        arg: (m as f32 / (parts as f32 + overlap_units)).to_bits(),
                        end: ((m + 1) as f32 + overlap_units) / (parts as f32 + overlap_units),
                    };
                    count += 1;
                }
            }
        } else if word.len() > 17 && word.starts_with(b"subdivide_tukey(") {
            let parts = strtod(spec.add(offset + 16), null_mut()) as i32;
            if parts > 1 {
                a.kind = 16;
                a.arg = parts as u32;
                a.p = slash1.map_or(0.5, |i| number(i + 1)).clamp(0.0, 1.0) / parts as f32;
            }
        }
        if a.kind >= 0 {
            s.apodizations[count] = a;
            count += 1;
        }
        if count == 32 {
            break;
        }
        offset += word.len() + 1;
    }
    if count == 0 {
        s.apodizations[0] = Apodization::TUKEY;
        count = 1;
    }
    s.num_apodizations = count as u32;
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_encoder_get_state(e: *const Encoder) -> c_int {
    (*(*e).protected_).state
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_encoder_get_verify_decoder_state(e: *const Encoder) -> c_int {
    if (*(*e).protected_).verify == 0 {
        return 9;
    }
    let d = (*(*e).private_).verify.decoder;
    if d.is_null() { 8 } else { FLAC__stream_decoder_get_state(d) }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_encoder_get_resolved_state_string(e: *const Encoder) -> *const c_char {
    let state = (*(*e).protected_).state;
    if state != VERIFY_DECODER_ERROR {
        return FLAC__StreamEncoderStateString[state as usize].0;
    }
    let d = (*(*e).private_).verify.decoder;
    if d.is_null() {
        FLAC__StreamEncoderStateString[MEMORY_ERROR as usize].0
    } else {
        FLAC__stream_decoder_get_resolved_state_string(d)
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_encoder_get_verify_decoder_error_stats(
    e: *const Encoder, absolute: *mut u64, frame: *mut u32, channel: *mut u32,
    sample: *mut u32, expected: *mut i32, got: *mut i32,
) {
    let v = (*(*e).private_).verify.stats;
    if !absolute.is_null() { *absolute = v.absolute; }
    if !frame.is_null() { *frame = v.frame; }
    if !channel.is_null() { *channel = v.channel; }
    if !sample.is_null() { *sample = v.sample; }
    if !expected.is_null() { *expected = v.expected; }
    if !got.is_null() { *got = v.got; }
}

struct Signal {
    narrow: Aligned<i32>,
    wide: Option<Aligned<i64>>,
    bps: u32,
    wasted: u32,
}

impl Signal {
    fn new(n: usize, bps: u32, make_sample: impl Fn(usize) -> i64) -> Result<Self, c_int> {
        let mut mask = 0i64;
        for i in 0..n {
            mask |= make_sample(i);
            if mask & 1 != 0 { break; }
        }
        let wasted = if mask == 0 { (bps == 33) as u32 } else { mask.trailing_zeros() }.min(bps);
        let bps = bps - wasted;
        let mut narrow = Aligned::new(if bps <= 32 { n + 5 } else { 0 }, 0i32)?;
        let wide = if bps == 33 {
            let mut data = Aligned::new(n + 5, 0i64)?;
            for i in 0..n { data[i + 4] = make_sample(i); }
            Some(data)
        } else {
            for i in 0..n { narrow[i + 4] = (make_sample(i) >> wasted) as i32; }
            None
        };
        Ok(Self { narrow, wide, bps, wasted })
    }

    fn at(&self, i: usize) -> i64 {
        if let Some(w) = &self.wide { w[i + 4] } else { self.narrow[i + 4] as i64 }
    }

    fn ptr32(&self) -> *const i32 {
        unsafe { self.narrow.data.add(4) }
    }

    fn ptr64(&self) -> *const i64 {
        unsafe { self.wide.as_ref().unwrap().data.add(4) }
    }
}

struct RicePlan {
    bits: u32,
    order: u32,
    rice2: bool,
    parameters: Vec<u32>,
    raw_bits: Vec<u32>,
}

fn ilog2(n: u32) -> u32 {
    31 - n.leading_zeros()
}

fn rice_plan(s: &Protected, residual: &[i32], order: u32) -> Result<RicePlan, c_int> {
    let n = residual.len() as u32 + order;
    let mut hi = n.trailing_zeros().min(s.max_residual_partition_order);
    while n >> hi <= order {
        hi -= 1;
    }
    let lo = hi.min(s.min_residual_partition_order);
    let capacity = 1usize << hi;
    let mut sums = filled(capacity, 0u64)?;
    let escapes = s.do_escape_coding != 0;
    let mut widths = if escapes { filled(capacity, 0u32)? } else { Vec::new() };
    let mut index = 0;
    for p in 0..capacity {
        let count = ((n >> hi) - if p == 0 { order } else { 0 }) as usize;
        let mut sum = 0;
        let mut mask = 0;
        for &r in &residual[index..index + count] {
            sum += r.unsigned_abs() as u64;
            if escapes { mask |= if r < 0 { !r as u32 } else { r as u32 }; }
        }
        sums[p] = sum;
        if escapes { widths[p] = if mask == 0 { 1 } else { ilog2(mask) + 2 }; }
        index += count;
    }

    let mut best = RicePlan {
        bits: u32::MAX, order: hi, rice2: false,
        parameters: filled(capacity, 0)?, raw_bits: filled(capacity, 0)?,
    };
    let mut parameters = filled(capacity, 0u32)?;
    let mut raw_bits = filled(capacity, 0u32)?;
    let max_parameter = if s.bits_per_sample > 16 { 30 } else { 14 };
    for po in (lo..=hi).rev() {
        let parts = 1usize << po;
        let mut bits = 6u32;
        let mut previous_parameter = 0;
        let mut rice2 = false;
        for p in 0..parts {
            let count = (n >> po) - if p == 0 { order } else { 0 };
            let sum = sums[p];
            let mean = (sum.saturating_sub(1) * (0x40000 / count) as u64) >> 18;
            let parameter = (64 - mean.leading_zeros()).min(max_parameter);
            let quotient = if parameter == 0 { sum << 1 } else { sum >> (parameter - 1) };
            let mut part_bits = (4 + (1 + parameter) as u64 * count as u64 + quotient - (count >> 1) as u64)
                .min(u32::MAX as u64) as u32;
            if part_bits != u32::MAX {
                previous_parameter = parameter;
            }
            raw_bits[p] = 0;
            if escapes {
                let raw = widths[p];
                let escape_bits = 10 + raw * count;
                if raw < 32 && escape_bits <= part_bits {
                    raw_bits[p] = raw;
                    previous_parameter = 0;
                    part_bits = escape_bits;
                }
            }
            parameters[p] = previous_parameter;
            rice2 |= previous_parameter >= 15;
            bits = bits.saturating_add(part_bits);
        }
        if po == hi || bits < best.bits {
            best.bits = bits;
            best.order = po;
            best.rice2 = rice2;
            mem::swap(&mut best.parameters, &mut parameters);
            mem::swap(&mut best.raw_bits, &mut raw_bits);
        }
        if po != lo {
            for p in 0..parts / 2 {
                sums[p] = sums[p * 2] + sums[p * 2 + 1];
                if escapes { widths[p] = widths[p * 2].max(widths[p * 2 + 1]); }
            }
        }
    }
    Ok(best)
}

enum Model {
    Verbatim,
    Constant,
    Fixed { order: u32, rice: RicePlan, residual: Aligned<i32> },
    Lpc { order: u32, precision: u32, shift: c_int, qlp: [i32; 32], rice: RicePlan, residual: Aligned<i32> },
}

struct Subframe {
    signal: Signal,
    bits: u32,
    model: Model,
}

impl Subframe {
    unsafe fn write(&mut self, n: u32, bw: *mut BitWriter) -> Result<(), c_int> {
        let sig = &self.signal;
        let bps = sig.bps;
        let wasted = sig.wasted;
        fn contents(rice: &mut RicePlan) -> RiceContents {
            RiceContents {
                parameters: rice.parameters.as_mut_ptr(),
                raw_bits: rice.raw_bits.as_mut_ptr(),
                capacity_by_order: rice.order,
            }
        }
        fn entropy(rice: &RicePlan, contents: &RiceContents) -> Entropy {
            Entropy {
                kind: rice.rice2 as c_int,
                rice: PartitionedRice { order: rice.order, contents },
            }
        }
        let result = match &mut self.model {
            Model::Verbatim => {
                let data = if bps <= 32 { sig.ptr32().cast() } else { sig.ptr64().cast() };
                FLAC__subframe_add_verbatim(&Verbatim { data, data_type: (bps > 32) as c_int }, n, bps, wasted, bw)
            }
            Model::Constant => FLAC__subframe_add_constant(&Constant { value: sig.at(0) }, bps, wasted, bw),
            Model::Fixed { order, rice, residual } => {
                let c = contents(rice);
                let mut warmup = [0; 4];
                for i in 0..*order as usize { warmup[i] = sig.at(i); }
                let f = Fixed {
                    entropy: entropy(rice, &c), order: *order, warmup, residual: residual.as_ptr(),
                };
                FLAC__subframe_add_fixed(&f, n - *order, bps, wasted, bw)
            }
            Model::Lpc { order, precision, shift, qlp, rice, residual } => {
                let c = contents(rice);
                let mut warmup = [0; 32];
                for i in 0..*order as usize { warmup[i] = sig.at(i); }
                let f = Lpc {
                    entropy: entropy(rice, &c), order: *order, precision: *precision,
                    shift: *shift, coefficients: *qlp, warmup, residual: residual.as_ptr(),
                };
                FLAC__subframe_add_lpc(&f, n - *order, bps, wasted, bw)
            }
        };
        if result == 0 { Err(FRAMING_ERROR) } else { Ok(()) }
    }
}

struct Analysis {
    windows: [Option<Aligned<f32>>; 32],
    windowed: Aligned<f32>,
}

impl Analysis {
    unsafe fn new(s: &Protected) -> Result<Self, c_int> {
        let n = s.blocksize as usize;
        let mut windows = std::array::from_fn(|_| None);
        if s.max_lpc_order != 0 && n > 4 {
            for (i, a) in s.apodizations[..s.num_apodizations as usize].iter().enumerate() {
                let mut w = Aligned::new(n, 0.0)?;
                let p = w.as_mut_ptr();
                let n = n as i32;
                match a.kind {
                    0 => FLAC__window_bartlett(p, n),
                    1 => FLAC__window_bartlett_hann(p, n),
                    2 => FLAC__window_blackman(p, n),
                    3 => FLAC__window_blackman_harris_4term_92db_sidelobe(p, n),
                    4 => FLAC__window_connes(p, n),
                    5 => FLAC__window_flattop(p, n),
                    6 => FLAC__window_gauss(p, n, a.p),
                    7 => FLAC__window_hamming(p, n),
                    9 => FLAC__window_kaiser_bessel(p, n),
                    10 => FLAC__window_nuttall(p, n),
                    11 => FLAC__window_rectangle(p, n),
                    12 => FLAC__window_triangle(p, n),
                    13 | 16 => FLAC__window_tukey(p, n, a.p),
                    14 => FLAC__window_partial_tukey(p, n, a.p, f32::from_bits(a.arg), a.end),
                    15 => FLAC__window_punchout_tukey(p, n, a.p, f32::from_bits(a.arg), a.end),
                    17 => FLAC__window_welch(p, n),
                    _ => FLAC__window_hann(p, n),
                }
                windows[i] = Some(w);
            }
        }
        Ok(Self {
            windows,
            windowed: Aligned::new(if s.max_lpc_order != 0 && n > 4 { n } else { 0 }, 0.0)?,
        })
    }

    unsafe fn search_lpc(
        &mut self, s: &Protected, d: Dispatch, sig: &Signal, best: &mut u32, model: &mut Model,
    ) -> Result<(), c_int> {
        let n = s.blocksize;
        let max_order = s.max_lpc_order.min(n - 1);
        let autoc_fn = if n <= 32 { FLAC__lpc_compute_autocorrelation } else { d.autoc };
        let out = self.windowed.as_mut_ptr();
        let mut autoc = [0.0f64; 33];
        let mut root = [0.0f64; 33];
        let mut lp = [[0.0f32; 32]; 32];
        let mut errors = [0.0f64; 32];
        for (i, a) in s.apodizations[..s.num_apodizations as usize].iter().enumerate() {
            let win = self.windows[i].as_ref().unwrap().as_ptr();
            if sig.bps <= 32 {
                FLAC__lpc_window_data(sig.ptr32(), win, out, n);
            } else {
                FLAC__lpc_window_data_wide(sig.ptr64(), win, out, n);
            }
            autoc_fn(out, n, max_order + 1, autoc.as_mut_ptr());
            if a.kind == 16 {
                root[..max_order as usize].copy_from_slice(&autoc[..max_order as usize]);
            }
            Self::lpc_candidates(s, d, sig, &autoc, max_order, &mut lp, &mut errors, best, model)?;
            if a.kind != 16 {
                continue;
            }
            for depth in 2..=a.arg.min(n / 33) {
                let len = n / depth;
                let mut part = 0;
                while part < 2 * depth {
                    if part % 2 == 0 {
                        let shift = (part / 2 * n) / depth;
                        if sig.bps <= 32 {
                            FLAC__lpc_window_data_partial(sig.ptr32(), win, out, n, len / 2, shift);
                        } else {
                            FLAC__lpc_window_data_partial_wide(sig.ptr64(), win, out, n, len / 2, shift);
                        }
                        autoc_fn(out, len, max_order + 1, autoc.as_mut_ptr());
                    } else {
                        for k in 0..max_order as usize {
                            autoc[k] = root[k] - autoc[k];
                        }
                    }
                    Self::lpc_candidates(s, d, sig, &autoc, max_order, &mut lp, &mut errors, best, model)?;
                    part += if depth == 2 { 2 } else { 1 };
                }
            }
        }
        Ok(())
    }

    unsafe fn lpc_candidates(
        s: &Protected, d: Dispatch, sig: &Signal, autoc: &[f64; 33], mut max: u32,
        lp: &mut [[f32; 32]; 32], errors: &mut [f64; 32], best: &mut u32, model: &mut Model,
    ) -> Result<(), c_int> {
        if autoc[0] == 0.0 {
            return Ok(());
        }
        FLAC__lpc_compute_lp_coefficients(autoc.as_ptr(), &mut max, lp.as_mut_ptr(), errors.as_mut_ptr());
        if max == 0 {
            return Ok(());
        }
        let precision_search = s.do_qlp_coeff_prec_search != 0;
        let first = if s.do_exhaustive_model_search != 0 {
            1
        } else {
            let order = FLAC__lpc_compute_best_order(errors.as_ptr(), max, s.blocksize,
                sig.bps + if precision_search { 5 } else { s.qlp_coeff_precision });
            max = order;
            order
        };
        for order in first.max(1)..=max {
            let n = s.blocksize - order;
            if FLAC__lpc_compute_expected_bits_per_residual_sample(errors[order as usize - 1], n) >= sig.bps as f64 {
                continue;
            }
            let cap = if sig.bps <= 17 { 32 - sig.bps - ilog2(order) } else { 15 };
            let (lo, hi) = if precision_search {
                (5, cap.clamp(5, 15))
            } else {
                (s.qlp_coeff_precision, s.qlp_coeff_precision)
            };
            for precision in lo..=hi {
                let precision = precision.min(cap);
                let mut qlp = [0i32; 32];
                let mut shift = 0;
                if FLAC__lpc_quantize_coefficients(lp[order as usize - 1].as_ptr(), order, precision,
                    qlp.as_mut_ptr(), &mut shift) != 0
                {
                    continue;
                }
                let mut residual = Aligned::new(n as usize, 0i32)?;
                let q = qlp.as_ptr();
                let out = residual.as_mut_ptr();
                let o = order as usize;
                if sig.bps > 32 || FLAC__lpc_max_residual_bps(sig.bps, q, order, shift) > 32 {
                    let ok = if sig.bps <= 32 {
                        FLAC__lpc_compute_residual_from_qlp_coefficients_limit_residual(sig.ptr32().add(o), n, q, order, shift, out)
                    } else {
                        FLAC__lpc_compute_residual_from_qlp_coefficients_limit_residual_33bit(sig.ptr64().add(o), n, q, order, shift, out)
                    };
                    if ok == 0 {
                        continue;
                    }
                } else {
                    let f = if FLAC__lpc_max_prediction_before_shift_bps(sig.bps, q, order) > 32 {
                        d.residual_wide
                    } else if sig.bps <= 16 && precision <= 16 {
                        d.residual16
                    } else {
                        d.residual
                    };
                    f(sig.ptr32().add(o), n, q, order, shift, out);
                }
                let rice = rice_plan(s, &residual, order)?;
                let cost = (17 + sig.wasted + order * (precision + sig.bps)).saturating_add(rice.bits);
                if cost < *best {
                    *best = cost;
                    *model = Model::Lpc { order, precision, shift, qlp, rice, residual };
                }
            }
        }
        Ok(())
    }

    unsafe fn subframe(
        &mut self, s: &Protected, d: Dispatch, signal: Signal,
        disable_constant: bool, disable_fixed: bool, disable_verbatim: bool,
    ) -> Result<Subframe, c_int> {
        let n = s.blocksize;
        let sig = &signal;
        let overhead = 8 + sig.wasted;
        let verbatim_bits = overhead + n * sig.bps;
        let mut best = if disable_verbatim && n >= 4 { u32::MAX } else { verbatim_bits };
        let mut model = Model::Verbatim;
        if n > 4 {
            let mut estimated = [0.0f32; 5];
            let r = n - 4;
            let guess = if sig.bps < 28 {
                let f = if sig.bps + ilog2(r * 17) < 32 { d.fixed } else { d.fixed_wide };
                f(sig.ptr32().add(4), r, estimated.as_mut_ptr())
            } else if sig.bps <= 32 {
                (d.fixed_limit)(sig.ptr32().add(4), r, estimated.as_mut_ptr())
            } else {
                FLAC__fixed_compute_best_predictor_limit_residual_33bit(sig.ptr64().add(4), r, estimated.as_mut_ptr())
            };
            if !disable_constant && estimated[1] == 0.0
                && (1..n as usize).all(|i| sig.at(i) == sig.at(0))
            {
                let cost = overhead + sig.bps;
                if cost < best {
                    best = cost;
                    model = Model::Constant;
                }
            } else {
                if !disable_fixed || (s.max_lpc_order == 0 && best == u32::MAX) {
                    let (lo, hi) = if s.do_exhaustive_model_search != 0 { (0, 4) } else { (guess, guess) };
                    for order in lo..=hi.min(4).min(n - 1) {
                        if estimated[order as usize] >= sig.bps as f32 {
                            continue;
                        }
                        let mut residual = Aligned::new((n - order) as usize, 0i32)?;
                        if sig.bps + order <= 32 {
                            FLAC__fixed_compute_residual(sig.ptr32().add(order as usize), n - order, order, residual.as_mut_ptr());
                        } else if sig.bps <= 32 {
                            FLAC__fixed_compute_residual_wide(sig.ptr32().add(order as usize), n - order, order, residual.as_mut_ptr());
                        } else {
                            FLAC__fixed_compute_residual_wide_33bit(sig.ptr64().add(order as usize), n - order, order, residual.as_mut_ptr());
                        }
                        let rice = rice_plan(s, &residual, order)?;
                        let cost = (overhead + order * sig.bps).saturating_add(rice.bits);
                        if cost < best {
                            best = cost;
                            model = Model::Fixed { order, rice, residual };
                        }
                    }
                }
                if s.max_lpc_order != 0 {
                    self.search_lpc(s, d, sig, &mut best, &mut model)?;
                }
            }
        }
        if best == u32::MAX {
            best = verbatim_bits;
        }
        Ok(Subframe { signal, bits: best, model })
    }
}

pub struct FLAC__StreamEncoderThreadTask {
    settings: Protected,
    dispatch: Dispatch,
    disable_constant: bool,
    disable_fixed: bool,
    disable_verbatim: bool,
    signal: Vec<i32>,
    frame_number: u32,
    slot: usize,
    result: Option<Result<Writer, c_int>>,
}

unsafe fn encode_frame(task: &FLAC__StreamEncoderThreadTask) -> Result<Writer, c_int> {
    let s = &task.settings;
    let n = s.blocksize as usize;
    let channels = s.channels as usize;
    let signal = |ch: usize, i: usize| task.signal[ch * n + i] as i64;
    let mut independent = true;
    let mut mid_side = s.do_mid_side_stereo != 0;
    let mut assignment = 0;
    if mid_side && s.loose_mid_side_stereo != 0 {
        let (mut lr, mut ms) = (0u64, 0u64);
        for i in 1..n {
            let l = signal(0, i) - signal(0, i - 1);
            let r = signal(1, i) - signal(1, i - 1);
            lr += l.unsigned_abs() + r.unsigned_abs();
            ms += ((l + r) >> 1).unsigned_abs() + (l - r).unsigned_abs();
        }
        independent = lr < ms;
        mid_side = !independent;
        if mid_side { assignment = 3; }
    }

    let mut a = Analysis::new(s)?;
    let mut frames: [Option<Subframe>; 10] = std::array::from_fn(|_| None);
    let mut disable_constant = task.disable_constant;
    let mut all_constant = true;
    if independent {
        for (c, f) in frames[..channels].iter_mut().enumerate() {
            if s.limit_min_bitrate != 0 && all_constant && c + 1 == channels {
                disable_constant = true;
            }
            let sig = Signal::new(n, s.bits_per_sample, |i| signal(c, i))?;
            let sf = a.subframe(s, task.dispatch, sig, disable_constant, task.disable_fixed, task.disable_verbatim)?;
            all_constant &= matches!(&sf.model, Model::Constant);
            *f = Some(sf);
        }
    }
    if mid_side {
        let mid = Signal::new(n, s.bits_per_sample, |i| (signal(0, i) + signal(1, i)) >> 1)?;
        let side = Signal::new(n, s.bits_per_sample + 1, |i| signal(0, i) - signal(1, i))?;
        frames[8] = Some(a.subframe(s, task.dispatch, mid, disable_constant, task.disable_fixed, task.disable_verbatim)?);
        frames[9] = Some(a.subframe(s, task.dispatch, side, disable_constant, task.disable_fixed, task.disable_verbatim)?);
        if independent {
            let bits = |i: usize| frames[i].as_ref().unwrap().bits;
            let costs = [bits(0) + bits(1), bits(0) + bits(9), bits(1) + bits(9), bits(8) + bits(9)];
            for i in 1..4 {
                if costs[i] < costs[assignment as usize] { assignment = i as c_int; }
            }
        }
    }
    let header = FrameHeader {
        blocksize: s.blocksize, sample_rate: s.sample_rate, channels: s.channels,
        assignment, bits_per_sample: s.bits_per_sample, number_type: 0,
        number: task.frame_number as u64, crc: 0,
    };
    let w = Writer::initialized()?;
    if FLAC__frame_add_header(&header, w.0) == 0 {
        return Err(FRAMING_ERROR);
    }
    let mut write = |c: usize| frames[c].as_mut().unwrap().write(s.blocksize, w.0);
    match assignment {
        0 => for c in 0..channels { write(c)?; },
        1 => { write(0)?; write(9)?; }
        2 => { write(9)?; write(1)?; }
        _ => { write(8)?; write(9)?; }
    }
    let mut crc = 0;
    if FLAC__bitwriter_zero_pad_to_byte_boundary(w.0) == 0
        || FLAC__bitwriter_get_write_crc16(w.0, &mut crc) == 0
        || FLAC__bitwriter_write_raw_uint32(w.0, crc as u32, 16) == 0
    {
        return Err(MEMORY_ERROR);
    }
    Ok(w)
}

#[no_mangle]
pub unsafe extern "C" fn process_frame_thread_inner_(
    _: *mut Encoder, task: *mut FLAC__StreamEncoderThreadTask,
) -> c_int {
    (*task).result = Some(encode_frame(&*task));
    1
}

#[no_mangle]
pub unsafe extern "C" fn process_frame_thread_(arg: *mut c_void) -> *mut c_void {
    let e = arg.cast::<Encoder>();
    let p = (*e).private_;
    let s = (*e).protected_;
    let channels = (*s).channels as usize;
    let bytes_per_sample = (*s).bits_per_sample.div_ceil(8);
    let workers = &*ptr::addr_of!((*p).workers);
    loop {
        let mut g = workers.work.lock().unwrap();
        while g.head == g.tail && g.md5_fifo[0].is_empty() && !g.stopped {
            g = workers.available.wait(g).unwrap();
        }
        if g.stopped {
            return null_mut();
        }
        let count = g.md5_fifo[0].len();
        if count != 0 {
            let mut signals = [null(); 8];
            for (signal, fifo) in signals[..channels].iter_mut().zip(&g.md5_fifo) {
                *signal = fifo.as_ptr();
            }
            g.md5_error = FLAC__MD5Accumulate(ptr::addr_of_mut!((*p).md5), signals.as_ptr(),
                channels as u32, count as u32, bytes_per_sample) == 0;
            for fifo in &mut g.md5_fifo[..channels] {
                fifo.clear();
            }
            workers.done.notify_all();
            continue;
        }
        let head = g.head % TASK_SLOTS;
        let mut task = g.pending[head].take().unwrap();
        g.head += 1;
        drop(g);
        complete_frame(e, workers, &mut task);
    }
}

unsafe fn complete_frame(e: *mut Encoder, workers: &Workers, task: &mut FLAC__StreamEncoderThreadTask) {
    process_frame_thread_inner_(e, task);
    let mut g = workers.work.lock().unwrap();
    g.completed[task.slot] = task.result.take();
    workers.done.notify_one();
}

unsafe fn take_frame(e: *mut Encoder, assist: bool) -> Result<Writer, c_int> {
    let p = (*e).private_;
    let slot = (*p).emitted % TASK_SLOTS;
    let workers = &*ptr::addr_of!((*p).workers);
    let mut g = workers.work.lock().unwrap();
    let result = loop {
        if let Some(result) = g.completed[slot].take() { break result; }
        if assist && g.tail - g.head > (*p).num_workers {
            let head = g.head % TASK_SLOTS;
            let mut task = g.pending[head].take().unwrap();
            g.head += 1;
            drop(g);
            complete_frame(e, workers, &mut task);
            g = workers.work.lock().unwrap();
        } else {
            g = workers.done.wait(g).unwrap();
        }
    };
    drop(g);
    (*p).emitted += 1;
    result
}

unsafe fn stop_workers(p: *mut Private) {
    let workers = &*ptr::addr_of!((*p).workers);
    {
        let mut g = workers.work.lock().unwrap();
        g.stopped = true;
        workers.available.notify_all();
    }
    for i in 0..(*p).num_workers {
        pthread_join((*p).threads[i], null_mut());
    }
    (*p).num_workers = 0;
    *workers.work.lock().unwrap() = Work::new();
    (*p).submitted = 0;
    (*p).emitted = 0;
}

unsafe extern "C" fn verify_read(
    _: *const Decoder, buffer: *mut u8, bytes: *mut usize, client: *mut c_void,
) -> c_int {
    let e = client.cast::<Encoder>();
    let v = &mut (*(*e).private_).verify;
    if v.magic != 0 {
        let n = (*bytes).min(v.magic);
        ptr::copy_nonoverlapping(b"fLaC".as_ptr().add(4 - v.magic), buffer, n);
        v.magic -= n;
        *bytes = n;
        return 0;
    }
    if v.bytes == 0 {
        *bytes = 0;
        return 2;
    }
    let n = (*bytes).min(v.bytes);
    ptr::copy_nonoverlapping(v.data, buffer, n);
    v.data = v.data.add(n);
    v.bytes -= n;
    *bytes = n;
    0
}

unsafe extern "C" fn verify_write(
    _: *const Decoder, header: *const FrameHeader, buffer: *const *const i32, client: *mut c_void,
) -> c_int {
    let e = client.cast::<Encoder>();
    let s = (*e).protected_;
    let v = &mut (*(*e).private_).verify;
    if (*s).state == VERIFY_DECODER_ERROR {
        return 1;
    }
    let h = &*header;
    let n = h.blocksize as usize;
    if n == 0 || h.channels > 8 || v.fifo[0].len() < n {
        (*s).state = VERIFY_DECODER_ERROR;
        return 1;
    }
    for c in 0..h.channels as usize {
        let output = slice::from_raw_parts(*buffer.add(c), n);
        let input = &v.fifo[c][..n];
        if let Some(i) = output.iter().zip(input).position(|(a, b)| a != b) {
            v.stats = ErrorStats {
                absolute: h.number + i as u64,
                frame: (h.number / n as u64) as u32,
                channel: c as u32,
                sample: i as u32,
                expected: input[i],
                got: output[i],
            };
            (*s).state = VERIFY_MISMATCH;
            return 1;
        }
    }
    for buf in &mut v.fifo[..h.channels as usize] {
        buf.copy_within(n.., 0);
        buf.truncate(buf.len() - n);
    }
    0
}

unsafe extern "C" fn verify_metadata(_: *const Decoder, _: *const FLAC__StreamMetadata, _: *mut c_void) {}

unsafe extern "C" fn verify_error(_: *const Decoder, _: c_int, client: *mut c_void) {
    (*(*client.cast::<Encoder>()).protected_).state = VERIFY_DECODER_ERROR;
}

unsafe fn write_packet(e: *mut Encoder, buffer: *const u8, bytes: usize, samples: u32) -> bool {
    let s = (*e).protected_;
    let p = (*e).private_;
    let mut offset = 0u64;
    if samples == 0 {
        if let Some(tell) = (*p).tell {
            if tell(e, &mut offset, (*p).client) == 1 {
                (*s).state = CLIENT_ERROR;
                return false;
            }
        }
        match *buffer & 0x7f {
            0 => (*s).streaminfo_offset = offset,
            3 if (*s).seektable_offset == 0 => (*s).seektable_offset = offset,
            _ => {}
        }
    }
    let table = (*p).seektable;
    if !table.is_null() && (*s).audio_offset > 0 {
        let first = (*p).samples_written;
        let last = first + (*s).blocksize as u64 - 1;
        for i in (*p).first_seekpoint..(*table).num_points {
            let point = (*table).points.add(i as usize);
            let sample = (*point).sample_number;
            if sample > last {
                break;
            }
            if sample >= first {
                if offset == 0 {
                    if let Some(tell) = (*p).tell {
                        if tell(e, &mut offset, (*p).client) == 1 {
                            (*s).state = CLIENT_ERROR;
                            return false;
                        }
                    }
                }
                (*point).sample_number = first;
                (*point).stream_offset = offset.wrapping_sub((*s).audio_offset);
                (*point).frame_samples = (*s).blocksize;
            }
            (*p).first_seekpoint += 1;
        }
    }
    let status = (*p).write.unwrap()(e, buffer, bytes, samples, (*p).current_frame, (*p).client);
    if status != 0 {
        (*s).state = CLIENT_ERROR;
        return false;
    }
    (*p).bytes_written = (*p).bytes_written.wrapping_add(bytes as u64);
    (*p).samples_written = (*p).samples_written.wrapping_add(samples as u64);
    (*p).frames_written = (*p).frames_written.max((*p).current_frame.wrapping_add(1));
    true
}

unsafe fn emit(e: *mut Encoder, bw: *mut BitWriter, samples: u32, magic: bool, last: bool) -> bool {
    let s = (*e).protected_;
    let p = (*e).private_;
    let mut buffer = null();
    let mut bytes = 0;
    if FLAC__bitwriter_get_buffer(bw, &mut buffer, &mut bytes) == 0 {
        (*s).state = MEMORY_ERROR;
        return false;
    }
    let mut ok = true;
    if (*s).verify != 0 {
        if magic {
            (*p).verify.magic = 4;
        } else {
            (*p).verify.data = buffer;
            (*p).verify.bytes = bytes;
            let d = (*p).verify.decoder;
            ok = FLAC__stream_decoder_process_single(d) != 0
                && (last || FLAC__stream_decoder_get_state(d) != 4)
                && (*s).state != VERIFY_DECODER_ERROR
                && (*s).state != VERIFY_MISMATCH;
            (*p).verify.data = null();
            (*p).verify.bytes = 0;
            if !ok && (*s).state != VERIFY_MISMATCH {
                (*s).state = VERIFY_DECODER_ERROR;
            }
        }
    }
    if ok {
        ok = write_packet(e, buffer, bytes, samples);
    }
    FLAC__bitwriter_release_buffer(bw);
    FLAC__bitwriter_clear(bw);
    if ok && samples != 0 {
        let si = &mut (*p).streaminfo.data.stream_info;
        si.min_framesize = si.min_framesize.min(bytes as u32);
        si.max_framesize = si.max_framesize.max(bytes as u32);
    }
    ok
}

unsafe fn emit_metadata(e: *mut Encoder, m: *const FLAC__StreamMetadata) -> bool {
    let bw = (*(*e).private_).header_writer.0;
    if FLAC__add_metadata_block(m, bw, 1) == 0 {
        (*(*e).protected_).state = FRAMING_ERROR;
        return false;
    }
    emit(e, bw, 0, false, false)
}

unsafe fn validate_settings(s: &mut Protected) -> c_int {
    if !(1..=8).contains(&s.channels) {
        return 4;
    }
    if s.channels != 2 {
        s.do_mid_side_stereo = 0;
    }
    if s.do_mid_side_stereo == 0 {
        s.loose_mid_side_stereo = 0;
    }
    if !(4..=32).contains(&s.bits_per_sample) {
        return 5;
    }
    if FLAC__format_sample_rate_is_valid(s.sample_rate) == 0 {
        return 6;
    }
    if s.blocksize == 0 {
        s.blocksize = if s.max_lpc_order == 0 { 1152 } else { 4096 };
    }
    if !(16..=65535).contains(&s.blocksize) {
        return 7;
    }
    if s.max_lpc_order > 32 {
        return 8;
    }
    if s.blocksize < s.max_lpc_order {
        return 10;
    }
    if s.qlp_coeff_precision == 0 {
        s.qlp_coeff_precision = match s.bits_per_sample {
            4..=15 => (2 + s.bits_per_sample / 2).max(5),
            16 => match s.blocksize {
                0..=192 => 7, 193..=384 => 8, 385..=576 => 9,
                577..=1152 => 10, 1153..=2304 => 11, 2305..=4608 => 12, _ => 13,
            },
            _ => match s.blocksize { 0..=384 => 13, 385..=1152 => 14, _ => 15 },
        };
    } else if !(5..=15).contains(&s.qlp_coeff_precision) {
        return 9;
    }
    if s.streamable_subset != 0
        && (FLAC__format_blocksize_is_subset(s.blocksize, s.sample_rate) == 0
            || FLAC__format_sample_rate_is_subset(s.sample_rate) == 0
            || !matches!(s.bits_per_sample, 8 | 12 | 16 | 20 | 24 | 32)
            || s.max_residual_partition_order > 8
            || (s.sample_rate <= 48000 && (s.blocksize > 4608 || s.max_lpc_order > 12)))
    {
        return 11;
    }
    s.max_residual_partition_order = s.max_residual_partition_order.min(15);
    s.min_residual_partition_order = s.min_residual_partition_order.min(s.max_residual_partition_order);
    0
}

unsafe fn validate_metadata(s: *const Protected) -> Option<(*mut SeekTable, bool)> {
    let mut table: *mut SeekTable = null_mut();
    let mut comment = false;
    let mut icons = [false; 2];
    for i in 0..(*s).num_metadata_blocks as usize {
        if (*s).metadata.is_null() { return None; }
        let m = *(*s).metadata.add(i);
        if m.is_null() { return None; }
        match (*m).kind {
            0 => return None,
            3 => {
                let t = ptr::addr_of_mut!((*m).data.seek_table);
                if !table.is_null() || FLAC__format_seektable_is_legal(t) == 0 {
                    return None;
                }
                table = t;
            }
            4 => {
                if comment { return None; }
                comment = true;
            }
            5 => {
                let cue = ptr::addr_of!((*m).data.cue_sheet);
                if FLAC__format_cuesheet_is_legal(cue, (*cue).is_cd, null_mut()) == 0 {
                    return None;
                }
            }
            6 => {
                let pic = &(*m).data.picture;
                if FLAC__format_picture_is_legal(pic, null_mut()) == 0 {
                    return None;
                }
                if pic.kind == 1 || pic.kind == 2 {
                    let icon = &mut icons[pic.kind as usize - 1];
                    if *icon { return None; }
                    *icon = true;
                    if pic.kind == 1 && (pic.width != 32 || pic.height != 32 || pic.mime_type.is_null()
                        || !matches!(CStr::from_ptr(pic.mime_type).to_bytes(), b"image/png" | b"-->"))
                    {
                        return None;
                    }
                }
            }
            _ => {}
        }
    }
    Some((table, comment))
}

unsafe fn init_stream(
    e: *mut Encoder, write: WriteCallback, seek: SeekCallback, tell: TellCallback,
    metadata: MetadataCallback, client: *mut c_void, ogg: bool,
) -> c_int {
    let s = (*e).protected_;
    let p = (*e).private_;
    if (*s).state != UNINITIALIZED {
        return 13;
    }
    if ogg {
        return 2;
    }
    if write.is_none() || (seek.is_some() && tell.is_none()) {
        return 3;
    }
    let status = validate_settings(&mut *s);
    if status != 0 {
        return status;
    }
    let Some((table, has_comment)) = validate_metadata(s) else {
        return 12;
    };
    (*p).seektable = table;
    (*p).dispatch = Dispatch::select((*s).max_lpc_order, (*p).disable_instruction);
    (*p).write = write;
    (*p).seek = seek;
    (*p).tell = tell;
    (*p).metadata = metadata;
    (*p).client = client;
    (*p).current_frame = 0;
    (*p).input_samples = 0;
    (*p).first_seekpoint = 0;
    (*p).samples_written = 0;
    (*s).streaminfo_offset = 0;
    (*s).seektable_offset = 0;
    (*s).audio_offset = 0;
    (*s).state = OK;
    let stride = (*s).blocksize as usize + 1;
    let channels = (*s).channels as usize;
    match filled(stride * channels, 0i32) {
        Ok(input) => (*p).input = input,
        Err(state) => { (*s).state = state; return 1; }
    }
    if (*s).num_threads > 1 && (*s).do_md5 != 0 {
        let task_count = 2 * (*s).num_threads as usize + 2;
        let workers = &*ptr::addr_of!((*p).workers);
        let mut work = workers.work.lock().unwrap();
        for fifo in &mut work.md5_fifo[..channels] {
            if fifo.try_reserve_exact(stride * (task_count + 2)).is_err() {
                (*s).state = MEMORY_ERROR;
                return 1;
            }
        }
    }
    let bw = (*p).header_writer.0;
    if FLAC__bitwriter_init(bw) == 0 {
        (*s).state = MEMORY_ERROR;
        return 1;
    }

    if (*s).verify != 0 {
        let v = &mut (*p).verify;
        let task_count = if (*s).num_threads > 1 { 2 * (*s).num_threads as usize + 2 } else { 1 };
        for channel in &mut v.fifo[..channels] {
            if channel.try_reserve_exact(stride * task_count).is_err() {
                (*s).state = MEMORY_ERROR;
                return 1;
            }
        }
        if v.decoder.is_null() {
            v.decoder = FLAC__stream_decoder_new();
        }
        if v.decoder.is_null() || FLAC__stream_decoder_init_stream(
            v.decoder, Some(verify_read), None, None, None, None,
            Some(verify_write), Some(verify_metadata), Some(verify_error), e.cast(),
        ) != 0
        {
            (*s).state = VERIFY_DECODER_ERROR;
            return 1;
        }
    }
    (*p).verify.stats = ErrorStats::default();

    if FLAC__bitwriter_write_raw_uint32(bw, u32::from_be_bytes(*b"fLaC"), 32) == 0 {
        (*s).state = FRAMING_ERROR;
        return 1;
    }
    if !emit(e, bw, 0, true, false) {
        return 1;
    }

    (*p).streaminfo = FLAC__StreamMetadata {
        kind: 0,
        is_last: 0,
        length: 34,
        data: MetadataData {
            stream_info: StreamInfo {
                min_blocksize: (*s).blocksize,
                max_blocksize: (*s).blocksize,
                min_framesize: 0,
                max_framesize: 0,
                sample_rate: (*s).sample_rate,
                channels: (*s).channels,
                bits_per_sample: (*s).bits_per_sample,
                total_samples: (*s).total_samples_estimate,
                md5sum: [0; 16],
            },
        },
    };
    if (*s).do_md5 != 0 {
        FLAC__MD5Init(ptr::addr_of_mut!((*p).md5));
        (*p).md5_initialized = true;
    }
    if !emit_metadata(e, ptr::addr_of!((*p).streaminfo)) {
        return 1;
    }
    (*p).streaminfo.data.stream_info.min_framesize = 0xff_ffff;
    (*p).streaminfo.data.stream_info.total_samples = 0;
    if !has_comment {
        let comment = FLAC__StreamMetadata {
            kind: 4,
            is_last: ((*s).num_metadata_blocks == 0) as c_int,
            length: 8,
            data: MetadataData {
                comment: VorbisComment {
                    vendor_string: VorbisEntry { length: 0, entry: null_mut() },
                    num_comments: 0,
                    comments: null_mut(),
                },
            },
        };
        if !emit_metadata(e, &comment) {
            return 1;
        }
    }
    for i in 0..(*s).num_metadata_blocks {
        let m = *(*s).metadata.add(i as usize);
        (*m).is_last = (i + 1 == (*s).num_metadata_blocks) as c_int;
        if !emit_metadata(e, m) {
            return 1;
        }
    }
    if let Some(tell) = (*p).tell {
        if tell(e, ptr::addr_of_mut!((*s).audio_offset), client) == 1 {
            (*s).state = CLIENT_ERROR;
            return 1;
        }
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_encoder_init_stream(
    e: *mut Encoder, write: WriteCallback, seek: SeekCallback, tell: TellCallback,
    metadata: MetadataCallback, client: *mut c_void,
) -> c_int {
    init_stream(e, write, seek, tell, metadata, client, false)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_encoder_init_ogg_stream(
    e: *mut Encoder, _: ReadCallback, write: WriteCallback, seek: SeekCallback, tell: TellCallback,
    metadata: MetadataCallback, client: *mut c_void,
) -> c_int {
    init_stream(e, write, seek, tell, metadata, client, true)
}

unsafe extern "C" fn file_seek(e: *const Encoder, offset: u64, _: *mut c_void) -> c_int {
    (fseeko((*(*e).private_).file, offset as i64, 0) < 0) as c_int
}

unsafe extern "C" fn file_tell(e: *const Encoder, offset: *mut u64, _: *mut c_void) -> c_int {
    let position = ftello((*(*e).private_).file);
    if position < 0 { return 1; }
    *offset = position as u64;
    0
}

unsafe extern "C" fn file_write(
    e: *const Encoder, buffer: *const u8, bytes: usize, samples: u32, _: u32, _: *mut c_void,
) -> c_int {
    let p = (*e).private_;
    if fwrite(buffer.cast(), 1, bytes, (*p).file) != bytes {
        return 1;
    }
    if samples != 0 {
        if let Some(callback) = (*p).progress {
            callback(e, (*p).bytes_written.wrapping_add(bytes as u64),
                (*p).samples_written.wrapping_add(samples as u64),
                (*p).frames_written.wrapping_add(1), (*p).total_frames_estimate, (*p).client);
        }
    }
    0
}

unsafe fn init_FILE(
    e: *mut Encoder, file: *mut File, progress: ProgressCallback, client: *mut c_void, ogg: bool,
) -> c_int {
    let s = (*e).protected_;
    let p = (*e).private_;
    if (*s).state != UNINITIALIZED {
        return 13;
    }
    if file.is_null() {
        (*s).state = IO_ERROR;
        return 1;
    }
    (*p).file = file;
    (*p).progress = progress;
    (*p).bytes_written = 0;
    (*p).samples_written = 0;
    (*p).frames_written = 0;
    let (seek, tell): (SeekCallback, TellCallback) =
        if file == stdout { (None, None) } else { (Some(file_seek), Some(file_tell)) };
    let result = init_stream(e, Some(file_write), seek, tell, None, client, ogg);
    if result == 0 {
        (*p).total_frames_estimate = (*s).total_samples_estimate.div_ceil((*s).blocksize as u64) as u32;
    }
    result
}

unsafe fn init_file(
    e: *mut Encoder, name: *const c_char, progress: ProgressCallback, client: *mut c_void, ogg: bool,
) -> c_int {
    if (*(*e).protected_).state != UNINITIALIZED {
        return 13;
    }
    let file = if name.is_null() { stdout } else { fopen(name, c"w+b".as_ptr()) };
    init_FILE(e, file, progress, client, ogg)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_encoder_init_FILE(
    e: *mut Encoder, file: *mut File, progress: ProgressCallback, client: *mut c_void,
) -> c_int {
    init_FILE(e, file, progress, client, false)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_encoder_init_ogg_FILE(
    e: *mut Encoder, file: *mut File, progress: ProgressCallback, client: *mut c_void,
) -> c_int {
    init_FILE(e, file, progress, client, true)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_encoder_init_file(
    e: *mut Encoder, name: *const c_char, progress: ProgressCallback, client: *mut c_void,
) -> c_int {
    init_file(e, name, progress, client, false)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_encoder_init_ogg_file(
    e: *mut Encoder, name: *const c_char, progress: ProgressCallback, client: *mut c_void,
) -> c_int {
    init_file(e, name, progress, client, true)
}

unsafe fn emit_queued(e: *mut Encoder, assist: bool) -> bool {
    let s = (*e).protected_;
    match take_frame(e, assist) {
        Ok(writer) => emit(e, writer.0, (*s).blocksize, false, false),
        Err(state) => { (*s).state = state; false }
    }
}

unsafe fn process_frame(e: *mut Encoder, n: usize, last: bool) -> bool {
    let s = (*e).protected_;
    let p = (*e).private_;
    let channels = (*s).channels as usize;
    let stride = (*p).input.len() / channels;
    let threaded = (*s).num_threads > 1 && !last;
    if threaded {
        if (*p).num_workers < (*s).num_threads as usize - 1 {
            let i = (*p).num_workers;
            if pthread_create(ptr::addr_of_mut!((*p).threads[i]), null(), process_frame_thread_, e.cast()) != 0 {
                (*s).state = MEMORY_ERROR;
                return false;
            }
            (*p).num_workers += 1;
        } else if (*p).submitted - (*p).emitted == 2 * (*s).num_threads as usize + 1
            && !emit_queued(e, true)
        {
            return false;
        }
    }
    let input = (*p).input.as_ptr();
    if (*s).do_md5 != 0 && !threaded {
        let mut signals = [null(); 8];
        for (c, sig) in signals[..channels].iter_mut().enumerate() {
            *sig = input.add(c * stride);
        }
        if FLAC__MD5Accumulate(ptr::addr_of_mut!((*p).md5), signals.as_ptr(),
            channels as u32, n as u32, (*s).bits_per_sample.div_ceil(8)) == 0
        {
            (*s).state = MEMORY_ERROR;
            return false;
        }
    }
    let mut samples = Vec::new();
    if samples.try_reserve_exact(n * channels).is_err() {
        (*s).state = MEMORY_ERROR;
        return false;
    }
    for c in 0..channels {
        samples.extend_from_slice(slice::from_raw_parts(input.add(c * stride), n));
    }
    let task = FLAC__StreamEncoderThreadTask {
        settings: *s,
        dispatch: (*p).dispatch,
        disable_constant: (*p).disable_constant != 0,
        disable_fixed: (*p).disable_fixed != 0,
        disable_verbatim: (*p).disable_verbatim != 0,
        signal: samples,
        frame_number: (*p).current_frame,
        slot: (*p).submitted % TASK_SLOTS,
        result: None,
    };
    if threaded {
        let workers = &*ptr::addr_of!((*p).workers);
        let mut g = workers.work.lock().unwrap();
        if (*s).do_md5 != 0 {
            while !g.md5_error && n > g.md5_fifo[0].capacity() - g.md5_fifo[0].len() {
                g = workers.done.wait(g).unwrap();
            }
            if g.md5_error {
                (*s).state = MEMORY_ERROR;
                return false;
            }
            for (c, fifo) in g.md5_fifo[..channels].iter_mut().enumerate() {
                fifo.extend_from_slice(&task.signal[c * n..(c + 1) * n]);
            }
        }
        let slot = task.slot;
        g.pending[slot] = Some(task);
        g.tail += 1;
        (*p).submitted += 1;
        workers.available.notify_one();
    } else {
        match encode_frame(&task) {
            Ok(w) => if !emit(e, w.0, n as u32, false, last) { return false; },
            Err(state) => { (*s).state = state; return false; }
        }
    }
    (*p).input_samples = 0;
    (*p).current_frame = (*p).current_frame.wrapping_add(1);
    let si = &mut (*p).streaminfo.data.stream_info;
    si.total_samples = si.total_samples.wrapping_add(n as u64);
    true
}

unsafe fn process(
    e: *mut Encoder, planar: *const *const i32, interleaved: *const i32, n: usize, is_planar: bool,
) -> c_int {
    let s = (*e).protected_;
    let p = (*e).private_;
    if (*s).state != OK {
        return 0;
    }
    let channels = (*s).channels as usize;
    if is_planar {
        if planar.is_null() { return 0; }
        for c in 0..channels {
            if (*planar.add(c)).is_null() { return 0; }
        }
    } else if n != 0 && interleaved.is_null() {
        return 0;
    }
    let block = (*s).blocksize as usize;
    let stride = block + 1;
    let min = i32::MIN >> (32 - (*s).bits_per_sample);
    let max = i32::MAX >> (32 - (*s).bits_per_sample);
    let mut done = 0;
    while done < n {
        let start = (*p).input_samples;
        let count = (n - done).min(stride - start);
        if (*s).verify != 0 {
            for fifo in &mut (&mut (*p).verify.fifo)[..channels] {
                if fifo.try_reserve(count).is_err() {
                    (*s).state = MEMORY_ERROR;
                    return 0;
                }
            }
        }
        let input = (*p).input.as_mut_ptr();
        for c in 0..channels {
            for i in 0..count {
                let value = if is_planar {
                    *(*planar.add(c)).add(done + i)
                } else {
                    *interleaved.add((done + i) * channels + c)
                };
                if value < min || value > max {
                    (*s).state = CLIENT_ERROR;
                    return 0;
                }
                *input.add(c * stride + start + i) = value;
                if (*s).verify != 0 {
                    (*p).verify.fifo[c].push(value);
                }
            }
        }
        (*p).input_samples += count;
        done += count;
        if (*p).input_samples > block {
            if !process_frame(e, block, false) {
                return 0;
            }
            let input = (*p).input.as_mut_ptr();
            for c in 0..channels {
                *input.add(c * stride) = *input.add(c * stride + block);
            }
            (*p).input_samples = 1;
        }
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_encoder_process(
    e: *mut Encoder, buffer: *const *const i32, n: u32,
) -> c_int {
    process(e, buffer, null(), n as usize, true)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_encoder_process_interleaved(
    e: *mut Encoder, buffer: *const i32, n: u32,
) -> c_int {
    process(e, null(), buffer, n as usize, false)
}

unsafe fn patch_seek(e: *mut Encoder, offset: u64) -> bool {
    let p = (*e).private_;
    let status = (*p).seek.unwrap()(e, offset, (*p).client);
    if status == 1 {
        (*(*e).protected_).state = CLIENT_ERROR;
    }
    status == 0
}

unsafe fn patch_write(e: *mut Encoder, data: &[u8]) -> bool {
    let p = (*e).private_;
    if (*p).write.unwrap()(e, data.as_ptr(), data.len(), 0, 0, (*p).client) != 0 {
        (*(*e).protected_).state = CLIENT_ERROR;
        false
    } else {
        true
    }
}

unsafe fn update_metadata(e: *mut Encoder) {
    let s = (*e).protected_;
    let p = (*e).private_;
    let offset = (*s).streaminfo_offset;
    let si = (*p).streaminfo.data.stream_info;
    if !patch_seek(e, offset.wrapping_add(22)) || !patch_write(e, &si.md5sum) {
        return;
    }
    let samples = if si.total_samples > 1 << 36 { 0 } else { si.total_samples & MAX_SAMPLES };
    let value = ((si.bits_per_sample as u64 - 1) << 36) | samples;
    if !patch_seek(e, offset.wrapping_add(17)) || !patch_write(e, &value.to_be_bytes()[3..]) {
        return;
    }
    let mut frames = [0; 6];
    frames[..3].copy_from_slice(&si.min_framesize.to_be_bytes()[1..]);
    frames[3..].copy_from_slice(&si.max_framesize.to_be_bytes()[1..]);
    if !patch_seek(e, offset.wrapping_add(8)) || !patch_write(e, &frames) {
        return;
    }
    let table = (*p).seektable;
    if !table.is_null() && (*table).num_points > 0 && (*s).seektable_offset > 0 {
        for i in 0..(*table).num_points as usize {
            let point = &mut *(*table).points.add(i);
            if point.sample_number > si.total_samples {
                point.sample_number = u64::MAX;
            }
        }
        FLAC__format_seektable_sort(table);
        if !patch_seek(e, (*s).seektable_offset.wrapping_add(4)) {
            return;
        }
        for i in 0..(*table).num_points as usize {
            let point = &*(*table).points.add(i);
            let mut data = [0; 18];
            data[..8].copy_from_slice(&point.sample_number.to_be_bytes());
            data[8..16].copy_from_slice(&point.stream_offset.to_be_bytes());
            data[16..].copy_from_slice(&(point.frame_samples as u16).to_be_bytes());
            if !patch_write(e, &data) { return; }
        }
    }
}

unsafe fn close_file(p: *mut Private) {
    if !(*p).file.is_null() {
        if (*p).file != stdout {
            fclose((*p).file);
        }
        (*p).file = null_mut();
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_encoder_finish(e: *mut Encoder) -> c_int {
    if e.is_null() {
        return 0;
    }
    let s = (*e).protected_;
    let p = (*e).private_;
    if (*s).state == UNINITIALIZED {
        clear_metadata(s);
        close_file(p);
        return 1;
    }
    let mut error = false;
    if (*s).state == OK && !(*p).deleting {
        let mut ok = true;
        while (*p).emitted != (*p).submitted {
            if ok {
                ok = emit_queued(e, false);
            } else {
                let _ = take_frame(e, false);
            }
        }
        if (*s).num_threads > 1 && (*s).do_md5 != 0 {
            let workers = &*ptr::addr_of!((*p).workers);
            let mut g = workers.work.lock().unwrap();
            while !g.md5_fifo[0].is_empty() {
                g = workers.done.wait(g).unwrap();
            }
            if g.md5_error {
                (*s).state = MEMORY_ERROR;
                error = true;
                ok = false;
            }
        }
        let left = (*p).input_samples;
        if ok && left != 0 {
            (*s).blocksize = left as u32;
            if !process_frame(e, left, true) {
                error = true;
            }
        }
    }
    stop_workers(p);
    if (*p).md5_initialized {
        FLAC__MD5Final((*p).streaminfo.data.stream_info.md5sum.as_mut_ptr(), ptr::addr_of_mut!((*p).md5));
        (*p).md5_initialized = false;
    }
    if !(*p).deleting {
        if (*s).state == OK {
            if (*p).seek.is_some() {
                update_metadata(e);
                error |= (*s).state != OK;
            }
            if let Some(callback) = (*p).metadata {
                callback(e, ptr::addr_of!((*p).streaminfo), (*p).client);
            }
        }
        let decoder = (*p).verify.decoder;
        if (*s).verify != 0 && !decoder.is_null() && FLAC__stream_decoder_finish(decoder) == 0 {
            if !error {
                (*s).state = VERIFY_MISMATCH;
            }
            error = true;
        }
    }
    close_file(p);
    clear_metadata(s);
    (*p).input = Vec::new();
    (*p).verify.fifo = std::array::from_fn(|_| Vec::new());
    (*p).verify.data = null();
    (*p).verify.bytes = 0;
    (*p).verify.magic = 0;
    (*p).seektable = null_mut();
    (*p).disable_instruction &= 32;
    (*p).disable_constant = 0;
    (*p).disable_fixed = 0;
    (*p).disable_verbatim = 0;
    (*p).write = None;
    (*p).seek = None;
    (*p).tell = None;
    (*p).metadata = None;
    (*p).progress = None;
    (*p).client = null_mut();

    // Keep the writer object reusable even when initialization or a callback failed.
    let old = (*p).header_writer.0;
    FLAC__bitwriter_free_for_reuse(old);

    let state = (*s).state;
    let offsets = ((*s).streaminfo_offset, (*s).seektable_offset, (*s).audio_offset);
    *s = Protected::defaults(state);
    ((*s).streaminfo_offset, (*s).seektable_offset, (*s).audio_offset) = offsets;
    if !error {
        (*s).state = UNINITIALIZED;
    }
    (!error) as c_int
}

extern "C" {
    #[link_name = "FLAC__bitwriter_free"]
    fn FLAC__bitwriter_free_for_reuse(bw: *mut BitWriter);
}
