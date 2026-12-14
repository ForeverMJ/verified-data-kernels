#![crate_type = "staticlib"]
#![allow(non_snake_case, non_camel_case_types)]

use std::arch::x86_64::__cpuid_count;
use std::ffi::{c_int, c_uint, c_void};
use std::mem::{offset_of, size_of, zeroed, MaybeUninit};
use std::ptr::{null_mut, write_bytes};

const DEFAULT_LEVEL: c_int = 3;
const MAX_BLOCK_SIZE: usize = 1 << 17;
const COMPRESSBOUND_LIMIT: usize = 0xFF00_FF00_FF00_FF00;
const BLOCK_STATE_SIZE: usize = 5632;
const ENTROPY_WORKSPACE_SIZE: usize = (8 << 10) + 512 + size_of::<c_uint>() * (52 + 2);

const AUTO: c_uint = 0;
const ENABLE: c_uint = 1;
const DISABLE: c_uint = 2;
const FAST: c_uint = 1;
const DFAST: c_uint = 2;
const GREEDY: c_uint = 3;
const LAZY2: c_uint = 5;
const BTOPT: c_uint = 7;
const RESET_PARAMETERS: c_uint = 2;

const fn error(code: usize) -> usize {
    0usize.wrapping_sub(code)
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_customMem {
    pub customAlloc: Option<unsafe extern "C" fn(*mut c_void, usize) -> *mut c_void>,
    pub customFree: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    pub opaque: *mut c_void,
}

const DEFAULT_MEM: ZSTD_customMem = ZSTD_customMem {
    customAlloc: None,
    customFree: None,
    opaque: null_mut(),
};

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
pub struct ZSTD_bounds {
    pub error: usize,
    pub lowerBound: c_int,
    pub upperBound: c_int,
}

#[repr(C)]
pub struct ZSTD_Sequence {
    pub offset: c_uint,
    pub litLength: c_uint,
    pub matchLength: c_uint,
    pub rep: c_uint,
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
    extSeqProdFunc: Option<ZSTD_sequenceProducer_F>,
    searchForExternalRepcodes: c_uint,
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
    workspaceOversizedDuration: c_int,
    phase: c_uint,
    isStatic: c_uint,
}

impl ZSTD_cwksp {
    fn new_static(start: *mut u8, size: usize) -> Self {
        let end = start.wrapping_add(size);
        let alloc_start = end.wrapping_sub(end as usize & 63);
        Self {
            workspace: start,
            workspaceEnd: end,
            objectEnd: start,
            tableEnd: start,
            tableValidEnd: start,
            allocStart: alloc_start,
            initOnceStart: alloc_start,
            allocFailed: 0,
            workspaceOversizedDuration: 0,
            phase: 0,
            isStatic: 1,
        }
    }

    fn reserve_object(&mut self, bytes: usize) -> *mut u8 {
        let start = self.objectEnd;
        let end = start.wrapping_add(bytes.wrapping_add(7) & !7);
        if self.phase != 0 || end as usize > self.workspaceEnd as usize {
            self.allocFailed = 1;
            return null_mut();
        }
        self.objectEnd = end;
        self.tableEnd = end;
        self.tableValidEnd = end;
        start
    }

    fn available_space(&self) -> usize {
        (self.allocStart as usize).wrapping_sub(self.tableEnd as usize)
    }

    fn owns(&self, p: *const u8) -> bool {
        !p.is_null() && self.workspace as usize <= p as usize && (p as usize) < self.workspaceEnd as usize
    }

    fn size(&self) -> usize {
        (self.workspaceEnd as usize).wrapping_sub(self.workspace as usize)
    }
}

#[repr(C)]
struct ZSTD_CDict {
    _opaque: [u8; 0],
}

#[repr(C)]
struct ZSTDMT_CCtx {
    _opaque: [u8; 0],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_localDict {
    dictBuffer: *mut c_void,
    dict: *const c_void,
    dictSize: usize,
    dictContentType: c_uint,
    cdict: *mut ZSTD_CDict,
}

#[repr(C)]
struct ZSTD_prefixDict {
    dict: *const c_void,
    dictSize: usize,
    dictContentType: c_uint,
}

#[repr(C)]
struct SeqDef {
    offBase: u32,
    litLength: u16,
    mlBase: u16,
}

#[repr(C)]
pub struct SeqStore_t {
    sequencesStart: *mut SeqDef,
    sequences: *mut SeqDef,
    litStart: *mut u8,
    lit: *mut u8,
    llCode: *mut u8,
    mlCode: *mut u8,
    ofCode: *mut u8,
    maxNbSeq: usize,
    maxNbLit: usize,
    longLengthType: c_uint,
    longLengthPos: u32,
}

#[repr(C, align(8))]
struct ZSTD_compressedBlockState_t {
    _storage: [MaybeUninit<u8>; BLOCK_STATE_SIZE],
}

#[repr(C)]
struct ZSTD_blockState_t {
    prevCBlock: *mut ZSTD_compressedBlockState_t,
    nextCBlock: *mut ZSTD_compressedBlockState_t,
    matchState: [MaybeUninit<u64>; 38],
}

// Storage for fields used only by companion slices retains its upstream size
// and alignment without imposing Rust validity requirements on those fields.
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
    _frame_state: [MaybeUninit<u64>; 15],
    customMem: ZSTD_customMem,
    pool: *mut c_void,
    staticSize: usize,
    _sequence_collection: [MaybeUninit<u64>; 5],
    seqStore: SeqStore_t,
    _ldm_and_external_sequences: [MaybeUninit<u64>; 271],
    blockState: ZSTD_blockState_t,
    tmpWorkspace: *mut c_void,
    tmpWkspSize: usize,
    _stream_state: [MaybeUninit<u64>; 16],
    localDict: ZSTD_localDict,
    cdict: *const ZSTD_CDict,
    prefixDict: ZSTD_prefixDict,
    mtctx: *mut ZSTDMT_CCtx,
    _trace_and_split_state: [MaybeUninit<u64>; 189],
    extSeqBuf: *mut ZSTD_Sequence,
    extSeqBufCapacity: usize,
}

pub type ZSTD_CStream = ZSTD_CCtx;

const _: () = {
    assert!(size_of::<ZSTD_CCtx_params>() == 224);
    assert!(offset_of!(ZSTD_CCtx_params, customMem) == 168);
    assert!(offset_of!(ZSTD_CCtx_params, searchForExternalRepcodes) == 216);
    assert!(size_of::<ZSTD_cwksp>() == 72);
    assert!(size_of::<SeqStore_t>() == 80);
    assert!(offset_of!(ZSTD_CCtx, workspace) == 704);
    assert!(offset_of!(ZSTD_CCtx, customMem) == 896);
    assert!(offset_of!(ZSTD_CCtx, staticSize) == 928);
    assert!(offset_of!(ZSTD_CCtx, seqStore) == 976);
    assert!(offset_of!(ZSTD_CCtx, blockState) == 3224);
    assert!(offset_of!(ZSTD_CCtx, tmpWorkspace) == 3544);
    assert!(offset_of!(ZSTD_CCtx, localDict) == 3688);
    assert!(offset_of!(ZSTD_CCtx, mtctx) == 3760);
    assert!(offset_of!(ZSTD_CCtx, extSeqBuf) == 5280);
    assert!(size_of::<ZSTD_CCtx>() == 5296);
};

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn calloc(nmemb: usize, size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);

    fn ZSTDMT_freeCCtx(mtctx: *mut ZSTDMT_CCtx) -> usize;
    fn ZSTDMT_sizeof_CCtx(mtctx: *mut ZSTDMT_CCtx) -> usize;
    fn ZSTD_CCtx_reset(cctx: *mut ZSTD_CCtx, reset: c_uint) -> usize;
    fn ZSTD_checkCParams(params: ZSTD_compressionParameters) -> usize;
    fn ZSTD_freeCDict(cdict: *mut ZSTD_CDict) -> usize;
    fn ZSTD_ldm_adjustParameters(
        params: *mut ldmParams_t,
        cParams: *const ZSTD_compressionParameters,
    );
    fn ZSTD_maxCLevel() -> c_int;
    fn ZSTD_minCLevel() -> c_int;
    fn ZSTD_sizeof_CDict(cdict: *const ZSTD_CDict) -> usize;
}

unsafe fn custom_free(ptr: *mut c_void, mem: ZSTD_customMem) {
    if !ptr.is_null() {
        match mem.customFree {
            Some(callback) => callback(mem.opaque, ptr),
            None => free(ptr),
        }
    }
}

fn supports_bmi2() -> c_int {
    unsafe {
        if __cpuid_count(0, 0).eax < 7 {
            return 0;
        }
        let mask = (1 << 3) | (1 << 8);
        (__cpuid_count(7, 0).ebx & mask == mask) as c_int
    }
}

#[no_mangle]
pub extern "C" fn ZSTD_compressBound(srcSize: usize) -> usize {
    if srcSize >= COMPRESSBOUND_LIMIT {
        return error(72);
    }
    let bound = srcSize + (srcSize >> 8) + (MAX_BLOCK_SIZE.saturating_sub(srcSize) >> 11);
    if bound == 0 { error(72) } else { bound }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_initCCtx(cctx: *mut ZSTD_CCtx, memManager: ZSTD_customMem) {
    write_bytes(cctx, 0, 1);
    (*cctx).customMem = memManager;
    (*cctx).bmi2 = supports_bmi2();
    ZSTD_CCtx_reset(cctx, RESET_PARAMETERS);
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_createCCtx_advanced(customMem: ZSTD_customMem) -> *mut ZSTD_CCtx {
    if customMem.customAlloc.is_some() != customMem.customFree.is_some() {
        return null_mut();
    }
    let size = size_of::<ZSTD_CCtx>();
    let cctx = match customMem.customAlloc {
        Some(callback) => callback(customMem.opaque, size),
        None => malloc(size),
    }
    .cast::<ZSTD_CCtx>();
    if !cctx.is_null() {
        ZSTD_initCCtx(cctx, customMem);
    }
    cctx
}

#[no_mangle]
pub extern "C" fn ZSTD_createCCtx() -> *mut ZSTD_CCtx {
    unsafe { ZSTD_createCCtx_advanced(DEFAULT_MEM) }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_initStaticCCtx(
    workspace: *mut c_void,
    workspaceSize: usize,
) -> *mut ZSTD_CCtx {
    if workspaceSize <= size_of::<ZSTD_CCtx>() || (workspace as usize & 7) != 0 {
        return null_mut();
    }

    let mut ws = ZSTD_cwksp::new_static(workspace.cast(), workspaceSize);
    let cctx = ws.reserve_object(size_of::<ZSTD_CCtx>()).cast::<ZSTD_CCtx>();
    if cctx.is_null() {
        return null_mut();
    }

    write_bytes(cctx, 0, 1);
    (*cctx).workspace = ws;
    (*cctx).staticSize = workspaceSize;

    let ws = &mut (*cctx).workspace;
    if ws.available_space() < ENTROPY_WORKSPACE_SIZE + 2 * BLOCK_STATE_SIZE {
        return null_mut();
    }

    (*cctx).blockState.prevCBlock = ws.reserve_object(BLOCK_STATE_SIZE).cast();
    (*cctx).blockState.nextCBlock = ws.reserve_object(BLOCK_STATE_SIZE).cast();
    (*cctx).tmpWorkspace = ws.reserve_object(ENTROPY_WORKSPACE_SIZE).cast();
    (*cctx).tmpWkspSize = ENTROPY_WORKSPACE_SIZE;
    (*cctx).bmi2 = supports_bmi2();
    cctx
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_clearAllDicts(cctx: *mut ZSTD_CCtx) {
    custom_free((*cctx).localDict.dictBuffer, (*cctx).customMem);
    ZSTD_freeCDict((*cctx).localDict.cdict);
    write_bytes(&raw mut (*cctx).localDict, 0, 1);
    write_bytes(&raw mut (*cctx).prefixDict, 0, 1);
    (*cctx).cdict = null_mut();
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_freeCCtxContent(cctx: *mut ZSTD_CCtx) {
    ZSTDMT_freeCCtx((*cctx).mtctx);
    (*cctx).mtctx = null_mut();
    ZSTD_clearAllDicts(cctx);
    let workspace = (*cctx).workspace.workspace;
    let mem = (*cctx).customMem;
    write_bytes(&raw mut (*cctx).workspace, 0, 1);
    custom_free(workspace.cast(), mem);
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_freeCCtx(cctx: *mut ZSTD_CCtx) -> usize {
    if cctx.is_null() {
        return 0;
    }
    if (*cctx).staticSize != 0 {
        return error(64);
    }
    let in_workspace = (*cctx).workspace.owns(cctx.cast());
    ZSTD_freeCCtxContent(cctx);
    if !in_workspace {
        custom_free(cctx.cast(), (*cctx).customMem);
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_sizeof_localDict(dict: ZSTD_localDict) -> usize {
    let buffer_size = if dict.dictBuffer.is_null() { 0 } else { dict.dictSize };
    buffer_size.wrapping_add(ZSTD_sizeof_CDict(dict.cdict))
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_sizeof_mtctx(cctx: *const ZSTD_CCtx) -> usize {
    ZSTDMT_sizeof_CCtx((*cctx).mtctx)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_sizeof_CCtx(cctx: *const ZSTD_CCtx) -> usize {
    if cctx.is_null() {
        return 0;
    }
    let ctx_size = if (*cctx).workspace.workspace.cast_const() == cctx.cast::<u8>() {
        0
    } else {
        size_of::<ZSTD_CCtx>()
    };
    ctx_size
        .wrapping_add((*cctx).workspace.size())
        .wrapping_add(ZSTD_sizeof_localDict((*cctx).localDict))
        .wrapping_add(ZSTD_sizeof_mtctx(cctx))
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_sizeof_CStream(zcs: *const ZSTD_CStream) -> usize {
    ZSTD_sizeof_CCtx(zcs)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_getSeqStore(ctx: *const ZSTD_CCtx) -> *const SeqStore_t {
    &raw const (*ctx).seqStore
}

#[no_mangle]
pub extern "C" fn ZSTD_rowMatchFinderSupported(strategy: c_uint) -> c_int {
    (GREEDY..=LAZY2).contains(&strategy) as c_int
}

#[no_mangle]
pub extern "C" fn ZSTD_rowMatchFinderUsed(strategy: c_uint, mode: c_uint) -> c_int {
    (ZSTD_rowMatchFinderSupported(strategy) != 0 && mode == ENABLE) as c_int
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_resolveRowMatchFinderMode(
    mode: c_uint,
    cParams: *const ZSTD_compressionParameters,
) -> c_uint {
    if mode != AUTO {
        return mode;
    }
    if ZSTD_rowMatchFinderSupported((*cParams).strategy) != 0 && (*cParams).windowLog > 14 {
        ENABLE
    } else {
        DISABLE
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_resolveBlockSplitterMode(
    mode: c_uint,
    cParams: *const ZSTD_compressionParameters,
) -> c_uint {
    if mode != AUTO {
        return mode;
    }
    if (*cParams).strategy >= BTOPT && (*cParams).windowLog >= 17 {
        ENABLE
    } else {
        DISABLE
    }
}

#[no_mangle]
pub extern "C" fn ZSTD_allocateChainTable(
    strategy: c_uint,
    useRowMatchFinder: c_uint,
    forDDSDict: u32,
) -> c_int {
    (forDDSDict != 0
        || (strategy != FAST && ZSTD_rowMatchFinderUsed(strategy, useRowMatchFinder) == 0))
        as c_int
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_resolveEnableLdm(
    mode: c_uint,
    cParams: *const ZSTD_compressionParameters,
) -> c_uint {
    if mode != AUTO {
        return mode;
    }
    if (*cParams).strategy >= BTOPT && (*cParams).windowLog >= 27 {
        ENABLE
    } else {
        DISABLE
    }
}

#[no_mangle]
pub extern "C" fn ZSTD_resolveExternalSequenceValidation(mode: c_int) -> c_int {
    mode
}

#[no_mangle]
pub extern "C" fn ZSTD_resolveMaxBlockSize(maxBlockSize: usize) -> usize {
    if maxBlockSize == 0 { MAX_BLOCK_SIZE } else { maxBlockSize }
}

#[no_mangle]
pub extern "C" fn ZSTD_resolveExternalRepcodeSearch(value: c_uint, cLevel: c_int) -> c_uint {
    if value != AUTO {
        value
    } else if cLevel < 10 {
        DISABLE
    } else {
        ENABLE
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CDictIndicesAreTagged(
    cParams: *const ZSTD_compressionParameters,
) -> c_int {
    matches!((*cParams).strategy, FAST | DFAST) as c_int
}

#[no_mangle]
pub extern "C" fn ZSTD_makeCCtxParamsFromCParams(
    cParams: ZSTD_compressionParameters,
) -> ZSTD_CCtx_params {
    unsafe {
        let mut params: ZSTD_CCtx_params = zeroed();
        ZSTD_CCtxParams_init(&mut params, DEFAULT_LEVEL);
        params.cParams = cParams;
        params.ldmParams.enableLdm = ZSTD_resolveEnableLdm(params.ldmParams.enableLdm, &cParams);
        if params.ldmParams.enableLdm == ENABLE {
            ZSTD_ldm_adjustParameters(&mut params.ldmParams, &cParams);
        }
        params.postBlockSplitter = ZSTD_resolveBlockSplitterMode(params.postBlockSplitter, &cParams);
        params.useRowMatchFinder = ZSTD_resolveRowMatchFinderMode(params.useRowMatchFinder, &cParams);
        params.validateSequences = ZSTD_resolveExternalSequenceValidation(params.validateSequences);
        params.maxBlockSize = ZSTD_resolveMaxBlockSize(params.maxBlockSize);
        params.searchForExternalRepcodes = ZSTD_resolveExternalRepcodeSearch(
            params.searchForExternalRepcodes,
            params.compressionLevel,
        );
        params
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_createCCtxParams_advanced(
    customMem: ZSTD_customMem,
) -> *mut ZSTD_CCtx_params {
    if customMem.customAlloc.is_some() != customMem.customFree.is_some() {
        return null_mut();
    }
    let size = size_of::<ZSTD_CCtx_params>();
    let params = match customMem.customAlloc {
        Some(callback) => {
            let ptr = callback(customMem.opaque, size);
            if !ptr.is_null() {
                write_bytes(ptr.cast::<u8>(), 0, size);
            }
            ptr
        }
        None => calloc(1, size),
    }
    .cast::<ZSTD_CCtx_params>();
    if !params.is_null() {
        ZSTD_CCtxParams_init(params, DEFAULT_LEVEL);
        (*params).customMem = customMem;
    }
    params
}

#[no_mangle]
pub extern "C" fn ZSTD_createCCtxParams() -> *mut ZSTD_CCtx_params {
    unsafe { ZSTD_createCCtxParams_advanced(DEFAULT_MEM) }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_freeCCtxParams(params: *mut ZSTD_CCtx_params) -> usize {
    if !params.is_null() {
        custom_free(params.cast(), (*params).customMem);
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtxParams_reset(params: *mut ZSTD_CCtx_params) -> usize {
    ZSTD_CCtxParams_init(params, DEFAULT_LEVEL)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtxParams_init(
    cctxParams: *mut ZSTD_CCtx_params,
    compressionLevel: c_int,
) -> usize {
    if cctxParams.is_null() {
        return error(1);
    }
    write_bytes(cctxParams, 0, 1);
    (*cctxParams).compressionLevel = compressionLevel;
    (*cctxParams).fParams.contentSizeFlag = 1;
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtxParams_init_internal(
    cctxParams: *mut ZSTD_CCtx_params,
    params: *const ZSTD_parameters,
    compressionLevel: c_int,
) {
    write_bytes(cctxParams, 0, 1);
    let cp = &raw const (*params).cParams;
    (*cctxParams).cParams = *cp;
    (*cctxParams).fParams = (*params).fParams;
    (*cctxParams).compressionLevel = compressionLevel;
    (*cctxParams).useRowMatchFinder =
        ZSTD_resolveRowMatchFinderMode((*cctxParams).useRowMatchFinder, cp);
    (*cctxParams).postBlockSplitter =
        ZSTD_resolveBlockSplitterMode((*cctxParams).postBlockSplitter, cp);
    (*cctxParams).ldmParams.enableLdm =
        ZSTD_resolveEnableLdm((*cctxParams).ldmParams.enableLdm, cp);
    (*cctxParams).validateSequences =
        ZSTD_resolveExternalSequenceValidation((*cctxParams).validateSequences);
    (*cctxParams).maxBlockSize = ZSTD_resolveMaxBlockSize((*cctxParams).maxBlockSize);
    (*cctxParams).searchForExternalRepcodes =
        ZSTD_resolveExternalRepcodeSearch((*cctxParams).searchForExternalRepcodes, compressionLevel);
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtxParams_init_advanced(
    cctxParams: *mut ZSTD_CCtx_params,
    params: ZSTD_parameters,
) -> usize {
    if cctxParams.is_null() {
        return error(1);
    }
    let result = ZSTD_checkCParams(params.cParams);
    if result > error(120) {
        return result;
    }
    ZSTD_CCtxParams_init_internal(cctxParams, &params, 0);
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_CCtxParams_setZstdParams(
    cctxParams: *mut ZSTD_CCtx_params,
    params: *const ZSTD_parameters,
) {
    (*cctxParams).cParams = (*params).cParams;
    (*cctxParams).fParams = (*params).fParams;
    (*cctxParams).compressionLevel = 0;
}

#[no_mangle]
pub extern "C" fn ZSTD_cParam_getBounds(param: c_uint) -> ZSTD_bounds {
    let (lowerBound, upperBound) = match param {
        100 => unsafe { (ZSTD_minCLevel(), ZSTD_maxCLevel()) },
        101 => (10, 31),
        102 | 103 | 161 => (6, 30),
        104 => (1, 30),
        105 => (3, 7),
        106 => (0, MAX_BLOCK_SIZE as c_int),
        107 => (1, 9),
        130 => (1340, MAX_BLOCK_SIZE as c_int),
        160 | 1002 | 1010 | 1011 | 1013 | 1016 => (AUTO as c_int, DISABLE as c_int),
        162 => (4, 4096),
        163 => (1, 8),
        164 => (0, 25),
        10 | 200 | 201 | 202 | 500 | 1000 | 1005..=1009 | 1012 | 1014 => (0, 1),
        400 => (0, 256),
        401 => (0, 1024 << 20),
        402 => (0, 9),
        1001 => (0, 3),
        1004 => (0, c_int::MAX),
        1015 => (1 << 10, MAX_BLOCK_SIZE as c_int),
        1017 => (0, 6),
        _ => return ZSTD_bounds { error: error(40), lowerBound: 0, upperBound: 0 },
    };
    ZSTD_bounds { error: 0, lowerBound, upperBound }
}
