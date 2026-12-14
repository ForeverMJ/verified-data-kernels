#![crate_type = "staticlib"]
#![allow(non_snake_case, non_camel_case_types)]

use std::ffi::{c_int, c_void};
use std::mem::{offset_of, size_of, MaybeUninit};
use std::ptr::{self, addr_of, addr_of_mut};

type SymbolEncodingType_e = u32;

const SET_BASIC: SymbolEncodingType_e = 0;
const SET_COMPRESSED: SymbolEncodingType_e = 2;
const SET_REPEAT: SymbolEncodingType_e = 3;
const LLT_NONE: u32 = 0;
const LLT_LITERAL: u32 = 1;
const LLT_MATCH: u32 = 2;
const FSE_REPEAT_CHECK: u32 = 1;
const FSE_REPEAT_VALID: u32 = 2;
const BLOCK_HEADER_SIZE: usize = 3;
const DST_SIZE_TOO_SMALL: usize = 0usize.wrapping_sub(70);
const MAX_SPLITS: usize = 196;
const MIN_SEQUENCES_TO_SPLIT: usize = 300;

const LL_BITS: [u8; 36] = [
    0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0,
    1, 1, 1, 1, 2, 2, 3, 3,
    4, 6, 7, 8, 9, 10, 11, 12,
    13, 14, 15, 16,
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

const LL_DEFAULT_NORM: [i16; 36] = [
     4, 3, 2, 2, 2, 2, 2, 2,
     2, 2, 2, 2, 2, 1, 1, 1,
     2, 2, 2, 2, 2, 2, 2, 2,
     2, 3, 2, 1, 1, 1, 1, 1,
    -1, -1, -1, -1,
];

const ML_DEFAULT_NORM: [i16; 53] = [
    1, 4, 3, 2, 2, 2, 2, 2,
    2, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 1, 1, -1, -1,
    -1, -1, -1, -1, -1,
];

const OF_DEFAULT_NORM: [i16; 29] = [
    1, 1, 1, 1, 1, 1, 2, 2,
    2, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 1, 1, 1, 1,
    -1, -1, -1, -1, -1,
];

#[repr(C)]
pub struct SeqDef {
    pub offBase: u32,
    pub litLength: u16,
    pub mlBase: u16,
}

#[repr(C)]
pub struct SeqStore_t {
    pub sequencesStart: *mut SeqDef,
    pub sequences: *mut SeqDef,
    pub litStart: *mut u8,
    pub lit: *mut u8,
    pub llCode: *mut u8,
    pub mlCode: *mut u8,
    pub ofCode: *mut u8,
    pub maxNbSeq: usize,
    pub maxNbLit: usize,
    pub longLengthType: u32,
    pub longLengthPos: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Repcodes_t {
    pub rep: [u32; 3],
}

#[repr(C)]
pub struct seqStoreSplits {
    pub splitLocations: *mut u32,
    pub idx: usize,
}

#[repr(C)]
pub struct ZSTD_hufCTables_t {
    CTable: [usize; 257],
    repeatMode: u32,
}

#[repr(C)]
pub struct ZSTD_fseCTables_t {
    offcodeCTable: [u32; 193],
    matchlengthCTable: [u32; 363],
    litlengthCTable: [u32; 329],
    offcode_repeatMode: u32,
    matchlength_repeatMode: u32,
    litlength_repeatMode: u32,
}

#[repr(C)]
pub struct ZSTD_entropyCTables_t {
    huf: ZSTD_hufCTables_t,
    fse: ZSTD_fseCTables_t,
}

#[repr(C)]
pub struct ZSTD_hufCTablesMetadata_t {
    hType: SymbolEncodingType_e,
    hufDesBuffer: [u8; 128],
    hufDesSize: usize,
}

#[repr(C)]
pub struct ZSTD_fseCTablesMetadata_t {
    llType: SymbolEncodingType_e,
    ofType: SymbolEncodingType_e,
    mlType: SymbolEncodingType_e,
    fseTablesBuffer: [u8; 133],
    fseTablesSize: usize,
    lastCountSize: usize,
}

#[repr(C)]
pub struct ZSTD_entropyCTablesMetadata_t {
    hufMetadata: ZSTD_hufCTablesMetadata_t,
    fseMetadata: ZSTD_fseCTablesMetadata_t,
}

#[repr(C)]
struct ZSTD_compressedBlockState_t {
    entropy: ZSTD_entropyCTables_t,
    rep: [u32; 3],
}

#[repr(C, align(8))]
struct ZSTD_CCtx_params {
    storage: [MaybeUninit<u8>; 224],
}

#[repr(C, align(8))]
struct ZSTD_blockState_t {
    prevCBlock: *mut ZSTD_compressedBlockState_t,
    nextCBlock: *mut ZSTD_compressedBlockState_t,
    matchState: [MaybeUninit<u8>; 304],
}

#[repr(C)]
struct SeqCollector {
    collectSequences: c_int,
    seqStart: *mut c_void,
    seqIndex: usize,
    maxSequences: usize,
}

#[repr(C)]
struct ZSTD_blockSplitCtx {
    fullSeqStoreChunk: SeqStore_t,
    firstHalfSeqStore: SeqStore_t,
    secondHalfSeqStore: SeqStore_t,
    currSeqStore: SeqStore_t,
    nextSeqStore: SeqStore_t,
    partitions: [u32; MAX_SPLITS + 1],
    entropyMetadata: ZSTD_entropyCTablesMetadata_t,
}

#[repr(C)]
pub struct ZSTD_CCtx {
    stage: u32,
    cParamsChanged: c_int,
    bmi2: c_int,
    requestedParams: ZSTD_CCtx_params,
    appliedParams: ZSTD_CCtx_params,
    beforeSeqCollector: [MaybeUninit<u8>; 472],
    seqCollector: SeqCollector,
    isFirstBlock: c_int,
    initialized: c_int,
    seqStore: SeqStore_t,
    beforeBlockState: [MaybeUninit<u8>; 2168],
    blockState: ZSTD_blockState_t,
    tmpWorkspace: *mut c_void,
    tmpWkspSize: usize,
    beforeBlockSplitCtx: [MaybeUninit<u8>; 216],
    blockSplitCtx: ZSTD_blockSplitCtx,
    extSeqBuf: *mut c_void,
    extSeqBufCapacity: usize,
}

const _: () = {
    assert!(size_of::<SeqDef>() == 8);
    assert!(size_of::<SeqStore_t>() == 80);
    assert!(size_of::<Repcodes_t>() == 12);
    assert!(offset_of!(ZSTD_entropyCTables_t, fse) == 2064);
    assert!(offset_of!(ZSTD_fseCTables_t, offcode_repeatMode) == 3540);
    assert!(offset_of!(ZSTD_compressedBlockState_t, rep) == 5616);
    assert!(offset_of!(ZSTD_fseCTablesMetadata_t, fseTablesSize) == 152);
    assert!(offset_of!(ZSTD_blockSplitCtx, entropyMetadata) == 1192);
    assert!(size_of::<ZSTD_blockSplitCtx>() == 1504);
    assert!(offset_of!(ZSTD_CCtx, appliedParams) == 240);
    assert!(offset_of!(ZSTD_CCtx, seqCollector) == 936);
    assert!(offset_of!(ZSTD_CCtx, isFirstBlock) == 968);
    assert!(offset_of!(ZSTD_CCtx, seqStore) == 976);
    assert!(offset_of!(ZSTD_CCtx, blockState) == 3224);
    assert!(offset_of!(ZSTD_CCtx, tmpWorkspace) == 3544);
    assert!(offset_of!(ZSTD_CCtx, blockSplitCtx) == 3776);
    assert!(size_of::<ZSTD_CCtx>() == 5296);
};

extern "C" {
    fn HIST_countFast_wksp(
        count: *mut u32,
        maxSymbolValuePtr: *mut u32,
        src: *const c_void,
        srcSize: usize,
        workspace: *mut c_void,
        wkspSize: usize,
    ) -> usize;

    fn ZSTD_crossEntropyCost(
        norm: *const i16,
        accuracyLog: u32,
        count: *const u32,
        max: u32,
    ) -> usize;

    fn ZSTD_fseBitCost(ctable: *const u32, count: *const u32, max: u32) -> usize;

    fn ZSTD_estimateBlockSize_literal(
        literals: *const u8,
        litSize: usize,
        huf: *const ZSTD_hufCTables_t,
        hufMetadata: *const ZSTD_hufCTablesMetadata_t,
        workspace: *mut c_void,
        wkspSize: usize,
        writeEntropy: c_int,
    ) -> usize;

    fn ZSTD_buildBlockEntropyStats(
        seqStore: *const SeqStore_t,
        prevEntropy: *const ZSTD_entropyCTables_t,
        nextEntropy: *mut ZSTD_entropyCTables_t,
        params: *const ZSTD_CCtx_params,
        entropyMetadata: *mut ZSTD_entropyCTablesMetadata_t,
        workspace: *mut c_void,
        wkspSize: usize,
    ) -> usize;

    fn ZSTD_entropyCompressSeqStore(
        seqStore: *const SeqStore_t,
        prevEntropy: *const ZSTD_entropyCTables_t,
        nextEntropy: *mut ZSTD_entropyCTables_t,
        params: *const ZSTD_CCtx_params,
        dst: *mut c_void,
        dstCapacity: usize,
        srcSize: usize,
        workspace: *mut c_void,
        wkspSize: usize,
        bmi2: c_int,
    ) -> usize;

    fn ZSTD_isRLE(src: *const u8, length: usize) -> c_int;
    fn ZSTD_copyBlockSequences(
        collector: *mut SeqCollector,
        seqStore: *const SeqStore_t,
        prevRepcodes: *const u32,
    ) -> usize;
    fn ZSTD_blockState_confirmRepcodesAndEntropyTables(bs: *mut ZSTD_blockState_t);
    fn writeBlockHeader(dst: *mut c_void, cSize: usize, blockSize: usize, lastBlock: u32);
}

#[inline]
fn is_error(code: usize) -> bool {
    code > 0usize.wrapping_sub(120)
}

#[inline]
unsafe fn sequence_count(store: *const SeqStore_t) -> usize {
    ((*store).sequences as usize).wrapping_sub((*store).sequencesStart as usize)
        / size_of::<SeqDef>()
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_estimateBlockSize_symbolType(
    encoding: SymbolEncodingType_e,
    codeTable: *const u8,
    nbSeq: usize,
    maxCode: u32,
    fseCTable: *const u32,
    additionalBits: *const u8,
    defaultNorm: *const i16,
    defaultNormLog: u32,
    _defaultMax: u32,
    workspace: *mut c_void,
    wkspSize: usize,
) -> usize {
    let count = workspace.cast::<u32>();
    let mut max = maxCode;
    HIST_countFast_wksp(count, &mut max, codeTable.cast(), nbSeq, workspace, wkspSize);
    let mut bits = match encoding {
        SET_BASIC => ZSTD_crossEntropyCost(defaultNorm, defaultNormLog, count, max),
        SET_COMPRESSED | SET_REPEAT => ZSTD_fseBitCost(fseCTable, count, max),
        _ => 0,
    };
    if is_error(bits) {
        return nbSeq.wrapping_mul(10);
    }
    for i in 0..nbSeq {
        let code = *codeTable.add(i) as usize;
        let extra = if additionalBits.is_null() {
            code
        } else {
            *additionalBits.add(code) as usize
        };
        bits = bits.wrapping_add(extra);
    }
    bits >> 3
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_estimateBlockSize_sequences(
    ofCodeTable: *const u8,
    llCodeTable: *const u8,
    mlCodeTable: *const u8,
    nbSeq: usize,
    fseTables: *const ZSTD_fseCTables_t,
    fseMetadata: *const ZSTD_fseCTablesMetadata_t,
    workspace: *mut c_void,
    wkspSize: usize,
    writeEntropy: c_int,
) -> usize {
    let header = 2 + usize::from(nbSeq >= 128) + usize::from(nbSeq >= 0x7F00);
    let of_size = ZSTD_estimateBlockSize_symbolType(
        (*fseMetadata).ofType, ofCodeTable, nbSeq, 31,
        addr_of!((*fseTables).offcodeCTable).cast(), ptr::null(),
        OF_DEFAULT_NORM.as_ptr(), 5, 28, workspace, wkspSize,
    );
    let ll_size = ZSTD_estimateBlockSize_symbolType(
        (*fseMetadata).llType, llCodeTable, nbSeq, 35,
        addr_of!((*fseTables).litlengthCTable).cast(), LL_BITS.as_ptr(),
        LL_DEFAULT_NORM.as_ptr(), 6, 35, workspace, wkspSize,
    );
    let ml_size = ZSTD_estimateBlockSize_symbolType(
        (*fseMetadata).mlType, mlCodeTable, nbSeq, 52,
        addr_of!((*fseTables).matchlengthCTable).cast(), ML_BITS.as_ptr(),
        ML_DEFAULT_NORM.as_ptr(), 6, 52, workspace, wkspSize,
    );
    let table_size = if writeEntropy != 0 { (*fseMetadata).fseTablesSize } else { 0 };
    of_size.wrapping_add(ll_size).wrapping_add(ml_size)
        .wrapping_add(table_size).wrapping_add(header)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_estimateBlockSize(
    literals: *const u8,
    litSize: usize,
    ofCodeTable: *const u8,
    llCodeTable: *const u8,
    mlCodeTable: *const u8,
    nbSeq: usize,
    entropy: *const ZSTD_entropyCTables_t,
    entropyMetadata: *const ZSTD_entropyCTablesMetadata_t,
    workspace: *mut c_void,
    wkspSize: usize,
    writeLitEntropy: c_int,
    writeSeqEntropy: c_int,
) -> usize {
    let literals_size = ZSTD_estimateBlockSize_literal(
        literals, litSize, addr_of!((*entropy).huf),
        addr_of!((*entropyMetadata).hufMetadata), workspace, wkspSize, writeLitEntropy,
    );
    let seq_size = ZSTD_estimateBlockSize_sequences(
        ofCodeTable, llCodeTable, mlCodeTable, nbSeq, addr_of!((*entropy).fse),
        addr_of!((*entropyMetadata).fseMetadata), workspace, wkspSize, writeSeqEntropy,
    );
    seq_size.wrapping_add(literals_size).wrapping_add(BLOCK_HEADER_SIZE)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_buildEntropyStatisticsAndEstimateSubBlockSize(
    seqStore: *mut SeqStore_t,
    zc: *mut ZSTD_CCtx,
) -> usize {
    let metadata = addr_of_mut!((*zc).blockSplitCtx.entropyMetadata);
    let result = ZSTD_buildBlockEntropyStats(
        seqStore,
        addr_of!((*(*zc).blockState.prevCBlock).entropy),
        addr_of_mut!((*(*zc).blockState.nextCBlock).entropy),
        addr_of!((*zc).appliedParams),
        metadata,
        (*zc).tmpWorkspace,
        (*zc).tmpWkspSize,
    );
    if is_error(result) {
        return result;
    }
    ZSTD_estimateBlockSize(
        (*seqStore).litStart,
        ((*seqStore).lit as usize).wrapping_sub((*seqStore).litStart as usize),
        (*seqStore).ofCode,
        (*seqStore).llCode,
        (*seqStore).mlCode,
        sequence_count(seqStore),
        addr_of!((*(*zc).blockState.nextCBlock).entropy),
        metadata,
        (*zc).tmpWorkspace,
        (*zc).tmpWkspSize,
        c_int::from((*metadata).hufMetadata.hType == SET_COMPRESSED),
        1,
    )
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_countSeqStoreLiteralsBytes(seqStore: *const SeqStore_t) -> usize {
    let mut bytes = 0usize;
    let start = (*seqStore).sequencesStart;
    for i in 0..sequence_count(seqStore) {
        bytes = bytes.wrapping_add((*start.add(i)).litLength as usize);
        if i == (*seqStore).longLengthPos as usize && (*seqStore).longLengthType == LLT_LITERAL {
            bytes = bytes.wrapping_add(0x10000);
        }
    }
    bytes
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_countSeqStoreMatchBytes(seqStore: *const SeqStore_t) -> usize {
    let mut bytes = 0usize;
    let start = (*seqStore).sequencesStart;
    for i in 0..sequence_count(seqStore) {
        bytes = bytes.wrapping_add((*start.add(i)).mlBase as usize + 3);
        if i == (*seqStore).longLengthPos as usize && (*seqStore).longLengthType == LLT_MATCH {
            bytes = bytes.wrapping_add(0x10000);
        }
    }
    bytes
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_deriveSeqStoreChunk(
    resultSeqStore: *mut SeqStore_t,
    originalSeqStore: *const SeqStore_t,
    startIdx: usize,
    endIdx: usize,
) {
    ptr::copy(originalSeqStore, resultSeqStore, 1);
    if startIdx > 0 {
        (*resultSeqStore).sequences = (*originalSeqStore).sequencesStart.wrapping_add(startIdx);
        let literal_bytes = ZSTD_countSeqStoreLiteralsBytes(resultSeqStore);
        (*resultSeqStore).litStart = (*resultSeqStore).litStart.wrapping_add(literal_bytes);
    }

    if (*originalSeqStore).longLengthType != LLT_NONE {
        let pos = (*originalSeqStore).longLengthPos as usize;
        if pos < startIdx || pos >= endIdx {
            (*resultSeqStore).longLengthType = LLT_NONE;
        } else {
            (*resultSeqStore).longLengthPos -= startIdx as u32;
        }
    }

    (*resultSeqStore).sequencesStart = (*originalSeqStore).sequencesStart.wrapping_add(startIdx);
    (*resultSeqStore).sequences = (*originalSeqStore).sequencesStart.wrapping_add(endIdx);
    if endIdx != sequence_count(originalSeqStore) {
        let literal_bytes = ZSTD_countSeqStoreLiteralsBytes(resultSeqStore);
        (*resultSeqStore).lit = (*resultSeqStore).litStart.wrapping_add(literal_bytes);
    }
    (*resultSeqStore).llCode = (*resultSeqStore).llCode.wrapping_add(startIdx);
    (*resultSeqStore).mlCode = (*resultSeqStore).mlCode.wrapping_add(startIdx);
    (*resultSeqStore).ofCode = (*resultSeqStore).ofCode.wrapping_add(startIdx);
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_resolveRepcodeToRawOffset(
    rep: *const u32,
    offBase: u32,
    ll0: u32,
) -> u32 {
    let code = offBase.wrapping_sub(1).wrapping_add(ll0);
    if code == 3 {
        (*rep).wrapping_sub(1)
    } else {
        *rep.add(code as usize)
    }
}

#[inline]
unsafe fn update_rep(rep: *mut u32, off_base: u32, ll0: u32) {
    if off_base > 3 {
        *rep.add(2) = *rep.add(1);
        *rep.add(1) = *rep;
        *rep = off_base - 3;
    } else {
        let code = off_base.wrapping_sub(1).wrapping_add(ll0);
        if code != 0 {
            let offset = if code == 3 {
                (*rep).wrapping_sub(1)
            } else {
                *rep.add(code as usize)
            };
            if code >= 2 {
                *rep.add(2) = *rep.add(1);
            }
            *rep.add(1) = *rep;
            *rep = offset;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_seqStore_resolveOffCodes(
    dRepcodes: *mut Repcodes_t,
    cRepcodes: *mut Repcodes_t,
    seqStore: *const SeqStore_t,
    nbSeq: u32,
) {
    let long_lit = if (*seqStore).longLengthType == LLT_LITERAL {
        (*seqStore).longLengthPos
    } else {
        nbSeq
    };
    let d_rep = addr_of_mut!((*dRepcodes).rep).cast::<u32>();
    let c_rep = addr_of_mut!((*cRepcodes).rep).cast::<u32>();
    for idx in 0..nbSeq {
        let seq = (*seqStore).sequencesStart.add(idx as usize);
        let ll0 = u32::from((*seq).litLength == 0 && idx != long_lit);
        let off_base = (*seq).offBase;
        if (1..=3).contains(&off_base) {
            let d_offset = ZSTD_resolveRepcodeToRawOffset(d_rep, off_base, ll0);
            let c_offset = ZSTD_resolveRepcodeToRawOffset(c_rep, off_base, ll0);
            if d_offset != c_offset {
                (*seq).offBase = c_offset.wrapping_add(3);
            }
        }
        update_rep(d_rep, (*seq).offBase, ll0);
        update_rep(c_rep, off_base, ll0);
    }
}

#[inline]
unsafe fn write_le24(dst: *mut u8, value: u32) {
    ptr::write_unaligned(dst.cast::<u16>(), (value as u16).to_le());
    *dst.add(2) = (value >> 16) as u8;
}

#[inline]
unsafe fn no_compress_block(
    dst: *mut u8,
    dst_capacity: usize,
    src: *const u8,
    src_size: usize,
    last_block: u32,
) -> usize {
    let size = src_size.wrapping_add(BLOCK_HEADER_SIZE);
    if size > dst_capacity {
        return DST_SIZE_TOO_SMALL;
    }
    write_le24(dst, last_block.wrapping_add((src_size as u32) << 3));
    if src_size != 0 {
        ptr::copy_nonoverlapping(src, dst.add(BLOCK_HEADER_SIZE), src_size);
    }
    size
}

#[inline]
unsafe fn rle_compress_block(
    dst: *mut u8,
    dst_capacity: usize,
    byte: u8,
    src_size: usize,
    last_block: u32,
) -> usize {
    if dst_capacity < 4 {
        return DST_SIZE_TOO_SMALL;
    }
    write_le24(dst, last_block.wrapping_add(2).wrapping_add((src_size as u32) << 3));
    *dst.add(BLOCK_HEADER_SIZE) = byte;
    4
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressSeqStore_singleBlock(
    zc: *mut ZSTD_CCtx,
    seqStore: *const SeqStore_t,
    dRep: *mut Repcodes_t,
    cRep: *mut Repcodes_t,
    dst: *mut c_void,
    dstCapacity: usize,
    src: *const c_void,
    srcSize: usize,
    lastBlock: u32,
    isPartition: u32,
) -> usize {
    let d_rep_original = *dRep;
    if isPartition != 0 {
        ZSTD_seqStore_resolveOffCodes(dRep, cRep, seqStore, sequence_count(seqStore) as u32);
    }
    if dstCapacity < BLOCK_HEADER_SIZE {
        return DST_SIZE_TOO_SMALL;
    }

    let op = dst.cast::<u8>();
    let ip = src.cast::<u8>();
    let bs = addr_of_mut!((*zc).blockState);
    let mut seq_size = ZSTD_entropyCompressSeqStore(
        seqStore,
        addr_of!((*(*bs).prevCBlock).entropy),
        addr_of_mut!((*(*bs).nextCBlock).entropy),
        addr_of!((*zc).appliedParams),
        op.add(BLOCK_HEADER_SIZE).cast(),
        dstCapacity - BLOCK_HEADER_SIZE,
        srcSize,
        (*zc).tmpWorkspace,
        (*zc).tmpWkspSize,
        (*zc).bmi2,
    );
    if is_error(seq_size) {
        return seq_size;
    }
    if (*zc).isFirstBlock == 0 && seq_size < 25 && ZSTD_isRLE(ip, srcSize) != 0 {
        seq_size = 1;
    }

    let collector = addr_of_mut!((*zc).seqCollector);
    if (*collector).collectSequences != 0 {
        let result = ZSTD_copyBlockSequences(collector, seqStore, d_rep_original.rep.as_ptr());
        if is_error(result) {
            return result;
        }
        ZSTD_blockState_confirmRepcodesAndEntropyTables(bs);
        return 0;
    }

    let size;
    if seq_size <= 1 {
        size = if seq_size == 0 {
            no_compress_block(op, dstCapacity, ip, srcSize, lastBlock)
        } else {
            rle_compress_block(op, dstCapacity, *ip, srcSize, lastBlock)
        };
        if is_error(size) {
            return size;
        }
        *dRep = d_rep_original;
    } else {
        ZSTD_blockState_confirmRepcodesAndEntropyTables(bs);
        writeBlockHeader(dst, seq_size, srcSize, lastBlock);
        size = BLOCK_HEADER_SIZE.wrapping_add(seq_size);
    }

    let repeat_mode = addr_of_mut!((*(*bs).prevCBlock).entropy.fse.offcode_repeatMode);
    if *repeat_mode == FSE_REPEAT_VALID {
        *repeat_mode = FSE_REPEAT_CHECK;
    }
    size
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_deriveBlockSplitsHelper(
    splits: *mut seqStoreSplits,
    startIdx: usize,
    endIdx: usize,
    zc: *mut ZSTD_CCtx,
    origSeqStore: *const SeqStore_t,
) {
    if endIdx.wrapping_sub(startIdx) < MIN_SEQUENCES_TO_SPLIT || (*splits).idx >= MAX_SPLITS {
        return;
    }
    let mid = startIdx.wrapping_add(endIdx) / 2;
    let split_ctx = addr_of_mut!((*zc).blockSplitCtx);
    let full = addr_of_mut!((*split_ctx).fullSeqStoreChunk);
    let first = addr_of_mut!((*split_ctx).firstHalfSeqStore);
    let second = addr_of_mut!((*split_ctx).secondHalfSeqStore);
    ZSTD_deriveSeqStoreChunk(full, origSeqStore, startIdx, endIdx);
    ZSTD_deriveSeqStoreChunk(first, origSeqStore, startIdx, mid);
    ZSTD_deriveSeqStoreChunk(second, origSeqStore, mid, endIdx);

    let full_size = ZSTD_buildEntropyStatisticsAndEstimateSubBlockSize(full, zc);
    let first_size = ZSTD_buildEntropyStatisticsAndEstimateSubBlockSize(first, zc);
    let second_size = ZSTD_buildEntropyStatisticsAndEstimateSubBlockSize(second, zc);
    if is_error(full_size) || is_error(first_size) || is_error(second_size) {
        return;
    }
    if first_size.wrapping_add(second_size) < full_size {
        ZSTD_deriveBlockSplitsHelper(splits, startIdx, mid, zc, origSeqStore);
        if (*splits).idx >= MAX_SPLITS {
            return;
        }
        *(*splits).splitLocations.add((*splits).idx) = mid as u32;
        (*splits).idx += 1;
        ZSTD_deriveBlockSplitsHelper(splits, mid, endIdx, zc, origSeqStore);
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_deriveBlockSplits(
    zc: *mut ZSTD_CCtx,
    partitions: *mut u32,
    nbSeq: u32,
) -> usize {
    if nbSeq <= 4 {
        return 0;
    }
    let mut splits = seqStoreSplits { splitLocations: partitions, idx: 0 };
    ZSTD_deriveBlockSplitsHelper(&mut splits, 0, nbSeq as usize, zc, addr_of!((*zc).seqStore));
    *splits.splitLocations.add(splits.idx) = nbSeq;
    splits.idx
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressBlock_splitBlock_internal(
    zc: *mut ZSTD_CCtx,
    dst: *mut c_void,
    mut dstCapacity: usize,
    src: *const c_void,
    blockSize: usize,
    lastBlock: u32,
    nbSeq: u32,
) -> usize {
    let split_ctx = addr_of_mut!((*zc).blockSplitCtx);
    let partitions = addr_of_mut!((*split_ctx).partitions).cast::<u32>();
    let next = addr_of_mut!((*split_ctx).nextSeqStore);
    let current = addr_of_mut!((*split_ctx).currSeqStore);
    let store = addr_of!((*zc).seqStore);
    let num_splits = ZSTD_deriveBlockSplits(zc, partitions, nbSeq);
    let mut d_rep = Repcodes_t { rep: (*(*zc).blockState.prevCBlock).rep };
    let mut c_rep = d_rep;
    ptr::write_bytes(next, 0, 1);

    if num_splits == 0 {
        return ZSTD_compressSeqStore_singleBlock(
            zc, store, &mut d_rep, &mut c_rep, dst, dstCapacity, src, blockSize, lastBlock, 0,
        );
    }

    let mut ip = src.cast::<u8>();
    let mut op = dst.cast::<u8>();
    let mut total_src = 0usize;
    let mut total_size = 0usize;
    ZSTD_deriveSeqStoreChunk(current, store, 0, *partitions as usize);
    for i in 0..=num_splits {
        let mut src_bytes = ZSTD_countSeqStoreLiteralsBytes(current)
            .wrapping_add(ZSTD_countSeqStoreMatchBytes(current));
        total_src = total_src.wrapping_add(src_bytes);
        let last = if i == num_splits {
            src_bytes = src_bytes.wrapping_add(blockSize.wrapping_sub(total_src));
            lastBlock
        } else {
            ZSTD_deriveSeqStoreChunk(
                next, store, *partitions.add(i) as usize, *partitions.add(i + 1) as usize,
            );
            0
        };
        let chunk_size = ZSTD_compressSeqStore_singleBlock(
            zc, current, &mut d_rep, &mut c_rep, op.cast(), dstCapacity,
            ip.cast(), src_bytes, last, 1,
        );
        if is_error(chunk_size) {
            return chunk_size;
        }
        ip = ip.wrapping_add(src_bytes);
        op = op.wrapping_add(chunk_size);
        dstCapacity = dstCapacity.wrapping_sub(chunk_size);
        total_size = total_size.wrapping_add(chunk_size);
        ptr::copy_nonoverlapping(next, current, 1);
    }

    (*(*zc).blockState.prevCBlock).rep = d_rep.rep;
    total_size
}
