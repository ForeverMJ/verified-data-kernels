#![crate_type = "staticlib"]
#![allow(non_camel_case_types, non_snake_case)]

use std::ffi::{c_int, c_uint, c_void};
use std::mem::{offset_of, size_of, MaybeUninit};
use std::ptr::{addr_of, addr_of_mut, read_unaligned, write_bytes, write_unaligned};

type Opaque<const N: usize> = [MaybeUninit<u8>; N];

const STAGE_CREATED: c_uint = 0;
const STAGE_INIT: c_uint = 1;
const STAGE_ONGOING: c_uint = 2;
const PS_ENABLE: c_uint = 1;
const FILL_FOR_CDICT: c_uint = 1;

const REPEAT_NONE: c_uint = 0;
const REPEAT_CHECK: c_uint = 1;
const REPEAT_VALID: c_uint = 2;

const ERROR_DICTIONARY_CORRUPTED: usize = error(30);
const ERROR_PARAMETER_OUT_OF_BOUND: usize = error(42);
const ERROR_STAGE_WRONG: usize = error(60);
const ERROR_DST_SIZE_TOO_SMALL: usize = error(70);
const ERROR_SRC_SIZE_WRONG: usize = error(72);

const MAX_WINDOW_INDEX: u32 = 3500 << 20;
const BLOCK_SIZE_MAX: u32 = 128 << 10;
const ENTROPY_WORKSPACE_SIZE: usize = (8 << 10) + 512;

#[inline]
const fn error(code: usize) -> usize {
    0usize.wrapping_sub(code)
}

#[inline]
fn is_error(value: usize) -> bool {
    value > error(120)
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_compressionParameters {
    windowLog: c_uint,
    chainLog: c_uint,
    hashLog: c_uint,
    searchLog: c_uint,
    minMatch: c_uint,
    targetLength: c_uint,
    strategy: c_uint,
}

#[repr(C)]
struct ZSTD_frameParameters {
    contentSizeFlag: c_int,
    checksumFlag: c_int,
    noDictIDFlag: c_int,
}

#[repr(C)]
struct ZSTD_customMem {
    customAlloc: Option<unsafe extern "C" fn(*mut c_void, usize) -> *mut c_void>,
    customFree: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    opaque: *mut c_void,
}

#[repr(C)]
struct ZSTD_Sequence {
    offset: c_uint,
    litLength: c_uint,
    matchLength: c_uint,
    rep: c_uint,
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
pub struct ldmParams_t {
    enableLdm: c_uint,
    hashLog: u32,
    bucketSizeLog: u32,
    minMatchLength: u32,
    hashRateLog: u32,
    windowLog: u32,
}

#[repr(C)]
pub struct ZSTD_CCtx_params {
    format: c_uint,
    cParams: ZSTD_compressionParameters,
    fParams: ZSTD_frameParameters,
    compressionLevel: c_int,
    forceWindow: c_int,
    targetCBlockSize: usize,
    srcSizeHint: c_int,
    attachDictPref: c_uint,
    literalCompressionMode: c_uint,
    nbWorkers: c_int,
    jobSize: usize,
    overlapLog: c_int,
    rsyncable: c_int,
    ldmParams: ldmParams_t,
    enableDedicatedDictSearch: c_int,
    inBufferMode: c_uint,
    outBufferMode: c_uint,
    blockDelimiters: c_uint,
    validateSequences: c_int,
    postBlockSplitter: c_uint,
    preBlockSplitter_level: c_int,
    maxBlockSize: usize,
    useRowMatchFinder: c_uint,
    deterministicRefPrefix: c_int,
    customMem: ZSTD_customMem,
    prefetchCDictTables: c_uint,
    enableMatchFinderFallback: c_int,
    extSeqProdState: *mut c_void,
    extSeqProdFunc: Option<ZSTD_sequenceProducer_F>,
    searchForExternalRepcodes: c_uint,
}

#[repr(C)]
pub struct ZSTD_cwksp {
    workspace: *mut c_void,
    workspaceEnd: *mut c_void,
    objectEnd: *mut c_void,
    tableEnd: *mut c_void,
    tableValidEnd: *mut c_void,
    allocStart: *mut c_void,
    initOnceStart: *mut c_void,
    allocFailed: u8,
    workspaceOversizedDuration: c_int,
    phase: c_uint,
    isStatic: c_uint,
}

#[repr(C)]
pub struct rawSeq {
    offset: u32,
    litLength: u32,
    matchLength: u32,
}

#[repr(C)]
struct RawSeqStore_t {
    seq: *mut rawSeq,
    pos: usize,
    posInSequence: usize,
    size: usize,
    capacity: usize,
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
struct ZSTD_hufCTables_t {
    CTable: [usize; 257],
    repeatMode: c_uint,
}

#[repr(C)]
struct ZSTD_fseCTables_t {
    offcodeCTable: [c_uint; 193],
    matchlengthCTable: [c_uint; 363],
    litlengthCTable: [c_uint; 329],
    offcode_repeatMode: c_uint,
    matchlength_repeatMode: c_uint,
    litlength_repeatMode: c_uint,
}

#[repr(C)]
struct ZSTD_entropyCTables_t {
    huf: ZSTD_hufCTables_t,
    fse: ZSTD_fseCTables_t,
}

#[repr(C)]
pub struct ZSTD_compressedBlockState_t {
    entropy: ZSTD_entropyCTables_t,
    rep: [u32; 3],
}

#[repr(C)]
pub struct ZSTD_MatchState_t {
    window: ZSTD_window_t,
    loadedDictEnd: u32,
    nextToUpdate: u32,
    hashLog3: u32,
    rowHashLog: u32,
    tagTable: *mut u8,
    hashCache: [u32; 8],
    hashSalt: u64,
    hashSaltEntropy: u32,
    hashTable: *mut u32,
    hashTable3: *mut u32,
    chainTable: *mut u32,
    forceNonContiguous: c_int,
    dedicatedDictSearch: c_int,
    opt: Opaque<104>,
    dictMatchState: *const ZSTD_MatchState_t,
    cParams: ZSTD_compressionParameters,
    ldmSeqStore: *const RawSeqStore_t,
    prefetchCDictTables: c_int,
    lazySkipping: c_int,
}

#[repr(C)]
struct ZSTD_blockState_t {
    prevCBlock: *mut ZSTD_compressedBlockState_t,
    nextCBlock: *mut ZSTD_compressedBlockState_t,
    matchState: ZSTD_MatchState_t,
}

#[repr(C)]
struct ldmEntry_t {
    offset: u32,
    checksum: u32,
}

#[repr(C)]
struct ldmMatchCandidate_t {
    split: *const u8,
    hash: u32,
    checksum: u32,
    bucket: *mut ldmEntry_t,
}

#[repr(C)]
pub struct ldmState_t {
    window: ZSTD_window_t,
    hashTable: *mut ldmEntry_t,
    loadedDictEnd: u32,
    bucketOffsets: *mut u8,
    splitIndices: [usize; 64],
    matchCandidates: [ldmMatchCandidate_t; 64],
}

#[repr(C)]
pub struct ZSTD_CCtx {
    stage: c_uint,
    cParamsChanged: c_int,
    bmi2: c_int,
    requestedParams: ZSTD_CCtx_params,
    appliedParams: ZSTD_CCtx_params,
    simpleApiParams: ZSTD_CCtx_params,
    dictID: u32,
    dictContentSize: usize,
    workspace: ZSTD_cwksp,
    blockSizeMax: usize,
    pledgedSrcSizePlusOne: u64,
    consumedSrcSize: u64,
    producedCSize: u64,
    beforeLdmState: Opaque<248>,
    ldmState: ldmState_t,
    ldmSequences: *mut rawSeq,
    maxNbLdmSequences: usize,
    externSeqStore: RawSeqStore_t,
    blockState: ZSTD_blockState_t,
    tail: Opaque<1752>,
}

#[repr(C)]
struct HUF_CTableHeader {
    tableLog: u8,
    maxSymbolValue: u8,
    unused: [u8; 6],
}

const _: () = {
    assert!(size_of::<ZSTD_CCtx_params>() == 224);
    assert!(offset_of!(ZSTD_CCtx_params, ldmParams) == 96);
    assert!(offset_of!(ZSTD_CCtx_params, maxBlockSize) == 152);
    assert!(size_of::<ZSTD_cwksp>() == 72);
    assert!(size_of::<ZSTD_window_t>() == 40);
    assert!(size_of::<ldmState_t>() == 2112);
    assert!(size_of::<ZSTD_MatchState_t>() == 304);
    assert!(offset_of!(ZSTD_MatchState_t, tagTable) == 56);
    assert!(offset_of!(ZSTD_MatchState_t, cParams) == 256);
    assert!(offset_of!(ZSTD_CCtx, appliedParams) == 240);
    assert!(offset_of!(ZSTD_CCtx, dictID) == 688);
    assert!(offset_of!(ZSTD_CCtx, workspace) == 704);
    assert!(offset_of!(ZSTD_CCtx, pledgedSrcSizePlusOne) == 784);
    assert!(offset_of!(ZSTD_CCtx, ldmState) == 1056);
    assert!(offset_of!(ZSTD_CCtx, externSeqStore) == 3184);
    assert!(offset_of!(ZSTD_CCtx, blockState) == 3224);
    assert!(size_of::<ZSTD_CCtx>() == 5296);
    assert!(offset_of!(ZSTD_entropyCTables_t, fse) == 2064);
    assert!(offset_of!(ZSTD_compressedBlockState_t, rep) == 5616);
    assert!(size_of::<ZSTD_compressedBlockState_t>() == 5632);
};

extern "C" {
    fn memcpy(dst: *mut c_void, src: *const c_void, size: usize) -> *mut c_void;

    fn FSE_readNCount(
        normalizedCounter: *mut i16,
        maxSymbolValuePtr: *mut c_uint,
        tableLogPtr: *mut c_uint,
        rBuffer: *const c_void,
        rBuffSize: usize,
    ) -> usize;
    fn FSE_buildCTable_wksp(
        ct: *mut c_uint,
        normalizedCounter: *const i16,
        maxSymbolValue: c_uint,
        tableLog: c_uint,
        workSpace: *mut c_void,
        wkspSize: usize,
    ) -> usize;
    fn HUF_readCTable(
        CTable: *mut usize,
        maxSymbolValuePtr: *mut c_uint,
        src: *const c_void,
        srcSize: usize,
        hasZeroWeights: *mut c_uint,
    ) -> usize;
    fn HUF_readCTableHeader(ctable: *const usize) -> HUF_CTableHeader;

    fn ZSTD_CDictIndicesAreTagged(cParams: *const ZSTD_compressionParameters) -> c_int;
    fn ZSTD_assertEqualCParams(
        cParams1: ZSTD_compressionParameters,
        cParams2: ZSTD_compressionParameters,
    );
    fn ZSTD_checkDictionaryRepCodes(rep: *const u32, dictContentSize: usize) -> usize;

    fn ZSTD_compressBlock_internal(
        cctx: *mut ZSTD_CCtx,
        dst: *mut c_void,
        dstCapacity: usize,
        src: *const c_void,
        srcSize: usize,
        frame: u32,
    ) -> usize;
    fn ZSTD_compress_frameChunk(
        cctx: *mut ZSTD_CCtx,
        dst: *mut c_void,
        dstCapacity: usize,
        src: *const c_void,
        srcSize: usize,
        lastFrameChunk: u32,
    ) -> usize;
    fn ZSTD_writeFrameHeader(
        dst: *mut c_void,
        dstCapacity: usize,
        params: *const ZSTD_CCtx_params,
        pledgedSrcSize: u64,
        dictID: u32,
    ) -> usize;
    fn ZSTD_overflowCorrectIfNeeded(
        ms: *mut ZSTD_MatchState_t,
        ws: *mut ZSTD_cwksp,
        params: *const ZSTD_CCtx_params,
        ip: *const c_void,
        iend: *const c_void,
    );

    fn ZSTD_fillHashTable(
        ms: *mut ZSTD_MatchState_t,
        end: *const c_void,
        dtlm: c_uint,
        tfp: c_uint,
    );
    fn ZSTD_fillDoubleHashTable(
        ms: *mut ZSTD_MatchState_t,
        end: *const c_void,
        dtlm: c_uint,
        tfp: c_uint,
    );
    fn ZSTD_dedicatedDictSearch_lazy_loadDictionary(ms: *mut ZSTD_MatchState_t, ip: *const u8);
    fn ZSTD_insertAndFindFirstIndex(ms: *mut ZSTD_MatchState_t, ip: *const u8) -> u32;
    fn ZSTD_row_update(ms: *mut ZSTD_MatchState_t, ip: *const u8);
    fn ZSTD_updateTree(ms: *mut ZSTD_MatchState_t, ip: *const u8, iend: *const u8);
    fn ZSTD_ldm_fillHashTable(
        state: *mut ldmState_t,
        ip: *const u8,
        iend: *const u8,
        params: *const ldmParams_t,
    );
}

#[inline]
fn wrapped_byte_diff(lhs: *const u8, rhs: *const u8) -> usize {
    lhs.addr().wrapping_sub(rhs.addr())
}

#[inline]
unsafe fn window_update(
    window: *mut ZSTD_window_t,
    ip: *const u8,
    size: usize,
    force_non_contiguous: c_int,
) -> bool {
    if size == 0 {
        return true;
    }

    let contiguous = ip == (*window).nextSrc && force_non_contiguous == 0;
    if !contiguous {
        let distance = wrapped_byte_diff((*window).nextSrc, (*window).base);
        (*window).lowLimit = (*window).dictLimit;
        (*window).dictLimit = distance as u32;
        (*window).dictBase = (*window).base;
        (*window).base = ip.wrapping_sub(distance);

        if (*window).dictLimit.wrapping_sub((*window).lowLimit) < 8 {
            (*window).lowLimit = (*window).dictLimit;
        }
    }

    let end = ip.wrapping_add(size);
    (*window).nextSrc = end;

    let dict_base = (*window).dictBase;
    let dict_limit = (*window).dictLimit;
    let low_limit = (*window).lowLimit;
    if end.addr() > dict_base.wrapping_add(low_limit as usize).addr()
        && ip.addr() < dict_base.wrapping_add(dict_limit as usize).addr()
    {
        let high_input_index = wrapped_byte_diff(end, dict_base);
        (*window).lowLimit = high_input_index.min(dict_limit as usize) as u32;
    }

    contiguous
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_writeSkippableFrame(
    dst: *mut c_void,
    dstCapacity: usize,
    src: *const c_void,
    srcSize: usize,
    magicVariant: c_uint,
) -> usize {
    let frame_size = srcSize.wrapping_add(8);
    if dstCapacity < frame_size {
        return ERROR_DST_SIZE_TOO_SMALL;
    }
    if srcSize > u32::MAX as usize {
        return ERROR_SRC_SIZE_WRONG;
    }
    if magicVariant > 15 {
        return ERROR_PARAMETER_OUT_OF_BOUND;
    }

    let op = dst.cast::<u8>();
    write_unaligned(op.cast::<u32>(), (0x184D_2A50 + magicVariant).to_le());
    write_unaligned(op.add(4).cast::<u32>(), (srcSize as u32).to_le());
    if srcSize != 0 {
        memcpy(op.add(8).cast(), src, srcSize);
    }
    frame_size
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_writeLastEmptyBlock(dst: *mut c_void, dstCapacity: usize) -> usize {
    if dstCapacity < 3 {
        return ERROR_DST_SIZE_TOO_SMALL;
    }
    let op = dst.cast::<u8>();
    write_unaligned(op.cast::<u16>(), 1u16.to_le());
    op.add(2).write(0);
    3
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_referenceExternalSequences(
    cctx: *mut ZSTD_CCtx,
    seq: *mut rawSeq,
    nbSeq: usize,
) {
    addr_of_mut!((*cctx).externSeqStore).write(RawSeqStore_t {
        seq,
        pos: 0,
        posInSequence: 0,
        size: nbSeq,
        capacity: nbSeq,
    });
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressContinue_internal(
    cctx: *mut ZSTD_CCtx,
    mut dst: *mut c_void,
    mut dstCapacity: usize,
    src: *const c_void,
    srcSize: usize,
    frame: u32,
    lastFrameChunk: u32,
) -> usize {
    let stage = (*cctx).stage;
    if stage == STAGE_CREATED {
        return ERROR_STAGE_WRONG;
    }

    let params = addr_of!((*cctx).appliedParams);
    let mut header_size = 0;
    if frame != 0 && stage == STAGE_INIT {
        header_size = ZSTD_writeFrameHeader(
            dst,
            dstCapacity,
            params,
            (*cctx).pledgedSrcSizePlusOne.wrapping_sub(1),
            (*cctx).dictID,
        );
        if is_error(header_size) {
            return header_size;
        }
        dstCapacity = dstCapacity.wrapping_sub(header_size);
        dst = dst.cast::<u8>().wrapping_add(header_size).cast();
        (*cctx).stage = STAGE_ONGOING;
    }

    if srcSize == 0 {
        return header_size;
    }

    let ms = addr_of_mut!((*cctx).blockState.matchState);
    let ip = src.cast::<u8>();
    if !window_update(
        addr_of_mut!((*ms).window),
        ip,
        srcSize,
        (*ms).forceNonContiguous,
    ) {
        (*ms).forceNonContiguous = 0;
        (*ms).nextToUpdate = (*ms).window.dictLimit;
    }
    if (*params).ldmParams.enableLdm == PS_ENABLE {
        window_update(addr_of_mut!((*cctx).ldmState.window), ip, srcSize, 0);
    }

    let compressed_size = if frame != 0 {
        ZSTD_compress_frameChunk(cctx, dst, dstCapacity, src, srcSize, lastFrameChunk)
    } else {
        ZSTD_overflowCorrectIfNeeded(
            ms,
            addr_of_mut!((*cctx).workspace),
            params,
            src,
            ip.wrapping_add(srcSize).cast(),
        );
        ZSTD_compressBlock_internal(cctx, dst, dstCapacity, src, srcSize, 0)
    };
    if is_error(compressed_size) {
        return compressed_size;
    }

    let total = compressed_size.wrapping_add(header_size);
    let consumed = (*cctx).consumedSrcSize.wrapping_add(srcSize as u64);
    (*cctx).consumedSrcSize = consumed;
    (*cctx).producedCSize = (*cctx).producedCSize.wrapping_add(total as u64);

    let pledged = (*cctx).pledgedSrcSizePlusOne;
    if pledged != 0 && consumed.wrapping_add(1) > pledged {
        return ERROR_SRC_SIZE_WRONG;
    }

    total
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressContinue_public(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    dstCapacity: usize,
    src: *const c_void,
    srcSize: usize,
) -> usize {
    ZSTD_compressContinue_internal(cctx, dst, dstCapacity, src, srcSize, 1, 0)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressContinue(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    dstCapacity: usize,
    src: *const c_void,
    srcSize: usize,
) -> usize {
    ZSTD_compressContinue_public(cctx, dst, dstCapacity, src, srcSize)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_getBlockSize_deprecated(cctx: *const ZSTD_CCtx) -> usize {
    let params = addr_of!((*cctx).appliedParams);
    let window_size = 1usize.wrapping_shl((*params).cParams.windowLog);
    (*params).maxBlockSize.min(window_size)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_getBlockSize(cctx: *const ZSTD_CCtx) -> usize {
    ZSTD_getBlockSize_deprecated(cctx)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressBlock_deprecated(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    dstCapacity: usize,
    src: *const c_void,
    srcSize: usize,
) -> usize {
    if srcSize > ZSTD_getBlockSize_deprecated(cctx) {
        return ERROR_SRC_SIZE_WRONG;
    }
    ZSTD_compressContinue_internal(cctx, dst, dstCapacity, src, srcSize, 0, 0)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressBlock(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    dstCapacity: usize,
    src: *const c_void,
    srcSize: usize,
) -> usize {
    ZSTD_compressBlock_deprecated(cctx, dst, dstCapacity, src, srcSize)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_loadDictionaryContent(
    ms: *mut ZSTD_MatchState_t,
    ls: *mut ldmState_t,
    ws: *mut ZSTD_cwksp,
    params: *const ZSTD_CCtx_params,
    src: *const c_void,
    mut srcSize: usize,
    dtlm: c_uint,
    tfp: c_uint,
) -> usize {
    let mut ip = src.cast::<u8>();
    let iend = ip.wrapping_add(srcSize);
    let ldm = addr_of!((*params).ldmParams);
    let load_ldm_dict = (*ldm).enableLdm == PS_ENABLE && !ls.is_null();

    let cparams = addr_of!((*params).cParams);
    ZSTD_assertEqualCParams(*cparams, (*ms).cParams);

    let mut max_dict_size = MAX_WINDOW_INDEX - 2;
    if ZSTD_CDictIndicesAreTagged(cparams) != 0 && tfp == FILL_FOR_CDICT {
        max_dict_size = max_dict_size.min((1u32 << 24) - 2);
    }
    if srcSize > max_dict_size as usize {
        srcSize = max_dict_size as usize;
        ip = iend.wrapping_sub(srcSize);
    }

    window_update(addr_of_mut!((*ms).window), ip, srcSize, 0);
    let force_window = (*params).forceWindow != 0;
    if load_ldm_dict {
        window_update(addr_of_mut!((*ls).window), ip, srcSize, 0);
        (*ls).loadedDictEnd = if force_window {
            0
        } else {
            wrapped_byte_diff(iend, (*ls).window.base) as u32
        };
        ZSTD_ldm_fillHashTable(ls, ip, iend, ldm);
    }

    let max_dict_log = (*cparams)
        .hashLog
        .wrapping_add(3)
        .max((*cparams).chainLog.wrapping_add(1))
        .min(31);
    let match_dict_size = (1u32 << max_dict_log) as usize;
    if srcSize > match_dict_size {
        srcSize = match_dict_size;
        ip = iend.wrapping_sub(srcSize);
    }

    (*ms).nextToUpdate = wrapped_byte_diff(ip, (*ms).window.base) as u32;
    (*ms).loadedDictEnd = if force_window {
        0
    } else {
        wrapped_byte_diff(iend, (*ms).window.base) as u32
    };
    (*ms).forceNonContiguous = (*params).deterministicRefPrefix;

    if srcSize <= 8 {
        return 0;
    }

    ZSTD_overflowCorrectIfNeeded(ms, ws, params, ip.cast(), iend.cast());

    match (*cparams).strategy {
        1 => ZSTD_fillHashTable(ms, iend.cast(), dtlm, tfp),
        2 => ZSTD_fillDoubleHashTable(ms, iend.cast(), dtlm, tfp),
        3..=5 => {
            let limit = iend.wrapping_sub(8);
            if (*ms).dedicatedDictSearch != 0 {
                ZSTD_dedicatedDictSearch_lazy_loadDictionary(ms, limit);
            } else if (*params).useRowMatchFinder == PS_ENABLE {
                let tag_table_size = 1usize.wrapping_shl((*cparams).hashLog);
                write_bytes((*ms).tagTable, 0, tag_table_size);
                ZSTD_row_update(ms, limit);
            } else {
                ZSTD_insertAndFindFirstIndex(ms, limit);
            }
        }
        6..=9 => ZSTD_updateTree(ms, iend.wrapping_sub(8), iend),
        _ => {}
    }

    (*ms).nextToUpdate = wrapped_byte_diff(iend, (*ms).window.base) as u32;
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_dictNCountRepeat(
    normalizedCounter: *mut i16,
    dictMaxSymbolValue: c_uint,
    maxSymbolValue: c_uint,
) -> c_uint {
    if dictMaxSymbolValue < maxSymbolValue {
        return REPEAT_CHECK;
    }

    for symbol in 0..=maxSymbolValue as usize {
        if normalizedCounter.add(symbol).read() == 0 {
            return REPEAT_CHECK;
        }
    }
    REPEAT_VALID
}

#[inline]
unsafe fn read_dictionary_fse<const N: usize>(
    table: *mut c_uint,
    counts: &mut [i16; N],
    max_log: c_uint,
    workspace: *mut c_void,
    dict: *const u8,
    dict_size: usize,
    pos: &mut usize,
) -> Option<c_uint> {
    let max_code = (N - 1) as c_uint;
    let mut dict_max_code = max_code;
    let mut table_log = 0;
    let header_size = FSE_readNCount(
        counts.as_mut_ptr(),
        &mut dict_max_code,
        &mut table_log,
        dict.wrapping_add(*pos).cast(),
        dict_size.wrapping_sub(*pos),
    );
    if is_error(header_size) || table_log > max_log {
        return None;
    }
    if is_error(FSE_buildCTable_wksp(
        table,
        counts.as_ptr(),
        max_code,
        table_log,
        workspace,
        ENTROPY_WORKSPACE_SIZE,
    )) {
        return None;
    }
    *pos = (*pos).wrapping_add(header_size);
    Some(dict_max_code)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_loadCEntropy(
    bs: *mut ZSTD_compressedBlockState_t,
    workspace: *mut c_void,
    dict: *const c_void,
    dictSize: usize,
) -> usize {
    let dict = dict.cast::<u8>();
    let huf = addr_of_mut!((*bs).entropy.huf);
    let fse = addr_of_mut!((*bs).entropy.fse);

    (*huf).repeatMode = REPEAT_CHECK;
    if dictSize < 8 {
        return ERROR_DICTIONARY_CORRUPTED;
    }

    let mut pos = 8;
    let mut huf_max_symbol = 255;
    let mut has_zero_weights = 1;
    let huf_table = addr_of_mut!((*huf).CTable).cast::<usize>();
    let huf_size = HUF_readCTable(
        huf_table,
        &mut huf_max_symbol,
        dict.wrapping_add(pos).cast(),
        dictSize - pos,
        &mut has_zero_weights,
    );

    if has_zero_weights == 0 && huf_max_symbol == 255 {
        (*huf).repeatMode = REPEAT_VALID;
    }
    if is_error(huf_size) {
        return ERROR_DICTIONARY_CORRUPTED;
    }
    pos = pos.wrapping_add(huf_size);
    if HUF_readCTableHeader(huf_table).tableLog > 11 {
        (*huf).repeatMode = REPEAT_NONE;
    }

    let mut off_counts = [0i16; 32];
    let Some(off_max_symbol) = read_dictionary_fse(
        addr_of_mut!((*fse).offcodeCTable).cast(),
        &mut off_counts,
        8,
        workspace,
        dict,
        dictSize,
        &mut pos,
    ) else {
        return ERROR_DICTIONARY_CORRUPTED;
    };

    let mut ml_counts = [0i16; 53];
    let Some(ml_max_symbol) = read_dictionary_fse(
        addr_of_mut!((*fse).matchlengthCTable).cast(),
        &mut ml_counts,
        9,
        workspace,
        dict,
        dictSize,
        &mut pos,
    ) else {
        return ERROR_DICTIONARY_CORRUPTED;
    };
    (*fse).matchlength_repeatMode = ZSTD_dictNCountRepeat(ml_counts.as_mut_ptr(), ml_max_symbol, 52);

    let mut ll_counts = [0i16; 36];
    let Some(ll_max_symbol) = read_dictionary_fse(
        addr_of_mut!((*fse).litlengthCTable).cast(),
        &mut ll_counts,
        9,
        workspace,
        dict,
        dictSize,
        &mut pos,
    ) else {
        return ERROR_DICTIONARY_CORRUPTED;
    };
    (*fse).litlength_repeatMode = ZSTD_dictNCountRepeat(ll_counts.as_mut_ptr(), ll_max_symbol, 35);

    if dictSize.saturating_sub(pos) < 12 {
        return ERROR_DICTIONARY_CORRUPTED;
    }
    let rep_src = dict.wrapping_add(pos);
    let rep = addr_of_mut!((*bs).rep).cast::<u32>();
    for i in 0..3 {
        rep.add(i)
            .write(u32::from_le(read_unaligned(rep_src.add(4 * i).cast::<u32>())));
    }
    pos += 12;

    let dict_content_size = dictSize - pos;
    let max_offset_code = if dict_content_size <= (u32::MAX - BLOCK_SIZE_MAX) as usize {
        let max_offset = dict_content_size as u32 + BLOCK_SIZE_MAX;
        31 - max_offset.leading_zeros()
    } else {
        31
    };
    (*fse).offcode_repeatMode =
        ZSTD_dictNCountRepeat(off_counts.as_mut_ptr(), off_max_symbol, max_offset_code);

    let check = ZSTD_checkDictionaryRepCodes(rep, dict_content_size);
    if is_error(check) {
        return check;
    }

    pos
}
