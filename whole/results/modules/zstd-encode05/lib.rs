#![crate_type = "staticlib"]
#![allow(non_camel_case_types, non_snake_case)]

use std::ffi::c_void;
use std::mem::{offset_of, size_of, MaybeUninit};
use std::ptr::{self, addr_of, addr_of_mut, null, null_mut};

type Bytes<const N: usize> = [MaybeUninit<u8>; N];

const UNKNOWN: u64 = u64::MAX;
const ERR_GENERIC: usize = 0usize.wrapping_sub(1);
const ERR_PARAMETER: usize = 0usize.wrapping_sub(42);
const ERR_ALLOC: usize = 0usize.wrapping_sub(64);
const INDEX_MAX: usize = 3500 << 20;
const TMP_SIZE: usize = (8 << 10) + 512 + 54 * size_of::<u32>();

const ENABLE: u32 = 1;
const DISABLE: u32 = 2;
const BUFFER_MODE_BUFFERED: u32 = 0;
const POLICY_BUFFERED: u32 = 1;
const LEAVE_DIRTY: u32 = 1;
const RESET_INDEX: u32 = 1;
const TARGET_CDICT: u32 = 0;
const TARGET_CCTX: u32 = 1;
const BTOPT: u32 = 7;
const NO_ATTACH_DICT: u32 = 0;

const OBJECTS: u32 = 0;
const INIT_ONCE: u32 = 1;
const ALIGNED: u32 = 2;
const BUFFERS: u32 = 3;

#[repr(C)]
#[derive(Copy, Clone)]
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
struct FrameParams {
    contentSizeFlag: i32,
    checksumFlag: i32,
    noDictIDFlag: i32,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct CustomMem {
    alloc: Option<unsafe extern "C" fn(*mut c_void, usize) -> *mut c_void>,
    free: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    opaque: *mut c_void,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct LdmParams {
    enableLdm: u32,
    hashLog: u32,
    bucketSizeLog: u32,
    minMatchLength: u32,
    hashRateLog: u32,
    windowLog: u32,
}

#[repr(C)]
struct Sequence {
    offset: u32,
    litLength: u32,
    matchLength: u32,
    rep: u32,
}

type SequenceProducer = unsafe extern "C" fn(
    *mut c_void,
    *mut Sequence,
    usize,
    *const c_void,
    usize,
    *const c_void,
    usize,
    i32,
    usize,
) -> usize;

#[repr(C)]
pub struct ZSTD_CCtx_params {
    format: u32,
    cParams: ZSTD_compressionParameters,
    fParams: FrameParams,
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
    customMem: CustomMem,
    prefetchCDictTables: u32,
    enableMatchFinderFallback: i32,
    extSeqProdState: *mut c_void,
    extSeqProdFunc: Option<SequenceProducer>,
    searchForExternalRepcodes: u32,
}

#[repr(C)]
pub struct ZSTD_frameProgression {
    pub ingested: u64,
    pub consumed: u64,
    pub produced: u64,
    pub flushed: u64,
    pub currentJobID: u32,
    pub nbActiveWorkers: u32,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct ZSTD_window_t {
    pub nextSrc: *const u8,
    pub base: *const u8,
    pub dictBase: *const u8,
    pub dictLimit: u32,
    pub lowLimit: u32,
    pub nbOverflowCorrections: u32,
}

#[repr(C)]
struct Match {
    off: u32,
    len: u32,
}

#[repr(C)]
struct Optimal {
    price: i32,
    off: u32,
    mlen: u32,
    litlen: u32,
    rep: [u32; 3],
}

#[repr(C)]
struct OptState {
    litFreq: *mut u32,
    litLengthFreq: *mut u32,
    matchLengthFreq: *mut u32,
    offCodeFreq: *mut u32,
    matchTable: *mut Match,
    priceTable: *mut Optimal,
    litSum: u32,
    litLengthSum: u32,
    matchLengthSum: u32,
    offCodeSum: u32,
    litSumBasePrice: u32,
    litLengthSumBasePrice: u32,
    matchLengthSumBasePrice: u32,
    offCodeSumBasePrice: u32,
    priceType: u32,
    symbolCosts: *const EntropyTables,
    literalCompressionMode: u32,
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
    forceNonContiguous: i32,
    dedicatedDictSearch: i32,
    opt: OptState,
    dictMatchState: *const ZSTD_MatchState_t,
    cParams: ZSTD_compressionParameters,
    ldmSeqStore: *const c_void,
    prefetchCDictTables: i32,
    lazySkipping: i32,
}

#[repr(C)]
struct HuffmanTables {
    ctable: Bytes<{ 257 * size_of::<usize>() }>,
    repeatMode: u32,
}

#[repr(C)]
struct FseTables {
    ctables: Bytes<{ (193 + 363 + 329) * size_of::<u32>() }>,
    offcode_repeatMode: u32,
    matchlength_repeatMode: u32,
    litlength_repeatMode: u32,
}

#[repr(C, align(8))]
struct EntropyTables {
    huf: HuffmanTables,
    hufPadding: Bytes<4>,
    fse: FseTables,
}

#[repr(C)]
pub struct ZSTD_compressedBlockState_t {
    entropy: EntropyTables,
    rep: [u32; 3],
}

#[repr(C)]
struct BlockState {
    prevCBlock: *mut ZSTD_compressedBlockState_t,
    nextCBlock: *mut ZSTD_compressedBlockState_t,
    matchState: ZSTD_MatchState_t,
}

#[repr(C)]
pub struct ZSTD_cwksp {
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

#[repr(C)]
struct SeqDef {
    offBase: u32,
    litLength: u16,
    mlBase: u16,
}

#[repr(C)]
struct SeqStore {
    sequencesStart: *mut SeqDef,
    sequences: *mut SeqDef,
    litStart: *mut u8,
    lit: *mut u8,
    llCode: *mut u8,
    mlCode: *mut u8,
    ofCode: *mut u8,
    maxNbSeq: usize,
    maxNbLit: usize,
    longLengthType: u32,
    longLengthPos: u32,
}

#[repr(C)]
struct RawSeq {
    offset: u32,
    litLength: u32,
    matchLength: u32,
}

#[repr(C)]
struct LdmEntry {
    offset: u32,
    checksum: u32,
}

#[repr(C)]
struct LdmState {
    window: ZSTD_window_t,
    hashTable: *mut LdmEntry,
    loadedDictEnd: u32,
    bucketOffsets: *mut u8,
    scratch: Bytes<2048>,
}

#[repr(C)]
struct Xxh64State {
    total_len: u64,
    v: [u64; 4],
    mem64: [u64; 4],
    memsize: u32,
    reserved32: u32,
    reserved64: u64,
}

#[repr(C)]
pub struct ZSTD_CCtx {
    stage: u32,
    cParamsChanged: i32,
    bmi2: i32,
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
    xxhState: Xxh64State,
    customMem: CustomMem,
    pool: *mut c_void,
    staticSize: usize,
    seqCollector: Bytes<32>,
    isFirstBlock: i32,
    initialized: i32,
    seqStore: SeqStore,
    ldmState: LdmState,
    ldmSequences: *mut RawSeq,
    maxNbLdmSequences: usize,
    externSeqStore: Bytes<40>,
    blockState: BlockState,
    tmpWorkspace: *mut c_void,
    tmpWkspSize: usize,
    bufferedPolicy: u32,
    inBuff: *mut u8,
    inBuffSize: usize,
    inToCompress: usize,
    inBuffPos: usize,
    inBuffTarget: usize,
    outBuff: *mut u8,
    outBuffSize: usize,
    streamAndDictState: Bytes<136>,
    mtctx: *mut c_void,
    traceAndBlockSplitState: Bytes<1512>,
    extSeqBuf: *mut Sequence,
    extSeqBufCapacity: usize,
}

const _: () = {
    assert!(size_of::<usize>() == 8);
    assert!(size_of::<ZSTD_compressionParameters>() == 28);
    assert!(size_of::<ZSTD_CCtx_params>() == 224);
    assert!(offset_of!(ZSTD_CCtx_params, nbWorkers) == 76);
    assert!(offset_of!(ZSTD_CCtx_params, ldmParams) == 96);
    assert!(offset_of!(ZSTD_CCtx_params, maxBlockSize) == 152);
    assert!(offset_of!(ZSTD_CCtx_params, extSeqProdFunc) == 208);
    assert!(size_of::<ZSTD_window_t>() == 40);
    assert!(size_of::<ZSTD_frameProgression>() == 40);
    assert!(size_of::<ZSTD_cwksp>() == 72);
    assert!(size_of::<ZSTD_MatchState_t>() == 304);
    assert!(offset_of!(ZSTD_MatchState_t, opt) == 144);
    assert!(offset_of!(EntropyTables, fse) == 2064);
    assert!(offset_of!(ZSTD_compressedBlockState_t, rep) == 5616);
    assert!(size_of::<ZSTD_compressedBlockState_t>() == 5632);
    assert!(size_of::<ZSTD_CCtx>() == 5296);
    assert!(offset_of!(ZSTD_CCtx, appliedParams) == 240);
    assert!(offset_of!(ZSTD_CCtx, workspace) == 704);
    assert!(offset_of!(ZSTD_CCtx, xxhState) == 808);
    assert!(offset_of!(ZSTD_CCtx, seqStore) == 976);
    assert!(offset_of!(ZSTD_CCtx, ldmState) == 1056);
    assert!(offset_of!(ZSTD_CCtx, blockState) == 3224);
    assert!(offset_of!(ZSTD_CCtx, inBuff) == 3568);
    assert!(offset_of!(ZSTD_CCtx, mtctx) == 3760);
    assert!(offset_of!(ZSTD_CCtx, extSeqBuf) == 5280);
};

extern "C" {
    fn ZSTDMT_getFrameProgression(mtctx: *mut c_void) -> ZSTD_frameProgression;
    fn ZSTDMT_toFlushNow(mtctx: *mut c_void) -> usize;
    fn ZSTD_XXH64_reset(state: *mut Xxh64State, seed: u64) -> u32;
    fn ZSTD_allocateChainTable(strategy: u32, row_mode: u32, for_dds: u32) -> i32;
    fn ZSTD_compressBound(src_size: usize) -> usize;
    fn ZSTD_estimateCCtxSize_internal(level: i32) -> usize;
    fn ZSTD_estimateCCtxSize_usingCCtxParams_internal(
        cp: *const ZSTD_compressionParameters,
        ldm: *const LdmParams,
        is_static: i32,
        row_mode: u32,
        in_size: usize,
        out_size: usize,
        pledged_size: u64,
        has_producer: i32,
        max_block_size: usize,
    ) -> usize;
    fn ZSTD_getCParamsFromCCtxParams(
        params: *const ZSTD_CCtx_params,
        src_size: u64,
        dict_size: usize,
        mode: u32,
    ) -> ZSTD_compressionParameters;
    fn ZSTD_getCParams_internal(
        level: i32,
        src_size: u64,
        dict_size: usize,
        mode: u32,
    ) -> ZSTD_compressionParameters;
    fn ZSTD_ldm_adjustParameters(ldm: *mut LdmParams, cp: *const ZSTD_compressionParameters);
    fn ZSTD_ldm_getMaxNbSeq(ldm: LdmParams, chunk_size: usize) -> usize;
    fn ZSTD_makeCCtxParamsFromCParams(cp: ZSTD_compressionParameters) -> ZSTD_CCtx_params;
    fn ZSTD_maxNbSeq(block_size: usize, min_match: u32, has_producer: i32) -> usize;
    fn ZSTD_referenceExternalSequences(cctx: *mut ZSTD_CCtx, seq: *mut RawSeq, nb_seq: usize);
    fn ZSTD_resolveMaxBlockSize(max_block_size: usize) -> usize;
    fn ZSTD_resolveRowMatchFinderMode(mode: u32, cp: *const ZSTD_compressionParameters) -> u32;
    fn ZSTD_rowMatchFinderSupported(strategy: u32) -> i32;
    fn ZSTD_rowMatchFinderUsed(strategy: u32, mode: u32) -> i32;
    fn ZSTD_sequenceBound(src_size: usize) -> usize;
    fn malloc(size: usize) -> *mut c_void;
    fn free(address: *mut c_void);
    fn memset(address: *mut c_void, value: i32, size: usize) -> *mut c_void;
}

#[inline]
fn is_error(value: usize) -> bool {
    value > 0usize.wrapping_sub(120)
}

#[inline]
fn distance(end: *const u8, start: *const u8) -> usize {
    end.addr().wrapping_sub(start.addr())
}

#[inline]
fn align_up(size: usize, alignment: usize) -> usize {
    size.wrapping_add(alignment - 1) & !(alignment - 1)
}

impl ZSTD_cwksp {
    fn initial_alloc_start(&self) -> *mut u8 {
        self.workspaceEnd.map_addr(|a| a & !63)
    }

    fn clear(&mut self) {
        self.tableEnd = self.objectEnd;
        self.allocStart = self.initial_alloc_start();
        self.allocFailed = 0;
        self.phase = self.phase.min(INIT_ONCE);
    }

    fn advance(&mut self, phase: u32) -> bool {
        if phase <= self.phase {
            return true;
        }
        if self.phase < INIT_ONCE && phase >= INIT_ONCE {
            self.tableValidEnd = self.objectEnd;
            self.initOnceStart = self.initial_alloc_start();
            let end = self.objectEnd.map_addr(|a| align_up(a, 64));
            if end.addr() > self.workspaceEnd.addr() {
                return false;
            }
            self.objectEnd = end;
            self.tableEnd = end;
            if self.tableValidEnd.addr() < end.addr() {
                self.tableValidEnd = end;
            }
        }
        self.phase = phase;
        true
    }

    fn reserve_object(&mut self, size: usize) -> *mut u8 {
        let start = self.objectEnd;
        let end = start.wrapping_add(align_up(size, size_of::<usize>()));
        if self.phase != OBJECTS || end.addr() > self.workspaceEnd.addr() {
            self.allocFailed = 1;
            return null_mut();
        }
        self.objectEnd = end;
        self.tableEnd = end;
        self.tableValidEnd = end;
        start
    }

    fn reserve_table(&mut self, size: usize) -> *mut u8 {
        if !self.advance(INIT_ONCE) {
            return null_mut();
        }
        let start = self.tableEnd;
        let end = start.wrapping_add(size);
        if end.addr() > self.allocStart.addr() {
            self.allocFailed = 1;
            return null_mut();
        }
        self.tableEnd = end;
        start
    }

    fn reserve(&mut self, size: usize, phase: u32) -> *mut u8 {
        if !self.advance(phase) || size == 0 {
            return null_mut();
        }
        let start = self.allocStart.wrapping_sub(size);
        if start.addr() < self.tableEnd.addr() {
            self.allocFailed = 1;
            return null_mut();
        }
        if start.addr() < self.tableValidEnd.addr() {
            self.tableValidEnd = start;
        }
        self.allocStart = start;
        start
    }

    fn reserve_buffer(&mut self, size: usize) -> *mut u8 {
        self.reserve(size, BUFFERS)
    }

    fn reserve_aligned(&mut self, size: usize) -> *mut u8 {
        self.reserve(align_up(size, 64), ALIGNED)
    }

    unsafe fn reserve_init_once(&mut self, size: usize) -> *mut u8 {
        let aligned = align_up(size, 64);
        let start = self.reserve(aligned, INIT_ONCE);
        if !start.is_null() && start.addr() < self.initOnceStart.addr() {
            memset(start.cast(), 0, distance(self.initOnceStart, start).min(aligned));
            self.initOnceStart = start;
        }
        start
    }

    unsafe fn clean_tables(&mut self) {
        if self.tableValidEnd.addr() < self.tableEnd.addr() {
            memset(
                self.tableValidEnd.cast(),
                0,
                distance(self.tableEnd, self.tableValidEnd),
            );
            self.tableValidEnd = self.tableEnd;
        }
    }

    fn size(&self) -> usize {
        distance(self.workspaceEnd, self.workspace)
    }

    fn too_large(&self, additional: usize) -> bool {
        distance(self.allocStart, self.tableEnd) >= additional.wrapping_mul(3)
    }
}

unsafe fn replace_workspace(ws: *mut ZSTD_cwksp, size: usize, mem: CustomMem) -> bool {
    let old = (*ws).workspace.cast();
    memset(ws.cast(), 0, size_of::<ZSTD_cwksp>());
    if !(*old_as_ptr(&old)).is_null() {
        if let Some(release) = mem.free {
            release(mem.opaque, old);
        } else {
            free(old);
        }
    }

    let start = match mem.alloc {
        Some(allocate) => allocate(mem.opaque, size),
        None => malloc(size),
    }
    .cast::<u8>();
    if start.is_null() {
        return false;
    }

    (*ws).workspace = start;
    (*ws).workspaceEnd = start.wrapping_add(size);
    (*ws).objectEnd = start;
    (*ws).tableValidEnd = start;
    (*ws).initOnceStart = (*ws).initial_alloc_start();
    (*ws).clear();
    true
}

#[inline]
fn old_as_ptr(p: &*mut c_void) -> &*mut c_void {
    p
}

static WINDOW_BASE: [u8; 2] = *b" \0";

unsafe fn window_init(window: *mut ZSTD_window_t) {
    memset(window.cast(), 0, size_of::<ZSTD_window_t>());
    let base = WINDOW_BASE.as_ptr();
    (*window).base = base;
    (*window).dictBase = base;
    (*window).nextSrc = base.wrapping_add(2);
    (*window).dictLimit = 2;
    (*window).lowLimit = 2;
}

#[no_mangle]
pub extern "C" fn ZSTD_estimateCCtxSize(compressionLevel: i32) -> usize {
    let mut budget = 0;
    for level in compressionLevel.min(1)..=compressionLevel {
        budget = budget.max(unsafe { ZSTD_estimateCCtxSize_internal(level) });
    }
    budget
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_estimateCStreamSize_usingCCtxParams(
    params: *const ZSTD_CCtx_params,
) -> usize {
    if (*params).nbWorkers > 0 {
        return ERR_GENERIC;
    }

    let cp = ZSTD_getCParamsFromCCtxParams(params, UNKNOWN, 0, NO_ATTACH_DICT);
    let mut ldm = (*params).ldmParams;
    let window_size = 1usize.wrapping_shl(cp.windowLog);
    let max_block_size = (*params).maxBlockSize;
    let block_size = ZSTD_resolveMaxBlockSize(max_block_size).min(window_size);
    let in_size = if (*params).inBufferMode == BUFFER_MODE_BUFFERED {
        window_size.wrapping_add(block_size)
    } else {
        0
    };
    let out_size = if (*params).outBufferMode == BUFFER_MODE_BUFFERED {
        ZSTD_compressBound(block_size).wrapping_add(1)
    } else {
        0
    };
    let row_mode =
        ZSTD_resolveRowMatchFinderMode((*params).useRowMatchFinder, addr_of!((*params).cParams));

    if ldm.enableLdm == ENABLE {
        ZSTD_ldm_adjustParameters(&mut ldm, &cp);
    }

    ZSTD_estimateCCtxSize_usingCCtxParams_internal(
        &cp,
        &ldm,
        1,
        row_mode,
        in_size,
        out_size,
        UNKNOWN,
        i32::from((*params).extSeqProdFunc.is_some()),
        max_block_size,
    )
}

#[no_mangle]
pub extern "C" fn ZSTD_estimateCStreamSize_usingCParams(
    cParams: ZSTD_compressionParameters,
) -> usize {
    unsafe {
        let mut params = ZSTD_makeCCtxParamsFromCParams(cParams);
        if ZSTD_rowMatchFinderSupported(cParams.strategy) == 0 {
            return ZSTD_estimateCStreamSize_usingCCtxParams(&params);
        }
        params.useRowMatchFinder = DISABLE;
        let no_row = ZSTD_estimateCStreamSize_usingCCtxParams(&params);
        params.useRowMatchFinder = ENABLE;
        let row = ZSTD_estimateCStreamSize_usingCCtxParams(&params);
        no_row.max(row)
    }
}

#[no_mangle]
pub extern "C" fn ZSTD_estimateCStreamSize_internal(compressionLevel: i32) -> usize {
    let cp = unsafe { ZSTD_getCParams_internal(compressionLevel, UNKNOWN, 0, NO_ATTACH_DICT) };
    ZSTD_estimateCStreamSize_usingCParams(cp)
}

#[no_mangle]
pub extern "C" fn ZSTD_estimateCStreamSize(compressionLevel: i32) -> usize {
    let mut budget = 0;
    for level in compressionLevel.min(1)..=compressionLevel {
        budget = budget.max(ZSTD_estimateCStreamSize_internal(level));
    }
    budget
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_getFrameProgression(cctx: *const ZSTD_CCtx) -> ZSTD_frameProgression {
    if (*cctx).appliedParams.nbWorkers > 0 {
        return ZSTDMT_getFrameProgression((*cctx).mtctx);
    }

    let buffered = if (*cctx).inBuff.is_null() {
        0
    } else {
        (*cctx).inBuffPos.wrapping_sub((*cctx).inToCompress)
    };
    let consumed = (*cctx).consumedSrcSize;
    let produced = (*cctx).producedCSize;
    ZSTD_frameProgression {
        ingested: consumed.wrapping_add(buffered as u64),
        consumed,
        produced,
        flushed: produced,
        currentJobID: 0,
        nbActiveWorkers: 0,
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_toFlushNow(cctx: *mut ZSTD_CCtx) -> usize {
    if (*cctx).appliedParams.nbWorkers > 0 {
        ZSTDMT_toFlushNow((*cctx).mtctx)
    } else {
        0
    }
}

#[no_mangle]
pub extern "C" fn ZSTD_assertEqualCParams(
    _first: ZSTD_compressionParameters,
    _second: ZSTD_compressionParameters,
) {
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_reset_compressedBlockState(bs: *mut ZSTD_compressedBlockState_t) {
    (*bs).rep = [1, 4, 8];
    (*bs).entropy.huf.repeatMode = 0;
    (*bs).entropy.fse.offcode_repeatMode = 0;
    (*bs).entropy.fse.matchlength_repeatMode = 0;
    (*bs).entropy.fse.litlength_repeatMode = 0;
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_invalidateMatchState(ms: *mut ZSTD_MatchState_t) {
    let end = distance((*ms).window.nextSrc, (*ms).window.base) as u32;
    (*ms).window.lowLimit = end;
    (*ms).window.dictLimit = end;
    (*ms).nextToUpdate = end;
    (*ms).loadedDictEnd = 0;
    (*ms).opt.litLengthSum = 0;
    (*ms).dictMatchState = null();
}

#[no_mangle]
pub extern "C" fn ZSTD_bitmix(mut value: u64, len: u64) -> u64 {
    const PRIME: u64 = 0x9FB2_1C65_1E98_DF25;
    value ^= value.rotate_right(49) ^ value.rotate_right(24);
    value = value.wrapping_mul(PRIME);
    value ^= (value >> 35).wrapping_add(len);
    value = value.wrapping_mul(PRIME);
    value ^ (value >> 28)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_advanceHashSalt(ms: *mut ZSTD_MatchState_t) {
    (*ms).hashSalt =
        ZSTD_bitmix((*ms).hashSalt, 8) ^ ZSTD_bitmix(u64::from((*ms).hashSaltEntropy), 4);
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_reset_matchState(
    ms: *mut ZSTD_MatchState_t,
    ws: *mut ZSTD_cwksp,
    cp: *const ZSTD_compressionParameters,
    useRowMatchFinder: u32,
    crp: u32,
    forceResetIndex: u32,
    forWho: u32,
) -> usize {
    let for_dds = u32::from((*ms).dedicatedDictSearch != 0 && forWho == TARGET_CDICT);
    let chain_size = if ZSTD_allocateChainTable((*cp).strategy, useRowMatchFinder, for_dds) != 0 {
        1usize.wrapping_shl((*cp).chainLog)
    } else {
        0
    };
    let hash_size = 1usize.wrapping_shl((*cp).hashLog);
    let hash_log3 = if forWho == TARGET_CCTX && (*cp).minMatch == 3 {
        17.min((*cp).windowLog)
    } else {
        0
    };
    let hash_size3 = if hash_log3 == 0 {
        0
    } else {
        1usize.wrapping_shl(hash_log3)
    };

    if forceResetIndex == RESET_INDEX {
        window_init(addr_of_mut!((*ms).window));
        (*ws).tableValidEnd = (*ws).objectEnd;
    }

    (*ms).hashLog3 = hash_log3;
    (*ms).lazySkipping = 0;
    ZSTD_invalidateMatchState(ms);

    (*ws).tableEnd = (*ws).objectEnd;
    (*ms).hashTable = (*ws).reserve_table(hash_size.wrapping_mul(size_of::<u32>())).cast();
    (*ms).chainTable = (*ws).reserve_table(chain_size.wrapping_mul(size_of::<u32>())).cast();
    (*ms).hashTable3 = (*ws).reserve_table(hash_size3.wrapping_mul(size_of::<u32>())).cast();

    if (*ws).allocFailed != 0 {
        return ERR_ALLOC;
    }
    if crp != LEAVE_DIRTY {
        (*ws).clean_tables();
    }

    if ZSTD_rowMatchFinderUsed((*cp).strategy, useRowMatchFinder) != 0 {
        if forWho == TARGET_CCTX {
            (*ms).tagTable = (*ws).reserve_init_once(hash_size);
            ZSTD_advanceHashSalt(ms);
        } else {
            (*ms).tagTable = (*ws).reserve_aligned(hash_size);
            memset((*ms).tagTable.cast(), 0, hash_size);
            (*ms).hashSalt = 0;
        }
        (*ms).rowHashLog = (*cp).hashLog.wrapping_sub((*cp).searchLog.clamp(4, 6));
    }

    if forWho == TARGET_CCTX && (*cp).strategy >= BTOPT {
        const OPT_LEN: usize = (1 << 12) + 3;
        (*ms).opt.litFreq = (*ws).reserve_aligned(256 * size_of::<u32>()).cast();
        (*ms).opt.litLengthFreq = (*ws).reserve_aligned(36 * size_of::<u32>()).cast();
        (*ms).opt.matchLengthFreq = (*ws).reserve_aligned(53 * size_of::<u32>()).cast();
        (*ms).opt.offCodeFreq = (*ws).reserve_aligned(32 * size_of::<u32>()).cast();
        (*ms).opt.matchTable = (*ws).reserve_aligned(OPT_LEN * size_of::<Match>()).cast();
        (*ms).opt.priceTable = (*ws).reserve_aligned(OPT_LEN * size_of::<Optimal>()).cast();
    }

    (*ms).cParams = *cp;
    if (*ws).allocFailed != 0 {
        ERR_ALLOC
    } else {
        0
    }
}

#[no_mangle]
pub extern "C" fn ZSTD_indexTooCloseToMax(window: ZSTD_window_t) -> i32 {
    i32::from(distance(window.nextSrc, window.base) > INDEX_MAX - (16 << 20))
}

#[no_mangle]
pub extern "C" fn ZSTD_dictTooBig(loadedDictSize: usize) -> i32 {
    i32::from(loadedDictSize > u32::MAX as usize - INDEX_MAX)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_resetCCtx_internal(
    zc: *mut ZSTD_CCtx,
    params: *const ZSTD_CCtx_params,
    pledgedSrcSize: u64,
    loadedDictSize: usize,
    crp: u32,
    zbuff: u32,
) -> usize {
    if pledgedSrcSize == UNKNOWN - 1 {
        return ERR_PARAMETER;
    }

    let ws = addr_of_mut!((*zc).workspace);
    let ms = addr_of_mut!((*zc).blockState.matchState);
    (*zc).isFirstBlock = 1;
    let applied = addr_of_mut!((*zc).appliedParams);
    ptr::copy(params, applied, 1);
    let cp = addr_of!((*applied).cParams);
    let ldm = addr_of_mut!((*applied).ldmParams);
    if (*ldm).enableLdm == ENABLE {
        ZSTD_ldm_adjustParameters(ldm, cp);
    }

    let window_size = 1u64.wrapping_shl((*cp).windowLog).min(pledgedSrcSize).max(1) as usize;
    let max_block_size = (*applied).maxBlockSize;
    let block_size = max_block_size.min(window_size);
    let has_producer = i32::from((*applied).extSeqProdFunc.is_some());
    let max_nb_seq = ZSTD_maxNbSeq(block_size, (*cp).minMatch, has_producer);
    let out_size = if zbuff == POLICY_BUFFERED && (*applied).outBufferMode == BUFFER_MODE_BUFFERED {
        ZSTD_compressBound(block_size).wrapping_add(1)
    } else {
        0
    };
    let in_size = if zbuff == POLICY_BUFFERED && (*applied).inBufferMode == BUFFER_MODE_BUFFERED {
        window_size.wrapping_add(block_size)
    } else {
        0
    };
    let max_nb_ldm_seq = ZSTD_ldm_getMaxNbSeq(*ldm, block_size);

    let index_too_close = ZSTD_indexTooCloseToMax((*ms).window) != 0;
    let dict_too_big = ZSTD_dictTooBig(loadedDictSize) != 0;
    let mut index_policy = u32::from(index_too_close || dict_too_big || (*zc).initialized == 0);
    let is_static = (*zc).staticSize != 0;
    let needed = ZSTD_estimateCCtxSize_usingCCtxParams_internal(
        cp,
        ldm,
        i32::from(is_static),
        (*applied).useRowMatchFinder,
        in_size,
        out_size,
        pledgedSrcSize,
        has_producer,
        max_block_size,
    );
    if is_error(needed) {
        return needed;
    }

    if !is_static {
        (*ws).workspaceOversizedDuration = if (*ws).too_large(0) {
            (*ws).workspaceOversizedDuration.wrapping_add(1)
        } else {
            0
        };
    }
    if (*ws).size() < needed
        || ((*ws).too_large(needed) && (*ws).workspaceOversizedDuration > 128)
    {
        if is_static {
            return ERR_ALLOC;
        }
        index_policy = RESET_INDEX;
        if !replace_workspace(ws, needed, (*zc).customMem) {
            return ERR_ALLOC;
        }

        (*zc).blockState.prevCBlock =
            (*ws).reserve_object(size_of::<ZSTD_compressedBlockState_t>()).cast();
        if (*zc).blockState.prevCBlock.is_null() {
            return ERR_ALLOC;
        }
        (*zc).blockState.nextCBlock =
            (*ws).reserve_object(size_of::<ZSTD_compressedBlockState_t>()).cast();
        if (*zc).blockState.nextCBlock.is_null() {
            return ERR_ALLOC;
        }
        (*zc).tmpWorkspace = (*ws).reserve_object(TMP_SIZE).cast();
        if (*zc).tmpWorkspace.is_null() {
            return ERR_ALLOC;
        }
        (*zc).tmpWkspSize = TMP_SIZE;
    }

    (*ws).clear();
    (*ms).cParams = *cp;
    (*ms).prefetchCDictTables = i32::from((*applied).prefetchCDictTables == ENABLE);
    (*zc).pledgedSrcSizePlusOne = pledgedSrcSize.wrapping_add(1);
    (*zc).consumedSrcSize = 0;
    (*zc).producedCSize = 0;
    if pledgedSrcSize == UNKNOWN {
        (*applied).fParams.contentSizeFlag = 0;
    }
    (*zc).blockSizeMax = block_size;
    ZSTD_XXH64_reset(addr_of_mut!((*zc).xxhState), 0);
    (*zc).stage = 1;
    (*zc).dictID = 0;
    (*zc).dictContentSize = 0;

    ZSTD_reset_compressedBlockState((*zc).blockState.prevCBlock);
    let result = ZSTD_reset_matchState(
        ms,
        ws,
        cp,
        (*applied).useRowMatchFinder,
        crp,
        index_policy,
        TARGET_CCTX,
    );
    if is_error(result) {
        return result;
    }

    (*zc).seqStore.sequencesStart =
        (*ws).reserve_aligned(max_nb_seq.wrapping_mul(size_of::<SeqDef>())).cast();

    if (*ldm).enableLdm == ENABLE {
        let hash_bytes =
            1usize.wrapping_shl((*ldm).hashLog).wrapping_mul(size_of::<LdmEntry>());
        (*zc).ldmState.hashTable = (*ws).reserve_aligned(hash_bytes).cast();
        memset((*zc).ldmState.hashTable.cast(), 0, hash_bytes);
        (*zc).ldmSequences =
            (*ws).reserve_aligned(max_nb_ldm_seq.wrapping_mul(size_of::<RawSeq>())).cast();
        (*zc).maxNbLdmSequences = max_nb_ldm_seq;
        window_init(addr_of_mut!((*zc).ldmState.window));
        (*zc).ldmState.loadedDictEnd = 0;
    }

    if has_producer != 0 {
        let capacity = ZSTD_sequenceBound(block_size);
        (*zc).extSeqBufCapacity = capacity;
        (*zc).extSeqBuf =
            (*ws).reserve_aligned(capacity.wrapping_mul(size_of::<Sequence>())).cast();
    }

    (*zc).seqStore.litStart = (*ws).reserve_buffer(block_size.wrapping_add(32));
    (*zc).seqStore.maxNbLit = block_size;
    (*zc).bufferedPolicy = zbuff;
    (*zc).inBuffSize = in_size;
    (*zc).inBuff = (*ws).reserve_buffer(in_size);
    (*zc).outBuffSize = out_size;
    (*zc).outBuff = (*ws).reserve_buffer(out_size);

    if (*ldm).enableLdm == ENABLE {
        let buckets = 1usize.wrapping_shl((*ldm).hashLog.wrapping_sub((*ldm).bucketSizeLog));
        (*zc).ldmState.bucketOffsets = (*ws).reserve_buffer(buckets);
        memset((*zc).ldmState.bucketOffsets.cast(), 0, buckets);
    }

    ZSTD_referenceExternalSequences(zc, null_mut(), 0);
    (*zc).seqStore.maxNbSeq = max_nb_seq;
    (*zc).seqStore.llCode = (*ws).reserve_buffer(max_nb_seq);
    (*zc).seqStore.mlCode = (*ws).reserve_buffer(max_nb_seq);
    (*zc).seqStore.ofCode = (*ws).reserve_buffer(max_nb_seq);
    (*zc).initialized = 1;
    0
}
