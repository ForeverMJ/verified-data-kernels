#![crate_type = "staticlib"]
#![allow(non_camel_case_types, non_snake_case)]

use std::ffi::{c_int, c_uint, c_void};
use std::mem::{offset_of, size_of, MaybeUninit};
use std::ptr::{self, addr_of_mut};

const BLOCK_SIZE_MAX: usize = 1 << 17;
const BLOCK_HEADER_SIZE: usize = 3;
const CHECKSUM_SIZE: usize = 4;
const CONTENT_SIZE_UNKNOWN: u64 = u64::MAX;

const RESET_SESSION_ONLY: c_uint = 1;
const C_COMPRESSION_LEVEL: c_uint = 100;

const BUFFERED: c_uint = 0;
const STABLE: c_uint = 1;

const STREAM_INIT: c_uint = 0;
const STREAM_LOAD: c_uint = 1;
const STREAM_FLUSH: c_uint = 2;

const CONTINUE: c_uint = 0;
const FLUSH: c_uint = 1;
const END: c_uint = 2;

const NO_ATTACH_DICT: c_uint = 0;
const ATTACH_DICT: c_uint = 1;

const fn error(code: usize) -> usize {
    0usize.wrapping_sub(code)
}

#[inline]
fn is_error(result: usize) -> bool {
    result > error(120)
}

macro_rules! return_if_error {
    ($expression:expr) => {{
        let result = $expression;
        if is_error(result) {
            return result;
        }
    }};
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
pub struct ZSTD_customMem {
    pub customAlloc: Option<unsafe extern "C" fn(*mut c_void, usize) -> *mut c_void>,
    pub customFree: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    pub opaque: *mut c_void,
}

#[repr(C, align(8))]
pub struct ZSTD_CDict {
    _companion_state: [MaybeUninit<u8>; 6080],
}

#[repr(C, align(8))]
pub struct ZSTD_CCtx_params {
    _before_frame_params: [MaybeUninit<u8>; 32],
    fParams: ZSTD_frameParameters,
    _before_buffer_modes: [MaybeUninit<u8>; 80],
    inBufferMode: c_uint,
    outBufferMode: c_uint,
    _after_buffer_modes: [MaybeUninit<u8>; 92],
}

#[repr(C, align(8))]
pub struct ZSTD_CCtx {
    _before_params: [MaybeUninit<u8>; 16],
    requestedParams: ZSTD_CCtx_params,
    appliedParams: ZSTD_CCtx_params,
    _before_block_size: [MaybeUninit<u8>; 312],
    blockSizeMax: usize,
    _before_stream_buffers: [MaybeUninit<u8>; 2784],
    inBuff: *mut u8,
    inBuffSize: usize,
    inToCompress: usize,
    inBuffPos: usize,
    inBuffTarget: usize,
    outBuff: *mut u8,
    outBuffSize: usize,
    outBuffContentSize: usize,
    outBuffFlushedSize: usize,
    streamStage: c_uint,
    frameEnded: c_uint,
    _expected_input: [MaybeUninit<u8>; 24],
    stableIn_notConsumed: usize,
    _after_stable_input: [MaybeUninit<u8>; 1616],
}

pub type ZSTD_CStream = ZSTD_CCtx;

#[repr(C)]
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

const _: () = {
    assert!(size_of::<ZSTD_compressionParameters>() == 28);
    assert!(size_of::<ZSTD_frameParameters>() == 12);
    assert!(size_of::<ZSTD_parameters>() == 40);
    assert!(offset_of!(ZSTD_parameters, fParams) == 28);
    assert!(size_of::<ZSTD_customMem>() == 24);
    assert!(size_of::<ZSTD_CCtx_params>() == 224);
    assert!(offset_of!(ZSTD_CCtx_params, fParams) == 32);
    assert!(offset_of!(ZSTD_CCtx_params, inBufferMode) == 124);
    assert!(offset_of!(ZSTD_CCtx_params, outBufferMode) == 128);
    assert!(size_of::<ZSTD_CCtx>() == 5296);
    assert!(offset_of!(ZSTD_CCtx, requestedParams) == 16);
    assert!(offset_of!(ZSTD_CCtx, appliedParams) == 240);
    assert!(offset_of!(ZSTD_CCtx, blockSizeMax) == 776);
    assert!(offset_of!(ZSTD_CCtx, inBuff) == 3568);
    assert!(offset_of!(ZSTD_CCtx, outBuff) == 3608);
    assert!(offset_of!(ZSTD_CCtx, streamStage) == 3640);
    assert!(offset_of!(ZSTD_CCtx, stableIn_notConsumed) == 3672);
    assert!(size_of::<ZSTD_inBuffer>() == 24);
    assert!(size_of::<ZSTD_outBuffer>() == 24);
};

extern "C" {
    fn ZSTD_CCtxParams_setZstdParams(
        params: *mut ZSTD_CCtx_params,
        zstd_params: *const ZSTD_parameters,
    );
    fn ZSTD_CCtx_loadDictionary(
        cctx: *mut ZSTD_CCtx,
        dict: *const c_void,
        dict_size: usize,
    ) -> usize;
    fn ZSTD_CCtx_refCDict(cctx: *mut ZSTD_CCtx, cdict: *const ZSTD_CDict) -> usize;
    fn ZSTD_CCtx_reset(cctx: *mut ZSTD_CCtx, directive: c_uint) -> usize;
    fn ZSTD_CCtx_setParameter(cctx: *mut ZSTD_CCtx, param: c_uint, value: c_int) -> usize;
    fn ZSTD_CCtx_setPledgedSrcSize(cctx: *mut ZSTD_CCtx, pledged_src_size: u64) -> usize;
    fn ZSTD_checkCParams(params: ZSTD_compressionParameters) -> usize;
    fn ZSTD_compressBegin_usingCDict_internal(
        cctx: *mut ZSTD_CCtx,
        cdict: *const ZSTD_CDict,
        f_params: ZSTD_frameParameters,
        pledged_src_size: u64,
    ) -> usize;
    fn ZSTD_compressBound(src_size: usize) -> usize;
    fn ZSTD_compressContinue_public(
        cctx: *mut ZSTD_CCtx,
        dst: *mut c_void,
        dst_capacity: usize,
        src: *const c_void,
        src_size: usize,
    ) -> usize;
    fn ZSTD_compressEnd_public(
        cctx: *mut ZSTD_CCtx,
        dst: *mut c_void,
        dst_capacity: usize,
        src: *const c_void,
        src_size: usize,
    ) -> usize;
    fn ZSTD_createCCtx_advanced(custom_mem: ZSTD_customMem) -> *mut ZSTD_CCtx;
    fn ZSTD_freeCCtx(cctx: *mut ZSTD_CCtx) -> usize;
    fn ZSTD_initStaticCCtx(workspace: *mut c_void, workspace_size: usize) -> *mut ZSTD_CCtx;
    fn ZSTD_shouldAttachDict(
        cdict: *const ZSTD_CDict,
        params: *const ZSTD_CCtx_params,
        pledged_src_size: u64,
    ) -> c_int;
    fn memcpy(dst: *mut c_void, src: *const c_void, size: usize) -> *mut c_void;
}

#[no_mangle]
pub extern "C" fn ZSTD_CStreamInSize() -> usize {
    BLOCK_SIZE_MAX
}

#[no_mangle]
pub extern "C" fn ZSTD_CStreamOutSize() -> usize {
    unsafe { ZSTD_compressBound(BLOCK_SIZE_MAX) + BLOCK_HEADER_SIZE + CHECKSUM_SIZE }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressBegin_usingCDict(
    cctx: *mut ZSTD_CCtx,
    cdict: *const ZSTD_CDict,
) -> usize {
    ZSTD_compressBegin_usingCDict_deprecated(cctx, cdict)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressBegin_usingCDict_advanced(
    cctx: *mut ZSTD_CCtx,
    cdict: *const ZSTD_CDict,
    f_params: ZSTD_frameParameters,
    pledged_src_size: u64,
) -> usize {
    ZSTD_compressBegin_usingCDict_internal(cctx, cdict, f_params, pledged_src_size)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressBegin_usingCDict_deprecated(
    cctx: *mut ZSTD_CCtx,
    cdict: *const ZSTD_CDict,
) -> usize {
    let f_params = ZSTD_frameParameters {
        contentSizeFlag: 0,
        checksumFlag: 0,
        noDictIDFlag: 0,
    };
    ZSTD_compressBegin_usingCDict_internal(cctx, cdict, f_params, CONTENT_SIZE_UNKNOWN)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compress_usingCDict_internal(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    dst_capacity: usize,
    src: *const c_void,
    src_size: usize,
    cdict: *const ZSTD_CDict,
    f_params: ZSTD_frameParameters,
) -> usize {
    return_if_error!(ZSTD_compressBegin_usingCDict_internal(
        cctx,
        cdict,
        f_params,
        src_size as u64,
    ));
    ZSTD_compressEnd_public(cctx, dst, dst_capacity, src, src_size)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compress_usingCDict_advanced(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    dst_capacity: usize,
    src: *const c_void,
    src_size: usize,
    cdict: *const ZSTD_CDict,
    f_params: ZSTD_frameParameters,
) -> usize {
    ZSTD_compress_usingCDict_internal(cctx, dst, dst_capacity, src, src_size, cdict, f_params)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compress_usingCDict(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    dst_capacity: usize,
    src: *const c_void,
    src_size: usize,
    cdict: *const ZSTD_CDict,
) -> usize {
    let f_params = ZSTD_frameParameters {
        contentSizeFlag: 1,
        checksumFlag: 0,
        noDictIDFlag: 0,
    };
    ZSTD_compress_usingCDict_internal(cctx, dst, dst_capacity, src, src_size, cdict, f_params)
}

#[no_mangle]
pub extern "C" fn ZSTD_createCStream() -> *mut ZSTD_CStream {
    unsafe {
        ZSTD_createCStream_advanced(ZSTD_customMem {
            customAlloc: None,
            customFree: None,
            opaque: ptr::null_mut(),
        })
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_createCStream_advanced(
    custom_mem: ZSTD_customMem,
) -> *mut ZSTD_CStream {
    ZSTD_createCCtx_advanced(custom_mem)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_initStaticCStream(
    workspace: *mut c_void,
    workspace_size: usize,
) -> *mut ZSTD_CStream {
    ZSTD_initStaticCCtx(workspace, workspace_size)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_freeCStream(zcs: *mut ZSTD_CStream) -> usize {
    ZSTD_freeCCtx(zcs)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_getCParamMode(
    cdict: *const ZSTD_CDict,
    params: *const ZSTD_CCtx_params,
    pledged_src_size: u64,
) -> c_uint {
    if !cdict.is_null() && ZSTD_shouldAttachDict(cdict, params, pledged_src_size) != 0 {
        ATTACH_DICT
    } else {
        NO_ATTACH_DICT
    }
}

#[inline]
fn legacy_pledged_size(pss: u64) -> u64 {
    if pss == 0 {
        CONTENT_SIZE_UNKNOWN
    } else {
        pss
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_resetCStream(zcs: *mut ZSTD_CStream, pss: u64) -> usize {
    return_if_error!(ZSTD_CCtx_reset(zcs, RESET_SESSION_ONLY));
    return_if_error!(ZSTD_CCtx_setPledgedSrcSize(zcs, legacy_pledged_size(pss)));
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_initCStream_internal(
    zcs: *mut ZSTD_CStream,
    dict: *const c_void,
    dict_size: usize,
    cdict: *const ZSTD_CDict,
    params: *const ZSTD_CCtx_params,
    pledged_src_size: u64,
) -> usize {
    return_if_error!(ZSTD_CCtx_reset(zcs, RESET_SESSION_ONLY));
    return_if_error!(ZSTD_CCtx_setPledgedSrcSize(zcs, pledged_src_size));
    ptr::copy(params, addr_of_mut!((*zcs).requestedParams), 1);
    if dict.is_null() {
        return_if_error!(ZSTD_CCtx_refCDict(zcs, cdict));
    } else {
        return_if_error!(ZSTD_CCtx_loadDictionary(zcs, dict, dict_size));
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_initCStream_usingCDict_advanced(
    zcs: *mut ZSTD_CStream,
    cdict: *const ZSTD_CDict,
    f_params: ZSTD_frameParameters,
    pledged_src_size: u64,
) -> usize {
    return_if_error!(ZSTD_CCtx_reset(zcs, RESET_SESSION_ONLY));
    return_if_error!(ZSTD_CCtx_setPledgedSrcSize(zcs, pledged_src_size));
    (*zcs).requestedParams.fParams = f_params;
    return_if_error!(ZSTD_CCtx_refCDict(zcs, cdict));
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_initCStream_usingCDict(
    zcs: *mut ZSTD_CStream,
    cdict: *const ZSTD_CDict,
) -> usize {
    return_if_error!(ZSTD_CCtx_reset(zcs, RESET_SESSION_ONLY));
    return_if_error!(ZSTD_CCtx_refCDict(zcs, cdict));
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_initCStream_advanced(
    zcs: *mut ZSTD_CStream,
    dict: *const c_void,
    dict_size: usize,
    params: ZSTD_parameters,
    pss: u64,
) -> usize {
    let pledged_src_size = if params.fParams.contentSizeFlag == 0 {
        legacy_pledged_size(pss)
    } else {
        pss
    };
    return_if_error!(ZSTD_CCtx_reset(zcs, RESET_SESSION_ONLY));
    return_if_error!(ZSTD_CCtx_setPledgedSrcSize(zcs, pledged_src_size));
    return_if_error!(ZSTD_checkCParams(params.cParams));
    ZSTD_CCtxParams_setZstdParams(addr_of_mut!((*zcs).requestedParams), &params);
    return_if_error!(ZSTD_CCtx_loadDictionary(zcs, dict, dict_size));
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_initCStream_usingDict(
    zcs: *mut ZSTD_CStream,
    dict: *const c_void,
    dict_size: usize,
    compression_level: c_int,
) -> usize {
    return_if_error!(ZSTD_CCtx_reset(zcs, RESET_SESSION_ONLY));
    return_if_error!(ZSTD_CCtx_setParameter(zcs, C_COMPRESSION_LEVEL, compression_level));
    return_if_error!(ZSTD_CCtx_loadDictionary(zcs, dict, dict_size));
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_initCStream_srcSize(
    zcs: *mut ZSTD_CStream,
    compression_level: c_int,
    pss: u64,
) -> usize {
    return_if_error!(ZSTD_initCStream(zcs, compression_level));
    return_if_error!(ZSTD_CCtx_setPledgedSrcSize(zcs, legacy_pledged_size(pss)));
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_initCStream(
    zcs: *mut ZSTD_CStream,
    compression_level: c_int,
) -> usize {
    return_if_error!(ZSTD_CCtx_reset(zcs, RESET_SESSION_ONLY));
    return_if_error!(ZSTD_CCtx_refCDict(zcs, ptr::null()));
    return_if_error!(ZSTD_CCtx_setParameter(zcs, C_COMPRESSION_LEVEL, compression_level));
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_nextInputSizeHint(cctx: *const ZSTD_CCtx) -> usize {
    if (*cctx).appliedParams.inBufferMode == STABLE {
        return (*cctx).blockSizeMax.wrapping_sub((*cctx).stableIn_notConsumed);
    }
    let hint = (*cctx).inBuffTarget.wrapping_sub((*cctx).inBuffPos);
    if hint == 0 {
        (*cctx).blockSizeMax
    } else {
        hint
    }
}

#[inline]
fn distance(end: *const u8, start: *const u8) -> usize {
    end.addr().wrapping_sub(start.addr())
}

#[inline]
unsafe fn limit_copy(dst: *mut u8, dst_capacity: usize, src: *const u8, src_size: usize) -> usize {
    let length = dst_capacity.min(src_size);
    if length != 0 {
        memcpy(dst.cast(), src.cast(), length);
    }
    length
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressStream_generic(
    zcs: *mut ZSTD_CStream,
    output: *mut ZSTD_outBuffer,
    input: *mut ZSTD_inBuffer,
    flush_mode: c_uint,
) -> usize {
    let istart = (*input).src.cast::<u8>();
    let iend = if istart.is_null() {
        istart
    } else {
        istart.wrapping_add((*input).size)
    };
    let mut ip = if istart.is_null() {
        istart
    } else {
        istart.wrapping_add((*input).pos)
    };
    let ostart = (*output).dst.cast::<u8>();
    let oend = if ostart.is_null() {
        ostart
    } else {
        ostart.wrapping_add((*output).size)
    };
    let mut op = if ostart.is_null() {
        ostart
    } else {
        ostart.wrapping_add((*output).pos)
    };

    if (*zcs).appliedParams.inBufferMode == STABLE {
        let deferred = (*zcs).stableIn_notConsumed;
        (*input).pos = (*input).pos.wrapping_sub(deferred);
        if !ip.is_null() {
            ip = ip.wrapping_sub(deferred);
        }
        (*zcs).stableIn_notConsumed = 0;
    }

    loop {
        match (*zcs).streamStage {
            STREAM_INIT => return error(62),
            STREAM_LOAD => {
                if flush_mode == END
                    && (distance(oend, op) >= ZSTD_compressBound(distance(iend, ip))
                        || (*zcs).appliedParams.outBufferMode == STABLE)
                    && (*zcs).inBuffPos == 0
                {
                    let compressed = ZSTD_compressEnd_public(
                        zcs,
                        op.cast(),
                        distance(oend, op),
                        ip.cast(),
                        distance(iend, ip),
                    );
                    return_if_error!(compressed);
                    ip = iend;
                    op = op.wrapping_add(compressed);
                    (*zcs).frameEnded = 1;
                    ZSTD_CCtx_reset(zcs, RESET_SESSION_ONLY);
                    break;
                }

                if (*zcs).appliedParams.inBufferMode == BUFFERED {
                    let to_load = (*zcs).inBuffTarget.wrapping_sub((*zcs).inBuffPos);
                    let loaded = limit_copy(
                        (*zcs).inBuff.wrapping_add((*zcs).inBuffPos),
                        to_load,
                        ip,
                        distance(iend, ip),
                    );
                    (*zcs).inBuffPos = (*zcs).inBuffPos.wrapping_add(loaded);
                    if !ip.is_null() {
                        ip = ip.wrapping_add(loaded);
                    }
                    if flush_mode == CONTINUE && (*zcs).inBuffPos < (*zcs).inBuffTarget {
                        break;
                    }
                    if flush_mode == FLUSH && (*zcs).inBuffPos == (*zcs).inToCompress {
                        break;
                    }
                } else {
                    let remaining = distance(iend, ip);
                    if flush_mode == CONTINUE && remaining < (*zcs).blockSizeMax {
                        (*zcs).stableIn_notConsumed = remaining;
                        ip = iend;
                        break;
                    }
                    if flush_mode == FLUSH && ip == iend {
                        break;
                    }
                }

                let input_buffered = (*zcs).appliedParams.inBufferMode == BUFFERED;
                let input_size = if input_buffered {
                    (*zcs).inBuffPos.wrapping_sub((*zcs).inToCompress)
                } else {
                    distance(iend, ip).min((*zcs).blockSizeMax)
                };
                let output_space = distance(oend, op);
                let (c_dst, c_capacity) = if output_space >= ZSTD_compressBound(input_size)
                    || (*zcs).appliedParams.outBufferMode == STABLE
                {
                    (op, output_space)
                } else {
                    ((*zcs).outBuff, (*zcs).outBuffSize)
                };

                let (c_src, last_block) = if input_buffered {
                    (
                        (*zcs).inBuff.wrapping_add((*zcs).inToCompress).cast_const(),
                        flush_mode == END && ip == iend,
                    )
                } else {
                    (ip, flush_mode == END && ip.wrapping_add(input_size) == iend)
                };
                let compressed = if last_block {
                    ZSTD_compressEnd_public(
                        zcs, c_dst.cast(), c_capacity, c_src.cast(), input_size,
                    )
                } else {
                    ZSTD_compressContinue_public(
                        zcs, c_dst.cast(), c_capacity, c_src.cast(), input_size,
                    )
                };
                if !input_buffered && !ip.is_null() {
                    ip = ip.wrapping_add(input_size);
                }
                return_if_error!(compressed);
                (*zcs).frameEnded = last_block as c_uint;

                if input_buffered {
                    (*zcs).inBuffTarget = (*zcs).inBuffPos.wrapping_add((*zcs).blockSizeMax);
                    if (*zcs).inBuffTarget > (*zcs).inBuffSize {
                        (*zcs).inBuffPos = 0;
                        (*zcs).inBuffTarget = (*zcs).blockSizeMax;
                    }
                    (*zcs).inToCompress = (*zcs).inBuffPos;
                }

                if c_dst == op {
                    op = op.wrapping_add(compressed);
                    if (*zcs).frameEnded != 0 {
                        ZSTD_CCtx_reset(zcs, RESET_SESSION_ONLY);
                        break;
                    }
                    continue;
                }

                (*zcs).outBuffContentSize = compressed;
                (*zcs).outBuffFlushedSize = 0;
                (*zcs).streamStage = STREAM_FLUSH;
            }
            STREAM_FLUSH => {}
            _ => continue,
        }

        let to_flush = (*zcs).outBuffContentSize.wrapping_sub((*zcs).outBuffFlushedSize);
        let flushed = limit_copy(
            op,
            distance(oend, op),
            (*zcs).outBuff.wrapping_add((*zcs).outBuffFlushedSize),
            to_flush,
        );
        if flushed != 0 {
            op = op.wrapping_add(flushed);
        }
        (*zcs).outBuffFlushedSize = (*zcs).outBuffFlushedSize.wrapping_add(flushed);
        if flushed != to_flush {
            break;
        }

        (*zcs).outBuffContentSize = 0;
        (*zcs).outBuffFlushedSize = 0;
        if (*zcs).frameEnded != 0 {
            ZSTD_CCtx_reset(zcs, RESET_SESSION_ONLY);
            break;
        }
        (*zcs).streamStage = STREAM_LOAD;
    }

    (*input).pos = distance(ip, istart);
    (*output).pos = distance(op, ostart);
    if (*zcs).frameEnded != 0 {
        0
    } else {
        ZSTD_nextInputSizeHint(zcs)
    }
}
