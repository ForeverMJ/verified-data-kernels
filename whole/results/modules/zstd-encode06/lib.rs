#![crate_type = "staticlib"]
#![allow(non_snake_case, non_camel_case_types)]

use std::ffi::{c_int, c_void};
use std::mem::{offset_of, size_of, MaybeUninit};
use std::ptr::{addr_of, addr_of_mut};

type U32 = u32;
type U64 = u64;
type BYTE = u8;
type FSE_CTable = U32;
type FSE_repeat = u32;
type ZSTD_strategy = u32;
type ZSTD_ParamSwitch_e = u32;
type ZSTD_buffered_policy_e = u32;
type SymbolEncodingType_e = u32;

const ZSTD_PS_ENABLE: ZSTD_ParamSwitch_e = 1;
const ZSTD_BTLAZY2: ZSTD_strategy = 6;
const ZSTD_DICT_FORCE_ATTACH: u32 = 1;
const ZSTD_DICT_FORCE_COPY: u32 = 2;
const ZSTD_CPM_ATTACH_DICT: u32 = 1;
const ZSTD_CRP_MAKE_CLEAN: u32 = 0;
const ZSTD_CRP_LEAVE_DIRTY: u32 = 1;
const ZSTD_LLT_LITERAL_LENGTH: u32 = 1;
const ZSTD_LLT_MATCH_LENGTH: u32 = 2;
const SET_COMPRESSED: SymbolEncodingType_e = 2;
const ERROR_DICTIONARY_CORRUPTED: usize = 0usize.wrapping_sub(30);
const ERROR_MAX_CODE: usize = 0usize.wrapping_sub(120);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_compressionParameters {
    windowLog: u32,
    chainLog: u32,
    hashLog: u32,
    searchLog: u32,
    minMatch: u32,
    targetLength: u32,
    strategy: ZSTD_strategy,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ZSTD_frameParameters {
    contentSizeFlag: c_int,
    checksumFlag: c_int,
    noDictIDFlag: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ZSTD_customMem {
    customAlloc: Option<unsafe extern "C" fn(*mut c_void, usize) -> *mut c_void>,
    customFree: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    opaque: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ZSTD_Sequence {
    offset: u32,
    litLength: u32,
    matchLength: u32,
    rep: u32,
}

type ZSTD_sequenceProducer_F = unsafe extern "C" fn(
    *mut c_void,
    *mut ZSTD_Sequence,
    usize,
    *const c_void,
    usize,
    *const c_void,
    usize,
    c_int,
    usize,
) -> usize;

#[repr(C)]
#[derive(Clone, Copy)]
struct ldmParams_t {
    enableLdm: ZSTD_ParamSwitch_e,
    hashLog: U32,
    bucketSizeLog: U32,
    minMatchLength: U32,
    hashRateLog: U32,
    windowLog: U32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_CCtx_params {
    format: u32,
    cParams: ZSTD_compressionParameters,
    fParams: ZSTD_frameParameters,
    compressionLevel: c_int,
    forceWindow: c_int,
    targetCBlockSize: usize,
    srcSizeHint: c_int,
    attachDictPref: u32,
    literalCompressionMode: ZSTD_ParamSwitch_e,
    nbWorkers: c_int,
    jobSize: usize,
    overlapLog: c_int,
    rsyncable: c_int,
    ldmParams: ldmParams_t,
    enableDedicatedDictSearch: c_int,
    inBufferMode: u32,
    outBufferMode: u32,
    blockDelimiters: u32,
    validateSequences: c_int,
    postBlockSplitter: ZSTD_ParamSwitch_e,
    preBlockSplitter_level: c_int,
    maxBlockSize: usize,
    useRowMatchFinder: ZSTD_ParamSwitch_e,
    deterministicRefPrefix: c_int,
    customMem: ZSTD_customMem,
    prefetchCDictTables: ZSTD_ParamSwitch_e,
    enableMatchFinderFallback: c_int,
    extSeqProdState: *mut c_void,
    extSeqProdFunc: Option<ZSTD_sequenceProducer_F>,
    searchForExternalRepcodes: ZSTD_ParamSwitch_e,
}

#[repr(C)]
struct ZSTD_cwksp {
    workspace: *mut BYTE,
    workspaceEnd: *mut BYTE,
    objectEnd: *mut BYTE,
    tableEnd: *mut BYTE,
    tableValidEnd: *mut BYTE,
    allocStart: *mut BYTE,
    initOnceStart: *mut BYTE,
    allocFailed: BYTE,
    workspaceOversizedDuration: c_int,
    phase: u32,
    isStatic: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ZSTD_window_t {
    nextSrc: *const BYTE,
    base: *const BYTE,
    dictBase: *const BYTE,
    dictLimit: U32,
    lowLimit: U32,
    nbOverflowCorrections: U32,
}

#[repr(C)]
pub struct ZSTD_MatchState_t {
    window: ZSTD_window_t,
    loadedDictEnd: U32,
    nextToUpdate: U32,
    hashLog3: U32,
    rowHashLog: U32,
    tagTable: *mut BYTE,
    hashCache: [U32; 8],
    hashSalt: U64,
    hashSaltEntropy: U32,
    hashTable: *mut U32,
    hashTable3: *mut U32,
    chainTable: *mut U32,
    forceNonContiguous: c_int,
    dedicatedDictSearch: c_int,
    opt: [MaybeUninit<u64>; 13],
    dictMatchState: *const ZSTD_MatchState_t,
    cParams: ZSTD_compressionParameters,
    ldmSeqStore: *const c_void,
    prefetchCDictTables: c_int,
    lazySkipping: c_int,
}

#[repr(C)]
struct ZSTD_hufCTables_t {
    CTable: [usize; 257],
    repeatMode: u32,
}

const OF_TABLE_WORDS: usize = 1 + (1 << 7) + 32 * 2;
const ML_TABLE_WORDS: usize = 1 + (1 << 8) + 53 * 2;
const LL_TABLE_WORDS: usize = 1 + (1 << 8) + 36 * 2;

#[repr(C)]
pub struct ZSTD_fseCTables_t {
    offcodeCTable: [FSE_CTable; OF_TABLE_WORDS],
    matchlengthCTable: [FSE_CTable; ML_TABLE_WORDS],
    litlengthCTable: [FSE_CTable; LL_TABLE_WORDS],
    offcode_repeatMode: FSE_repeat,
    matchlength_repeatMode: FSE_repeat,
    litlength_repeatMode: FSE_repeat,
}

#[repr(C)]
struct ZSTD_entropyCTables_t {
    huf: ZSTD_hufCTables_t,
    fse: ZSTD_fseCTables_t,
}

#[repr(C)]
struct ZSTD_compressedBlockState_t {
    entropy: ZSTD_entropyCTables_t,
    rep: [U32; 3],
}

#[repr(C)]
struct ZSTD_blockState_t {
    prevCBlock: *mut ZSTD_compressedBlockState_t,
    nextCBlock: *mut ZSTD_compressedBlockState_t,
    matchState: ZSTD_MatchState_t,
}

#[repr(C)]
pub struct ZSTD_CCtx {
    stage: u32,
    cParamsChanged: c_int,
    bmi2: c_int,
    requestedParams: ZSTD_CCtx_params,
    appliedParams: ZSTD_CCtx_params,
    simpleApiParams: ZSTD_CCtx_params,
    dictID: U32,
    dictContentSize: usize,
    workspace: ZSTD_cwksp,
    beforeBlockState: [MaybeUninit<u64>; (3224 - 776) / 8],
    blockState: ZSTD_blockState_t,
    afterBlockState: [MaybeUninit<u64>; (5296 - 3544) / 8],
}

#[repr(C)]
pub struct ZSTD_CDict {
    dictContent: *const c_void,
    dictContentSize: usize,
    dictContentType: u32,
    entropyWorkspace: *mut U32,
    workspace: ZSTD_cwksp,
    matchState: ZSTD_MatchState_t,
    cBlockState: ZSTD_compressedBlockState_t,
    customMem: ZSTD_customMem,
    dictID: U32,
    compressionLevel: c_int,
    useRowMatchFinder: ZSTD_ParamSwitch_e,
}

#[repr(C)]
struct SeqDef {
    offBase: U32,
    litLength: u16,
    mlBase: u16,
}

#[repr(C)]
pub struct SeqStore_t {
    sequencesStart: *mut SeqDef,
    sequences: *mut SeqDef,
    litStart: *mut BYTE,
    lit: *mut BYTE,
    llCode: *mut BYTE,
    mlCode: *mut BYTE,
    ofCode: *mut BYTE,
    maxNbSeq: usize,
    maxNbLit: usize,
    longLengthType: u32,
    longLengthPos: U32,
}

#[repr(C)]
pub struct ZSTD_symbolEncodingTypeStats_t {
    LLtype: U32,
    Offtype: U32,
    MLtype: U32,
    size: usize,
    lastCountSize: usize,
    longOffsets: c_int,
}

const _: () = {
    assert!(size_of::<ZSTD_CCtx_params>() == 224);
    assert!(offset_of!(ZSTD_CCtx_params, useRowMatchFinder) == 160);
    assert!(size_of::<ZSTD_cwksp>() == 72);
    assert!(size_of::<ZSTD_MatchState_t>() == 304);
    assert!(offset_of!(ZSTD_MatchState_t, dictMatchState) == 248);
    assert!(offset_of!(ZSTD_CCtx, workspace) == 704);
    assert!(offset_of!(ZSTD_CCtx, blockState) == 3224);
    assert!(size_of::<ZSTD_CCtx>() == 5296);
    assert!(offset_of!(ZSTD_CDict, cBlockState) == 408);
    assert!(offset_of!(ZSTD_CDict, useRowMatchFinder) == 6072);
    assert!(size_of::<ZSTD_CDict>() == 6080);
    assert!(offset_of!(ZSTD_compressedBlockState_t, rep) == 5616);
    assert!(size_of::<SeqStore_t>() == 80);
    assert!(offset_of!(ZSTD_symbolEncodingTypeStats_t, longOffsets) == 32);
    assert!(size_of::<ZSTD_symbolEncodingTypeStats_t>() == 40);
};

extern "C" {
    fn ZSTD_CDictIndicesAreTagged(cParams: *const ZSTD_compressionParameters) -> c_int;
    fn ZSTD_adjustCParams_internal(
        cParams: ZSTD_compressionParameters,
        srcSize: U64,
        dictSize: usize,
        mode: u32,
        useRowMatchFinder: ZSTD_ParamSwitch_e,
    ) -> ZSTD_compressionParameters;
    fn ZSTD_allocateChainTable(
        strategy: ZSTD_strategy,
        useRowMatchFinder: ZSTD_ParamSwitch_e,
        forDDSDict: U32,
    ) -> c_int;
    fn ZSTD_dedicatedDictSearch_revertCParams(cParams: *mut ZSTD_compressionParameters);
    fn ZSTD_resetCCtx_internal(
        cctx: *mut ZSTD_CCtx,
        params: *const ZSTD_CCtx_params,
        pledgedSrcSize: U64,
        loadedDictSize: usize,
        crp: u32,
        zbuff: ZSTD_buffered_policy_e,
    ) -> usize;
    fn ZSTD_rowMatchFinderUsed(
        strategy: ZSTD_strategy,
        mode: ZSTD_ParamSwitch_e,
    ) -> c_int;
    fn HIST_countFast_wksp(
        count: *mut u32,
        maxSymbolValuePtr: *mut u32,
        src: *const c_void,
        srcSize: usize,
        workspace: *mut c_void,
        workspaceSize: usize,
    ) -> usize;
    fn ZSTD_selectEncodingType(
        repeatMode: *mut FSE_repeat,
        count: *const u32,
        max: u32,
        mostFrequent: usize,
        nbSeq: usize,
        FSELog: u32,
        prevCTable: *const FSE_CTable,
        defaultNorm: *const i16,
        defaultNormLog: U32,
        isDefaultAllowed: u32,
        strategy: ZSTD_strategy,
    ) -> SymbolEncodingType_e;
    fn ZSTD_buildCTable(
        dst: *mut c_void,
        dstCapacity: usize,
        nextCTable: *mut FSE_CTable,
        FSELog: U32,
        encoding: SymbolEncodingType_e,
        count: *mut u32,
        max: U32,
        codeTable: *const BYTE,
        nbSeq: usize,
        defaultNorm: *const i16,
        defaultNormLog: U32,
        defaultMax: U32,
        prevCTable: *const FSE_CTable,
        prevCTableSize: usize,
        entropyWorkspace: *mut c_void,
        entropyWorkspaceSize: usize,
    ) -> usize;
}

#[inline]
fn is_error(code: usize) -> bool {
    code > ERROR_MAX_CODE
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_invalidateRepCodes(cctx: *mut ZSTD_CCtx) {
    let block = (*cctx).blockState.prevCBlock;
    addr_of_mut!((*block).rep).write([0; 3]);
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_shouldAttachDict(
    cdict: *const ZSTD_CDict,
    params: *const ZSTD_CCtx_params,
    pledgedSrcSize: U64,
) -> c_int {
    const CUTOFFS: [U64; 10] = [
        8 << 10, 8 << 10, 16 << 10, 32 << 10, 32 << 10,
        32 << 10, 32 << 10, 32 << 10, 8 << 10, 8 << 10,
    ];
    let cutoff = CUTOFFS[(*cdict).matchState.cParams.strategy as usize];
    ((*cdict).matchState.dedicatedDictSearch != 0
        || ((pledgedSrcSize <= cutoff
            || pledgedSrcSize == U64::MAX
            || (*params).attachDictPref == ZSTD_DICT_FORCE_ATTACH)
            && (*params).attachDictPref != ZSTD_DICT_FORCE_COPY
            && (*params).forceWindow == 0)) as c_int
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_checkDictionaryRepCodes(
    rep: *const U32,
    dictContentSize: usize,
) -> usize {
    for i in 0..3 {
        let offset = *rep.add(i) as usize;
        if offset == 0 || offset > dictContentSize {
            return ERROR_DICTIONARY_CORRUPTED;
        }
    }
    0
}

#[inline]
unsafe fn copy_dict_block_state(cctx: *mut ZSTD_CCtx, cdict: *const ZSTD_CDict) {
    (*cctx).dictID = (*cdict).dictID;
    (*cctx).dictContentSize = (*cdict).dictContentSize;
    std::ptr::copy_nonoverlapping(
        addr_of!((*cdict).cBlockState),
        (*cctx).blockState.prevCBlock,
        1,
    );
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_resetCCtx_byAttachingCDict(
    cctx: *mut ZSTD_CCtx,
    cdict: *const ZSTD_CDict,
    mut params: ZSTD_CCtx_params,
    pledgedSrcSize: U64,
    zbuff: ZSTD_buffered_policy_e,
) -> usize {
    let src = addr_of!((*cdict).matchState);
    let mut adjusted = (*src).cParams;
    let window_log = params.cParams.windowLog;
    if (*src).dedicatedDictSearch != 0 {
        ZSTD_dedicatedDictSearch_revertCParams(&mut adjusted);
    }
    params.cParams = ZSTD_adjustCParams_internal(
        adjusted,
        pledgedSrcSize,
        (*cdict).dictContentSize,
        ZSTD_CPM_ATTACH_DICT,
        params.useRowMatchFinder,
    );
    params.cParams.windowLog = window_log;
    params.useRowMatchFinder = (*cdict).useRowMatchFinder;
    let err = ZSTD_resetCCtx_internal(
        cctx, &params, pledgedSrcSize, 0, ZSTD_CRP_MAKE_CLEAN, zbuff,
    );
    if is_error(err) {
        return err;
    }

    let cdict_end = ((*src).window.nextSrc as usize)
        .wrapping_sub((*src).window.base as usize) as U32;
    let cdict_len = cdict_end.wrapping_sub((*src).window.dictLimit);
    if cdict_len != 0 {
        let err = ZSTD_checkDictionaryRepCodes(
            addr_of!((*cdict).cBlockState.rep).cast(),
            cdict_len as usize,
        );
        if is_error(err) {
            return err;
        }
        let dst = addr_of_mut!((*cctx).blockState.matchState);
        (*dst).dictMatchState = src;
        let window = addr_of_mut!((*dst).window);
        if (*window).dictLimit < cdict_end {
            (*window).nextSrc = (*window).base.wrapping_add(cdict_end as usize);
            (*window).lowLimit = cdict_end;
            (*window).dictLimit = cdict_end;
        }
        (*dst).loadedDictEnd = (*window).dictLimit;
    }

    copy_dict_block_state(cctx, cdict);
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_copyCDictTableIntoCCtx(
    dst: *mut U32,
    src: *const U32,
    tableSize: usize,
    cParams: *const ZSTD_compressionParameters,
) {
    if ZSTD_CDictIndicesAreTagged(cParams) != 0 {
        for i in 0..tableSize {
            *dst.add(i) = *src.add(i) >> 8;
        }
    } else if tableSize != 0 {
        std::ptr::copy_nonoverlapping(src, dst, tableSize);
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_resetCCtx_byCopyingCDict(
    cctx: *mut ZSTD_CCtx,
    cdict: *const ZSTD_CDict,
    mut params: ZSTD_CCtx_params,
    pledgedSrcSize: U64,
    zbuff: ZSTD_buffered_policy_e,
) -> usize {
    let src = addr_of!((*cdict).matchState);
    let cdict_params = addr_of!((*src).cParams);
    let window_log = params.cParams.windowLog;
    let row_mode = (*cdict).useRowMatchFinder;
    params.cParams = *cdict_params;
    params.cParams.windowLog = window_log;
    params.useRowMatchFinder = row_mode;
    let err = ZSTD_resetCCtx_internal(
        cctx, &params, pledgedSrcSize, 0, ZSTD_CRP_LEAVE_DIRTY, zbuff,
    );
    if is_error(err) {
        return err;
    }

    let workspace = addr_of_mut!((*cctx).workspace);
    (*workspace).tableValidEnd = (*workspace).objectEnd;
    let dst = addr_of_mut!((*cctx).blockState.matchState);
    let chain_size = if ZSTD_allocateChainTable((*cdict_params).strategy, row_mode, 0) != 0 {
        1usize << (*cdict_params).chainLog
    } else {
        0
    };
    let hash_size = 1usize << (*cdict_params).hashLog;
    ZSTD_copyCDictTableIntoCCtx((*dst).hashTable, (*src).hashTable, hash_size, cdict_params);
    if ZSTD_allocateChainTable(
        (*cctx).appliedParams.cParams.strategy,
        (*cctx).appliedParams.useRowMatchFinder,
        0,
    ) != 0
    {
        ZSTD_copyCDictTableIntoCCtx(
            (*dst).chainTable, (*src).chainTable, chain_size, cdict_params,
        );
    }
    if ZSTD_rowMatchFinderUsed((*cdict_params).strategy, row_mode) != 0 {
        std::ptr::copy_nonoverlapping((*src).tagTable, (*dst).tagTable, hash_size);
        (*dst).hashSalt = (*src).hashSalt;
    }

    let hash_log3 = (*dst).hashLog3;
    if hash_log3 != 0 {
        std::ptr::write_bytes((*dst).hashTable3, 0, 1usize << hash_log3);
    }
    if (*workspace).tableValidEnd.addr() < (*workspace).tableEnd.addr() {
        (*workspace).tableValidEnd = (*workspace).tableEnd;
    }

    (*dst).window = (*src).window;
    (*dst).nextToUpdate = (*src).nextToUpdate;
    (*dst).loadedDictEnd = (*src).loadedDictEnd;
    copy_dict_block_state(cctx, cdict);
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_resetCCtx_usingCDict(
    cctx: *mut ZSTD_CCtx,
    cdict: *const ZSTD_CDict,
    params: *const ZSTD_CCtx_params,
    pledgedSrcSize: U64,
    zbuff: ZSTD_buffered_policy_e,
) -> usize {
    let err = if ZSTD_shouldAttachDict(cdict, params, pledgedSrcSize) != 0 {
        ZSTD_resetCCtx_byAttachingCDict(cctx, cdict, *params, pledgedSrcSize, zbuff)
    } else {
        ZSTD_resetCCtx_byCopyingCDict(cctx, cdict, *params, pledgedSrcSize, zbuff)
    };
    if is_error(err) {
        return err;
    }
    (*cctx).blockState.matchState.forceNonContiguous = (*params).deterministicRefPrefix;
    0
}

#[inline(always)]
unsafe fn reduce_table<const PRESERVE_MARK: bool>(table: *mut U32, size: U32, reducer: U32) {
    let rows = size as c_int / 16;
    let threshold = reducer.wrapping_add(2);
    for row in 0..rows {
        let base = table.add(row as usize * 16);
        for col in 0..16 {
            let cell = base.add(col);
            let value = *cell;
            *cell = if PRESERVE_MARK && value == 1 {
                1
            } else if value < threshold {
                0
            } else {
                value.wrapping_sub(reducer)
            };
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_reduceTable_internal(
    table: *mut U32,
    size: U32,
    reducerValue: U32,
    preserveMark: c_int,
) {
    if preserveMark != 0 {
        reduce_table::<true>(table, size, reducerValue);
    } else {
        reduce_table::<false>(table, size, reducerValue);
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_reduceTable(table: *mut U32, size: U32, reducerValue: U32) {
    reduce_table::<false>(table, size, reducerValue);
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_reduceTable_btlazy2(
    table: *mut U32,
    size: U32,
    reducerValue: U32,
) {
    reduce_table::<true>(table, size, reducerValue);
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_reduceIndex(
    ms: *mut ZSTD_MatchState_t,
    params: *const ZSTD_CCtx_params,
    reducerValue: U32,
) {
    ZSTD_reduceTable((*ms).hashTable, 1u32 << (*params).cParams.hashLog, reducerValue);
    let strategy = (*params).cParams.strategy;
    if ZSTD_allocateChainTable(
        strategy,
        (*params).useRowMatchFinder,
        (*ms).dedicatedDictSearch as U32,
    ) != 0
    {
        let chain_size = 1u32 << (*params).cParams.chainLog;
        if strategy == ZSTD_BTLAZY2 {
            ZSTD_reduceTable_btlazy2((*ms).chainTable, chain_size, reducerValue);
        } else {
            ZSTD_reduceTable((*ms).chainTable, chain_size, reducerValue);
        }
    }
    if (*ms).hashLog3 != 0 {
        ZSTD_reduceTable((*ms).hashTable3, 1u32 << (*ms).hashLog3, reducerValue);
    }
}

#[inline]
fn highbit32(value: U32) -> U32 {
    31u32.wrapping_sub(value.leading_zeros())
}

const LL_CODE: [BYTE; 64] = [
     0,  1,  2,  3,  4,  5,  6,  7,  8,  9, 10, 11, 12, 13, 14, 15,
    16, 16, 17, 17, 18, 18, 19, 19, 20, 20, 20, 20, 21, 21, 21, 21,
    22, 22, 22, 22, 22, 22, 22, 22, 23, 23, 23, 23, 23, 23, 23, 23,
    24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24,
];

const ML_CODE: [BYTE; 128] = [
     0,  1,  2,  3,  4,  5,  6,  7,  8,  9, 10, 11, 12, 13, 14, 15,
    16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
    32, 32, 33, 33, 34, 34, 35, 35, 36, 36, 36, 36, 37, 37, 37, 37,
    38, 38, 38, 38, 38, 38, 38, 38, 39, 39, 39, 39, 39, 39, 39, 39,
    40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40,
    41, 41, 41, 41, 41, 41, 41, 41, 41, 41, 41, 41, 41, 41, 41, 41,
    42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42,
    42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42, 42,
];

#[no_mangle]
pub unsafe extern "C" fn ZSTD_seqToCodes(seqStorePtr: *const SeqStore_t) -> c_int {
    let sequences = (*seqStorePtr).sequencesStart;
    let count = (((*seqStorePtr).sequences as usize).wrapping_sub(sequences as usize)
        / size_of::<SeqDef>()) as U32;
    let ll_code = (*seqStorePtr).llCode;
    let of_code = (*seqStorePtr).ofCode;
    let ml_code = (*seqStorePtr).mlCode;
    for i in 0..count as usize {
        let seq = sequences.add(i);
        let llv = (*seq).litLength as usize;
        let ofv = highbit32((*seq).offBase) as BYTE;
        let mlv = (*seq).mlBase as usize;
        *ll_code.add(i) = if llv < LL_CODE.len() {
            LL_CODE[llv]
        } else {
            (highbit32(llv as U32) + 19) as BYTE
        };
        *of_code.add(i) = ofv;
        *ml_code.add(i) = if mlv < ML_CODE.len() {
            ML_CODE[mlv]
        } else {
            (highbit32(mlv as U32) + 36) as BYTE
        };
    }
    match (*seqStorePtr).longLengthType {
        ZSTD_LLT_LITERAL_LENGTH => *ll_code.add((*seqStorePtr).longLengthPos as usize) = 35,
        ZSTD_LLT_MATCH_LENGTH => *ml_code.add((*seqStorePtr).longLengthPos as usize) = 52,
        _ => {}
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_useTargetCBlockSize(cctxParams: *const ZSTD_CCtx_params) -> c_int {
    ((*cctxParams).targetCBlockSize != 0) as c_int
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_blockSplitterEnabled(cctxParams: *mut ZSTD_CCtx_params) -> c_int {
    ((*cctxParams).postBlockSplitter == ZSTD_PS_ENABLE) as c_int
}

static LL_DEFAULT_NORM: [i16; 36] = [
    4, 3, 2, 2, 2, 2, 2, 2,
    2, 2, 2, 2, 2, 1, 1, 1,
    2, 2, 2, 2, 2, 2, 2, 2,
    2, 3, 2, 1, 1, 1, 1, 1,
    -1, -1, -1, -1,
];

static OF_DEFAULT_NORM: [i16; 29] = [
    1, 1, 1, 1, 1, 1, 2, 2,
    2, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 1, 1, 1, 1,
    -1, -1, -1, -1, -1,
];

static ML_DEFAULT_NORM: [i16; 53] = [
    1, 4, 3, 2, 2, 2, 2, 2,
    2, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 1, 1, -1, -1,
    -1, -1, -1, -1, -1,
];

#[no_mangle]
pub unsafe extern "C" fn ZSTD_buildSequencesStatistics(
    seqStorePtr: *const SeqStore_t,
    nbSeq: usize,
    prevEntropy: *const ZSTD_fseCTables_t,
    nextEntropy: *mut ZSTD_fseCTables_t,
    dst: *mut BYTE,
    dstEnd: *const BYTE,
    strategy: ZSTD_strategy,
    countWorkspace: *mut u32,
    entropyWorkspace: *mut c_void,
    entropyWkspSize: usize,
) -> ZSTD_symbolEncodingTypeStats_t {
    let ll_code = (*seqStorePtr).llCode;
    let of_code = (*seqStorePtr).ofCode;
    let ml_code = (*seqStorePtr).mlCode;
    let mut stats = ZSTD_symbolEncodingTypeStats_t {
        LLtype: 0,
        Offtype: 0,
        MLtype: 0,
        size: 0,
        lastCountSize: 0,
        longOffsets: ZSTD_seqToCodes(seqStorePtr),
    };
    let mut op = dst;

    macro_rules! build_table {
        ($kind:ident, $table:ident, $repeat:ident, $code:ident,
         $max:expr, $log:expr, $norm:ident, $norm_log:expr, $default_allowed:expr) => {{
            let mut max = $max;
            let most_frequent = HIST_countFast_wksp(
                countWorkspace, &mut max, $code.cast(), nbSeq,
                entropyWorkspace, entropyWkspSize,
            );
            let default_max = ($norm.len() - 1) as U32;
            let default_allowed = ($default_allowed || max <= default_max) as u32;
            let next_repeat = addr_of_mut!((*nextEntropy).$repeat);
            *next_repeat = (*prevEntropy).$repeat;
            let prev_table = addr_of!((*prevEntropy).$table);
            let next_table = addr_of_mut!((*nextEntropy).$table);
            stats.$kind = ZSTD_selectEncodingType(
                next_repeat, countWorkspace, max, most_frequent, nbSeq, $log,
                prev_table.cast(), $norm.as_ptr(), $norm_log, default_allowed, strategy,
            );
            let count_size = ZSTD_buildCTable(
                op.cast(), (dstEnd as usize).wrapping_sub(op as usize),
                next_table.cast(), $log, stats.$kind, countWorkspace, max,
                $code, nbSeq, $norm.as_ptr(), $norm_log, default_max,
                prev_table.cast(), size_of_val_type(prev_table),
                entropyWorkspace, entropyWkspSize,
            );
            if is_error(count_size) {
                stats.size = count_size;
                return stats;
            }
            if stats.$kind == SET_COMPRESSED {
                stats.lastCountSize = count_size;
            }
            op = op.wrapping_add(count_size);
        }};
    }

    build_table!(LLtype, litlengthCTable, litlength_repeatMode, ll_code,
                 35, 9, LL_DEFAULT_NORM, 6, true);
    build_table!(Offtype, offcodeCTable, offcode_repeatMode, of_code,
                 31, 8, OF_DEFAULT_NORM, 5, false);
    build_table!(MLtype, matchlengthCTable, matchlength_repeatMode, ml_code,
                 52, 9, ML_DEFAULT_NORM, 6, true);
    stats.size = (op as usize).wrapping_sub(dst as usize);
    stats
}

#[inline]
const fn size_of_val_type<T>(_: *const T) -> usize {
    size_of::<T>()
}
