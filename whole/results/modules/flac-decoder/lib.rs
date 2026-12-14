#![allow(non_snake_case, non_camel_case_types)]

use std::ffi::{c_char, c_int, c_long, c_void};
use std::fs::File;
use std::mem::{self, ManuallyDrop};
use std::os::fd::FromRawFd;
use std::ptr::{self, null_mut};

const SEARCH_METADATA: c_int = 0;
const READ_METADATA: c_int = 1;
const SEARCH_FRAME: c_int = 2;
const READ_FRAME: c_int = 3;
const END_STREAM: c_int = 4;
const OGG_ERROR: c_int = 5;
const SEEK_ERROR: c_int = 6;
const ABORTED: c_int = 7;
const MEMORY_ERROR: c_int = 8;
const UNINITIALIZED: c_int = 9;
const END_LINK: c_int = 10;

#[no_mangle]
pub static mut FLAC_API_SUPPORTS_OGG_FLAC: c_int = 0;

#[repr(transparent)]
pub struct StatusString(pub *const c_char);
unsafe impl Sync for StatusString {}

macro_rules! strings {
    ($name:ident, $n:literal, $prefix:literal, $($suffix:literal),+ $(,)?) => {
        #[no_mangle]
        #[link_section = ".data"]
        pub static $name: [StatusString; $n] = [
            $(StatusString(concat!("FLAC__STREAM_DECODER_", $prefix, $suffix, "\0").as_ptr().cast())),+
        ];
    };
}
strings!(FLAC__StreamDecoderStateString, 11, "",
    "SEARCH_FOR_METADATA", "READ_METADATA", "SEARCH_FOR_FRAME_SYNC", "READ_FRAME",
    "END_OF_STREAM", "OGG_ERROR", "SEEK_ERROR", "ABORTED", "MEMORY_ALLOCATION_ERROR",
    "UNINITIALIZED", "END_OF_LINK");
strings!(FLAC__StreamDecoderInitStatusString, 6, "INIT_STATUS_",
    "OK", "UNSUPPORTED_CONTAINER", "INVALID_CALLBACKS", "MEMORY_ALLOCATION_ERROR",
    "ERROR_OPENING_FILE", "ALREADY_INITIALIZED");
strings!(FLAC__StreamDecoderReadStatusString, 4, "READ_STATUS_",
    "CONTINUE", "END_OF_STREAM", "ABORT", "END_OF_LINK");
strings!(FLAC__StreamDecoderSeekStatusString, 3, "SEEK_STATUS_", "OK", "ERROR", "UNSUPPORTED");
strings!(FLAC__StreamDecoderTellStatusString, 3, "TELL_STATUS_", "OK", "ERROR", "UNSUPPORTED");
strings!(FLAC__StreamDecoderLengthStatusString, 3, "LENGTH_STATUS_", "OK", "ERROR", "UNSUPPORTED");
strings!(FLAC__StreamDecoderWriteStatusString, 2, "WRITE_STATUS_", "CONTINUE", "ABORT");
strings!(FLAC__StreamDecoderErrorStatusString, 7, "ERROR_STATUS_",
    "LOST_SYNC", "BAD_HEADER", "FRAME_CRC_MISMATCH", "UNPARSEABLE_STREAM",
    "BAD_METADATA", "OUT_OF_BOUNDS", "MISSING_FRAME");

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RiceContents {
    pub parameters: *mut u32,
    pub raw_bits: *mut u32,
    pub capacity_by_order: u32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PartitionedRice {
    pub order: u32,
    pub contents: *const RiceContents,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Entropy {
    pub type_: c_int,
    pub partitioned_rice: PartitionedRice,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Fixed {
    pub entropy_coding_method: Entropy,
    pub order: u32,
    pub warmup: [i64; 4],
    pub residual: *const i32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Lpc {
    pub entropy_coding_method: Entropy,
    pub order: u32,
    pub qlp_coeff_precision: u32,
    pub quantization_level: c_int,
    pub qlp_coeff: [i32; 32],
    pub warmup: [i64; 32],
    pub residual: *const i32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub union VerbatimData {
    pub int32: *const i32,
    pub int64: *const i64,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Verbatim {
    pub data: VerbatimData,
    pub data_type: c_int,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Constant {
    pub value: i64,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub union SubframeData {
    pub constant: Constant,
    pub verbatim: Verbatim,
    pub fixed: Fixed,
    pub lpc: Lpc,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Subframe {
    pub type_: c_int,
    pub data: SubframeData,
    pub wasted_bits: u32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub union FrameNumber {
    pub frame_number: u32,
    pub sample_number: u64,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FrameHeader {
    pub blocksize: u32,
    pub sample_rate: u32,
    pub channels: u32,
    pub channel_assignment: c_int,
    pub bits_per_sample: u32,
    pub number_type: c_int,
    pub number: FrameNumber,
    pub crc: u8,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FrameFooter {
    pub crc: u16,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__Frame {
    pub header: FrameHeader,
    pub subframes: [Subframe; 8],
    pub footer: FrameFooter,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct StreamInfo {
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
pub struct Application {
    pub id: [u8; 4],
    pub data: *mut u8,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SeekPoint {
    pub sample_number: u64,
    pub stream_offset: u64,
    pub frame_samples: u32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SeekTable {
    pub num_points: u32,
    pub points: *mut SeekPoint,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CommentEntry {
    pub length: u32,
    pub entry: *mut u8,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct VorbisComment {
    pub vendor_string: CommentEntry,
    pub num_comments: u32,
    pub comments: *mut CommentEntry,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CueIndex {
    pub offset: u64,
    pub number: u8,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CueTrack {
    pub offset: u64,
    pub number: u8,
    pub isrc: [c_char; 13],
    pub flags: u8,
    pub num_indices: u8,
    pub indices: *mut CueIndex,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CueSheet {
    pub media_catalog_number: [c_char; 129],
    pub lead_in: u64,
    pub is_cd: c_int,
    pub num_tracks: u32,
    pub tracks: *mut CueTrack,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Picture {
    pub type_: c_int,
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
pub union MetadataData {
    pub stream_info: StreamInfo,
    pub padding: c_int,
    pub application: Application,
    pub seek_table: SeekTable,
    pub vorbis_comment: VorbisComment,
    pub cue_sheet: CueSheet,
    pub picture: Picture,
    pub unknown: *mut u8,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__StreamMetadata {
    pub type_: c_int,
    pub is_last: c_int,
    pub length: u32,
    pub data: MetadataData,
}

#[repr(C)]
pub struct FLAC__StreamDecoderProtected {
    pub state: c_int,
    pub initstate: c_int,
    pub channels: u32,
    pub channel_assignment: c_int,
    pub bits_per_sample: u32,
    pub sample_rate: u32,
    pub blocksize: u32,
    pub md5_checking: c_int,
}
#[repr(C)]
pub struct FLAC__StreamDecoder {
    pub protected_: *mut FLAC__StreamDecoderProtected,
    pub private_: *mut FLAC__StreamDecoderPrivate,
}
type D = FLAC__StreamDecoder;
type F = c_void;
type Client = *mut c_void;
pub type Read = Option<unsafe extern "C" fn(*const D, *mut u8, *mut usize, Client) -> c_int>;
pub type Seek = Option<unsafe extern "C" fn(*const D, u64, Client) -> c_int>;
pub type Tell = Option<unsafe extern "C" fn(*const D, *mut u64, Client) -> c_int>;
pub type Length = Tell;
pub type Eof = Option<unsafe extern "C" fn(*const D, Client) -> c_int>;
pub type Write = Option<unsafe extern "C" fn(*const D, *const FLAC__Frame, *const *const i32, Client) -> c_int>;
pub type Metadata = Option<unsafe extern "C" fn(*const D, *const FLAC__StreamMetadata, Client)>;
pub type Error = Option<unsafe extern "C" fn(*const D, c_int, Client)>;
type RiceRead = unsafe extern "C" fn(*mut BitReader, *mut i32, u32, u32) -> c_int;

#[repr(C)]
struct BitReader {
    _opaque: [u8; 0],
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
    type_: c_int,
    x86: [c_int; 13],
}
#[repr(C)]
pub struct FLAC__StreamDecoderPrivate {
    is_ogg: c_int,
    read: Read,
    seek: Seek,
    tell: Tell,
    length: Length,
    eof: Eof,
    write: Write,
    metadata: Metadata,
    error: Error,
    client: Client,
    file: *mut F,
    input: *mut BitReader,
    output: [*mut i32; 8],
    residual: [*mut i32; 8],
    side: *mut i64,
    side_used: c_int,
    rice: [RiceContents; 8],
    capacity: u32,
    output_channels: u32,
    fixed: u32,
    next_fixed: u32,
    samples_decoded: u64,
    has_info: c_int,
    has_table: c_int,
    info: FLAC__StreamMetadata,
    table: FLAC__StreamMetadata,
    filter: [c_int; 128],
    ids: *mut [u8; 4],
    id_count: usize,
    id_capacity: usize,
    frame: FLAC__Frame,
    cached: c_int,
    cpu: CpuInfo,
    warmup: [u8; 2],
    lookahead: u8,
    residual_base: [*mut i32; 8],
    check_md5: c_int,
    internal_reset: c_int,
    seeking: c_int,
    indexing: c_int,
    md5: Md5,
    digest: [u8; 16],
    last: FLAC__Frame,
    has_last: c_int,
    first_frame: u64,
    last_sync: u64,
    target: u64,
    unparseable: u32,
    got_frame: c_int,
    rice_read: Option<RiceRead>,
    error_sent: c_int,
}
type P = FLAC__StreamDecoderPrivate;

extern "C" {
    static mut stdin: *mut F;
    fn malloc(n: usize) -> *mut c_void;
    fn calloc(n: usize, size: usize) -> *mut c_void;
    fn realloc(p: *mut c_void, n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn fopen(name: *const c_char, mode: *const c_char) -> *mut F;
    fn fclose(file: *mut F) -> c_int;
    fn fread(buf: *mut c_void, size: usize, n: usize, file: *mut F) -> usize;
    fn ferror(file: *mut F) -> c_int;
    fn feof(file: *mut F) -> c_int;
    fn fileno(file: *mut F) -> c_int;
    fn fseeko(file: *mut F, pos: c_long, whence: c_int) -> c_int;
    fn ftello(file: *mut F) -> c_long;

    fn FLAC__cpu_info(info: *mut CpuInfo);
    fn FLAC__bitreader_new() -> *mut BitReader;
    fn FLAC__bitreader_delete(br: *mut BitReader);
    fn FLAC__bitreader_init(br: *mut BitReader, cb: unsafe extern "C" fn(*mut u8, *mut usize, Client) -> c_int, cd: Client) -> c_int;
    fn FLAC__bitreader_free(br: *mut BitReader);
    fn FLAC__bitreader_clear(br: *mut BitReader) -> c_int;
    fn FLAC__bitreader_set_framesync_location(br: *mut BitReader);
    fn FLAC__bitreader_rewind_to_after_last_seen_framesync(br: *mut BitReader) -> c_int;
    fn FLAC__bitreader_reset_read_crc16(br: *mut BitReader, seed: u16);
    fn FLAC__bitreader_get_read_crc16(br: *mut BitReader) -> u16;
    fn FLAC__bitreader_is_consumed_byte_aligned(br: *const BitReader) -> c_int;
    fn FLAC__bitreader_bits_left_for_byte_alignment(br: *const BitReader) -> u32;
    fn FLAC__bitreader_get_input_bits_unconsumed(br: *const BitReader) -> u32;
    fn FLAC__bitreader_set_limit(br: *mut BitReader, bits: u32);
    fn FLAC__bitreader_remove_limit(br: *mut BitReader);
    fn FLAC__bitreader_limit_remaining(br: *mut BitReader) -> u32;
    fn FLAC__bitreader_limit_invalidate(br: *mut BitReader);
    fn FLAC__bitreader_read_raw_uint32(br: *mut BitReader, val: *mut u32, bits: u32) -> c_int;
    fn FLAC__bitreader_read_raw_uint64(br: *mut BitReader, val: *mut u64, bits: u32) -> c_int;
    fn FLAC__bitreader_read_raw_int32(br: *mut BitReader, val: *mut i32, bits: u32) -> c_int;
    fn FLAC__bitreader_read_raw_int64(br: *mut BitReader, val: *mut i64, bits: u32) -> c_int;
    fn FLAC__bitreader_read_uint32_little_endian(br: *mut BitReader, val: *mut u32) -> c_int;
    fn FLAC__bitreader_skip_bits_no_crc(br: *mut BitReader, bits: u32) -> c_int;
    fn FLAC__bitreader_skip_byte_block_aligned_no_crc(br: *mut BitReader, len: u32) -> c_int;
    fn FLAC__bitreader_read_byte_block_aligned_no_crc(br: *mut BitReader, val: *mut u8, len: u32) -> c_int;
    fn FLAC__bitreader_read_unary_unsigned(br: *mut BitReader, val: *mut u32) -> c_int;
    fn FLAC__bitreader_read_utf8_uint32(br: *mut BitReader, val: *mut u32, raw: *mut u8, len: *mut u32) -> c_int;
    fn FLAC__bitreader_read_utf8_uint64(br: *mut BitReader, val: *mut u64, raw: *mut u8, len: *mut u32) -> c_int;
    fn FLAC__bitreader_read_rice_signed_block(br: *mut BitReader, vals: *mut i32, n: u32, p: u32) -> c_int;
    fn FLAC__bitreader_read_rice_signed_block_bmi2(br: *mut BitReader, vals: *mut i32, n: u32, p: u32) -> c_int;
    fn FLAC__crc8(data: *const u8, len: u32) -> u8;
    static FLAC__crc16_table: [[u16; 256]; 8];
    fn FLAC__format_entropy_coding_method_partitioned_rice_contents_init(p: *mut RiceContents);
    fn FLAC__format_entropy_coding_method_partitioned_rice_contents_clear(p: *mut RiceContents);
    fn FLAC__format_entropy_coding_method_partitioned_rice_contents_ensure_size(p: *mut RiceContents, order: u32) -> c_int;
    fn FLAC__memory_alloc_aligned_int32_array(n: usize, base: *mut *mut i32, aligned: *mut *mut i32) -> c_int;
    fn FLAC__fixed_restore_signal(r: *const i32, n: u32, order: u32, out: *mut i32);
    fn FLAC__fixed_restore_signal_wide(r: *const i32, n: u32, order: u32, out: *mut i32);
    fn FLAC__fixed_restore_signal_wide_33bit(r: *const i32, n: u32, order: u32, out: *mut i64);
    fn FLAC__lpc_max_residual_bps(bps: u32, coeff: *const i32, order: u32, shift: c_int) -> u32;
    fn FLAC__lpc_max_prediction_before_shift_bps(bps: u32, coeff: *const i32, order: u32) -> u32;
    fn FLAC__lpc_restore_signal(r: *const i32, n: u32, coeff: *const i32, order: u32, shift: c_int, out: *mut i32);
    fn FLAC__lpc_restore_signal_wide(r: *const i32, n: u32, coeff: *const i32, order: u32, shift: c_int, out: *mut i32);
    fn FLAC__lpc_restore_signal_wide_33bit(r: *const i32, n: u32, coeff: *const i32, order: u32, shift: c_int, out: *mut i64);
    fn FLAC__MD5Init(ctx: *mut Md5);
    fn FLAC__MD5Final(digest: *mut u8, ctx: *mut Md5);
    fn FLAC__MD5Accumulate(ctx: *mut Md5, signal: *const *const i32, channels: u32, samples: u32, bytes: u32) -> c_int;
}

#[derive(Clone, Copy)]
struct Reader(*mut BitReader);
macro_rules! read_value {
    ($name:ident, $ty:ty, $f:ident $(, $arg:ident : $at:ty)*) => {
        unsafe fn $name(self $(, $arg: $at)*) -> Option<$ty> {
            let mut x = 0;
            ($f(self.0, &mut x $(, $arg)*) != 0).then_some(x)
        }
    };
}
impl Reader {
    read_value!(u, u32, FLAC__bitreader_read_raw_uint32, n: u32);
    read_value!(u64, u64, FLAC__bitreader_read_raw_uint64, n: u32);
    read_value!(i, i32, FLAC__bitreader_read_raw_int32, n: u32);
    read_value!(i64, i64, FLAC__bitreader_read_raw_int64, n: u32);
    read_value!(le, u32, FLAC__bitreader_read_uint32_little_endian);
    read_value!(unary, u32, FLAC__bitreader_read_unary_unsigned);
    unsafe fn skip(self, n: u32) -> Option<()> {
        (FLAC__bitreader_skip_byte_block_aligned_no_crc(self.0, n) != 0).then_some(())
    }
    unsafe fn skip_bits(self, n: u32) -> Option<()> {
        (FLAC__bitreader_skip_bits_no_crc(self.0, n) != 0).then_some(())
    }
    unsafe fn bytes(self, p: *mut u8, n: u32) -> Option<()> {
        (FLAC__bitreader_read_byte_block_aligned_no_crc(self.0, p, n) != 0).then_some(())
    }
    unsafe fn aligned(self) -> bool {
        FLAC__bitreader_is_consumed_byte_aligned(self.0) != 0
    }
    unsafe fn align(self) -> Option<u32> {
        if self.aligned() { Some(0) } else {
            self.u(FLAC__bitreader_bits_left_for_byte_alignment(self.0))
        }
    }
    unsafe fn invalidate<T>(self) -> Option<T> {
        FLAC__bitreader_limit_invalidate(self.0);
        None
    }
}

unsafe fn state(d: *const D) -> c_int {
    (*(*d).protected_).state
}
unsafe fn set_state(d: *const D, s: c_int) {
    (*(*d).protected_).state = s;
}
unsafe fn defaults(d: *mut D) {
    let p = (*d).private_;
    (*p).is_ogg = 0;
    (*p).read = None;
    (*p).seek = None;
    (*p).tell = None;
    (*p).length = None;
    (*p).eof = None;
    (*p).write = None;
    (*p).metadata = None;
    (*p).error = None;
    (*p).client = null_mut();
    (*p).filter = [0; 128];
    (*p).filter[0] = 1;
    (*p).id_count = 0;
    (*(*d).protected_).md5_checking = 0;
}
unsafe fn allocate<T>(d: *const D, n: usize, clear: bool) -> Option<*mut T> {
    let p = if clear {
        calloc(n.max(1), mem::size_of::<T>())
    } else {
        let n = n.checked_mul(mem::size_of::<T>()).unwrap_or(usize::MAX);
        malloc(n.max(1))
    };
    if p.is_null() {
        set_state(d, MEMORY_ERROR);
        None
    } else {
        Some(p.cast())
    }
}
unsafe fn free_table(p: *mut P) {
    free((*p).table.data.seek_table.points.cast());
    (*p).table.data.seek_table.points = null_mut();
    (*p).has_table = 0;
}
unsafe fn free_output(p: *mut P) {
    for i in 0..8 {
        if !(*p).output[i].is_null() {
            free((*p).output[i].sub(4).cast());
            (*p).output[i] = null_mut();
        }
        free((*p).residual_base[i].cast());
        (*p).residual_base[i] = null_mut();
        (*p).residual[i] = null_mut();
    }
    free((*p).side.cast());
    (*p).side = null_mut();
}
unsafe fn allocate_output(d: *mut D, size: u32, channels: u32, bps: u32) -> Option<()> {
    let p = (*d).private_;
    if size <= (*p).capacity && channels <= (*p).output_channels &&
        (bps < 32 || !(*p).side.is_null()) {
        return Some(());
    }
    free_output(p);
    let size = size.max((*p).capacity);
    for i in 0..channels as usize {
        let tmp = allocate::<i32>(d, size as usize + 4, false)?;
        ptr::write_bytes(tmp, 0, 4);
        (*p).output[i] = tmp.add(4);
        if FLAC__memory_alloc_aligned_int32_array(size as usize,
            ptr::addr_of_mut!((*p).residual_base[i]), ptr::addr_of_mut!((*p).residual[i])) == 0 {
            set_state(d, MEMORY_ERROR);
            return None;
        }
    }
    if bps == 32 {
        (*p).side = allocate(d, size as usize, false)?;
    }
    (*p).capacity = size;
    (*p).output_channels = channels;
    Some(())
}

#[no_mangle]
pub extern "C" fn FLAC__stream_decoder_new() -> *mut D {
    unsafe {
        let d: *mut D = calloc(1, mem::size_of::<D>()).cast();
        if d.is_null() { return d; }
        let protected: *mut FLAC__StreamDecoderProtected = calloc(1, mem::size_of::<FLAC__StreamDecoderProtected>()).cast();
        if protected.is_null() {
            free(d.cast());
            return null_mut();
        }
        let p: *mut P = calloc(1, mem::size_of::<P>()).cast();
        if p.is_null() {
            free(protected.cast());
            free(d.cast());
            return null_mut();
        }
        (*d).protected_ = protected;
        (*d).private_ = p;
        (*p).input = FLAC__bitreader_new();
        if !(*p).input.is_null() {
            (*p).ids = malloc(64).cast();
            if !(*p).ids.is_null() {
                (*p).id_capacity = 16;
                for i in 0..8 {
                    FLAC__format_entropy_coding_method_partitioned_rice_contents_init(ptr::addr_of_mut!((*p).rice[i]));
                }
                defaults(d);
                set_state(d, UNINITIALIZED);
                return d;
            }
            FLAC__bitreader_delete((*p).input);
        }
        free(p.cast());
        free(protected.cast());
        free(d.cast());
        null_mut()
    }
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_decoder_delete(d: *mut D) {
    if d.is_null() { return; }
    FLAC__stream_decoder_finish(d);
    let p = (*d).private_;
    free((*p).ids.cast());
    FLAC__bitreader_delete((*p).input);
    for i in 0..8 {
        FLAC__format_entropy_coding_method_partitioned_rice_contents_clear(ptr::addr_of_mut!((*p).rice[i]));
    }
    free(p.cast());
    free((*d).protected_.cast());
    free(d.cast());
}

unsafe fn init_stream(d: *mut D, read: Read, seek: Seek, tell: Tell, length: Length,
    eof: Eof, write: Write, metadata: Metadata, error: Error, client: Client, ogg: bool) -> c_int {
    if state(d) != UNINITIALIZED { return 5; }
    if ogg { return 1; }
    if read.is_none() || write.is_none() || error.is_none() ||
        (seek.is_some() && (tell.is_none() || length.is_none() || eof.is_none())) {
        return 2;
    }
    let p = (*d).private_;
    FLAC__cpu_info(ptr::addr_of_mut!((*p).cpu));
    (*p).rice_read = Some(if (*p).cpu.x86[12] != 0 {
        FLAC__bitreader_read_rice_signed_block_bmi2
    } else {
        FLAC__bitreader_read_rice_signed_block
    });
    if FLAC__bitreader_init((*p).input, read_callback, d.cast()) == 0 {
        set_state(d, MEMORY_ERROR);
        return 3;
    }
    (*p).read = read;
    (*p).seek = seek;
    (*p).tell = tell;
    (*p).length = length;
    (*p).eof = eof;
    (*p).write = write;
    (*p).metadata = metadata;
    (*p).error = error;
    (*p).client = client;
    (*p).fixed = 0;
    (*p).next_fixed = 0;
    (*p).samples_decoded = 0;
    (*p).has_info = 0;
    (*p).cached = 0;
    (*p).check_md5 = (*(*d).protected_).md5_checking;
    (*p).seeking = 0;
    (*p).indexing = 0;
    (*p).internal_reset = 1;
    if FLAC__stream_decoder_reset(d) != 0 { 0 } else { 3 }
}
macro_rules! stream_init {
    ($name:ident, $ogg:expr) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(d: *mut D, read: Read, seek: Seek, tell: Tell,
            length: Length, eof: Eof, write: Write, metadata: Metadata, error: Error,
            client: Client) -> c_int {
            init_stream(d, read, seek, tell, length, eof, write, metadata, error, client, $ogg)
        }
    };
}
stream_init!(FLAC__stream_decoder_init_stream, false);
stream_init!(FLAC__stream_decoder_init_ogg_stream, true);

unsafe fn check_file_init(d: *mut D, write: Write, error: Error) -> Option<c_int> {
    let result = if state(d) != UNINITIALIZED { 5 }
        else if write.is_none() || error.is_none() { 2 }
        else { return None; };
    (*(*d).protected_).initstate = result;
    Some(result)
}
unsafe fn init_FILE(d: *mut D, file: *mut F, write: Write, metadata: Metadata,
    error: Error, client: Client, ogg: bool) -> c_int {
    if let Some(s) = check_file_init(d, write, error) { return s; }
    (*(*d).private_).file = file;
    let seekable = file != stdin;
    init_stream(d, Some(file_read), seekable.then_some(file_seek),
        seekable.then_some(file_tell), seekable.then_some(file_length),
        Some(file_eof), write, metadata, error, client, ogg)
}
unsafe fn init_file(d: *mut D, path: *const c_char, write: Write, metadata: Metadata,
    error: Error, client: Client, ogg: bool) -> c_int {
    if let Some(s) = check_file_init(d, write, error) { return s; }
    let file = if path.is_null() { stdin } else { fopen(path, c"rb".as_ptr()) };
    if file.is_null() { return 4; }
    init_FILE(d, file, write, metadata, error, client, ogg)
}
macro_rules! file_init {
    ($name:ident, $arg:ty, $init:ident, $ogg:expr) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(d: *mut D, file: $arg, write: Write,
            metadata: Metadata, error: Error, client: Client) -> c_int {
            $init(d, file, write, metadata, error, client, $ogg)
        }
    };
}
file_init!(FLAC__stream_decoder_init_FILE, *mut F, init_FILE, false);
file_init!(FLAC__stream_decoder_init_ogg_FILE, *mut F, init_FILE, true);
file_init!(FLAC__stream_decoder_init_file, *const c_char, init_file, false);
file_init!(FLAC__stream_decoder_init_ogg_file, *const c_char, init_file, true);

unsafe extern "C" fn file_read(d: *const D, buf: *mut u8, n: *mut usize, _: Client) -> c_int {
    if *n == 0 { return 2; }
    let f = (*(*d).private_).file;
    *n = fread(buf.cast(), 1, *n, f);
    if ferror(f) != 0 { 2 } else if *n == 0 { 1 } else { 0 }
}
unsafe extern "C" fn file_seek(d: *const D, pos: u64, _: Client) -> c_int {
    let f = (*(*d).private_).file;
    if f == stdin { 2 } else if fseeko(f, pos as c_long, 0) < 0 { 1 } else { 0 }
}
unsafe extern "C" fn file_tell(d: *const D, pos: *mut u64, _: Client) -> c_int {
    let f = (*(*d).private_).file;
    if f == stdin { return 2; }
    let n = ftello(f);
    if n < 0 { return 1; }
    *pos = n as u64;
    0
}
unsafe extern "C" fn file_length(d: *const D, len: *mut u64, _: Client) -> c_int {
    let f = (*(*d).private_).file;
    if f == stdin { return 2; }
    let fd = fileno(f);
    if fd < 0 { return 1; }
    let file = ManuallyDrop::new(File::from_raw_fd(fd));
    match file.metadata() {
        Ok(m) => { *len = m.len(); 0 }
        Err(_) => 1,
    }
}
unsafe extern "C" fn file_eof(d: *const D, _: Client) -> c_int {
    (feof((*(*d).private_).file) != 0) as c_int
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_decoder_finish(d: *mut D) -> c_int {
    if state(d) == UNINITIALIZED { return 1; }
    let p = (*d).private_;
    FLAC__MD5Final((*p).digest.as_mut_ptr(), ptr::addr_of_mut!((*p).md5));
    free_table(p);
    FLAC__bitreader_free((*p).input);
    free_output(p);
    (*p).capacity = 0;
    (*p).output_channels = 0;
    if !(*p).file.is_null() {
        if (*p).file != stdin { fclose((*p).file); }
        (*p).file = null_mut();
    }
    let ok = (*p).check_md5 == 0 || (*p).digest == (*p).info.data.stream_info.md5sum;
    (*p).seeking = 0;
    (*p).indexing = 0;
    defaults(d);
    set_state(d, UNINITIALIZED);
    ok as c_int
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_decoder_finish_link(d: *mut D) -> c_int {
    if state(d) != END_LINK { return 1; }
    let p = (*d).private_;
    FLAC__MD5Final((*p).digest.as_mut_ptr(), ptr::addr_of_mut!((*p).md5));
    let ok = (*p).check_md5 == 0 || (*p).digest == (*p).info.data.stream_info.md5sum;
    reset_internal(d);
    ok as c_int
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_decoder_flush(d: *mut D) -> c_int {
    let p = (*d).private_;
    if (state(d) == UNINITIALIZED && (*p).internal_reset == 0) || state(d) == MEMORY_ERROR {
        return 0;
    }
    (*p).samples_decoded = 0;
    (*p).check_md5 = 0;
    (*p).last_sync = 0;
    (*p).has_last = 0;
    if FLAC__bitreader_clear((*p).input) == 0 {
        set_state(d, MEMORY_ERROR);
        return 0;
    }
    set_state(d, SEARCH_FRAME);
    1
}
unsafe fn reset_internal(d: *mut D) {
    let p = (*d).private_;
    set_state(d, SEARCH_METADATA);
    (*p).has_info = 0;
    free_table(p);
    (*p).check_md5 = (*(*d).protected_).md5_checking;
    (*p).fixed = 0;
    (*p).next_fixed = 0;
    if (*p).internal_reset == 0 {
        FLAC__MD5Final((*p).digest.as_mut_ptr(), ptr::addr_of_mut!((*p).md5));
    } else {
        (*p).internal_reset = 0;
    }
    FLAC__MD5Init(ptr::addr_of_mut!((*p).md5));
    (*p).first_frame = 0;
    (*p).unparseable = 0;
    (*p).last_sync = 0;
    (*p).has_last = 0;
    (*p).error_sent = 0;
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_decoder_reset(d: *mut D) -> c_int {
    if FLAC__stream_decoder_flush(d) == 0 { return 0; }
    let p = (*d).private_;
    if (*p).internal_reset == 0 {
        if (*p).file == stdin { return 0; }
        if let Some(f) = (*p).seek {
            if f(d, 0, (*p).client) == 1 { return 0; }
        }
    }
    reset_internal(d);
    1
}

#[no_mangle]
pub extern "C" fn FLAC__stream_decoder_set_ogg_serial_number(_: *mut D, _: c_long) -> c_int { 0 }
#[no_mangle]
pub extern "C" fn FLAC__stream_decoder_set_decode_chained_stream(_: *mut D, _: c_int) -> c_int { 0 }
#[no_mangle]
pub extern "C" fn FLAC__stream_decoder_get_decode_chained_stream(_: *const D) -> c_int { 0 }
#[no_mangle]
pub extern "C" fn FLAC__stream_decoder_skip_single_link(_: *mut D) -> c_int { 0 }
#[no_mangle]
pub extern "C" fn FLAC__stream_decoder_get_link_lengths(_: *mut D, _: *mut *mut u64) -> i32 { -1 }
#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_decoder_set_md5_checking(d: *mut D, value: c_int) -> c_int {
    if state(d) != UNINITIALIZED { return 0; }
    (*(*d).protected_).md5_checking = value;
    1
}

unsafe fn set_filter(d: *mut D, kind: c_int, value: c_int) -> c_int {
    if kind as u32 > 126 { return 0; }
    let p = (*d).private_;
    (*p).filter[kind as usize] = value;
    if kind == 2 { (*p).id_count = 0; }
    1
}
unsafe fn set_all(d: *mut D, value: c_int) -> c_int {
    let p = (*d).private_;
    (*p).filter = [value; 128];
    (*p).id_count = 0;
    1
}
unsafe fn set_application(d: *mut D, id: *const u8, value: c_int) -> c_int {
    let p = (*d).private_;
    if (*p).filter[2] == value { return 1; }
    if (*p).id_count == (*p).id_capacity {
        let Some(bytes) = (*p).id_capacity.checked_mul(8) else {
            set_state(d, MEMORY_ERROR);
            return 0;
        };
        let replacement = realloc((*p).ids.cast(), bytes).cast::<[u8; 4]>();
        if replacement.is_null() {
            free((*p).ids.cast());
            (*p).ids = null_mut();
            (*p).id_capacity = 0;
            (*p).id_count = 0;
            set_state(d, MEMORY_ERROR);
            return 0;
        }
        (*p).ids = replacement;
        (*p).id_capacity *= 2;
    }
    ptr::copy_nonoverlapping(id, (*p).ids.add((*p).id_count).cast(), 4);
    (*p).id_count += 1;
    1
}
macro_rules! metadata_setters {
    ($one:ident, $all:ident, $app:ident, $value:expr) => {
        #[no_mangle]
        pub unsafe extern "C" fn $one(d: *mut D, kind: c_int) -> c_int { set_filter(d, kind, $value) }
        #[no_mangle]
        pub unsafe extern "C" fn $all(d: *mut D) -> c_int { set_all(d, $value) }
        #[no_mangle]
        pub unsafe extern "C" fn $app(d: *mut D, id: *const u8) -> c_int { set_application(d, id, $value) }
    };
}
metadata_setters!(FLAC__stream_decoder_set_metadata_respond, FLAC__stream_decoder_set_metadata_respond_all,
    FLAC__stream_decoder_set_metadata_respond_application, 1);
metadata_setters!(FLAC__stream_decoder_set_metadata_ignore, FLAC__stream_decoder_set_metadata_ignore_all,
    FLAC__stream_decoder_set_metadata_ignore_application, 0);

macro_rules! get_protected {
    ($name:ident, $field:ident, $ret:ty) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(d: *const D) -> $ret { (*(*d).protected_).$field }
    };
}
get_protected!(FLAC__stream_decoder_get_state, state, c_int);
get_protected!(FLAC__stream_decoder_get_channels, channels, u32);
get_protected!(FLAC__stream_decoder_get_channel_assignment, channel_assignment, c_int);
get_protected!(FLAC__stream_decoder_get_bits_per_sample, bits_per_sample, u32);
get_protected!(FLAC__stream_decoder_get_sample_rate, sample_rate, u32);
get_protected!(FLAC__stream_decoder_get_blocksize, blocksize, u32);
get_protected!(FLAC__stream_decoder_get_md5_checking, md5_checking, c_int);
#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_decoder_get_resolved_state_string(d: *const D) -> *const c_char {
    FLAC__StreamDecoderStateString[state(d) as usize].0
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_decoder_get_client_data(d: *mut D) -> *const c_void {
    (*(*d).private_).client
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_decoder_get_total_samples(d: *const D) -> u64 {
    let p = (*d).private_;
    if (*p).has_info != 0 { (*p).info.data.stream_info.total_samples } else { 0 }
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_decoder_get_input_bytes_unconsumed(d: *const D) -> u32 {
    FLAC__bitreader_get_input_bits_unconsumed((*(*d).private_).input) / 8
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_decoder_get_decode_position(d: *const D, pos: *mut u64) -> c_int {
    let p = (*d).private_;
    let Some(tell) = (*p).tell else { return 0; };
    if tell(d, pos, (*p).client) != 0 || !Reader((*p).input).aligned() { return 0; }
    *pos = (*pos).wrapping_sub(FLAC__stream_decoder_get_input_bytes_unconsumed(d) as u64);
    1
}

unsafe fn eof(d: *const D) -> bool {
    let p = (*d).private_;
    (*p).eof.is_some_and(|cb| cb(d, (*p).client) != 0)
}
unsafe extern "C" fn read_callback(buf: *mut u8, bytes: *mut usize, data: Client) -> c_int {
    let d = data.cast::<D>();
    let p = (*d).private_;
    if eof(d) {
        *bytes = 0;
        set_state(d, END_STREAM);
        return 0;
    }
    if *bytes == 0 || ((*p).seeking != 0 && (*p).unparseable > 20) {
        set_state(d, ABORTED);
        return 0;
    }
    let requested = *bytes;
    let status = (*p).read.unwrap()(d, buf, bytes, (*p).client);
    if status == 2 || *bytes > requested {
        set_state(d, ABORTED);
        return 0;
    }
    if *bytes == 0 {
        if status == 3 {
            set_state(d, if Reader((*p).input).aligned() { END_LINK } else { OGG_ERROR });
            return 0;
        }
        if status == 1 || eof(d) {
            set_state(d, END_STREAM);
            return 0;
        }
    }
    1
}
unsafe fn error(d: *const D, status: c_int) {
    let p = (*d).private_;
    if (*p).seeking == 0 {
        (*p).error_sent = 1;
        (*p).error.unwrap()(d, status, (*p).client);
    } else if status == 3 {
        (*p).unparseable = (*p).unparseable.wrapping_add(1);
    }
}
unsafe fn reject(d: *const D, status: c_int) {
    error(d, status);
    set_state(d, SEARCH_FRAME);
}
unsafe fn next_byte(p: *mut P, r: Reader) -> Option<u8> {
    if (*p).cached != 0 {
        (*p).cached = 0;
        Some((*p).lookahead)
    } else {
        Some(r.u(8)? as u8)
    }
}
unsafe fn cache(p: *mut P, x: u8) {
    (*p).cached = 1;
    (*p).lookahead = x;
}
unsafe fn sync_candidate(d: *mut D, r: Reader, mark: bool) -> Option<bool> {
    let p = (*d).private_;
    (*p).warmup[0] = 0xff;
    let x = r.u(8)? as u8;
    if x == 0xff {
        cache(p, x);
    } else if x >> 1 == 0x7c {
        (*p).warmup[1] = x;
        set_state(d, READ_FRAME);
        if mark {
            FLAC__bitreader_set_framesync_location(r.0);
            if FLAC__stream_decoder_get_decode_position(d, ptr::addr_of_mut!((*p).last_sync)) == 0 {
                (*p).last_sync = 0;
            }
        }
        return Some(true);
    }
    Some(false)
}
unsafe fn find_metadata(d: *mut D) -> Option<()> {
    let p = (*d).private_;
    let r = Reader((*p).input);
    let (mut i, mut id, mut first) = (0, 0, true);
    while i < 4 {
        let x = next_byte(p, r)?;
        if x == b"fLaC"[i] {
            first = true;
            i += 1;
            id = 0;
            continue;
        }
        if id >= 3 { return None; }
        if x == b"ID3"[id] {
            id += 1;
            i = 0;
            if id == 3 {
                r.u(24)?;
                let mut n = 0;
                for _ in 0..4 { n = (n << 7) | (r.u(8)? & 127); }
                r.skip(n)?;
            }
            continue;
        }
        id = 0;
        if x == 0xff && sync_candidate(d, r, false)? { return Some(()); }
        i = 0;
        if first {
            error(d, 0);
            first = false;
        }
    }
    set_state(d, READ_METADATA);
    Some(())
}
unsafe fn frame_sync(d: *mut D) -> Option<()> {
    let p = (*d).private_;
    let r = Reader((*p).input);
    r.align()?;
    let mut first = true;
    loop {
        if next_byte(p, r)? == 0xff && sync_candidate(d, r, true)? { return Some(()); }
        if first {
            error(d, 0);
            first = false;
        }
    }
}

unsafe fn notify_metadata(d: *mut D, block: *const FLAC__StreamMetadata) {
    let p = (*d).private_;
    if (*p).seeking == 0 {
        if let Some(cb) = (*p).metadata { cb(d, block, (*p).client); }
    }
}
unsafe fn streaminfo(r: Reader, b: *mut FLAC__StreamMetadata, last: c_int, len: u32) -> Option<()> {
    (*b).type_ = 0;
    (*b).is_last = last;
    (*b).length = len;
    let s = ptr::addr_of_mut!((*b).data.stream_info);
    (*s).min_blocksize = r.u(16)?;
    (*s).max_blocksize = r.u(16)?;
    (*s).min_framesize = r.u(24)?;
    (*s).max_framesize = r.u(24)?;
    (*s).sample_rate = r.u(20)?;
    (*s).channels = r.u(3)? + 1;
    (*s).bits_per_sample = r.u(5)? + 1;
    (*s).total_samples = r.u64(36)?;
    r.bytes((*s).md5sum.as_mut_ptr(), 16)?;
    r.skip(len.checked_sub(34)?)
}
unsafe fn seektable(d: *mut D, r: Reader, b: *mut FLAC__StreamMetadata, last: c_int, len: u32) -> Option<()> {
    (*b).type_ = 3;
    (*b).is_last = last;
    (*b).length = len;
    if len % 18 != 0 { return r.invalidate(); }
    let n = len / 18;
    let old = (*b).data.seek_table.points;
    (*b).data.seek_table.num_points = n;
    let points = realloc(old.cast(), n as usize * mem::size_of::<SeekPoint>()).cast::<SeekPoint>();
    (*b).data.seek_table.points = points;
    if points.is_null() {
        free(old.cast());
        set_state(d, MEMORY_ERROR);
        return None;
    }
    for i in 0..n as usize {
        points.add(i).write(SeekPoint {
            sample_number: r.u64(64)?,
            stream_offset: r.u64(64)?,
            frame_samples: r.u(16)?,
        });
    }
    Some(())
}
unsafe fn read_blob(d: *mut D, r: Reader, slot: *mut *mut u8, len: u32, terminate: bool) -> Option<()> {
    let p = allocate::<u8>(d, len as usize + terminate as usize, false)?;
    *slot = p;
    if len != 0 { r.bytes(p, len)?; }
    if terminate { *p.add(len as usize) = 0; }
    Some(())
}
unsafe fn vorbis(d: *mut D, r: Reader, v: *mut VorbisComment, mut len: u32) -> Option<()> {
    if len < 8 { return r.invalidate(); }
    len -= 8;
    let vendor = r.le()?;
    if vendor > len {
        return if len == 0 { Some(()) } else { r.invalidate() };
    }
    len -= vendor;
    (*v).vendor_string.length = vendor;
    read_blob(d, r, ptr::addr_of_mut!((*v).vendor_string.entry), vendor, true)?;
    let count = r.le()?;
    if count > 100_000 { return None; }
    if count > 0 {
        (*v).comments = allocate(d, count as usize, false)?;
        for i in 0..count as usize {
            if len < 4 { break; }
            len -= 4;
            let n = r.le()?;
            if n > len { return r.invalidate(); }
            len -= n;
            let mut entry = CommentEntry { length: n, entry: null_mut() };
            if read_blob(d, r, &mut entry.entry, n, true).is_none() {
                if entry.entry.is_null() { return None; }
                free(entry.entry.cast());
                break;
            }
            (*v).comments.add(i).write(entry);
            (*v).num_comments += 1;
        }
    }
    if len != 0 {
        if (*v).num_comments == 0 {
            free((*v).comments.cast());
            (*v).comments = null_mut();
        }
        return r.invalidate();
    }
    Some(())
}
unsafe fn cuesheet(d: *mut D, r: Reader, c: *mut CueSheet) -> Option<()> {
    r.bytes((*c).media_catalog_number.as_mut_ptr().cast(), 128)?;
    (*c).lead_in = r.u64(64)?;
    (*c).is_cd = r.u(1)? as c_int;
    r.skip_bits(2071)?;
    let n = r.u(8)?;
    (*c).num_tracks = n;
    if n == 0 { return r.invalidate(); }
    (*c).tracks = allocate(d, n as usize, true)?;
    for i in 0..n as usize {
        let t = (*c).tracks.add(i);
        (*t).offset = r.u64(64)?;
        (*t).number = r.u(8)? as u8;
        r.bytes((*t).isrc.as_mut_ptr().cast(), 12)?;
        let kind = r.u(1)? as u8;
        let pre = r.u(1)? as u8;
        (*t).flags = if cfg!(target_endian = "little") { kind | (pre << 1) }
            else { (kind << 7) | (pre << 6) };
        r.skip_bits(110)?;
        let count = r.u(8)? as u8;
        (*t).num_indices = count;
        if count != 0 {
            (*t).indices = allocate(d, count as usize, true)?;
            for j in 0..count as usize {
                let index = (*t).indices.add(j);
                (*index).offset = r.u64(64)?;
                (*index).number = r.u(8)? as u8;
                r.skip_bits(24)?;
            }
        }
    }
    Some(())
}
unsafe fn picture(d: *mut D, r: Reader, p: *mut Picture) -> Option<()> {
    let kind = r.u(32)?;
    (*p).type_ = if kind < 21 { kind as c_int } else { 0 };
    let n = r.u(32)?;
    if FLAC__bitreader_limit_remaining(r.0) < n { return r.invalidate(); }
    read_blob(d, r, ptr::addr_of_mut!((*p).mime_type).cast(), n, true)?;
    let n = r.u(32)?;
    if FLAC__bitreader_limit_remaining(r.0) < n { return r.invalidate(); }
    read_blob(d, r, ptr::addr_of_mut!((*p).description), n, true)?;
    (*p).width = r.u(32)?;
    (*p).height = r.u(32)?;
    (*p).depth = r.u(32)?;
    (*p).colors = r.u(32)?;
    let n = r.u(32)?;
    (*p).data_length = n;
    if FLAC__bitreader_limit_remaining(r.0) < n { return r.invalidate(); }
    read_blob(d, r, ptr::addr_of_mut!((*p).data), n, false)
}
unsafe fn free_metadata(b: &FLAC__StreamMetadata) {
    match b.type_ {
        1 => {}
        2 => free(b.data.application.data.cast()),
        4 => {
            let v = b.data.vorbis_comment;
            free(v.vendor_string.entry.cast());
            for i in 0..v.num_comments as usize { free((*v.comments.add(i)).entry.cast()); }
            free(v.comments.cast());
        }
        5 => {
            let c = b.data.cue_sheet;
            if !c.tracks.is_null() {
                for i in 0..c.num_tracks as usize { free((*c.tracks.add(i)).indices.cast()); }
            }
            free(c.tracks.cast());
        }
        6 => {
            let p = b.data.picture;
            free(p.mime_type.cast());
            free(p.description.cast());
            free(p.data.cast());
        }
        _ => free(b.data.unknown.cast()),
    }
}
unsafe fn read_metadata(d: *mut D) -> Option<()> {
    let p = (*d).private_;
    let r = Reader((*p).input);
    let last = r.u(1)? as c_int;
    let kind = r.u(7)? as usize;
    let len = r.u(24)?;
    match kind {
        0 => {
            streaminfo(r, ptr::addr_of_mut!((*p).info), last, len)?;
            (*p).has_info = 1;
            if (*p).info.data.stream_info.md5sum == [0; 16] { (*p).check_md5 = 0; }
            if (*p).filter[0] != 0 { notify_metadata(d, ptr::addr_of!((*p).info)); }
        }
        3 => {
            (*p).has_table = 0;
            if len != 0 {
                seektable(d, r, ptr::addr_of_mut!((*p).table), last, len)?;
                (*p).has_table = 1;
                if (*p).filter[3] != 0 { notify_metadata(d, ptr::addr_of!((*p).table)); }
            }
        }
        _ => {
            let mut b: FLAC__StreamMetadata = mem::zeroed();
            b.type_ = kind as c_int;
            b.is_last = last;
            b.length = len;
            let mut n = len;
            let mut skip = (*p).filter[kind] == 0;
            if kind == 2 {
                r.bytes(b.data.application.id.as_mut_ptr(), 4)?;
                if n < 4 {
                    set_state(d, MEMORY_ERROR);
                    return None;
                }
                n -= 4;
                if (0..(*p).id_count).any(|i| *(*p).ids.add(i) == b.data.application.id) {
                    skip = !skip;
                }
            }
            if skip {
                r.skip(n)?;
            } else {
                FLAC__bitreader_set_limit(r.0, n * 8);
                let mut ok = match kind {
                    1 => r.skip(n),
                    2 if n != 0 => read_blob(d, r, ptr::addr_of_mut!(b.data.application.data), n, false),
                    4 => vorbis(d, r, ptr::addr_of_mut!(b.data.vorbis_comment), n),
                    5 => cuesheet(d, r, ptr::addr_of_mut!(b.data.cue_sheet)),
                    6 => picture(d, r, ptr::addr_of_mut!(b.data.picture)),
                    _ if n == 0 => Some(()),
                    _ => read_blob(d, r, ptr::addr_of_mut!(b.data.unknown), n, false),
                };
                if FLAC__bitreader_limit_remaining(r.0) > 0 {
                    error(d, 4);
                    if state(d) == READ_METADATA { set_state(d, SEARCH_FRAME); }
                    ok = None;
                }
                FLAC__bitreader_remove_limit(r.0);
                if ok.is_some() { notify_metadata(d, &b); }
                free_metadata(&b);
                ok?;
            }
        }
    }
    if last != 0 {
        if FLAC__stream_decoder_get_decode_position(d, ptr::addr_of_mut!((*p).first_frame)) == 0 {
            (*p).first_frame = 0;
        }
        set_state(d, SEARCH_FRAME);
    }
    Some(())
}

unsafe fn header_byte(r: Reader, raw: &mut [u8; 16], len: &mut u32) -> Option<u32> {
    let x = r.u(8)?;
    raw[*len as usize] = x as u8;
    *len += 1;
    Some(x)
}
unsafe fn read_header(d: *mut D, r: Reader) -> Option<()> {
    let p = (*d).private_;
    let mut raw = [0u8; 16];
    raw[..2].copy_from_slice(&(*p).warmup);
    let mut len = 2;
    let mut invalid = raw[1] & 2 != 0;
    for _ in 0..2 {
        if header_byte(r, &mut raw, &mut len)? == 255 {
            cache(p, 255);
            reject(d, 1);
            return Some(());
        }
    }
    let info = (*p).info.data.stream_info;
    let has_info = (*p).has_info != 0;
    let h = ptr::addr_of_mut!((*p).frame.header);
    let block_code = raw[2] >> 4;
    let rate_code = raw[2] & 15;
    match block_code {
        0 => invalid = true,
        1 => (*h).blocksize = 192,
        x @ 2..=5 => (*h).blocksize = 576 << (x - 2),
        6 | 7 => {}
        x => (*h).blocksize = 256 << (x - 8),
    }
    match rate_code {
        0 if has_info => (*h).sample_rate = info.sample_rate,
        0 => invalid = true,
        x @ 1..=11 => {
            (*h).sample_rate = [88200, 176400, 192000, 8000, 16000, 22050,
                24000, 32000, 44100, 48000, 96000][x as usize - 1];
        }
        15 => {
            reject(d, 1);
            return Some(());
        }
        _ => {}
    }
    match raw[3] >> 4 {
        x @ 0..=7 => {
            (*h).channels = x as u32 + 1;
            (*h).channel_assignment = 0;
        }
        x @ 8..=10 => {
            (*h).channels = 2;
            (*h).channel_assignment = x as c_int - 7;
        }
        _ => {
            (*h).channels = 2;
            invalid = true;
        }
    }
    match (raw[3] >> 1) & 7 {
        0 if has_info => (*h).bits_per_sample = info.bits_per_sample,
        0 | 3 => invalid = true,
        x => (*h).bits_per_sample = [0, 8, 12, 0, 16, 20, 24, 32][x as usize],
    }
    invalid |= raw[3] & 1 != 0;
    let variable = raw[1] & 1 != 0 || (has_info && info.min_blocksize != info.max_blocksize);
    let mut number = 0u64;
    let bad_number = if variable {
        if FLAC__bitreader_read_utf8_uint64(r.0, &mut number, raw.as_mut_ptr(), &mut len) == 0 {
            return None;
        }
        number == u64::MAX
    } else {
        let mut x = 0u32;
        if FLAC__bitreader_read_utf8_uint32(r.0, &mut x, raw.as_mut_ptr(), &mut len) == 0 {
            return None;
        }
        number = x as u64;
        x == u32::MAX
    };
    if bad_number {
        cache(p, raw[len as usize - 1]);
        reject(d, 1);
        return Some(());
    }
    if variable {
        (*h).number_type = 1;
        (*h).number.sample_number = number;
    } else {
        (*h).number_type = 0;
        (*h).number.frame_number = number as u32;
    }
    if block_code == 6 || block_code == 7 {
        let mut x = header_byte(r, &mut raw, &mut len)?;
        if block_code == 7 { x = (x << 8) | header_byte(r, &mut raw, &mut len)?; }
        (*h).blocksize = x + 1;
        if x == 65535 {
            cache(p, raw[len as usize - 1]);
            reject(d, 1);
            return Some(());
        }
    }
    if (12..=14).contains(&rate_code) {
        let mut x = header_byte(r, &mut raw, &mut len)?;
        if rate_code != 12 { x = (x << 8) | header_byte(r, &mut raw, &mut len)?; }
        (*h).sample_rate = x * [1000, 1, 10][(rate_code - 12) as usize];
    }
    let crc = r.u(8)? as u8;
    if FLAC__crc8(raw.as_ptr(), len) != crc {
        reject(d, 1);
        return Some(());
    }
    (*p).next_fixed = 0;
    if !variable {
        let size = if (*p).fixed != 0 {
            (*p).fixed
        } else if has_info {
            (*p).next_fixed = info.max_blocksize;
            info.min_blocksize
        } else {
            if number == 0 { (*p).next_fixed = (*h).blocksize; }
            (*h).blocksize
        };
        (*h).number_type = 1;
        (*h).number.sample_number = number * size as u64;
    }
    if invalid { reject(d, 3); }
    Some(())
}

unsafe fn read_residual(d: *mut D, r: Reader, ch: usize, order: u32,
    block: u32, entropy: *mut Entropy) -> Option<()> {
    let p = (*d).private_;
    let method = r.u(2)?;
    (*entropy).type_ = method as c_int;
    if method > 1 {
        reject(d, 3);
        return Some(());
    }
    let po = r.u(4)?;
    let partitions = 1u32 << po;
    let partition_samples = block >> po;
    if partition_samples < order || block % partitions != 0 {
        reject(d, 0);
        return Some(());
    }
    let rc = ptr::addr_of_mut!((*p).rice[ch]);
    (*entropy).partitioned_rice = PartitionedRice { order: po, contents: rc };
    if FLAC__format_entropy_coding_method_partitioned_rice_contents_ensure_size(rc, po.max(6)) == 0 {
        set_state(d, MEMORY_ERROR);
        return None;
    }
    let plen = 4 + method;
    let escape = (1 << plen) - 1;
    let mut out = (*p).residual[ch];
    for part in 0..partitions as usize {
        let n = partition_samples - if part == 0 { order } else { 0 };
        let param = r.u(plen)?;
        *(*rc).parameters.add(part) = param;
        if param < escape {
            *(*rc).raw_bits.add(part) = 0;
            if (*p).rice_read.unwrap()(r.0, out, n, param) == 0 {
                if state(d) == READ_FRAME {
                    reject(d, 0);
                    return Some(());
                }
                return None;
            }
        } else {
            let bits = r.u(5)?;
            *(*rc).raw_bits.add(part) = bits;
            if bits == 0 {
                ptr::write_bytes(out, 0, n as usize);
            } else {
                for i in 0..n as usize { *out.add(i) = r.i(bits)?; }
            }
        }
        out = out.add(n as usize);
    }
    Some(())
}
unsafe fn read_subframe(d: *mut D, r: Reader, ch: usize, width: u32, full: bool) -> Option<()> {
    let p = (*d).private_;
    let s = ptr::addr_of_mut!((*p).frame.subframes[ch]);
    let out = (*p).output[ch];
    let residual = (*p).residual[ch];
    let side = (*p).side;
    let block = (*p).frame.header.blocksize;
    let n = block as usize;
    let byte = r.u(8)?;
    let wasted = if byte & 1 != 0 { r.unary()?.wrapping_add(1) } else { 0 };
    (*s).wasted_bits = wasted;
    if wasted >= width || byte & 0x80 != 0 || (byte & 1 != 0 && wasted == 0) {
        reject(d, 0);
        return Some(());
    }
    let bps = width - wasted;
    let kind = byte & 0xfe;
    match kind {
        0 => {
            (*s).type_ = 0;
            let value = r.i64(bps)?;
            (*s).data.constant = Constant { value };
            if full {
                if bps <= 32 {
                    for i in 0..n { *out.add(i) = value as i32; }
                } else {
                    (*p).side_used = 1;
                    for i in 0..n { *side.add(i) = value; }
                }
            }
        }
        2 => {
            (*s).type_ = 1;
            if bps <= 32 {
                (*s).data.verbatim = Verbatim { data: VerbatimData { int32: residual }, data_type: 0 };
                for i in 0..n { *residual.add(i) = r.i(bps)?; }
                if full { ptr::copy_nonoverlapping(residual, out, n); }
            } else {
                (*s).data.verbatim = Verbatim { data: VerbatimData { int64: side }, data_type: 1 };
                (*p).side_used = 1;
                for i in 0..n { *side.add(i) = r.i64(bps)?; }
            }
        }
        16..=24 => {
            let order = (kind >> 1) & 7;
            if block <= order {
                reject(d, 0);
                return Some(());
            }
            (*s).type_ = 2;
            let f = ptr::addr_of_mut!((*s).data.fixed);
            (*f).order = order;
            (*f).residual = residual;
            for i in 0..order as usize { (*f).warmup[i] = r.i64(bps)?; }
            read_residual(d, r, ch, order, block, ptr::addr_of_mut!((*f).entropy_coding_method))?;
            if state(d) != READ_FRAME { return Some(()); }
            if full {
                let o = order as usize;
                if bps < 33 {
                    for i in 0..o { *out.add(i) = (*f).warmup[i] as i32; }
                    let restore = if bps + order <= 32 { FLAC__fixed_restore_signal }
                        else { FLAC__fixed_restore_signal_wide };
                    restore(residual, block - order, order, out.add(o));
                } else {
                    (*p).side_used = 1;
                    ptr::copy_nonoverlapping((*f).warmup.as_ptr(), side, o);
                    FLAC__fixed_restore_signal_wide_33bit(residual, block - order, order, side.add(o));
                }
            }
        }
        64..=126 => {
            let order = ((kind >> 1) & 31) + 1;
            if block <= order {
                reject(d, 0);
                return Some(());
            }
            (*s).type_ = 3;
            let f = ptr::addr_of_mut!((*s).data.lpc);
            (*f).order = order;
            (*f).residual = residual;
            for i in 0..order as usize { (*f).warmup[i] = r.i64(bps)?; }
            let precision = r.u(4)? + 1;
            if precision == 16 {
                reject(d, 0);
                return Some(());
            }
            (*f).qlp_coeff_precision = precision;
            let shift = r.i(5)?;
            if shift < 0 {
                reject(d, 0);
                return Some(());
            }
            (*f).quantization_level = shift;
            for i in 0..order as usize { (*f).qlp_coeff[i] = r.i(precision)?; }
            read_residual(d, r, ch, order, block, ptr::addr_of_mut!((*f).entropy_coding_method))?;
            if state(d) != READ_FRAME { return Some(()); }
            if full {
                let o = order as usize;
                let coeff = (*f).qlp_coeff.as_ptr();
                if bps <= 32 {
                    for i in 0..o { *out.add(i) = (*f).warmup[i] as i32; }
                    let restore = if FLAC__lpc_max_residual_bps(bps, coeff, order, shift) <= 32 &&
                        FLAC__lpc_max_prediction_before_shift_bps(bps, coeff, order) <= 32 {
                        FLAC__lpc_restore_signal
                    } else {
                        FLAC__lpc_restore_signal_wide
                    };
                    restore(residual, block - order, coeff, order, shift, out.add(o));
                } else {
                    (*p).side_used = 1;
                    ptr::copy_nonoverlapping((*f).warmup.as_ptr(), side, o);
                    FLAC__lpc_restore_signal_wide_33bit(residual, block - order, coeff, order, shift, side.add(o));
                }
            }
        }
        _ => {
            reject(d, 3);
            return Some(());
        }
    }
    if full && wasted != 0 {
        if width < 33 {
            for i in 0..n { *out.add(i) = (*out.add(i)).wrapping_shl(wasted); }
        } else {
            (*p).side_used = 1;
            for i in 0..n { *side.add(i) = (*out.add(i) as i64) << wasted; }
        }
    }
    Some(())
}
unsafe fn undo_channels(p: *mut P, h: FrameHeader) {
    let assignment = h.channel_assignment;
    if assignment == 0 { return; }
    let wide = (*p).side_used != 0;
    for i in 0..h.blocksize as usize {
        let a = (*p).output[0].add(i);
        let b = (*p).output[1].add(i);
        match assignment {
            1 => {
                let side = if wide { *(*p).side.add(i) } else { *b as i64 };
                *b = (*a as i64 - side) as i32;
            }
            2 => {
                let side = if wide { *(*p).side.add(i) } else { *a as i64 };
                *a = (*b as i64 + side) as i32;
            }
            3 if wide => {
                let side = *(*p).side.add(i);
                let mid = ((*a as i64) << 1) | (side & 1);
                *a = ((mid + side) >> 1) as i32;
                *b = ((mid - side) >> 1) as i32;
            }
            3 => {
                let side = *b;
                let mid = (*a).wrapping_shl(1) | (side & 1);
                *a = mid.wrapping_add(side) >> 1;
                *b = mid.wrapping_sub(side) >> 1;
            }
            _ => {}
        }
    }
}
unsafe fn write_frame(d: *mut D, frame: *const FLAC__Frame, buffers: *const *const i32) -> bool {
    let p = (*d).private_;
    (*p).last = *frame;
    (*p).has_last = 1;
    let h = (*frame).header;
    if (*p).indexing != 0 { return true; }
    let write = (*p).write.unwrap();
    if (*p).seeking != 0 {
        (*p).got_frame = 1;
        let sample = h.number.sample_number;
        let target = (*p).target;
        if sample <= target && target < sample.wrapping_add(h.blocksize as u64) {
            (*p).seeking = 0;
            let delta = (target - sample) as u32;
            if delta != 0 {
                let mut shifted: [*const i32; 8] = [ptr::null(); 8];
                for i in 0..h.channels as usize {
                    shifted[i] = (*buffers.add(i)).add(delta as usize);
                    let sub = ptr::addr_of_mut!((*p).last.subframes[i]);
                    (*sub).type_ = 1;
                    (*sub).data.verbatim = Verbatim {
                        data: VerbatimData { int32: shifted[i] }, data_type: 0,
                    };
                }
                (*p).last.header.blocksize -= delta;
                (*p).last.header.number.sample_number = target;
                return write(d, ptr::addr_of!((*p).last), shifted.as_ptr(), (*p).client) == 0;
            }
            return write(d, frame, buffers, (*p).client) == 0;
        }
        return true;
    }
    if (*p).has_info == 0 { (*p).check_md5 = 0; }
    if (*p).check_md5 != 0 && FLAC__MD5Accumulate(ptr::addr_of_mut!((*p).md5), buffers,
        h.channels, h.blocksize, (h.bits_per_sample + 7) / 8) == 0 {
        return false;
    }
    write(d, frame, buffers, (*p).client) == 0
}

struct Silence([*const i32; 8]);
impl Drop for Silence {
    fn drop(&mut self) {
        for p in self.0 { unsafe { free(p.cast_mut().cast()); } }
    }
}
unsafe fn fill_gap(d: *mut D, h: FrameHeader) -> Option<()> {
    let p = (*d).private_;
    let prior = (*p).last.header;
    let prior_end = prior.number.sample_number.wrapping_add(prior.blocksize as u64);
    if prior_end >= h.number.sample_number { return Some(()); }
    if (*p).error_sent == 0 { error(d, 6); }
    if prior.sample_rate != h.sample_rate || prior.channels != h.channels ||
        prior.bits_per_sample != h.bits_per_sample || prior.blocksize < 16 {
        return Some(());
    }
    let mut silence = Silence([ptr::null(); 8]);
    for i in 0..prior.channels as usize {
        silence.0[i] = allocate::<i32>(d, prior.blocksize as usize, true)?;
    }
    let mut missing = ((h.number.sample_number - prior_end) as u32)
        .min(5 * prior.sample_rate).min(50 * prior.blocksize);
    let mut frame: FLAC__Frame = mem::zeroed();
    frame.header = prior;
    while missing != 0 {
        frame.header.number.sample_number = frame.header.number.sample_number
            .wrapping_add(frame.header.blocksize as u64);
        frame.header.blocksize = frame.header.blocksize.min(missing);
        missing -= frame.header.blocksize;
        (*(*d).protected_).blocksize = frame.header.blocksize;
        (*p).samples_decoded = frame.header.number.sample_number.wrapping_add(frame.header.blocksize as u64);
        if !write_frame(d, &frame, silence.0.as_ptr()) {
            set_state(d, ABORTED);
            return None;
        }
    }
    Some(())
}

unsafe fn read_frame(d: *mut D, full: bool) -> Option<bool> {
    let p = (*d).private_;
    let r = Reader((*p).input);
    (*p).side_used = 0;
    let mut crc = 0u16;
    for x in (*p).warmup {
        crc = (crc << 8) ^ FLAC__crc16_table[0][((crc >> 8) as u8 ^ x) as usize];
    }
    FLAC__bitreader_reset_read_crc16(r.0, crc);
    read_header(d, r)?;
    if state(d) == SEARCH_FRAME { return Some(false); }
    let h = (*p).frame.header;
    allocate_output(d, h.blocksize, h.channels, h.bits_per_sample)?;
    for ch in 0..h.channels as usize {
        let side = match h.channel_assignment {
            1 | 3 => ch == 1,
            2 => ch == 0,
            _ => false,
        };
        if read_subframe(d, r, ch, h.bits_per_sample + side as u32, full).is_none() {
            if state(d) == END_STREAM { break; }
            return None;
        }
        if state(d) != READ_FRAME { break; }
    }
    if state(d) != END_STREAM && r.align()? != 0 { reject(d, 0); }
    if state(d) == READ_FRAME {
        let crc = FLAC__bitreader_get_read_crc16(r.0);
        match r.u(16) {
            Some(stored) if crc as u32 == stored => {
                if full {
                    undo_channels(p, h);
                    let shift = 32 - h.bits_per_sample;
                    let min = i32::MIN >> shift;
                    let max = i32::MAX >> shift;
                    for ch in 0..h.channels as usize {
                        for i in 0..h.blocksize as usize {
                            let x = *(*p).output[ch].add(i);
                            if x < min || x > max {
                                reject(d, 5);
                                break;
                            }
                        }
                    }
                }
            }
            Some(_) => reject(d, 2),
            None if state(d) != END_STREAM => return None,
            None => {}
        }
    }
    if (*p).has_last != 0 && state(d) == READ_FRAME && (*p).seeking == 0 && full {
        fill_gap(d, h)?;
    }
    (*p).error_sent = 0;
    let got = if matches!(state(d), SEARCH_FRAME | END_STREAM) {
        if FLAC__bitreader_rewind_to_after_last_seen_framesync(r.0) == 0 && (*p).last_sync != 0 {
            if let Some(seek) = (*p).seek {
                if seek(d, (*p).last_sync, (*p).client) == 1 {
                    set_state(d, SEEK_ERROR);
                    return None;
                }
                if FLAC__bitreader_clear(r.0) == 0 {
                    set_state(d, MEMORY_ERROR);
                    return None;
                }
            }
        }
        false
    } else {
        if (*p).next_fixed != 0 { (*p).fixed = (*p).next_fixed; }
        let q = (*d).protected_;
        (*q).channels = h.channels;
        (*q).channel_assignment = h.channel_assignment;
        (*q).bits_per_sample = h.bits_per_sample;
        (*q).sample_rate = h.sample_rate;
        (*q).blocksize = h.blocksize;
        (*p).samples_decoded = h.number.sample_number.wrapping_add(h.blocksize as u64);
        if full && !write_frame(d, ptr::addr_of!((*p).frame), (*p).output.as_ptr().cast()) {
            set_state(d, ABORTED);
            return None;
        }
        true
    };
    set_state(d, SEARCH_FRAME);
    Some(got)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Process { Single, Metadata, Link, Stream, Skip }
unsafe fn process(d: *mut D, mode: Process) -> c_int {
    loop {
        match state(d) {
            SEARCH_METADATA => {
                if mode == Process::Skip || find_metadata(d).is_none() { return 0; }
            }
            READ_METADATA => {
                if mode == Process::Skip || read_metadata(d).is_none() { return 0; }
                if mode == Process::Single { return 1; }
            }
            SEARCH_FRAME => {
                if mode == Process::Metadata { return 1; }
                if frame_sync(d).is_none() &&
                    (mode != Process::Stream || !matches!(state(d), END_LINK | MEMORY_ERROR)) {
                    return 1;
                }
            }
            READ_FRAME => {
                if mode == Process::Metadata { return 1; }
                match read_frame(d, mode != Process::Skip) {
                    None => return 0,
                    Some(true) if matches!(mode, Process::Single | Process::Skip) => return 1,
                    _ => {}
                }
            }
            END_LINK if mode == Process::Stream => { FLAC__stream_decoder_finish_link(d); }
            END_STREAM | END_LINK | ABORTED => return 1,
            _ => return 0,
        }
    }
}
macro_rules! process_export {
    ($name:ident, $mode:ident) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(d: *mut D) -> c_int { process(d, Process::$mode) }
    };
}
process_export!(FLAC__stream_decoder_process_single, Single);
process_export!(FLAC__stream_decoder_process_until_end_of_metadata, Metadata);
process_export!(FLAC__stream_decoder_process_until_end_of_link, Link);
process_export!(FLAC__stream_decoder_process_until_end_of_stream, Stream);
process_export!(FLAC__stream_decoder_skip_single_frame, Skip);

unsafe fn seek_failed(d: *mut D) -> c_int {
    if !matches!(state(d), MEMORY_ERROR | ABORTED) { set_state(d, SEEK_ERROR); }
    0
}
unsafe fn seek_sample(d: *mut D, length: u64, target: u64) -> c_int {
    let p = (*d).private_;
    let first_frame = (*p).first_frame;
    let info = (*p).info.data.stream_info;
    let total = FLAC__stream_decoder_get_total_samples(d);
    let mut channels = FLAC__stream_decoder_get_channels(d);
    let mut bps = FLAC__stream_decoder_get_bits_per_sample(d);
    if channels == 0 { channels = info.channels; }
    if bps == 0 { bps = info.bits_per_sample; }
    let mut estimate = if info.max_framesize > 0 {
        (info.max_framesize + info.min_framesize) / 2 + 1
    } else {
        let block = if info.min_blocksize == info.max_blocksize && info.min_blocksize > 0 {
            info.min_blocksize
        } else {
            4096
        };
        block * channels * bps / 8 + 64
    };
    let (mut lo, mut hi) = (first_frame, length);
    let (mut ls, mut hs) = (0, if total > 0 { total } else { target });
    if state(d) == SEARCH_FRAME && (*p).samples_decoded != 0 {
        if target < (*p).samples_decoded {
            if FLAC__stream_decoder_get_decode_position(d, &mut hi) != 0 {
                hs = (*p).samples_decoded;
            }
        } else if FLAC__stream_decoder_get_decode_position(d, &mut lo) != 0 {
            ls = (*p).samples_decoded;
        }
    }
    if (*p).has_table != 0 {
        let table = (*p).table.data.seek_table;
        let points = std::slice::from_raw_parts(table.points, table.num_points as usize);
        let valid = |x: &SeekPoint| x.sample_number != u64::MAX && x.frame_samples > 0 &&
            (total == 0 || x.sample_number < total);
        let (mut nlo, mut nhi, mut nls, mut nhs) = (lo, hi, ls, hs);
        if let Some(x) = points.iter().rev().find(|x| valid(x) && x.sample_number <= target) {
            nlo = first_frame.wrapping_add(x.stream_offset);
            nls = x.sample_number;
        }
        if let Some(x) = points.iter().find(|x| valid(x) && x.sample_number > target) {
            nhi = first_frame.wrapping_add(x.stream_offset);
            nhs = x.sample_number;
        }
        if nhi >= nlo { (lo, hi, ls, hs) = (nlo, nhi, nls, nhs); }
    }
    if hs == ls {
        if total != 0 { return seek_failed(d); }
        hs = hs.wrapping_add(1);
    }
    (*p).target = target;
    let mut first_seek = true;
    let mut from_lower = false;
    loop {
        if matches!(state(d), MEMORY_ERROR | ABORTED) { return 0; }
        if ls >= hs || lo > hi || hi >= i64::MAX as u64 || target > hs {
            return seek_failed(d);
        }
        let guess = if from_lower {
            lo as i64
        } else {
            (lo as i64).wrapping_add(
                (target.wrapping_sub(ls) as f64 / (hs - ls) as f64 * (hi - lo) as f64) as i64
            ).wrapping_sub(estimate as i64)
        };
        let pos = guess.min(hi as i64 - 1).max(lo as i64) as u64;
        if (*p).seek.unwrap()(d, pos, (*p).client) != 0 {
            set_state(d, SEEK_ERROR);
            return 0;
        }
        if FLAC__stream_decoder_flush(d) == 0 { return 0; }
        (*p).unparseable = 0;
        if process(d, Process::Single) == 0 || state(d) == ABORTED || (*p).samples_decoded == 0 {
            if state(d) != ABORTED && eof(d) && !from_lower {
                from_lower = true;
                continue;
            }
            return seek_failed(d);
        }
        from_lower = false;
        if (*p).seeking == 0 { return 1; }
        let sample = (*p).last.header.number.sample_number;
        let end = sample.wrapping_add((*p).last.header.blocksize as u64);
        if end >= hs && !first_seek {
            if pos == lo { return seek_failed(d); }
            estimate = if estimate != 0 { estimate.wrapping_mul(2) } else { 16 };
            continue;
        }
        first_seek = false;
        if sample < ls { return seek_failed(d); }
        let bound = if target < sample {
            hs = end;
            &mut hi
        } else {
            ls = end;
            &mut lo
        };
        if FLAC__stream_decoder_get_decode_position(d, bound) == 0 { return seek_failed(d); }
        estimate = ((*bound).wrapping_sub(pos).wrapping_mul(2) / 3 + 16) as u32;
    }
}
unsafe fn may_seek(d: *const D) -> bool {
    matches!(state(d), SEARCH_METADATA | READ_METADATA | SEARCH_FRAME | READ_FRAME | END_STREAM)
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_decoder_seek_absolute(d: *mut D, sample: u64) -> c_int {
    if !may_seek(d) { return 0; }
    let p = (*d).private_;
    if (*p).seek.is_none() { return 0; }
    let total = FLAC__stream_decoder_get_total_samples(d);
    if total > 0 && sample >= total { return 0; }
    (*p).seeking = 1;
    (*p).check_md5 = 0;
    let mut length = 0;
    let result = if (*p).length.unwrap()(d, &mut length, (*p).client) != 0 {
        0
    } else {
        let ready = !matches!(state(d), SEARCH_METADATA | READ_METADATA) ||
            process(d, Process::Metadata) != 0;
        let total = FLAC__stream_decoder_get_total_samples(d);
        if !ready || (total > 0 && sample >= total) { 0 } else { seek_sample(d, length, sample) }
    };
    (*p).seeking = 0;
    result
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__stream_decoder_find_total_samples(d: *mut D) -> u64 {
    if !may_seek(d) { return 0; }
    let p = (*d).private_;
    let (Some(length_cb), Some(seek), Some(_)) = ((*p).length, (*p).seek, (*p).tell) else {
        return 0;
    };
    (*p).seeking = 1;
    (*p).target = u64::MAX;
    let mut length = 0;
    if length_cb(d, &mut length, (*p).client) != 0 {
        (*p).indexing = 0;
        return 0;
    }
    let mut pos = length;
    let mut distance = 1024u64;
    loop {
        if distance > (1 << 24) || pos == 0 { return 0; }
        pos = length.saturating_sub(distance);
        distance *= 2;
        if seek(d, pos, (*p).client) != 0 {
            set_state(d, SEEK_ERROR);
            return 0;
        }
        if FLAC__stream_decoder_flush(d) == 0 { return 0; }
        (*p).got_frame = 0;
        if process(d, Process::Single) == 0 || state(d) == ABORTED {
            seek_failed(d);
            return 0;
        }
        if (*p).got_frame == 0 { continue; }
        if (*p).frame.header.number.sample_number > 0 {
            (*p).fixed = (*p).last.header.blocksize;
            if process(d, Process::Single) == 0 || state(d) == ABORTED {
                seek_failed(d);
                return 0;
            }
            if state(d) == END_STREAM { continue; }
        }
        if process(d, Process::Stream) == 0 { return 0; }
        (*p).seeking = 0;
        return (*p).last.header.number.sample_number.wrapping_add((*p).last.header.blocksize as u64);
    }
}
