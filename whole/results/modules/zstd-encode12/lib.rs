#![crate_type = "staticlib"]
#![allow(non_snake_case, non_camel_case_types)]

use std::arch::global_asm;
use std::ffi::c_void;
use std::mem::{offset_of, size_of, MaybeUninit};
use std::ptr::{addr_of, addr_of_mut, null, null_mut, read_unaligned, write_unaligned};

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
pub struct ZSTD_frameParameters {
    pub contentSizeFlag: i32,
    pub checksumFlag: i32,
    pub noDictIDFlag: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_parameters {
    pub cParams: ZSTD_compressionParameters,
    pub fParams: ZSTD_frameParameters,
}

type Opaque<const N: usize> = [MaybeUninit<u8>; N];

#[repr(C, align(8))]
pub struct ZSTD_CCtx_params {
    format: u32,
    cParams: ZSTD_compressionParameters,
    fParams: ZSTD_frameParameters,
    beforeAttachDictPref: Opaque<24>,
    attachDictPref: u32,
    literalCompressionMode: u32,
    nbWorkers: i32,
    remaining: Opaque<144>,
}

#[repr(C, align(8))]
pub struct ZSTD_cwksp {
    storage: Opaque<72>,
}

#[repr(C, align(8))]
pub struct XXH64_state_t {
    storage: Opaque<88>,
}

#[repr(C, align(8))]
pub struct ldmState_t {
    storage: Opaque<2112>,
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
pub struct ZSTD_MatchState_t {
    window: ZSTD_window_t,
    remaining: Opaque<264>,
}

#[repr(C, align(8))]
pub struct ZSTD_compressedBlockState_t {
    entropy: Opaque<5616>,
    rep: [u32; 3],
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
    beforeRequestedParams: Opaque<12>,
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
    xxhState: XXH64_state_t,
    beforeLdmState: Opaque<160>,
    ldmState: ldmState_t,
    beforeBlockState: Opaque<56>,
    blockState: ZSTD_blockState_t,
    tmpWorkspace: *mut c_void,
    beforeInBuffSize: Opaque<24>,
    inBuffSize: usize,
    beforeOutBuffSize: Opaque<32>,
    outBuffSize: usize,
    beforeTraceCtx: Opaque<144>,
    traceCtx: u64,
    remaining: Opaque<1520>,
}

#[repr(C)]
pub struct ZSTD_CDict {
    dictContent: *const c_void,
    dictContentSize: usize,
    dictContentType: u32,
    beforeCompressionLevel: Opaque<6048>,
    compressionLevel: i32,
    useRowMatchFinder: u32,
}

#[repr(C)]
struct ZSTD_Trace {
    version: u32,
    streaming: i32,
    dictionaryID: u32,
    dictionaryIsCold: i32,
    dictionarySize: usize,
    uncompressedSize: usize,
    compressedSize: usize,
    params: *const ZSTD_CCtx_params,
    cctx: *const ZSTD_CCtx,
    dctx: *const c_void,
}

const _: () = {
    assert!(size_of::<ZSTD_parameters>() == 40);
    assert!(size_of::<ZSTD_CCtx_params>() == 224);
    assert!(offset_of!(ZSTD_CCtx_params, cParams) == 4);
    assert!(offset_of!(ZSTD_CCtx_params, fParams) == 32);
    assert!(offset_of!(ZSTD_CCtx_params, attachDictPref) == 68);
    assert!(offset_of!(ZSTD_CCtx_params, nbWorkers) == 76);
    assert!(size_of::<ZSTD_CCtx>() == 5296);
    assert!(offset_of!(ZSTD_CCtx, appliedParams) == 240);
    assert!(offset_of!(ZSTD_CCtx, simpleApiParams) == 464);
    assert!(offset_of!(ZSTD_CCtx, workspace) == 704);
    assert!(offset_of!(ZSTD_CCtx, xxhState) == 808);
    assert!(offset_of!(ZSTD_CCtx, ldmState) == 1056);
    assert!(offset_of!(ZSTD_CCtx, blockState) == 3224);
    assert!(offset_of!(ZSTD_CCtx, tmpWorkspace) == 3544);
    assert!(offset_of!(ZSTD_CCtx, inBuffSize) == 3576);
    assert!(offset_of!(ZSTD_CCtx, outBuffSize) == 3616);
    assert!(offset_of!(ZSTD_CCtx, traceCtx) == 3768);
    assert!(size_of::<ZSTD_CDict>() == 6080);
    assert!(offset_of!(ZSTD_CDict, compressionLevel) == 6068);
    assert!(size_of::<ZSTD_MatchState_t>() == 304);
    assert!(offset_of!(ZSTD_window_t, lowLimit) == 28);
    assert!(offset_of!(ZSTD_compressedBlockState_t, rep) == 5616);
    assert!(size_of::<ZSTD_Trace>() == 64);
};

type TraceBegin = unsafe extern "C" fn(*const ZSTD_CCtx) -> u64;
type TraceEnd = unsafe extern "C" fn(u64, *const ZSTD_Trace);

// Resolve optional ELF weak hooks without creating a strong reference from Rust.
global_asm!(
    r#"
    .pushsection .text.zstd_encoder_slice_trace_hooks,"ax",@progbits
    .weak ZSTD_trace_compress_begin
    .weak ZSTD_trace_compress_end

    .globl zstd_rust_encoder_slice_trace_begin_addr
    .hidden zstd_rust_encoder_slice_trace_begin_addr
    .type zstd_rust_encoder_slice_trace_begin_addr,@function
zstd_rust_encoder_slice_trace_begin_addr:
    mov rax, [rip + ZSTD_trace_compress_begin@GOTPCREL]
    ret
    .size zstd_rust_encoder_slice_trace_begin_addr, .-zstd_rust_encoder_slice_trace_begin_addr

    .globl zstd_rust_encoder_slice_trace_end_addr
    .hidden zstd_rust_encoder_slice_trace_end_addr
    .type zstd_rust_encoder_slice_trace_end_addr,@function
zstd_rust_encoder_slice_trace_end_addr:
    mov rax, [rip + ZSTD_trace_compress_end@GOTPCREL]
    ret
    .size zstd_rust_encoder_slice_trace_end_addr, .-zstd_rust_encoder_slice_trace_end_addr
    .popsection
"#
);

extern "C" {
    fn zstd_rust_encoder_slice_trace_begin_addr() -> Option<TraceBegin>;
    fn zstd_rust_encoder_slice_trace_end_addr() -> Option<TraceEnd>;

    fn ZSTD_CCtxParams_init_internal(
        params: *mut ZSTD_CCtx_params,
        zstd_params: *const ZSTD_parameters,
        compression_level: i32,
    );
    fn ZSTD_XXH64_digest(state: *const XXH64_state_t) -> u64;
    fn ZSTD_checkCParams(params: ZSTD_compressionParameters) -> usize;
    fn ZSTD_checkDictionaryRepCodes(rep: *const u32, dict_content_size: usize) -> usize;
    fn ZSTD_compressContinue_internal(
        cctx: *mut ZSTD_CCtx,
        dst: *mut c_void,
        dst_capacity: usize,
        src: *const c_void,
        src_size: usize,
        frame: u32,
        last_frame_chunk: u32,
    ) -> usize;
    fn ZSTD_getParams_internal(
        compression_level: i32,
        src_size_hint: u64,
        dict_size: usize,
        mode: u32,
    ) -> ZSTD_parameters;
    fn ZSTD_loadCEntropy(
        bs: *mut ZSTD_compressedBlockState_t,
        workspace: *mut c_void,
        dict: *const c_void,
        dict_size: usize,
    ) -> usize;
    fn ZSTD_loadDictionaryContent(
        ms: *mut ZSTD_MatchState_t,
        ls: *mut ldmState_t,
        ws: *mut ZSTD_cwksp,
        params: *const ZSTD_CCtx_params,
        src: *const c_void,
        src_size: usize,
        dtlm: u32,
        tfp: u32,
    ) -> usize;
    fn ZSTD_resetCCtx_internal(
        cctx: *mut ZSTD_CCtx,
        params: *const ZSTD_CCtx_params,
        pledged_src_size: u64,
        loaded_dict_size: usize,
        reset_policy: u32,
        buffered_policy: u32,
    ) -> usize;
    fn ZSTD_resetCCtx_usingCDict(
        cctx: *mut ZSTD_CCtx,
        cdict: *const ZSTD_CDict,
        params: *const ZSTD_CCtx_params,
        pledged_src_size: u64,
        buffered_policy: u32,
    ) -> usize;
    fn ZSTD_reset_compressedBlockState(bs: *mut ZSTD_compressedBlockState_t);
    fn ZSTD_writeFrameHeader(
        dst: *mut c_void,
        dst_capacity: usize,
        params: *const ZSTD_CCtx_params,
        pledged_src_size: u64,
        dict_id: u32,
    ) -> usize;
}

const DICT_AUTO: u32 = 0;
const DICT_RAW: u32 = 1;
const DICT_FULL: u32 = 2;
const DICT_FORCE_LOAD: u32 = 3;
const TABLE_LOAD_FAST: u32 = 0;
const TABLE_FILL_FOR_CCTX: u32 = 0;
const TABLE_FILL_FOR_CDICT: u32 = 1;
const CPARAM_NO_ATTACH_DICT: u32 = 0;
const RESET_MAKE_CLEAN: u32 = 0;
const NOT_BUFFERED: u32 = 0;

const STAGE_CREATED: u32 = 0;
const STAGE_INIT: u32 = 1;
const STAGE_ONGOING: u32 = 2;
const STAGE_ENDING: u32 = 3;

const UNKNOWN_SRC_SIZE: u64 = u64::MAX;
const DICT_MAGIC: u32 = 0xEC30_A437;
const BLOCK_HEADER_SIZE: usize = 3;
const VERSION_NUMBER: u32 = 10600;

const fn error(code: usize) -> usize {
    0usize.wrapping_sub(code)
}

const ERROR_DICTIONARY_WRONG: usize = error(32);
const ERROR_STAGE_WRONG: usize = error(60);
const ERROR_DST_SIZE_TOO_SMALL: usize = error(70);
const ERROR_SRC_SIZE_WRONG: usize = error(72);

fn is_error(code: usize) -> bool {
    code > error(120)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_loadZstdDictionary(
    bs: *mut ZSTD_compressedBlockState_t,
    ms: *mut ZSTD_MatchState_t,
    ws: *mut ZSTD_cwksp,
    params: *const ZSTD_CCtx_params,
    dict: *const c_void,
    dict_size: usize,
    dtlm: u32,
    tfp: u32,
    workspace: *mut c_void,
    dict_id_ptr: *mut u32,
) -> usize {
    let dict_bytes = dict.cast::<u8>();
    let dict_id = if (*params).fParams.noDictIDFlag != 0 {
        0
    } else {
        u32::from_le(read_unaligned(dict_bytes.add(4).cast::<u32>()))
    };

    let entropy_size = ZSTD_loadCEntropy(bs, workspace, dict, dict_size);
    if is_error(entropy_size) {
        return entropy_size;
    }
    let status = ZSTD_loadDictionaryContent(
        ms,
        null_mut(),
        ws,
        params,
        dict_bytes.wrapping_add(entropy_size).cast(),
        dict_size.wrapping_sub(entropy_size),
        dtlm,
        tfp,
    );
    if is_error(status) {
        return status;
    }

    if tfp == TABLE_FILL_FOR_CDICT {
        let window = addr_of!((*ms).window);
        let end = ((*window).nextSrc as usize).wrapping_sub((*window).base as usize) as u32;
        let loaded_size = end.wrapping_sub((*window).lowLimit);
        let status = ZSTD_checkDictionaryRepCodes(addr_of!((*bs).rep).cast(), loaded_size as usize);
        if is_error(status) {
            return status;
        }
    }

    *dict_id_ptr = dict_id;
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compress_insertDictionary(
    bs: *mut ZSTD_compressedBlockState_t,
    ms: *mut ZSTD_MatchState_t,
    ls: *mut ldmState_t,
    ws: *mut ZSTD_cwksp,
    params: *const ZSTD_CCtx_params,
    dict: *const c_void,
    dict_size: usize,
    dict_content_type: u32,
    dtlm: u32,
    tfp: u32,
    workspace: *mut c_void,
    dict_id_ptr: *mut u32,
) -> usize {
    *dict_id_ptr = 0;
    if dict.is_null() || dict_size < 8 {
        return if dict_content_type == DICT_FULL {
            ERROR_DICTIONARY_WRONG
        } else {
            0
        };
    }

    ZSTD_reset_compressedBlockState(bs);
    if dict_content_type == DICT_RAW {
        return ZSTD_loadDictionaryContent(ms, ls, ws, params, dict, dict_size, dtlm, tfp);
    }
    if u32::from_le(read_unaligned(dict.cast::<u32>())) != DICT_MAGIC {
        if dict_content_type == DICT_AUTO {
            return ZSTD_loadDictionaryContent(ms, ls, ws, params, dict, dict_size, dtlm, tfp);
        }
        if dict_content_type == DICT_FULL {
            return ERROR_DICTIONARY_WRONG;
        }
    }

    ZSTD_loadZstdDictionary(
        bs, ms, ws, params, dict, dict_size, dtlm, tfp, workspace, dict_id_ptr,
    )
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressBegin_internal(
    cctx: *mut ZSTD_CCtx,
    dict: *const c_void,
    dict_size: usize,
    dict_content_type: u32,
    dtlm: u32,
    cdict: *const ZSTD_CDict,
    params: *const ZSTD_CCtx_params,
    pledged_src_size: u64,
    buffered_policy: u32,
) -> usize {
    let dict_content_size = if cdict.is_null() {
        dict_size
    } else {
        (*cdict).dictContentSize
    };

    let trace_ctx = match zstd_rust_encoder_slice_trace_begin_addr() {
        Some(begin) => begin(cctx),
        None => 0,
    };
    (*cctx).traceCtx = trace_ctx;

    if !cdict.is_null()
        && (*cdict).dictContentSize > 0
        && (pledged_src_size < 128 * 1024
            || pledged_src_size < ((*cdict).dictContentSize as u64).wrapping_mul(6)
            || pledged_src_size == UNKNOWN_SRC_SIZE
            || (*cdict).compressionLevel == 0)
        && (*params).attachDictPref != DICT_FORCE_LOAD
    {
        return ZSTD_resetCCtx_usingCDict(cctx, cdict, params, pledged_src_size, buffered_policy);
    }

    let status = ZSTD_resetCCtx_internal(
        cctx,
        params,
        pledged_src_size,
        dict_content_size,
        RESET_MAKE_CLEAN,
        buffered_policy,
    );
    if is_error(status) {
        return status;
    }

    let (dict, dict_size, dict_content_type) = if cdict.is_null() {
        (dict, dict_size, dict_content_type)
    } else {
        ((*cdict).dictContent, (*cdict).dictContentSize, (*cdict).dictContentType)
    };
    let mut dict_id = 0;
    let status = ZSTD_compress_insertDictionary(
        (*cctx).blockState.prevCBlock,
        addr_of_mut!((*cctx).blockState.matchState),
        addr_of_mut!((*cctx).ldmState),
        addr_of_mut!((*cctx).workspace),
        addr_of!((*cctx).appliedParams),
        dict,
        dict_size,
        dict_content_type,
        dtlm,
        TABLE_FILL_FOR_CCTX,
        (*cctx).tmpWorkspace,
        &mut dict_id,
    );
    if is_error(status) {
        return status;
    }
    (*cctx).dictID = dict_id;
    (*cctx).dictContentSize = dict_content_size;
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressBegin_advanced_internal(
    cctx: *mut ZSTD_CCtx,
    dict: *const c_void,
    dict_size: usize,
    dict_content_type: u32,
    dtlm: u32,
    cdict: *const ZSTD_CDict,
    params: *const ZSTD_CCtx_params,
    pledged_src_size: u64,
) -> usize {
    let status = ZSTD_checkCParams((*params).cParams);
    if is_error(status) {
        return status;
    }
    ZSTD_compressBegin_internal(
        cctx, dict, dict_size, dict_content_type, dtlm, cdict, params, pledged_src_size,
        NOT_BUFFERED,
    )
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressBegin_advanced(
    cctx: *mut ZSTD_CCtx,
    dict: *const c_void,
    dict_size: usize,
    params: ZSTD_parameters,
    pledged_src_size: u64,
) -> usize {
    let mut cctx_params = MaybeUninit::<ZSTD_CCtx_params>::uninit();
    ZSTD_CCtxParams_init_internal(cctx_params.as_mut_ptr(), &params, 0);
    ZSTD_compressBegin_advanced_internal(
        cctx, dict, dict_size, DICT_AUTO, TABLE_LOAD_FAST, null(), cctx_params.as_ptr(),
        pledged_src_size,
    )
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressBegin_usingDict_deprecated(
    cctx: *mut ZSTD_CCtx,
    dict: *const c_void,
    dict_size: usize,
    compression_level: i32,
) -> usize {
    let mut cctx_params = MaybeUninit::<ZSTD_CCtx_params>::uninit();
    let params = ZSTD_getParams_internal(
        compression_level,
        UNKNOWN_SRC_SIZE,
        dict_size,
        CPARAM_NO_ATTACH_DICT,
    );
    let level = if compression_level == 0 { 3 } else { compression_level };
    ZSTD_CCtxParams_init_internal(cctx_params.as_mut_ptr(), &params, level);
    ZSTD_compressBegin_internal(
        cctx, dict, dict_size, DICT_AUTO, TABLE_LOAD_FAST, null(), cctx_params.as_ptr(),
        UNKNOWN_SRC_SIZE, NOT_BUFFERED,
    )
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressBegin_usingDict(
    cctx: *mut ZSTD_CCtx,
    dict: *const c_void,
    dict_size: usize,
    compression_level: i32,
) -> usize {
    ZSTD_compressBegin_usingDict_deprecated(cctx, dict, dict_size, compression_level)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressBegin(
    cctx: *mut ZSTD_CCtx,
    compression_level: i32,
) -> usize {
    ZSTD_compressBegin_usingDict_deprecated(cctx, null(), 0, compression_level)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_writeEpilogue(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    mut dst_capacity: usize,
) -> usize {
    let dst_bytes = dst.cast::<u8>();
    let mut written = 0;
    if (*cctx).stage == STAGE_CREATED {
        return ERROR_STAGE_WRONG;
    }

    if (*cctx).stage == STAGE_INIT {
        let header_size =
            ZSTD_writeFrameHeader(dst, dst_capacity, addr_of!((*cctx).appliedParams), 0, 0);
        if is_error(header_size) {
            return header_size;
        }
        dst_capacity = dst_capacity.wrapping_sub(header_size);
        written = header_size;
        (*cctx).stage = STAGE_ONGOING;
    }

    if (*cctx).stage != STAGE_ENDING {
        if dst_capacity < BLOCK_HEADER_SIZE {
            return ERROR_DST_SIZE_TOO_SMALL;
        }
        let op = dst_bytes.wrapping_add(written);
        write_unaligned(op.cast::<u16>(), 1u16.to_le());
        op.add(2).write(0);
        written = written.wrapping_add(BLOCK_HEADER_SIZE);
        dst_capacity -= BLOCK_HEADER_SIZE;
    }

    if (*cctx).appliedParams.fParams.checksumFlag != 0 {
        let checksum = ZSTD_XXH64_digest(addr_of!((*cctx).xxhState)) as u32;
        if dst_capacity < 4 {
            return ERROR_DST_SIZE_TOO_SMALL;
        }
        write_unaligned(dst_bytes.wrapping_add(written).cast::<u32>(), checksum.to_le());
        written = written.wrapping_add(4);
    }

    (*cctx).stage = STAGE_CREATED;
    written
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtx_trace(cctx: *mut ZSTD_CCtx, extra_c_size: usize) {
    let trace_ctx = (*cctx).traceCtx;
    if trace_ctx != 0 {
        if let Some(end) = zstd_rust_encoder_slice_trace_end_addr() {
            let trace = ZSTD_Trace {
                version: VERSION_NUMBER,
                streaming: ((*cctx).inBuffSize > 0
                    || (*cctx).outBuffSize > 0
                    || (*cctx).appliedParams.nbWorkers > 0) as i32,
                dictionaryID: (*cctx).dictID,
                dictionaryIsCold: 0,
                dictionarySize: (*cctx).dictContentSize,
                uncompressedSize: (*cctx).consumedSrcSize as usize,
                compressedSize: ((*cctx).producedCSize as usize).wrapping_add(extra_c_size),
                params: addr_of!((*cctx).appliedParams),
                cctx,
                dctx: null(),
            };
            end(trace_ctx, &trace);
        }
    }
    (*cctx).traceCtx = 0;
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressEnd_public(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    dst_capacity: usize,
    src: *const c_void,
    src_size: usize,
) -> usize {
    let c_size = ZSTD_compressContinue_internal(cctx, dst, dst_capacity, src, src_size, 1, 1);
    if is_error(c_size) {
        return c_size;
    }
    let end_result = ZSTD_writeEpilogue(
        cctx,
        dst.cast::<u8>().wrapping_add(c_size).cast(),
        dst_capacity.wrapping_sub(c_size),
    );
    if is_error(end_result) {
        return end_result;
    }

    let pledged_plus_one = (*cctx).pledgedSrcSizePlusOne;
    if pledged_plus_one != 0 && pledged_plus_one != (*cctx).consumedSrcSize.wrapping_add(1) {
        return ERROR_SRC_SIZE_WRONG;
    }
    ZSTD_CCtx_trace(cctx, end_result);
    c_size.wrapping_add(end_result)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressEnd(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    dst_capacity: usize,
    src: *const c_void,
    src_size: usize,
) -> usize {
    ZSTD_compressEnd_public(cctx, dst, dst_capacity, src, src_size)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compress_advanced(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    dst_capacity: usize,
    src: *const c_void,
    src_size: usize,
    dict: *const c_void,
    dict_size: usize,
    params: ZSTD_parameters,
) -> usize {
    let status = ZSTD_checkCParams(params.cParams);
    if is_error(status) {
        return status;
    }

    let simple_params = addr_of_mut!((*cctx).simpleApiParams);
    ZSTD_CCtxParams_init_internal(simple_params, &params, 0);
    ZSTD_compress_advanced_internal(
        cctx, dst, dst_capacity, src, src_size, dict, dict_size, simple_params,
    )
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compress_advanced_internal(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    dst_capacity: usize,
    src: *const c_void,
    src_size: usize,
    dict: *const c_void,
    dict_size: usize,
    params: *const ZSTD_CCtx_params,
) -> usize {
    let status = ZSTD_compressBegin_internal(
        cctx, dict, dict_size, DICT_AUTO, TABLE_LOAD_FAST, null(), params,
        src_size as u64, NOT_BUFFERED,
    );
    if is_error(status) {
        return status;
    }
    ZSTD_compressEnd_public(cctx, dst, dst_capacity, src, src_size)
}
