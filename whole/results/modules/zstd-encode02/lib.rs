#![crate_type = "staticlib"]
#![allow(non_snake_case, non_camel_case_types)]

use std::ffi::{c_int, c_uint, c_void};
use std::mem::{offset_of, size_of, MaybeUninit};
use std::ptr::{addr_of, addr_of_mut};

pub type ZSTD_cParameter = c_uint;

#[repr(C)]
pub struct ZSTD_bounds {
    pub error: usize,
    pub lowerBound: c_int,
    pub upperBound: c_int,
}

extern "C" {
    fn ZSTD_cParam_getBounds(param: ZSTD_cParameter) -> ZSTD_bounds;
}

#[repr(C)]
struct ZSTD_compressionParameters {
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
struct ldmParams_t {
    enableLdm: c_uint,
    hashLog: c_uint,
    bucketSizeLog: c_uint,
    minMatchLength: c_uint,
    hashRateLog: c_uint,
    windowLog: c_uint,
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

type ZSTD_sequenceProducer_F = Option<
    unsafe extern "C" fn(
        *mut c_void,
        *mut ZSTD_Sequence,
        usize,
        *const c_void,
        usize,
        *const c_void,
        usize,
        c_int,
        usize,
    ) -> usize,
>;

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
    _beforeStaticSize: [MaybeUninit<u8>; 928 - 240],
    staticSize: usize,
    _beforeStreamStage: [MaybeUninit<u8>; 3640 - 936],
    streamStage: c_uint,
    _tail: [MaybeUninit<u8>; 5296 - 3644],
}

const _: () = {
    assert!(size_of::<ZSTD_bounds>() == 16);
    assert!(size_of::<ZSTD_CCtx_params>() == 224);
    assert!(size_of::<ZSTD_CCtx>() == 5296);
    assert!(offset_of!(ZSTD_CCtx, cParamsChanged) == 4);
    assert!(offset_of!(ZSTD_CCtx, requestedParams) == 16);
    assert!(offset_of!(ZSTD_CCtx, staticSize) == 928);
    assert!(offset_of!(ZSTD_CCtx, streamStage) == 3640);
};

const PARAMETER_UNSUPPORTED: usize = 0usize.wrapping_sub(40);
const PARAMETER_OUT_OF_BOUND: usize = 0usize.wrapping_sub(42);
const STAGE_WRONG: usize = 0usize.wrapping_sub(60);

#[inline]
fn is_error(code: usize) -> bool {
    code > 0usize.wrapping_sub(120)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_cParam_clampBounds(
    param: ZSTD_cParameter,
    value: *mut c_int,
) -> usize {
    let bounds = unsafe { ZSTD_cParam_getBounds(param) };
    if is_error(bounds.error) {
        return bounds.error;
    }

    unsafe {
        if value.read() < bounds.lowerBound {
            value.write(bounds.lowerBound);
        }
        if value.read() > bounds.upperBound {
            value.write(bounds.upperBound);
        }
    }
    0
}

#[no_mangle]
pub extern "C" fn ZSTD_isUpdateAuthorized(param: ZSTD_cParameter) -> c_int {
    matches!(param, 100 | 102..=107 | 1017) as c_int
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtx_setParameter(
    cctx: *mut ZSTD_CCtx,
    param: ZSTD_cParameter,
    value: c_int,
) -> usize {
    unsafe {
        if addr_of!((*cctx).streamStage).read() != 0 {
            if ZSTD_isUpdateAuthorized(param) == 0 {
                return STAGE_WRONG;
            }
            addr_of_mut!((*cctx).cParamsChanged).write(1);
        }

        match param {
            400 => {
                if value != 0 && addr_of!((*cctx).staticSize).read() != 0 {
                    return PARAMETER_UNSUPPORTED;
                }
            }
            10 | 100..=107 | 130 | 160..=164 | 200..=202 | 401..=402 | 500
            | 1000..=1002 | 1004..=1017 => {}
            _ => return PARAMETER_UNSUPPORTED,
        }

        ZSTD_CCtxParams_setParameter(addr_of_mut!((*cctx).requestedParams), param, value)
    }
}

#[inline]
fn within_bounds(param: ZSTD_cParameter, value: c_int) -> bool {
    let bounds = unsafe { ZSTD_cParam_getBounds(param) };
    !is_error(bounds.error) && value >= bounds.lowerBound && value <= bounds.upperBound
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtxParams_setParameter(
    params: *mut ZSTD_CCtx_params,
    param: ZSTD_cParameter,
    mut value: c_int,
) -> usize {
    match param {
        100 | 400..=402 | 500 => {
            if param == 401 && value != 0 {
                value = value.max(512 * 1024);
            }
            // The rsyncable setter uses overlapLog's bounds.
            let bounds_param = if param == 500 { 402 } else { param };
            let result = unsafe { ZSTD_cParam_clampBounds(bounds_param, &mut value) };
            if is_error(result) {
                return result;
            }
        }
        101..=105 | 107 | 130 | 161..=164 | 1004 | 1015 => {
            if value != 0 {
                if param == 130 {
                    value = value.max(1340);
                }
                if !within_bounds(param, value) {
                    return PARAMETER_OUT_OF_BOUND;
                }
            }
        }
        10 | 106 | 160 | 1001..=1002 | 1006..=1014 | 1016..=1017 => {
            if !within_bounds(param, value) {
                return PARAMETER_OUT_OF_BOUND;
            }
        }
        200..=202 | 1000 | 1005 => {}
        _ => return PARAMETER_UNSUPPORTED,
    }

    macro_rules! store {
        ($($field:ident).+, $value:expr) => {{
            let stored = $value;
            unsafe { addr_of_mut!((*params).$($field).+).write(stored) };
            stored as usize
        }};
    }

    match param {
        10 => store!(format, value as c_uint),
        100 => {
            let level = if value == 0 { 3 } else { value };
            unsafe { addr_of_mut!((*params).compressionLevel).write(level) };
            level.max(0) as usize
        }
        101 => store!(cParams.windowLog, value as c_uint),
        102 => store!(cParams.hashLog, value as c_uint),
        103 => store!(cParams.chainLog, value as c_uint),
        104 => {
            store!(cParams.searchLog, value as c_uint);
            value as usize
        }
        105 => store!(cParams.minMatch, value as c_uint),
        106 => store!(cParams.targetLength, value as c_uint),
        107 => store!(cParams.strategy, value as c_uint),
        130 => store!(targetCBlockSize, value as c_uint as usize),
        160 => store!(ldmParams.enableLdm, value as c_uint),
        161 => store!(ldmParams.hashLog, value as c_uint),
        162 => store!(ldmParams.minMatchLength, value as c_uint),
        163 => store!(ldmParams.bucketSizeLog, value as c_uint),
        164 => store!(ldmParams.hashRateLog, value as c_uint),
        200 => store!(fParams.contentSizeFlag, (value != 0) as c_int),
        201 => store!(fParams.checksumFlag, (value != 0) as c_int),
        202 => {
            store!(fParams.noDictIDFlag, (value == 0) as c_int);
            (value != 0) as usize
        }
        400 => store!(nbWorkers, value),
        401 => store!(jobSize, value as usize),
        402 => store!(overlapLog, value),
        500 => store!(rsyncable, value),
        1000 => store!(forceWindow, (value != 0) as c_int),
        1001 => store!(attachDictPref, value as c_uint),
        1002 => store!(literalCompressionMode, value as c_uint),
        1004 => store!(srcSizeHint, value),
        1005 => store!(enableDedicatedDictSearch, (value != 0) as c_int),
        1006 => store!(inBufferMode, value as c_uint),
        1007 => store!(outBufferMode, value as c_uint),
        1008 => store!(blockDelimiters, value as c_uint),
        1009 => store!(validateSequences, value),
        1010 => store!(postBlockSplitter, value as c_uint),
        1011 => store!(useRowMatchFinder, value as c_uint),
        1012 => store!(deterministicRefPrefix, (value != 0) as c_int),
        1013 => store!(prefetchCDictTables, value as c_uint),
        1014 => store!(enableMatchFinderFallback, value),
        1015 => store!(maxBlockSize, value as usize),
        1016 => store!(searchForExternalRepcodes, value as c_uint),
        1017 => store!(preBlockSplitter_level, value),
        _ => PARAMETER_UNSUPPORTED,
    }
}
