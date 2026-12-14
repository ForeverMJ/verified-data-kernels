#![crate_type = "cdylib"]
#![allow(non_snake_case)]

use std::ffi::{c_char, c_int, c_void, CStr};
use std::mem::size_of;
use std::ptr::{self, addr_of, addr_of_mut, null_mut};

pub type FlacBool = c_int;
pub type MetadataType = u32;

const STREAMINFO: MetadataType = 0;
const PADDING: MetadataType = 1;
const APPLICATION: MetadataType = 2;
const SEEKTABLE: MetadataType = 3;
const VORBIS_COMMENT: MetadataType = 4;
const CUESHEET: MetadataType = 5;
const PICTURE: MetadataType = 6;
const MAX_METADATA_TYPE: MetadataType = 126;

const APPLICATION_ID_BYTES: u32 = 4;
const SEEKPOINT_BYTES: u32 = 18;
const METADATA_HEADER_BYTES: u32 = 4;
const MAX_BLOCK_LENGTH: u64 = (1 << 24) - 1;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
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
pub struct Padding {
    pub dummy: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Application {
    pub id: [u8; 4],
    pub data: *mut u8,
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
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
pub struct VorbisEntry {
    pub length: u32,
    pub entry: *mut u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct VorbisComment {
    pub vendor_string: VorbisEntry,
    pub num_comments: u32,
    pub comments: *mut VorbisEntry,
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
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
    // The pinned host packs type and pre_emphasis into bits 0 and 1.
    pub flags: u8,
    pub num_indices: u8,
    pub indices: *mut CueIndex,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CueSheet {
    pub media_catalog_number: [c_char; 129],
    pub lead_in: u64,
    pub is_cd: FlacBool,
    pub num_tracks: u32,
    pub tracks: *mut CueTrack,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Picture {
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
pub struct Unknown {
    pub data: *mut u8,
}

#[repr(C)]
pub union MetadataData {
    pub stream_info: StreamInfo,
    pub padding: Padding,
    pub application: Application,
    pub seek_table: SeekTable,
    pub vorbis_comment: VorbisComment,
    pub cue_sheet: CueSheet,
    pub picture: Picture,
    pub unknown: Unknown,
}

#[repr(C)]
pub struct Metadata {
    pub r#type: MetadataType,
    pub is_last: FlacBool,
    pub length: u32,
    pub data: MetadataData,
}

const _: () = {
    assert!(size_of::<SeekPoint>() == 24);
    assert!(size_of::<CueIndex>() == 16);
    assert!(size_of::<CueTrack>() == 32);
    assert!(std::mem::offset_of!(CueTrack, flags) == 22);
    assert!(std::mem::offset_of!(CueTrack, num_indices) == 23);
    assert!(std::mem::offset_of!(CueTrack, indices) == 24);
    assert!(size_of::<CueSheet>() == 160);
    assert!(std::mem::offset_of!(Metadata, data) == 16);
    assert!(size_of::<Metadata>() == 176);
};

#[repr(C)]
struct BitWriter {
    _opaque: [u8; 0],
}

#[repr(C)]
struct StreamDecoder {
    _opaque: [u8; 0],
}

#[repr(C)]
struct Frame {
    _opaque: [u8; 0],
}

type ReadCallback =
    unsafe extern "C" fn(*const StreamDecoder, *mut u8, *mut usize, *mut c_void) -> u32;
type SeekCallback = unsafe extern "C" fn(*const StreamDecoder, u64, *mut c_void) -> u32;
type TellCallback = unsafe extern "C" fn(*const StreamDecoder, *mut u64, *mut c_void) -> u32;
type LengthCallback = TellCallback;
type EofCallback = unsafe extern "C" fn(*const StreamDecoder, *mut c_void) -> FlacBool;
type WriteCallback =
    unsafe extern "C" fn(*const StreamDecoder, *const Frame, *const *const i32, *mut c_void) -> u32;
type MetadataCallback = unsafe extern "C" fn(*const StreamDecoder, *const Metadata, *mut c_void);
type ErrorCallback = unsafe extern "C" fn(*const StreamDecoder, u32, *mut c_void);

extern "C" {
    fn malloc(bytes: usize) -> *mut c_void;
    fn calloc(count: usize, bytes: usize) -> *mut c_void;
    fn realloc(p: *mut c_void, bytes: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn memcmp(a: *const c_void, b: *const c_void, bytes: usize) -> c_int;
    fn strcmp(a: *const c_char, b: *const c_char) -> c_int;
    fn strncasecmp(a: *const c_char, b: *const c_char, bytes: usize) -> c_int;

    // These symbols are supplied by the companion FLAC modules.
    static FLAC__VENDOR_STRING: *const c_char;
    static FLAC__STREAM_METADATA_SEEKPOINT_PLACEHOLDER: u64;

    fn FLAC__format_seektable_is_legal(table: *const SeekTable) -> FlacBool;
    fn FLAC__format_seektable_sort(table: *mut SeekTable) -> u32;
    fn FLAC__format_cuesheet_is_legal(
        sheet: *const CueSheet,
        check_cd_da_subset: FlacBool,
        violation: *mut *const c_char,
    ) -> FlacBool;
    fn FLAC__format_picture_is_legal(
        picture: *const Picture,
        violation: *mut *const c_char,
    ) -> FlacBool;
    fn FLAC__format_vorbiscomment_entry_name_is_legal(name: *const c_char) -> FlacBool;
    fn FLAC__format_vorbiscomment_entry_value_is_legal(value: *const u8, length: u32) -> FlacBool;
    fn FLAC__format_vorbiscomment_entry_is_legal(entry: *const u8, length: u32) -> FlacBool;

    fn FLAC__bitwriter_new() -> *mut BitWriter;
    fn FLAC__bitwriter_init(writer: *mut BitWriter) -> FlacBool;
    fn FLAC__bitwriter_delete(writer: *mut BitWriter);
    fn FLAC__bitwriter_get_buffer(
        writer: *mut BitWriter,
        buffer: *mut *const u8,
        bytes: *mut usize,
    ) -> FlacBool;
    fn FLAC__add_metadata_block(
        object: *const Metadata,
        writer: *mut BitWriter,
        is_last: FlacBool,
    ) -> FlacBool;

    fn FLAC__stream_decoder_new() -> *mut StreamDecoder;
    fn FLAC__stream_decoder_delete(decoder: *mut StreamDecoder);
    fn FLAC__stream_decoder_set_md5_checking(
        decoder: *mut StreamDecoder,
        enabled: FlacBool,
    ) -> FlacBool;
    fn FLAC__stream_decoder_set_metadata_respond_all(decoder: *mut StreamDecoder) -> FlacBool;
    fn FLAC__stream_decoder_init_stream(
        decoder: *mut StreamDecoder,
        read: Option<ReadCallback>,
        seek: Option<SeekCallback>,
        tell: Option<TellCallback>,
        length: Option<LengthCallback>,
        eof: Option<EofCallback>,
        write: Option<WriteCallback>,
        metadata: Option<MetadataCallback>,
        error: Option<ErrorCallback>,
        client_data: *mut c_void,
    ) -> u32;
    fn FLAC__stream_decoder_process_until_end_of_metadata(
        decoder: *mut StreamDecoder,
    ) -> FlacBool;
    fn FLAC__stream_decoder_get_state(decoder: *const StreamDecoder) -> u32;
    fn FLAC__stream_decoder_finish(decoder: *mut StreamDecoder) -> FlacBool;
}

unsafe fn release<T>(p: *mut T) {
    free(p.cast());
}

unsafe fn release_slot<T>(p: &mut *mut T) {
    release(*p);
    *p = null_mut();
}

unsafe fn c_len(p: *const c_char) -> usize {
    CStr::from_ptr(p).to_bytes().len()
}

unsafe fn duplicate<T: Copy>(from: *const T, n: usize) -> *mut T {
    let Some(bytes) = n.checked_mul(size_of::<T>()) else {
        return null_mut();
    };
    let p = malloc(bytes.max(1)).cast::<T>();
    if !p.is_null() && n != 0 {
        ptr::copy_nonoverlapping(from, p, n);
    }
    p
}

unsafe fn copy_blob(to: &mut *mut u8, from: *const u8, n: u32) -> bool {
    if n == 0 || from.is_null() {
        *to = null_mut();
        return true;
    }
    let p = duplicate(from, n as usize);
    if p.is_null() {
        return false;
    }
    *to = p;
    true
}

unsafe fn replace_blob(to: &mut *mut u8, from: *mut u8, n: u32, copy: FlacBool) -> bool {
    let old = *to;
    if copy != 0 {
        if !copy_blob(to, from, n) {
            return false;
        }
    } else {
        *to = from;
    }
    release(old);
    true
}

unsafe fn duplicate_string(from: *const c_char) -> *mut c_char {
    duplicate(from, c_len(from) + 1)
}

unsafe fn replace_string(to: &mut *mut c_char, from: *const c_char) -> bool {
    let p = duplicate_string(from);
    if p.is_null() {
        return false;
    }
    release(*to);
    *to = p;
    true
}

unsafe fn copy_entry(to: *mut VorbisEntry, from: VorbisEntry) -> bool {
    (*to).length = from.length;
    if from.entry.is_null() {
        assert_eq!(from.length, 0);
        (*to).entry = malloc(1).cast();
        if (*to).entry.is_null() {
            return false;
        }
        *(*to).entry = 0;
        return true;
    }
    let n = from.length as usize;
    let p = malloc(n + 1).cast::<u8>();
    if p.is_null() {
        return false;
    }
    ptr::copy_nonoverlapping(from.entry, p, n);
    *p.add(n) = 0;
    (*to).entry = p;
    true
}

unsafe fn copy_track(to: *mut CueTrack, from: *const CueTrack) -> bool {
    let src = *from;
    let indices = if src.indices.is_null() {
        assert_eq!(src.num_indices, 0);
        null_mut()
    } else {
        assert_ne!(src.num_indices, 0);
        let p = duplicate(src.indices, src.num_indices as usize);
        if p.is_null() {
            return false;
        }
        p
    };
    if !ptr::eq(to, from) {
        ptr::copy_nonoverlapping(from, to, 1);
    }
    (*to).indices = indices;
    true
}

unsafe fn delete_entries(entries: *mut VorbisEntry, count: u32) {
    for i in 0..count as usize {
        release((*entries.add(i)).entry);
    }
    release(entries);
}

unsafe fn delete_tracks(tracks: *mut CueTrack, count: u32) {
    for i in 0..count as usize {
        FLAC__metadata_object_cuesheet_track_delete_data(tracks.add(i));
    }
    release(tracks);
}

unsafe fn copy_entries(src: *const VorbisEntry, count: u32) -> *mut VorbisEntry {
    let out = calloc(count as usize, size_of::<VorbisEntry>()).cast::<VorbisEntry>();
    if !out.is_null() {
        for i in 0..count as usize {
            if !copy_entry(out.add(i), *src.add(i)) {
                delete_entries(out, count);
                return null_mut();
            }
        }
    }
    out
}

unsafe fn copy_tracks(src: *const CueTrack, count: u32) -> *mut CueTrack {
    let out = calloc(count as usize, size_of::<CueTrack>()).cast::<CueTrack>();
    if !out.is_null() {
        for i in 0..count as usize {
            if !copy_track(out.add(i), src.add(i)) {
                delete_tracks(out, count);
                return null_mut();
            }
        }
    }
    out
}

unsafe fn vorbis_length(object: *mut Metadata) {
    let vc = (*object).data.vorbis_comment;
    let mut length = 8u32.wrapping_add(vc.vendor_string.length);
    for i in 0..vc.num_comments as usize {
        length = length.wrapping_add(4).wrapping_add((*vc.comments.add(i)).length);
    }
    (*object).length = length;
}

unsafe fn cuesheet_length(object: *mut Metadata) {
    let cs = (*object).data.cue_sheet;
    let mut length = 396u32.wrapping_add(cs.num_tracks.wrapping_mul(288) / 8);
    for i in 0..cs.num_tracks as usize {
        length = length.wrapping_add(u32::from((*cs.tracks.add(i)).num_indices) * 12);
    }
    (*object).length = length;
}

unsafe fn require_type(object: *const Metadata, kind: MetadataType) {
    assert!(!object.is_null());
    assert_eq!((*object).r#type, kind);
}

unsafe fn seek_table(object: *mut Metadata) -> *mut SeekTable {
    require_type(object, SEEKTABLE);
    addr_of_mut!((*object).data.seek_table)
}

unsafe fn vorbis_comment(object: *mut Metadata) -> *mut VorbisComment {
    require_type(object, VORBIS_COMMENT);
    addr_of_mut!((*object).data.vorbis_comment)
}

unsafe fn cue_sheet(object: *mut Metadata) -> *mut CueSheet {
    require_type(object, CUESHEET);
    addr_of_mut!((*object).data.cue_sheet)
}

unsafe fn cue_track(object: *mut Metadata, i: u32) -> *mut CueTrack {
    let cs = cue_sheet(object);
    assert!(i < (*cs).num_tracks);
    (*cs).tracks.add(i as usize)
}

unsafe fn move_right<T>(base: *mut T, i: u32, old_count: u32) {
    let p = base.add(i as usize);
    ptr::copy(p, p.add(1), (old_count - i) as usize);
}

unsafe fn move_left<T>(base: *mut T, i: u32, old_count: u32) {
    let p = base.add(i as usize);
    ptr::copy(p.add(1), p, (old_count - i - 1) as usize);
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_new(kind: MetadataType) -> *mut Metadata {
    if kind > MAX_METADATA_TYPE {
        return null_mut();
    }
    let object = calloc(1, size_of::<Metadata>()).cast::<Metadata>();
    if object.is_null() {
        return object;
    }
    (*object).r#type = kind;
    match kind {
        STREAMINFO => (*object).length = 34,
        APPLICATION => (*object).length = APPLICATION_ID_BYTES,
        VORBIS_COMMENT => {
            let vendor = FLAC__VENDOR_STRING;
            let e = &mut (*object).data.vorbis_comment.vendor_string;
            e.length = c_len(vendor) as u32;
            if !copy_blob(&mut e.entry, vendor.cast(), e.length.wrapping_add(1)) {
                release(object);
                return null_mut();
            }
            vorbis_length(object);
        }
        CUESHEET => cuesheet_length(object),
        PICTURE => {
            (*object).length = 32;
            let p = &mut (*object).data.picture;
            p.mime_type = duplicate_string(c"".as_ptr());
            if p.mime_type.is_null() {
                release(object);
                return null_mut();
            }
            p.description = duplicate_string(c"".as_ptr()).cast();
            if p.description.is_null() {
                release(p.mime_type);
                release(object);
                return null_mut();
            }
        }
        _ => {}
    }
    object
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_clone(object: *const Metadata) -> *mut Metadata {
    assert!(!object.is_null());
    let kind = (*object).r#type;
    let to = FLAC__metadata_object_new(kind);
    if to.is_null() {
        return to;
    }
    (*to).is_last = (*object).is_last;
    let length = (*object).length;
    (*to).length = length;
    let ok = match kind {
        STREAMINFO => {
            ptr::copy_nonoverlapping(
                addr_of!((*object).data.stream_info),
                addr_of_mut!((*to).data.stream_info),
                1,
            );
            true
        }
        PADDING => true,
        APPLICATION => {
            let src = (*object).data.application;
            let dst = &mut (*to).data.application;
            dst.id = src.id;
            length >= APPLICATION_ID_BYTES
                && copy_blob(&mut dst.data, src.data, length - APPLICATION_ID_BYTES)
        }
        SEEKTABLE => {
            let src = (*object).data.seek_table;
            let dst = &mut (*to).data.seek_table;
            dst.num_points = src.num_points;
            match src.num_points.checked_mul(size_of::<SeekPoint>() as u32) {
                Some(bytes) => {
                    let mut p = null_mut();
                    let ok = copy_blob(&mut p, src.points.cast(), bytes);
                    dst.points = p.cast();
                    ok
                }
                None => false,
            }
        }
        VORBIS_COMMENT => {
            let src = (*object).data.vorbis_comment;
            let dst = &mut (*to).data.vorbis_comment;
            release_slot(&mut dst.vendor_string.entry);
            if !copy_entry(&mut dst.vendor_string, src.vendor_string) {
                false
            } else if src.num_comments == 0 {
                true
            } else {
                dst.comments = copy_entries(src.comments, src.num_comments);
                if dst.comments.is_null() {
                    false
                } else {
                    dst.num_comments = src.num_comments;
                    true
                }
            }
        }
        CUESHEET => {
            ptr::copy_nonoverlapping(
                addr_of!((*object).data.cue_sheet),
                addr_of_mut!((*to).data.cue_sheet),
                1,
            );
            let dst = &mut (*to).data.cue_sheet;
            if dst.num_tracks == 0 {
                assert!(dst.tracks.is_null());
                true
            } else {
                assert!(!dst.tracks.is_null());
                dst.tracks = copy_tracks(dst.tracks, dst.num_tracks);
                !dst.tracks.is_null()
            }
        }
        PICTURE => {
            let src = (*object).data.picture;
            let dst = &mut (*to).data.picture;
            dst.r#type = src.r#type;
            if !replace_string(&mut dst.mime_type, src.mime_type) {
                false
            } else {
                let description = duplicate_string(src.description.cast());
                if description.is_null() {
                    false
                } else {
                    release(dst.description);
                    dst.description = description.cast();
                    dst.width = src.width;
                    dst.height = src.height;
                    dst.depth = src.depth;
                    dst.colors = src.colors;
                    dst.data_length = src.data_length;
                    copy_blob(&mut dst.data, src.data, src.data_length)
                }
            }
        }
        _ => copy_blob(&mut (*to).data.unknown.data, (*object).data.unknown.data, length),
    };
    if !ok {
        FLAC__metadata_object_delete(to);
        return null_mut();
    }
    to
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_delete_data(object: *mut Metadata) {
    assert!(!object.is_null());
    match (*object).r#type {
        STREAMINFO | PADDING => {}
        APPLICATION => release_slot(&mut (*object).data.application.data),
        SEEKTABLE => release_slot(&mut (*object).data.seek_table.points),
        VORBIS_COMMENT => {
            let vc = &mut (*object).data.vorbis_comment;
            release_slot(&mut vc.vendor_string.entry);
            if !vc.comments.is_null() {
                delete_entries(vc.comments, vc.num_comments);
                vc.comments = null_mut();
                vc.num_comments = 0;
            }
        }
        CUESHEET => {
            let cs = &mut (*object).data.cue_sheet;
            if !cs.tracks.is_null() {
                delete_tracks(cs.tracks, cs.num_tracks);
                cs.tracks = null_mut();
                cs.num_tracks = 0;
            }
        }
        PICTURE => {
            let p = &mut (*object).data.picture;
            release_slot(&mut p.mime_type);
            release_slot(&mut p.description);
            release_slot(&mut p.data);
        }
        _ => release_slot(&mut (*object).data.unknown.data),
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_delete(object: *mut Metadata) {
    FLAC__metadata_object_delete_data(object);
    release(object);
}

unsafe fn blobs_equal(a: *const u8, b: *const u8, n: u32) -> bool {
    a == b || (!a.is_null() && !b.is_null() && memcmp(a.cast(), b.cast(), n as usize) == 0)
}

unsafe fn strings_equal(a: *const c_char, b: *const c_char) -> bool {
    a == b || (!a.is_null() && !b.is_null() && strcmp(a, b) == 0)
}

unsafe fn arrays_equal<T>(
    a: *const T,
    b: *const T,
    n: u32,
    equal: impl Fn(*const T, *const T) -> bool,
) -> bool {
    if a.is_null() || b.is_null() {
        return a == b;
    }
    (0..n as usize).all(|i| equal(a.add(i), b.add(i)))
}

unsafe fn comments_equal(a: VorbisComment, b: VorbisComment) -> bool {
    let av = a.vendor_string;
    let bv = b.vendor_string;
    av.length == bv.length
        && blobs_equal(av.entry, bv.entry, av.length)
        && a.num_comments == b.num_comments
        && arrays_equal(a.comments, b.comments, a.num_comments, |a, b| {
            let (a, b) = (*a, *b);
            // Upstream compares comment bytes using the left entry's length.
            (a.entry == b.entry
                || a.entry.is_null()
                || b.entry.is_null()
                || a.length <= b.length.saturating_add(1))
                && blobs_equal(a.entry, b.entry, a.length)
        })
}

unsafe fn cuesheets_equal(a: &CueSheet, b: &CueSheet) -> bool {
    strings_equal(a.media_catalog_number.as_ptr(), b.media_catalog_number.as_ptr())
        && a.lead_in == b.lead_in
        && a.is_cd == b.is_cd
        && a.num_tracks == b.num_tracks
        && arrays_equal(a.tracks, b.tracks, a.num_tracks, |a, b| {
            let (a, b) = (&*a, &*b);
            a.offset == b.offset
                && a.number == b.number
                && a.isrc == b.isrc
                && (a.flags & 3) == (b.flags & 3)
                && a.num_indices == b.num_indices
                && arrays_equal(a.indices, b.indices, u32::from(a.num_indices), |a, b| {
                    *a == *b
                })
        })
}

unsafe fn pictures_equal(a: Picture, b: Picture) -> bool {
    a.r#type == b.r#type
        && strings_equal(a.mime_type, b.mime_type)
        && strings_equal(a.description.cast(), b.description.cast())
        && a.width == b.width
        && a.height == b.height
        && a.depth == b.depth
        && a.colors == b.colors
        && a.data_length == b.data_length
        && blobs_equal(a.data, b.data, a.data_length)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_is_equal(
    a: *const Metadata,
    b: *const Metadata,
) -> FlacBool {
    assert!(!a.is_null() && !b.is_null());
    let (a, b) = (&*a, &*b);
    if a.r#type != b.r#type || a.is_last != b.is_last || a.length != b.length {
        return 0;
    }
    (match a.r#type {
        STREAMINFO => a.data.stream_info == b.data.stream_info,
        PADDING => true,
        APPLICATION => {
            let (p, q) = (a.data.application, b.data.application);
            assert!(a.length >= APPLICATION_ID_BYTES);
            p.id == q.id && blobs_equal(p.data, q.data, a.length - APPLICATION_ID_BYTES)
        }
        SEEKTABLE => {
            let (p, q) = (a.data.seek_table, b.data.seek_table);
            p.num_points == q.num_points
                && arrays_equal(p.points, q.points, p.num_points, |p, q| *p == *q)
        }
        VORBIS_COMMENT => comments_equal(a.data.vorbis_comment, b.data.vorbis_comment),
        CUESHEET => cuesheets_equal(&a.data.cue_sheet, &b.data.cue_sheet),
        PICTURE => pictures_equal(a.data.picture, b.data.picture),
        _ => blobs_equal(a.data.unknown.data, b.data.unknown.data, a.length),
    }) as FlacBool
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_application_set_data(
    object: *mut Metadata,
    data: *mut u8,
    length: u32,
    copy: FlacBool,
) -> FlacBool {
    require_type(object, APPLICATION);
    assert!((!data.is_null() && length != 0) || (data.is_null() && length == 0 && copy == 0));
    if !replace_blob(&mut (*object).data.application.data, data, length, copy) {
        return 0;
    }
    (*object).length = APPLICATION_ID_BYTES.wrapping_add(length);
    1
}

fn seekpoint(sample_number: u64) -> SeekPoint {
    SeekPoint {
        sample_number,
        stream_offset: 0,
        frame_samples: 0,
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_seektable_resize_points(
    object: *mut Metadata,
    count: u32,
) -> FlacBool {
    let st = seek_table(object);
    if u64::from(count) * u64::from(SEEKPOINT_BYTES) > MAX_BLOCK_LENGTH {
        return 0;
    }
    let old = (*st).num_points;
    if (*st).points.is_null() && count == 0 {
        return 1;
    }
    if count == 0 {
        release_slot(&mut (*st).points);
    } else {
        let bytes = count as usize * size_of::<SeekPoint>();
        let p = if (*st).points.is_null() {
            malloc(bytes)
        } else {
            realloc((*st).points.cast(), bytes)
        }
        .cast::<SeekPoint>();
        if p.is_null() {
            return 0;
        }
        (*st).points = p;
        for i in old as usize..count as usize {
            p.add(i).write(seekpoint(FLAC__STREAM_METADATA_SEEKPOINT_PLACEHOLDER));
        }
    }
    (*st).num_points = count;
    (*object).length = count * SEEKPOINT_BYTES;
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_seektable_set_point(
    object: *mut Metadata,
    i: u32,
    point: SeekPoint,
) {
    let st = seek_table(object);
    assert!(i < (*st).num_points);
    (*st).points.add(i as usize).write(point);
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_seektable_insert_point(
    object: *mut Metadata,
    i: u32,
    point: SeekPoint,
) -> FlacBool {
    let st = seek_table(object);
    let old = (*st).num_points;
    assert!(i <= old);
    if FLAC__metadata_object_seektable_resize_points(object, old.wrapping_add(1)) == 0 {
        return 0;
    }
    move_right((*st).points, i, old);
    (*st).points.add(i as usize).write(point);
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_seektable_delete_point(
    object: *mut Metadata,
    i: u32,
) -> FlacBool {
    let st = seek_table(object);
    let old = (*st).num_points;
    assert!(i < old);
    move_left((*st).points, i, old);
    FLAC__metadata_object_seektable_resize_points(object, old - 1)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_seektable_is_legal(
    object: *const Metadata,
) -> FlacBool {
    require_type(object, SEEKTABLE);
    FLAC__format_seektable_is_legal(addr_of!((*object).data.seek_table))
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_seektable_template_append_placeholders(
    object: *mut Metadata,
    num: u32,
) -> FlacBool {
    let st = seek_table(object);
    if num == 0 {
        return 1;
    }
    FLAC__metadata_object_seektable_resize_points(object, (*st).num_points.wrapping_add(num))
}

unsafe fn append_seekpoints(
    object: *mut Metadata,
    num: u32,
    mut sample_at: impl FnMut(u32) -> u64,
) -> FlacBool {
    let st = seek_table(object);
    let old = (*st).num_points;
    let Some(count) = old.checked_add(num) else {
        return 0;
    };
    if FLAC__metadata_object_seektable_resize_points(object, count) == 0 {
        return 0;
    }
    for i in 0..num {
        (*st).points.add((old + i) as usize).write(seekpoint(sample_at(i)));
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_seektable_template_append_point(
    object: *mut Metadata,
    sample_number: u64,
) -> FlacBool {
    append_seekpoints(object, 1, |_| sample_number)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_seektable_template_append_points(
    object: *mut Metadata,
    sample_numbers: *mut u64,
    num: u32,
) -> FlacBool {
    require_type(object, SEEKTABLE);
    assert!(!sample_numbers.is_null() || num == 0);
    if num == 0 {
        return 1;
    }
    append_seekpoints(object, num, |i| *sample_numbers.add(i as usize))
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_seektable_template_append_spaced_points(
    object: *mut Metadata,
    num: u32,
    total_samples: u64,
) -> FlacBool {
    require_type(object, SEEKTABLE);
    if num == 0 || total_samples == 0 {
        return 1;
    }
    let n = u64::from(num);
    append_seekpoints(object, num, |i| {
        let i = u64::from(i);
        if total_samples < u64::MAX / n {
            total_samples * i / n
        } else {
            total_samples / n * i
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_seektable_template_append_spaced_points_by_samples(
    object: *mut Metadata,
    mut samples: u32,
    total_samples: u64,
) -> FlacBool {
    require_type(object, SEEKTABLE);
    if samples == 0 || total_samples == 0 {
        return 1;
    }
    let step = u64::from(samples);
    let mut count = (total_samples / step).wrapping_add(u64::from(total_samples % step != 0));
    if count > 32768 {
        count = 32768;
        samples = (total_samples / count) as u32;
    }
    append_seekpoints(object, count as u32, |i| u64::from(i) * u64::from(samples))
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_seektable_template_sort(
    object: *mut Metadata,
    compact: FlacBool,
) -> FlacBool {
    let unique = FLAC__format_seektable_sort(seek_table(object));
    if compact == 0 {
        1
    } else {
        FLAC__metadata_object_seektable_resize_points(object, unique)
    }
}

unsafe fn set_entry(
    object: *mut Metadata,
    dest: *mut VorbisEntry,
    mut entry: VorbisEntry,
    copy: FlacBool,
) -> FlacBool {
    assert_eq!(entry.entry.is_null(), entry.length == 0);
    let old = (*dest).entry;
    if entry.entry.is_null() {
        dest.write(entry);
    } else if copy != 0 {
        if !copy_entry(dest, entry) {
            return 0;
        }
    } else {
        let n = entry.length as usize;
        let p = realloc(entry.entry.cast(), n + 1).cast::<u8>();
        if p.is_null() {
            return 0;
        }
        *p.add(n) = 0;
        entry.entry = p;
        dest.write(entry);
    }
    release(old);
    vorbis_length(object);
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_vorbiscomment_set_vendor_string(
    object: *mut Metadata,
    entry: VorbisEntry,
    copy: FlacBool,
) -> FlacBool {
    if FLAC__format_vorbiscomment_entry_value_is_legal(entry.entry, entry.length) == 0 {
        return 0;
    }
    let vc = vorbis_comment(object);
    set_entry(object, addr_of_mut!((*vc).vendor_string), entry, copy)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_vorbiscomment_resize_comments(
    object: *mut Metadata,
    count: u32,
) -> FlacBool {
    let vc = vorbis_comment(object);
    let old = (*vc).num_comments;
    if (*vc).comments.is_null() {
        assert_eq!(old, 0);
        if count == 0 {
            return 1;
        }
        (*vc).comments = calloc(count as usize, size_of::<VorbisEntry>()).cast();
        if (*vc).comments.is_null() {
            return 0;
        }
    } else {
        if count > u32::MAX / size_of::<VorbisEntry>() as u32 {
            return 0;
        }
        for i in count as usize..old as usize {
            release_slot(&mut (*(*vc).comments.add(i)).entry);
        }
        if count == 0 {
            release_slot(&mut (*vc).comments);
        } else {
            let p = realloc(
                (*vc).comments.cast(),
                count as usize * size_of::<VorbisEntry>(),
            )
            .cast::<VorbisEntry>();
            if p.is_null() {
                return 0;
            }
            (*vc).comments = p;
        }
    }
    for i in old..count {
        let p = malloc(1).cast::<u8>();
        (*vc).comments.add(i as usize).write(VorbisEntry { length: 0, entry: p });
        if p.is_null() {
            (*vc).num_comments = i + 1;
            return 0;
        }
        *p = 0;
    }
    (*vc).num_comments = count;
    vorbis_length(object);
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_vorbiscomment_set_comment(
    object: *mut Metadata,
    i: u32,
    entry: VorbisEntry,
    copy: FlacBool,
) -> FlacBool {
    let vc = vorbis_comment(object);
    assert!(i < (*vc).num_comments);
    if FLAC__format_vorbiscomment_entry_is_legal(entry.entry, entry.length) == 0 {
        return 0;
    }
    set_entry(object, (*vc).comments.add(i as usize), entry, copy)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_vorbiscomment_insert_comment(
    object: *mut Metadata,
    i: u32,
    entry: VorbisEntry,
    copy: FlacBool,
) -> FlacBool {
    let vc = vorbis_comment(object);
    let old = (*vc).num_comments;
    assert!(i <= old);
    if FLAC__format_vorbiscomment_entry_is_legal(entry.entry, entry.length) == 0
        || FLAC__metadata_object_vorbiscomment_resize_comments(object, old.wrapping_add(1)) == 0
    {
        return 0;
    }
    let p = (*vc).comments;
    let temp = *p.add(old as usize);
    move_right(p, i, old);
    p.add(i as usize).write(temp);
    FLAC__metadata_object_vorbiscomment_set_comment(object, i, entry, copy)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_vorbiscomment_append_comment(
    object: *mut Metadata,
    entry: VorbisEntry,
    copy: FlacBool,
) -> FlacBool {
    let i = (*vorbis_comment(object)).num_comments;
    FLAC__metadata_object_vorbiscomment_insert_comment(object, i, entry, copy)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_vorbiscomment_delete_comment(
    object: *mut Metadata,
    i: u32,
) -> FlacBool {
    let vc = vorbis_comment(object);
    let old = (*vc).num_comments;
    assert!(i < old);
    let p = (*vc).comments;
    release((*p.add(i as usize)).entry);
    move_left(p, i, old);
    p.add((old - 1) as usize).write(VorbisEntry { length: 0, entry: null_mut() });
    FLAC__metadata_object_vorbiscomment_resize_comments(object, old - 1)
}

unsafe fn equals_index(entry: VorbisEntry) -> Option<usize> {
    if entry.entry.is_null() || entry.length == 0 {
        return None;
    }
    std::slice::from_raw_parts(entry.entry, entry.length as usize)
        .iter()
        .position(|&b| b == b'=')
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_vorbiscomment_entry_from_name_value_pair(
    entry: *mut VorbisEntry,
    field_name: *const c_char,
    field_value: *const c_char,
) -> FlacBool {
    assert!(!entry.is_null() && !field_name.is_null() && !field_value.is_null());
    if FLAC__format_vorbiscomment_entry_name_is_legal(field_name) == 0
        || FLAC__format_vorbiscomment_entry_value_is_legal(field_value.cast(), u32::MAX) == 0
    {
        return 0;
    }
    let nn = c_len(field_name);
    let nv = c_len(field_value);
    (*entry).length = nn.wrapping_add(1).wrapping_add(nv) as u32;
    let Some(bytes) = nn.checked_add(1).and_then(|n| n.checked_add(nv)?.checked_add(1)) else {
        (*entry).entry = null_mut();
        return 0;
    };
    let p = malloc(bytes).cast::<u8>();
    (*entry).entry = p;
    if p.is_null() {
        return 0;
    }
    ptr::copy_nonoverlapping(field_name.cast(), p, nn);
    *p.add(nn) = b'=';
    ptr::copy_nonoverlapping(field_value.cast(), p.add(nn + 1), nv);
    *p.add((*entry).length as usize) = 0;
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_vorbiscomment_entry_to_name_value_pair(
    entry: VorbisEntry,
    field_name: *mut *mut c_char,
    field_value: *mut *mut c_char,
) -> FlacBool {
    assert!(!entry.entry.is_null() && !field_name.is_null() && !field_value.is_null());
    if FLAC__format_vorbiscomment_entry_is_legal(entry.entry, entry.length) == 0 {
        return 0;
    }
    let Some(nn) = equals_index(entry) else {
        return 0;
    };
    let nv = entry.length as usize - nn - 1;
    let name = malloc(nn + 1).cast::<c_char>();
    *field_name = name;
    if name.is_null() {
        return 0;
    }
    let value = malloc(nv + 1).cast::<c_char>();
    *field_value = value;
    if value.is_null() {
        release(name);
        return 0;
    }
    ptr::copy_nonoverlapping(entry.entry, name.cast(), nn);
    ptr::copy_nonoverlapping(entry.entry.add(nn + 1), value.cast(), nv);
    *name.add(nn) = 0;
    *value.add(nv) = 0;
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_vorbiscomment_entry_matches(
    entry: VorbisEntry,
    field_name: *const c_char,
    field_name_length: u32,
) -> FlacBool {
    let n = field_name_length as usize;
    (equals_index(entry) == Some(n) && strncasecmp(field_name, entry.entry.cast(), n) == 0)
        as FlacBool
}

unsafe fn find_entry(
    object: *const Metadata,
    start: u32,
    name: *const c_char,
    length: u32,
) -> c_int {
    require_type(object, VORBIS_COMMENT);
    let vc = (*object).data.vorbis_comment;
    for i in start..vc.num_comments {
        if FLAC__metadata_object_vorbiscomment_entry_matches(
            *vc.comments.add(i as usize),
            name,
            length,
        ) != 0
        {
            return i as c_int;
        }
    }
    -1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_vorbiscomment_find_entry_from(
    object: *const Metadata,
    offset: u32,
    field_name: *const c_char,
) -> c_int {
    assert!(!field_name.is_null());
    find_entry(object, offset, field_name, c_len(field_name) as u32)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_vorbiscomment_replace_comment(
    object: *mut Metadata,
    entry: VorbisEntry,
    all: FlacBool,
    copy: FlacBool,
) -> FlacBool {
    assert!(!entry.entry.is_null());
    if FLAC__format_vorbiscomment_entry_is_legal(entry.entry, entry.length) == 0 {
        return 0;
    }
    let Some(name_len) = equals_index(entry) else {
        return 0;
    };
    let i = find_entry(object, 0, entry.entry.cast(), name_len as u32);
    if i < 0 {
        return FLAC__metadata_object_vorbiscomment_append_comment(object, entry, copy);
    }
    let i = i as u32;
    if FLAC__metadata_object_vorbiscomment_set_comment(object, i, entry, copy) == 0 {
        return 0;
    }
    if all != 0 {
        let vc = vorbis_comment(object);
        let name = (*(*vc).comments.add(i as usize)).entry.cast();
        let mut start = i + 1;
        while start < (*vc).num_comments {
            let j = find_entry(object, start, name, name_len as u32);
            if j < 0 {
                break;
            }
            start = j as u32;
            if FLAC__metadata_object_vorbiscomment_delete_comment(object, start) == 0 {
                return 0;
            }
        }
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_vorbiscomment_remove_entry_matching(
    object: *mut Metadata,
    field_name: *const c_char,
) -> c_int {
    let i = FLAC__metadata_object_vorbiscomment_find_entry_from(object, 0, field_name);
    if i < 0 {
        0
    } else if FLAC__metadata_object_vorbiscomment_delete_comment(object, i as u32) == 0 {
        -1
    } else {
        1
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_vorbiscomment_remove_entries_matching(
    object: *mut Metadata,
    field_name: *const c_char,
) -> c_int {
    let length = c_len(field_name) as u32;
    let vc = vorbis_comment(object);
    let mut matching = 0;
    for i in (0..(*vc).num_comments).rev() {
        let entry = *(*vc).comments.add(i as usize);
        if FLAC__metadata_object_vorbiscomment_entry_matches(entry, field_name, length) != 0 {
            matching += 1;
            if FLAC__metadata_object_vorbiscomment_delete_comment(object, i) == 0 {
                return -1;
            }
        }
    }
    matching
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_cuesheet_track_new() -> *mut CueTrack {
    calloc(1, size_of::<CueTrack>()).cast()
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_cuesheet_track_clone(
    object: *const CueTrack,
) -> *mut CueTrack {
    assert!(!object.is_null());
    let to = FLAC__metadata_object_cuesheet_track_new();
    if !to.is_null() && !copy_track(to, object) {
        FLAC__metadata_object_cuesheet_track_delete(to);
        return null_mut();
    }
    to
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_cuesheet_track_delete_data(
    object: *mut CueTrack,
) {
    assert!(!object.is_null());
    if !(*object).indices.is_null() {
        assert_ne!((*object).num_indices, 0);
        release((*object).indices);
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_cuesheet_track_delete(object: *mut CueTrack) {
    FLAC__metadata_object_cuesheet_track_delete_data(object);
    release(object);
}

unsafe fn resize_zeroed<T>(slot: &mut *mut T, old: u32, count: u32) -> bool {
    if count == 0 {
        release_slot(slot);
        return true;
    }
    let p = if slot.is_null() {
        calloc(count as usize, size_of::<T>()).cast::<T>()
    } else {
        if count > u32::MAX / size_of::<T>() as u32 {
            return false;
        }
        let p = realloc((*slot).cast(), count as usize * size_of::<T>()).cast::<T>();
        if !p.is_null() && count > old {
            ptr::write_bytes(p.add(old as usize), 0, (count - old) as usize);
        }
        p
    };
    if p.is_null() {
        return false;
    }
    *slot = p;
    true
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_cuesheet_track_resize_indices(
    object: *mut Metadata,
    track_num: u32,
    count: u32,
) -> FlacBool {
    let track = cue_track(object, track_num);
    if (*track).indices.is_null() && count == 0 {
        return 1;
    }
    if !resize_zeroed(&mut (*track).indices, u32::from((*track).num_indices), count) {
        return 0;
    }
    (*track).num_indices = count as u8;
    cuesheet_length(object);
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_cuesheet_track_insert_index(
    object: *mut Metadata,
    track_num: u32,
    index_num: u32,
    index: CueIndex,
) -> FlacBool {
    let track = cue_track(object, track_num);
    let old = u32::from((*track).num_indices);
    assert!(index_num <= old);
    if old == u32::from(u8::MAX)
        || FLAC__metadata_object_cuesheet_track_resize_indices(object, track_num, old + 1) == 0
    {
        return 0;
    }
    move_right((*track).indices, index_num, old);
    (*track).indices.add(index_num as usize).write(index);
    cuesheet_length(object);
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_cuesheet_track_insert_blank_index(
    object: *mut Metadata,
    track_num: u32,
    index_num: u32,
) -> FlacBool {
    FLAC__metadata_object_cuesheet_track_insert_index(
        object,
        track_num,
        index_num,
        CueIndex { offset: 0, number: 0 },
    )
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_cuesheet_track_delete_index(
    object: *mut Metadata,
    track_num: u32,
    index_num: u32,
) -> FlacBool {
    let track = cue_track(object, track_num);
    let old = u32::from((*track).num_indices);
    assert!(index_num < old);
    move_left((*track).indices, index_num, old);
    FLAC__metadata_object_cuesheet_track_resize_indices(object, track_num, old - 1);
    cuesheet_length(object);
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_cuesheet_resize_tracks(
    object: *mut Metadata,
    count: u32,
) -> FlacBool {
    let cs = cue_sheet(object);
    let old = (*cs).num_tracks;
    if (*cs).tracks.is_null() {
        assert_eq!(old, 0);
        if count == 0 {
            return 1;
        }
    } else {
        if count > u32::MAX / size_of::<CueTrack>() as u32 {
            return 0;
        }
        for i in count as usize..old as usize {
            let track = (*cs).tracks.add(i);
            release_slot(&mut (*track).indices);
            (*track).num_indices = 0;
        }
    }
    if !resize_zeroed(&mut (*cs).tracks, old, count) {
        return 0;
    }
    (*cs).num_tracks = count;
    cuesheet_length(object);
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_cuesheet_set_track(
    object: *mut Metadata,
    track_num: u32,
    track: *mut CueTrack,
    copy: FlacBool,
) -> FlacBool {
    let dest = cue_track(object, track_num);
    assert!(!track.is_null());
    assert_eq!((*track).indices.is_null(), (*track).num_indices == 0);
    let old = (*dest).indices;
    if copy != 0 {
        if !copy_track(dest, track) {
            return 0;
        }
    } else {
        ptr::copy(track, dest, 1);
    }
    release(old);
    cuesheet_length(object);
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_cuesheet_insert_track(
    object: *mut Metadata,
    track_num: u32,
    track: *mut CueTrack,
    copy: FlacBool,
) -> FlacBool {
    let cs = cue_sheet(object);
    let old = (*cs).num_tracks;
    assert!(track_num <= old);
    if FLAC__metadata_object_cuesheet_resize_tracks(object, old.wrapping_add(1)) == 0 {
        return 0;
    }
    let p = (*cs).tracks;
    move_right(p, track_num, old);
    let dest = p.add(track_num as usize);
    (*dest).num_indices = 0;
    (*dest).indices = null_mut();
    FLAC__metadata_object_cuesheet_set_track(object, track_num, track, copy)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_cuesheet_insert_blank_track(
    object: *mut Metadata,
    track_num: u32,
) -> FlacBool {
    let mut track: CueTrack = std::mem::zeroed();
    FLAC__metadata_object_cuesheet_insert_track(object, track_num, &mut track, 0)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_cuesheet_delete_track(
    object: *mut Metadata,
    track_num: u32,
) -> FlacBool {
    let cs = cue_sheet(object);
    let old = (*cs).num_tracks;
    assert!(track_num < old);
    let p = (*cs).tracks;
    release((*p.add(track_num as usize)).indices);
    move_left(p, track_num, old);
    let tail = p.add((old - 1) as usize);
    (*tail).indices = null_mut();
    (*tail).num_indices = 0;
    FLAC__metadata_object_cuesheet_resize_tracks(object, old - 1)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_cuesheet_is_legal(
    object: *const Metadata,
    check_cd_da_subset: FlacBool,
    violation: *mut *const c_char,
) -> FlacBool {
    require_type(object, CUESHEET);
    FLAC__format_cuesheet_is_legal(
        addr_of!((*object).data.cue_sheet),
        check_cd_da_subset,
        violation,
    )
}

unsafe fn index_01_offset(cs: &CueSheet, i: u32) -> u64 {
    let track = &*cs.tracks.add(i as usize);
    for j in 0..usize::from(track.num_indices.min(2)) {
        let index = *track.indices.add(j);
        if index.number == 1 {
            return index.offset.wrapping_add(track.offset).wrapping_add(cs.lead_in);
        }
    }
    0
}

fn digit_sum(mut n: u32) -> u32 {
    let mut result = 0;
    while n != 0 {
        result += n % 10;
        n /= 10;
    }
    result
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_cuesheet_calculate_cddb_id(
    object: *const Metadata,
) -> u32 {
    require_type(object, CUESHEET);
    let cs = &(*object).data.cue_sheet;
    if cs.num_tracks < 2 {
        return 0;
    }
    let tracks = cs.num_tracks - 1;
    let seconds = |i| (index_01_offset(cs, i) / 44_100) as u32;
    let mut sum = 0u32;
    for i in 0..tracks {
        sum = sum.wrapping_add(digit_sum(seconds(i)));
    }
    let lead_out = ((*cs.tracks.add(tracks as usize)).offset.wrapping_add(cs.lead_in) / 44_100)
        as u32;
    let length = lead_out.wrapping_sub(seconds(0));
    ((sum % 255) << 24) | (length << 8) | tracks
}

unsafe fn set_picture_string(
    slot: *mut *mut u8,
    object: *mut Metadata,
    value: *mut u8,
    copy: FlacBool,
) -> FlacBool {
    assert!(!value.is_null());
    let old = *slot;
    let old_len = if old.is_null() { 0 } else { c_len(old.cast()) };
    let new_len = c_len(value.cast());
    let Some(bytes) = new_len.checked_add(1) else {
        return 0;
    };
    if !replace_blob(&mut *slot, value, bytes as u32, copy) {
        return 0;
    }
    (*object).length = (*object)
        .length
        .wrapping_sub(old_len as u32)
        .wrapping_add(new_len as u32);
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_picture_set_mime_type(
    object: *mut Metadata,
    mime_type: *mut c_char,
    copy: FlacBool,
) -> FlacBool {
    require_type(object, PICTURE);
    set_picture_string(
        addr_of_mut!((*object).data.picture.mime_type).cast(),
        object,
        mime_type.cast(),
        copy,
    )
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_picture_set_description(
    object: *mut Metadata,
    description: *mut u8,
    copy: FlacBool,
) -> FlacBool {
    require_type(object, PICTURE);
    set_picture_string(
        addr_of_mut!((*object).data.picture.description),
        object,
        description,
        copy,
    )
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_picture_set_data(
    object: *mut Metadata,
    data: *mut u8,
    length: u32,
    copy: FlacBool,
) -> FlacBool {
    require_type(object, PICTURE);
    assert!((!data.is_null() && length != 0) || (data.is_null() && length == 0 && copy == 0));
    let p = &mut (*object).data.picture;
    if !replace_blob(&mut p.data, data, length, copy) {
        return 0;
    }
    (*object).length = (*object).length.wrapping_sub(p.data_length).wrapping_add(length);
    p.data_length = length;
    1
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_picture_is_legal(
    object: *const Metadata,
    violation: *mut *const c_char,
) -> FlacBool {
    require_type(object, PICTURE);
    FLAC__format_picture_is_legal(addr_of!((*object).data.picture), violation)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_get_raw(object: *const Metadata) -> *mut u8 {
    assert!(!object.is_null());
    let writer = FLAC__bitwriter_new();
    if writer.is_null() {
        return null_mut();
    }
    let mut buffer = ptr::null();
    let mut bytes = 0;
    let output = if FLAC__bitwriter_init(writer) != 0
        && FLAC__add_metadata_block(object, writer, 0) != 0
        && FLAC__bitwriter_get_buffer(writer, &mut buffer, &mut bytes) != 0
        && bytes == (*object).length.wrapping_add(METADATA_HEADER_BYTES) as usize
    {
        duplicate(buffer, bytes)
    } else {
        null_mut()
    };
    FLAC__bitwriter_delete(writer);
    output
}

const DECODER_INIT_OK: u32 = 0;
const DECODER_END_OF_STREAM: u32 = 4;
const READ_CONTINUE: u32 = 0;
const READ_END_OF_STREAM: u32 = 1;
const READ_ABORT: u32 = 2;
const WRITE_CONTINUE: u32 = 0;
const ERROR_LOST_SYNC: u32 = 0;

#[repr(C)]
struct RawClient {
    object: *mut Metadata,
    got_error: FlacBool,
    buffer: *mut u8,
    length: i32,
    tell: i32,
}

unsafe extern "C" fn raw_read(
    _decoder: *const StreamDecoder,
    buffer: *mut u8,
    bytes: *mut usize,
    client: *mut c_void,
) -> u32 {
    let cd = &mut *client.cast::<RawClient>();
    if cd.tell == -4 {
        if *bytes < 4 {
            return READ_ABORT;
        }
        ptr::copy_nonoverlapping(b"fLaC".as_ptr(), buffer, 4);
        *bytes = 4;
        cd.tell = 0;
        return READ_CONTINUE;
    }
    if cd.tell < 0 || cd.length < cd.tell {
        return READ_ABORT;
    }
    if cd.tell == cd.length {
        *bytes = 0;
        return READ_END_OF_STREAM;
    }
    let n = (*bytes).min((cd.length - cd.tell) as usize);
    if n != 0 {
        if cd.buffer.is_null() {
            return READ_ABORT;
        }
        ptr::copy_nonoverlapping(cd.buffer.add(cd.tell as usize), buffer, n);
    }
    *bytes = n;
    cd.tell += n as i32;
    READ_CONTINUE
}

unsafe extern "C" fn raw_write(
    _decoder: *const StreamDecoder,
    _frame: *const Frame,
    _buffer: *const *const i32,
    _client: *mut c_void,
) -> u32 {
    WRITE_CONTINUE
}

unsafe extern "C" fn raw_metadata(
    _decoder: *const StreamDecoder,
    metadata: *const Metadata,
    client: *mut c_void,
) {
    let cd = &mut *client.cast::<RawClient>();
    if cd.got_error == 0 && cd.object.is_null() {
        cd.object = FLAC__metadata_object_clone(metadata);
        if cd.object.is_null() {
            cd.got_error = 1;
        }
    }
}

unsafe extern "C" fn raw_error(_decoder: *const StreamDecoder, status: u32, client: *mut c_void) {
    if status != ERROR_LOST_SYNC {
        (*client.cast::<RawClient>()).got_error = 1;
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_object_set_raw(
    buffer: *mut u8,
    length: u32,
) -> *mut Metadata {
    let mut cd = RawClient {
        object: null_mut(),
        got_error: 0,
        buffer,
        length: length as i32,
        tell: -4,
    };
    let decoder = FLAC__stream_decoder_new();
    if decoder.is_null() {
        return null_mut();
    }
    FLAC__stream_decoder_set_md5_checking(decoder, 0);
    FLAC__stream_decoder_set_metadata_respond_all(decoder);
    let status = FLAC__stream_decoder_init_stream(
        decoder,
        Some(raw_read),
        None,
        None,
        None,
        None,
        Some(raw_write),
        Some(raw_metadata),
        Some(raw_error),
        addr_of_mut!(cd).cast(),
    );
    if status != DECODER_INIT_OK || cd.got_error != 0 {
        FLAC__stream_decoder_finish(decoder);
        FLAC__stream_decoder_delete(decoder);
        return null_mut();
    }
    let failed = (FLAC__stream_decoder_process_until_end_of_metadata(decoder) == 0
        && FLAC__stream_decoder_get_state(decoder) != DECODER_END_OF_STREAM)
        || cd.got_error != 0;
    FLAC__stream_decoder_finish(decoder);
    FLAC__stream_decoder_delete(decoder);
    if failed {
        if !cd.object.is_null() {
            FLAC__metadata_object_delete(cd.object);
        }
        null_mut()
    } else {
        cd.object
    }
}
