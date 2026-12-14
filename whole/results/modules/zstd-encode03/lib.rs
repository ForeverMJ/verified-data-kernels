#![crate_type = "staticlib"]
#![allow(non_camel_case_types, non_snake_case)]

use std::ffi::{c_int, c_uint, c_ulonglong, c_void};
use std::mem::{offset_of, size_of};
use std::ptr::{self, addr_of, addr_of_mut};

pub type ZSTD_cParameter = c_uint;
pub type ZSTD_ResetDirective = c_uint;
pub type ZSTD_dictLoadMethod_e = c_uint;
pub type ZSTD_dictContentType_e = c_uint;

const STREAM_INIT: c_uint = 0;
const DICT_BY_COPY: ZSTD_dictLoadMethod_e = 0;
const DICT_BY_REF: ZSTD_dictLoadMethod_e = 1;
const DICT_AUTO: ZSTD_dictContentType_e = 0;
const DICT_RAW_CONTENT: ZSTD_dictContentType_e = 1;
const RESET_SESSION_ONLY: ZSTD_ResetDirective = 1;
const RESET_PARAMETERS: ZSTD_ResetDirective = 2;
const RESET_SESSION_AND_PARAMETERS: ZSTD_ResetDirective = 3;

const ERROR_PARAMETER_UNSUPPORTED: usize = 0usize.wrapping_sub(40);
const ERROR_PARAMETER_OUT_OF_BOUND: usize = 0usize.wrapping_sub(42);
const ERROR_STAGE_WRONG: usize = 0usize.wrapping_sub(60);
const ERROR_MEMORY_ALLOCATION: usize = 0usize.wrapping_sub(64);
const ERROR_THRESHOLD: usize = 0usize.wrapping_sub(120);

#[inline]
fn is_error(result: usize) -> bool {
    result > ERROR_THRESHOLD
}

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
struct ZSTD_customMem {
    customAlloc: Option<unsafe extern "C" fn(*mut c_void, usize) -> *mut c_void>,
    customFree: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    opaque: *mut c_void,
}

#[repr(C)]
pub struct ZSTD_CDict {
    _opaque: [u8; 0],
}

#[repr(C)]
pub struct ZSTD_threadPool {
    _opaque: [u8; 0],
}

#[repr(C)]
struct ZSTDMT_CCtx {
    _opaque: [u8; 0],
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
struct LdmParams {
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
    ldmParams: LdmParams,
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
struct LocalDict {
    dictBuffer: *mut c_void,
    dict: *const c_void,
    dictSize: usize,
    dictContentType: ZSTD_dictContentType_e,
    cdict: *mut ZSTD_CDict,
}

#[repr(C)]
struct PrefixDict {
    dict: *const c_void,
    dictSize: usize,
    dictContentType: ZSTD_dictContentType_e,
}

#[repr(C)]
pub struct ZSTD_CCtx {
    stage: c_uint,
    cParamsChanged: c_int,
    bmi2: c_int,
    requestedParams: ZSTD_CCtx_params,
    appliedParams: ZSTD_CCtx_params,
    simpleApiParams: ZSTD_CCtx_params,
    _beforePledge: [u8; 96],
    pledgedSrcSizePlusOne: c_ulonglong,
    _beforeCustomMem: [u8; 104],
    customMem: ZSTD_customMem,
    pool: *mut ZSTD_threadPool,
    staticSize: usize,
    _beforeStreamStage: [u8; 2704],
    streamStage: c_uint,
    _beforeStableIn: [u8; 28],
    stableIn_notConsumed: usize,
    expectedOutBufferSize: usize,
    localDict: LocalDict,
    cdict: *const ZSTD_CDict,
    prefixDict: PrefixDict,
    mtctx: *mut ZSTDMT_CCtx,
    _remaining: [u8; 1528],
}

const _: () = {
    assert!(size_of::<ZSTD_compressionParameters>() == 28);
    assert!(size_of::<ZSTD_frameParameters>() == 12);
    assert!(size_of::<ZSTD_parameters>() == 40);
    assert!(size_of::<ZSTD_customMem>() == 24);
    assert!(size_of::<ZSTD_CCtx_params>() == 224);
    assert!(offset_of!(ZSTD_CCtx_params, ldmParams) == 96);
    assert!(offset_of!(ZSTD_CCtx_params, maxBlockSize) == 152);
    assert!(offset_of!(ZSTD_CCtx_params, customMem) == 168);
    assert!(offset_of!(ZSTD_CCtx_params, searchForExternalRepcodes) == 216);
    assert!(size_of::<LocalDict>() == 40);
    assert!(size_of::<PrefixDict>() == 24);
    assert!(size_of::<ZSTD_CCtx>() == 5296);
    assert!(offset_of!(ZSTD_CCtx, requestedParams) == 16);
    assert!(offset_of!(ZSTD_CCtx, pledgedSrcSizePlusOne) == 784);
    assert!(offset_of!(ZSTD_CCtx, customMem) == 896);
    assert!(offset_of!(ZSTD_CCtx, pool) == 920);
    assert!(offset_of!(ZSTD_CCtx, staticSize) == 928);
    assert!(offset_of!(ZSTD_CCtx, streamStage) == 3640);
    assert!(offset_of!(ZSTD_CCtx, stableIn_notConsumed) == 3672);
    assert!(offset_of!(ZSTD_CCtx, localDict) == 3688);
    assert!(offset_of!(ZSTD_CCtx, cdict) == 3728);
    assert!(offset_of!(ZSTD_CCtx, prefixDict) == 3736);
    assert!(offset_of!(ZSTD_CCtx, mtctx) == 3760);
};

extern "C" {
    fn ZSTDMT_freeCCtx(mtctx: *mut ZSTDMT_CCtx) -> usize;
    fn ZSTDMT_waitForPendingJobs(mtctx: *mut ZSTDMT_CCtx);
    fn ZSTD_CCtxParams_reset(params: *mut ZSTD_CCtx_params) -> usize;
    fn ZSTD_CCtx_setParameter(
        cctx: *mut ZSTD_CCtx,
        param: ZSTD_cParameter,
        value: c_int,
    ) -> usize;
    fn ZSTD_checkCParams(params: ZSTD_compressionParameters) -> usize;
    fn ZSTD_clearAllDicts(cctx: *mut ZSTD_CCtx);
    fn ZSTD_createCDict_advanced2_internal(
        cdictPtr: *mut *mut ZSTD_CDict,
        dict: *const c_void,
        dictSize: usize,
        dictLoadMethod: ZSTD_dictLoadMethod_e,
        dictContentType: ZSTD_dictContentType_e,
        originalCctxParams: *const ZSTD_CCtx_params,
        customMem: ZSTD_customMem,
    ) -> usize;
    fn malloc(size: usize) -> *mut c_void;
    fn memcpy(dst: *mut c_void, src: *const c_void, size: usize) -> *mut c_void;
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtxParams_getParameter(
    params: *const ZSTD_CCtx_params,
    param: ZSTD_cParameter,
    value: *mut c_int,
) -> usize {
    let current = match param {
        10 => (*params).format as c_int,
        100 => (*params).compressionLevel,
        101 => (*params).cParams.windowLog as c_int,
        102 => (*params).cParams.hashLog as c_int,
        103 => (*params).cParams.chainLog as c_int,
        104 => (*params).cParams.searchLog as c_int,
        105 => (*params).cParams.minMatch as c_int,
        106 => (*params).cParams.targetLength as c_int,
        107 => (*params).cParams.strategy as c_int,
        130 => (*params).targetCBlockSize as c_int,
        160 => (*params).ldmParams.enableLdm as c_int,
        161 => (*params).ldmParams.hashLog as c_int,
        162 => (*params).ldmParams.minMatchLength as c_int,
        163 => (*params).ldmParams.bucketSizeLog as c_int,
        164 => (*params).ldmParams.hashRateLog as c_int,
        200 => (*params).fParams.contentSizeFlag,
        201 => (*params).fParams.checksumFlag,
        202 => ((*params).fParams.noDictIDFlag == 0) as c_int,
        400 => (*params).nbWorkers,
        401 => (*params).jobSize as c_int,
        402 => (*params).overlapLog,
        500 => (*params).rsyncable,
        1000 => (*params).forceWindow,
        1001 => (*params).attachDictPref as c_int,
        1002 => (*params).literalCompressionMode as c_int,
        1004 => (*params).srcSizeHint,
        1005 => (*params).enableDedicatedDictSearch,
        1006 => (*params).inBufferMode as c_int,
        1007 => (*params).outBufferMode as c_int,
        1008 => (*params).blockDelimiters as c_int,
        1009 => (*params).validateSequences,
        1010 => (*params).postBlockSplitter as c_int,
        1011 => (*params).useRowMatchFinder as c_int,
        1012 => (*params).deterministicRefPrefix,
        1013 => (*params).prefetchCDictTables as c_int,
        1014 => (*params).enableMatchFinderFallback,
        1015 => (*params).maxBlockSize as c_int,
        1016 => (*params).searchForExternalRepcodes as c_int,
        1017 => (*params).preBlockSplitter_level,
        _ => return ERROR_PARAMETER_UNSUPPORTED,
    };
    value.write(current);
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtx_getParameter(
    cctx: *const ZSTD_CCtx,
    param: ZSTD_cParameter,
    value: *mut c_int,
) -> usize {
    ZSTD_CCtxParams_getParameter(addr_of!((*cctx).requestedParams), param, value)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtx_setParametersUsingCCtxParams(
    cctx: *mut ZSTD_CCtx,
    params: *const ZSTD_CCtx_params,
) -> usize {
    if (*cctx).streamStage != STREAM_INIT || !(*cctx).cdict.is_null() {
        return ERROR_STAGE_WRONG;
    }
    ptr::copy(params, addr_of_mut!((*cctx).requestedParams), 1);
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtx_setCParams(
    cctx: *mut ZSTD_CCtx,
    cparams: ZSTD_compressionParameters,
) -> usize {
    let result = ZSTD_checkCParams(cparams);
    if is_error(result) {
        return result;
    }
    for (param, value) in [
        (101, cparams.windowLog),
        (103, cparams.chainLog),
        (102, cparams.hashLog),
        (104, cparams.searchLog),
        (105, cparams.minMatch),
        (106, cparams.targetLength),
        (107, cparams.strategy),
    ] {
        let result = ZSTD_CCtx_setParameter(cctx, param, value as c_int);
        if is_error(result) {
            return result;
        }
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtx_setFParams(
    cctx: *mut ZSTD_CCtx,
    fparams: ZSTD_frameParameters,
) -> usize {
    for (param, enabled) in [
        (200, fparams.contentSizeFlag != 0),
        (201, fparams.checksumFlag != 0),
        (202, fparams.noDictIDFlag == 0),
    ] {
        let result = ZSTD_CCtx_setParameter(cctx, param, enabled as c_int);
        if is_error(result) {
            return result;
        }
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtx_setParams(
    cctx: *mut ZSTD_CCtx,
    params: ZSTD_parameters,
) -> usize {
    let result = ZSTD_checkCParams(params.cParams);
    if is_error(result) {
        return result;
    }
    let result = ZSTD_CCtx_setFParams(cctx, params.fParams);
    if is_error(result) {
        return result;
    }
    ZSTD_CCtx_setCParams(cctx, params.cParams)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtx_setPledgedSrcSize(
    cctx: *mut ZSTD_CCtx,
    pledgedSrcSize: c_ulonglong,
) -> usize {
    if (*cctx).streamStage != STREAM_INIT {
        return ERROR_STAGE_WRONG;
    }
    if pledgedSrcSize == c_ulonglong::MAX - 1 {
        return ERROR_PARAMETER_OUT_OF_BOUND;
    }
    (*cctx).pledgedSrcSizePlusOne = pledgedSrcSize.wrapping_add(1);
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_initLocalDict(cctx: *mut ZSTD_CCtx) -> usize {
    let local = addr_of_mut!((*cctx).localDict);
    if (*local).dict.is_null() || !(*local).cdict.is_null() {
        return 0;
    }
    let result = ZSTD_createCDict_advanced2_internal(
        addr_of_mut!((*local).cdict),
        (*local).dict,
        (*local).dictSize,
        DICT_BY_REF,
        (*local).dictContentType,
        addr_of!((*cctx).requestedParams),
        (*cctx).customMem,
    );
    if is_error(result) {
        return result;
    }
    (*cctx).cdict = (*local).cdict;
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtx_loadDictionary_advanced(
    cctx: *mut ZSTD_CCtx,
    dict: *const c_void,
    dictSize: usize,
    dictLoadMethod: ZSTD_dictLoadMethod_e,
    dictContentType: ZSTD_dictContentType_e,
) -> usize {
    if (*cctx).streamStage != STREAM_INIT {
        return ERROR_STAGE_WRONG;
    }
    ZSTD_clearAllDicts(cctx);
    if dict.is_null() || dictSize == 0 {
        return 0;
    }

    if dictLoadMethod == DICT_BY_REF {
        (*cctx).localDict.dict = dict;
    } else {
        if (*cctx).staticSize != 0 {
            return ERROR_MEMORY_ALLOCATION;
        }
        let mem = (*cctx).customMem;
        let buffer = match mem.customAlloc {
            Some(alloc) => alloc(mem.opaque, dictSize),
            None => malloc(dictSize),
        };
        if buffer.is_null() {
            return ERROR_MEMORY_ALLOCATION;
        }
        memcpy(buffer, dict, dictSize);
        (*cctx).localDict.dictBuffer = buffer;
        (*cctx).localDict.dict = buffer;
    }
    (*cctx).localDict.dictSize = dictSize;
    (*cctx).localDict.dictContentType = dictContentType;
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtx_loadDictionary_byReference(
    cctx: *mut ZSTD_CCtx,
    dict: *const c_void,
    dictSize: usize,
) -> usize {
    ZSTD_CCtx_loadDictionary_advanced(cctx, dict, dictSize, DICT_BY_REF, DICT_AUTO)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtx_loadDictionary(
    cctx: *mut ZSTD_CCtx,
    dict: *const c_void,
    dictSize: usize,
) -> usize {
    ZSTD_CCtx_loadDictionary_advanced(cctx, dict, dictSize, DICT_BY_COPY, DICT_AUTO)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtx_refCDict(
    cctx: *mut ZSTD_CCtx,
    cdict: *const ZSTD_CDict,
) -> usize {
    if (*cctx).streamStage != STREAM_INIT {
        return ERROR_STAGE_WRONG;
    }
    ZSTD_clearAllDicts(cctx);
    (*cctx).cdict = cdict;
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtx_refThreadPool(
    cctx: *mut ZSTD_CCtx,
    pool: *mut ZSTD_threadPool,
) -> usize {
    if (*cctx).streamStage != STREAM_INIT {
        return ERROR_STAGE_WRONG;
    }
    if pool != (*cctx).pool {
        ZSTDMT_freeCCtx((*cctx).mtctx);
        (*cctx).mtctx = ptr::null_mut();
    }
    (*cctx).pool = pool;
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtx_refPrefix_advanced(
    cctx: *mut ZSTD_CCtx,
    prefix: *const c_void,
    prefixSize: usize,
    dictContentType: ZSTD_dictContentType_e,
) -> usize {
    if (*cctx).streamStage != STREAM_INIT {
        return ERROR_STAGE_WRONG;
    }
    ZSTD_clearAllDicts(cctx);
    if !prefix.is_null() && prefixSize != 0 {
        (*cctx).prefixDict.dict = prefix;
        (*cctx).prefixDict.dictSize = prefixSize;
        (*cctx).prefixDict.dictContentType = dictContentType;
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtx_refPrefix(
    cctx: *mut ZSTD_CCtx,
    prefix: *const c_void,
    prefixSize: usize,
) -> usize {
    ZSTD_CCtx_refPrefix_advanced(cctx, prefix, prefixSize, DICT_RAW_CONTENT)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtx_reset(
    cctx: *mut ZSTD_CCtx,
    reset: ZSTD_ResetDirective,
) -> usize {
    if reset == RESET_SESSION_ONLY || reset == RESET_SESSION_AND_PARAMETERS {
        let mtctx = (*cctx).mtctx;
        if !mtctx.is_null() {
            ZSTDMT_waitForPendingJobs(mtctx);
        }
        (*cctx).streamStage = STREAM_INIT;
        (*cctx).pledgedSrcSizePlusOne = 0;
        (*cctx).stableIn_notConsumed = 0;
    }

    if reset == RESET_PARAMETERS || reset == RESET_SESSION_AND_PARAMETERS {
        if (*cctx).streamStage != STREAM_INIT {
            return ERROR_STAGE_WRONG;
        }
        ZSTD_clearAllDicts(cctx);
        return ZSTD_CCtxParams_reset(addr_of_mut!((*cctx).requestedParams));
    }

    0
}
