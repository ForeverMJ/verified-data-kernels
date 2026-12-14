#![crate_type = "cdylib"]
#![allow(non_snake_case, non_camel_case_types)]

use std::ffi::{c_int, c_uint, c_void};
use std::mem::size_of;
use std::ptr::{self, addr_of, addr_of_mut, null, null_mut};

const MAGIC: u32 = 0xFD2FB528;
const SKIP_MAGIC: u32 = 0x184D2A50;
const DICT_MAGIC: u32 = 0xEC30A437;
const BLOCK_MAX: usize = 1 << 17;
const UNKNOWN: u64 = u64::MAX;
const CONTENT_ERROR: u64 = u64::MAX - 1;

const FRAME_START: u32 = 0;
const FRAME_HEADER: u32 = 1;
const BLOCK_HEADER: u32 = 2;
const BLOCK: u32 = 3;
const LAST_BLOCK: u32 = 4;
const CHECKSUM: u32 = 5;
const SKIP_HEADER: u32 = 6;
const SKIP: u32 = 7;

const INIT: u32 = 0;
const LOAD_HEADER: u32 = 1;
const READ: u32 = 2;
const LOAD: u32 = 3;
const FLUSH: u32 = 4;

const RAW: u32 = 0;
const RLE: u32 = 1;
const COMPRESSED: u32 = 2;
const RESERVED: u32 = 3;

const fn err(n: usize) -> usize {
    0usize.wrapping_sub(n)
}

fn failed(n: usize) -> bool {
    n > err(120)
}

macro_rules! forward {
    ($expr:expr) => {{
        let n = $expr;
        if failed(n) {
            return n;
        }
        n
    }};
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ZSTD_FrameHeader {
    pub frameContentSize: u64,
    pub windowSize: u64,
    pub blockSizeMax: c_uint,
    pub frameType: c_uint,
    pub headerSize: c_uint,
    pub dictID: c_uint,
    pub checksumFlag: c_uint,
    pub _reserved1: c_uint,
    pub _reserved2: c_uint,
}

#[repr(C)]
pub struct ZSTD_bounds {
    pub error: usize,
    pub lowerBound: c_int,
    pub upperBound: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_customMem {
    pub customAlloc: Option<unsafe extern "C" fn(*mut c_void, usize) -> *mut c_void>,
    pub customFree: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    pub opaque: *mut c_void,
}

const DEFAULT_MEM: ZSTD_customMem = ZSTD_customMem {
    customAlloc: None,
    customFree: None,
    opaque: null_mut(),
};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_inBuffer {
    pub src: *const c_void,
    pub size: usize,
    pub pos: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_outBuffer {
    pub dst: *mut c_void,
    pub size: usize,
    pub pos: usize,
}

#[repr(C)]
pub struct ZSTD_DDict {
    _opaque: [u8; 0],
}

#[repr(C)]
struct SeqSymbol {
    nextState: u16,
    nbAdditionalBits: u8,
    nbBits: u8,
    baseValue: u32,
}

#[repr(C)]
pub struct ZSTD_entropyDTables_t {
    LLTable: [SeqSymbol; 513],
    OFTable: [SeqSymbol; 257],
    MLTable: [SeqSymbol; 513],
    hufTable: [u32; 4097],
    rep: [u32; 3],
    workspace: [u32; 157],
}

#[repr(C)]
struct XXH64State {
    total_len: u64,
    v: [u64; 4],
    mem64: [u64; 4],
    memsize: u32,
    reserved32: u32,
    reserved64: u64,
}

#[repr(C)]
struct DictSet {
    table: *mut *const ZSTD_DDict,
    capacity: usize,
    count: usize,
}

#[repr(C)]
pub struct ZSTD_DCtx {
    LLTptr: *const SeqSymbol,
    MLTptr: *const SeqSymbol,
    OFTptr: *const SeqSymbol,
    HUFptr: *const u32,
    entropy: ZSTD_entropyDTables_t,
    workspace: [u32; 640],
    previousDstEnd: *const u8,
    prefixStart: *const u8,
    virtualStart: *const u8,
    dictEnd: *const u8,
    expected: usize,
    fParams: ZSTD_FrameHeader,
    processedCSize: u64,
    decodedSize: u64,
    bType: u32,
    stage: u32,
    litEntropy: u32,
    fseEntropy: u32,
    xxhState: XXH64State,
    headerSize: usize,
    format: u32,
    forceIgnoreChecksum: u32,
    validateChecksum: u32,
    litPtr: *const u8,
    customMem: ZSTD_customMem,
    litSize: usize,
    rleSize: usize,
    staticSize: usize,
    isFrameDecompression: c_int,
    bmi2: c_int,
    ddictLocal: *mut ZSTD_DDict,
    ddict: *const ZSTD_DDict,
    dictID: u32,
    ddictIsCold: c_int,
    dictUses: c_int,
    ddictSet: *mut DictSet,
    refMultipleDDicts: u32,
    disableHufAsm: c_int,
    maxBlockSizeParam: c_int,
    streamStage: u32,
    inBuff: *mut u8,
    inBuffSize: usize,
    inPos: usize,
    maxWindowSize: usize,
    outBuff: *mut u8,
    outBuffSize: usize,
    outStart: usize,
    outEnd: usize,
    lhSize: usize,
    hostageByte: u32,
    noForwardProgress: c_int,
    outBufferMode: u32,
    expectedOutBuffer: ZSTD_outBuffer,
    litBuffer: *mut u8,
    litBufferEnd: *const u8,
    litBufferLocation: u32,
    litExtraBuffer: [u8; 65568],
    headerBuffer: [u8; 18],
    oversizedDuration: usize,
    traceCtx: u64,
    traceDictSize: usize,
}

pub type ZSTD_DStream = ZSTD_DCtx;

#[repr(C)]
#[derive(Default)]
struct BlockProperties {
    blockType: u32,
    lastBlock: u32,
    origSize: u32,
}

#[repr(C)]
struct Trace {
    version: u32,
    streaming: c_int,
    dictionaryID: u32,
    dictionaryIsCold: c_int,
    dictionarySize: usize,
    uncompressedSize: usize,
    compressedSize: usize,
    params: *const c_void,
    cctx: *const c_void,
    dctx: *const ZSTD_DCtx,
}

type TraceBegin = unsafe extern "C" fn(*const ZSTD_DCtx) -> u64;
type TraceEnd = unsafe extern "C" fn(u64, *const Trace);

std::arch::global_asm!(
    ".text",
    ".weak ZSTD_trace_decompress_begin",
    ".weak ZSTD_trace_decompress_end",
    ".globl rust_zstd_trace_begin_address",
    ".hidden rust_zstd_trace_begin_address",
    ".type rust_zstd_trace_begin_address,@function",
    "rust_zstd_trace_begin_address:",
    "mov rax, qword ptr [rip + ZSTD_trace_decompress_begin@GOTPCREL]",
    "ret",
    ".size rust_zstd_trace_begin_address, .-rust_zstd_trace_begin_address",
    ".globl rust_zstd_trace_end_address",
    ".hidden rust_zstd_trace_end_address",
    ".type rust_zstd_trace_end_address,@function",
    "rust_zstd_trace_end_address:",
    "mov rax, qword ptr [rip + ZSTD_trace_decompress_end@GOTPCREL]",
    "ret",
    ".size rust_zstd_trace_end_address, .-rust_zstd_trace_end_address",
);

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn calloc(count: usize, size: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn rust_zstd_trace_begin_address() -> Option<TraceBegin>;
    fn rust_zstd_trace_end_address() -> Option<TraceEnd>;
}

// Symbols owned by the dictionary, block, entropy, and checksum companion units.
extern "C" {
    fn ZSTD_freeDDict(p: *mut ZSTD_DDict) -> usize;
    fn ZSTD_sizeof_DDict(p: *const ZSTD_DDict) -> usize;
    fn ZSTD_getDictID_fromDDict(p: *const ZSTD_DDict) -> u32;
    fn ZSTD_DDict_dictContent(p: *const ZSTD_DDict) -> *const u8;
    fn ZSTD_DDict_dictSize(p: *const ZSTD_DDict) -> usize;
    fn ZSTD_copyDDictParameters(c: *mut ZSTD_DCtx, p: *const ZSTD_DDict);
    fn ZSTD_createDDict_advanced_internal(
        out: *mut *mut ZSTD_DDict, dict: *const c_void, size: usize,
        method: u32, content: u32, mem: ZSTD_customMem,
    ) -> usize;
    fn ZSTD_getcBlockSize(src: *const u8, size: usize, props: *mut BlockProperties) -> usize;
    fn ZSTD_checkContinuity(c: *mut ZSTD_DCtx, dst: *const u8, size: usize);
    fn ZSTD_decompressBlock_internal(
        c: *mut ZSTD_DCtx, dst: *mut u8, cap: usize,
        src: *const u8, size: usize, streaming: u32,
    ) -> usize;
    fn ZSTD_buildFSETable(
        table: *mut SeqSymbol, counts: *const i16, max: u32, bases: *const u32,
        extra: *const u8, log: u32, workspace: *mut c_void, space: usize, bmi2: c_int,
    );
    fn HUF_readDTableX2_wksp(
        table: *mut u32, src: *const u8, size: usize,
        workspace: *mut c_void, space: usize, flags: c_int,
    ) -> usize;
    fn FSE_readNCount(
        counts: *mut i16, max: *mut u32, log: *mut u32, src: *const u8, size: usize,
    ) -> usize;
    fn ZSTD_XXH64(src: *const c_void, size: usize, seed: u64) -> u64;
    fn ZSTD_XXH64_reset(state: *mut XXH64State, seed: u64) -> u32;
    fn ZSTD_XXH64_update(state: *mut XXH64State, src: *const u8, size: usize) -> u32;
    fn ZSTD_XXH64_digest(state: *const XXH64State) -> u64;
}

unsafe fn alloc(n: usize, m: ZSTD_customMem) -> *mut c_void {
    match m.customAlloc {
        Some(f) => f(m.opaque, n),
        None => malloc(n),
    }
}

unsafe fn alloc_zeroed(n: usize, m: ZSTD_customMem) -> *mut c_void {
    match m.customAlloc {
        Some(f) => {
            let p = f(m.opaque, n);
            if !p.is_null() {
                p.cast::<u8>().write_bytes(0, n);
            }
            p
        }
        None => calloc(1, n),
    }
}

unsafe fn release(p: *mut c_void, m: ZSTD_customMem) {
    if !p.is_null() {
        match m.customFree {
            Some(f) => f(m.opaque, p),
            None => free(p),
        }
    }
}

#[inline]
unsafe fn le32(p: *const u8) -> u32 {
    u32::from_le(p.cast::<u32>().read_unaligned())
}

unsafe fn field(p: *const u8, n: usize) -> u64 {
    match n {
        0 => 0,
        1 => *p as u64,
        2 => u16::from_le(p.cast::<u16>().read_unaligned()) as u64,
        4 => le32(p) as u64,
        8 => u64::from_le(p.cast::<u64>().read_unaligned()),
        _ => unreachable!(),
    }
}

fn is_skip(m: u32) -> bool {
    m & 0xffff_fff0 == SKIP_MAGIC
}

fn starting(format: u32) -> usize {
    if format == 0 { 5 } else { 1 }
}

fn minimum_header(format: u32) -> usize {
    starting(format) + 1
}

const DICT_FIELD: [usize; 4] = [0, 1, 2, 4];
const CONTENT_FIELD: [usize; 4] = [0, 2, 4, 8];

unsafe fn header_size(src: *const u8, size: usize, format: u32) -> usize {
    let n = starting(format);
    if size < n {
        return err(72);
    }
    let d = *src.add(n - 1);
    let single = d & 32 != 0;
    let fcs = (d >> 6) as usize;
    n + usize::from(!single) + DICT_FIELD[(d & 3) as usize]
        + CONTENT_FIELD[fcs] + usize::from(single && fcs == 0)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_isFrame(src: *const c_void, size: usize) -> c_uint {
    if size < 4 {
        return 0;
    }
    let m = le32(src.cast());
    (m == MAGIC || is_skip(m)) as c_uint
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_isSkippableFrame(src: *const c_void, size: usize) -> c_uint {
    (size >= 4 && is_skip(le32(src.cast()))) as c_uint
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_frameHeaderSize(src: *const c_void, size: usize) -> usize {
    if size < 5 {
        err(72)
    } else if is_skip(le32(src.cast())) {
        8
    } else {
        header_size(src.cast(), size, 0)
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_getFrameHeader_advanced(
    out: *mut ZSTD_FrameHeader, src: *const c_void, size: usize, format: u32,
) -> usize {
    let src = src.cast::<u8>();
    let n = starting(format);
    if size != 0 && src.is_null() {
        return err(1);
    }
    if size < n {
        if size != 0 && format != 1 {
            let mut regular = MAGIC.to_le_bytes();
            let mut skip = SKIP_MAGIC.to_le_bytes();
            let len = size.min(4);
            ptr::copy_nonoverlapping(src, regular.as_mut_ptr(), len);
            ptr::copy_nonoverlapping(src, skip.as_mut_ptr(), len);
            if u32::from_le_bytes(regular) != MAGIC && !is_skip(u32::from_le_bytes(skip)) {
                return err(10);
            }
        }
        return n;
    }
    out.write_bytes(0, 1);
    if format != 1 {
        let m = le32(src);
        if m != MAGIC {
            if !is_skip(m) {
                return err(10);
            }
            if size < 8 {
                return 8;
            }
            (*out).frameType = 1;
            (*out).dictID = m - SKIP_MAGIC;
            (*out).headerSize = 8;
            (*out).frameContentSize = le32(src.add(4)) as u64;
            return 0;
        }
    }
    let hs = header_size(src, size, format);
    if size < hs {
        return hs;
    }
    (*out).headerSize = hs as u32;
    let d = *src.add(n - 1);
    if d & 8 != 0 {
        return err(14);
    }
    let single = d & 32 != 0;
    let mut p = n;
    let mut window = 0;
    if !single {
        let wd = *src.add(p);
        p += 1;
        let log = (wd >> 3) + 10;
        if log > 31 {
            return err(16);
        }
        window = 1u64 << log;
        window += (window >> 3) * u64::from(wd & 7);
    }
    let dn = DICT_FIELD[(d & 3) as usize];
    let dict = field(src.add(p), dn);
    p += dn;
    let content = match d >> 6 {
        0 if single => field(src.add(p), 1),
        0 => UNKNOWN,
        1 => field(src.add(p), 2) + 256,
        2 => field(src.add(p), 4),
        _ => {
            let v = field(src.add(p), 8);
            if v >= CONTENT_ERROR {
                return err(20);
            }
            v
        }
    };
    if single {
        window = content;
    }
    (*out).frameContentSize = content;
    (*out).windowSize = window;
    (*out).blockSizeMax = window.min(BLOCK_MAX as u64) as u32;
    (*out).dictID = dict as u32;
    (*out).checksumFlag = ((d >> 2) & 1) as u32;
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_getFrameHeader(
    out: *mut ZSTD_FrameHeader, src: *const c_void, size: usize,
) -> usize {
    ZSTD_getFrameHeader_advanced(out, src, size, 0)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_getFrameContentSize(src: *const c_void, size: usize) -> u64 {
    let mut h = ZSTD_FrameHeader::default();
    if ZSTD_getFrameHeader(&mut h, src, size) != 0 {
        CONTENT_ERROR
    } else if h.frameType == 1 {
        0
    } else {
        h.frameContentSize
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_getDecompressedSize(src: *const c_void, size: usize) -> u64 {
    let n = ZSTD_getFrameContentSize(src, size);
    if n >= CONTENT_ERROR { 0 } else { n }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_getDictID_fromFrame(src: *const c_void, size: usize) -> c_uint {
    let mut h = ZSTD_FrameHeader::default();
    if failed(ZSTD_getFrameHeader(&mut h, src, size)) || h.frameType == 1 {
        0
    } else {
        h.dictID
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_getDictID_fromDict(dict: *const c_void, size: usize) -> c_uint {
    let p = dict.cast::<u8>();
    if size < 8 || le32(p) != DICT_MAGIC { 0 } else { le32(p.add(4)) }
}

unsafe fn skip_size(src: *const u8, size: usize) -> usize {
    if size < 8 {
        return err(72);
    }
    let n = 8 + le32(src.add(4)) as usize;
    if n > size { err(72) } else { n }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_readSkippableFrame(
    dst: *mut c_void, cap: usize, variant: *mut c_uint, src: *const c_void, size: usize,
) -> usize {
    if size < 8 {
        return err(72);
    }
    let src = src.cast::<u8>();
    let m = le32(src);
    if !is_skip(m) {
        return err(14);
    }
    let n = forward!(skip_size(src, size)) - 8;
    if n > cap {
        return err(70);
    }
    if n != 0 && !dst.is_null() {
        ptr::copy(src.add(8), dst.cast(), n);
    }
    if !variant.is_null() {
        *variant = m - SKIP_MAGIC;
    }
    n
}

struct FrameInfo {
    blocks: usize,
    compressed: usize,
    bound: u64,
}

unsafe fn frame_info(src: *const u8, size: usize, format: u32) -> Result<FrameInfo, usize> {
    if format == 0 && size >= 8 && is_skip(le32(src)) {
        return Ok(FrameInfo { blocks: 0, compressed: skip_size(src, size), bound: 0 });
    }
    let mut h = ZSTD_FrameHeader::default();
    let r = ZSTD_getFrameHeader_advanced(&mut h, src.cast(), size, format);
    if r != 0 {
        return Err(if failed(r) { r } else { err(72) });
    }
    let mut at = h.headerSize as usize;
    let mut blocks = 0usize;
    loop {
        let mut b = BlockProperties::default();
        let n = ZSTD_getcBlockSize(src.add(at), size - at, &mut b);
        if failed(n) {
            return Err(n);
        }
        if n + 3 > size - at {
            return Err(err(72));
        }
        at += n + 3;
        blocks += 1;
        if b.lastBlock != 0 {
            break;
        }
    }
    if h.checksumFlag != 0 {
        if size - at < 4 {
            return Err(err(72));
        }
        at += 4;
    }
    let bound = if h.frameContentSize == UNKNOWN {
        (blocks as u64).wrapping_mul(h.blockSizeMax as u64)
    } else {
        h.frameContentSize
    };
    Ok(FrameInfo { blocks, compressed: at, bound })
}

unsafe fn frame_compressed_size(src: *const u8, size: usize, format: u32) -> usize {
    match frame_info(src, size, format) {
        Ok(i) => i.compressed,
        Err(e) => e,
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_findFrameCompressedSize(src: *const c_void, size: usize) -> usize {
    frame_compressed_size(src.cast(), size, 0)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_findDecompressedSize(src: *const c_void, mut size: usize) -> u64 {
    let mut p = src.cast::<u8>();
    let mut total = 0u64;
    while size >= 5 {
        let n = if is_skip(le32(p)) {
            skip_size(p, size)
        } else {
            let fcs = ZSTD_getFrameContentSize(p.cast(), size);
            if fcs >= CONTENT_ERROR {
                return fcs;
            }
            let Some(sum) = total.checked_add(fcs) else { return CONTENT_ERROR };
            total = sum;
            frame_compressed_size(p, size, 0)
        };
        if failed(n) {
            return CONTENT_ERROR;
        }
        p = p.add(n);
        size -= n;
    }
    if size != 0 { CONTENT_ERROR } else { total }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_decompressBound(src: *const c_void, mut size: usize) -> u64 {
    let mut p = src.cast::<u8>();
    let mut total = 0;
    while size != 0 {
        let Ok(i) = frame_info(p, size, 0) else { return CONTENT_ERROR };
        if failed(i.compressed) || i.bound >= CONTENT_ERROR - total {
            return CONTENT_ERROR;
        }
        total += i.bound;
        p = p.add(i.compressed);
        size -= i.compressed;
    }
    total
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_decompressionMargin(src: *const c_void, mut size: usize) -> usize {
    let mut p = src.cast::<u8>();
    let mut margin = 0usize;
    let mut block = 0;
    while size != 0 {
        let i = frame_info(p, size, 0);
        let mut h = ZSTD_FrameHeader::default();
        forward!(ZSTD_getFrameHeader(&mut h, p.cast(), size));
        let Ok(i) = i else { return err(20) };
        if failed(i.compressed) || i.bound == CONTENT_ERROR {
            return err(20);
        }
        if h.frameType == 0 {
            margin = margin.wrapping_add(h.headerSize as usize + 4 * h.checksumFlag as usize);
            margin = margin.wrapping_add(3usize.wrapping_mul(i.blocks));
            block = block.max(h.blockSizeMax);
        } else {
            margin = margin.wrapping_add(i.compressed);
        }
        p = p.add(i.compressed);
        size -= i.compressed;
    }
    margin.wrapping_add(block as usize)
}

unsafe fn reset_parameters(c: *mut ZSTD_DCtx) {
    (*c).format = 0;
    (*c).maxWindowSize = (1 << 27) + 1;
    (*c).outBufferMode = 0;
    (*c).forceIgnoreChecksum = 0;
    (*c).refMultipleDDicts = 0;
    (*c).disableHufAsm = 0;
    (*c).maxBlockSizeParam = 0;
}

unsafe fn init_context(c: *mut ZSTD_DCtx, m: ZSTD_customMem) {
    (*c).customMem = m;
    (*c).staticSize = 0;
    (*c).ddict = null();
    (*c).ddictLocal = null_mut();
    (*c).dictEnd = null();
    (*c).ddictIsCold = 0;
    (*c).dictUses = 0;
    (*c).inBuff = null_mut();
    (*c).inBuffSize = 0;
    (*c).outBuffSize = 0;
    (*c).streamStage = INIT;
    (*c).stage = FRAME_START;
    (*c).expected = 0;
    (*c).noForwardProgress = 0;
    (*c).oversizedDuration = 0;
    (*c).isFrameDecompression = 1;
    use std::arch::x86_64::{__cpuid, __cpuid_count};
    let bmi = (1 << 3) | (1 << 8);
    (*c).bmi2 = (__cpuid(0).eax >= 7 && __cpuid_count(7, 0).ebx & bmi == bmi) as c_int;
    (*c).ddictSet = null_mut();
    reset_parameters(c);
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_createDCtx_advanced(m: ZSTD_customMem) -> *mut ZSTD_DCtx {
    if m.customAlloc.is_some() != m.customFree.is_some() {
        return null_mut();
    }
    let c = alloc(size_of::<ZSTD_DCtx>(), m).cast::<ZSTD_DCtx>();
    if !c.is_null() {
        init_context(c, m);
    }
    c
}

#[no_mangle]
pub extern "C" fn ZSTD_createDCtx() -> *mut ZSTD_DCtx {
    unsafe { ZSTD_createDCtx_advanced(DEFAULT_MEM) }
}

#[no_mangle]
pub extern "C" fn ZSTD_createDStream() -> *mut ZSTD_DStream {
    ZSTD_createDCtx()
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_createDStream_advanced(m: ZSTD_customMem) -> *mut ZSTD_DStream {
    ZSTD_createDCtx_advanced(m)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_initStaticDCtx(p: *mut c_void, size: usize) -> *mut ZSTD_DCtx {
    if p.is_null() || (p as usize & 7) != 0 || size < size_of::<ZSTD_DCtx>() {
        return null_mut();
    }
    let c = p.cast::<ZSTD_DCtx>();
    init_context(c, DEFAULT_MEM);
    (*c).staticSize = size;
    (*c).inBuff = c.add(1).cast();
    c
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_initStaticDStream(p: *mut c_void, size: usize) -> *mut ZSTD_DStream {
    ZSTD_initStaticDCtx(p, size)
}

unsafe fn clear_dict(c: *mut ZSTD_DCtx) {
    ZSTD_freeDDict((*c).ddictLocal);
    (*c).ddictLocal = null_mut();
    (*c).ddict = null();
    (*c).dictUses = 0;
}

unsafe fn clear_set(c: *mut ZSTD_DCtx) {
    let s = (*c).ddictSet;
    if !s.is_null() {
        let m = (*c).customMem;
        release((*s).table.cast(), m);
        release(s.cast(), m);
        (*c).ddictSet = null_mut();
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_freeDCtx(c: *mut ZSTD_DCtx) -> usize {
    if c.is_null() {
        return 0;
    }
    if (*c).staticSize != 0 {
        return err(64);
    }
    let m = (*c).customMem;
    clear_dict(c);
    release((*c).inBuff.cast(), m);
    (*c).inBuff = null_mut();
    clear_set(c);
    release(c.cast(), m);
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_freeDStream(c: *mut ZSTD_DStream) -> usize {
    ZSTD_freeDCtx(c)
}

#[no_mangle]
pub extern "C" fn ZSTD_estimateDCtxSize() -> usize {
    size_of::<ZSTD_DCtx>()
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_sizeof_DCtx(c: *const ZSTD_DCtx) -> usize {
    if c.is_null() {
        return 0;
    }
    size_of::<ZSTD_DCtx>() + ZSTD_sizeof_DDict((*c).ddictLocal) + (*c).inBuffSize + (*c).outBuffSize
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_sizeof_DStream(c: *const ZSTD_DStream) -> usize {
    ZSTD_sizeof_DCtx(c)
}

fn decoding_size(window: u64, content: u64, block: usize) -> usize {
    let n = window.min(BLOCK_MAX as u64).min(block as u64);
    content.min(window.wrapping_add(2 * n + 64)) as usize
}

#[no_mangle]
pub extern "C" fn ZSTD_decodingBufferSize_min(window: u64, content: u64) -> usize {
    decoding_size(window, content, BLOCK_MAX)
}

#[no_mangle]
pub extern "C" fn ZSTD_estimateDStreamSize(window: usize) -> usize {
    size_of::<ZSTD_DCtx>()
        .wrapping_add(window.min(BLOCK_MAX))
        .wrapping_add(ZSTD_decodingBufferSize_min(window as u64, UNKNOWN))
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_estimateDStreamSize_fromFrame(src: *const c_void, size: usize) -> usize {
    let mut h = ZSTD_FrameHeader::default();
    if forward!(ZSTD_getFrameHeader(&mut h, src, size)) != 0 {
        return err(72);
    }
    if h.windowSize > 1u64 << 31 {
        return err(16);
    }
    ZSTD_estimateDStreamSize(h.windowSize as usize)
}

#[no_mangle]
pub extern "C" fn ZSTD_DStreamInSize() -> usize {
    BLOCK_MAX + 3
}

#[no_mangle]
pub extern "C" fn ZSTD_DStreamOutSize() -> usize {
    BLOCK_MAX
}

#[no_mangle]
pub extern "C" fn ZSTD_dParam_getBounds(param: u32) -> ZSTD_bounds {
    let (error, lowerBound, upperBound) = match param {
        100 => (0, 10, 31),
        1000..=1004 => (0, 0, 1),
        1005 => (0, 1 << 10, BLOCK_MAX as c_int),
        _ => (err(40), 0, 0),
    };
    ZSTD_bounds { error, lowerBound, upperBound }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_DCtx_getParameter(c: *mut ZSTD_DCtx, param: u32, out: *mut c_int) -> usize {
    let value = match param {
        100 => 31 - ((*c).maxWindowSize as u32).leading_zeros() as c_int,
        1000 => (*c).format as c_int,
        1001 => (*c).outBufferMode as c_int,
        1002 => (*c).forceIgnoreChecksum as c_int,
        1003 => (*c).refMultipleDDicts as c_int,
        1004 => (*c).disableHufAsm,
        1005 => (*c).maxBlockSizeParam,
        _ => return err(40),
    };
    *out = value;
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_DCtx_setParameter(c: *mut ZSTD_DCtx, param: u32, mut v: c_int) -> usize {
    if (*c).streamStage != INIT {
        return err(60);
    }
    let b = ZSTD_dParam_getBounds(param);
    if b.error != 0 {
        return b.error;
    }
    if param == 100 && v == 0 {
        v = 27;
    }
    if !(param == 1005 && v == 0) && (v < b.lowerBound || v > b.upperBound) {
        return err(42);
    }
    match param {
        100 => (*c).maxWindowSize = 1usize << v,
        1000 => (*c).format = v as u32,
        1001 => (*c).outBufferMode = v as u32,
        1002 => (*c).forceIgnoreChecksum = v as u32,
        1003 => {
            if (*c).staticSize != 0 {
                return err(40);
            }
            if v == 0 {
                clear_set(c);
            }
            (*c).refMultipleDDicts = v as u32;
        }
        1004 => (*c).disableHufAsm = v,
        1005 => (*c).maxBlockSizeParam = v,
        _ => return err(40),
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_DCtx_setFormat(c: *mut ZSTD_DCtx, format: u32) -> usize {
    ZSTD_DCtx_setParameter(c, 1000, format as c_int)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_DCtx_setMaxWindowSize(c: *mut ZSTD_DCtx, size: usize) -> usize {
    if (*c).streamStage != INIT {
        return err(60);
    }
    if size < (1usize << 10) || size > (1usize << 31) {
        return err(42);
    }
    (*c).maxWindowSize = size;
    0
}

unsafe fn reset_session(c: *mut ZSTD_DCtx) {
    if (*c).streamStage != INIT && (*c).dictUses == 1 {
        clear_dict(c);
    }
    (*c).streamStage = INIT;
    (*c).noForwardProgress = 0;
    (*c).isFrameDecompression = 1;
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_DCtx_reset(c: *mut ZSTD_DCtx, directive: u32) -> usize {
    if directive == 1 || directive == 3 {
        reset_session(c);
    }
    if directive == 2 || directive == 3 {
        if (*c).streamStage != INIT {
            return err(60);
        }
        clear_dict(c);
        clear_set(c);
        reset_parameters(c);
    }
    0
}

unsafe fn dict_slot(s: *const DictSet, id: u32) -> *mut *const ZSTD_DDict {
    let mask = (*s).capacity - 1;
    let mut n = ZSTD_XXH64(addr_of!(id).cast(), size_of::<u32>(), 0) as usize & mask;
    loop {
        let slot = (*s).table.add(n);
        if (*slot).is_null() || ZSTD_getDictID_fromDDict(*slot) == id {
            return slot;
        }
        n = (n + 1) & mask;
    }
}

unsafe fn emplace(s: *mut DictSet, d: *const ZSTD_DDict) -> usize {
    if (*s).count == (*s).capacity {
        return err(1);
    }
    let slot = dict_slot(s, ZSTD_getDictID_fromDDict(d));
    if (*slot).is_null() {
        (*s).count += 1;
    }
    *slot = d;
    0
}

unsafe fn add_dict(c: *mut ZSTD_DCtx, d: *const ZSTD_DDict) -> usize {
    let m = (*c).customMem;
    if (*c).ddictSet.is_null() {
        let s = alloc(size_of::<DictSet>(), m).cast::<DictSet>();
        if s.is_null() {
            return err(64);
        }
        let table = alloc_zeroed(64 * size_of::<*const ZSTD_DDict>(), m).cast::<*const ZSTD_DDict>();
        if table.is_null() {
            release(s.cast(), m);
            return err(64);
        }
        s.write(DictSet { table, capacity: 64, count: 0 });
        (*c).ddictSet = s;
    }
    let s = (*c).ddictSet;
    if (*s).count * 4 >= (*s).capacity * 3 {
        let old = (*s).table;
        let n = (*s).capacity;
        let table = alloc_zeroed(2 * n * size_of::<*const ZSTD_DDict>(), m).cast::<*const ZSTD_DDict>();
        if table.is_null() {
            return err(64);
        }
        (*s).table = table;
        (*s).capacity = 2 * n;
        (*s).count = 0;
        for i in 0..n {
            let d = *old.add(i);
            if !d.is_null() {
                forward!(emplace(s, d));
            }
        }
        release(old.cast(), m);
    }
    emplace(s, d)
}

unsafe fn frame_dict(c: *const ZSTD_DCtx, id: u32) -> Result<*const ZSTD_DDict, usize> {
    let d = *dict_slot((*c).ddictSet, id);
    if d.is_null() && id != 0 { Err(err(32)) } else { Ok(d) }
}

unsafe fn get_dict(c: *mut ZSTD_DCtx) -> *const ZSTD_DDict {
    match (*c).dictUses {
        -1 => (*c).ddict,
        1 => {
            (*c).dictUses = 0;
            (*c).ddict
        }
        _ => {
            clear_dict(c);
            null()
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_DCtx_refDDict(c: *mut ZSTD_DCtx, d: *const ZSTD_DDict) -> usize {
    if (*c).streamStage != INIT {
        return err(60);
    }
    clear_dict(c);
    if d.is_null() {
        clear_set(c);
    } else if (*c).refMultipleDDicts != 0 {
        return add_dict(c, d);
    } else {
        (*c).ddict = d;
        (*c).dictUses = -1;
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_DCtx_loadDictionary_advanced(
    c: *mut ZSTD_DCtx, d: *const c_void, n: usize, method: u32, content: u32,
) -> usize {
    if (*c).streamStage != INIT {
        return err(60);
    }
    clear_dict(c);
    clear_set(c);
    if !d.is_null() && n != 0 {
        if (*c).staticSize != 0 {
            return err(64);
        }
        forward!(ZSTD_createDDict_advanced_internal(
            addr_of_mut!((*c).ddictLocal), d, n, method, content, (*c).customMem,
        ));
        (*c).ddict = (*c).ddictLocal;
        (*c).dictUses = -1;
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_DCtx_loadDictionary(c: *mut ZSTD_DCtx, d: *const c_void, n: usize) -> usize {
    ZSTD_DCtx_loadDictionary_advanced(c, d, n, 0, 0)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_DCtx_loadDictionary_byReference(
    c: *mut ZSTD_DCtx, d: *const c_void, n: usize,
) -> usize {
    ZSTD_DCtx_loadDictionary_advanced(c, d, n, 1, 0)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_DCtx_refPrefix_advanced(
    c: *mut ZSTD_DCtx, p: *const c_void, n: usize, content: u32,
) -> usize {
    forward!(ZSTD_DCtx_loadDictionary_advanced(c, p, n, 1, content));
    (*c).dictUses = 1;
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_DCtx_refPrefix(c: *mut ZSTD_DCtx, p: *const c_void, n: usize) -> usize {
    ZSTD_DCtx_refPrefix_advanced(c, p, n, 1)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_resetDStream(c: *mut ZSTD_DStream) -> usize {
    reset_session(c);
    starting((*c).format)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_initDStream(c: *mut ZSTD_DStream) -> usize {
    ZSTD_initDStream_usingDDict(c, null())
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_initDStream_usingDict(
    c: *mut ZSTD_DStream, d: *const c_void, n: usize,
) -> usize {
    reset_session(c);
    forward!(ZSTD_DCtx_loadDictionary(c, d, n));
    starting((*c).format)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_initDStream_usingDDict(c: *mut ZSTD_DStream, d: *const ZSTD_DDict) -> usize {
    reset_session(c);
    forward!(ZSTD_DCtx_refDDict(c, d));
    starting((*c).format)
}

const LL_BASE: [u32; 36] = [
    0, 1, 2, 3, 4, 5, 6, 7,
    8, 9, 10, 11, 12, 13, 14, 15,
    16, 18, 20, 22, 24, 28, 32, 40,
    48, 64, 0x80, 0x100, 0x200, 0x400, 0x800, 0x1000,
    0x2000, 0x4000, 0x8000, 0x10000,
];
const LL_BITS: [u8; 36] = [
    0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0,
    1, 1, 1, 1, 2, 2, 3, 3,
    4, 6, 7, 8, 9, 10, 11, 12,
    13, 14, 15, 16,
];
const OF_BASE: [u32; 32] = {
    let mut a = [0; 32];
    a[1] = 1;
    let mut i = 2;
    while i < 32 {
        a[i] = (1u32 << i) - 3;
        i += 1;
    }
    a
};
const OF_BITS: [u8; 32] = [
    0, 1, 2, 3, 4, 5, 6, 7,
    8, 9, 10, 11, 12, 13, 14, 15,
    16, 17, 18, 19, 20, 21, 22, 23,
    24, 25, 26, 27, 28, 29, 30, 31,
];
const ML_BASE: [u32; 53] = [
    3, 4, 5, 6, 7, 8, 9, 10,
    11, 12, 13, 14, 15, 16, 17, 18,
    19, 20, 21, 22, 23, 24, 25, 26,
    27, 28, 29, 30, 31, 32, 33, 34,
    35, 37, 39, 41, 43, 47, 51, 59,
    67, 83, 99, 0x83, 0x103, 0x203, 0x403, 0x803,
    0x1003, 0x2003, 0x4003, 0x8003, 0x10003,
];
const ML_BITS: [u8; 53] = [
    0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0,
    1, 1, 1, 1, 2, 2, 3, 3,
    4, 4, 5, 7, 8, 9, 10, 11,
    12, 13, 14, 15, 16,
];

#[no_mangle]
pub unsafe extern "C" fn ZSTD_loadDEntropy(
    e: *mut ZSTD_entropyDTables_t, dict: *const c_void, size: usize,
) -> usize {
    if size <= 8 {
        return err(30);
    }
    let src = dict.cast::<u8>();
    let ll = addr_of_mut!((*e).LLTable).cast::<SeqSymbol>();
    let of = addr_of_mut!((*e).OFTable).cast::<SeqSymbol>();
    let ml = addr_of_mut!((*e).MLTable).cast::<SeqSymbol>();
    let h = addr_of_mut!((*e).hufTable).cast::<u32>();
    let workspace = addr_of_mut!((*e).workspace).cast::<c_void>();
    let n = HUF_readDTableX2_wksp(
        h, src.add(8), size - 8, ll.cast(), (513 + 257 + 513) * size_of::<SeqSymbol>(), 1 << 6,
    );
    if failed(n) || n > size - 8 {
        return err(30);
    }
    let mut at = 8 + n;
    for (table, bases, bits, max_log) in [
        (of, &OF_BASE[..], &OF_BITS[..], 8),
        (ml, &ML_BASE[..], &ML_BITS[..], 9),
        (ll, &LL_BASE[..], &LL_BITS[..], 9),
    ] {
        let mut counts = [0i16; 53];
        let max_symbol = (bases.len() - 1) as u32;
        let mut max = max_symbol;
        let mut log = 0;
        let n = FSE_readNCount(counts.as_mut_ptr(), &mut max, &mut log, src.add(at), size - at);
        if failed(n) || n > size - at || max > max_symbol || log > max_log {
            return err(30);
        }
        ZSTD_buildFSETable(
            table, counts.as_ptr(), max, bases.as_ptr(), bits.as_ptr(), log,
            workspace, size_of::<[u32; 157]>(), 0,
        );
        at += n;
    }
    if size - at < 12 {
        return err(30);
    }
    let content = size - at - 12;
    for i in 0..3 {
        let rep = le32(src.add(at));
        at += 4;
        if rep == 0 || rep as usize > content {
            return err(30);
        }
        addr_of_mut!((*e).rep).cast::<u32>().add(i).write(rep);
    }
    at
}

unsafe fn trace_end(c: *const ZSTD_DCtx, decoded: u64, compressed: u64, streaming: c_int) {
    let trace_ctx = (*c).traceCtx;
    if trace_ctx == 0 {
        return;
    }
    if let Some(f) = rust_zstd_trace_end_address() {
        let dictionarySize = (*c).traceDictSize;
        let trace = Trace {
            version: 10600,
            streaming,
            dictionaryID: if dictionarySize != 0 { (*c).dictID } else { 0 },
            dictionaryIsCold: if dictionarySize != 0 { (*c).ddictIsCold } else { 0 },
            dictionarySize,
            uncompressedSize: decoded as usize,
            compressedSize: compressed as usize,
            params: null(),
            cctx: null(),
            dctx: c,
        };
        f(trace_ctx, &trace);
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_decompressBegin(c: *mut ZSTD_DCtx) -> usize {
    (*c).traceCtx = match rust_zstd_trace_begin_address() {
        Some(f) => f(c),
        None => 0,
    };
    (*c).traceDictSize = 0;
    (*c).expected = starting((*c).format);
    (*c).stage = FRAME_START;
    (*c).processedCSize = 0;
    (*c).decodedSize = 0;
    (*c).previousDstEnd = null();
    (*c).prefixStart = null();
    (*c).virtualStart = null();
    (*c).dictEnd = null();
    addr_of_mut!((*c).entropy.hufTable).cast::<u32>().write(12 * 0x1000001);
    (*c).litEntropy = 0;
    (*c).fseEntropy = 0;
    (*c).dictID = 0;
    (*c).bType = RESERVED;
    (*c).isFrameDecompression = 1;
    (*c).entropy.rep = [1, 4, 8];
    (*c).LLTptr = addr_of!((*c).entropy.LLTable).cast();
    (*c).MLTptr = addr_of!((*c).entropy.MLTable).cast();
    (*c).OFTptr = addr_of!((*c).entropy.OFTable).cast();
    (*c).HUFptr = addr_of!((*c).entropy.hufTable).cast();
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_decompressBegin_usingDict(
    c: *mut ZSTD_DCtx, dict: *const c_void, size: usize,
) -> usize {
    forward!(ZSTD_decompressBegin(c));
    if !dict.is_null() && size != 0 {
        let mut p = dict.cast::<u8>();
        let mut len = size;
        if len >= 8 && le32(p) == DICT_MAGIC {
            (*c).dictID = le32(p.add(4));
            let n = forward!(ZSTD_loadDEntropy(addr_of_mut!((*c).entropy), dict, size));
            p = p.add(n);
            len -= n;
            (*c).litEntropy = 1;
            (*c).fseEntropy = 1;
        }
        let prev = (*c).previousDstEnd;
        (*c).dictEnd = prev;
        (*c).virtualStart = p.wrapping_sub((prev as usize).wrapping_sub((*c).prefixStart as usize));
        (*c).prefixStart = p;
        (*c).previousDstEnd = p.add(len);
    }
    (*c).traceDictSize = if dict.is_null() { 0 } else { size };
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_decompressBegin_usingDDict(c: *mut ZSTD_DCtx, d: *const ZSTD_DDict) -> usize {
    if !d.is_null() {
        let end = ZSTD_DDict_dictContent(d).wrapping_add(ZSTD_DDict_dictSize(d));
        (*c).ddictIsCold = ((*c).dictEnd != end) as c_int;
    }
    forward!(ZSTD_decompressBegin(c));
    if !d.is_null() {
        ZSTD_copyDDictParameters(c, d);
        (*c).traceDictSize = ZSTD_DDict_dictSize(d);
    }
    0
}

unsafe fn decode_header(c: *mut ZSTD_DCtx, s: *const u8, size: usize) -> usize {
    let n = forward!(ZSTD_getFrameHeader_advanced(
        addr_of_mut!((*c).fParams), s.cast(), size, (*c).format,
    ));
    if n != 0 {
        return err(72);
    }
    let id = (*c).fParams.dictID;
    if id != 0 && id != (*c).dictID {
        return err(32);
    }
    (*c).validateChecksum = ((*c).fParams.checksumFlag != 0 && (*c).forceIgnoreChecksum == 0) as u32;
    if (*c).validateChecksum != 0 {
        ZSTD_XXH64_reset(addr_of_mut!((*c).xxhState), 0);
    }
    0
}

unsafe fn raw_block(d: *mut u8, cap: usize, s: *const u8, n: usize) -> usize {
    if n > cap {
        return err(70);
    }
    if n != 0 {
        if d.is_null() {
            return err(74);
        }
        ptr::copy(s, d, n);
    }
    n
}

unsafe fn rle_block(d: *mut u8, cap: usize, byte: u8, n: usize) -> usize {
    if n > cap {
        return err(70);
    }
    if n != 0 {
        if d.is_null() {
            return err(74);
        }
        d.write_bytes(byte, n);
    }
    n
}

unsafe fn limit_block_size(c: *mut ZSTD_DCtx) {
    let n = (*c).maxBlockSizeParam as u32;
    if n != 0 {
        (*c).fParams.blockSizeMax = (*c).fParams.blockSizeMax.min(n);
    }
}

unsafe fn decompress_frame(
    c: *mut ZSTD_DCtx, dst: *mut u8, cap: usize, source: &mut *const u8, size: &mut usize,
) -> usize {
    let len = *size;
    let src = *source;
    let format = (*c).format;
    if len < minimum_header(format) + 3 {
        return err(72);
    }
    let h = forward!(header_size(src, starting(format), format));
    if len < h + 3 {
        return err(72);
    }
    forward!(decode_header(c, src, h));
    limit_block_size(c);
    let mut i = h;
    let mut o = 0;
    loop {
        let mut b = BlockProperties::default();
        let n = forward!(ZSTD_getcBlockSize(src.add(i), len - i, &mut b));
        i += 3;
        if n > len - i {
            return err(72);
        }
        if n > (*c).fParams.blockSizeMax as usize {
            return err(20);
        }
        let ip = src.add(i);
        let op = dst.wrapping_add(o);
        let remaining = cap - o;
        let overlap_cap = (ip as usize).checked_sub(op as usize)
            .map_or(remaining, |gap| remaining.min(gap));
        let decoded = forward!(match b.blockType {
            RAW => raw_block(op, remaining, ip, n),
            RLE => rle_block(op, overlap_cap, *ip, b.origSize as usize),
            COMPRESSED => ZSTD_decompressBlock_internal(c, op, overlap_cap, ip, n, 0),
            _ => err(20),
        });
        if decoded > (*c).fParams.blockSizeMax as usize {
            return err(20);
        }
        if (*c).validateChecksum != 0 {
            ZSTD_XXH64_update(addr_of_mut!((*c).xxhState), op, decoded);
        }
        o += decoded;
        i += n;
        if b.lastBlock != 0 {
            break;
        }
    }
    if (*c).fParams.frameContentSize != UNKNOWN && (*c).fParams.frameContentSize != o as u64 {
        return err(20);
    }
    if (*c).fParams.checksumFlag != 0 {
        if len - i < 4 {
            return err(22);
        }
        if (*c).forceIgnoreChecksum == 0
            && le32(src.add(i)) != ZSTD_XXH64_digest(addr_of!((*c).xxhState)) as u32
        {
            return err(22);
        }
        i += 4;
    }
    trace_end(c, o as u64, i as u64, 0);
    *source = src.add(i);
    *size = len - i;
    o
}

unsafe fn multi_frame(
    c: *mut ZSTD_DCtx, dst: *mut u8, cap: usize, mut src: *const u8, mut size: usize,
    dict: *const c_void, dict_size: usize, ddict: *const ZSTD_DDict, use_set: bool,
) -> usize {
    let mut o = 0;
    let mut completed = false;
    while size >= starting((*c).format) {
        if (*c).format == 0 && is_skip(le32(src)) {
            let n = forward!(skip_size(src, size));
            src = src.add(n);
            size -= n;
            continue;
        }
        let mut d = ddict;
        if use_set {
            let mut h = ZSTD_FrameHeader::default();
            if ZSTD_getFrameHeader_advanced(&mut h, src.cast(), size, (*c).format) == 0
                && h.frameType == 0
            {
                match frame_dict(c, h.dictID) {
                    Ok(found) => d = found,
                    Err(e) => return e,
                }
            }
        }
        if d.is_null() {
            forward!(ZSTD_decompressBegin_usingDict(c, dict, dict_size));
        } else {
            forward!(ZSTD_decompressBegin_usingDDict(c, d));
        }
        let out = dst.wrapping_add(o);
        ZSTD_checkContinuity(c, out, cap - o);
        let n = decompress_frame(c, out, cap - o, &mut src, &mut size);
        if n == err(10) && completed {
            return err(72);
        }
        o += forward!(n);
        completed = true;
    }
    if size != 0 { err(72) } else { o }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_decompressDCtx(
    c: *mut ZSTD_DCtx, dst: *mut c_void, cap: usize, src: *const c_void, size: usize,
) -> usize {
    reset_session(c);
    let use_set = (*c).refMultipleDDicts != 0 && !(*c).ddictSet.is_null();
    let d = if use_set { null() } else { get_dict(c) };
    multi_frame(c, dst.cast(), cap, src.cast(), size, null(), 0, d, use_set)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_decompress(
    dst: *mut c_void, cap: usize, src: *const c_void, size: usize,
) -> usize {
    let c = ZSTD_createDCtx();
    if c.is_null() {
        return err(64);
    }
    let n = ZSTD_decompressDCtx(c, dst, cap, src, size);
    ZSTD_freeDCtx(c);
    n
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_decompress_usingDict(
    c: *mut ZSTD_DCtx, dst: *mut c_void, cap: usize, src: *const c_void, size: usize,
    dict: *const c_void, dict_size: usize,
) -> usize {
    reset_session(c);
    multi_frame(c, dst.cast(), cap, src.cast(), size, dict, dict_size, null(), false)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_decompress_usingDDict(
    c: *mut ZSTD_DCtx, dst: *mut c_void, cap: usize, src: *const c_void, size: usize,
    d: *const ZSTD_DDict,
) -> usize {
    reset_session(c);
    multi_frame(c, dst.cast(), cap, src.cast(), size, null(), 0, d, false)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_insertBlock(c: *mut ZSTD_DCtx, start: *const c_void, size: usize) -> usize {
    let start = start.cast::<u8>();
    ZSTD_checkContinuity(c, start, size);
    if size != 0 {
        (*c).previousDstEnd = start.add(size);
    }
    size
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_nextSrcSizeToDecompress(c: *mut ZSTD_DCtx) -> usize {
    (*c).expected
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_nextInputType(c: *mut ZSTD_DCtx) -> u32 {
    match (*c).stage {
        BLOCK_HEADER => 1,
        BLOCK => 2,
        LAST_BLOCK => 3,
        CHECKSUM => 4,
        SKIP_HEADER | SKIP => 5,
        _ => 0,
    }
}

unsafe fn next_with_input(c: *const ZSTD_DCtx, available: usize) -> usize {
    if matches!((*c).stage, BLOCK | LAST_BLOCK) && (*c).bType == RAW {
        available.min((*c).expected).max(1)
    } else {
        (*c).expected
    }
}

unsafe fn finish_frame(c: *mut ZSTD_DCtx) {
    trace_end(c, (*c).decodedSize, (*c).processedCSize, 1);
    (*c).expected = 0;
    (*c).stage = FRAME_START;
}

unsafe fn finish_block(c: *mut ZSTD_DCtx, last: bool) -> usize {
    if !last {
        (*c).stage = BLOCK_HEADER;
        (*c).expected = 3;
    } else {
        if (*c).fParams.frameContentSize != UNKNOWN && (*c).decodedSize != (*c).fParams.frameContentSize {
            return err(20);
        }
        if (*c).fParams.checksumFlag != 0 {
            (*c).expected = 4;
            (*c).stage = CHECKSUM;
        } else {
            finish_frame(c);
        }
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_decompressContinue(
    c: *mut ZSTD_DCtx, dst: *mut c_void, cap: usize, src: *const c_void, size: usize,
) -> usize {
    let stage = (*c).stage;
    if stage == FRAME_START && (*c).expected == 0 {
        return err(60);
    }
    if size != next_with_input(c, size) {
        return err(72);
    }
    let dst = dst.cast::<u8>();
    let src = src.cast::<u8>();
    ZSTD_checkContinuity(c, dst, cap);
    (*c).processedCSize = (*c).processedCSize.wrapping_add(size as u64);
    let header = addr_of_mut!((*c).headerBuffer).cast::<u8>();

    match stage {
        FRAME_START => {
            if (*c).format == 0 && is_skip(le32(src)) {
                ptr::copy(src, header, size);
                (*c).expected = 8 - size;
                (*c).stage = SKIP_HEADER;
            } else {
                (*c).headerSize = header_size(src, size, (*c).format);
                let n = forward!((*c).headerSize);
                ptr::copy(src, header, size);
                (*c).expected = n - size;
                (*c).stage = FRAME_HEADER;
            }
            0
        }
        FRAME_HEADER => {
            let n = (*c).headerSize;
            ptr::copy(src, header.add(n - size), size);
            forward!(decode_header(c, header, n));
            (*c).expected = 3;
            (*c).stage = BLOCK_HEADER;
            0
        }
        BLOCK_HEADER => {
            let mut b = BlockProperties::default();
            let n = forward!(ZSTD_getcBlockSize(src, 3, &mut b));
            if n > (*c).fParams.blockSizeMax as usize {
                return err(20);
            }
            (*c).expected = n;
            (*c).bType = b.blockType;
            (*c).rleSize = b.origSize as usize;
            if n != 0 {
                (*c).stage = if b.lastBlock != 0 { LAST_BLOCK } else { BLOCK };
                0
            } else if b.blockType != RAW {
                err(20)
            } else {
                finish_block(c, b.lastBlock != 0)
            }
        }
        BLOCK | LAST_BLOCK => {
            let n = forward!(match (*c).bType {
                RAW => {
                    let n = forward!(raw_block(dst, cap, src, size));
                    (*c).expected -= n;
                    n
                }
                RLE => {
                    let n = rle_block(dst, cap, *src, (*c).rleSize);
                    (*c).expected = 0;
                    n
                }
                COMPRESSED => {
                    let n = ZSTD_decompressBlock_internal(c, dst, cap, src, size, 1);
                    (*c).expected = 0;
                    n
                }
                _ => err(20),
            });
            if n > (*c).fParams.blockSizeMax as usize {
                return err(20);
            }
            (*c).decodedSize = (*c).decodedSize.wrapping_add(n as u64);
            if (*c).validateChecksum != 0 {
                ZSTD_XXH64_update(addr_of_mut!((*c).xxhState), dst, n);
            }
            if n != 0 {
                (*c).previousDstEnd = dst.add(n);
            }
            if (*c).expected == 0 {
                forward!(finish_block(c, stage == LAST_BLOCK));
            }
            n
        }
        CHECKSUM => {
            if (*c).validateChecksum != 0
                && le32(src) != ZSTD_XXH64_digest(addr_of!((*c).xxhState)) as u32
            {
                return err(22);
            }
            finish_frame(c);
            0
        }
        SKIP_HEADER => {
            ptr::copy(src, header.add(8 - size), size);
            (*c).expected = le32(header.add(4)) as usize;
            (*c).stage = SKIP;
            0
        }
        SKIP => {
            (*c).expected = 0;
            (*c).stage = FRAME_START;
            0
        }
        _ => err(1),
    }
}

unsafe fn stream_buffers(c: *mut ZSTD_DStream) -> usize {
    let block = (*c).fParams.blockSizeMax as usize;
    let input = block.max(4);
    let output = if (*c).outBufferMode == 0 {
        decoding_size((*c).fParams.windowSize, (*c).fParams.frameContentSize, block)
    } else {
        0
    };
    let needed = input + output;
    if (*c).inBuffSize + (*c).outBuffSize >= needed * 3 {
        (*c).oversizedDuration = (*c).oversizedDuration.wrapping_add(1);
    } else {
        (*c).oversizedDuration = 0;
    }
    if (*c).inBuffSize < input || (*c).outBuffSize < output || (*c).oversizedDuration >= 128 {
        if (*c).staticSize != 0 {
            if needed > (*c).staticSize - size_of::<ZSTD_DCtx>() {
                return err(64);
            }
        } else {
            let m = (*c).customMem;
            release((*c).inBuff.cast(), m);
            (*c).inBuffSize = 0;
            (*c).outBuffSize = 0;
            (*c).inBuff = alloc(needed, m).cast();
            if (*c).inBuff.is_null() {
                return err(64);
            }
        }
        (*c).inBuffSize = input;
        (*c).outBuff = (*c).inBuff.add(input);
        (*c).outBuffSize = output;
    }
    0
}

unsafe fn continue_stream(
    c: *mut ZSTD_DStream, dst: *mut u8, op: &mut usize, output_size: usize,
    src: *const u8, size: usize,
) -> usize {
    let skip = (*c).stage == SKIP;
    if (*c).outBufferMode == 0 {
        let start = (*c).outStart;
        let cap = if skip { 0 } else { (*c).outBuffSize - start };
        let p = (*c).outBuff.add(start);
        let n = forward!(ZSTD_decompressContinue(c, p.cast(), cap, src.cast(), size));
        if n == 0 && !skip {
            (*c).streamStage = READ;
        } else {
            (*c).outEnd = start + n;
            (*c).streamStage = FLUSH;
        }
    } else {
        let cap = if skip { 0 } else { output_size - *op };
        let n = forward!(ZSTD_decompressContinue(c, dst.wrapping_add(*op).cast(), cap, src.cast(), size));
        *op += n;
        (*c).streamStage = READ;
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_decompressStream(
    c: *mut ZSTD_DStream, output: *mut ZSTD_outBuffer, input: *mut ZSTD_inBuffer,
) -> usize {
    let in_buf = *input;
    let out_buf = *output;
    if in_buf.pos > in_buf.size {
        return err(72);
    }
    if out_buf.pos > out_buf.size {
        return err(70);
    }
    if (*c).outBufferMode != 0 && (*c).streamStage != INIT {
        let expect = (*c).expectedOutBuffer;
        if expect.dst != out_buf.dst || expect.pos != out_buf.pos || expect.size != out_buf.size {
            return err(104);
        }
    }
    let src = in_buf.src.cast::<u8>();
    let dst = out_buf.dst.cast::<u8>();
    let mut ip = in_buf.pos;
    let mut op = out_buf.pos;
    let use_set = (*c).refMultipleDDicts != 0 && !(*c).ddictSet.is_null();
    let hbuf = addr_of_mut!((*c).headerBuffer).cast::<u8>();

    loop {
        match (*c).streamStage {
            INIT => {
                (*c).streamStage = LOAD_HEADER;
                (*c).lhSize = 0;
                (*c).inPos = 0;
                (*c).outStart = 0;
                (*c).outEnd = 0;
                (*c).hostageByte = 0;
                (*c).expectedOutBuffer = out_buf;
            }
            LOAD_HEADER => {
                let lh = (*c).lhSize;
                let format = (*c).format;
                let h = forward!(ZSTD_getFrameHeader_advanced(
                    addr_of_mut!((*c).fParams), hbuf.cast(), lh, format,
                ));
                if h != 0 {
                    let need = h - lh;
                    let n = need.min(in_buf.size - ip);
                    if n != 0 {
                        ptr::copy_nonoverlapping(src.add(ip), hbuf.add(lh), n);
                        (*c).lhSize = lh + n;
                        ip += n;
                    }
                    if n < need {
                        (*input).pos = in_buf.size;
                        forward!(ZSTD_getFrameHeader_advanced(
                            addr_of_mut!((*c).fParams), hbuf.cast(), (*c).lhSize, format,
                        ));
                        return h.max(minimum_header(format)) - (*c).lhSize + 3;
                    }
                    continue;
                }
                let params = (*c).fParams;
                let mut frame_ddict = null();
                if use_set && params.frameType == 0 {
                    match frame_dict(c, params.dictID) {
                        Ok(d) => frame_ddict = d,
                        Err(e) => return e,
                    }
                }
                let cap = out_buf.size - op;
                if !src.is_null() && ip - in_buf.pos == lh
                    && params.frameContentSize != UNKNOWN && params.frameType == 0
                    && cap as u64 >= params.frameContentSize
                {
                    let start = src.add(in_buf.pos);
                    let available = in_buf.size - in_buf.pos;
                    let n = frame_compressed_size(start, available, format);
                    if n <= available {
                        let d = if use_set { frame_ddict } else { get_dict(c) };
                        let decoded = forward!(multi_frame(
                            c, dst.wrapping_add(op), cap, start, n, null(), 0, d, false,
                        ));
                        ip = in_buf.pos + n;
                        op += decoded;
                        (*c).expected = 0;
                        (*c).streamStage = INIT;
                        break;
                    }
                }
                if (*c).outBufferMode != 0 && params.frameType == 0
                    && params.frameContentSize != UNKNOWN && (cap as u64) < params.frameContentSize
                {
                    return err(70);
                }
                let d = if use_set { frame_ddict } else { get_dict(c) };
                forward!(ZSTD_decompressBegin_usingDDict(c, d));
                if format == 0 && is_skip(le32(hbuf)) {
                    (*c).expected = le32(hbuf.add(4)) as usize;
                    (*c).stage = SKIP;
                } else {
                    forward!(decode_header(c, hbuf, lh));
                    (*c).processedCSize = lh as u64;
                    (*c).expected = 3;
                    (*c).stage = BLOCK_HEADER;
                }
                (*c).fParams.windowSize = (*c).fParams.windowSize.max(1 << 10);
                if (*c).fParams.windowSize > (*c).maxWindowSize as u64 {
                    return err(16);
                }
                limit_block_size(c);
                forward!(stream_buffers(c));
                (*c).streamStage = READ;
            }
            READ => {
                let available = in_buf.size - ip;
                let n = next_with_input(c, available);
                if n == 0 {
                    (*c).streamStage = INIT;
                    break;
                }
                if n <= available {
                    forward!(continue_stream(c, dst, &mut op, out_buf.size, src.add(ip), n));
                    ip += n;
                } else if available == 0 {
                    break;
                } else {
                    (*c).streamStage = LOAD;
                }
            }
            LOAD => {
                let need = (*c).expected;
                let buffered = (*c).inPos;
                let remaining = need - buffered;
                let n = remaining.min(in_buf.size - ip);
                let buffer = (*c).inBuff;
                if (*c).stage != SKIP {
                    if remaining > (*c).inBuffSize - buffered {
                        return err(20);
                    }
                    if n != 0 {
                        ptr::copy_nonoverlapping(src.add(ip), buffer.add(buffered), n);
                    }
                }
                ip += n;
                (*c).inPos += n;
                if n < remaining {
                    break;
                }
                (*c).inPos = 0;
                forward!(continue_stream(c, dst, &mut op, out_buf.size, buffer, need));
            }
            FLUSH => {
                let start = (*c).outStart;
                let remaining = (*c).outEnd - start;
                let n = remaining.min(out_buf.size - op);
                if n != 0 {
                    ptr::copy_nonoverlapping((*c).outBuff.add(start), dst.add(op), n);
                    op += n;
                    (*c).outStart = start + n;
                }
                if n < remaining {
                    break;
                }
                (*c).streamStage = READ;
                if ((*c).outBuffSize as u64) < (*c).fParams.frameContentSize
                    && (*c).outStart + (*c).fParams.blockSizeMax as usize > (*c).outBuffSize
                {
                    (*c).outStart = 0;
                    (*c).outEnd = 0;
                }
            }
            _ => return err(1),
        }
    }
    (*input).pos = ip;
    (*output).pos = op;
    (*c).expectedOutBuffer = *output;
    if ip == in_buf.pos && op == out_buf.pos {
        (*c).noForwardProgress = (*c).noForwardProgress.wrapping_add(1);
        if (*c).noForwardProgress >= 16 {
            if op == out_buf.size {
                return err(80);
            }
            if ip == in_buf.size {
                return err(82);
            }
        }
    } else {
        (*c).noForwardProgress = 0;
    }

    let hint = (*c).expected;
    if hint != 0 {
        return hint.wrapping_add(3 * usize::from((*c).stage == BLOCK)).wrapping_sub((*c).inPos);
    }
    if (*c).outEnd == (*c).outStart {
        if (*c).hostageByte != 0 {
            if ip >= in_buf.size {
                (*c).streamStage = READ;
                return 1;
            }
            (*input).pos = ip + 1;
        }
        return 0;
    }
    if (*c).hostageByte == 0 {
        (*input).pos = ip.wrapping_sub(1);
        (*c).hostageByte = 1;
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_decompressStream_simpleArgs(
    c: *mut ZSTD_DCtx, dst: *mut c_void, dstCapacity: usize, dstPos: *mut usize,
    src: *const c_void, srcSize: usize, srcPos: *mut usize,
) -> usize {
    let mut output = ZSTD_outBuffer { dst, size: dstCapacity, pos: *dstPos };
    let mut input = ZSTD_inBuffer { src, size: srcSize, pos: *srcPos };
    let r = ZSTD_decompressStream(c, &mut output, &mut input);
    *dstPos = output.pos;
    *srcPos = input.pos;
    r
}
