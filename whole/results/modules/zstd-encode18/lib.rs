#![crate_type = "staticlib"]
#![allow(non_camel_case_types, non_snake_case)]

use std::ffi::{c_int, c_uint, c_ulonglong, c_void};
use std::ptr::{addr_of, addr_of_mut, null, null_mut};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_compressionParameters {
    pub windowLog: c_uint,
    pub chainLog: c_uint,
    pub hashLog: c_uint,
    pub searchLog: c_uint,
    pub minMatch: c_uint,
    pub targetLength: c_uint,
    pub strategy: c_uint,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_frameParameters {
    pub contentSizeFlag: c_int,
    pub checksumFlag: c_int,
    pub noDictIDFlag: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_parameters {
    pub cParams: ZSTD_compressionParameters,
    pub fParams: ZSTD_frameParameters,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_inBuffer {
    pub src: *const c_void,
    pub size: usize,
    pub pos: usize,
}

#[repr(C)]
pub struct ZSTD_outBuffer {
    pub dst: *mut c_void,
    pub size: usize,
    pub pos: usize,
}

#[repr(C)]
pub struct ZSTD_Sequence {
    pub offset: c_uint,
    pub litLength: c_uint,
    pub matchLength: c_uint,
    pub rep: c_uint,
}

pub type ZSTD_sequenceProducer_F = Option<
    unsafe extern "C" fn(
        sequenceProducerState: *mut c_void,
        outSeqs: *mut ZSTD_Sequence,
        outSeqsCapacity: usize,
        src: *const c_void,
        srcSize: usize,
        dict: *const c_void,
        dictSize: usize,
        compressionLevel: c_int,
        windowSize: usize,
    ) -> usize,
>;

#[repr(C)]
struct ZSTD_customMem {
    customAlloc: Option<unsafe extern "C" fn(*mut c_void, usize) -> *mut c_void>,
    customFree: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    opaque: *mut c_void,
}

#[repr(C)]
struct ldmParams_t {
    enableLdm: c_uint,
    hashLog: c_uint,
    bucketSizeLog: c_uint,
    minMatchLength: c_uint,
    hashRateLog: c_uint,
    windowLog: c_uint,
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
    extSeqProdFunc: ZSTD_sequenceProducer_F,
    searchForExternalRepcodes: c_uint,
}

#[repr(C)]
pub struct ZSTD_CCtx {
    stage: c_uint,
    cParamsChanged: c_int,
    bmi2: c_int,
    requestedParams: ZSTD_CCtx_params,
    appliedParams: ZSTD_CCtx_params,
    simpleApiParams: ZSTD_CCtx_params,
    _dictID_through_outBuffFlushedSize: [std::mem::MaybeUninit<u8>; 2952],
    streamStage: c_uint,
    frameEnded: c_uint,
    expectedInBuffer: ZSTD_inBuffer,
    stableIn_notConsumed: usize,
    _expectedOutBufferSize_through_extSeqBufCapacity: [std::mem::MaybeUninit<u8>; 1616],
}

pub type ZSTD_CStream = ZSTD_CCtx;
pub type ZSTD_CParamMode_e = c_uint;

const CPM_ATTACH_DICT: ZSTD_CParamMode_e = 1;
const CPM_CREATE_CDICT: ZSTD_CParamMode_e = 2;
const CPM_UNKNOWN: ZSTD_CParamMode_e = 3;
const PS_AUTO: c_uint = 0;
const BM_STABLE: c_uint = 1;
const E_FLUSH: c_uint = 1;
const E_END: c_uint = 2;

const MIN_LEVEL: c_int = -(1 << 17);
const MAX_LEVEL: c_int = 22;
const DEFAULT_LEVEL: c_int = 3;
const CONTENTSIZE_UNKNOWN: c_ulonglong = c_ulonglong::MAX;
const ERROR_MAX_CODE: usize = 120;
const BLOCK_HEADER_SIZE: usize = 3;

const _: () = {
    assert!(std::mem::size_of::<ZSTD_compressionParameters>() == 28);
    assert!(std::mem::size_of::<ZSTD_parameters>() == 40);
    assert!(std::mem::size_of::<ZSTD_inBuffer>() == 24);
    assert!(std::mem::size_of::<ZSTD_outBuffer>() == 24);
    assert!(std::mem::size_of::<ZSTD_CCtx_params>() == 224);
    assert!(std::mem::offset_of!(ZSTD_CCtx_params, fParams) == 32);
    assert!(std::mem::offset_of!(ZSTD_CCtx_params, nbWorkers) == 76);
    assert!(std::mem::offset_of!(ZSTD_CCtx_params, inBufferMode) == 124);
    assert!(std::mem::offset_of!(ZSTD_CCtx_params, extSeqProdState) == 200);
    assert!(std::mem::offset_of!(ZSTD_CCtx_params, extSeqProdFunc) == 208);
    assert!(std::mem::size_of::<ZSTD_CCtx>() == 5296);
    assert!(std::mem::offset_of!(ZSTD_CCtx, requestedParams) == 16);
    assert!(std::mem::offset_of!(ZSTD_CCtx, appliedParams) == 240);
    assert!(std::mem::offset_of!(ZSTD_CCtx, frameEnded) == 3644);
    assert!(std::mem::offset_of!(ZSTD_CCtx, expectedInBuffer) == 3648);
    assert!(std::mem::offset_of!(ZSTD_CCtx, stableIn_notConsumed) == 3672);
};

extern "C" {
    fn ZSTD_adjustCParams_internal(
        cPar: ZSTD_compressionParameters,
        srcSize: c_ulonglong,
        dictSize: usize,
        mode: ZSTD_CParamMode_e,
        useRowMatchFinder: c_uint,
    ) -> ZSTD_compressionParameters;

    fn ZSTD_compressStream2(
        cctx: *mut ZSTD_CCtx,
        output: *mut ZSTD_outBuffer,
        input: *mut ZSTD_inBuffer,
        endOp: c_uint,
    ) -> usize;
}

const FAST: c_uint = 1;
const DFAST: c_uint = 2;
const GREEDY: c_uint = 3;
const LAZY: c_uint = 4;
const LAZY2: c_uint = 5;
const BTLAZY2: c_uint = 6;
const BTOPT: c_uint = 7;
const BTULTRA: c_uint = 8;
const BTULTRA2: c_uint = 9;

macro_rules! param_rows {
    ($(($w:literal, $c:literal, $h:literal, $s:literal, $m:literal, $t:literal, $st:ident)),+ $(,)?) => {
        [$(ZSTD_compressionParameters {
            windowLog: $w,
            chainLog: $c,
            hashLog: $h,
            searchLog: $s,
            minMatch: $m,
            targetLength: $t,
            strategy: $st,
        }),+]
    };
}

static DEFAULT_CPARAMS: [[ZSTD_compressionParameters; MAX_LEVEL as usize + 1]; 4] = [
    param_rows![
        (19, 12, 13, 1, 6, 1, FAST),
        (19, 13, 14, 1, 7, 0, FAST),
        (20, 15, 16, 1, 6, 0, FAST),
        (21, 16, 17, 1, 5, 0, DFAST),
        (21, 18, 18, 1, 5, 0, DFAST),
        (21, 18, 19, 3, 5, 2, GREEDY),
        (21, 18, 19, 3, 5, 4, LAZY),
        (21, 19, 20, 4, 5, 8, LAZY),
        (21, 19, 20, 4, 5, 16, LAZY2),
        (22, 20, 21, 4, 5, 16, LAZY2),
        (22, 21, 22, 5, 5, 16, LAZY2),
        (22, 21, 22, 6, 5, 16, LAZY2),
        (22, 22, 23, 6, 5, 32, LAZY2),
        (22, 22, 22, 4, 5, 32, BTLAZY2),
        (22, 22, 23, 5, 5, 32, BTLAZY2),
        (22, 23, 23, 6, 5, 32, BTLAZY2),
        (22, 22, 22, 5, 5, 48, BTOPT),
        (23, 23, 22, 5, 4, 64, BTOPT),
        (23, 23, 22, 6, 3, 64, BTULTRA),
        (23, 24, 22, 7, 3, 256, BTULTRA2),
        (25, 25, 23, 7, 3, 256, BTULTRA2),
        (26, 26, 24, 7, 3, 512, BTULTRA2),
        (27, 27, 25, 9, 3, 999, BTULTRA2),
    ],
    param_rows![
        (18, 12, 13, 1, 5, 1, FAST),
        (18, 13, 14, 1, 6, 0, FAST),
        (18, 14, 14, 1, 5, 0, DFAST),
        (18, 16, 16, 1, 4, 0, DFAST),
        (18, 16, 17, 3, 5, 2, GREEDY),
        (18, 17, 18, 5, 5, 2, GREEDY),
        (18, 18, 19, 3, 5, 4, LAZY),
        (18, 18, 19, 4, 4, 4, LAZY),
        (18, 18, 19, 4, 4, 8, LAZY2),
        (18, 18, 19, 5, 4, 8, LAZY2),
        (18, 18, 19, 6, 4, 8, LAZY2),
        (18, 18, 19, 5, 4, 12, BTLAZY2),
        (18, 19, 19, 7, 4, 12, BTLAZY2),
        (18, 18, 19, 4, 4, 16, BTOPT),
        (18, 18, 19, 4, 3, 32, BTOPT),
        (18, 18, 19, 6, 3, 128, BTOPT),
        (18, 19, 19, 6, 3, 128, BTULTRA),
        (18, 19, 19, 8, 3, 256, BTULTRA),
        (18, 19, 19, 6, 3, 128, BTULTRA2),
        (18, 19, 19, 8, 3, 256, BTULTRA2),
        (18, 19, 19, 10, 3, 512, BTULTRA2),
        (18, 19, 19, 12, 3, 512, BTULTRA2),
        (18, 19, 19, 13, 3, 999, BTULTRA2),
    ],
    param_rows![
        (17, 12, 12, 1, 5, 1, FAST),
        (17, 12, 13, 1, 6, 0, FAST),
        (17, 13, 15, 1, 5, 0, FAST),
        (17, 15, 16, 2, 5, 0, DFAST),
        (17, 17, 17, 2, 4, 0, DFAST),
        (17, 16, 17, 3, 4, 2, GREEDY),
        (17, 16, 17, 3, 4, 4, LAZY),
        (17, 16, 17, 3, 4, 8, LAZY2),
        (17, 16, 17, 4, 4, 8, LAZY2),
        (17, 16, 17, 5, 4, 8, LAZY2),
        (17, 16, 17, 6, 4, 8, LAZY2),
        (17, 17, 17, 5, 4, 8, BTLAZY2),
        (17, 18, 17, 7, 4, 12, BTLAZY2),
        (17, 18, 17, 3, 4, 12, BTOPT),
        (17, 18, 17, 4, 3, 32, BTOPT),
        (17, 18, 17, 6, 3, 256, BTOPT),
        (17, 18, 17, 6, 3, 128, BTULTRA),
        (17, 18, 17, 8, 3, 256, BTULTRA),
        (17, 18, 17, 10, 3, 512, BTULTRA),
        (17, 18, 17, 5, 3, 256, BTULTRA2),
        (17, 18, 17, 7, 3, 512, BTULTRA2),
        (17, 18, 17, 9, 3, 512, BTULTRA2),
        (17, 18, 17, 11, 3, 999, BTULTRA2),
    ],
    param_rows![
        (14, 12, 13, 1, 5, 1, FAST),
        (14, 14, 15, 1, 5, 0, FAST),
        (14, 14, 15, 1, 4, 0, FAST),
        (14, 14, 15, 2, 4, 0, DFAST),
        (14, 14, 14, 4, 4, 2, GREEDY),
        (14, 14, 14, 3, 4, 4, LAZY),
        (14, 14, 14, 4, 4, 8, LAZY2),
        (14, 14, 14, 6, 4, 8, LAZY2),
        (14, 14, 14, 8, 4, 8, LAZY2),
        (14, 15, 14, 5, 4, 8, BTLAZY2),
        (14, 15, 14, 9, 4, 8, BTLAZY2),
        (14, 15, 14, 3, 4, 12, BTOPT),
        (14, 15, 14, 4, 3, 24, BTOPT),
        (14, 15, 14, 5, 3, 32, BTULTRA),
        (14, 15, 15, 6, 3, 64, BTULTRA),
        (14, 15, 15, 7, 3, 256, BTULTRA),
        (14, 15, 15, 5, 3, 48, BTULTRA2),
        (14, 15, 15, 6, 3, 128, BTULTRA2),
        (14, 15, 15, 7, 3, 256, BTULTRA2),
        (14, 15, 15, 8, 3, 256, BTULTRA2),
        (14, 15, 15, 8, 3, 512, BTULTRA2),
        (14, 15, 15, 9, 3, 512, BTULTRA2),
        (14, 15, 15, 10, 3, 999, BTULTRA2),
    ],
];

#[no_mangle]
pub extern "C" fn ZSTD_maxCLevel() -> c_int {
    MAX_LEVEL
}

#[no_mangle]
pub extern "C" fn ZSTD_minCLevel() -> c_int {
    MIN_LEVEL
}

#[no_mangle]
pub extern "C" fn ZSTD_defaultCLevel() -> c_int {
    DEFAULT_LEVEL
}

#[no_mangle]
pub extern "C" fn ZSTD_getCParamRowSize(
    srcSizeHint: c_ulonglong,
    dictSize: usize,
    mode: ZSTD_CParamMode_e,
) -> c_ulonglong {
    let dictSize = if mode == CPM_ATTACH_DICT { 0 } else { dictSize };
    if srcSizeHint == CONTENTSIZE_UNKNOWN {
        if dictSize == 0 {
            return CONTENTSIZE_UNKNOWN;
        }
        return srcSizeHint
            .wrapping_add(dictSize as c_ulonglong)
            .wrapping_add(500);
    }
    srcSizeHint.wrapping_add(dictSize as c_ulonglong)
}

#[no_mangle]
pub extern "C" fn ZSTD_getCParams_internal(
    compressionLevel: c_int,
    srcSizeHint: c_ulonglong,
    dictSize: usize,
    mode: ZSTD_CParamMode_e,
) -> ZSTD_compressionParameters {
    let rowSize = ZSTD_getCParamRowSize(srcSizeHint, dictSize, mode);
    let tableID = (rowSize <= 256 * 1024) as usize
        + (rowSize <= 128 * 1024) as usize
        + (rowSize <= 16 * 1024) as usize;
    let row = if compressionLevel == 0 {
        DEFAULT_LEVEL
    } else {
        compressionLevel.clamp(0, MAX_LEVEL)
    };
    let mut cp = DEFAULT_CPARAMS[tableID][row as usize];
    if compressionLevel < 0 {
        cp.targetLength = (-compressionLevel.max(MIN_LEVEL)) as c_uint;
    }
    unsafe { ZSTD_adjustCParams_internal(cp, srcSizeHint, dictSize, mode, PS_AUTO) }
}

#[inline]
fn public_src_size_hint(srcSizeHint: c_ulonglong) -> c_ulonglong {
    if srcSizeHint == 0 {
        CONTENTSIZE_UNKNOWN
    } else {
        srcSizeHint
    }
}

#[no_mangle]
pub extern "C" fn ZSTD_getCParams(
    compressionLevel: c_int,
    srcSizeHint: c_ulonglong,
    dictSize: usize,
) -> ZSTD_compressionParameters {
    ZSTD_getCParams_internal(
        compressionLevel,
        public_src_size_hint(srcSizeHint),
        dictSize,
        CPM_UNKNOWN,
    )
}

#[no_mangle]
pub extern "C" fn ZSTD_getParams_internal(
    compressionLevel: c_int,
    srcSizeHint: c_ulonglong,
    dictSize: usize,
    mode: ZSTD_CParamMode_e,
) -> ZSTD_parameters {
    ZSTD_parameters {
        cParams: ZSTD_getCParams_internal(compressionLevel, srcSizeHint, dictSize, mode),
        fParams: ZSTD_frameParameters {
            contentSizeFlag: 1,
            checksumFlag: 0,
            noDictIDFlag: 0,
        },
    }
}

#[no_mangle]
pub extern "C" fn ZSTD_getParams(
    compressionLevel: c_int,
    srcSizeHint: c_ulonglong,
    dictSize: usize,
) -> ZSTD_parameters {
    ZSTD_getParams_internal(
        compressionLevel,
        public_src_size_hint(srcSizeHint),
        dictSize,
        CPM_UNKNOWN,
    )
}

#[no_mangle]
pub extern "C" fn ZSTD_dedicatedDictSearch_getCParams(
    compressionLevel: c_int,
    dictSize: usize,
) -> ZSTD_compressionParameters {
    let mut cParams = ZSTD_getCParams_internal(compressionLevel, 0, dictSize, CPM_CREATE_CDICT);
    if matches!(cParams.strategy, GREEDY..=LAZY2) {
        cParams.hashLog = cParams.hashLog.wrapping_add(2);
    }
    cParams
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_dedicatedDictSearch_isSupported(
    cParams: *const ZSTD_compressionParameters,
) -> c_int {
    let strategy = unsafe { addr_of!((*cParams).strategy).read() };
    if !matches!(strategy, GREEDY..=LAZY2) {
        return 0;
    }
    let hashLog = unsafe { addr_of!((*cParams).hashLog).read() };
    let chainLog = unsafe { addr_of!((*cParams).chainLog).read() };
    (hashLog > chainLog && chainLog <= 24) as c_int
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_dedicatedDictSearch_revertCParams(
    cParams: *mut ZSTD_compressionParameters,
) {
    unsafe {
        if matches!(addr_of!((*cParams).strategy).read(), GREEDY..=LAZY2) {
            let hashLog = addr_of_mut!((*cParams).hashLog);
            hashLog.write(hashLog.read().wrapping_sub(2).max(6));
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn inBuffer_forEndFlush(zcs: *const ZSTD_CStream) -> ZSTD_inBuffer {
    unsafe {
        if addr_of!((*zcs).appliedParams.inBufferMode).read() == BM_STABLE
            || addr_of!((*zcs).stableIn_notConsumed).read() > 0
        {
            addr_of!((*zcs).expectedInBuffer).read()
        } else {
            ZSTD_inBuffer {
                src: null(),
                size: 0,
                pos: 0,
            }
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_flushStream(
    zcs: *mut ZSTD_CStream,
    output: *mut ZSTD_outBuffer,
) -> usize {
    let mut input = unsafe { inBuffer_forEndFlush(zcs) };
    input.size = input.pos;
    unsafe { ZSTD_compressStream2(zcs, output, &mut input, E_FLUSH) }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_endStream(
    zcs: *mut ZSTD_CStream,
    output: *mut ZSTD_outBuffer,
) -> usize {
    let mut input = unsafe { inBuffer_forEndFlush(zcs) };
    let remaining = unsafe { ZSTD_compressStream2(zcs, output, &mut input, E_END) };
    if remaining > 0usize.wrapping_sub(ERROR_MAX_CODE) {
        return remaining;
    }
    unsafe {
        if addr_of!((*zcs).appliedParams.nbWorkers).read() > 0
            || addr_of!((*zcs).frameEnded).read() != 0
        {
            return remaining;
        }
        let checksum = addr_of!((*zcs).appliedParams.fParams.checksumFlag).read();
        remaining
            .wrapping_add(BLOCK_HEADER_SIZE)
            .wrapping_add(checksum.wrapping_mul(4) as usize)
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtxParams_registerSequenceProducer(
    params: *mut ZSTD_CCtx_params,
    extSeqProdState: *mut c_void,
    extSeqProdFunc: ZSTD_sequenceProducer_F,
) {
    let state = if extSeqProdFunc.is_some() {
        extSeqProdState
    } else {
        null_mut()
    };
    unsafe {
        addr_of_mut!((*params).extSeqProdFunc).write(extSeqProdFunc);
        addr_of_mut!((*params).extSeqProdState).write(state);
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_registerSequenceProducer(
    zc: *mut ZSTD_CCtx,
    extSeqProdState: *mut c_void,
    extSeqProdFunc: ZSTD_sequenceProducer_F,
) {
    unsafe {
        ZSTD_CCtxParams_registerSequenceProducer(
            addr_of_mut!((*zc).requestedParams),
            extSeqProdState,
            extSeqProdFunc,
        );
    }
}
