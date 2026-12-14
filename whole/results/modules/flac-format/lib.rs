#![crate_type = "cdylib"]
#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

use std::ffi::{c_char, c_int, c_void};
use std::mem::size_of;
use std::ptr;

pub type FLAC__int8 = i8;
pub type FLAC__uint8 = u8;
pub type FLAC__int16 = i16;
pub type FLAC__int32 = i32;
pub type FLAC__int64 = i64;
pub type FLAC__uint16 = u16;
pub type FLAC__uint32 = u32;
pub type FLAC__uint64 = u64;
pub type FLAC__bool = c_int;
pub type FLAC__byte = FLAC__uint8;

macro_rules! c_enum {
    ($name:ident { $($variant:ident = $value:expr),+ $(,)? }) => {
        pub type $name = u32;
        $(pub const $variant: $name = $value;)+
    };
}

c_enum!(FLAC__EntropyCodingMethodType {
    FLAC__ENTROPY_CODING_METHOD_PARTITIONED_RICE = 0,
    FLAC__ENTROPY_CODING_METHOD_PARTITIONED_RICE2 = 1,
});

c_enum!(FLAC__SubframeType {
    FLAC__SUBFRAME_TYPE_CONSTANT = 0,
    FLAC__SUBFRAME_TYPE_VERBATIM = 1,
    FLAC__SUBFRAME_TYPE_FIXED = 2,
    FLAC__SUBFRAME_TYPE_LPC = 3,
});

c_enum!(FLAC__VerbatimSubframeDataType {
    FLAC__VERBATIM_SUBFRAME_DATA_TYPE_INT32 = 0,
    FLAC__VERBATIM_SUBFRAME_DATA_TYPE_INT64 = 1,
});

c_enum!(FLAC__ChannelAssignment {
    FLAC__CHANNEL_ASSIGNMENT_INDEPENDENT = 0,
    FLAC__CHANNEL_ASSIGNMENT_LEFT_SIDE = 1,
    FLAC__CHANNEL_ASSIGNMENT_RIGHT_SIDE = 2,
    FLAC__CHANNEL_ASSIGNMENT_MID_SIDE = 3,
});

c_enum!(FLAC__FrameNumberType {
    FLAC__FRAME_NUMBER_TYPE_FRAME_NUMBER = 0,
    FLAC__FRAME_NUMBER_TYPE_SAMPLE_NUMBER = 1,
});

c_enum!(FLAC__MetadataType {
    FLAC__METADATA_TYPE_STREAMINFO = 0,
    FLAC__METADATA_TYPE_PADDING = 1,
    FLAC__METADATA_TYPE_APPLICATION = 2,
    FLAC__METADATA_TYPE_SEEKTABLE = 3,
    FLAC__METADATA_TYPE_VORBIS_COMMENT = 4,
    FLAC__METADATA_TYPE_CUESHEET = 5,
    FLAC__METADATA_TYPE_PICTURE = 6,
    FLAC__METADATA_TYPE_UNDEFINED = 7,
    FLAC__MAX_METADATA_TYPE = 126,
});

c_enum!(FLAC__StreamMetadata_Picture_Type {
    FLAC__STREAM_METADATA_PICTURE_TYPE_OTHER = 0,
    FLAC__STREAM_METADATA_PICTURE_TYPE_FILE_ICON_STANDARD = 1,
    FLAC__STREAM_METADATA_PICTURE_TYPE_FILE_ICON = 2,
    FLAC__STREAM_METADATA_PICTURE_TYPE_FRONT_COVER = 3,
    FLAC__STREAM_METADATA_PICTURE_TYPE_BACK_COVER = 4,
    FLAC__STREAM_METADATA_PICTURE_TYPE_LEAFLET_PAGE = 5,
    FLAC__STREAM_METADATA_PICTURE_TYPE_MEDIA = 6,
    FLAC__STREAM_METADATA_PICTURE_TYPE_LEAD_ARTIST = 7,
    FLAC__STREAM_METADATA_PICTURE_TYPE_ARTIST = 8,
    FLAC__STREAM_METADATA_PICTURE_TYPE_CONDUCTOR = 9,
    FLAC__STREAM_METADATA_PICTURE_TYPE_BAND = 10,
    FLAC__STREAM_METADATA_PICTURE_TYPE_COMPOSER = 11,
    FLAC__STREAM_METADATA_PICTURE_TYPE_LYRICIST = 12,
    FLAC__STREAM_METADATA_PICTURE_TYPE_RECORDING_LOCATION = 13,
    FLAC__STREAM_METADATA_PICTURE_TYPE_DURING_RECORDING = 14,
    FLAC__STREAM_METADATA_PICTURE_TYPE_DURING_PERFORMANCE = 15,
    FLAC__STREAM_METADATA_PICTURE_TYPE_VIDEO_SCREEN_CAPTURE = 16,
    FLAC__STREAM_METADATA_PICTURE_TYPE_FISH = 17,
    FLAC__STREAM_METADATA_PICTURE_TYPE_ILLUSTRATION = 18,
    FLAC__STREAM_METADATA_PICTURE_TYPE_BAND_LOGOTYPE = 19,
    FLAC__STREAM_METADATA_PICTURE_TYPE_PUBLISHER_LOGOTYPE = 20,
    FLAC__STREAM_METADATA_PICTURE_TYPE_UNDEFINED = 21,
});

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
pub union FLAC__EntropyCodingMethod_Data {
    pub partitioned_rice: FLAC__EntropyCodingMethod_PartitionedRice,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__EntropyCodingMethod {
    pub r#type: FLAC__EntropyCodingMethodType,
    pub data: FLAC__EntropyCodingMethod_Data,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__Subframe_Constant {
    pub value: i64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union FLAC__Subframe_Verbatim_Data {
    pub int32: *const i32,
    pub int64: *const i64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__Subframe_Verbatim {
    pub data: FLAC__Subframe_Verbatim_Data,
    pub data_type: FLAC__VerbatimSubframeDataType,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__Subframe_Fixed {
    pub entropy_coding_method: FLAC__EntropyCodingMethod,
    pub order: u32,
    pub warmup: [i64; 4],
    pub residual: *const i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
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
#[derive(Clone, Copy)]
pub union FLAC__Subframe_Data {
    pub constant: FLAC__Subframe_Constant,
    pub fixed: FLAC__Subframe_Fixed,
    pub lpc: FLAC__Subframe_LPC,
    pub verbatim: FLAC__Subframe_Verbatim,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__Subframe {
    pub r#type: FLAC__SubframeType,
    pub data: FLAC__Subframe_Data,
    pub wasted_bits: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union FLAC__FrameHeader_Number {
    pub frame_number: u32,
    pub sample_number: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__FrameHeader {
    pub blocksize: u32,
    pub sample_rate: u32,
    pub channels: u32,
    pub channel_assignment: FLAC__ChannelAssignment,
    pub bits_per_sample: u32,
    pub number_type: FLAC__FrameNumberType,
    pub number: FLAC__FrameHeader_Number,
    pub crc: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__FrameFooter {
    pub crc: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__Frame {
    pub header: FLAC__FrameHeader,
    pub subframes: [FLAC__Subframe; 8],
    pub footer: FLAC__FrameFooter,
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
    pub md5sum: [FLAC__byte; 16],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__StreamMetadata_Padding {
    pub dummy: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__StreamMetadata_Application {
    pub id: [FLAC__byte; 4],
    pub data: *mut FLAC__byte,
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
    pub entry: *mut FLAC__byte,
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
    pub number: FLAC__byte,
}

#[repr(C)]
pub struct FLAC__StreamMetadata_CueSheet_Track {
    pub offset: u64,
    pub number: FLAC__byte,
    pub isrc: [c_char; 13],
    // Storage for the adjacent C bitfields `type` and `pre_emphasis`.
    #[cfg(not(target_os = "windows"))]
    pub flags: u8,
    #[cfg(target_os = "windows")]
    pub flags: u32,
    pub num_indices: FLAC__byte,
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
    pub r#type: FLAC__StreamMetadata_Picture_Type,
    pub mime_type: *mut c_char,
    pub description: *mut FLAC__byte,
    pub width: u32,
    pub height: u32,
    pub depth: u32,
    pub colors: u32,
    pub data_length: u32,
    pub data: *mut FLAC__byte,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__StreamMetadata_Unknown {
    pub data: *mut FLAC__byte,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union FLAC__StreamMetadata_Data {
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
#[derive(Clone, Copy)]
pub struct FLAC__StreamMetadata {
    pub r#type: FLAC__MetadataType,
    pub is_last: FLAC__bool,
    pub length: u32,
    pub data: FLAC__StreamMetadata_Data,
}

#[no_mangle]
pub static mut FLAC__VERSION_STRING: *const c_char = c"1.5.0".as_ptr();

#[no_mangle]
pub static mut FLAC__VENDOR_STRING: *const c_char =
    c"reference libFLAC 1.5.0 20250211".as_ptr();

#[no_mangle]
pub static FLAC__STREAM_SYNC_STRING: [FLAC__byte; 4] = *b"fLaC";

#[no_mangle]
pub static FLAC__STREAM_METADATA_SEEKPOINT_PLACEHOLDER: u64 = u64::MAX;

macro_rules! export_u32 {
    ($($name:ident = $value:expr;)+) => {
        $(
            #[no_mangle]
            pub static $name: u32 = $value;
        )+
    };
}

export_u32! {
    FLAC__STREAM_SYNC = 0x664C6143;
    FLAC__STREAM_SYNC_LEN = 32;

    FLAC__STREAM_METADATA_STREAMINFO_MIN_BLOCK_SIZE_LEN = 16;
    FLAC__STREAM_METADATA_STREAMINFO_MAX_BLOCK_SIZE_LEN = 16;
    FLAC__STREAM_METADATA_STREAMINFO_MIN_FRAME_SIZE_LEN = 24;
    FLAC__STREAM_METADATA_STREAMINFO_MAX_FRAME_SIZE_LEN = 24;
    FLAC__STREAM_METADATA_STREAMINFO_SAMPLE_RATE_LEN = 20;
    FLAC__STREAM_METADATA_STREAMINFO_CHANNELS_LEN = 3;
    FLAC__STREAM_METADATA_STREAMINFO_BITS_PER_SAMPLE_LEN = 5;
    FLAC__STREAM_METADATA_STREAMINFO_TOTAL_SAMPLES_LEN = 36;
    FLAC__STREAM_METADATA_STREAMINFO_MD5SUM_LEN = 128;
    FLAC__STREAM_METADATA_APPLICATION_ID_LEN = 32;
    FLAC__STREAM_METADATA_SEEKPOINT_SAMPLE_NUMBER_LEN = 64;
    FLAC__STREAM_METADATA_SEEKPOINT_STREAM_OFFSET_LEN = 64;
    FLAC__STREAM_METADATA_SEEKPOINT_FRAME_SAMPLES_LEN = 16;
    FLAC__STREAM_METADATA_VORBIS_COMMENT_ENTRY_LENGTH_LEN = 32;
    FLAC__STREAM_METADATA_VORBIS_COMMENT_NUM_COMMENTS_LEN = 32;
    FLAC__STREAM_METADATA_CUESHEET_INDEX_OFFSET_LEN = 64;
    FLAC__STREAM_METADATA_CUESHEET_INDEX_NUMBER_LEN = 8;
    FLAC__STREAM_METADATA_CUESHEET_INDEX_RESERVED_LEN = 3 * 8;
    FLAC__STREAM_METADATA_CUESHEET_TRACK_OFFSET_LEN = 64;
    FLAC__STREAM_METADATA_CUESHEET_TRACK_NUMBER_LEN = 8;
    FLAC__STREAM_METADATA_CUESHEET_TRACK_ISRC_LEN = 12 * 8;
    FLAC__STREAM_METADATA_CUESHEET_TRACK_TYPE_LEN = 1;
    FLAC__STREAM_METADATA_CUESHEET_TRACK_PRE_EMPHASIS_LEN = 1;
    FLAC__STREAM_METADATA_CUESHEET_TRACK_RESERVED_LEN = 6 + 13 * 8;
    FLAC__STREAM_METADATA_CUESHEET_TRACK_NUM_INDICES_LEN = 8;
    FLAC__STREAM_METADATA_CUESHEET_MEDIA_CATALOG_NUMBER_LEN = 128 * 8;
    FLAC__STREAM_METADATA_CUESHEET_LEAD_IN_LEN = 64;
    FLAC__STREAM_METADATA_CUESHEET_IS_CD_LEN = 1;
    FLAC__STREAM_METADATA_CUESHEET_RESERVED_LEN = 7 + 258 * 8;
    FLAC__STREAM_METADATA_CUESHEET_NUM_TRACKS_LEN = 8;
    FLAC__STREAM_METADATA_PICTURE_TYPE_LEN = 32;
    FLAC__STREAM_METADATA_PICTURE_MIME_TYPE_LENGTH_LEN = 32;
    FLAC__STREAM_METADATA_PICTURE_DESCRIPTION_LENGTH_LEN = 32;
    FLAC__STREAM_METADATA_PICTURE_WIDTH_LEN = 32;
    FLAC__STREAM_METADATA_PICTURE_HEIGHT_LEN = 32;
    FLAC__STREAM_METADATA_PICTURE_DEPTH_LEN = 32;
    FLAC__STREAM_METADATA_PICTURE_COLORS_LEN = 32;
    FLAC__STREAM_METADATA_PICTURE_DATA_LENGTH_LEN = 32;
    FLAC__STREAM_METADATA_IS_LAST_LEN = 1;
    FLAC__STREAM_METADATA_TYPE_LEN = 7;
    FLAC__STREAM_METADATA_LENGTH_LEN = 24;

    FLAC__FRAME_HEADER_SYNC = 0x3ffe;
    FLAC__FRAME_HEADER_SYNC_LEN = 14;
    FLAC__FRAME_HEADER_RESERVED_LEN = 1;
    FLAC__FRAME_HEADER_BLOCKING_STRATEGY_LEN = 1;
    FLAC__FRAME_HEADER_BLOCK_SIZE_LEN = 4;
    FLAC__FRAME_HEADER_SAMPLE_RATE_LEN = 4;
    FLAC__FRAME_HEADER_CHANNEL_ASSIGNMENT_LEN = 4;
    FLAC__FRAME_HEADER_BITS_PER_SAMPLE_LEN = 3;
    FLAC__FRAME_HEADER_ZERO_PAD_LEN = 1;
    FLAC__FRAME_HEADER_CRC_LEN = 8;
    FLAC__FRAME_FOOTER_CRC_LEN = 16;

    FLAC__ENTROPY_CODING_METHOD_TYPE_LEN = 2;
    FLAC__ENTROPY_CODING_METHOD_PARTITIONED_RICE_ORDER_LEN = 4;
    FLAC__ENTROPY_CODING_METHOD_PARTITIONED_RICE_PARAMETER_LEN = 4;
    FLAC__ENTROPY_CODING_METHOD_PARTITIONED_RICE2_PARAMETER_LEN = 5;
    FLAC__ENTROPY_CODING_METHOD_PARTITIONED_RICE_RAW_LEN = 5;
    FLAC__ENTROPY_CODING_METHOD_PARTITIONED_RICE_ESCAPE_PARAMETER = 15;
    FLAC__ENTROPY_CODING_METHOD_PARTITIONED_RICE2_ESCAPE_PARAMETER = 31;

    FLAC__SUBFRAME_LPC_QLP_COEFF_PRECISION_LEN = 4;
    FLAC__SUBFRAME_LPC_QLP_SHIFT_LEN = 5;
    FLAC__SUBFRAME_ZERO_PAD_LEN = 1;
    FLAC__SUBFRAME_TYPE_LEN = 6;
    FLAC__SUBFRAME_WASTED_BITS_FLAG_LEN = 1;
    FLAC__SUBFRAME_TYPE_CONSTANT_BYTE_ALIGNED_MASK = 0x00;
    FLAC__SUBFRAME_TYPE_VERBATIM_BYTE_ALIGNED_MASK = 0x02;
    FLAC__SUBFRAME_TYPE_FIXED_BYTE_ALIGNED_MASK = 0x10;
    FLAC__SUBFRAME_TYPE_LPC_BYTE_ALIGNED_MASK = 0x40;
}

#[repr(transparent)]
pub struct CStringPointers<const N: usize>(pub [*const c_char; N]);

// Every exported immutable pointer table refers only to static C strings.
unsafe impl<const N: usize> Sync for CStringPointers<N> {}

macro_rules! export_strings {
    ($name:ident, $n:expr; $($value:literal),+ $(,)?) => {
        #[no_mangle]
        pub static $name: CStringPointers<$n> = CStringPointers([
            $(concat!($value, "\0").as_ptr().cast::<c_char>()),+
        ]);
    };
}

export_strings!(FLAC__EntropyCodingMethodTypeString, 2;
    "PARTITIONED_RICE",
    "PARTITIONED_RICE2",
);

export_strings!(FLAC__SubframeTypeString, 4;
    "CONSTANT",
    "VERBATIM",
    "FIXED",
    "LPC",
);

export_strings!(FLAC__ChannelAssignmentString, 4;
    "INDEPENDENT",
    "LEFT_SIDE",
    "RIGHT_SIDE",
    "MID_SIDE",
);

export_strings!(FLAC__FrameNumberTypeString, 2;
    "FRAME_NUMBER_TYPE_FRAME_NUMBER",
    "FRAME_NUMBER_TYPE_SAMPLE_NUMBER",
);

export_strings!(FLAC__MetadataTypeString, 7;
    "STREAMINFO",
    "PADDING",
    "APPLICATION",
    "SEEKTABLE",
    "VORBIS_COMMENT",
    "CUESHEET",
    "PICTURE",
);

export_strings!(FLAC__StreamMetadata_Picture_TypeString, 21;
    "Other",
    "32x32 pixels 'file icon' (PNG only)",
    "Other file icon",
    "Cover (front)",
    "Cover (back)",
    "Leaflet page",
    "Media (e.g. label side of CD)",
    "Lead artist/lead performer/soloist",
    "Artist/performer",
    "Conductor",
    "Band/Orchestra",
    "Composer",
    "Lyricist/text writer",
    "Recording Location",
    "During recording",
    "During performance",
    "Movie/video screen capture",
    "A bright coloured fish",
    "Illustration",
    "Band/artist logotype",
    "Publisher/Studio logotype",
);

extern "C" {
    fn realloc(allocation: *mut c_void, size: usize) -> *mut c_void;
    fn free(allocation: *mut c_void);
    fn qsort(
        base: *mut c_void,
        count: usize,
        size: usize,
        compare: unsafe extern "C" fn(*const c_void, *const c_void) -> c_int,
    );

    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    fn __assert_fail(
        assertion: *const c_char,
        file: *const c_char,
        line: u32,
        function: *const c_char,
    ) -> !;
}

#[cold]
fn assertion_failed(
    assertion: &'static std::ffi::CStr,
    line: u32,
    function: &'static std::ffi::CStr,
) -> ! {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        __assert_fail(
            assertion.as_ptr(),
            c"src/libFLAC/format.c".as_ptr(),
            line,
            function.as_ptr(),
        )
    }

    #[cfg(not(all(target_os = "linux", target_env = "gnu")))]
    {
        eprintln!(
            "src/libFLAC/format.c:{line}: {}: Assertion `{}` failed.",
            function.to_string_lossy(),
            assertion.to_string_lossy(),
        );
        std::process::abort()
    }
}

macro_rules! format_assert {
    ($condition:expr, $text:literal, $line:literal, $function:ident) => {
        if !$condition {
            assertion_failed(
                $text,
                $line,
                std::ffi::CStr::from_bytes_with_nul(
                    concat!(stringify!($function), "\0").as_bytes(),
                )
                .unwrap(),
            );
        }
    };
}

#[no_mangle]
pub extern "C" fn FLAC__format_sample_rate_is_valid(sample_rate: u32) -> FLAC__bool {
    (sample_rate <= 1_048_575) as FLAC__bool
}

#[no_mangle]
pub extern "C" fn FLAC__format_blocksize_is_subset(
    blocksize: u32,
    sample_rate: u32,
) -> FLAC__bool {
    (blocksize <= 16_384 && (sample_rate > 48_000 || blocksize <= 4_608)) as FLAC__bool
}

#[no_mangle]
pub extern "C" fn FLAC__format_sample_rate_is_subset(sample_rate: u32) -> FLAC__bool {
    const LIMIT: u32 = 1 << 16;
    (FLAC__format_sample_rate_is_valid(sample_rate) != 0
        && sample_rate < LIMIT * 10
        && (sample_rate < LIMIT || sample_rate % 10 == 0)) as FLAC__bool
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__format_seektable_is_legal(
    seek_table: *const FLAC__StreamMetadata_SeekTable,
) -> FLAC__bool {
    format_assert!(
        !seek_table.is_null(),
        c"0 != seek_table",
        248,
        FLAC__format_seektable_is_legal
    );

    let count = (*seek_table).num_points;
    if u64::from(count) * 18 >= (1_u64 << FLAC__STREAM_METADATA_LENGTH_LEN) {
        return 0;
    }
    if count == 0 {
        return 1;
    }

    let points = (*seek_table).points;
    let mut previous = (*points).sample_number;
    for i in 1..count as usize {
        let sample = (*points.add(i)).sample_number;
        if sample != FLAC__STREAM_METADATA_SEEKPOINT_PLACEHOLDER && sample <= previous {
            return 0;
        }
        previous = sample;
    }
    1
}

unsafe extern "C" fn seekpoint_compare(left: *const c_void, right: *const c_void) -> c_int {
    use std::cmp::Ordering;
    let left = (*left.cast::<FLAC__StreamMetadata_SeekPoint>()).sample_number;
    let right = (*right.cast::<FLAC__StreamMetadata_SeekPoint>()).sample_number;
    match left.cmp(&right) {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__format_seektable_sort(
    seek_table: *mut FLAC__StreamMetadata_SeekTable,
) -> u32 {
    format_assert!(
        !seek_table.is_null(),
        c"0 != seek_table",
        286,
        FLAC__format_seektable_sort
    );

    let count = (*seek_table).num_points as usize;
    if count == 0 {
        return 0;
    }

    let points = (*seek_table).points;
    qsort(
        points.cast(),
        count,
        size_of::<FLAC__StreamMetadata_SeekPoint>(),
        seekpoint_compare,
    );

    let mut kept = 0;
    for i in 0..count {
        let src = points.add(i);
        let sample = (*src).sample_number;
        if kept != 0
            && sample != FLAC__STREAM_METADATA_SEEKPOINT_PLACEHOLDER
            && sample == (*points.add(kept - 1)).sample_number
        {
            continue;
        }
        if kept != i {
            ptr::copy_nonoverlapping(src, points.add(kept), 1);
        }
        kept += 1;
    }

    for i in kept..count {
        let point = points.add(i);
        (*point).sample_number = FLAC__STREAM_METADATA_SEEKPOINT_PLACEHOLDER;
        (*point).stream_offset = 0;
        (*point).frame_samples = 0;
    }
    kept as u32
}

// The upstream predicate accepts legacy five- and six-byte forms, as well as
// some four-byte forms beyond the Unicode scalar range. For a C string the
// caller uses usize::MAX: a NUL cannot pass a continuation-byte check.
unsafe fn utf8len(p: *const FLAC__byte, available: usize) -> usize {
    let lead = *p;
    let width = match lead {
        0x00..=0x7F => return 1,
        0xC2..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF7 => 4,
        0xF8..=0xFB => 5,
        0xFC..=0xFD => 6,
        _ => return 0,
    };
    if width > available {
        return 0;
    }

    let second = *p.add(1);
    if second & 0xC0 != 0x80
        || match lead {
            0xE0 => second & 0xE0 == 0x80,
            0xED => second & 0xE0 == 0xA0,
            0xF0 => second & 0xF0 == 0x80,
            0xF8 => second & 0xF8 == 0x80,
            0xFC => second & 0xFC == 0x80,
            _ => false,
        }
    {
        return 0;
    }

    for i in 2..width {
        let byte = *p.add(i);
        if byte & 0xC0 != 0x80 {
            return 0;
        }
        if i == 2 && lead == 0xEF && second == 0xBF && byte & 0xFE == 0xBE {
            return 0;
        }
    }
    width
}

unsafe fn utf8_c_string_is_legal(mut value: *const FLAC__byte) -> bool {
    while *value != 0 {
        let width = utf8len(value, usize::MAX);
        if width == 0 {
            return false;
        }
        value = value.add(width);
    }
    true
}

unsafe fn utf8_buffer_is_legal(mut value: *const FLAC__byte, mut length: usize) -> bool {
    while length != 0 {
        let width = utf8len(value, length);
        if width == 0 {
            return false;
        }
        value = value.add(width);
        length -= width;
    }
    true
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__format_vorbiscomment_entry_name_is_legal(
    name: *const c_char,
) -> FLAC__bool {
    let mut name = name.cast::<u8>();
    while *name != 0 {
        let byte = *name;
        if !(0x20..=0x7D).contains(&byte) || byte == b'=' {
            return 0;
        }
        name = name.add(1);
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__format_vorbiscomment_entry_value_is_legal(
    value: *const FLAC__byte,
    length: u32,
) -> FLAC__bool {
    let legal = if length == u32::MAX {
        utf8_c_string_is_legal(value)
    } else {
        utf8_buffer_is_legal(value, length as usize)
    };
    legal as FLAC__bool
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__format_vorbiscomment_entry_is_legal(
    entry: *const FLAC__byte,
    length: u32,
) -> FLAC__bool {
    let length = length as usize;
    for i in 0..length {
        let byte = *entry.add(i);
        if byte == b'=' {
            return utf8_buffer_is_legal(entry.add(i + 1), length - i - 1) as FLAC__bool;
        }
        if !(0x20..=0x7D).contains(&byte) {
            return 0;
        }
    }
    0
}

unsafe fn reject(
    violation: *mut *const c_char,
    message: &'static std::ffi::CStr,
) -> FLAC__bool {
    if !violation.is_null() {
        *violation = message.as_ptr();
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__format_cuesheet_is_legal(
    cue_sheet: *const FLAC__StreamMetadata_CueSheet,
    check_cd_da_subset: FLAC__bool,
    violation: *mut *const c_char,
) -> FLAC__bool {
    let check_cd = check_cd_da_subset != 0;
    if check_cd {
        let lead_in = (*cue_sheet).lead_in;
        if lead_in < 2 * 44_100 {
            return reject(
                violation,
                c"CD-DA cue sheet must have a lead-in length of at least 2 seconds",
            );
        }
        if lead_in % 588 != 0 {
            return reject(
                violation,
                c"CD-DA cue sheet lead-in length must be evenly divisible by 588 samples",
            );
        }
    }

    let count = (*cue_sheet).num_tracks as usize;
    if count == 0 {
        return reject(violation, c"cue sheet must have at least one track (the lead-out)");
    }

    let tracks = (*cue_sheet).tracks;
    if check_cd && (*tracks.add(count - 1)).number != 170 {
        return reject(
            violation,
            c"CD-DA cue sheet must have a lead-out track number 170 (0xAA)",
        );
    }

    for i in 0..count {
        let track = tracks.add(i);
        let lead_out = i == count - 1;
        let number = (*track).number;

        if number == 0 {
            return reject(violation, c"cue sheet may not have a track number 0");
        }

        if check_cd {
            if number > 99 && number != 170 {
                return reject(violation, c"CD-DA cue sheet track number must be 1-99 or 170");
            }
            if (*track).offset % 588 != 0 {
                return reject(
                    violation,
                    if lead_out {
                        c"CD-DA cue sheet lead-out offset must be evenly divisible by 588 samples"
                    } else {
                        c"CD-DA cue sheet track offset must be evenly divisible by 588 samples"
                    },
                );
            }
        }

        let index_count = (*track).num_indices as usize;
        if index_count == 0 {
            if !lead_out {
                return reject(violation, c"cue sheet track must have at least one index point");
            }
            continue;
        }

        let indices = (*track).indices;
        if !lead_out && (*indices).number > 1 {
            return reject(violation, c"cue sheet track's first index number must be 0 or 1");
        }

        for j in 0..index_count {
            let index = indices.add(j);
            if check_cd && (*index).offset % 588 != 0 {
                return reject(
                    violation,
                    c"CD-DA cue sheet track index offset must be evenly divisible by 588 samples",
                );
            }
            if j != 0
                && u32::from((*index).number) != u32::from((*indices.add(j - 1)).number) + 1
            {
                return reject(violation, c"cue sheet track index numbers must increase by 1");
            }
        }
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__format_picture_is_legal(
    picture: *const FLAC__StreamMetadata_Picture,
    violation: *mut *const c_char,
) -> FLAC__bool {
    let mut mime = (*picture).mime_type.cast::<u8>();
    while *mime != 0 {
        if !(0x20..=0x7E).contains(&*mime) {
            return reject(
                violation,
                c"MIME type string must contain only printable ASCII characters (0x20-0x7e)",
            );
        }
        mime = mime.add(1);
    }

    if !utf8_c_string_is_legal((*picture).description) {
        return reject(violation, c"description string must be valid UTF-8");
    }
    1
}

#[no_mangle]
pub extern "C" fn FLAC__format_get_max_rice_partition_order_from_blocksize(
    blocksize: u32,
) -> u32 {
    blocksize.trailing_zeros().min(15)
}

#[no_mangle]
pub extern "C" fn FLAC__format_get_max_rice_partition_order_from_blocksize_limited_max_and_predictor_order(
    limit: u32,
    blocksize: u32,
    predictor_order: u32,
) -> u32 {
    let mut order = limit.min(u32::BITS - 1);
    while order > 0 && (blocksize >> order) <= predictor_order {
        order -= 1;
    }

    format_assert!(
        (order == 0 && blocksize >= predictor_order)
            || (order > 0 && (blocksize >> order) > predictor_order),
        c"(max_rice_partition_order == 0 && blocksize >= predictor_order) || (max_rice_partition_order > 0 && blocksize >> max_rice_partition_order > predictor_order)",
        557,
        FLAC__format_get_max_rice_partition_order_from_blocksize_limited_max_and_predictor_order
    );
    order
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__format_entropy_coding_method_partitioned_rice_contents_init(
    object: *mut FLAC__EntropyCodingMethod_PartitionedRiceContents,
) {
    format_assert!(
        !object.is_null(),
        c"0 != object",
        567,
        FLAC__format_entropy_coding_method_partitioned_rice_contents_init
    );

    (*object).parameters = ptr::null_mut();
    (*object).raw_bits = ptr::null_mut();
    (*object).capacity_by_order = 0;
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__format_entropy_coding_method_partitioned_rice_contents_clear(
    object: *mut FLAC__EntropyCodingMethod_PartitionedRiceContents,
) {
    format_assert!(
        !object.is_null(),
        c"0 != object",
        576,
        FLAC__format_entropy_coding_method_partitioned_rice_contents_clear
    );

    if !(*object).parameters.is_null() {
        free((*object).parameters.cast());
    }
    if !(*object).raw_bits.is_null() {
        free((*object).raw_bits.cast());
    }
    FLAC__format_entropy_coding_method_partitioned_rice_contents_init(object);
}

unsafe fn safe_realloc_(allocation: *mut c_void, size: usize) -> *mut c_void {
    let replacement = realloc(allocation, size.max(1));
    if replacement.is_null() {
        free(allocation);
    }
    replacement
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__format_entropy_coding_method_partitioned_rice_contents_ensure_size(
    object: *mut FLAC__EntropyCodingMethod_PartitionedRiceContents,
    max_partition_order: u32,
) -> FLAC__bool {
    format_assert!(
        !object.is_null(),
        c"0 != object",
        592,
        FLAC__format_entropy_coding_method_partitioned_rice_contents_ensure_size
    );

    if (*object).capacity_by_order < max_partition_order
        || (*object).parameters.is_null()
        || (*object).raw_bits.is_null()
    {
        let Some(count) = 1_usize.checked_shl(max_partition_order) else {
            return 0;
        };
        let Some(size) = size_of::<u32>().checked_mul(count) else {
            return 0;
        };
        if size > isize::MAX as usize {
            return 0;
        }

        (*object).parameters = safe_realloc_((*object).parameters.cast(), size).cast();
        if (*object).parameters.is_null() {
            return 0;
        }

        (*object).raw_bits = safe_realloc_((*object).raw_bits.cast(), size).cast();
        if (*object).raw_bits.is_null() {
            return 0;
        }

        ptr::write_bytes((*object).raw_bits, 0, count);
        (*object).capacity_by_order = max_partition_order;
    }
    1
}
