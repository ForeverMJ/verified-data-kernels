#![crate_type = "staticlib"]
#![allow(non_camel_case_types, non_snake_case)]

use std::arch::global_asm;
use std::ffi::{c_int, c_uint, c_void};
use std::mem::{align_of, offset_of, size_of, MaybeUninit};
use std::ptr::{addr_of, addr_of_mut, write_bytes};

const CONTINUE: c_uint = 0;
const END: c_uint = 2;
const BUFFERED: c_uint = 0;
const STABLE: c_uint = 1;
const STREAM_INIT: c_uint = 0;
const STREAM_LOAD: c_uint = 1;
const RESET_SESSION_ONLY: c_uint = 1;
const DICT_TABLE_LOAD_FAST: c_uint = 0;
const BUFFERED_POLICY: c_uint = 1;
const BLOCK_SIZE_MAX: usize = 1 << 17;
const MT_JOB_SIZE_MIN: u64 = 512 << 10;

const fn error(code: usize) -> usize {
    0usize.wrapping_sub(code)
}

const ERR_COMBINATION: usize = error(41);
const ERR_PARAMETER: usize = error(42);
const ERR_STABILITY: usize = error(50);
const ERR_ALLOCATION: usize = error(64);
const ERR_DST_SIZE: usize = error(70);
const ERR_SRC_SIZE: usize = error(72);
const ERR_SEQUENCE: usize = error(107);

#[inline]
fn is_error(code: usize) -> bool {
    code > error(120)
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
struct ZSTD_Sequence {
    offset: c_uint,
    litLength: c_uint,
    matchLength: c_uint,
    rep: c_uint,
}

#[repr(C)]
#[derive(Clone, Copy)]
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
struct ldmParams_t {
    enableLdm: c_uint,
    hashLog: c_uint,
    bucketSizeLog: c_uint,
    minMatchLength: c_uint,
    hashRateLog: c_uint,
    windowLog: c_uint,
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
struct ZSTD_CCtx_params {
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
struct ZSTDMT_CCtx {
    _opaque: [u8; 0],
}

#[repr(C)]
struct ZSTD_threadPool {
    _opaque: [u8; 0],
}

#[repr(C)]
struct ZSTD_CDict {
    dictContent: *const c_void,
    dictContentSize: usize,
    _companion_state: [MaybeUninit<u64>; (6064 - 16) / 8],
    dictID: c_uint,
    compressionLevel: c_int,
    useRowMatchFinder: c_uint,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ZSTD_prefixDict {
    dict: *const c_void,
    dictSize: usize,
    dictContentType: c_uint,
}

#[repr(C)]
struct ZSTD_localDict {
    dictBuffer: *mut c_void,
    dict: *const c_void,
    dictSize: usize,
    dictContentType: c_uint,
    cdict: *mut ZSTD_CDict,
}

#[repr(C)]
pub struct ZSTD_CCtx {
    stage: c_uint,
    cParamsChanged: c_int,
    bmi2: c_int,
    requestedParams: ZSTD_CCtx_params,
    appliedParams: ZSTD_CCtx_params,
    simpleApiParams: ZSTD_CCtx_params,
    dictID: c_uint,
    dictContentSize: usize,
    _workspace: [MaybeUninit<u64>; 9],
    blockSizeMax: usize,
    pledgedSrcSizePlusOne: u64,
    consumedSrcSize: u64,
    producedCSize: u64,
    _xxhState: [MaybeUninit<u64>; 11],
    customMem: ZSTD_customMem,
    pool: *mut ZSTD_threadPool,
    _companion_state: [MaybeUninit<u64>; (3568 - 928) / 8],
    inBuff: *mut c_void,
    inBuffSize: usize,
    inToCompress: usize,
    inBuffPos: usize,
    inBuffTarget: usize,
    outBuff: *mut c_void,
    outBuffSize: usize,
    outBuffContentSize: usize,
    outBuffFlushedSize: usize,
    streamStage: c_uint,
    frameEnded: c_uint,
    expectedInBuffer: ZSTD_inBuffer,
    stableIn_notConsumed: usize,
    expectedOutBufferSize: usize,
    localDict: ZSTD_localDict,
    cdict: *const ZSTD_CDict,
    prefixDict: ZSTD_prefixDict,
    mtctx: *mut ZSTDMT_CCtx,
    traceCtx: u64,
    _blockSplitCtx: [MaybeUninit<u64>; (5280 - 3776) / 8],
    extSeqBuf: *mut ZSTD_Sequence,
    extSeqBufCapacity: usize,
}

const _: () = {
    assert!(size_of::<ZSTD_inBuffer>() == 24);
    assert!(size_of::<ZSTD_outBuffer>() == 24);
    assert!(size_of::<ZSTD_compressionParameters>() == 28);
    assert!(size_of::<ZSTD_customMem>() == 24);
    assert!(size_of::<ZSTD_CCtx_params>() == 224);
    assert!(offset_of!(ZSTD_CCtx_params, inBufferMode) == 124);
    assert!(offset_of!(ZSTD_CCtx_params, extSeqProdFunc) == 208);
    assert!(size_of::<ZSTD_CDict>() == 6080);
    assert!(offset_of!(ZSTD_CDict, dictID) == 6064);
    assert!(offset_of!(ZSTD_CDict, compressionLevel) == 6068);
    assert!(size_of::<ZSTD_CCtx>() == 5296);
    assert!(align_of::<ZSTD_CCtx>() == 8);
    assert!(offset_of!(ZSTD_CCtx, requestedParams) == 16);
    assert!(offset_of!(ZSTD_CCtx, appliedParams) == 240);
    assert!(offset_of!(ZSTD_CCtx, blockSizeMax) == 776);
    assert!(offset_of!(ZSTD_CCtx, customMem) == 896);
    assert!(offset_of!(ZSTD_CCtx, inToCompress) == 3584);
    assert!(offset_of!(ZSTD_CCtx, streamStage) == 3640);
    assert!(offset_of!(ZSTD_CCtx, expectedInBuffer) == 3648);
    assert!(offset_of!(ZSTD_CCtx, localDict) == 3688);
    assert!(offset_of!(ZSTD_CCtx, prefixDict) == 3736);
    assert!(offset_of!(ZSTD_CCtx, mtctx) == 3760);
    assert!(offset_of!(ZSTD_CCtx, traceCtx) == 3768);
    assert!(offset_of!(ZSTD_CCtx, extSeqBuf) == 5280);
};

global_asm!(
    r#"
    .pushsection .text.zstd_encoder_trace_begin,"ax",@progbits
    .weak ZSTD_trace_compress_begin
    .globl zstd_encoder_trace_begin
    .hidden zstd_encoder_trace_begin
    .type zstd_encoder_trace_begin,@function
zstd_encoder_trace_begin:
    mov rax, qword ptr [rip + ZSTD_trace_compress_begin@GOTPCREL]
    test rax, rax
    je 1f
    jmp rax
1:
    ret
    .size zstd_encoder_trace_begin, .-zstd_encoder_trace_begin
    .popsection
"#
);

extern "C" {
    fn zstd_encoder_trace_begin(cctx: *const ZSTD_CCtx) -> u64;
    fn ZSTDMT_compressStream_generic(
        mtctx: *mut ZSTDMT_CCtx,
        output: *mut ZSTD_outBuffer,
        input: *mut ZSTD_inBuffer,
        endOp: c_uint,
    ) -> usize;
    fn ZSTDMT_createCCtx_advanced(
        nbWorkers: c_uint,
        customMem: ZSTD_customMem,
        pool: *mut ZSTD_threadPool,
    ) -> *mut ZSTDMT_CCtx;
    fn ZSTDMT_initCStream_internal(
        mtctx: *mut ZSTDMT_CCtx,
        dict: *const c_void,
        dictSize: usize,
        dictContentType: c_uint,
        cdict: *const ZSTD_CDict,
        params: ZSTD_CCtx_params,
        pledgedSrcSize: u64,
    ) -> usize;
    fn ZSTDMT_isFrameEnded(mtctx: *const ZSTDMT_CCtx) -> c_uint;
    fn ZSTDMT_nextInputSizeHint(mtctx: *const ZSTDMT_CCtx) -> usize;
    fn ZSTDMT_updateCParams_whileCompressing(
        mtctx: *mut ZSTDMT_CCtx,
        params: *const ZSTD_CCtx_params,
    );
    fn ZSTD_CCtx_reset(cctx: *mut ZSTD_CCtx, reset: c_uint) -> usize;
    fn ZSTD_CCtx_trace(cctx: *mut ZSTD_CCtx, extraCSize: usize);
    fn ZSTD_compressBegin_internal(
        cctx: *mut ZSTD_CCtx,
        dict: *const c_void,
        dictSize: usize,
        dictContentType: c_uint,
        dtlm: c_uint,
        cdict: *const ZSTD_CDict,
        params: *const ZSTD_CCtx_params,
        pledgedSrcSize: u64,
        zbuff: c_uint,
    ) -> usize;
    fn ZSTD_compressStream_generic(
        cctx: *mut ZSTD_CCtx,
        output: *mut ZSTD_outBuffer,
        input: *mut ZSTD_inBuffer,
        endOp: c_uint,
    ) -> usize;
    fn ZSTD_getCParamMode(
        cdict: *const ZSTD_CDict,
        params: *const ZSTD_CCtx_params,
        pledgedSrcSize: u64,
    ) -> c_uint;
    fn ZSTD_getCParamsFromCCtxParams(
        params: *const ZSTD_CCtx_params,
        srcSizeHint: u64,
        dictSize: usize,
        mode: c_uint,
    ) -> ZSTD_compressionParameters;
    fn ZSTD_initLocalDict(cctx: *mut ZSTD_CCtx) -> usize;
    fn ZSTD_nextInputSizeHint(cctx: *const ZSTD_CCtx) -> usize;
    fn ZSTD_resolveBlockSplitterMode(
        mode: c_uint,
        params: *const ZSTD_compressionParameters,
    ) -> c_uint;
    fn ZSTD_resolveEnableLdm(
        mode: c_uint,
        params: *const ZSTD_compressionParameters,
    ) -> c_uint;
    fn ZSTD_resolveExternalRepcodeSearch(mode: c_uint, level: c_int) -> c_uint;
    fn ZSTD_resolveExternalSequenceValidation(mode: c_int) -> c_int;
    fn ZSTD_resolveMaxBlockSize(maxBlockSize: usize) -> usize;
    fn ZSTD_resolveRowMatchFinderMode(
        mode: c_uint,
        params: *const ZSTD_compressionParameters,
    ) -> c_uint;
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_nextInputSizeHint_MTorST(cctx: *const ZSTD_CCtx) -> usize {
    if (*cctx).appliedParams.nbWorkers >= 1 {
        ZSTDMT_nextInputSizeHint((*cctx).mtctx)
    } else {
        ZSTD_nextInputSizeHint(cctx)
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressStream(
    cctx: *mut ZSTD_CCtx,
    output: *mut ZSTD_outBuffer,
    input: *mut ZSTD_inBuffer,
) -> usize {
    let result = ZSTD_compressStream2(cctx, output, input, CONTINUE);
    if is_error(result) {
        return result;
    }
    ZSTD_nextInputSizeHint_MTorST(cctx)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_setBufferExpectations(
    cctx: *mut ZSTD_CCtx,
    output: *const ZSTD_outBuffer,
    input: *const ZSTD_inBuffer,
) {
    if (*cctx).appliedParams.inBufferMode == STABLE {
        (*cctx).expectedInBuffer = *input;
    }
    if (*cctx).appliedParams.outBufferMode == STABLE {
        (*cctx).expectedOutBufferSize = (*output).size.wrapping_sub((*output).pos);
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_checkBufferStability(
    cctx: *const ZSTD_CCtx,
    output: *const ZSTD_outBuffer,
    input: *const ZSTD_inBuffer,
    _endOp: c_uint,
) -> usize {
    if (*cctx).appliedParams.inBufferMode == STABLE {
        let expected = (*cctx).expectedInBuffer;
        if expected.src != (*input).src || expected.pos != (*input).pos {
            return ERR_STABILITY;
        }
    }
    if (*cctx).appliedParams.outBufferMode == STABLE
        && (*cctx).expectedOutBufferSize != (*output).size.wrapping_sub((*output).pos)
    {
        return ERR_STABILITY;
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtx_init_compressStream2(
    cctx: *mut ZSTD_CCtx,
    endOp: c_uint,
    inSize: usize,
) -> usize {
    let mut params = (*cctx).requestedParams;
    let prefix = (*cctx).prefixDict;
    let result = ZSTD_initLocalDict(cctx);
    if is_error(result) {
        return result;
    }
    write_bytes(addr_of_mut!((*cctx).prefixDict), 0, 1);

    let cdict = (*cctx).cdict;
    if !cdict.is_null() && (*cctx).localDict.cdict.is_null() {
        params.compressionLevel = (*cdict).compressionLevel;
    }
    if endOp == END {
        (*cctx).pledgedSrcSizePlusOne = (inSize as u64).wrapping_add(1);
    }
    let pledged = (*cctx).pledgedSrcSizePlusOne.wrapping_sub(1);
    let dictSize = if !prefix.dict.is_null() {
        prefix.dictSize
    } else if !cdict.is_null() {
        (*cdict).dictContentSize
    } else {
        0
    };
    let mode = ZSTD_getCParamMode(cdict, &params, pledged);
    params.cParams = ZSTD_getCParamsFromCCtxParams(&params, pledged, dictSize, mode);

    params.postBlockSplitter =
        ZSTD_resolveBlockSplitterMode(params.postBlockSplitter, &params.cParams);
    params.ldmParams.enableLdm =
        ZSTD_resolveEnableLdm(params.ldmParams.enableLdm, &params.cParams);
    params.useRowMatchFinder =
        ZSTD_resolveRowMatchFinderMode(params.useRowMatchFinder, &params.cParams);
    params.validateSequences = ZSTD_resolveExternalSequenceValidation(params.validateSequences);
    params.maxBlockSize = ZSTD_resolveMaxBlockSize(params.maxBlockSize);
    params.searchForExternalRepcodes =
        ZSTD_resolveExternalRepcodeSearch(params.searchForExternalRepcodes, params.compressionLevel);

    if params.extSeqProdFunc.is_some() && params.nbWorkers >= 1 {
        return ERR_COMBINATION;
    }
    if pledged <= MT_JOB_SIZE_MIN {
        params.nbWorkers = 0;
    }

    if params.nbWorkers > 0 {
        (*cctx).traceCtx = zstd_encoder_trace_begin(cctx);
        if (*cctx).mtctx.is_null() {
            (*cctx).mtctx = ZSTDMT_createCCtx_advanced(
                params.nbWorkers as c_uint,
                (*cctx).customMem,
                (*cctx).pool,
            );
            if (*cctx).mtctx.is_null() {
                return ERR_ALLOCATION;
            }
        }
        let result = ZSTDMT_initCStream_internal(
            (*cctx).mtctx,
            prefix.dict,
            prefix.dictSize,
            prefix.dictContentType,
            (*cctx).cdict,
            params,
            (*cctx).pledgedSrcSizePlusOne.wrapping_sub(1),
        );
        if is_error(result) {
            return result;
        }
        let cdict = (*cctx).cdict;
        if cdict.is_null() {
            (*cctx).dictID = 0;
            (*cctx).dictContentSize = prefix.dictSize;
        } else {
            (*cctx).dictID = (*cdict).dictID;
            (*cctx).dictContentSize = (*cdict).dictContentSize;
        }
        (*cctx).consumedSrcSize = 0;
        (*cctx).producedCSize = 0;
        (*cctx).streamStage = STREAM_LOAD;
        (*cctx).appliedParams = params;
    } else {
        let result = ZSTD_compressBegin_internal(
            cctx,
            prefix.dict,
            prefix.dictSize,
            prefix.dictContentType,
            DICT_TABLE_LOAD_FAST,
            cdict,
            &params,
            pledged,
            BUFFERED_POLICY,
        );
        if is_error(result) {
            return result;
        }
        (*cctx).inToCompress = 0;
        (*cctx).inBuffPos = 0;
        (*cctx).inBuffTarget = if (*cctx).appliedParams.inBufferMode == BUFFERED {
            let blockSize = (*cctx).blockSizeMax;
            blockSize.wrapping_add((blockSize as u64 == pledged) as usize)
        } else {
            0
        };
        (*cctx).outBuffContentSize = 0;
        (*cctx).outBuffFlushedSize = 0;
        (*cctx).streamStage = STREAM_LOAD;
        (*cctx).frameEnded = 0;
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressStream2(
    cctx: *mut ZSTD_CCtx,
    output: *mut ZSTD_outBuffer,
    input: *mut ZSTD_inBuffer,
    endOp: c_uint,
) -> usize {
    if (*output).pos > (*output).size {
        return ERR_DST_SIZE;
    }
    if (*input).pos > (*input).size {
        return ERR_SRC_SIZE;
    }
    if endOp > END {
        return ERR_PARAMETER;
    }

    if (*cctx).streamStage == STREAM_INIT {
        let inputSize = (*input).size - (*input).pos;
        let pending = (*cctx).stableIn_notConsumed;
        let totalInputSize = inputSize.wrapping_add(pending);
        let stableInput = (*cctx).requestedParams.inBufferMode == STABLE;
        if pending != 0
            && (!stableInput
                || (*input).src != (*cctx).expectedInBuffer.src
                || (*input).pos != (*cctx).expectedInBuffer.size)
        {
            return ERR_STABILITY;
        }
        if stableInput && endOp == CONTINUE && totalInputSize < BLOCK_SIZE_MAX {
            (*input).pos = (*input).size;
            (*cctx).expectedInBuffer = *input;
            (*cctx).stableIn_notConsumed = totalInputSize;
            return if (*cctx).requestedParams.format == 0 { 6 } else { 2 };
        }
        let result = ZSTD_CCtx_init_compressStream2(cctx, endOp, totalInputSize);
        if is_error(result) {
            return result;
        }
        ZSTD_setBufferExpectations(cctx, output, input);
    }

    let result = ZSTD_checkBufferStability(cctx, output, input, endOp);
    if is_error(result) {
        return result;
    }

    if (*cctx).appliedParams.nbWorkers > 0 {
        if (*cctx).pledgedSrcSizePlusOne != 0 && ZSTDMT_isFrameEnded((*cctx).mtctx) == 0 {
            let actualPlusOne = (*cctx)
                .consumedSrcSize
                .wrapping_add((*cctx).stableIn_notConsumed as u64)
                .wrapping_add((*input).size.wrapping_sub((*input).pos) as u64)
                .wrapping_add(1);
            if actualPlusOne > (*cctx).pledgedSrcSizePlusOne
                || (endOp == END && actualPlusOne != (*cctx).pledgedSrcSizePlusOne)
            {
                return ERR_SRC_SIZE;
            }
        }
        if (*cctx).cParamsChanged != 0 {
            ZSTDMT_updateCParams_whileCompressing((*cctx).mtctx, addr_of!((*cctx).requestedParams));
            (*cctx).cParamsChanged = 0;
        }
        if (*cctx).stableIn_notConsumed != 0 {
            (*input).pos = (*input).pos.wrapping_sub((*cctx).stableIn_notConsumed);
            (*cctx).stableIn_notConsumed = 0;
        }

        let flushMin = loop {
            let ipos = (*input).pos;
            let opos = (*output).pos;
            let remaining = ZSTDMT_compressStream_generic((*cctx).mtctx, output, input, endOp);
            (*cctx).consumedSrcSize = (*cctx)
                .consumedSrcSize
                .wrapping_add((*input).pos.wrapping_sub(ipos) as u64);
            (*cctx).producedCSize = (*cctx)
                .producedCSize
                .wrapping_add((*output).pos.wrapping_sub(opos) as u64);

            let failed = is_error(remaining);
            if failed || (endOp == END && remaining == 0) {
                if remaining == 0 {
                    ZSTD_CCtx_trace(cctx, 0);
                }
                ZSTD_CCtx_reset(cctx, RESET_SESSION_ONLY);
            }
            if failed {
                return remaining;
            }
            if endOp == CONTINUE {
                if (*input).pos != ipos
                    || (*output).pos != opos
                    || (*input).pos == (*input).size
                    || (*output).pos == (*output).size
                {
                    break remaining;
                }
            } else if remaining == 0 || (*output).pos == (*output).size {
                break remaining;
            }
        };
        ZSTD_setBufferExpectations(cctx, output, input);
        return flushMin;
    }

    let result = ZSTD_compressStream_generic(cctx, output, input, endOp);
    if is_error(result) {
        return result;
    }
    ZSTD_setBufferExpectations(cctx, output, input);
    (*cctx)
        .outBuffContentSize
        .wrapping_sub((*cctx).outBuffFlushedSize)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressStream2_simpleArgs(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    dstCapacity: usize,
    dstPos: *mut usize,
    src: *const c_void,
    srcSize: usize,
    srcPos: *mut usize,
    endOp: c_uint,
) -> usize {
    let mut output = ZSTD_outBuffer {
        dst,
        size: dstCapacity,
        pos: *dstPos,
    };
    let mut input = ZSTD_inBuffer {
        src,
        size: srcSize,
        pos: *srcPos,
    };
    let result = ZSTD_compressStream2(cctx, &mut output, &mut input, endOp);
    *dstPos = output.pos;
    *srcPos = input.pos;
    result
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compress2(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    dstCapacity: usize,
    src: *const c_void,
    srcSize: usize,
) -> usize {
    let originalInBufferMode = (*cctx).requestedParams.inBufferMode;
    let originalOutBufferMode = (*cctx).requestedParams.outBufferMode;
    ZSTD_CCtx_reset(cctx, RESET_SESSION_ONLY);

    (*cctx).requestedParams.inBufferMode = STABLE;
    (*cctx).requestedParams.outBufferMode = STABLE;
    let mut oPos = 0;
    let mut iPos = 0;
    let result = ZSTD_compressStream2_simpleArgs(
        cctx,
        dst,
        dstCapacity,
        &mut oPos,
        src,
        srcSize,
        &mut iPos,
        END,
    );
    (*cctx).requestedParams.inBufferMode = originalInBufferMode;
    (*cctx).requestedParams.outBufferMode = originalOutBufferMode;

    if is_error(result) {
        return result;
    }
    if result != 0 {
        return ERR_DST_SIZE;
    }
    oPos
}

#[no_mangle]
pub extern "C" fn ZSTD_validateSequence(
    offBase: c_uint,
    matchLength: c_uint,
    minMatch: c_uint,
    posInSrc: usize,
    windowLog: c_uint,
    dictSize: usize,
    useSequenceProducer: c_int,
) -> usize {
    let windowSize = 1u32.wrapping_shl(windowLog) as usize;
    let offsetBound = if posInSrc > windowSize {
        windowSize
    } else {
        posInSrc.wrapping_add(dictSize)
    };
    let minLength = if minMatch == 3 || useSequenceProducer != 0 {
        3
    } else {
        4
    };
    if offBase as usize > offsetBound.wrapping_add(3) || matchLength < minLength {
        return ERR_SEQUENCE;
    }
    0
}
