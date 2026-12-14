#![crate_type = "staticlib"]
#![allow(non_camel_case_types, non_snake_case)]

use std::ffi::c_void;
use std::mem::{offset_of, size_of};
use std::ptr::{self, addr_of, addr_of_mut};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_compressionParameters {
    pub windowLog: u32,
    pub chainLog: u32,
    pub hashLog: u32,
    pub searchLog: u32,
    pub minMatch: u32,
    pub targetLength: u32,
    pub strategy: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_Sequence {
    pub offset: u32,
    pub litLength: u32,
    pub matchLength: u32,
    pub rep: u32,
}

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
struct ZSTD_hufCTables_t {
    CTable: [usize; 257],
    repeatMode: u32,
}

#[repr(C)]
struct ZSTD_fseCTables_t {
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
struct ZSTD_compressedBlockState_t {
    entropy: ZSTD_entropyCTables_t,
    rep: [u32; 3],
}

#[repr(C)]
struct ZSTD_window_t {
    nextSrc: *const u8,
    base: *const u8,
    dictBase: *const u8,
    dictLimit: u32,
    lowLimit: u32,
    nbOverflowCorrections: u32,
}

#[repr(C)]
struct optState_t {
    _prefix: [u8; 88],
    symbolCosts: *const ZSTD_entropyCTables_t,
    literalCompressionMode: u32,
}

#[repr(C)]
pub struct ZSTD_MatchState_t {
    window: ZSTD_window_t,
    loadedDictEnd: u32,
    nextToUpdate: u32,
    _matchTables: [u8; 92],
    dedicatedDictSearch: i32,
    opt: optState_t,
    dictMatchState: *const ZSTD_MatchState_t,
    cParams: ZSTD_compressionParameters,
    ldmSeqStore: *const RawSeqStore_t,
    prefetchCDictTables: i32,
    lazySkipping: i32,
}

#[repr(C)]
struct ZSTD_blockState_t {
    prevCBlock: *mut ZSTD_compressedBlockState_t,
    nextCBlock: *mut ZSTD_compressedBlockState_t,
    matchState: ZSTD_MatchState_t,
}

#[repr(C)]
struct RawSeq {
    offset: u32,
    litLength: u32,
    matchLength: u32,
}

#[repr(C)]
struct RawSeqStore_t {
    seq: *mut RawSeq,
    pos: usize,
    posInSequence: usize,
    size: usize,
    capacity: usize,
}

#[repr(C, align(8))]
struct ldmState_t {
    _storage: [u8; 2112],
}

#[repr(C)]
struct ldmParams_t {
    enableLdm: u32,
    hashLog: u32,
    bucketSizeLog: u32,
    minMatchLength: u32,
    hashRateLog: u32,
    windowLog: u32,
}

type ZSTD_sequenceProducer_F = unsafe extern "C" fn(
    *mut c_void,
    *mut ZSTD_Sequence,
    usize,
    *const c_void,
    usize,
    *const c_void,
    usize,
    i32,
    usize,
) -> usize;

#[repr(C)]
pub struct ZSTD_CCtx_params {
    format: u32,
    cParams: ZSTD_compressionParameters,
    fParams: [i32; 3],
    compressionLevel: i32,
    forceWindow: i32,
    targetCBlockSize: usize,
    srcSizeHint: i32,
    attachDictPref: u32,
    literalCompressionMode: u32,
    nbWorkers: i32,
    jobSize: usize,
    overlapLog: i32,
    rsyncable: i32,
    ldmParams: ldmParams_t,
    enableDedicatedDictSearch: i32,
    inBufferMode: u32,
    outBufferMode: u32,
    blockDelimiters: u32,
    validateSequences: i32,
    postBlockSplitter: u32,
    preBlockSplitter_level: i32,
    maxBlockSize: usize,
    useRowMatchFinder: u32,
    deterministicRefPrefix: i32,
    _customMem: [usize; 3],
    prefetchCDictTables: u32,
    enableMatchFinderFallback: i32,
    extSeqProdState: *mut c_void,
    extSeqProdFunc: Option<ZSTD_sequenceProducer_F>,
    searchForExternalRepcodes: u32,
}

#[repr(C)]
pub struct ZSTD_CCtx {
    _beforeAppliedParams: [u8; 240],
    appliedParams: ZSTD_CCtx_params,
    _beforeSeqStore: [u8; 512],
    seqStore: SeqStore_t,
    ldmState: ldmState_t,
    ldmSequences: *mut RawSeq,
    maxNbLdmSequences: usize,
    externSeqStore: RawSeqStore_t,
    blockState: ZSTD_blockState_t,
    _beforeExtSeqBuf: [u8; 1736],
    extSeqBuf: *mut ZSTD_Sequence,
    extSeqBufCapacity: usize,
}

#[repr(C)]
struct ZSTD_SequencePosition {
    idx: u32,
    posInSequence: u64,
    posInSrc: usize,
}

#[repr(C)]
struct ZSTD_symbolEncodingTypeStats_t {
    LLtype: u32,
    Offtype: u32,
    MLtype: u32,
    size: usize,
    lastCountSize: usize,
    longOffsets: i32,
}

const _: () = {
    assert!(size_of::<ZSTD_Sequence>() == 16);
    assert!(size_of::<SeqStore_t>() == 80);
    assert!(size_of::<ZSTD_entropyCTables_t>() == 5616);
    assert!(offset_of!(ZSTD_entropyCTables_t, fse) == 2064);
    assert!(offset_of!(ZSTD_fseCTables_t, matchlengthCTable) == 772);
    assert!(offset_of!(ZSTD_fseCTables_t, litlengthCTable) == 2224);
    assert!(size_of::<ZSTD_MatchState_t>() == 304);
    assert!(offset_of!(ZSTD_MatchState_t, opt) == 144);
    assert!(offset_of!(ZSTD_MatchState_t, cParams) == 256);
    assert!(offset_of!(ZSTD_MatchState_t, ldmSeqStore) == 288);
    assert!(size_of::<ZSTD_CCtx_params>() == 224);
    assert!(offset_of!(ZSTD_CCtx_params, extSeqProdFunc) == 208);
    assert!(size_of::<ZSTD_CCtx>() == 5296);
    assert!(offset_of!(ZSTD_CCtx, seqStore) == 976);
    assert!(offset_of!(ZSTD_CCtx, blockState) == 3224);
    assert!(offset_of!(ZSTD_CCtx, extSeqBuf) == 5280);
};

pub type ZSTD_BlockCompressor_f = unsafe extern "C" fn(
    *mut ZSTD_MatchState_t,
    *mut SeqStore_t,
    *mut u32,
    *const c_void,
    usize,
) -> usize;

macro_rules! block_compressor_imports {
    ($($name:ident),+ $(,)?) => {
        extern "C" {
            $(
                fn $name(
                    ms: *mut ZSTD_MatchState_t,
                    store: *mut SeqStore_t,
                    rep: *mut u32,
                    src: *const c_void,
                    srcSize: usize,
                ) -> usize;
            )+
        }
    };
}

block_compressor_imports!(
    ZSTD_compressBlock_fast,
    ZSTD_compressBlock_fast_extDict,
    ZSTD_compressBlock_fast_dictMatchState,
    ZSTD_compressBlock_doubleFast,
    ZSTD_compressBlock_doubleFast_extDict,
    ZSTD_compressBlock_doubleFast_dictMatchState,
    ZSTD_compressBlock_greedy,
    ZSTD_compressBlock_greedy_extDict,
    ZSTD_compressBlock_greedy_dictMatchState,
    ZSTD_compressBlock_greedy_dedicatedDictSearch,
    ZSTD_compressBlock_greedy_row,
    ZSTD_compressBlock_greedy_extDict_row,
    ZSTD_compressBlock_greedy_dictMatchState_row,
    ZSTD_compressBlock_greedy_dedicatedDictSearch_row,
    ZSTD_compressBlock_lazy,
    ZSTD_compressBlock_lazy_extDict,
    ZSTD_compressBlock_lazy_dictMatchState,
    ZSTD_compressBlock_lazy_dedicatedDictSearch,
    ZSTD_compressBlock_lazy_row,
    ZSTD_compressBlock_lazy_extDict_row,
    ZSTD_compressBlock_lazy_dictMatchState_row,
    ZSTD_compressBlock_lazy_dedicatedDictSearch_row,
    ZSTD_compressBlock_lazy2,
    ZSTD_compressBlock_lazy2_extDict,
    ZSTD_compressBlock_lazy2_dictMatchState,
    ZSTD_compressBlock_lazy2_dedicatedDictSearch,
    ZSTD_compressBlock_lazy2_row,
    ZSTD_compressBlock_lazy2_extDict_row,
    ZSTD_compressBlock_lazy2_dictMatchState_row,
    ZSTD_compressBlock_lazy2_dedicatedDictSearch_row,
    ZSTD_compressBlock_btlazy2,
    ZSTD_compressBlock_btlazy2_extDict,
    ZSTD_compressBlock_btlazy2_dictMatchState,
    ZSTD_compressBlock_btopt,
    ZSTD_compressBlock_btopt_extDict,
    ZSTD_compressBlock_btopt_dictMatchState,
    ZSTD_compressBlock_btultra,
    ZSTD_compressBlock_btultra_extDict,
    ZSTD_compressBlock_btultra_dictMatchState,
    ZSTD_compressBlock_btultra2,
);

extern "C" {
    fn ZSTD_assertEqualCParams(a: ZSTD_compressionParameters, b: ZSTD_compressionParameters);
    fn ZSTD_rowMatchFinderUsed(strategy: u32, mode: u32) -> i32;
    fn ZSTD_compressLiterals(
        dst: *mut c_void,
        dstCapacity: usize,
        src: *const c_void,
        srcSize: usize,
        entropyWorkspace: *mut c_void,
        entropyWorkspaceSize: usize,
        prevHuf: *const ZSTD_hufCTables_t,
        nextHuf: *mut ZSTD_hufCTables_t,
        strategy: u32,
        disableLiteralCompression: i32,
        suspectUncompressible: i32,
        bmi2: i32,
    ) -> usize;
    fn ZSTD_buildSequencesStatistics(
        seqStore: *const SeqStore_t,
        nbSeq: usize,
        prevEntropy: *const ZSTD_fseCTables_t,
        nextEntropy: *mut ZSTD_fseCTables_t,
        dst: *mut u8,
        dstEnd: *const u8,
        strategy: u32,
        countWorkspace: *mut u32,
        entropyWorkspace: *mut c_void,
        entropyWkspSize: usize,
    ) -> ZSTD_symbolEncodingTypeStats_t;
    fn ZSTD_encodeSequences(
        dst: *mut c_void,
        dstCapacity: usize,
        CTable_MatchLength: *const u32,
        mlCodeTable: *const u8,
        CTable_OffsetBits: *const u32,
        ofCodeTable: *const u8,
        CTable_LitLength: *const u32,
        llCodeTable: *const u8,
        sequences: *const SeqDef,
        nbSeq: usize,
        longOffsets: i32,
        bmi2: i32,
    ) -> usize;
    fn ZSTD_ldm_skipRawSeqStoreBytes(store: *mut RawSeqStore_t, nbBytes: usize);
    fn ZSTD_ldm_skipSequences(store: *mut RawSeqStore_t, srcSize: usize, minMatch: u32);
    fn ZSTD_ldm_generateSequences(
        state: *mut ldmState_t,
        sequences: *mut RawSeqStore_t,
        params: *const ldmParams_t,
        src: *const c_void,
        srcSize: usize,
    ) -> usize;
    fn ZSTD_ldm_blockCompress(
        rawStore: *mut RawSeqStore_t,
        ms: *mut ZSTD_MatchState_t,
        seqStore: *mut SeqStore_t,
        rep: *mut u32,
        useRowMatchFinder: u32,
        src: *const c_void,
        srcSize: usize,
    ) -> usize;
    fn ZSTD_transferSequences_wBlockDelim(
        cctx: *mut ZSTD_CCtx,
        seqPos: *mut ZSTD_SequencePosition,
        inSeqs: *const ZSTD_Sequence,
        inSeqsSize: usize,
        src: *const c_void,
        blockSize: usize,
        externalRepSearch: u32,
    ) -> usize;
}

const ZSTD_FAST: u32 = 1;
const ZSTD_GREEDY: u32 = 3;
const ZSTD_BTOPT: u32 = 7;
const ZSTD_BTULTRA: u32 = 8;
const PS_ENABLE: u32 = 1;
const PS_DISABLE: u32 = 2;
const BSS_COMPRESS: usize = 0;
const BSS_NO_COMPRESS: usize = 1;

const fn error(code: usize) -> usize {
    0usize.wrapping_sub(code)
}

const fn is_error(value: usize) -> bool {
    value > error(120)
}

#[inline]
fn byte_distance<T>(end: *const T, start: *const T) -> usize {
    (end as usize).wrapping_sub(start as usize)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_entropyCompressSeqStore_internal(
    dst: *mut c_void,
    dstCapacity: usize,
    literals: *const c_void,
    litSize: usize,
    seqStorePtr: *const SeqStore_t,
    prevEntropy: *const ZSTD_entropyCTables_t,
    nextEntropy: *mut ZSTD_entropyCTables_t,
    cctxParams: *const ZSTD_CCtx_params,
    entropyWorkspace: *mut c_void,
    entropyWkspSize: usize,
    bmi2: i32,
) -> usize {
    const COUNT_WORDS: usize = 53;
    let strategy = (*cctxParams).cParams.strategy;
    let count = entropyWorkspace.cast::<u32>();
    let work = count.wrapping_add(COUNT_WORDS).cast::<c_void>();
    let work_size = entropyWkspSize.wrapping_sub(COUNT_WORDS * size_of::<u32>());
    let sequences = (*seqStorePtr).sequencesStart;
    let nb_seq = byte_distance((*seqStorePtr).sequences, sequences) / size_of::<SeqDef>();
    let ml_code = (*seqStorePtr).mlCode;
    let of_code = (*seqStorePtr).ofCode;
    let ll_code = (*seqStorePtr).llCode;
    let prev_fse = addr_of!((*prevEntropy).fse);
    let next_fse = addr_of_mut!((*nextEntropy).fse);
    let out = dst.cast::<u8>();
    let out_end = out.wrapping_add(dstCapacity);

    let disable_literals = match (*cctxParams).literalCompressionMode {
        PS_ENABLE => false,
        PS_DISABLE => true,
        _ => strategy == ZSTD_FAST && (*cctxParams).cParams.targetLength > 0,
    };
    let suspect_uncompressible = nb_seq == 0 || litSize / nb_seq >= 20;
    let lit_csize = ZSTD_compressLiterals(
        dst,
        dstCapacity,
        literals,
        litSize,
        work,
        work_size,
        addr_of!((*prevEntropy).huf),
        addr_of_mut!((*nextEntropy).huf),
        strategy,
        disable_literals as i32,
        suspect_uncompressible as i32,
        bmi2,
    );
    if is_error(lit_csize) {
        return lit_csize;
    }
    if dstCapacity.wrapping_sub(lit_csize) < 4 {
        return error(70);
    }

    let mut op = out.add(lit_csize);
    if nb_seq < 128 {
        *op = nb_seq as u8;
        op = op.add(1);
    } else if nb_seq < 0x7f00 {
        *op = ((nb_seq >> 8) + 0x80) as u8;
        *op.add(1) = nb_seq as u8;
        op = op.add(2);
    } else {
        *op = 0xff;
        ptr::write_unaligned(op.add(1).cast::<u16>(), ((nb_seq - 0x7f00) as u16).to_le());
        op = op.add(3);
    }
    if nb_seq == 0 {
        ptr::copy_nonoverlapping(prev_fse, next_fse, 1);
        return byte_distance(op, out);
    }

    let seq_head = op;
    op = op.add(1);
    let stats = ZSTD_buildSequencesStatistics(
        seqStorePtr, nb_seq, prev_fse, next_fse, op, out_end, strategy, count, work, work_size,
    );
    if is_error(stats.size) {
        return stats.size;
    }
    *seq_head = (stats.LLtype << 6)
        .wrapping_add(stats.Offtype << 4)
        .wrapping_add(stats.MLtype << 2) as u8;
    op = op.add(stats.size);

    let bitstream_size = ZSTD_encodeSequences(
        op.cast(),
        byte_distance(out_end, op),
        addr_of!((*next_fse).matchlengthCTable).cast(),
        ml_code,
        addr_of!((*next_fse).offcodeCTable).cast(),
        of_code,
        addr_of!((*next_fse).litlengthCTable).cast(),
        ll_code,
        sequences,
        nb_seq,
        stats.longOffsets,
        bmi2,
    );
    if is_error(bitstream_size) {
        return bitstream_size;
    }
    if stats.lastCountSize != 0 && stats.lastCountSize.wrapping_add(bitstream_size) < 4 {
        return 0;
    }
    byte_distance(op, out).wrapping_add(bitstream_size)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_entropyCompressSeqStore_wExtLitBuffer(
    dst: *mut c_void,
    dstCapacity: usize,
    literals: *const c_void,
    litSize: usize,
    blockSize: usize,
    seqStorePtr: *const SeqStore_t,
    prevEntropy: *const ZSTD_entropyCTables_t,
    nextEntropy: *mut ZSTD_entropyCTables_t,
    cctxParams: *const ZSTD_CCtx_params,
    entropyWorkspace: *mut c_void,
    entropyWkspSize: usize,
    bmi2: i32,
) -> usize {
    let csize = ZSTD_entropyCompressSeqStore_internal(
        dst,
        dstCapacity,
        literals,
        litSize,
        seqStorePtr,
        prevEntropy,
        nextEntropy,
        cctxParams,
        entropyWorkspace,
        entropyWkspSize,
        bmi2,
    );
    if csize == 0 || (csize == error(70) && blockSize <= dstCapacity) {
        return 0;
    }
    if is_error(csize) {
        return csize;
    }

    let strategy = (*cctxParams).cParams.strategy;
    let min_log = if strategy >= ZSTD_BTULTRA { strategy - 1 } else { 6 };
    let min_gain = (blockSize >> min_log) + 2;
    if csize >= blockSize.wrapping_sub(min_gain) {
        return 0;
    }
    csize
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_entropyCompressSeqStore(
    seqStorePtr: *const SeqStore_t,
    prevEntropy: *const ZSTD_entropyCTables_t,
    nextEntropy: *mut ZSTD_entropyCTables_t,
    cctxParams: *const ZSTD_CCtx_params,
    dst: *mut c_void,
    dstCapacity: usize,
    srcSize: usize,
    entropyWorkspace: *mut c_void,
    entropyWkspSize: usize,
    bmi2: i32,
) -> usize {
    let lit_start = (*seqStorePtr).litStart;
    ZSTD_entropyCompressSeqStore_wExtLitBuffer(
        dst,
        dstCapacity,
        lit_start.cast(),
        byte_distance((*seqStorePtr).lit, lit_start),
        srcSize,
        seqStorePtr,
        prevEntropy,
        nextEntropy,
        cctxParams,
        entropyWorkspace,
        entropyWkspSize,
        bmi2,
    )
}

const BLOCK_COMPRESSORS: [[Option<ZSTD_BlockCompressor_f>; 10]; 4] = [
    [
        Some(ZSTD_compressBlock_fast),
        Some(ZSTD_compressBlock_fast),
        Some(ZSTD_compressBlock_doubleFast),
        Some(ZSTD_compressBlock_greedy),
        Some(ZSTD_compressBlock_lazy),
        Some(ZSTD_compressBlock_lazy2),
        Some(ZSTD_compressBlock_btlazy2),
        Some(ZSTD_compressBlock_btopt),
        Some(ZSTD_compressBlock_btultra),
        Some(ZSTD_compressBlock_btultra2),
    ],
    [
        Some(ZSTD_compressBlock_fast_extDict),
        Some(ZSTD_compressBlock_fast_extDict),
        Some(ZSTD_compressBlock_doubleFast_extDict),
        Some(ZSTD_compressBlock_greedy_extDict),
        Some(ZSTD_compressBlock_lazy_extDict),
        Some(ZSTD_compressBlock_lazy2_extDict),
        Some(ZSTD_compressBlock_btlazy2_extDict),
        Some(ZSTD_compressBlock_btopt_extDict),
        Some(ZSTD_compressBlock_btultra_extDict),
        Some(ZSTD_compressBlock_btultra_extDict),
    ],
    [
        Some(ZSTD_compressBlock_fast_dictMatchState),
        Some(ZSTD_compressBlock_fast_dictMatchState),
        Some(ZSTD_compressBlock_doubleFast_dictMatchState),
        Some(ZSTD_compressBlock_greedy_dictMatchState),
        Some(ZSTD_compressBlock_lazy_dictMatchState),
        Some(ZSTD_compressBlock_lazy2_dictMatchState),
        Some(ZSTD_compressBlock_btlazy2_dictMatchState),
        Some(ZSTD_compressBlock_btopt_dictMatchState),
        Some(ZSTD_compressBlock_btultra_dictMatchState),
        Some(ZSTD_compressBlock_btultra_dictMatchState),
    ],
    [
        None,
        None,
        None,
        Some(ZSTD_compressBlock_greedy_dedicatedDictSearch),
        Some(ZSTD_compressBlock_lazy_dedicatedDictSearch),
        Some(ZSTD_compressBlock_lazy2_dedicatedDictSearch),
        None,
        None,
        None,
        None,
    ],
];

const ROW_COMPRESSORS: [[ZSTD_BlockCompressor_f; 3]; 4] = [
    [
        ZSTD_compressBlock_greedy_row,
        ZSTD_compressBlock_lazy_row,
        ZSTD_compressBlock_lazy2_row,
    ],
    [
        ZSTD_compressBlock_greedy_extDict_row,
        ZSTD_compressBlock_lazy_extDict_row,
        ZSTD_compressBlock_lazy2_extDict_row,
    ],
    [
        ZSTD_compressBlock_greedy_dictMatchState_row,
        ZSTD_compressBlock_lazy_dictMatchState_row,
        ZSTD_compressBlock_lazy2_dictMatchState_row,
    ],
    [
        ZSTD_compressBlock_greedy_dedicatedDictSearch_row,
        ZSTD_compressBlock_lazy_dedicatedDictSearch_row,
        ZSTD_compressBlock_lazy2_dedicatedDictSearch_row,
    ],
];

#[no_mangle]
pub unsafe extern "C" fn ZSTD_selectBlockCompressor(
    strat: u32,
    useRowMatchFinder: u32,
    dictMode: u32,
) -> Option<ZSTD_BlockCompressor_f> {
    if ZSTD_rowMatchFinderUsed(strat, useRowMatchFinder) != 0 {
        Some(ROW_COMPRESSORS[dictMode as usize][(strat - ZSTD_GREEDY) as usize])
    } else {
        BLOCK_COMPRESSORS[dictMode as usize][strat as usize]
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_storeLastLiterals(
    seqStorePtr: *mut SeqStore_t,
    anchor: *const u8,
    lastLLSize: usize,
) {
    let lit = (*seqStorePtr).lit;
    if lastLLSize != 0 {
        ptr::copy_nonoverlapping(anchor, lit, lastLLSize);
    }
    (*seqStorePtr).lit = lit.wrapping_add(lastLLSize);
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_resetSeqStore(ssPtr: *mut SeqStore_t) {
    (*ssPtr).lit = (*ssPtr).litStart;
    (*ssPtr).sequences = (*ssPtr).sequencesStart;
    (*ssPtr).longLengthType = 0;
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_postProcessSequenceProducerResult(
    outSeqs: *mut ZSTD_Sequence,
    nbExternalSeqs: usize,
    outSeqsCapacity: usize,
    srcSize: usize,
) -> usize {
    if nbExternalSeqs > outSeqsCapacity || (nbExternalSeqs == 0 && srcSize > 0) {
        return error(106);
    }
    if srcSize == 0 {
        ptr::write_bytes(outSeqs, 0, 1);
        return 1;
    }

    let last = outSeqs.add(nbExternalSeqs - 1);
    if (*last).offset == 0 && (*last).matchLength == 0 {
        return nbExternalSeqs;
    }
    if nbExternalSeqs == outSeqsCapacity {
        return error(106);
    }
    ptr::write_bytes(outSeqs.add(nbExternalSeqs), 0, 1);
    nbExternalSeqs + 1
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_fastSequenceLengthSum(
    seqBuf: *const ZSTD_Sequence,
    seqBufSize: usize,
) -> usize {
    let mut lit_sum = 0usize;
    let mut match_sum = 0usize;
    for i in 0..seqBufSize {
        let seq = seqBuf.add(i);
        lit_sum = lit_sum.wrapping_add((*seq).litLength as usize);
        match_sum = match_sum.wrapping_add((*seq).matchLength as usize);
    }
    lit_sum.wrapping_add(match_sum)
}

#[no_mangle]
pub extern "C" fn ZSTD_validateSeqStore(
    _seqStore: *const SeqStore_t,
    _cParams: *const ZSTD_compressionParameters,
) {
}

#[inline]
unsafe fn dict_mode(ms: *const ZSTD_MatchState_t) -> u32 {
    if (*ms).window.lowLimit < (*ms).window.dictLimit {
        1
    } else {
        let dict = (*ms).dictMatchState;
        if dict.is_null() {
            0
        } else if (*dict).dedicatedDictSearch != 0 {
            3
        } else {
            2
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_buildSeqStore(
    zc: *mut ZSTD_CCtx,
    src: *const c_void,
    srcSize: usize,
) -> usize {
    let block = addr_of_mut!((*zc).blockState);
    let ms = addr_of_mut!((*block).matchState);
    let params = addr_of!((*zc).appliedParams);
    let cparams = addr_of!((*params).cParams);
    ZSTD_assertEqualCParams(*cparams, (*ms).cParams);

    let strategy = (*cparams).strategy;
    let external_store = addr_of_mut!((*zc).externSeqStore);
    if srcSize < 7 {
        if strategy >= ZSTD_BTOPT {
            ZSTD_ldm_skipRawSeqStoreBytes(external_store, srcSize);
        } else {
            ZSTD_ldm_skipSequences(external_store, srcSize, (*cparams).minMatch);
        }
        return BSS_NO_COMPRESS;
    }

    let store = addr_of_mut!((*zc).seqStore);
    ZSTD_resetSeqStore(store);
    let prev = (*block).prevCBlock;
    let next = (*block).nextCBlock;
    (*ms).opt.symbolCosts = addr_of!((*prev).entropy);
    (*ms).opt.literalCompressionMode = (*params).literalCompressionMode;

    let curr = byte_distance(src.cast::<u8>(), (*ms).window.base) as u32;
    let update_limit = (*ms).nextToUpdate.wrapping_add(384);
    if curr > update_limit {
        (*ms).nextToUpdate = curr - 192.min(curr - update_limit);
    }

    let mode = dict_mode(ms);
    (*next).rep = (*prev).rep;
    let rep = addr_of_mut!((*next).rep).cast::<u32>();
    let row = (*params).useRowMatchFinder;
    let producer = (*params).extSeqProdFunc;

    let last_ll_size = if (*external_store).pos < (*external_store).size {
        if producer.is_some() {
            return error(41);
        }
        ZSTD_ldm_blockCompress(external_store, ms, store, rep, row, src, srcSize)
    } else if (*params).ldmParams.enableLdm == PS_ENABLE {
        if producer.is_some() {
            return error(41);
        }
        let mut ldm_store = RawSeqStore_t {
            seq: (*zc).ldmSequences,
            pos: 0,
            posInSequence: 0,
            size: 0,
            capacity: (*zc).maxNbLdmSequences,
        };
        let result = ZSTD_ldm_generateSequences(
            addr_of_mut!((*zc).ldmState),
            &mut ldm_store,
            addr_of!((*params).ldmParams),
            src,
            srcSize,
        );
        if is_error(result) {
            return result;
        }
        ZSTD_ldm_blockCompress(&mut ldm_store, ms, store, rep, row, src, srcSize)
    } else {
        if let Some(produce) = producer {
            let window_size = (1u32 << (*cparams).windowLog) as usize;
            let nb_external = produce(
                (*params).extSeqProdState,
                (*zc).extSeqBuf,
                (*zc).extSeqBufCapacity,
                src,
                srcSize,
                ptr::null(),
                0,
                (*params).compressionLevel,
                window_size,
            );
            let nb_processed = ZSTD_postProcessSequenceProducerResult(
                (*zc).extSeqBuf,
                nb_external,
                (*zc).extSeqBufCapacity,
                srcSize,
            );
            if !is_error(nb_processed) {
                let mut pos = ZSTD_SequencePosition {
                    idx: 0,
                    posInSequence: 0,
                    posInSrc: 0,
                };
                if ZSTD_fastSequenceLengthSum((*zc).extSeqBuf, nb_processed) > srcSize {
                    return error(107);
                }
                let result = ZSTD_transferSequences_wBlockDelim(
                    zc,
                    &mut pos,
                    (*zc).extSeqBuf,
                    nb_processed,
                    src,
                    srcSize,
                    (*params).searchForExternalRepcodes,
                );
                if is_error(result) {
                    return result;
                }
                (*ms).ldmSeqStore = ptr::null();
                return BSS_COMPRESS;
            }
            if (*params).enableMatchFinderFallback == 0 {
                return nb_processed;
            }
        }

        let compressor = ZSTD_selectBlockCompressor(strategy, row, mode);
        (*ms).ldmSeqStore = ptr::null();
        compressor.unwrap_unchecked()(ms, store, rep, src, srcSize)
    };

    let last_literals = src.cast::<u8>().add(srcSize).sub(last_ll_size);
    ZSTD_storeLastLiterals(store, last_literals, last_ll_size);
    ZSTD_validateSeqStore(store, cparams);
    BSS_COMPRESS
}
