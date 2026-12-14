#![allow(non_camel_case_types, non_snake_case)]

use std::ffi::{c_char, c_int, c_void, CStr};
use std::fs;
use std::mem::{self, size_of};
use std::os::unix::{ffi::OsStrExt, fs::MetadataExt};
use std::path::Path;
use std::ptr::{self, null, null_mut};

type Status = c_int;
type Bool = c_int;
type Handle = *mut c_void;
type Read = unsafe extern "C" fn(*mut c_void, usize, usize, Handle) -> usize;
type Write = unsafe extern "C" fn(*const c_void, usize, usize, Handle) -> usize;
type Seek = unsafe extern "C" fn(Handle, i64, c_int) -> c_int;
type Tell = unsafe extern "C" fn(Handle) -> i64;
type Eof = unsafe extern "C" fn(Handle) -> c_int;
type R<T> = Result<T, Status>;

const OK: Status = 0;
const ILLEGAL: Status = 1;
const OPEN: Status = 2;
const NOT_FLAC: Status = 3;
const NOT_WRITABLE: Status = 4;
const BAD: Status = 5;
const READ: Status = 6;
const SEEK: Status = 7;
const WRITE: Status = 8;
const RENAME: Status = 9;
const MEMORY: Status = 11;
const INTERNAL: Status = 12;
const CALLBACKS: Status = 13;
const MISMATCH: Status = 14;
const WRONG_WRITE: Status = 15;
const MAX_LENGTH: u32 = 0xff_ffff;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__IOCallbacks {
    pub read: Option<Read>,
    pub write: Option<Write>,
    pub seek: Option<Seek>,
    pub tell: Option<Tell>,
    pub eof: Option<Eof>,
    pub close: Option<Eof>,
}

#[repr(transparent)]
pub struct StatusStrings<const N: usize>(pub [*const c_char; N]);
unsafe impl<const N: usize> Sync for StatusStrings<N> {}

macro_rules! statuses {
    ($name:ident, $count:literal, $prefix:literal, $($item:ident),+ $(,)?) => {
        #[no_mangle]
        pub static $name: StatusStrings<$count> = StatusStrings([
            $(concat!($prefix, stringify!($item), "\0").as_ptr().cast()),+
        ]);
    };
}
statuses!(
    FLAC__Metadata_ChainStatusString, 16, "FLAC__METADATA_CHAIN_STATUS_",
    OK, ILLEGAL_INPUT, ERROR_OPENING_FILE, NOT_A_FLAC_FILE, NOT_WRITABLE,
    BAD_METADATA, READ_ERROR, SEEK_ERROR, WRITE_ERROR, RENAME_ERROR,
    UNLINK_ERROR, MEMORY_ALLOCATION_ERROR, INTERNAL_ERROR, INVALID_CALLBACKS,
    READ_WRITE_MISMATCH, WRONG_WRITE_CALL,
);
statuses!(
    FLAC__Metadata_SimpleIteratorStatusString, 13, "FLAC__METADATA_SIMPLE_ITERATOR_STATUS_",
    OK, ILLEGAL_INPUT, ERROR_OPENING_FILE, NOT_A_FLAC_FILE, NOT_WRITABLE,
    BAD_METADATA, READ_ERROR, SEEK_ERROR, WRITE_ERROR, RENAME_ERROR,
    UNLINK_ERROR, MEMORY_ALLOCATION_ERROR, INTERNAL_ERROR,
);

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
#[derive(Clone, Copy)]
struct Application {
    id: [u8; 4],
    data: *mut u8,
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
struct Entry {
    length: u32,
    entry: *mut u8,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct VorbisComment {
    vendor: Entry,
    num_comments: u32,
    comments: *mut Entry,
}
#[repr(C)]
struct CueIndex {
    offset: u64,
    number: u8,
}
#[repr(C)]
struct CueTrack {
    offset: u64,
    number: u8,
    isrc: [u8; 13],
    flags: u8,
    num_indices: u8,
    indices: *mut CueIndex,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct CueSheet {
    catalog: [u8; 129],
    lead_in: u64,
    is_cd: Bool,
    num_tracks: u32,
    tracks: *mut CueTrack,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Picture {
    kind: c_int,
    mime_type: *mut u8,
    description: *mut u8,
    width: u32,
    height: u32,
    depth: u32,
    colors: u32,
    data_length: u32,
    data: *mut u8,
}
#[repr(C)]
#[derive(Clone, Copy)]
union MetadataData {
    stream_info: StreamInfo,
    padding: c_int,
    application: Application,
    seek_table: SeekTable,
    vorbis_comment: VorbisComment,
    cue_sheet: CueSheet,
    picture: Picture,
    unknown: *mut u8,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLAC__StreamMetadata {
    kind: c_int,
    is_last: Bool,
    length: u32,
    data: MetadataData,
}
type Block = FLAC__StreamMetadata;

#[repr(C)]
struct Timespec {
    sec: i64,
    nsec: i64,
}

type Decoder = c_void;
type DecoderRead =
    unsafe extern "C" fn(*const Decoder, *mut u8, *mut usize, Handle) -> c_int;
type DecoderSeek = unsafe extern "C" fn(*const Decoder, u64, Handle) -> c_int;
type DecoderTell = unsafe extern "C" fn(*const Decoder, *mut u64, Handle) -> c_int;
type DecoderEof = unsafe extern "C" fn(*const Decoder, Handle) -> Bool;
type DecoderWrite =
    unsafe extern "C" fn(*const Decoder, *const c_void, *const *const i32, Handle) -> c_int;
type DecoderMetadata = unsafe extern "C" fn(*const Decoder, *const Block, Handle);
type DecoderError = unsafe extern "C" fn(*const Decoder, c_int, Handle);

extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn calloc(n: usize, size: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn strdup(s: *const c_char) -> *mut c_char;
    fn __errno_location() -> *mut c_int;
    fn fopen(path: *const c_char, mode: *const c_char) -> Handle;
    fn fclose(file: Handle) -> c_int;
    fn fread(p: *mut c_void, size: usize, n: usize, file: Handle) -> usize;
    fn fwrite(p: *const c_void, size: usize, n: usize, file: Handle) -> usize;
    fn fseeko(file: Handle, offset: i64, whence: c_int) -> c_int;
    fn ftello(file: Handle) -> i64;
    fn feof(file: Handle) -> c_int;
    fn rename(old: *const c_char, new: *const c_char) -> c_int;
    fn unlink(path: *const c_char) -> c_int;
    fn readlink(path: *const c_char, buf: *mut c_char, len: usize) -> isize;
    fn chmod(path: *const c_char, mode: u32) -> c_int;
    fn chown(path: *const c_char, uid: u32, gid: u32) -> c_int;
    fn utimensat(fd: c_int, path: *const c_char, times: *const Timespec, flags: c_int) -> c_int;

    fn FLAC__metadata_object_new(kind: c_int) -> *mut Block;
    fn FLAC__metadata_object_clone(block: *const Block) -> *mut Block;
    fn FLAC__metadata_object_delete(block: *mut Block);
    fn FLAC__metadata_object_delete_data(block: *mut Block);

    fn FLAC__stream_decoder_new() -> *mut Decoder;
    fn FLAC__stream_decoder_delete(d: *mut Decoder);
    fn FLAC__stream_decoder_set_md5_checking(d: *mut Decoder, enabled: Bool) -> Bool;
    fn FLAC__stream_decoder_set_metadata_ignore_all(d: *mut Decoder) -> Bool;
    fn FLAC__stream_decoder_set_metadata_respond_all(d: *mut Decoder) -> Bool;
    fn FLAC__stream_decoder_set_metadata_respond(d: *mut Decoder, kind: c_int) -> Bool;
    fn FLAC__stream_decoder_init_file(
        d: *mut Decoder, path: *const c_char, write: DecoderWrite,
        metadata: DecoderMetadata, error: DecoderError, client: Handle,
    ) -> c_int;
    fn FLAC__stream_decoder_init_ogg_file(
        d: *mut Decoder, path: *const c_char, write: DecoderWrite,
        metadata: DecoderMetadata, error: DecoderError, client: Handle,
    ) -> c_int;
    fn FLAC__stream_decoder_init_ogg_stream(
        d: *mut Decoder, read: DecoderRead, seek: Option<DecoderSeek>,
        tell: Option<DecoderTell>, length: Option<DecoderTell>, eof: Option<DecoderEof>,
        write: DecoderWrite, metadata: DecoderMetadata, error: DecoderError, client: Handle,
    ) -> c_int;
    fn FLAC__stream_decoder_process_until_end_of_metadata(d: *mut Decoder) -> Bool;
    fn FLAC__stream_decoder_finish(d: *mut Decoder) -> Bool;
}

unsafe extern "C" fn file_seek(h: Handle, p: i64, whence: c_int) -> c_int {
    fseeko(h, p, whence)
}

#[derive(Clone, Copy)]
struct Input {
    h: Handle,
    read: Read,
    seek: Seek,
}
impl Input {
    fn file(h: Handle) -> Self {
        Self { h, read: fread, seek: file_seek }
    }
    unsafe fn read_ptr(self, p: *mut u8, n: usize) -> R<()> {
        if (self.read)(p.cast(), 1, n, self.h) == n { Ok(()) } else { Err(READ) }
    }
    unsafe fn bytes<const N: usize>(self) -> R<[u8; N]> {
        let mut b = [0; N];
        self.read_ptr(b.as_mut_ptr(), N)?;
        Ok(b)
    }
    unsafe fn be32(self) -> R<u32> {
        Ok(u32::from_be_bytes(self.bytes()?))
    }
    unsafe fn le32(self) -> R<u32> {
        Ok(u32::from_le_bytes(self.bytes()?))
    }
    unsafe fn be64(self) -> R<u64> {
        Ok(u64::from_be_bytes(self.bytes()?))
    }
    unsafe fn pos(self, p: i64, whence: c_int) -> R<()> {
        if (self.seek)(self.h, p, whence) == 0 { Ok(()) } else { Err(SEEK) }
    }
    unsafe fn signature(self) -> R<()> {
        let mut b = [0; 4];
        *__errno_location() = 0;
        let n = (self.read)(b.as_mut_ptr().cast(), 1, 4, self.h);
        if *__errno_location() != 0 { return Err(READ); }
        if n != 4 { return Err(NOT_FLAC); }
        if &b[..3] == b"ID3" {
            if (self.seek)(self.h, 2, 1) < 0 { return Err(SEEK); }
            let mut length = 0i64;
            for _ in 0..4 {
                let [x] = self.bytes()?;
                if x & 128 != 0 { return Err(READ); }
                length = (length << 7) | i64::from(x);
            }
            if (self.seek)(self.h, length, 1) < 0 { return Err(SEEK); }
            *__errno_location() = 0;
            let n = (self.read)(b.as_mut_ptr().cast(), 1, 4, self.h);
            if *__errno_location() != 0 { return Err(READ); }
            if n != 4 { return Err(NOT_FLAC); }
        }
        if &b == b"fLaC" { Ok(()) } else { Err(NOT_FLAC) }
    }
    unsafe fn header(self) -> R<Header> {
        let [x, a, b, c] = self.bytes()?;
        Ok(Header {
            kind: c_int::from(x & 127),
            last: Bool::from(x & 128 != 0),
            length: u32::from_be_bytes([0, a, b, c]),
        })
    }
    unsafe fn blob(self, slot: &mut *mut u8, n: u32, nul: bool) -> R<()> {
        free((*slot).cast());
        *slot = null_mut();
        if n == 0 && !nul { return Ok(()); }
        *slot = malloc(n as usize + usize::from(nul)).cast();
        if slot.is_null() { return Err(MEMORY); }
        if n != 0 { self.read_ptr(*slot, n as usize)?; }
        if nul { *(*slot).add(n as usize) = 0; }
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct Output {
    h: Handle,
    write: Write,
}
impl Output {
    fn file(h: Handle) -> Self { Self { h, write: fwrite } }
    unsafe fn raw(self, p: *const u8, n: usize) -> R<()> {
        if n != 0 && p.is_null() { return Err(WRITE); }
        if (self.write)(p.cast(), 1, n, self.h) == n { Ok(()) } else { Err(WRITE) }
    }
    unsafe fn bytes(self, b: &[u8]) -> R<()> { self.raw(b.as_ptr(), b.len()) }
    unsafe fn be32(self, v: u32) -> R<()> { self.bytes(&v.to_be_bytes()) }
    unsafe fn le32(self, v: u32) -> R<()> { self.bytes(&v.to_le_bytes()) }
    unsafe fn header(self, kind: c_int, last: Bool, length: u32) -> R<()> {
        if length > MAX_LENGTH { return Err(WRITE); }
        let mut b = length.to_be_bytes();
        b[0] = kind as u8 | if last != 0 { 128 } else { 0 };
        self.bytes(&b)
    }
    unsafe fn zeros(self, n: u32) -> R<()> {
        let zero = [0; 1024];
        for _ in 0..n / 1024 { self.bytes(&zero)?; }
        self.bytes(&zero[..n as usize % 1024])
    }
    unsafe fn padding(self, length: u32, last: Bool) -> R<()> {
        self.header(1, last, length)?;
        self.zeros(length)
    }
}

#[derive(Clone, Copy)]
struct Header {
    kind: c_int,
    last: Bool,
    length: u32,
}
impl Header {
    fn end(self, offset: i64) -> i64 { offset + 4 + i64::from(self.length) }
}

unsafe fn array<T>(n: u32) -> R<*mut T> {
    if n == 0 { return Ok(null_mut()); }
    let p = calloc(n as usize, size_of::<T>()).cast::<T>();
    if p.is_null() { Err(MEMORY) } else { Ok(p) }
}
unsafe fn zero_alloc<T>() -> *mut T { calloc(1, size_of::<T>()).cast() }
unsafe fn delete_block(p: *mut Block) {
    if !p.is_null() { FLAC__metadata_object_delete(p); }
}
unsafe fn read_entry(input: Input, left: &mut u32, entry: &mut Entry) -> R<()> {
    if *left < 4 { return Err(BAD); }
    *left -= 4;
    let n = input.le32()?;
    if n > *left {
        entry.length = 0;
        return Err(BAD);
    }
    entry.length = n;
    input.blob(&mut entry.entry, n, true)?;
    *left -= n;
    Ok(())
}
unsafe fn read_comment(input: Input, block: &mut VorbisComment, mut left: u32) -> R<()> {
    let result = (|| {
        read_entry(input, &mut left, &mut block.vendor)?;
        if left < 4 { return Ok(()); }
        left -= 4;
        let n = input.le32()?;
        if n > left / 4 { return Err(BAD); }
        block.comments = array(n)?;
        block.num_comments = n;
        for i in 0..n {
            let result = read_entry(input, &mut left, &mut *block.comments.add(i as usize));
            if result == Err(BAD) { block.num_comments = i; }
            result?;
        }
        Ok(())
    })();
    if (result.is_ok() || result == Err(BAD)) && left != 0 {
        input.pos(i64::from(left), 1)?;
    }
    result
}
unsafe fn read_cue(input: Input, block: &mut CueSheet) -> R<()> {
    input.read_ptr(block.catalog.as_mut_ptr(), 128)?;
    block.catalog[128] = 0;
    block.lead_in = input.be64()?;
    block.is_cd = Bool::from(input.bytes::<259>()?[0] & 128 != 0);
    let [n] = input.bytes()?;
    if n == 0 { return Err(BAD); }
    block.tracks = array(u32::from(n))?;
    block.num_tracks = u32::from(n);
    for i in 0..block.num_tracks as usize {
        let track = &mut *block.tracks.add(i);
        track.offset = input.be64()?;
        [track.number] = input.bytes()?;
        input.read_ptr(track.isrc.as_mut_ptr(), 12)?;
        track.isrc[12] = 0;
        let flags = input.bytes::<14>()?[0];
        track.flags = (flags >> 7) | ((flags >> 5) & 2);
        let [n] = input.bytes()?;
        track.indices = array(u32::from(n))?;
        track.num_indices = n;
        for j in 0..n as usize {
            let index = &mut *track.indices.add(j);
            index.offset = input.be64()?;
            [index.number] = input.bytes()?;
            input.bytes::<3>()?;
        }
    }
    Ok(())
}
unsafe fn read_picture_string(input: Input, slot: &mut *mut u8) -> R<u32> {
    let n = input.be32()?;
    if n > MAX_LENGTH + 1 { return Err(BAD); }
    input.blob(slot, n, true)?;
    Ok(n)
}
unsafe fn read_body(input: Input, block: &mut Block) -> R<()> {
    let n = block.length;
    match block.kind {
        0 => {
            let b = input.bytes::<34>()?;
            let encoded = u64::from_be_bytes(b[10..18].try_into().unwrap());
            block.data.stream_info = StreamInfo {
                min_blocksize: u16::from_be_bytes([b[0], b[1]]).into(),
                max_blocksize: u16::from_be_bytes([b[2], b[3]]).into(),
                min_framesize: u32::from_be_bytes([0, b[4], b[5], b[6]]),
                max_framesize: u32::from_be_bytes([0, b[7], b[8], b[9]]),
                sample_rate: (encoded >> 44) as u32,
                channels: ((encoded >> 41) as u32 & 7) + 1,
                bits_per_sample: ((encoded >> 36) as u32 & 31) + 1,
                total_samples: encoded & ((1u64 << 36) - 1),
                md5sum: b[18..34].try_into().unwrap(),
            };
            Ok(())
        }
        1 => input.pos(i64::from(n), 1),
        2 => {
            let app = &mut block.data.application;
            app.id = input.bytes()?;
            if n < 4 { return Err(READ); }
            input.blob(&mut app.data, n - 4, false)
        }
        3 => {
            if n % 18 != 0 { return Err(BAD); }
            let table = &mut block.data.seek_table;
            table.points = array(n / 18)?;
            table.num_points = n / 18;
            for i in 0..table.num_points as usize {
                let b = input.bytes::<18>()?;
                table.points.add(i).write(SeekPoint {
                    sample_number: u64::from_be_bytes(b[..8].try_into().unwrap()),
                    stream_offset: u64::from_be_bytes(b[8..16].try_into().unwrap()),
                    frame_samples: u16::from_be_bytes([b[16], b[17]]).into(),
                });
            }
            Ok(())
        }
        4 => read_comment(input, &mut block.data.vorbis_comment, n),
        5 => read_cue(input, &mut block.data.cue_sheet),
        6 => {
            let picture = &mut block.data.picture;
            picture.kind = input.be32()? as c_int;
            read_picture_string(input, &mut picture.mime_type)?;
            read_picture_string(input, &mut picture.description)?;
            picture.width = input.be32()?;
            picture.height = input.be32()?;
            picture.depth = input.be32()?;
            picture.colors = input.be32()?;
            picture.data_length = read_picture_string(input, &mut picture.data)?;
            Ok(())
        }
        _ => input.blob(&mut block.data.unknown, n, false),
    }
}
unsafe fn read_block(input: Input, h: Header) -> R<*mut Block> {
    let b = FLAC__metadata_object_new(h.kind);
    if b.is_null() { return Err(MEMORY); }
    (*b).length = h.length;
    (*b).is_last = h.last;
    if let Err(e) = read_body(input, &mut *b) {
        delete_block(b);
        return Err(e);
    }
    Ok(b)
}
unsafe fn write_entry(out: Output, e: Entry) -> R<()> {
    out.le32(e.length)?;
    out.raw(e.entry, e.length as usize)
}
unsafe fn write_cue(out: Output, block: &CueSheet) -> R<()> {
    out.bytes(&block.catalog[..128])?;
    out.bytes(&block.lead_in.to_be_bytes())?;
    let mut flags = [0; 259];
    if block.is_cd != 0 { flags[0] = 128; }
    out.bytes(&flags)?;
    out.bytes(&[block.num_tracks as u8])?;
    for i in 0..block.num_tracks as usize {
        let track = &*block.tracks.add(i);
        out.bytes(&track.offset.to_be_bytes())?;
        out.bytes(&[track.number])?;
        out.bytes(&track.isrc[..12])?;
        let mut flags = [0; 14];
        flags[0] = ((track.flags & 1) << 7) | ((track.flags & 2) << 5);
        out.bytes(&flags)?;
        out.bytes(&[track.num_indices])?;
        for j in 0..track.num_indices as usize {
            let index = &*track.indices.add(j);
            out.bytes(&index.offset.to_be_bytes())?;
            out.bytes(&[index.number])?;
            out.bytes(&[0; 3])?;
        }
    }
    Ok(())
}
unsafe fn write_block(out: Output, block: &Block) -> R<()> {
    let n = block.length;
    out.header(block.kind, block.is_last, n)?;
    match block.kind {
        0 => {
            let s = &block.data.stream_info;
            let mut b = [0; 34];
            b[..2].copy_from_slice(&(s.min_blocksize as u16).to_be_bytes());
            b[2..4].copy_from_slice(&(s.max_blocksize as u16).to_be_bytes());
            b[4..7].copy_from_slice(&s.min_framesize.to_be_bytes()[1..]);
            b[7..10].copy_from_slice(&s.max_framesize.to_be_bytes()[1..]);
            let channels = s.channels.wrapping_sub(1);
            let bps = s.bits_per_sample.wrapping_sub(1);
            b[10] = (s.sample_rate >> 12) as u8;
            b[11] = (s.sample_rate >> 4) as u8;
            b[12] = ((s.sample_rate << 4) | (channels << 1) | (bps >> 4)) as u8;
            b[13] = (((bps & 15) << 4) as u8) | ((s.total_samples >> 32) as u8 & 15);
            b[14..18].copy_from_slice(&(s.total_samples as u32).to_be_bytes());
            b[18..].copy_from_slice(&s.md5sum);
            out.bytes(&b)
        }
        1 => out.zeros(n),
        2 => {
            let app = &block.data.application;
            out.bytes(&app.id)?;
            out.raw(app.data, n.checked_sub(4).ok_or(WRITE)? as usize)
        }
        3 => {
            let table = &block.data.seek_table;
            for i in 0..table.num_points as usize {
                let p = &*table.points.add(i);
                let mut b = [0; 18];
                b[..8].copy_from_slice(&p.sample_number.to_be_bytes());
                b[8..16].copy_from_slice(&p.stream_offset.to_be_bytes());
                b[16..].copy_from_slice(&(p.frame_samples as u16).to_be_bytes());
                out.bytes(&b)?;
            }
            Ok(())
        }
        4 => {
            let v = &block.data.vorbis_comment;
            write_entry(out, v.vendor)?;
            out.le32(v.num_comments)?;
            for i in 0..v.num_comments as usize { write_entry(out, *v.comments.add(i))?; }
            Ok(())
        }
        5 => write_cue(out, &block.data.cue_sheet),
        6 => {
            let p = &block.data.picture;
            out.be32(p.kind as u32)?;
            for s in [p.mime_type, p.description] {
                if s.is_null() { return Err(WRITE); }
                let n = CStr::from_ptr(s.cast()).to_bytes().len();
                out.be32(n as u32)?;
                out.raw(s, n)?;
            }
            for v in [p.width, p.height, p.depth, p.colors, p.data_length] { out.be32(v)?; }
            out.raw(p.data, p.data_length as usize)
        }
        _ => out.raw(block.data.unknown, n as usize),
    }
}

struct File(Handle);
impl File {
    unsafe fn open(path: *const c_char, mode: &CStr) -> R<Self> {
        let h = fopen(path, mode.as_ptr());
        if h.is_null() { Err(OPEN) } else { Ok(Self(h)) }
    }
    fn into_raw(mut self) -> Handle { mem::replace(&mut self.0, null_mut()) }
}
impl Drop for File {
    fn drop(&mut self) {
        unsafe { if !self.0.is_null() { fclose(self.0); } }
    }
}
unsafe fn copy_n(input: Input, out: Output, mut len: i64) -> R<()> {
    let mut b = [0; 8192];
    while len > 0 {
        let n = len.min(b.len() as i64) as usize;
        input.read_ptr(b.as_mut_ptr(), n)?;
        out.bytes(&b[..n])?;
        len -= n as i64;
    }
    Ok(())
}
unsafe fn copy_rest(input: Input, eof: Eof, out: Output) -> R<()> {
    let mut b = [0; 8192];
    while eof(input.h) == 0 {
        let n = (input.read)(b.as_mut_ptr().cast(), 1, b.len(), input.h);
        if n > b.len() { return Err(READ); }
        if n == 0 {
            if eof(input.h) == 0 { return Err(READ); }
        } else {
            out.bytes(&b[..n])?;
        }
    }
    Ok(())
}

struct Temp {
    name: Vec<u8>,
    file: Option<File>,
}
impl Temp {
    unsafe fn open(path: *const c_char) -> R<Self> {
        let original = CStr::from_ptr(path).to_bytes();
        let mut name = Vec::new();
        name.try_reserve_exact(original.len() + b".metadata_edit\0".len())
            .map_err(|_| MEMORY)?;
        name.extend_from_slice(original);
        name.extend_from_slice(b".metadata_edit\0");
        let file = File::open(name.as_ptr().cast(), c"w+b")?;
        Ok(Self { name, file: Some(file) })
    }
    fn handle(&self) -> Handle { self.file.as_ref().unwrap().0 }
    unsafe fn transport(mut self, filename: *const c_char) -> R<()> {
        drop(self.file.take());
        let path = Path::new(std::ffi::OsStr::from_bytes(CStr::from_ptr(filename).to_bytes()));
        let meta = fs::symlink_metadata(path).map_err(|_| RENAME)?;
        let mut link = [0u8; 1024];
        let target = if meta.file_type().is_symlink() {
            let n = readlink(filename, link.as_mut_ptr().cast(), link.len() - 1);
            if n < 0 || n as usize >= link.len() - 1 { return Err(RENAME); }
            link[n as usize] = 0;
            link.as_ptr().cast()
        } else {
            filename
        };
        if rename(self.name.as_ptr().cast(), target) != 0 { return Err(RENAME); }
        self.name.clear();
        Ok(())
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        drop(self.file.take());
        if !self.name.is_empty() {
            unsafe { unlink(self.name.as_ptr().cast()); }
        }
    }
}

#[derive(Clone, Copy)]
struct FileStats {
    mode: u32,
    uid: u32,
    gid: u32,
    atime: i64,
    mtime: i64,
}
impl FileStats {
    unsafe fn get(path: *const c_char) -> Option<Self> {
        let path = Path::new(std::ffi::OsStr::from_bytes(CStr::from_ptr(path).to_bytes()));
        let m = fs::metadata(path).ok()?;
        Some(Self { mode: m.mode(), uid: m.uid(), gid: m.gid(), atime: m.atime(), mtime: m.mtime() })
    }
    unsafe fn restore(self, path: *const c_char) {
        let times = [
            Timespec { sec: self.atime, nsec: 0 },
            Timespec { sec: self.mtime, nsec: 0 },
        ];
        chmod(path, self.mode);
        utimensat(-100, path, times.as_ptr(), 0);
        chown(path, self.uid, u32::MAX);
        chown(path, u32::MAX, self.gid);
    }
}

#[repr(C)]
struct Node {
    data: *mut Block,
    prev: *mut Node,
    next: *mut Node,
}
#[repr(C)]
pub struct FLAC__Metadata_Chain {
    filename: *mut c_char,
    ogg: Bool,
    head: *mut Node,
    tail: *mut Node,
    nodes: u32,
    status: Status,
    first: i64,
    last: i64,
    initial: i64,
    handle: Handle,
    read: Option<Read>,
}
type Chain = FLAC__Metadata_Chain;

unsafe fn link(c: *mut Chain, n: *mut Node, prev: *mut Node, next: *mut Node) {
    (*n).prev = prev;
    (*n).next = next;
    (*(*n).data).is_last = Bool::from(next.is_null());
    if prev.is_null() {
        (*c).head = n;
    } else {
        (*prev).next = n;
        (*(*prev).data).is_last = 0;
    }
    if next.is_null() { (*c).tail = n; } else { (*next).prev = n; }
    (*c).nodes += 1;
}
unsafe fn detach(c: *mut Chain, n: *mut Node) {
    let (prev, next) = ((*n).prev, (*n).next);
    if prev.is_null() { (*c).head = next; } else { (*prev).next = next; }
    if next.is_null() {
        (*c).tail = prev;
        if !prev.is_null() { (*(*prev).data).is_last = 1; }
    } else {
        (*next).prev = prev;
    }
    (*c).nodes -= 1;
}
unsafe fn destroy_node(n: *mut Node) {
    delete_block((*n).data);
    free(n.cast());
}
unsafe fn erase(c: *mut Chain, n: *mut Node) {
    detach(c, n);
    destroy_node(n);
}
unsafe fn append(c: *mut Chain, b: *mut Block) -> R<()> {
    let n = zero_alloc::<Node>();
    if n.is_null() { return Err(MEMORY); }
    (*n).data = b;
    link(c, n, (*c).tail, null_mut());
    Ok(())
}
unsafe fn clear(c: *mut Chain) {
    let mut n = (*c).head;
    while !n.is_null() {
        let next = (*n).next;
        destroy_node(n);
        n = next;
    }
    free((*c).filename.cast());
    c.write(mem::zeroed());
}
unsafe fn length(c: *const Chain) -> i64 {
    let mut total = 0;
    let mut n = (*c).head;
    while !n.is_null() {
        total += i64::from((*(*n).data).length.wrapping_add(4));
        n = (*n).next;
    }
    total
}
fn report(status: &mut Status, r: R<()>) -> Bool {
    if let Err(e) = r { *status = e; 0 } else { 1 }
}
unsafe fn read_native(c: *mut Chain, input: Input, tell: Tell) -> R<()> {
    input.signature()?;
    let p = tell(input.h);
    if p < 0 { return Err(READ); }
    (*c).first = p;
    loop {
        let n = zero_alloc::<Node>();
        if n.is_null() { return Err(MEMORY); }
        let b = match input.header().and_then(|h| read_block(input, h)) {
            Ok(b) => b,
            Err(e) => { free(n.cast()); return Err(e); }
        };
        let last = (*b).is_last != 0;
        (*n).data = b;
        link(c, n, (*c).tail, null_mut());
        if last { break; }
    }
    let p = tell(input.h);
    if p < 0 { return Err(READ); }
    (*c).last = p;
    if (*(*(*c).head).data).kind != 0 { return Err(BAD); }
    (*c).initial = length(c);
    Ok(())
}

unsafe extern "C" fn ogg_read(_: *const Decoder, b: *mut u8, n: *mut usize, client: Handle) -> c_int {
    let c = client.cast::<Chain>();
    if *n == 0 || (*c).status != OK { return 2; }
    *n = ((*c).read.unwrap())(b.cast(), 1, *n, (*c).handle);
    c_int::from(*n == 0)
}
unsafe extern "C" fn ogg_write(
    _: *const Decoder, _: *const c_void, _: *const *const i32, _: Handle,
) -> c_int { 1 }
unsafe extern "C" fn ogg_metadata(_: *const Decoder, block: *const Block, client: Handle) {
    let c = client.cast::<Chain>();
    let cloned = FLAC__metadata_object_clone(block);
    if cloned.is_null() {
        (*c).status = MEMORY;
    } else if let Err(e) = append(c, cloned) {
        delete_block(cloned);
        (*c).status = e;
    }
}
unsafe extern "C" fn ogg_error(_: *const Decoder, _: c_int, client: Handle) {
    (*client.cast::<Chain>()).status = INTERNAL;
}
unsafe fn read_ogg(c: *mut Chain, h: Handle, read: Read) -> R<()> {
    (*c).handle = h;
    (*c).read = Some(read);
    let d = FLAC__stream_decoder_new();
    if d.is_null() { return Err(MEMORY); }
    FLAC__stream_decoder_set_metadata_respond_all(d);
    if FLAC__stream_decoder_init_ogg_stream(
        d, ogg_read, None, None, None, None, ogg_write, ogg_metadata, ogg_error, c.cast(),
    ) != 0 {
        FLAC__stream_decoder_delete(d);
        return Err(INTERNAL);
    }
    (*c).first = 0;
    if FLAC__stream_decoder_process_until_end_of_metadata(d) == 0 { (*c).status = INTERNAL; }
    let status = (*c).status;
    FLAC__stream_decoder_delete(d);
    if status != OK { return Err(status); }
    (*c).last = 0;
    (*c).initial = length(c);
    if (*c).initial == 0 || (*(*(*c).head).data).kind != 0 { return Err(BAD); }
    Ok(())
}

#[no_mangle]
pub extern "C" fn FLAC__metadata_chain_new() -> *mut Chain {
    unsafe { zero_alloc() }
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_chain_delete(c: *mut Chain) {
    if !c.is_null() { clear(c); free(c.cast()); }
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_chain_status(c: *mut Chain) -> Status {
    mem::replace(&mut (*c).status, OK)
}
unsafe fn chain_read_file(c: *mut Chain, path: *const c_char, ogg: Bool) -> Bool {
    clear(c);
    if path.is_null() { (*c).status = ILLEGAL; return 0; }
    (*c).filename = strdup(path);
    if (*c).filename.is_null() { (*c).status = MEMORY; return 0; }
    (*c).ogg = ogg;
    let result = (|| {
        let file = File::open(path, c"rb")?;
        if ogg != 0 { read_ogg(c, file.0, fread) }
        else { read_native(c, Input::file(file.0), ftello) }
    })();
    report(&mut (*c).status, result)
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_chain_read(c: *mut Chain, path: *const c_char) -> Bool {
    chain_read_file(c, path, 0)
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_chain_read_ogg(c: *mut Chain, path: *const c_char) -> Bool {
    chain_read_file(c, path, 1)
}
unsafe fn chain_read_callbacks(c: *mut Chain, h: Handle, cb: FLAC__IOCallbacks, ogg: Bool) -> Bool {
    clear(c);
    let (Some(read), Some(seek), Some(tell)) = (cb.read, cb.seek, cb.tell) else {
        (*c).status = CALLBACKS;
        return 0;
    };
    (*c).ogg = ogg;
    let input = Input { h, read, seek };
    let result = input.pos(0, 0).and_then(|_| {
        if ogg != 0 { read_ogg(c, h, read) } else { read_native(c, input, tell) }
    });
    report(&mut (*c).status, result)
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_chain_read_with_callbacks(
    c: *mut Chain, h: Handle, cb: FLAC__IOCallbacks,
) -> Bool {
    chain_read_callbacks(c, h, cb, 0)
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_chain_read_ogg_with_callbacks(
    c: *mut Chain, h: Handle, cb: FLAC__IOCallbacks,
) -> Bool {
    chain_read_callbacks(c, h, cb, 1)
}

enum PadPlan { None, Resize(u32), Add(u32), Remove }
unsafe fn padding_plan(c: *const Chain, use_padding: Bool) -> PadPlan {
    if use_padding == 0 || (*c).tail.is_null() { return PadPlan::None; }
    let delta = (*c).initial - length(c);
    let b = &*(*(*c).tail).data;
    if delta > 0 && b.kind == 1 {
        PadPlan::Resize(b.length.wrapping_add(delta as u32))
    } else if delta >= 4 {
        PadPlan::Add((delta - 4) as u32)
    } else if delta < 0 && b.kind == 1 {
        if i64::from(b.length) + 4 == -delta { PadPlan::Remove }
        else if i64::from(b.length) >= -delta { PadPlan::Resize((i64::from(b.length) + delta) as u32) }
        else { PadPlan::None }
    } else {
        PadPlan::None
    }
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_chain_check_if_tempfile_needed(
    c: *mut Chain, use_padding: Bool,
) -> Bool {
    let plan = padding_plan(c, use_padding);
    let mut total = 0;
    let mut n = (*c).head;
    while !n.is_null() {
        let b = &*(*n).data;
        let mut size = b.length;
        if n == (*c).tail {
            match plan {
                PadPlan::Remove => break,
                PadPlan::Resize(v) => size = v,
                _ => {}
            }
        }
        if size > MAX_LENGTH && b.kind != 1 { return 0; }
        total += 4 + i64::from(size.min(MAX_LENGTH));
        n = (*n).next;
    }
    if let PadPlan::Add(v) = plan { total += 4 + i64::from(v.min(MAX_LENGTH)); }
    Bool::from(total != (*c).initial)
}
unsafe fn prepare(c: *mut Chain, use_padding: Bool) -> R<i64> {
    if (*c).head.is_null() { return Err(ILLEGAL); }
    let mut n = (*c).head;
    while !n.is_null() {
        (*(*n).data).is_last = Bool::from((*n).next.is_null());
        n = (*n).next;
    }
    match padding_plan(c, use_padding) {
        PadPlan::None => {}
        PadPlan::Resize(v) => (*(*(*c).tail).data).length = v,
        PadPlan::Remove => erase(c, (*c).tail),
        PadPlan::Add(v) => {
            let b = FLAC__metadata_object_new(1);
            if b.is_null() { return Err(MEMORY); }
            (*b).length = v;
            if let Err(e) = append(c, b) { delete_block(b); return Err(e); }
        }
    }
    n = (*c).head;
    while !n.is_null() {
        let b = &mut *(*n).data;
        if b.length > MAX_LENGTH {
            if b.kind != 1 { return Err(BAD); }
            b.length = MAX_LENGTH;
        }
        n = (*n).next;
    }
    Ok(length(c))
}
unsafe fn write_chain(c: *const Chain, out: Output) -> R<()> {
    let mut n = (*c).head;
    while !n.is_null() {
        write_block(out, &*(*n).data)?;
        n = (*n).next;
    }
    Ok(())
}
unsafe fn rewrite(c: *const Chain, input: Input, eof: Eof, out: Output) -> R<()> {
    copy_n(input, out, (*c).first)?;
    write_chain(c, out)?;
    input.pos((*c).last, 0)?;
    copy_rest(input, eof, out)
}
unsafe fn inplace(c: *mut Chain, out: Output, seek: Seek) -> R<()> {
    if seek(out.h, (*c).first, 0) != 0 { return Err(SEEK); }
    write_chain(c, out)?;
    (*c).status = OK;
    Ok(())
}
unsafe fn written(c: *mut Chain, len: i64) {
    (*c).initial = len;
    (*c).last = (*c).first + len;
}
unsafe fn write_mode(c: *const Chain, file: bool) -> R<()> {
    if (*c).ogg != 0 { Err(INTERNAL) }
    else if file == (*c).filename.is_null() { Err(MISMATCH) }
    else { Ok(()) }
}
unsafe fn chain_write_file(c: *mut Chain, use_padding: Bool, preserve: Bool) -> R<()> {
    write_mode(c, true)?;
    let len = prepare(c, use_padding)?;
    let path = (*c).filename;
    let stats = if preserve != 0 { FileStats::get(path) } else { None };
    if len == (*c).initial {
        let f = File::open(path, c"r+b")?;
        inplace(c, Output::file(f.0), file_seek)?;
    } else {
        let f = File::open(path, c"rb")?;
        let temp = Temp::open(path)?;
        rewrite(c, Input::file(f.0), feof, Output::file(temp.handle()))?;
        drop(f);
        temp.transport(path)?;
        written(c, len);
    }
    if let Some(stats) = stats { stats.restore(path); }
    Ok(())
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_chain_write(
    c: *mut Chain, use_padding: Bool, preserve: Bool,
) -> Bool {
    let r = chain_write_file(c, use_padding, preserve);
    report(&mut (*c).status, r)
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_chain_write_new_file(
    c: *mut Chain, filename: *const c_char, use_padding: Bool,
) -> Bool {
    let r = (|| {
        write_mode(c, true)?;
        if filename.is_null() { return Err(ILLEGAL); }
        let len = prepare(c, use_padding)?;
        let src = File::open((*c).filename, c"rb")?;
        let dst = File::open(filename, c"wb")?;
        rewrite(c, Input::file(src.0), feof, Output::file(dst.0))?;
        drop(src);
        drop(dst);
        written(c, len);
        Ok(())
    })();
    report(&mut (*c).status, r)
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_chain_write_with_callbacks(
    c: *mut Chain, use_padding: Bool, h: Handle, cb: FLAC__IOCallbacks,
) -> Bool {
    let r = (|| {
        write_mode(c, false)?;
        let (Some(write), Some(seek)) = (cb.write, cb.seek) else { return Err(CALLBACKS); };
        if FLAC__metadata_chain_check_if_tempfile_needed(c, use_padding) != 0 {
            return Err(WRONG_WRITE);
        }
        prepare(c, use_padding)?;
        inplace(c, Output { h, write }, seek)
    })();
    report(&mut (*c).status, r)
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_chain_write_with_callbacks_and_tempfile(
    c: *mut Chain, use_padding: Bool, h: Handle, cb: FLAC__IOCallbacks,
    temp: Handle, tc: FLAC__IOCallbacks,
) -> Bool {
    let r = (|| {
        write_mode(c, false)?;
        let (Some(read), Some(seek), Some(eof), Some(write)) =
            (cb.read, cb.seek, cb.eof, tc.write) else { return Err(CALLBACKS); };
        let len = prepare(c, use_padding)?;
        let input = Input { h, read, seek };
        input.pos(0, 0)?;
        rewrite(c, input, eof, Output { h: temp, write })?;
        written(c, len);
        Ok(())
    })();
    report(&mut (*c).status, r)
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_chain_merge_padding(c: *mut Chain) {
    let mut n = (*c).head;
    while !n.is_null() {
        let next = (*n).next;
        let b = (*n).data;
        if (*b).kind == 1 && !next.is_null() && (*(*next).data).kind == 1 {
            (*b).length = (*b).length.wrapping_add((*(*next).data).length.wrapping_add(4));
            erase(c, next);
        } else {
            n = next;
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_chain_sort_padding(c: *mut Chain) {
    let mut n = (*c).head;
    for _ in 0..(*c).nodes {
        let next = (*n).next;
        if (*(*n).data).kind == 1 {
            detach(c, n);
            link(c, n, (*c).tail, null_mut());
        }
        n = next;
    }
    FLAC__metadata_chain_merge_padding(c);
}

#[repr(C)]
pub struct FLAC__Metadata_Iterator {
    chain: *mut Chain,
    current: *mut Node,
}
type Iter = FLAC__Metadata_Iterator;

#[no_mangle]
pub extern "C" fn FLAC__metadata_iterator_new() -> *mut Iter {
    unsafe { zero_alloc() }
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_iterator_delete(it: *mut Iter) {
    free(it.cast());
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_iterator_init(it: *mut Iter, c: *mut Chain) {
    (*it).chain = c;
    (*it).current = (*c).head;
}
unsafe fn iter_step(it: *mut Iter, forward: bool) -> Bool {
    let p = (*it).current;
    if p.is_null() { return 0; }
    let n = if forward { (*p).next } else { (*p).prev };
    if n.is_null() { return 0; }
    (*it).current = n;
    1
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_iterator_next(it: *mut Iter) -> Bool {
    iter_step(it, true)
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_iterator_prev(it: *mut Iter) -> Bool {
    iter_step(it, false)
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_iterator_get_block_type(it: *const Iter) -> c_int {
    (*(*(*it).current).data).kind
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_iterator_get_block(it: *mut Iter) -> *mut Block {
    (*(*it).current).data
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_iterator_delete_block(it: *mut Iter, pad: Bool) -> Bool {
    let n = (*it).current;
    if n.is_null() || (*n).prev.is_null() { return 0; }
    (*it).current = (*n).prev;
    if pad != 0 {
        let b = (*n).data;
        FLAC__metadata_object_delete_data(b);
        (*b).kind = 1;
    } else {
        erase((*it).chain, n);
    }
    1
}
unsafe fn iter_insert(it: *mut Iter, block: *mut Block, after: bool) -> Bool {
    let curr = (*it).current;
    if curr.is_null() || block.is_null() || (*block).kind == 0 { return 0; }
    if !after && (*curr).prev.is_null() { return 0; }
    let n = zero_alloc::<Node>();
    if n.is_null() { return 0; }
    (*n).data = block;
    let (prev, next) = if after { (curr, (*curr).next) } else { ((*curr).prev, curr) };
    link((*it).chain, n, prev, next);
    (*it).current = n;
    1
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_iterator_insert_block_before(
    it: *mut Iter, block: *mut Block,
) -> Bool {
    iter_insert(it, block, false)
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_iterator_insert_block_after(
    it: *mut Iter, block: *mut Block,
) -> Bool {
    iter_insert(it, block, true)
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_iterator_set_block(it: *mut Iter, block: *mut Block) -> Bool {
    if FLAC__metadata_iterator_delete_block(it, 0) == 0 { 0 }
    else { FLAC__metadata_iterator_insert_block_after(it, block) }
}

pub struct FLAC__Metadata_SimpleIterator {
    file: Handle,
    filename: *mut c_char,
    stats: Option<FileStats>,
    writable: Bool,
    status: Status,
    first: i64,
    offset: i64,
    header: Header,
}
type Simple = FLAC__Metadata_SimpleIterator;

impl Simple {
    unsafe fn close(&mut self) {
        if !self.file.is_null() {
            fclose(mem::replace(&mut self.file, null_mut()));
            if let Some(stats) = self.stats { stats.restore(self.filename); }
        }
        free(mem::replace(&mut self.filename, null_mut()).cast());
        self.stats = None;
    }
    fn input(&self) -> Input { Input::file(self.file) }
    unsafe fn prime(&mut self, read_only: bool) -> R<()> {
        self.writable = 0;
        let f = if read_only {
            File::open(self.filename, c"rb")?
        } else {
            match File::open(self.filename, c"r+b") {
                Ok(f) => { self.writable = 1; f }
                Err(_) if *__errno_location() == 13 => File::open(self.filename, c"rb")?,
                Err(e) => return Err(e),
            }
        };
        self.file = f.into_raw();
        self.input().signature()?;
        self.first = ftello(self.file);
        self.offset = self.first;
        let r = self.input().header();
        if let Ok(h) = r { self.header = h; }
        if self.header.kind != 0 { return Err(BAD); }
        r.map(|_| ())
    }
    unsafe fn at(&mut self, offset: i64) -> R<()> {
        self.input().pos(offset, 0)?;
        self.offset = offset;
        self.header = self.input().header()?;
        Ok(())
    }
    unsafe fn next(&mut self) -> R<bool> {
        if self.header.last != 0 { return Ok(false); }
        self.input().pos(i64::from(self.header.length), 1)?;
        self.offset = ftello(self.file);
        self.header = self.input().header()?;
        Ok(true)
    }
    unsafe fn previous_header(&self) -> R<(i64, Header)> {
        let input = self.input();
        input.pos(self.first, 0)?;
        let mut offset = self.first;
        let mut h = input.header()?;
        while h.end(offset) < self.offset {
            input.pos(i64::from(h.length), 1)?;
            offset = ftello(self.file);
            h = input.header()?;
        }
        Ok((offset, h))
    }
    unsafe fn prev(&mut self) -> R<bool> {
        if self.offset == self.first { return Ok(false); }
        let (offset, h) = self.previous_header()?;
        self.offset = offset;
        self.header = h;
        Ok(true)
    }
    unsafe fn lookahead(&mut self) -> R<Header> {
        let save = self.offset;
        let r = self.next().map(|_| self.header);
        let restore = self.at(save);
        restore?;
        r
    }
    unsafe fn stationary(
        &mut self, offset: i64, block: &Block, pad: Option<(u32, Bool)>,
    ) -> R<()> {
        self.input().pos(offset, 0)?;
        let out = Output::file(self.file);
        write_block(out, block)?;
        if let Some((length, last)) = pad {
            let padding = FLAC__metadata_object_new(1);
            if padding.is_null() {
                self.status = OK;
                return Err(MEMORY);
            }
            (*padding).length = length;
            (*padding).is_last = last;
            let r = write_block(out, &*padding);
            delete_block(padding);
            r?;
        }
        self.at(offset)?;
        self.status = OK;
        Ok(())
    }
    unsafe fn rewrite(&mut self, block: Option<&Block>, insert: bool) -> R<()> {
        let offset = self.offset;
        let old = self.header;
        let end = old.end(offset);
        let prev = if block.is_none() { Some(self.previous_header()?) } else { None };
        let input = self.input();
        input.pos(0, 0)?;
        let temp = Temp::open(self.filename)?;
        let out = Output::file(temp.handle());
        copy_n(input, out, if insert { end } else { offset })?;
        if let Some(b) = block { write_block(out, b)?; }
        input.pos(end, 0)?;
        copy_rest(input, feof, out)?;
        if old.last != 0 && (insert || block.is_none()) {
            let at = if insert { offset } else { prev.unwrap().0 };
            let t = Input::file(temp.handle());
            t.pos(at, 0)?;
            let [flag] = t.bytes()?;
            t.pos(at, 0)?;
            out.bytes(&[if insert { flag & 127 } else { flag | 128 }])?;
        }
        fclose(mem::replace(&mut self.file, null_mut()));
        temp.transport(self.filename)?;
        if let Some(stats) = self.stats { stats.restore(self.filename); }
        self.prime(self.writable == 0)?;
        if insert {
            self.at(offset)?;
            self.next()?;
        } else {
            self.at(prev.map_or(offset, |p| p.0))?;
        }
        if block.is_some() { self.status = OK; }
        Ok(())
    }
    unsafe fn edit(&mut self, block: &mut Block, use_padding: Bool, insert: bool) -> R<()> {
        if self.writable == 0 { return Err(NOT_WRITABLE); }
        let old = self.header;
        if (insert && block.kind == 0) || (!insert && (old.kind == 0) != (block.kind == 0)) {
            return Err(ILLEGAL);
        }
        block.is_last = old.last;
        if !insert && old.length == block.length {
            return self.stationary(self.offset, block, None);
        }
        if !insert && old.length > block.length {
            let delta = old.length - block.length;
            if use_padding != 0 && delta >= 4 {
                block.is_last = 0;
                return self.stationary(self.offset, block, Some((delta - 4, old.last)));
            }
        } else if use_padding != 0 && old.last == 0 {
            let next = self.lookahead()?;
            if next.kind == 1 {
                let needed = i64::from(block.length) + if insert { 4 } else { -i64::from(old.length) };
                let rest = 4 + i64::from(next.length) - needed;
                if rest == 0 || rest >= 4 {
                    let offset = if insert {
                        self.next()?;
                        self.offset
                    } else {
                        self.offset
                    };
                    block.is_last = if rest == 0 { next.last } else { 0 };
                    let pad = if rest == 0 { None } else { Some(((rest - 4) as u32, next.last)) };
                    return self.stationary(offset, block, pad);
                }
            }
        }
        self.rewrite(Some(block), insert)
    }
}

#[no_mangle]
pub extern "C" fn FLAC__metadata_simple_iterator_new() -> *mut Simple {
    unsafe {
        let p = malloc(size_of::<Simple>()).cast::<Simple>();
        if !p.is_null() {
            p.write(Simple {
                file: null_mut(), filename: null_mut(), stats: None, writable: 0, status: OK,
                first: -1, offset: -1, header: Header { kind: 0, last: 0, length: 0 },
            });
        }
        p
    }
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_simple_iterator_delete(it: *mut Simple) {
    if !it.is_null() { (*it).close(); free(it.cast()); }
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_simple_iterator_status(it: *mut Simple) -> Status {
    mem::replace(&mut (*it).status, OK)
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_simple_iterator_init(
    it: *mut Simple, filename: *const c_char, read_only: Bool, preserve: Bool,
) -> Bool {
    let it = &mut *it;
    it.close();
    if filename.is_null() { it.status = ILLEGAL; return 0; }
    if read_only == 0 && preserve != 0 { it.stats = FileStats::get(filename); }
    it.filename = strdup(filename);
    if it.filename.is_null() { it.status = MEMORY; return 0; }
    let r = it.prime(read_only != 0);
    report(&mut it.status, r)
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_simple_iterator_is_writable(it: *const Simple) -> Bool {
    (*it).writable
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_simple_iterator_next(it: *mut Simple) -> Bool {
    match (*it).next() {
        Ok(v) => Bool::from(v),
        Err(e) => { (*it).status = e; 0 }
    }
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_simple_iterator_prev(it: *mut Simple) -> Bool {
    match (*it).prev() {
        Ok(v) => Bool::from(v),
        Err(e) => { (*it).status = e; 0 }
    }
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_simple_iterator_is_last(it: *const Simple) -> Bool {
    (*it).header.last
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_simple_iterator_get_block_offset(it: *const Simple) -> i64 {
    (*it).offset
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_simple_iterator_get_block_type(it: *const Simple) -> c_int {
    (*it).header.kind
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_simple_iterator_get_block_length(it: *const Simple) -> u32 {
    (*it).header.length
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_simple_iterator_get_application_id(
    it: *mut Simple, id: *mut u8,
) -> Bool {
    if (*it).header.kind != 2 { (*it).status = ILLEGAL; return 0; }
    let input = (*it).input();
    let r = input.read_ptr(id, 4).and_then(|_| input.pos(-4, 1));
    report(&mut (*it).status, r)
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_simple_iterator_get_block(it: *mut Simple) -> *mut Block {
    let input = (*it).input();
    match read_block(input, (*it).header) {
        Ok(b) => {
            if let Err(e) = input.pos((*it).offset + 4, 0) {
                delete_block(b);
                (*it).status = e;
                null_mut()
            } else {
                (*it).status = OK;
                b
            }
        }
        Err(e) => { (*it).status = e; null_mut() }
    }
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_simple_iterator_set_block(
    it: *mut Simple, block: *mut Block, use_padding: Bool,
) -> Bool {
    let r = (*it).edit(&mut *block, use_padding, false);
    report(&mut (*it).status, r)
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_simple_iterator_insert_block_after(
    it: *mut Simple, block: *mut Block, use_padding: Bool,
) -> Bool {
    let r = (*it).edit(&mut *block, use_padding, true);
    report(&mut (*it).status, r)
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_simple_iterator_delete_block(
    it: *mut Simple, use_padding: Bool,
) -> Bool {
    let r = (|| {
        let it = &mut *it;
        if it.writable == 0 { return Err(NOT_WRITABLE); }
        if it.header.kind == 0 { return Err(ILLEGAL); }
        if use_padding == 0 { return it.rewrite(None, false); }
        let padding = FLAC__metadata_object_new(1);
        if padding.is_null() { return Err(MEMORY); }
        (*padding).length = it.header.length;
        let r = it.edit(&mut *padding, 0, false);
        delete_block(padding);
        r?;
        it.prev().map(|_| ())
    })();
    report(&mut (*it).status, r)
}

struct Level0 {
    error: bool,
    object: *mut Block,
}
unsafe extern "C" fn level0_write(
    _: *const Decoder, _: *const c_void, _: *const *const i32, _: Handle,
) -> c_int { 0 }
unsafe extern "C" fn level0_metadata(_: *const Decoder, block: *const Block, client: Handle) {
    let c = &mut *client.cast::<Level0>();
    if !c.error && c.object.is_null() {
        c.object = FLAC__metadata_object_clone(block);
        c.error = c.object.is_null();
    }
}
unsafe extern "C" fn level0_error(_: *const Decoder, status: c_int, client: Handle) {
    if status != 0 { (*client.cast::<Level0>()).error = true; }
}
unsafe fn one_block(filename: *const c_char, kind: c_int) -> *mut Block {
    if filename.is_null() { return null_mut(); }
    let mut state = Level0 { error: false, object: null_mut() };
    let d = FLAC__stream_decoder_new();
    if d.is_null() { return null_mut(); }
    FLAC__stream_decoder_set_md5_checking(d, 0);
    FLAC__stream_decoder_set_metadata_ignore_all(d);
    FLAC__stream_decoder_set_metadata_respond(d, kind);
    let ogg = if let Ok(f) = File::open(filename, c"rb") {
        Input::file(f.0).bytes::<4>() == Ok(*b"OggS")
    } else { false };
    let client = ptr::addr_of_mut!(state).cast();
    let init = if ogg { FLAC__stream_decoder_init_ogg_file } else { FLAC__stream_decoder_init_file };
    let ok = init(d, filename, level0_write, level0_metadata, level0_error, client) == 0
        && !state.error
        && FLAC__stream_decoder_process_until_end_of_metadata(d) != 0
        && !state.error;
    FLAC__stream_decoder_finish(d);
    FLAC__stream_decoder_delete(d);
    if ok { state.object } else { delete_block(state.object); null_mut() }
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_get_streaminfo(
    filename: *const c_char, streaminfo: *mut Block,
) -> Bool {
    let b = one_block(filename, 0);
    if b.is_null() { return 0; }
    ptr::copy_nonoverlapping(b, streaminfo, 1);
    delete_block(b);
    1
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_get_tags(filename: *const c_char, tags: *mut *mut Block) -> Bool {
    *tags = one_block(filename, 4);
    Bool::from(!(*tags).is_null())
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_get_cuesheet(
    filename: *const c_char, cuesheet: *mut *mut Block,
) -> Bool {
    *cuesheet = one_block(filename, 5);
    Bool::from(!(*cuesheet).is_null())
}
unsafe fn optional_string_matches(filter: *const u8, value: *const u8) -> bool {
    filter.is_null() || (!value.is_null()
        && CStr::from_ptr(filter.cast()) == CStr::from_ptr(value.cast()))
}
#[no_mangle]
pub unsafe extern "C" fn FLAC__metadata_get_picture(
    filename: *const c_char, picture: *mut *mut Block, kind: c_int, mime_type: *const c_char,
    description: *const u8, max_width: u32, max_height: u32, max_depth: u32, max_colors: u32,
) -> Bool {
    *picture = null_mut();
    let it = FLAC__metadata_simple_iterator_new();
    if it.is_null() { return 0; }
    if FLAC__metadata_simple_iterator_init(it, filename, 1, 1) == 0 {
        FLAC__metadata_simple_iterator_delete(it);
        return 0;
    }
    let mut best = (0u64, 0u32);
    loop {
        if (*it).header.kind == 6 {
            let b = FLAC__metadata_simple_iterator_get_block(it);
            if b.is_null() { break; }
            let p = &(*b).data.picture;
            let score = (u64::from(p.width) * u64::from(p.height), p.depth);
            if (kind == -1 || kind == p.kind)
                && optional_string_matches(mime_type.cast(), p.mime_type)
                && optional_string_matches(description, p.description)
                && p.width <= max_width && p.height <= max_height
                && p.depth <= max_depth && p.colors <= max_colors && score > best
            {
                delete_block(*picture);
                *picture = b;
                best = score;
            } else {
                delete_block(b);
            }
        }
        if FLAC__metadata_simple_iterator_next(it) == 0 { break; }
    }
    FLAC__metadata_simple_iterator_delete(it);
    Bool::from(!(*picture).is_null())
}
