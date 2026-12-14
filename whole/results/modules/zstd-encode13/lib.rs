#![crate_type = "staticlib"]
#![allow(non_snake_case, non_camel_case_types)]

use std::ffi::c_void;
use std::mem::{offset_of, size_of, MaybeUninit};
use std::ptr::{self, addr_of, addr_of_mut, null, null_mut};

type OpaqueByte = MaybeUninit<u8>;

const DEFAULT_LEVEL: i32 = 3;
const UNKNOWN_SIZE: u64 = u64::MAX;
const ENTROPY_WORKSPACE_SIZE: usize = (8 << 10) + 512;

const DLM_BY_COPY: u32 = 0;
const DLM_BY_REF: u32 = 1;
const DCT_AUTO: u32 = 0;
const CPM_NO_ATTACH_DICT: u32 = 0;
const CPM_CREATE_CDICT: u32 = 2;
const PS_AUTO: u32 = 0;
const DTLM_FAST: u32 = 0;
const DTLM_FULL: u32 = 1;
const TFP_FOR_CDICT: u32 = 1;
const NOT_BUFFERED: u32 = 0;
const RESET_MAKE_CLEAN: u32 = 0;
const RESET_INDEX: u32 = 1;
const RESET_TARGET_CDICT: u32 = 0;
const CWKSP_ALLOC_OBJECTS: u32 = 0;
const CWKSP_DYNAMIC: u32 = 0;
const CWKSP_STATIC: u32 = 1;

const fn error(code: usize) -> usize {
    0usize.wrapping_sub(code)
}

const ERROR_DICTIONARY_WRONG: usize = error(32);
const ERROR_PARAMETER_COMBINATION_UNSUPPORTED: usize = error(41);
const ERROR_MEMORY_ALLOCATION: usize = error(64);

fn is_error(result: usize) -> bool {
    result > error(120)
}

fn effective_level(level: i32) -> i32 {
    if level == 0 { DEFAULT_LEVEL } else { level }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_compressionParameters {
    windowLog: u32,
    chainLog: u32,
    hashLog: u32,
    searchLog: u32,
    minMatch: u32,
    targetLength: u32,
    strategy: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_frameParameters {
    contentSizeFlag: i32,
    checksumFlag: i32,
    noDictIDFlag: i32,
}

#[repr(C)]
struct ZSTD_parameters {
    cParams: ZSTD_compressionParameters,
    fParams: ZSTD_frameParameters,
}

type AllocFn = unsafe extern "C" fn(*mut c_void, usize) -> *mut c_void;
type FreeFn = unsafe extern "C" fn(*mut c_void, *mut c_void);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_customMem {
    customAlloc: Option<AllocFn>,
    customFree: Option<FreeFn>,
    opaque: *mut c_void,
}

const DEFAULT_MEM: ZSTD_customMem = ZSTD_customMem {
    customAlloc: None,
    customFree: None,
    opaque: null_mut(),
};

#[repr(C)]
struct ZSTD_Sequence {
    offset: u32,
    litLength: u32,
    matchLength: u32,
    rep: u32,
}

type SequenceProducer = unsafe extern "C" fn(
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
#[derive(Clone, Copy)]
struct LdmParams {
    enableLdm: u32,
    hashLog: u32,
    bucketSizeLog: u32,
    minMatchLength: u32,
    hashRateLog: u32,
    windowLog: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_CCtx_params {
    format: u32,
    cParams: ZSTD_compressionParameters,
    fParams: ZSTD_frameParameters,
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
    ldmParams: LdmParams,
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
    customMem: ZSTD_customMem,
    prefetchCDictTables: u32,
    enableMatchFinderFallback: i32,
    extSeqProdState: *mut c_void,
    extSeqProdFunc: Option<SequenceProducer>,
    searchForExternalRepcodes: u32,
}

#[repr(C)]
pub struct ZSTD_CCtx {
    prefix: [OpaqueByte; 464],
    simpleApiParams: ZSTD_CCtx_params,
    suffix: [OpaqueByte; 4608],
}

#[repr(C)]
struct ZSTD_cwksp {
    workspace: *mut u8,
    workspaceEnd: *mut u8,
    objectEnd: *mut u8,
    tableEnd: *mut u8,
    tableValidEnd: *mut u8,
    allocStart: *mut u8,
    initOnceStart: *mut u8,
    allocFailed: u8,
    workspaceOversizedDuration: i32,
    phase: u32,
    isStatic: u32,
}

#[repr(C, align(8))]
struct ZSTD_MatchState {
    prefix: [OpaqueByte; 140],
    dedicatedDictSearch: i32,
    middle: [OpaqueByte; 112],
    cParams: ZSTD_compressionParameters,
    suffix: [OpaqueByte; 20],
}

#[repr(C, align(8))]
struct ZSTD_compressedBlockState {
    bytes: [OpaqueByte; 5632],
}

#[repr(C)]
pub struct ZSTD_CDict {
    dictContent: *const c_void,
    dictContentSize: usize,
    dictContentType: u32,
    entropyWorkspace: *mut u32,
    workspace: ZSTD_cwksp,
    matchState: ZSTD_MatchState,
    cBlockState: ZSTD_compressedBlockState,
    customMem: ZSTD_customMem,
    dictID: u32,
    compressionLevel: i32,
    useRowMatchFinder: u32,
}

const _: () = {
    assert!(size_of::<ZSTD_CCtx>() == 5296);
    assert!(offset_of!(ZSTD_CCtx, simpleApiParams) == 464);
    assert!(size_of::<ZSTD_CCtx_params>() == 224);
    assert!(offset_of!(ZSTD_CCtx_params, useRowMatchFinder) == 160);
    assert!(size_of::<ZSTD_cwksp>() == 72);
    assert!(size_of::<ZSTD_MatchState>() == 304);
    assert!(offset_of!(ZSTD_MatchState, cParams) == 256);
    assert!(size_of::<ZSTD_CDict>() == 6080);
    assert!(offset_of!(ZSTD_CDict, workspace) == 32);
    assert!(offset_of!(ZSTD_CDict, matchState) == 104);
    assert!(offset_of!(ZSTD_CDict, cBlockState) == 408);
    assert!(offset_of!(ZSTD_CDict, customMem) == 6040);
    assert!(offset_of!(ZSTD_CDict, dictID) == 6064);
};

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(address: *mut c_void);
    fn memcpy(dst: *mut c_void, src: *const c_void, size: usize) -> *mut c_void;

    fn ZSTD_initCCtx(cctx: *mut ZSTD_CCtx, mem: ZSTD_customMem);
    fn ZSTD_freeCCtxContent(cctx: *mut ZSTD_CCtx);
    fn ZSTD_CCtxParams_init(params: *mut ZSTD_CCtx_params, level: i32) -> usize;
    fn ZSTD_CCtxParams_init_internal(
        cctxParams: *mut ZSTD_CCtx_params,
        params: *const ZSTD_parameters,
        level: i32,
    );
    fn ZSTD_getParams_internal(
        level: i32,
        srcSizeHint: u64,
        dictSize: usize,
        mode: u32,
    ) -> ZSTD_parameters;
    fn ZSTD_getCParams_internal(
        level: i32,
        srcSizeHint: u64,
        dictSize: usize,
        mode: u32,
    ) -> ZSTD_compressionParameters;
    fn ZSTD_getCParams(
        level: i32,
        srcSizeHint: u64,
        dictSize: usize,
    ) -> ZSTD_compressionParameters;
    fn ZSTD_getCParamsFromCCtxParams(
        params: *const ZSTD_CCtx_params,
        srcSizeHint: u64,
        dictSize: usize,
        mode: u32,
    ) -> ZSTD_compressionParameters;
    fn ZSTD_dedicatedDictSearch_getCParams(
        level: i32,
        dictSize: usize,
    ) -> ZSTD_compressionParameters;
    fn ZSTD_dedicatedDictSearch_isSupported(params: *const ZSTD_compressionParameters) -> i32;
    fn ZSTD_overrideCParams(
        params: *mut ZSTD_compressionParameters,
        overrides: *const ZSTD_compressionParameters,
    );
    fn ZSTD_resolveRowMatchFinderMode(mode: u32, params: *const ZSTD_compressionParameters) -> u32;
    fn ZSTD_sizeof_matchState(
        params: *const ZSTD_compressionParameters,
        rowMode: u32,
        enableDedicatedDictSearch: i32,
        forCCtx: u32,
    ) -> usize;
    fn ZSTD_reset_compressedBlockState(block: *mut ZSTD_compressedBlockState);
    fn ZSTD_reset_matchState(
        state: *mut ZSTD_MatchState,
        workspace: *mut ZSTD_cwksp,
        params: *const ZSTD_compressionParameters,
        rowMode: u32,
        resetPolicy: u32,
        indexPolicy: u32,
        target: u32,
    ) -> usize;
    fn ZSTD_compress_insertDictionary(
        block: *mut ZSTD_compressedBlockState,
        state: *mut ZSTD_MatchState,
        ldmState: *mut c_void,
        workspace: *mut ZSTD_cwksp,
        params: *const ZSTD_CCtx_params,
        dict: *const c_void,
        dictSize: usize,
        dictContentType: u32,
        tableLoadMethod: u32,
        tableFillPurpose: u32,
        entropyWorkspace: *mut c_void,
        dictID: *mut u32,
    ) -> usize;
    fn ZSTD_compress_advanced_internal(
        cctx: *mut ZSTD_CCtx,
        dst: *mut c_void,
        dstCapacity: usize,
        src: *const c_void,
        srcSize: usize,
        dict: *const c_void,
        dictSize: usize,
        params: *const ZSTD_CCtx_params,
    ) -> usize;
    fn ZSTD_compressBegin_internal(
        cctx: *mut ZSTD_CCtx,
        dict: *const c_void,
        dictSize: usize,
        dictContentType: u32,
        tableLoadMethod: u32,
        cdict: *const ZSTD_CDict,
        params: *const ZSTD_CCtx_params,
        pledgedSrcSize: u64,
        buffering: u32,
    ) -> usize;
}

fn align_object_size(size: usize) -> usize {
    let mask = size_of::<*const c_void>() - 1;
    size.wrapping_add(mask) & !mask
}

fn workspace_init(start: *mut c_void, size: usize, is_static: u32) -> ZSTD_cwksp {
    let start = start.cast::<u8>();
    let end = start.wrapping_add(size);
    let alloc_start = end.wrapping_sub(end as usize % 64);
    ZSTD_cwksp {
        workspace: start,
        workspaceEnd: end,
        objectEnd: start,
        tableEnd: start,
        tableValidEnd: start,
        allocStart: alloc_start,
        initOnceStart: alloc_start,
        allocFailed: 0,
        workspaceOversizedDuration: 0,
        phase: CWKSP_ALLOC_OBJECTS,
        isStatic: is_static,
    }
}

fn reserve_object(ws: &mut ZSTD_cwksp, size: usize) -> *mut u8 {
    let start = ws.objectEnd;
    let end = start.wrapping_add(align_object_size(size));
    if ws.phase != CWKSP_ALLOC_OBJECTS || end as usize > ws.workspaceEnd as usize {
        ws.allocFailed = 1;
        return null_mut();
    }
    ws.objectEnd = end;
    ws.tableEnd = end;
    ws.tableValidEnd = end;
    start
}

fn valid_allocator(mem: ZSTD_customMem) -> bool {
    mem.customAlloc.is_some() == mem.customFree.is_some()
}

unsafe fn custom_malloc(size: usize, mem: ZSTD_customMem) -> *mut c_void {
    match mem.customAlloc {
        Some(allocate) => allocate(mem.opaque, size),
        None => malloc(size),
    }
}

unsafe fn custom_free(address: *mut c_void, mem: ZSTD_customMem) {
    if !address.is_null() {
        match mem.customFree {
            Some(deallocate) => deallocate(mem.opaque, address),
            None => free(address),
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compress_usingDict(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    dstCapacity: usize,
    src: *const c_void,
    srcSize: usize,
    dict: *const c_void,
    dictSize: usize,
    compressionLevel: i32,
) -> usize {
    let params = ZSTD_getParams_internal(
        compressionLevel,
        srcSize as u64,
        if dict.is_null() { 0 } else { dictSize },
        CPM_NO_ATTACH_DICT,
    );
    let simple = addr_of_mut!((*cctx).simpleApiParams);
    ZSTD_CCtxParams_init_internal(simple, &params, effective_level(compressionLevel));
    ZSTD_compress_advanced_internal(cctx, dst, dstCapacity, src, srcSize, dict, dictSize, simple)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressCCtx(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    dstCapacity: usize,
    src: *const c_void,
    srcSize: usize,
    compressionLevel: i32,
) -> usize {
    ZSTD_compress_usingDict(cctx, dst, dstCapacity, src, srcSize, null(), 0, compressionLevel)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compress(
    dst: *mut c_void,
    dstCapacity: usize,
    src: *const c_void,
    srcSize: usize,
    compressionLevel: i32,
) -> usize {
    let mut storage = MaybeUninit::<ZSTD_CCtx>::uninit();
    let cctx = storage.as_mut_ptr();
    ZSTD_initCCtx(cctx, DEFAULT_MEM);
    let result = ZSTD_compressCCtx(cctx, dst, dstCapacity, src, srcSize, compressionLevel);
    ZSTD_freeCCtxContent(cctx);
    result
}

#[no_mangle]
pub extern "C" fn ZSTD_estimateCDictSize_internal(
    dictSize: usize,
    matchStateSize: usize,
    dictLoadMethod: u32,
) -> usize {
    let base = (size_of::<ZSTD_CDict>() + ENTROPY_WORKSPACE_SIZE).wrapping_add(matchStateSize);
    if dictLoadMethod == DLM_BY_REF {
        return base;
    }
    let aligned = align_object_size(dictSize);
    if aligned < dictSize {
        return ERROR_MEMORY_ALLOCATION;
    }
    base.checked_add(aligned).unwrap_or(ERROR_MEMORY_ALLOCATION)
}

#[no_mangle]
pub extern "C" fn ZSTD_estimateCDictSize_advanced(
    dictSize: usize,
    cParams: ZSTD_compressionParameters,
    dictLoadMethod: u32,
) -> usize {
    let match_size = unsafe {
        let row_mode = ZSTD_resolveRowMatchFinderMode(PS_AUTO, &cParams);
        ZSTD_sizeof_matchState(&cParams, row_mode, 1, 0)
    };
    ZSTD_estimateCDictSize_internal(dictSize, match_size, dictLoadMethod)
}

#[no_mangle]
pub extern "C" fn ZSTD_estimateCDictSize(dictSize: usize, compressionLevel: i32) -> usize {
    let params = unsafe {
        ZSTD_getCParams_internal(compressionLevel, UNKNOWN_SIZE, dictSize, CPM_CREATE_CDICT)
    };
    ZSTD_estimateCDictSize_advanced(dictSize, params, DLM_BY_COPY)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_sizeof_CDict(cdict: *const ZSTD_CDict) -> usize {
    if cdict.is_null() {
        return 0;
    }
    let ws = addr_of!((*cdict).workspace);
    let start = (*ws).workspace as usize;
    let end = (*ws).workspaceEnd as usize;
    let separate_size = if start == cdict as usize { 0 } else { size_of::<ZSTD_CDict>() };
    end.wrapping_sub(start).wrapping_add(separate_size)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_initCDict_internal(
    cdict: *mut ZSTD_CDict,
    dictBuffer: *const c_void,
    dictSize: usize,
    dictLoadMethod: u32,
    dictContentType: u32,
    mut params: ZSTD_CCtx_params,
) -> usize {
    let state = addr_of_mut!((*cdict).matchState);
    let block = addr_of_mut!((*cdict).cBlockState);
    let ws = addr_of_mut!((*cdict).workspace);
    (*state).cParams = params.cParams;
    (*state).dedicatedDictSearch = params.enableDedicatedDictSearch;

    if dictLoadMethod == DLM_BY_REF || dictBuffer.is_null() || dictSize == 0 {
        (*cdict).dictContent = dictBuffer;
    } else {
        let buffer = reserve_object(&mut *ws, align_object_size(dictSize)).cast::<c_void>();
        if buffer.is_null() {
            return ERROR_MEMORY_ALLOCATION;
        }
        (*cdict).dictContent = buffer;
        memcpy(buffer, dictBuffer, dictSize);
    }
    (*cdict).dictContentSize = dictSize;
    (*cdict).dictContentType = dictContentType;
    let entropy = reserve_object(&mut *ws, ENTROPY_WORKSPACE_SIZE).cast::<u32>();
    (*cdict).entropyWorkspace = entropy;

    ZSTD_reset_compressedBlockState(block);
    let reset = ZSTD_reset_matchState(
        state,
        ws,
        &params.cParams,
        params.useRowMatchFinder,
        RESET_MAKE_CLEAN,
        RESET_INDEX,
        RESET_TARGET_CDICT,
    );
    if is_error(reset) {
        return reset;
    }

    params.compressionLevel = DEFAULT_LEVEL;
    params.fParams.contentSizeFlag = 1;
    let mut dict_id = 0;
    let status = ZSTD_compress_insertDictionary(
        block,
        state,
        null_mut(),
        ws,
        &params,
        (*cdict).dictContent,
        (*cdict).dictContentSize,
        dictContentType,
        DTLM_FULL,
        TFP_FOR_CDICT,
        entropy.cast(),
        &mut dict_id,
    );
    if is_error(status) {
        return status;
    }
    (*cdict).dictID = dict_id;
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_createCDict_advanced_internal(
    dictSize: usize,
    dictLoadMethod: u32,
    cParams: ZSTD_compressionParameters,
    useRowMatchFinder: u32,
    enableDedicatedDictSearch: i32,
    customMem: ZSTD_customMem,
) -> *mut ZSTD_CDict {
    if !valid_allocator(customMem) {
        return null_mut();
    }
    let match_size =
        ZSTD_sizeof_matchState(&cParams, useRowMatchFinder, enableDedicatedDictSearch, 0);
    let workspace_size = ZSTD_estimateCDictSize_internal(dictSize, match_size, dictLoadMethod);
    if is_error(workspace_size) {
        return null_mut();
    }
    let workspace = custom_malloc(workspace_size, customMem);
    if workspace.is_null() {
        return null_mut();
    }

    let mut ws = workspace_init(workspace, workspace_size, CWKSP_DYNAMIC);
    let cdict = reserve_object(&mut ws, size_of::<ZSTD_CDict>()).cast::<ZSTD_CDict>();
    addr_of_mut!((*cdict).workspace).write(ws);
    (*cdict).customMem = customMem;
    (*cdict).compressionLevel = 0;
    (*cdict).useRowMatchFinder = useRowMatchFinder;
    cdict
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_createCDict_advanced2_internal(
    cdictPtr: *mut *mut ZSTD_CDict,
    dict: *const c_void,
    dictSize: usize,
    dictLoadMethod: u32,
    dictContentType: u32,
    originalCctxParams: *const ZSTD_CCtx_params,
    customMem: ZSTD_customMem,
) -> usize {
    let mut params = originalCctxParams.read();
    cdictPtr.write(null_mut());
    if !valid_allocator(customMem) {
        return ERROR_PARAMETER_COMBINATION_UNSUPPORTED;
    }

    let mut cparams = if params.enableDedicatedDictSearch != 0 {
        let mut dedicated = ZSTD_dedicatedDictSearch_getCParams(params.compressionLevel, dictSize);
        ZSTD_overrideCParams(&mut dedicated, &params.cParams);
        dedicated
    } else {
        ZSTD_getCParamsFromCCtxParams(&params, UNKNOWN_SIZE, dictSize, CPM_CREATE_CDICT)
    };
    if ZSTD_dedicatedDictSearch_isSupported(&cparams) == 0 {
        params.enableDedicatedDictSearch = 0;
        cparams = ZSTD_getCParamsFromCCtxParams(&params, UNKNOWN_SIZE, dictSize, CPM_CREATE_CDICT);
    }
    params.cParams = cparams;
    params.useRowMatchFinder = ZSTD_resolveRowMatchFinderMode(params.useRowMatchFinder, &cparams);

    let cdict = ZSTD_createCDict_advanced_internal(
        dictSize,
        dictLoadMethod,
        params.cParams,
        params.useRowMatchFinder,
        params.enableDedicatedDictSearch,
        customMem,
    );
    if cdict.is_null() {
        return ERROR_MEMORY_ALLOCATION;
    }
    let status = ZSTD_initCDict_internal(cdict, dict, dictSize, dictLoadMethod, dictContentType, params);
    if is_error(status) {
        ZSTD_freeCDict(cdict);
        return status;
    }
    cdictPtr.write(cdict);
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_createCDict_advanced2(
    dict: *const c_void,
    dictSize: usize,
    dictLoadMethod: u32,
    dictContentType: u32,
    originalCctxParams: *const ZSTD_CCtx_params,
    customMem: ZSTD_customMem,
) -> *mut ZSTD_CDict {
    let mut cdict = null_mut();
    let status = ZSTD_createCDict_advanced2_internal(
        &mut cdict,
        dict,
        dictSize,
        dictLoadMethod,
        dictContentType,
        originalCctxParams,
        customMem,
    );
    if is_error(status) { null_mut() } else { cdict }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_createCDict_advanced(
    dictBuffer: *const c_void,
    dictSize: usize,
    dictLoadMethod: u32,
    dictContentType: u32,
    cParams: ZSTD_compressionParameters,
    customMem: ZSTD_customMem,
) -> *mut ZSTD_CDict {
    let mut storage = MaybeUninit::<ZSTD_CCtx_params>::zeroed();
    let params = storage.as_mut_ptr();
    ZSTD_CCtxParams_init(params, 0);
    (*params).cParams = cParams;
    (*params).customMem = customMem;
    ZSTD_createCDict_advanced2(
        dictBuffer,
        dictSize,
        dictLoadMethod,
        dictContentType,
        params,
        customMem,
    )
}

unsafe fn create_cdict_with_level(
    dict: *const c_void,
    dict_size: usize,
    level: i32,
    load_method: u32,
) -> *mut ZSTD_CDict {
    let params = ZSTD_getCParams_internal(level, UNKNOWN_SIZE, dict_size, CPM_CREATE_CDICT);
    let cdict = ZSTD_createCDict_advanced(dict, dict_size, load_method, DCT_AUTO, params, DEFAULT_MEM);
    if !cdict.is_null() {
        (*cdict).compressionLevel = effective_level(level);
    }
    cdict
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_createCDict(
    dict: *const c_void,
    dictSize: usize,
    compressionLevel: i32,
) -> *mut ZSTD_CDict {
    create_cdict_with_level(dict, dictSize, compressionLevel, DLM_BY_COPY)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_createCDict_byReference(
    dict: *const c_void,
    dictSize: usize,
    compressionLevel: i32,
) -> *mut ZSTD_CDict {
    create_cdict_with_level(dict, dictSize, compressionLevel, DLM_BY_REF)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_freeCDict(cdict: *mut ZSTD_CDict) -> usize {
    if cdict.is_null() {
        return 0;
    }
    let mem = (*cdict).customMem;
    let ws = addr_of_mut!((*cdict).workspace);
    let start = (*ws).workspace;
    let end = (*ws).workspaceEnd;
    let in_workspace = start as usize <= cdict as usize && (cdict as usize) < end as usize;
    ptr::write_bytes(ws, 0, 1);
    custom_free(start.cast(), mem);
    if !in_workspace {
        custom_free(cdict.cast(), mem);
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_initStaticCDict(
    workspace: *mut c_void,
    workspaceSize: usize,
    dict: *const c_void,
    dictSize: usize,
    dictLoadMethod: u32,
    dictContentType: u32,
    cParams: ZSTD_compressionParameters,
) -> *const ZSTD_CDict {
    let row_mode = ZSTD_resolveRowMatchFinderMode(PS_AUTO, &cParams);
    let match_size = ZSTD_sizeof_matchState(&cParams, row_mode, 1, 0);
    let needed = ZSTD_estimateCDictSize_internal(dictSize, match_size, dictLoadMethod);
    if workspace as usize & 7 != 0 || is_error(needed) || workspaceSize < needed {
        return null();
    }

    let mut ws = workspace_init(workspace, workspaceSize, CWKSP_STATIC);
    let cdict = reserve_object(&mut ws, size_of::<ZSTD_CDict>()).cast::<ZSTD_CDict>();
    if cdict.is_null() {
        return null();
    }
    addr_of_mut!((*cdict).workspace).write(ws);

    let mut storage = MaybeUninit::<ZSTD_CCtx_params>::uninit();
    ZSTD_CCtxParams_init(storage.as_mut_ptr(), 0);
    let mut params = storage.assume_init();
    params.cParams = cParams;
    params.useRowMatchFinder = row_mode;
    (*cdict).useRowMatchFinder = row_mode;
    (*cdict).compressionLevel = 0;

    let status = ZSTD_initCDict_internal(cdict, dict, dictSize, dictLoadMethod, dictContentType, params);
    if is_error(status) { null() } else { cdict }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_getCParamsFromCDict(
    cdict: *const ZSTD_CDict,
) -> ZSTD_compressionParameters {
    (*cdict).matchState.cParams
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_getDictID_fromCDict(cdict: *const ZSTD_CDict) -> u32 {
    if cdict.is_null() { 0 } else { (*cdict).dictID }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressBegin_usingCDict_internal(
    cctx: *mut ZSTD_CCtx,
    cdict: *const ZSTD_CDict,
    fParams: ZSTD_frameParameters,
    pledgedSrcSize: u64,
) -> usize {
    if cdict.is_null() {
        return ERROR_DICTIONARY_WRONG;
    }

    let dict_size = (*cdict).dictContentSize;
    let level = (*cdict).compressionLevel;
    let cparams = if pledgedSrcSize < (128 << 10)
        || pledgedSrcSize < (dict_size as u64).wrapping_mul(6)
        || pledgedSrcSize == UNKNOWN_SIZE
        || level == 0
    {
        ZSTD_getCParamsFromCDict(cdict)
    } else {
        ZSTD_getCParams(level, pledgedSrcSize, dict_size)
    };
    let params = ZSTD_parameters { cParams: cparams, fParams };
    let mut storage = MaybeUninit::<ZSTD_CCtx_params>::uninit();
    let cctx_params = storage.as_mut_ptr();
    ZSTD_CCtxParams_init_internal(cctx_params, &params, level);

    if pledgedSrcSize != UNKNOWN_SIZE {
        let limited_size = pledgedSrcSize.min(1 << 19) as u32;
        let limited_log = if limited_size > 1 {
            u32::BITS - (limited_size - 1).leading_zeros()
        } else {
            1
        };
        let window_log = addr_of_mut!((*cctx_params).cParams.windowLog);
        window_log.write(window_log.read().max(limited_log));
    }

    ZSTD_compressBegin_internal(
        cctx,
        null(),
        0,
        DCT_AUTO,
        DTLM_FAST,
        cdict,
        cctx_params,
        pledgedSrcSize,
        NOT_BUFFERED,
    )
}
