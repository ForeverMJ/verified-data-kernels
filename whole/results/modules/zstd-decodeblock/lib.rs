#![crate_type = "cdylib"]
#![allow(non_snake_case, non_camel_case_types)]

use std::arch::asm;
use std::arch::x86_64::{_mm_prefetch, _MM_HINT_T0, _MM_HINT_T1};
use std::ffi::{c_int, c_uint, c_void};
use std::mem::size_of;
use std::ptr::{self, addr_of, addr_of_mut};

const BLOCK_MAX: usize = 1 << 17;
const EXTRA: usize = 1 << 16;
const PAD: usize = 32;
const CORRUPTION: usize = 0usize.wrapping_sub(20);
const LITERALS_HEADER: usize = 0usize.wrapping_sub(24);
const DICTIONARY: usize = 0usize.wrapping_sub(30);
const DST_SMALL: usize = 0usize.wrapping_sub(70);
const SRC_WRONG: usize = 0usize.wrapping_sub(72);

const NOT_IN_DST: c_uint = 0;
const IN_DST: c_uint = 1;
const SPLIT: c_uint = 2;

#[inline]
fn is_error(n: usize) -> bool {
    n > 0usize.wrapping_sub(120)
}

#[repr(C)]
pub struct blockProperties_t {
    pub blockType: c_uint,
    pub lastBlock: u32,
    pub origSize: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_seqSymbol {
    pub nextState: u16,
    pub nbAdditionalBits: u8,
    pub nbBits: u8,
    pub baseValue: u32,
}

#[repr(C)]
struct SeqHeader {
    fastMode: u32,
    tableLog: u32,
}

#[repr(C)]
struct EntropyTables {
    LLTable: [ZSTD_seqSymbol; 513],
    OFTable: [ZSTD_seqSymbol; 257],
    MLTable: [ZSTD_seqSymbol; 513],
    hufTable: [u32; 4097],
    rep: [u32; 3],
    workspace: [u32; 157],
}

#[repr(C)]
struct FrameHeader {
    frameContentSize: u64,
    windowSize: u64,
    blockSizeMax: c_uint,
    frameType: c_uint,
    headerSize: c_uint,
    dictID: c_uint,
    checksumFlag: c_uint,
    reserved1: c_uint,
    reserved2: c_uint,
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
struct CustomMem {
    customAlloc: Option<unsafe extern "C" fn(*mut c_void, usize) -> *mut c_void>,
    customFree: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    opaque: *mut c_void,
}

#[repr(C)]
struct OutBuffer {
    dst: *mut c_void,
    size: usize,
    pos: usize,
}

#[repr(C)]
pub struct ZSTD_DCtx_s {
    LLTptr: *const ZSTD_seqSymbol,
    MLTptr: *const ZSTD_seqSymbol,
    OFTptr: *const ZSTD_seqSymbol,
    HUFptr: *const u32,
    entropy: EntropyTables,
    workspace: [u32; 640],
    previousDstEnd: *const u8,
    prefixStart: *const u8,
    virtualStart: *const u8,
    dictEnd: *const u8,
    expected: usize,
    fParams: FrameHeader,
    processedCSize: u64,
    decodedSize: u64,
    bType: c_uint,
    stage: c_uint,
    litEntropy: u32,
    fseEntropy: u32,
    xxhState: XXH64State,
    headerSize: usize,
    format: c_uint,
    forceIgnoreChecksum: c_uint,
    validateChecksum: u32,
    litPtr: *const u8,
    customMem: CustomMem,
    litSize: usize,
    rleSize: usize,
    staticSize: usize,
    isFrameDecompression: c_int,
    bmi2: c_int,
    ddictLocal: *mut c_void,
    ddict: *const c_void,
    dictID: u32,
    ddictIsCold: c_int,
    dictUses: c_int,
    ddictSet: *mut c_void,
    refMultipleDDicts: c_uint,
    disableHufAsm: c_int,
    maxBlockSizeParam: c_int,
    streamStage: c_uint,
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
    outBufferMode: c_uint,
    expectedOutBuffer: OutBuffer,
    litBuffer: *mut u8,
    litBufferEnd: *const u8,
    litBufferLocation: c_uint,
    litExtraBuffer: [u8; EXTRA + PAD],
    headerBuffer: [u8; 18],
    oversizedDuration: usize,
    traceCtx: u64,
    traceDictSize: usize,
}

pub type ZSTD_DCtx = ZSTD_DCtx_s;
pub type streaming_operation = c_uint;

// Imports owned by the companion entropy-decoding compilation units.
extern "C" {
    fn FSE_readNCount(
        counts: *mut i16, max_symbol: *mut c_uint, table_log: *mut c_uint,
        src: *const c_void, src_size: usize,
    ) -> usize;
    fn HUF_decompress1X_usingDTable(
        dst: *mut c_void, dst_size: usize, src: *const c_void, src_size: usize,
        table: *const u32, flags: c_int,
    ) -> usize;
    fn HUF_decompress4X_usingDTable(
        dst: *mut c_void, dst_size: usize, src: *const c_void, src_size: usize,
        table: *const u32, flags: c_int,
    ) -> usize;
    fn HUF_decompress1X1_DCtx_wksp(
        table: *mut u32, dst: *mut c_void, dst_size: usize,
        src: *const c_void, src_size: usize, workspace: *mut c_void,
        workspace_size: usize, flags: c_int,
    ) -> usize;
    fn HUF_decompress4X_hufOnly_wksp(
        table: *mut u32, dst: *mut c_void, dst_size: usize,
        src: *const c_void, src_size: usize, workspace: *mut c_void,
        workspace_size: usize, flags: c_int,
    ) -> usize;
}

#[inline]
fn distance(end: *const u8, start: *const u8) -> usize {
    end.addr().wrapping_sub(start.addr())
}

#[inline]
unsafe fn le24(p: *const u8) -> u32 {
    p.cast::<u16>().read_unaligned() as u32 | ((*p.add(2) as u32) << 16)
}

#[inline]
unsafe fn block_max(d: *const ZSTD_DCtx) -> usize {
    if (*d).isFrameDecompression != 0 {
        (*d).fParams.blockSizeMax as usize
    } else {
        BLOCK_MAX
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_getcBlockSize(
    src: *const c_void, srcSize: usize, bp: *mut blockProperties_t,
) -> usize {
    if srcSize < 3 {
        return SRC_WRONG;
    }
    let header = le24(src.cast());
    let kind = (header >> 1) & 3;
    let size = header >> 3;
    bp.write(blockProperties_t { blockType: kind, lastBlock: header & 1, origSize: size });
    match kind {
        1 => 1,
        3 => CORRUPTION,
        _ => size as usize,
    }
}

#[inline]
unsafe fn extra(d: *mut ZSTD_DCtx) -> *mut u8 {
    addr_of_mut!((*d).litExtraBuffer).cast()
}

#[inline]
unsafe fn allocate_literals(
    d: *mut ZSTD_DCtx, dst: *mut u8, cap: usize, n: usize,
    streaming: streaming_operation, max: usize, expected: usize, split_now: bool,
) {
    let (p, end, location) = if streaming == 0 && cap > max + PAD + n + PAD {
        let p = dst.add(max + PAD);
        (p, p.add(n), IN_DST)
    } else if n <= EXTRA {
        let p = extra(d);
        (p, p.add(n), NOT_IN_DST)
    } else if split_now {
        let p = dst.add(expected - n + EXTRA - PAD);
        (p, p.add(n - EXTRA), SPLIT)
    } else {
        (dst.add(expected - n), dst.add(expected), SPLIT)
    };
    (*d).litBuffer = p;
    (*d).litBufferEnd = end;
    (*d).litBufferLocation = location;
}

#[inline]
unsafe fn pad_literals(d: *mut ZSTD_DCtx, n: usize) {
    let p = (*d).litBuffer;
    if (*d).litBufferLocation == SPLIT {
        p.add(n - EXTRA).write_bytes(0, PAD);
        extra(d).add(EXTRA).write_bytes(0, PAD);
    } else {
        p.add(n).write_bytes(0, PAD);
    }
}

#[inline]
unsafe fn prefetch_table(p: *const u8, bytes: usize) {
    for i in (0..bytes).step_by(64) {
        _mm_prefetch::<_MM_HINT_T1>(p.wrapping_add(i).cast());
    }
}

unsafe fn decode_literals(
    d: *mut ZSTD_DCtx, src: *const u8, size: usize, dst: *mut u8,
    cap: usize, streaming: streaming_operation,
) -> usize {
    if size < 2 {
        return CORRUPTION;
    }
    let first = *src;
    let kind = first & 3;
    let code = (first >> 2) & 3;
    let max = block_max(d);
    let expected = max.min(cap);
    if kind >= 2 {
        if kind == 3 && (*d).litEntropy == 0 {
            return DICTIONARY;
        }
        if size < 5 {
            return CORRUPTION;
        }
        let h = src.cast::<u32>().read_unaligned() as usize;
        let (lh, n, compressed) = match code {
            0 | 1 => (3, (h >> 4) & 0x3ff, (h >> 14) & 0x3ff),
            2 => (4, (h >> 4) & 0x3fff, h >> 18),
            _ => (5, (h >> 4) & 0x3ffff, (h >> 22) + ((*src.add(4) as usize) << 10)),
        };
        if n != 0 && dst.is_null() {
            return DST_SMALL;
        }
        if n > max {
            return CORRUPTION;
        }
        let single = code == 0;
        if !single && n < 6 {
            return LITERALS_HEADER;
        }
        if compressed + lh > size {
            return CORRUPTION;
        }
        if expected < n {
            return DST_SMALL;
        }
        allocate_literals(d, dst, cap, n, streaming, max, expected, false);
        if (*d).ddictIsCold != 0 && n > 768 {
            prefetch_table((*d).HUFptr.cast(), size_of::<[u32; 4097]>());
        }
        let flags = ((*d).bmi2 != 0) as c_int | (((*d).disableHufAsm != 0) as c_int) << 4;
        let out = (*d).litBuffer.cast();
        let data = src.add(lh).cast();
        let table = addr_of_mut!((*d).entropy.hufTable).cast::<u32>();
        let work = addr_of_mut!((*d).workspace).cast();
        let result = match (kind, single) {
            (3, true) => HUF_decompress1X_usingDTable(out, n, data, compressed, (*d).HUFptr, flags),
            (3, false) => HUF_decompress4X_usingDTable(out, n, data, compressed, (*d).HUFptr, flags),
            (_, true) => HUF_decompress1X1_DCtx_wksp(table, out, n, data, compressed, work, 2560, flags),
            (_, false) => HUF_decompress4X_hufOnly_wksp(table, out, n, data, compressed, work, 2560, flags),
        };
        if (*d).litBufferLocation == SPLIT {
            let p = (*d).litBuffer;
            ptr::copy_nonoverlapping((*d).litBufferEnd.sub(EXTRA), extra(d), EXTRA);
            ptr::copy(p, p.add(EXTRA - PAD), n - EXTRA);
            (*d).litBuffer = p.add(EXTRA - PAD);
            (*d).litBufferEnd = (*d).litBufferEnd.sub(PAD);
        }
        if is_error(result) {
            return CORRUPTION;
        }
        pad_literals(d, n);
        (*d).litPtr = (*d).litBuffer;
        (*d).litSize = n;
        (*d).litEntropy = 1;
        if kind == 2 {
            (*d).HUFptr = table;
        }
        return lh + compressed;
    }

    let (lh, n) = match code {
        0 | 2 => (1, (first >> 3) as usize),
        1 => {
            if kind == 1 && size < 3 {
                return CORRUPTION;
            }
            (2, (src.cast::<u16>().read_unaligned() >> 4) as usize)
        }
        _ => {
            if size < 3 + kind as usize {
                return CORRUPTION;
            }
            (3, (le24(src) >> 4) as usize)
        }
    };
    if n != 0 && dst.is_null() {
        return DST_SMALL;
    }
    if n > max {
        return CORRUPTION;
    }
    if expected < n {
        return DST_SMALL;
    }
    allocate_literals(d, dst, cap, n, streaming, max, expected, true);
    let data = src.add(lh);
    if kind == 0 && lh + n + PAD <= size {
        (*d).litPtr = data;
        (*d).litSize = n;
        (*d).litBufferEnd = data.add(n);
        (*d).litBufferLocation = NOT_IN_DST;
        return lh + n;
    }
    if kind == 0 && lh + n > size {
        return CORRUPTION;
    }
    let split = (*d).litBufferLocation == SPLIT;
    let first_len = if split { n - EXTRA } else { n };
    let p = (*d).litBuffer;
    if kind == 0 {
        ptr::copy_nonoverlapping(data, p, first_len);
        if split {
            ptr::copy_nonoverlapping(data.add(first_len), extra(d), EXTRA);
        }
    } else {
        let value = *data;
        p.write_bytes(value, first_len);
        if split {
            extra(d).write_bytes(value, EXTRA);
        }
    }
    pad_literals(d, n);
    (*d).litPtr = p;
    (*d).litSize = n;
    lh + if kind == 0 { n } else { 1 }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_decodeLiteralsBlock_wrapper(
    dctx: *mut ZSTD_DCtx, src: *const c_void, srcSize: usize,
    dst: *mut c_void, dstCapacity: usize,
) -> usize {
    (*dctx).isFrameDecompression = 0;
    decode_literals(dctx, src.cast(), srcSize, dst.cast(), dstCapacity, 0)
}

const LL_BASE: [u32; 36] = [
    0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,18,20,22,24,28,32,40,
    48,64,128,256,512,1024,2048,4096,8192,16384,32768,65536,
];
const LL_BITS: [u8; 36] = [
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,1,1,1,1,2,2,3,3,4,6,7,8,9,10,11,12,13,14,15,16,
];
const LL_NORM: [i16; 36] = [
    4,3,2,2,2,2,2,2,2,2,2,2,2,1,1,1,2,2,2,2,2,2,2,2,2,3,2,1,1,1,1,1,-1,-1,-1,-1,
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
    0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31,
];
const OF_NORM: [i16; 29] = [
    1,1,1,1,1,1,2,2,2,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,-1,-1,-1,-1,-1,
];
const ML_BASE: [u32; 53] = [
    3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,
    27,28,29,30,31,32,33,34,35,37,39,41,43,47,51,59,67,83,99,131,259,515,
    1027,2051,4099,8195,16387,32771,65539,
];
const ML_BITS: [u8; 53] = [
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    1,1,1,1,2,2,3,3,4,4,5,7,8,9,10,11,12,13,14,15,16,
];
const ML_NORM: [i16; 53] = [
    1,4,3,2,2,2,2,2,2,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,
    1,1,1,1,1,1,1,1,1,1,1,1,1,1,-1,-1,-1,-1,-1,-1,-1,
];

const EMPTY_CELL: ZSTD_seqSymbol =
    ZSTD_seqSymbol { nextState: 0, nbAdditionalBits: 0, nbBits: 0, baseValue: 0 };

const fn default_table<const N: usize>(
    norm: &[i16], base: &[u32], bits: &[u8], log: u32,
) -> [ZSTD_seqSymbol; N] {
    let mut result = [EMPTY_CELL; N];
    let size = N - 1;
    let mut high = size - 1;
    let mut next = [0u32; 53];
    let mut s = 0;
    while s < norm.len() {
        if norm[s] == -1 {
            result[high + 1].baseValue = s as u32;
            high -= 1;
            next[s] = 1;
        } else {
            next[s] = norm[s] as u32;
        }
        s += 1;
    }
    let step = (size >> 1) + (size >> 3) + 3;
    let mut pos = 0;
    s = 0;
    while s < norm.len() {
        let mut i = 0;
        while i < norm[s] {
            result[pos + 1].baseValue = s as u32;
            pos = (pos + step) & (size - 1);
            while pos > high {
                pos = (pos + step) & (size - 1);
            }
            i += 1;
        }
        s += 1;
    }
    result[0] = ZSTD_seqSymbol { nextState: 1, baseValue: log, ..EMPTY_CELL };
    let mut i = 1;
    while i < N {
        let s = result[i].baseValue as usize;
        let state = next[s];
        next[s] += 1;
        let n = log - (31 - state.leading_zeros());
        result[i] = ZSTD_seqSymbol {
            nextState: ((state << n) - size as u32) as u16,
            nbAdditionalBits: bits[s],
            nbBits: n as u8,
            baseValue: base[s],
        };
        i += 1;
    }
    result
}

static LL_DEFAULT: [ZSTD_seqSymbol; 65] = default_table(&LL_NORM, &LL_BASE, &LL_BITS, 6);
static OF_DEFAULT: [ZSTD_seqSymbol; 33] = default_table(&OF_NORM, &OF_BASE, &OF_BITS, 5);
static ML_DEFAULT: [ZSTD_seqSymbol; 65] = default_table(&ML_NORM, &ML_BASE, &ML_BITS, 6);

#[inline(always)]
unsafe fn build_fse(
    dt: *mut ZSTD_seqSymbol, norm: *const i16, max: u32,
    base: *const u32, additional: *const u8, log: u32, workspace: *mut c_void,
) {
    let table = dt.add(1);
    let size = 1usize << log;
    let next = workspace.cast::<u16>();
    let spread = next.add(53).cast::<u8>();
    let mut high = size - 1;
    let mut fast = 1;
    let large = (size >> 1) as i16;
    for s in 0..=max as usize {
        let count = *norm.add(s);
        if count == -1 {
            (*table.add(high)).baseValue = s as u32;
            high = high.wrapping_sub(1);
            *next.add(s) = 1;
        } else {
            if count >= large {
                fast = 0;
            }
            *next.add(s) = count as u16;
        }
    }
    dt.cast::<SeqHeader>().write(SeqHeader { fastMode: fast, tableLog: log });
    let mask = size - 1;
    let step = (size >> 1) + (size >> 3) + 3;
    let mut pos = 0;
    if high == mask {
        let mut end = 0;
        for s in 0..=max as usize {
            let n = *norm.add(s) as usize;
            let word = 0x0101010101010101u64 * s as u64;
            spread.add(end).cast::<u64>().write_unaligned(word);
            for i in (8..n).step_by(8) {
                spread.add(end + i).cast::<u64>().write_unaligned(word);
            }
            end += n;
        }
        for i in 0..size {
            (*table.add(pos)).baseValue = *spread.add(i) as u32;
            pos = (pos + step) & mask;
        }
    } else {
        for s in 0..=max as usize {
            for _ in 0..*norm.add(s) {
                (*table.add(pos)).baseValue = s as u32;
                pos = (pos + step) & mask;
                while pos > high {
                    pos = (pos + step) & mask;
                }
            }
        }
    }
    for i in 0..size {
        let cell = table.add(i);
        let symbol = (*cell).baseValue as usize;
        let p = next.add(symbol);
        let state = *p as u32;
        *p += 1;
        let n = log - (31 - state.leading_zeros());
        cell.write(ZSTD_seqSymbol {
            nextState: ((state << n) - size as u32) as u16,
            nbAdditionalBits: *additional.add(symbol),
            nbBits: n as u8,
            baseValue: *base.add(symbol),
        });
    }
}

#[target_feature(enable = "lzcnt,bmi1,bmi2")]
unsafe fn build_fse_bmi2(
    dt: *mut ZSTD_seqSymbol, norm: *const i16, max: u32, base: *const u32,
    additional: *const u8, log: u32, workspace: *mut c_void,
) {
    build_fse(dt, norm, max, base, additional, log, workspace);
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_buildFSETable(
    dt: *mut ZSTD_seqSymbol, normalizedCounter: *const i16, maxSymbolValue: c_uint,
    baseValue: *const u32, nbAdditionalBits: *const u8, tableLog: c_uint,
    wksp: *mut c_void, _wkspSize: usize, bmi2: c_int,
) {
    if bmi2 != 0 {
        build_fse_bmi2(dt, normalizedCounter, maxSymbolValue, baseValue, nbAdditionalBits, tableLog, wksp);
    } else {
        build_fse(dt, normalizedCounter, maxSymbolValue, baseValue, nbAdditionalBits, tableLog, wksp);
    }
}

struct SeqSpec {
    space: *mut ZSTD_seqSymbol,
    table: *mut *const ZSTD_seqSymbol,
    base: &'static [u32],
    bits: &'static [u8],
    default: &'static [ZSTD_seqSymbol],
    max_log: u32,
}

unsafe fn build_seq_table(
    d: *mut ZSTD_DCtx, spec: SeqSpec, mode: u8, src: *const u8, size: usize, count: c_int,
) -> Result<usize, usize> {
    match mode {
        0 => {
            spec.table.write(spec.default.as_ptr());
            Ok(0)
        }
        1 => {
            if size == 0 || *src as usize >= spec.base.len() {
                return Err(CORRUPTION);
            }
            let symbol = *src as usize;
            spec.space.cast::<SeqHeader>().write(SeqHeader { fastMode: 0, tableLog: 0 });
            spec.space.add(1).write(ZSTD_seqSymbol {
                nbAdditionalBits: spec.bits[symbol],
                baseValue: spec.base[symbol],
                ..EMPTY_CELL
            });
            spec.table.write(spec.space);
            Ok(1)
        }
        2 => {
            let mut norm = [0i16; 53];
            let mut max = (spec.base.len() - 1) as u32;
            let mut log = 0;
            let h = FSE_readNCount(norm.as_mut_ptr(), &mut max, &mut log, src.cast(), size);
            if is_error(h) || h > size || log > spec.max_log {
                return Err(CORRUPTION);
            }
            ZSTD_buildFSETable(
                spec.space, norm.as_ptr(), max, spec.base.as_ptr(), spec.bits.as_ptr(),
                log, addr_of_mut!((*d).workspace).cast(), 2560, (*d).bmi2,
            );
            spec.table.write(spec.space);
            Ok(h)
        }
        _ => {
            if (*d).fseEntropy == 0 {
                return Err(CORRUPTION);
            }
            if (*d).ddictIsCold != 0 && count > 24 {
                prefetch_table((*spec.table).cast(), (1 + (1 << spec.max_log)) * size_of::<ZSTD_seqSymbol>());
            }
            Ok(0)
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_decodeSeqHeaders(
    dctx: *mut ZSTD_DCtx, nbSeqPtr: *mut c_int, src: *const c_void, srcSize: usize,
) -> usize {
    if srcSize == 0 {
        return SRC_WRONG;
    }
    let src = src.cast::<u8>();
    let mut n = *src as c_int;
    let mut pos = 1;
    if n == 255 {
        if srcSize < 3 {
            return SRC_WRONG;
        }
        n = src.add(1).cast::<u16>().read_unaligned() as c_int + 0x7f00;
        pos = 3;
    } else if n > 127 {
        if srcSize < 2 {
            return SRC_WRONG;
        }
        n = ((n - 128) << 8) + *src.add(1) as c_int;
        pos = 2;
    }
    nbSeqPtr.write(n);
    if n == 0 {
        return if pos == srcSize { pos } else { CORRUPTION };
    }
    if pos == srcSize {
        return SRC_WRONG;
    }
    let modes = *src.add(pos);
    if modes & 3 != 0 {
        return CORRUPTION;
    }
    pos += 1;
    let specs = [
        SeqSpec {
            space: addr_of_mut!((*dctx).entropy.LLTable).cast(),
            table: addr_of_mut!((*dctx).LLTptr),
            base: &LL_BASE, bits: &LL_BITS, default: &LL_DEFAULT, max_log: 9,
        },
        SeqSpec {
            space: addr_of_mut!((*dctx).entropy.OFTable).cast(),
            table: addr_of_mut!((*dctx).OFTptr),
            base: &OF_BASE, bits: &OF_BITS, default: &OF_DEFAULT, max_log: 8,
        },
        SeqSpec {
            space: addr_of_mut!((*dctx).entropy.MLTable).cast(),
            table: addr_of_mut!((*dctx).MLTptr),
            base: &ML_BASE, bits: &ML_BITS, default: &ML_DEFAULT, max_log: 9,
        },
    ];
    for (spec, shift) in specs.into_iter().zip([6, 4, 2]) {
        match build_seq_table(dctx, spec, (modes >> shift) & 3, src.add(pos), srcSize - pos, n) {
            Ok(bytes) => pos += bytes,
            Err(err) => return err,
        }
    }
    pos
}

struct ReverseBits {
    start: *const u8,
    pos: usize,
    word: u64,
    used: u32,
    overflow: bool,
}

impl ReverseBits {
    #[inline]
    unsafe fn new(start: *const u8, n: usize) -> Option<Self> {
        if n == 0 {
            return None;
        }
        let marker = *start.add(n - 1);
        if marker == 0 {
            return None;
        }
        let pos = n.saturating_sub(8);
        let mut used = marker.leading_zeros() + 1;
        let word = if n >= 8 {
            start.add(pos).cast::<u64>().read_unaligned()
        } else {
            let mut v = 0u64;
            for i in 0..n {
                v |= (*start.add(i) as u64) << (8 * i);
            }
            used += 8 * (8 - n) as u32;
            v
        };
        Some(Self { start, pos, word, used, overflow: false })
    }

    #[inline(always)]
    fn read(&mut self, n: u32) -> usize {
        let shift = 64u32.wrapping_sub(self.used).wrapping_sub(n);
        let result = self.word.wrapping_shr(shift) & ((1u64 << n) - 1);
        self.used += n;
        result as usize
    }

    #[inline(always)]
    fn read_fast(&mut self, n: u32) -> usize {
        let result = self.word.wrapping_shl(self.used) >> (64 - n);
        self.used += n;
        result as usize
    }

    #[inline(always)]
    unsafe fn reload(&mut self) {
        if self.used > 64 {
            self.overflow = true;
            return;
        }
        if self.overflow || self.pos == 0 {
            return;
        }
        let bytes = self.pos.min((self.used >> 3) as usize);
        self.pos -= bytes;
        self.used -= (bytes * 8) as u32;
        self.word = self.start.add(self.pos).cast::<u64>().read_unaligned();
    }

    #[inline]
    fn finished(&self) -> bool {
        !self.overflow && self.pos == 0 && self.used == 64
    }
}

#[derive(Clone, Copy)]
struct Sequence {
    literals: usize,
    length: usize,
    offset: usize,
}

impl Sequence {
    const EMPTY: Self = Self { literals: 0, length: 0, offset: 0 };
}

struct FseState {
    table: *const ZSTD_seqSymbol,
    cell: *const ZSTD_seqSymbol,
}

impl FseState {
    #[inline(always)]
    unsafe fn new(bits: &mut ReverseBits, table: *const ZSTD_seqSymbol) -> Self {
        let index = bits.read((*table.cast::<SeqHeader>()).tableLog);
        bits.reload();
        let table = table.add(1);
        Self { table, cell: table.add(index) }
    }

    #[inline(always)]
    unsafe fn update(&mut self, bits: &mut ReverseBits, cell: ZSTD_seqSymbol) {
        self.cell = self.table.add(cell.nextState as usize + bits.read(cell.nbBits as u32));
    }
}

struct SeqDecoder {
    bits: ReverseBits,
    ll: FseState,
    of: FseState,
    ml: FseState,
    rep: [usize; 3],
}

impl SeqDecoder {
    #[inline(always)]
    unsafe fn new(d: *mut ZSTD_DCtx, src: *const u8, size: usize) -> Option<Self> {
        (*d).fseEntropy = 1;
        let rep = (*d).entropy.rep.map(|x| x as usize);
        let mut bits = ReverseBits::new(src, size)?;
        let ll = FseState::new(&mut bits, (*d).LLTptr);
        let of = FseState::new(&mut bits, (*d).OFTptr);
        let ml = FseState::new(&mut bits, (*d).MLTptr);
        Some(Self { bits, ll, of, ml, rep })
    }

    #[inline(always)]
    unsafe fn decode(&mut self, last: bool) -> Sequence {
        let ll = *self.ll.cell;
        let ml = *self.ml.cell;
        let of = *self.of.cell;
        let ll_bits = ll.nbAdditionalBits as u32;
        let ml_bits = ml.nbAdditionalBits as u32;
        let of_bits = of.nbAdditionalBits as u32;
        let ll0 = (ll.baseValue == 0) as usize;
        let offset = if of_bits > 1 {
            let value = of.baseValue as usize + self.bits.read_fast(of_bits);
            self.rep = [value, self.rep[0], self.rep[1]];
            value
        } else if of_bits == 0 {
            let value = self.rep[ll0];
            self.rep[1] = self.rep[1 - ll0];
            self.rep[0] = value;
            value
        } else {
            let code = of.baseValue as usize + ll0 + self.bits.read_fast(1);
            let value = match code {
                0 => self.rep[0],
                1 => self.rep[1],
                2 => self.rep[2],
                _ => self.rep[0].wrapping_sub(1),
            };
            // Upstream maps zero to SIZE_MAX so execution rejects the offset.
            let value = value.wrapping_sub((value == 0) as usize);
            if code != 1 {
                self.rep[2] = self.rep[1];
            }
            self.rep[1] = self.rep[0];
            self.rep[0] = value;
            value
        };
        let mut length = ml.baseValue as usize;
        if ml_bits != 0 {
            length += self.bits.read_fast(ml_bits);
        }
        if ll_bits + ml_bits + of_bits >= 31 {
            self.bits.reload();
        }
        let mut literals = ll.baseValue as usize;
        if ll_bits != 0 {
            literals += self.bits.read_fast(ll_bits);
        }
        if !last {
            self.ll.update(&mut self.bits, ll);
            self.ml.update(&mut self.bits, ml);
            self.of.update(&mut self.bits, of);
            self.bits.reload();
        }
        Sequence { literals, length, offset }
    }
}

#[inline(always)]
unsafe fn copy16(out: *mut u8, input: *const u8) {
    asm!(
        "movdqu xmm0, [{input}]",
        "movdqu [{out}], xmm0",
        input = in(reg) input,
        out = in(reg) out,
        out("xmm0") _,
        options(nostack, preserves_flags),
    );
}

#[inline(always)]
unsafe fn wild_copy(mut out: *mut u8, mut input: *const u8, n: usize, overlap: bool) {
    let end = out.wrapping_add(n);
    if overlap && distance(out, input) < 16 {
        loop {
            ptr::copy(input, out, 8);
            out = out.wrapping_add(8);
            input = input.wrapping_add(8);
            if out.addr() >= end.addr() {
                break;
            }
        }
    } else {
        copy16(out, input);
        if n <= 16 {
            return;
        }
        out = out.wrapping_add(16);
        input = input.wrapping_add(16);
        loop {
            copy16(out, input);
            copy16(out.wrapping_add(16), input.wrapping_add(16));
            out = out.wrapping_add(32);
            input = input.wrapping_add(32);
            if out.addr() >= end.addr() {
                break;
            }
        }
    }
}

#[inline(always)]
unsafe fn overlap_copy8(out: &mut *mut u8, input: &mut *const u8, offset: usize) {
    const INC: [usize; 8] = [0, 1, 2, 1, 4, 4, 4, 4];
    const DEC: [usize; 8] = [8, 8, 8, 7, 8, 9, 10, 11];
    if offset < 8 {
        for i in 0..4 {
            *out.wrapping_add(i) = *input.wrapping_add(i);
        }
        *input = input.wrapping_add(INC[offset]);
        ptr::copy(*input, out.wrapping_add(4), 4);
        *input = input.wrapping_sub(DEC[offset]);
    } else {
        ptr::copy(*input, *out, 8);
    }
    *input = input.wrapping_add(8);
    *out = out.wrapping_add(8);
}

#[inline]
unsafe fn forward_copy(out: *mut u8, input: *const u8, n: usize) {
    for i in 0..n {
        *out.wrapping_add(i) = *input.wrapping_add(i);
    }
}

#[inline]
unsafe fn safe_copy(
    mut out: *mut u8, wild_end: *const u8, mut input: *const u8, mut n: usize, overlap: bool,
) {
    if n < 8 {
        forward_copy(out, input, n);
        return;
    }
    let end = out.wrapping_add(n);
    if overlap {
        let offset = distance(out, input);
        overlap_copy8(&mut out, &mut input, offset);
        n -= 8;
    }
    if end.addr() <= wild_end.addr() {
        wild_copy(out, input, n, overlap);
        return;
    }
    if out.addr() <= wild_end.addr() {
        let bytes = distance(wild_end, out);
        wild_copy(out, input, bytes, overlap);
        out = out.wrapping_add(bytes);
        input = input.wrapping_add(bytes);
        n -= bytes;
    }
    forward_copy(out, input, n);
}

#[inline]
unsafe fn copy_before(mut out: *mut u8, mut input: *const u8, mut n: usize) {
    if n >= PAD && (distance(out, input) as isize) <= -(PAD as isize) {
        let bytes = n - PAD;
        wild_copy(out, input, bytes, false);
        out = out.wrapping_add(bytes);
        input = input.wrapping_add(bytes);
        n -= bytes;
    }
    forward_copy(out, input, n);
}

struct Output {
    d: *mut ZSTD_DCtx,
    out: *mut u8,
    end: *mut u8,
    lit: *const u8,
    lit_end: *const u8,
    prefix: *const u8,
    virtual_start: *const u8,
    dict_end: *const u8,
}

impl Output {
    #[inline(always)]
    unsafe fn exec(&mut self, mut seq: Sequence) -> Result<(), usize> {
        let split = (*self.d).litBufferLocation == SPLIT;
        if split {
            let remaining = distance(self.lit_end, self.lit);
            if seq.literals > remaining {
                if remaining > distance(self.end, self.out) {
                    return Err(DST_SMALL);
                }
                copy_before(self.out, self.lit, remaining);
                seq.literals -= remaining;
                self.out = self.out.wrapping_add(remaining);
                self.lit = extra(self.d);
                self.lit_end = self.lit.add(EXTRA);
                (*self.d).litBufferLocation = NOT_IN_DST;
                return self.exec_one(seq, false);
            }
        }
        self.exec_one(seq, split)
    }

    #[inline(always)]
    unsafe fn exec_one(&mut self, seq: Sequence, split: bool) -> Result<(), usize> {
        let out = self.out;
        let lit_out = out.wrapping_add(seq.literals);
        let lit_in = self.lit.wrapping_add(seq.literals);
        let total = seq.literals + seq.length;
        let match_end = out.wrapping_add(total);
        let wild_end = if split { lit_in.wrapping_sub(PAD) } else { self.end.wrapping_sub(PAD) };
        let fast = lit_in.addr() <= self.lit_end.addr() && match_end.addr() <= wild_end.addr();
        if fast {
            copy16(out, self.lit);
            if seq.literals > 16 {
                wild_copy(out.wrapping_add(16), self.lit.wrapping_add(16), seq.literals - 16, false);
            }
        } else {
            if total > distance(self.end, out) {
                return Err(DST_SMALL);
            }
            if seq.literals > distance(self.lit_end, self.lit) {
                return Err(CORRUPTION);
            }
            if split {
                if match_end.addr() > lit_in.addr() {
                    return Err(DST_SMALL);
                }
                copy_before(out, self.lit, seq.literals);
            } else {
                safe_copy(out, wild_end, self.lit, seq.literals, false);
            }
        }
        self.lit = lit_in;

        let mut out = lit_out;
        let mut length = seq.length;
        let prefix_size = distance(lit_out, self.prefix);
        let mut input;
        if seq.offset > prefix_size {
            if seq.offset > distance(lit_out, self.virtual_start) {
                return Err(CORRUPTION);
            }
            let dict_bytes = seq.offset - prefix_size;
            input = self.dict_end.wrapping_sub(dict_bytes);
            let n = dict_bytes.min(length);
            ptr::copy(input, out, n);
            if n == length {
                self.out = match_end;
                return Ok(());
            }
            out = out.wrapping_add(n);
            input = self.prefix;
            length -= n;
        } else {
            input = lit_out.wrapping_sub(seq.offset);
        }

        if !fast {
            safe_copy(out, wild_end, input, length, true);
        } else if seq.offset >= 16 {
            wild_copy(out, input, length, false);
        } else {
            overlap_copy8(&mut out, &mut input, seq.offset);
            if length > 8 {
                wild_copy(out, input, length - 8, true);
            }
        }
        self.out = match_end;
        Ok(())
    }

    #[inline]
    unsafe fn finish(mut self, dst: *mut u8, long: bool) -> usize {
        if (*self.d).litBufferLocation == SPLIT {
            let n = distance(self.lit_end, self.lit);
            if n > distance(self.end, self.out) {
                return DST_SMALL;
            }
            if !self.out.is_null() {
                ptr::copy(self.lit, self.out, n);
                self.out = self.out.wrapping_add(n);
            }
            self.lit = extra(self.d);
            self.lit_end = self.lit.add(EXTRA);
            if !long {
                (*self.d).litBufferLocation = NOT_IN_DST;
            }
        }
        let n = distance(self.lit_end, self.lit);
        if n > distance(self.end, self.out) {
            return DST_SMALL;
        }
        if !self.out.is_null() {
            if long {
                ptr::copy(self.lit, self.out, n);
            } else {
                ptr::copy_nonoverlapping(self.lit, self.out, n);
            }
            self.out = self.out.wrapping_add(n);
        }
        distance(self.out, dst)
    }
}

#[inline(always)]
unsafe fn prefetch_match(pos: usize, seq: Sequence, prefix: *const u8, dict: *const u8) -> usize {
    let pos = pos.wrapping_add(seq.literals);
    let base = if seq.offset > pos { dict } else { prefix };
    let p = base.wrapping_add(pos).wrapping_sub(seq.offset);
    _mm_prefetch::<_MM_HINT_T0>(p.cast());
    _mm_prefetch::<_MM_HINT_T0>(p.wrapping_add(64).cast());
    pos.wrapping_add(seq.length)
}

#[inline(always)]
unsafe fn decode_sequences<const LONG: bool, const IS_SPLIT: bool>(
    d: *mut ZSTD_DCtx, dst: *mut u8, cap: usize, src: *const u8, size: usize, count: usize,
) -> usize {
    let location = (*d).litBufferLocation;
    let lit = (*d).litPtr;
    let mut output = Output {
        d,
        out: dst,
        end: if location == IN_DST { (*d).litBuffer } else { dst.wrapping_add(cap) },
        lit,
        lit_end: if LONG || IS_SPLIT { (*d).litBufferEnd } else { lit.wrapping_add((*d).litSize) },
        prefix: (*d).prefixStart,
        virtual_start: (*d).virtualStart,
        dict_end: (*d).dictEnd,
    };
    if count != 0 {
        let Some(mut decoder) = SeqDecoder::new(d, src, size) else {
            return CORRUPTION;
        };
        if LONG {
            let mut queue = [Sequence::EMPTY; 8];
            let advance = count.min(queue.len());
            let mut pos = distance(dst, output.prefix);
            for i in 0..advance {
                let seq = decoder.decode(i + 1 == count);
                pos = prefetch_match(pos, seq, output.prefix, output.dict_end);
                queue[i] = seq;
            }
            for i in advance..count {
                let seq = decoder.decode(i + 1 == count);
                let slot = i & 7;
                if let Err(err) = output.exec(queue[slot]) {
                    return err;
                }
                pos = prefetch_match(pos, seq, output.prefix, output.dict_end);
                queue[slot] = seq;
            }
            if !decoder.bits.finished() {
                return CORRUPTION;
            }
            for i in count - advance..count {
                if let Err(err) = output.exec(queue[i & 7]) {
                    return err;
                }
            }
        } else {
            for i in 0..count {
                let seq = decoder.decode(i + 1 == count);
                if let Err(err) = output.exec(seq) {
                    return err;
                }
            }
            if !decoder.bits.finished() {
                return CORRUPTION;
            }
        }
        (*d).entropy.rep = decoder.rep.map(|x| x as u32);
    }
    output.finish(dst, LONG)
}

#[target_feature(enable = "lzcnt,bmi1,bmi2")]
unsafe fn decode_sequences_bmi2<const LONG: bool, const IS_SPLIT: bool>(
    d: *mut ZSTD_DCtx, dst: *mut u8, cap: usize, src: *const u8, size: usize, count: usize,
) -> usize {
    decode_sequences::<LONG, IS_SPLIT>(d, dst, cap, src, size, count)
}

#[inline]
unsafe fn dispatch_sequences<const LONG: bool, const IS_SPLIT: bool>(
    d: *mut ZSTD_DCtx, dst: *mut u8, cap: usize, src: *const u8, size: usize, count: usize,
) -> usize {
    if (*d).bmi2 != 0 {
        decode_sequences_bmi2::<LONG, IS_SPLIT>(d, dst, cap, src, size, count)
    } else {
        decode_sequences::<LONG, IS_SPLIT>(d, dst, cap, src, size, count)
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_decompressBlock_internal(
    dctx: *mut ZSTD_DCtx, dst: *mut c_void, dstCapacity: usize,
    src: *const c_void, srcSize: usize, streaming: streaming_operation,
) -> usize {
    let max = block_max(dctx);
    if srcSize > max {
        return SRC_WRONG;
    }
    let dst = dst.cast::<u8>();
    let src = src.cast::<u8>();
    let literals = decode_literals(dctx, src, srcSize, dst, dstCapacity, streaming);
    if is_error(literals) {
        return literals;
    }
    let mut cold = (*dctx).ddictIsCold != 0;
    let history = distance(dst.wrapping_add(dstCapacity.min(max)), (*dctx).virtualStart);
    let mut count = 0;
    let header = ZSTD_decodeSeqHeaders(dctx, &mut count, src.add(literals).cast(), srcSize - literals);
    if is_error(header) {
        return header;
    }
    if count > 0 && (dst.is_null() || dstCapacity == 0) {
        return DST_SMALL;
    }
    if usize::MAX - dst.addr() < (1 << 20) {
        return DST_SMALL;
    }
    if !cold && history > (1 << 24) && count > 8 {
        let table = (*dctx).OFTptr;
        let log = (*table.cast::<SeqHeader>()).tableLog;
        let mut share = 0;
        for i in 0..(1usize << log) {
            share += ((*table.add(i + 1)).nbAdditionalBits > 22) as u32;
        }
        cold = (share << (8 - log)) >= 7;
    }
    (*dctx).ddictIsCold = 0;
    let seq = src.add(literals + header);
    let bytes = srcSize - literals - header;
    let count = count as usize;
    if cold {
        dispatch_sequences::<true, false>(dctx, dst, dstCapacity, seq, bytes, count)
    } else if (*dctx).litBufferLocation == SPLIT {
        dispatch_sequences::<false, true>(dctx, dst, dstCapacity, seq, bytes, count)
    } else {
        dispatch_sequences::<false, false>(dctx, dst, dstCapacity, seq, bytes, count)
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_checkContinuity(
    dctx: *mut ZSTD_DCtx, dst: *const c_void, dstSize: usize,
) {
    if dstSize == 0 {
        return;
    }
    let dst = dst.cast::<u8>();
    let previous = (*dctx).previousDstEnd;
    if dst != previous {
        (*dctx).dictEnd = previous;
        (*dctx).virtualStart = dst.wrapping_sub(distance(previous, (*dctx).prefixStart));
        (*dctx).prefixStart = dst;
        (*dctx).previousDstEnd = dst;
    }
    let window = (*dctx).fParams.windowSize;
    if (*dctx).isFrameDecompression != 0 && (*dctx).decodedSize > 0 && (*dctx).decodedSize >= window {
        let prefix = (*dctx).prefixStart;
        let prefix_size = distance((*dctx).previousDstEnd, prefix) as u64;
        let ext_size = distance(prefix, (*dctx).virtualStart) as u64;
        (*dctx).virtualStart = prefix.wrapping_sub(ext_size.min(window.saturating_sub(prefix_size)) as usize);
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_decompressBlock_deprecated(
    dctx: *mut ZSTD_DCtx, dst: *mut c_void, dstCapacity: usize,
    src: *const c_void, srcSize: usize,
) -> usize {
    (*dctx).isFrameDecompression = 0;
    ZSTD_checkContinuity(dctx, dst.cast_const(), dstCapacity);
    let size = ZSTD_decompressBlock_internal(dctx, dst, dstCapacity, src, srcSize, 0);
    if !is_error(size) && size != 0 {
        (*dctx).previousDstEnd = dst.cast::<u8>().wrapping_add(size);
    }
    size
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_decompressBlock(
    dctx: *mut ZSTD_DCtx, dst: *mut c_void, dstCapacity: usize,
    src: *const c_void, srcSize: usize,
) -> usize {
    ZSTD_decompressBlock_deprecated(dctx, dst, dstCapacity, src, srcSize)
}
