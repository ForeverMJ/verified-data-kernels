#![crate_type = "staticlib"]
#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals)]

use std::ffi::c_void;
use std::mem::{offset_of, size_of};
use std::ptr::{addr_of, addr_of_mut};

pub type ZSTD_strategy = u32;
pub type ZSTD_ParamSwitch_e = u32;
pub type ZSTD_CParamMode_e = u32;

const ZSTD_btlazy2: ZSTD_strategy = 6;
const ZSTD_btopt: ZSTD_strategy = 7;

const ZSTD_ps_auto: ZSTD_ParamSwitch_e = 0;
const ZSTD_ps_enable: ZSTD_ParamSwitch_e = 1;
const ZSTD_ps_disable: ZSTD_ParamSwitch_e = 2;

const ZSTD_cpm_noAttachDict: ZSTD_CParamMode_e = 0;
const ZSTD_cpm_attachDict: ZSTD_CParamMode_e = 1;
const ZSTD_cpm_createCDict: ZSTD_CParamMode_e = 2;
const ZSTD_cpm_unknown: ZSTD_CParamMode_e = 3;

const CONTENTSIZE_UNKNOWN: u64 = u64::MAX;
const ERROR_GENERIC: usize = 0usize.wrapping_sub(1);
const ERROR_PARAMETER_OUT_OF_BOUND: usize = 0usize.wrapping_sub(42);
const ERROR_LIMIT: usize = 0usize.wrapping_sub(120);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_compressionParameters {
    pub windowLog: u32,
    pub chainLog: u32,
    pub hashLog: u32,
    pub searchLog: u32,
    pub minMatch: u32,
    pub targetLength: u32,
    pub strategy: ZSTD_strategy,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_frameParameters {
    pub contentSizeFlag: i32,
    pub checksumFlag: i32,
    pub noDictIDFlag: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_Sequence {
    pub offset: u32,
    pub litLength: u32,
    pub matchLength: u32,
    pub rep: u32,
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
        i32,
        usize,
    ) -> usize,
>;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_customMem {
    pub customAlloc: Option<unsafe extern "C" fn(*mut c_void, usize) -> *mut c_void>,
    pub customFree: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    pub opaque: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ldmParams_t {
    pub enableLdm: ZSTD_ParamSwitch_e,
    pub hashLog: u32,
    pub bucketSizeLog: u32,
    pub minMatchLength: u32,
    pub hashRateLog: u32,
    pub windowLog: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_CCtx_params {
    pub format: u32,
    pub cParams: ZSTD_compressionParameters,
    pub fParams: ZSTD_frameParameters,
    pub compressionLevel: i32,
    pub forceWindow: i32,
    pub targetCBlockSize: usize,
    pub srcSizeHint: i32,
    pub attachDictPref: u32,
    pub literalCompressionMode: ZSTD_ParamSwitch_e,
    pub nbWorkers: i32,
    pub jobSize: usize,
    pub overlapLog: i32,
    pub rsyncable: i32,
    pub ldmParams: ldmParams_t,
    pub enableDedicatedDictSearch: i32,
    pub inBufferMode: u32,
    pub outBufferMode: u32,
    pub blockDelimiters: u32,
    pub validateSequences: i32,
    pub postBlockSplitter: ZSTD_ParamSwitch_e,
    pub preBlockSplitter_level: i32,
    pub maxBlockSize: usize,
    pub useRowMatchFinder: ZSTD_ParamSwitch_e,
    pub deterministicRefPrefix: i32,
    pub customMem: ZSTD_customMem,
    pub prefetchCDictTables: ZSTD_ParamSwitch_e,
    pub enableMatchFinderFallback: i32,
    pub extSeqProdState: *mut c_void,
    pub extSeqProdFunc: ZSTD_sequenceProducer_F,
    pub searchForExternalRepcodes: ZSTD_ParamSwitch_e,
}

#[repr(C)]
struct ZSTD_bounds {
    error: usize,
    lowerBound: i32,
    upperBound: i32,
}

#[repr(C)]
struct SeqDef {
    offBase: u32,
    litLength: u16,
    mlBase: u16,
}

#[repr(C)]
struct rawSeq {
    offset: u32,
    litLength: u32,
    matchLength: u32,
}

#[repr(C)]
struct ZSTD_match_t {
    off: u32,
    len: u32,
}

#[repr(C)]
struct ZSTD_optimal_t {
    price: i32,
    off: u32,
    mlen: u32,
    litlen: u32,
    rep: [u32; 3],
}

#[repr(C)]
struct ZSTD_hufCTables_t {
    CTable: [usize; 257],
    repeatMode: u32,
}

#[repr(C)]
struct ZSTD_fseCTables_t {
    offcodeCTable: [u32; 1 + (1 << 7) + 32 * 2],
    matchlengthCTable: [u32; 1 + (1 << 8) + 53 * 2],
    litlengthCTable: [u32; 1 + (1 << 8) + 36 * 2],
    offcode_repeatMode: u32,
    matchlength_repeatMode: u32,
    litlength_repeatMode: u32,
}

#[repr(C)]
struct ZSTD_entropyCTables_t {
    huf: ZSTD_hufCTables_t,
    fse: ZSTD_fseCTables_t,
}

#[repr(C)]
struct ZSTD_compressedBlockState_t {
    entropy: ZSTD_entropyCTables_t,
    rep: [u32; 3],
}

const CCtx_SIZE: usize = 5296;

const _: () = {
    assert!(size_of::<usize>() == 8);
    assert!(size_of::<ZSTD_compressionParameters>() == 28);
    assert!(size_of::<ZSTD_CCtx_params>() == 224);
    assert!(offset_of!(ZSTD_CCtx_params, ldmParams) == 96);
    assert!(offset_of!(ZSTD_CCtx_params, maxBlockSize) == 152);
    assert!(offset_of!(ZSTD_CCtx_params, extSeqProdFunc) == 208);
    assert!(size_of::<ZSTD_compressedBlockState_t>() == 5632);
};

extern "C" {
    fn ZSTD_CDictIndicesAreTagged(cParams: *const ZSTD_compressionParameters) -> i32;
    fn ZSTD_allocateChainTable(
        strategy: ZSTD_strategy,
        useRowMatchFinder: ZSTD_ParamSwitch_e,
        forDDSDict: u32,
    ) -> i32;
    fn ZSTD_cParam_getBounds(param: u32) -> ZSTD_bounds;
    fn ZSTD_getCParams_internal(
        compressionLevel: i32,
        srcSizeHint: u64,
        dictSize: usize,
        mode: ZSTD_CParamMode_e,
    ) -> ZSTD_compressionParameters;
    fn ZSTD_ldm_adjustParameters(
        params: *mut ldmParams_t,
        cParams: *const ZSTD_compressionParameters,
    );
    fn ZSTD_ldm_getMaxNbSeq(params: ldmParams_t, maxChunkSize: usize) -> usize;
    fn ZSTD_ldm_getTableSize(params: ldmParams_t) -> usize;
    fn ZSTD_makeCCtxParamsFromCParams(cParams: ZSTD_compressionParameters) -> ZSTD_CCtx_params;
    fn ZSTD_resolveMaxBlockSize(maxBlockSize: usize) -> usize;
    fn ZSTD_resolveRowMatchFinderMode(
        mode: ZSTD_ParamSwitch_e,
        cParams: *const ZSTD_compressionParameters,
    ) -> ZSTD_ParamSwitch_e;
    fn ZSTD_rowMatchFinderSupported(strategy: ZSTD_strategy) -> i32;
    fn ZSTD_rowMatchFinderUsed(strategy: ZSTD_strategy, mode: ZSTD_ParamSwitch_e) -> i32;
    fn ZSTD_sequenceBound(srcSize: usize) -> usize;
}

#[inline]
fn parameters(p: ZSTD_compressionParameters) -> [(u32, u32); 7] {
    [
        (101, p.windowLog),
        (103, p.chainLog),
        (102, p.hashLog),
        (104, p.searchLog),
        (105, p.minMatch),
        (106, p.targetLength),
        (107, p.strategy),
    ]
}

#[inline]
const fn aligned64(size: usize) -> usize {
    size.wrapping_add(63) & !63
}

#[no_mangle]
pub extern "C" fn ZSTD_checkCParams(cParams: ZSTD_compressionParameters) -> usize {
    for (param, value) in parameters(cParams) {
        let bounds = unsafe { ZSTD_cParam_getBounds(param) };
        let value = value as i32;
        if bounds.error > ERROR_LIMIT || value < bounds.lowerBound || value > bounds.upperBound {
            return ERROR_PARAMETER_OUT_OF_BOUND;
        }
    }
    0
}

#[no_mangle]
pub extern "C" fn ZSTD_clampCParams(
    mut cParams: ZSTD_compressionParameters,
) -> ZSTD_compressionParameters {
    for ((param, value), out) in parameters(cParams).into_iter().zip([
        &mut cParams.windowLog,
        &mut cParams.chainLog,
        &mut cParams.hashLog,
        &mut cParams.searchLog,
        &mut cParams.minMatch,
        &mut cParams.targetLength,
        &mut cParams.strategy,
    ]) {
        let bounds = unsafe { ZSTD_cParam_getBounds(param) };
        let value = value as i32;
        *out = if value < bounds.lowerBound {
            bounds.lowerBound as u32
        } else if value > bounds.upperBound {
            bounds.upperBound as u32
        } else {
            value as u32
        };
    }
    cParams
}

#[no_mangle]
pub extern "C" fn ZSTD_cycleLog(hashLog: u32, strat: ZSTD_strategy) -> u32 {
    hashLog.wrapping_sub(u32::from(strat >= ZSTD_btlazy2))
}

#[no_mangle]
pub extern "C" fn ZSTD_dictAndWindowLog(windowLog: u32, srcSize: u64, dictSize: u64) -> u32 {
    if dictSize == 0 {
        return windowLog;
    }
    let windowSize = 1u64.wrapping_shl(windowLog);
    let dictAndWindowSize = dictSize.wrapping_add(windowSize);
    if windowSize >= dictSize.wrapping_add(srcSize) {
        windowLog
    } else if dictAndWindowSize >= (1u64 << 31) {
        31
    } else {
        32 - (dictAndWindowSize as u32).wrapping_sub(1).leading_zeros()
    }
}

#[no_mangle]
pub extern "C" fn ZSTD_adjustCParams_internal(
    mut cPar: ZSTD_compressionParameters,
    mut srcSize: u64,
    mut dictSize: usize,
    mode: ZSTD_CParamMode_e,
    mut useRowMatchFinder: ZSTD_ParamSwitch_e,
) -> ZSTD_compressionParameters {
    match mode {
        ZSTD_cpm_createCDict if dictSize != 0 && srcSize == CONTENTSIZE_UNKNOWN => {
            srcSize = 513;
        }
        ZSTD_cpm_attachDict => dictSize = 0,
        _ => {}
    }

    const MAX_WINDOW_RESIZE: u64 = 1 << 30;
    if srcSize <= MAX_WINDOW_RESIZE && dictSize as u64 <= MAX_WINDOW_RESIZE {
        let totalSize = (srcSize + dictSize as u64) as u32;
        let srcLog = if totalSize < (1 << 6) {
            6
        } else {
            32 - (totalSize - 1).leading_zeros()
        };
        cPar.windowLog = cPar.windowLog.min(srcLog);
    }

    if srcSize != CONTENTSIZE_UNKNOWN {
        let dictAndWindowLog = ZSTD_dictAndWindowLog(cPar.windowLog, srcSize, dictSize as u64);
        let cycleLog = ZSTD_cycleLog(cPar.chainLog, cPar.strategy);
        cPar.hashLog = cPar.hashLog.min(dictAndWindowLog.wrapping_add(1));
        if cycleLog > dictAndWindowLog {
            cPar.chainLog = cPar.chainLog.wrapping_sub(cycleLog - dictAndWindowLog);
        }
    }

    cPar.windowLog = cPar.windowLog.max(10);
    if mode == ZSTD_cpm_createCDict && unsafe { ZSTD_CDictIndicesAreTagged(&cPar) } != 0 {
        cPar.hashLog = cPar.hashLog.min(24);
        cPar.chainLog = cPar.chainLog.min(24);
    }

    if useRowMatchFinder == ZSTD_ps_auto {
        useRowMatchFinder = ZSTD_ps_enable;
    }
    if unsafe { ZSTD_rowMatchFinderUsed(cPar.strategy, useRowMatchFinder) } != 0 {
        let rowLog = cPar.searchLog.clamp(4, 6);
        cPar.hashLog = cPar.hashLog.min(24 + rowLog);
    }
    cPar
}

#[no_mangle]
pub extern "C" fn ZSTD_adjustCParams(
    cPar: ZSTD_compressionParameters,
    srcSize: u64,
    dictSize: usize,
) -> ZSTD_compressionParameters {
    let cPar = ZSTD_clampCParams(cPar);
    let srcSize = if srcSize == 0 { CONTENTSIZE_UNKNOWN } else { srcSize };
    ZSTD_adjustCParams_internal(cPar, srcSize, dictSize, ZSTD_cpm_unknown, ZSTD_ps_auto)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_overrideCParams(
    cParams: *mut ZSTD_compressionParameters,
    overrides: *const ZSTD_compressionParameters,
) {
    macro_rules! override_field {
        ($field:ident) => {
            let value = addr_of!((*overrides).$field).read();
            if value != 0 {
                addr_of_mut!((*cParams).$field).write(value);
            }
        };
    }

    override_field!(windowLog);
    override_field!(hashLog);
    override_field!(chainLog);
    override_field!(searchLog);
    override_field!(minMatch);
    override_field!(targetLength);
    override_field!(strategy);
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_getCParamsFromCCtxParams(
    params: *const ZSTD_CCtx_params,
    mut srcSizeHint: u64,
    dictSize: usize,
    mode: ZSTD_CParamMode_e,
) -> ZSTD_compressionParameters {
    if srcSizeHint == CONTENTSIZE_UNKNOWN && (*params).srcSizeHint > 0 {
        srcSizeHint = (*params).srcSizeHint as u64;
    }
    let mut cParams = ZSTD_getCParams_internal((*params).compressionLevel, srcSizeHint, dictSize, mode);
    if (*params).ldmParams.enableLdm == ZSTD_ps_enable {
        cParams.windowLog = 27;
    }
    ZSTD_overrideCParams(&mut cParams, addr_of!((*params).cParams));
    ZSTD_adjustCParams_internal(cParams, srcSizeHint, dictSize, mode, (*params).useRowMatchFinder)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_sizeof_matchState(
    cParams: *const ZSTD_compressionParameters,
    useRowMatchFinder: ZSTD_ParamSwitch_e,
    enableDedicatedDictSearch: i32,
    forCCtx: u32,
) -> usize {
    let p = *cParams;
    let chainSize = if ZSTD_allocateChainTable(
        p.strategy,
        useRowMatchFinder,
        u32::from(enableDedicatedDictSearch != 0 && forCCtx == 0),
    ) != 0
    {
        1usize.wrapping_shl(p.chainLog)
    } else {
        0
    };
    let hSize = 1usize.wrapping_shl(p.hashLog);
    let hashLog3 = if forCCtx != 0 && p.minMatch == 3 {
        p.windowLog.min(17)
    } else {
        0
    };
    let h3Size = if hashLog3 != 0 { 1usize << hashLog3 } else { 0 };

    let tableSpace = chainSize
        .wrapping_add(hSize)
        .wrapping_add(h3Size)
        .wrapping_mul(size_of::<u32>());
    const OPT_POTENTIAL_SPACE: usize = aligned64(53 * size_of::<u32>())
        + aligned64(36 * size_of::<u32>())
        + aligned64(32 * size_of::<u32>())
        + aligned64(256 * size_of::<u32>())
        + aligned64(4099 * size_of::<ZSTD_match_t>())
        + aligned64(4099 * size_of::<ZSTD_optimal_t>());
    let lazyAdditionalSpace = if ZSTD_rowMatchFinderUsed(p.strategy, useRowMatchFinder) != 0 {
        aligned64(hSize)
    } else {
        0
    };
    let optSpace = if forCCtx != 0 && p.strategy >= ZSTD_btopt {
        OPT_POTENTIAL_SPACE
    } else {
        0
    };

    tableSpace
        .wrapping_add(optSpace)
        .wrapping_add(128)
        .wrapping_add(lazyAdditionalSpace)
}

#[no_mangle]
pub extern "C" fn ZSTD_maxNbSeq(blockSize: usize, minMatch: u32, useSequenceProducer: i32) -> usize {
    blockSize / if minMatch == 3 || useSequenceProducer != 0 { 3 } else { 4 }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_estimateCCtxSize_usingCCtxParams_internal(
    cParams: *const ZSTD_compressionParameters,
    ldmParams: *const ldmParams_t,
    isStatic: i32,
    useRowMatchFinder: ZSTD_ParamSwitch_e,
    buffInSize: usize,
    buffOutSize: usize,
    pledgedSrcSize: u64,
    useSequenceProducer: i32,
    maxBlockSize: usize,
) -> usize {
    let windowSize = 1u64.wrapping_shl((*cParams).windowLog).min(pledgedSrcSize).max(1) as usize;
    let blockSize = ZSTD_resolveMaxBlockSize(maxBlockSize).min(windowSize);
    let maxNbSeq = ZSTD_maxNbSeq(blockSize, (*cParams).minMatch, useSequenceProducer);
    let tokenSpace = 32usize
        .wrapping_add(blockSize)
        .wrapping_add(aligned64(maxNbSeq.wrapping_mul(size_of::<SeqDef>())))
        .wrapping_add(maxNbSeq.wrapping_mul(3));

    const ENTROPY_WORKSPACE: usize = (8 << 10) + 512 + size_of::<u32>() * (52 + 2);
    let tmpWorkSpace = ENTROPY_WORKSPACE.max(8208);
    let blockStateSpace = 2 * size_of::<ZSTD_compressedBlockState_t>();
    let matchStateSize = ZSTD_sizeof_matchState(cParams, useRowMatchFinder, 0, 1);

    let ldmSpace = ZSTD_ldm_getTableSize(*ldmParams);
    let maxNbLdmSeq = ZSTD_ldm_getMaxNbSeq(*ldmParams, blockSize);
    let ldmSeqSpace = if (*ldmParams).enableLdm == ZSTD_ps_enable {
        aligned64(maxNbLdmSeq.wrapping_mul(size_of::<rawSeq>()))
    } else {
        0
    };

    let bufferSpace = buffInSize.wrapping_add(buffOutSize);
    let cctxSpace = if isStatic != 0 { CCtx_SIZE } else { 0 };
    let maxNbExternalSeq = ZSTD_sequenceBound(blockSize);
    let externalSeqSpace = if useSequenceProducer != 0 {
        aligned64(maxNbExternalSeq.wrapping_mul(size_of::<ZSTD_Sequence>()))
    } else {
        0
    };

    cctxSpace
        .wrapping_add(tmpWorkSpace)
        .wrapping_add(blockStateSpace)
        .wrapping_add(ldmSpace)
        .wrapping_add(ldmSeqSpace)
        .wrapping_add(matchStateSize)
        .wrapping_add(tokenSpace)
        .wrapping_add(bufferSpace)
        .wrapping_add(externalSeqSpace)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_estimateCCtxSize_usingCCtxParams(
    params: *const ZSTD_CCtx_params,
) -> usize {
    let cParams = ZSTD_getCParamsFromCCtxParams(params, CONTENTSIZE_UNKNOWN, 0, ZSTD_cpm_noAttachDict);
    let mut ldmParams = (*params).ldmParams;
    let useRowMatchFinder = ZSTD_resolveRowMatchFinderMode((*params).useRowMatchFinder, &cParams);

    if (*params).nbWorkers > 0 {
        return ERROR_GENERIC;
    }
    if ldmParams.enableLdm == ZSTD_ps_enable {
        ZSTD_ldm_adjustParameters(&mut ldmParams, &cParams);
    }

    ZSTD_estimateCCtxSize_usingCCtxParams_internal(
        &cParams,
        &ldmParams,
        1,
        useRowMatchFinder,
        0,
        0,
        CONTENTSIZE_UNKNOWN,
        i32::from((*params).extSeqProdFunc.is_some()),
        (*params).maxBlockSize,
    )
}

#[no_mangle]
pub extern "C" fn ZSTD_estimateCCtxSize_usingCParams(cParams: ZSTD_compressionParameters) -> usize {
    unsafe {
        let mut initialParams = ZSTD_makeCCtxParamsFromCParams(cParams);
        if ZSTD_rowMatchFinderSupported(cParams.strategy) != 0 {
            initialParams.useRowMatchFinder = ZSTD_ps_disable;
            let noRowCCtxSize = ZSTD_estimateCCtxSize_usingCCtxParams(&initialParams);
            initialParams.useRowMatchFinder = ZSTD_ps_enable;
            let rowCCtxSize = ZSTD_estimateCCtxSize_usingCCtxParams(&initialParams);
            noRowCCtxSize.max(rowCCtxSize)
        } else {
            ZSTD_estimateCCtxSize_usingCCtxParams(&initialParams)
        }
    }
}

#[no_mangle]
pub extern "C" fn ZSTD_estimateCCtxSize_internal(compressionLevel: i32) -> usize {
    const SRC_SIZE_TIERS: [u64; 4] = [16 << 10, 128 << 10, 256 << 10, CONTENTSIZE_UNKNOWN];
    let mut largestSize = 0;
    for srcSize in SRC_SIZE_TIERS {
        let cParams = unsafe {
            ZSTD_getCParams_internal(compressionLevel, srcSize, 0, ZSTD_cpm_noAttachDict)
        };
        largestSize = largestSize.max(ZSTD_estimateCCtxSize_usingCParams(cParams));
    }
    largestSize
}
