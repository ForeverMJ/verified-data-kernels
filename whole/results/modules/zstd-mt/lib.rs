#![crate_type = "staticlib"]
#![allow(non_camel_case_types, non_snake_case)]

use std::ffi::c_void;
use std::mem::{offset_of, size_of};
use std::ptr::{addr_of, addr_of_mut, copy, copy_nonoverlapping, null, null_mut, write_bytes};

type Void = c_void;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_customMem {
    pub customAlloc: Option<unsafe extern "C" fn(*mut Void, usize) -> *mut Void>,
    pub customFree: Option<unsafe extern "C" fn(*mut Void, *mut Void)>,
    pub opaque: *mut Void,
}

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
struct LdmParams {
    enableLdm: u32,
    hashLog: u32,
    bucketSizeLog: u32,
    minMatchLength: u32,
    hashRateLog: u32,
    windowLog: u32,
}

#[repr(C)]
pub struct ZSTD_Sequence {
    pub offset: u32,
    pub litLength: u32,
    pub matchLength: u32,
    pub rep: u32,
}

type SequenceProducer = unsafe extern "C" fn(
    *mut Void, *mut ZSTD_Sequence, usize, *const Void, usize, *const Void, usize, i32, usize,
) -> usize;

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
    extSeqProdState: *mut Void,
    extSeqProdFunc: Option<SequenceProducer>,
    searchForExternalRepcodes: u32,
}

#[repr(C)]
pub struct ZSTD_CCtx {
    opaque: [u8; 0],
}

#[repr(C)]
pub struct ZSTD_CDict {
    opaque: [u8; 0],
}

#[repr(C)]
pub struct POOL_ctx {
    opaque: [u8; 0],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_inBuffer {
    pub src: *const Void,
    pub size: usize,
    pub pos: usize,
}

#[repr(C)]
pub struct ZSTD_outBuffer {
    pub dst: *mut Void,
    pub size: usize,
    pub pos: usize,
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
struct PthreadMutex([u64; 5]);

#[repr(C)]
struct PthreadCond([u64; 6]);

#[repr(C)]
struct Xxh64 {
    total_len: u64,
    v: [u64; 4],
    mem64: [u64; 4],
    memsize: u32,
    reserved32: u32,
    reserved64: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Window {
    nextSrc: *const u8,
    base: *const u8,
    dictBase: *const u8,
    dictLimit: u32,
    lowLimit: u32,
    nbOverflowCorrections: u32,
}

#[repr(C)]
struct LdmEntry {
    offset: u32,
    checksum: u32,
}

#[repr(C)]
struct LdmCandidate {
    split: *const u8,
    hash: u32,
    checksum: u32,
    bucket: *mut LdmEntry,
}

#[repr(C)]
struct LdmState {
    window: Window,
    hashTable: *mut LdmEntry,
    loadedDictEnd: u32,
    bucketOffsets: *mut u8,
    splitIndices: [usize; 64],
    matchCandidates: [LdmCandidate; 64],
}

#[repr(C)]
struct RawSeq {
    offset: u32,
    litLength: u32,
    matchLength: u32,
}

#[repr(C)]
struct RawSeqStore {
    seq: *mut RawSeq,
    pos: usize,
    posInSequence: usize,
    size: usize,
    capacity: usize,
}

extern "C" {
    fn malloc(size: usize) -> *mut Void;
    fn calloc(n: usize, size: usize) -> *mut Void;
    fn free(p: *mut Void);

    fn pthread_mutex_init(m: *mut PthreadMutex, attr: *const Void) -> i32;
    fn pthread_mutex_destroy(m: *mut PthreadMutex) -> i32;
    fn pthread_mutex_lock(m: *mut PthreadMutex) -> i32;
    fn pthread_mutex_unlock(m: *mut PthreadMutex) -> i32;
    fn pthread_cond_init(c: *mut PthreadCond, attr: *const Void) -> i32;
    fn pthread_cond_destroy(c: *mut PthreadCond) -> i32;
    fn pthread_cond_signal(c: *mut PthreadCond) -> i32;
    fn pthread_cond_broadcast(c: *mut PthreadCond) -> i32;
    fn pthread_cond_wait(c: *mut PthreadCond, m: *mut PthreadMutex) -> i32;

    fn POOL_create_advanced(workers: usize, queue: usize, mem: ZSTD_customMem) -> *mut POOL_ctx;
    fn POOL_free(pool: *mut POOL_ctx);
    fn POOL_resize(pool: *mut POOL_ctx, workers: usize) -> i32;
    fn POOL_sizeof(pool: *const POOL_ctx) -> usize;
    fn POOL_tryAdd(pool: *mut POOL_ctx, f: unsafe extern "C" fn(*mut Void), arg: *mut Void) -> i32;

    fn ZSTD_CCtxParams_setParameter(p: *mut ZSTD_CCtx_params, param: u32, value: i32) -> usize;
    fn ZSTD_getCParamsFromCCtxParams(
        p: *const ZSTD_CCtx_params, src: u64, dict: usize, mode: u32,
    ) -> ZSTD_compressionParameters;
    fn ZSTD_cycleLog(chain: u32, strategy: u32) -> u32;
    fn ZSTD_compressBound(size: usize) -> usize;
    fn ZSTD_createCCtx_advanced(mem: ZSTD_customMem) -> *mut ZSTD_CCtx;
    fn ZSTD_freeCCtx(c: *mut ZSTD_CCtx) -> usize;
    fn ZSTD_sizeof_CCtx(c: *const ZSTD_CCtx) -> usize;
    fn ZSTD_createCDict_advanced(
        dict: *const Void, size: usize, load: u32, content: u32,
        params: ZSTD_compressionParameters, mem: ZSTD_customMem,
    ) -> *mut ZSTD_CDict;
    fn ZSTD_freeCDict(dict: *mut ZSTD_CDict) -> usize;
    fn ZSTD_sizeof_CDict(dict: *const ZSTD_CDict) -> usize;
    fn ZSTD_compressBegin_advanced_internal(
        c: *mut ZSTD_CCtx, dict: *const Void, size: usize, content: u32, table_load: u32,
        cdict: *const ZSTD_CDict, params: *const ZSTD_CCtx_params, pledged: u64,
    ) -> usize;
    fn ZSTD_compressContinue_public(
        c: *mut ZSTD_CCtx, dst: *mut Void, cap: usize, src: *const Void, size: usize,
    ) -> usize;
    fn ZSTD_compressEnd_public(
        c: *mut ZSTD_CCtx, dst: *mut Void, cap: usize, src: *const Void, size: usize,
    ) -> usize;
    fn ZSTD_invalidateRepCodes(c: *mut ZSTD_CCtx);
    fn ZSTD_referenceExternalSequences(c: *mut ZSTD_CCtx, seq: *mut RawSeq, count: usize);
    fn ZSTD_writeLastEmptyBlock(dst: *mut Void, cap: usize) -> usize;
    fn ZSTD_CCtx_trace(c: *mut ZSTD_CCtx, extra: usize);

    fn ZSTD_ldm_adjustParameters(p: *mut LdmParams, cp: *const ZSTD_compressionParameters);
    fn ZSTD_ldm_getMaxNbSeq(p: LdmParams, chunk: usize) -> usize;
    fn ZSTD_ldm_fillHashTable(s: *mut LdmState, start: *const u8, end: *const u8, p: *const LdmParams);
    fn ZSTD_ldm_generateSequences(
        s: *mut LdmState, seq: *mut RawSeqStore, p: *const LdmParams, src: *const Void, size: usize,
    ) -> usize;

    fn ZSTD_XXH64_reset(s: *mut Xxh64, seed: u64) -> u32;
    fn ZSTD_XXH64_update(s: *mut Xxh64, src: *const Void, size: usize) -> u32;
    fn ZSTD_XXH64_digest(s: *const Xxh64) -> u64;
}

const MEMORY_ERROR: usize = 0usize.wrapping_sub(64);
const STAGE_ERROR: usize = 0usize.wrapping_sub(60);
const CONTINUE: u32 = 0;
const FLUSH: u32 = 1;
const END: u32 = 2;
const LDM_ENABLE: u32 = 1;
const LDM_DISABLE: u32 = 2;
const RAW_CONTENT: u32 = 1;
const BLOCK_SIZE: usize = 1 << 17;
const CHUNK_SIZE: usize = 4 * BLOCK_SIZE;
const PRIME: u64 = 0xCF1BBCDCB7A56463;

fn is_error(value: usize) -> bool {
    value > 0usize.wrapping_sub(120)
}

unsafe fn alloc<T>(size: usize, mem: ZSTD_customMem) -> *mut T {
    match mem.customAlloc {
        Some(f) => f(mem.opaque, size).cast(),
        None => malloc(size).cast(),
    }
}

unsafe fn alloc_zero<T>(count: usize, mem: ZSTD_customMem) -> *mut T {
    let size = count * size_of::<T>();
    match mem.customAlloc {
        Some(f) => {
            let p = f(mem.opaque, size).cast::<u8>();
            if !p.is_null() {
                write_bytes(p, 0, size);
            }
            p.cast()
        }
        None => calloc(1, size).cast(),
    }
}

unsafe fn dealloc<T>(p: *mut T, mem: ZSTD_customMem) {
    if !p.is_null() {
        match mem.customFree {
            Some(f) => f(mem.opaque, p.cast()),
            None => free(p.cast()),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Buffer {
    start: *mut u8,
    capacity: usize,
}

const NULL_BUFFER: Buffer = Buffer { start: null_mut(), capacity: 0 };

#[repr(C)]
#[derive(Clone, Copy)]
struct Range {
    start: *const u8,
    size: usize,
}

const NULL_RANGE: Range = Range { start: null(), size: 0 };

#[repr(C)]
struct BufferPool {
    mutex: PthreadMutex,
    bufferSize: usize,
    totalBuffers: u32,
    nbBuffers: u32,
    mem: ZSTD_customMem,
    buffers: *mut Buffer,
}

unsafe fn free_buffer_pool(p: *mut BufferPool) {
    if p.is_null() {
        return;
    }
    if !(*p).buffers.is_null() {
        for i in 0..(*p).totalBuffers as usize {
            dealloc((*(*p).buffers.add(i)).start, (*p).mem);
        }
        dealloc((*p).buffers, (*p).mem);
    }
    pthread_mutex_destroy(addr_of_mut!((*p).mutex));
    dealloc(p, (*p).mem);
}

unsafe fn create_buffer_pool(count: u32, mem: ZSTD_customMem) -> *mut BufferPool {
    let p = alloc_zero::<BufferPool>(1, mem);
    if p.is_null() {
        return p;
    }
    if pthread_mutex_init(addr_of_mut!((*p).mutex), null()) != 0 {
        dealloc(p, mem);
        return null_mut();
    }
    (*p).mem = mem;
    (*p).buffers = alloc_zero(count as usize, mem);
    if (*p).buffers.is_null() {
        free_buffer_pool(p);
        return null_mut();
    }
    (*p).bufferSize = 64 << 10;
    (*p).totalBuffers = count;
    p
}

unsafe fn set_buffer_size(p: *mut BufferPool, size: usize) {
    let m = addr_of_mut!((*p).mutex);
    pthread_mutex_lock(m);
    (*p).bufferSize = size;
    pthread_mutex_unlock(m);
}

unsafe fn expand_buffer_pool(p: *mut BufferPool, count: u32) -> *mut BufferPool {
    if p.is_null() || (*p).totalBuffers >= count {
        return p;
    }
    let mem = (*p).mem;
    let size = (*p).bufferSize;
    free_buffer_pool(p);
    let p = create_buffer_pool(count, mem);
    if !p.is_null() {
        set_buffer_size(p, size);
    }
    p
}

unsafe fn size_of_buffer_pool(p: *mut BufferPool) -> usize {
    let m = addr_of_mut!((*p).mutex);
    pthread_mutex_lock(m);
    let count = (*p).totalBuffers as usize;
    let mut total = size_of::<BufferPool>() + count * size_of::<Buffer>();
    for i in 0..count {
        total += (*(*p).buffers.add(i)).capacity;
    }
    pthread_mutex_unlock(m);
    total
}

unsafe fn get_buffer(p: *mut BufferPool) -> Buffer {
    let size = (*p).bufferSize;
    let m = addr_of_mut!((*p).mutex);
    pthread_mutex_lock(m);
    if (*p).nbBuffers != 0 {
        (*p).nbBuffers -= 1;
        let slot = (*p).buffers.add((*p).nbBuffers as usize);
        let b = *slot;
        *slot = NULL_BUFFER;
        if b.capacity >= size && b.capacity >> 3 <= size {
            pthread_mutex_unlock(m);
            return b;
        }
        dealloc(b.start, (*p).mem);
    }
    pthread_mutex_unlock(m);
    let start = alloc(size, (*p).mem);
    Buffer { start, capacity: if start.is_null() { 0 } else { size } }
}

unsafe fn release_buffer(p: *mut BufferPool, b: Buffer) {
    if b.start.is_null() {
        return;
    }
    let m = addr_of_mut!((*p).mutex);
    pthread_mutex_lock(m);
    if (*p).nbBuffers < (*p).totalBuffers {
        *(*p).buffers.add((*p).nbBuffers as usize) = b;
        (*p).nbBuffers += 1;
        pthread_mutex_unlock(m);
    } else {
        pthread_mutex_unlock(m);
        dealloc(b.start, (*p).mem);
    }
}

unsafe fn get_sequences(p: *mut BufferPool) -> RawSeqStore {
    let b = if (*p).bufferSize == 0 { NULL_BUFFER } else { get_buffer(p) };
    RawSeqStore {
        seq: b.start.cast(),
        pos: 0,
        posInSequence: 0,
        size: 0,
        capacity: b.capacity / size_of::<RawSeq>(),
    }
}

#[repr(C)]
struct CCtxPool {
    mutex: PthreadMutex,
    totalCCtx: i32,
    availCCtx: i32,
    mem: ZSTD_customMem,
    cctxs: *mut *mut ZSTD_CCtx,
}

unsafe fn free_cctx_pool(p: *mut CCtxPool) {
    if p.is_null() {
        return;
    }
    pthread_mutex_destroy(addr_of_mut!((*p).mutex));
    if !(*p).cctxs.is_null() {
        for i in 0..(*p).totalCCtx as usize {
            ZSTD_freeCCtx(*(*p).cctxs.add(i));
        }
        dealloc((*p).cctxs, (*p).mem);
    }
    dealloc(p, (*p).mem);
}

unsafe fn create_cctx_pool(workers: i32, mem: ZSTD_customMem) -> *mut CCtxPool {
    let p = alloc_zero::<CCtxPool>(1, mem);
    if p.is_null() {
        return p;
    }
    if pthread_mutex_init(addr_of_mut!((*p).mutex), null()) != 0 {
        dealloc(p, mem);
        return null_mut();
    }
    (*p).mem = mem;
    (*p).totalCCtx = workers;
    (*p).cctxs = alloc_zero(workers as usize, mem);
    if (*p).cctxs.is_null() {
        free_cctx_pool(p);
        return null_mut();
    }
    *(*p).cctxs = ZSTD_createCCtx_advanced(mem);
    if (*(*p).cctxs).is_null() {
        free_cctx_pool(p);
        return null_mut();
    }
    (*p).availCCtx = 1;
    p
}

unsafe fn expand_cctx_pool(p: *mut CCtxPool, workers: i32) -> *mut CCtxPool {
    if p.is_null() || workers <= (*p).totalCCtx {
        return p;
    }
    let mem = (*p).mem;
    free_cctx_pool(p);
    create_cctx_pool(workers, mem)
}

unsafe fn size_of_cctx_pool(p: *mut CCtxPool) -> usize {
    let m = addr_of_mut!((*p).mutex);
    pthread_mutex_lock(m);
    let count = (*p).totalCCtx as usize;
    let mut total = size_of::<CCtxPool>() + count * size_of::<*mut ZSTD_CCtx>();
    for i in 0..count {
        total += ZSTD_sizeof_CCtx(*(*p).cctxs.add(i));
    }
    pthread_mutex_unlock(m);
    total
}

unsafe fn get_cctx(p: *mut CCtxPool) -> *mut ZSTD_CCtx {
    let m = addr_of_mut!((*p).mutex);
    pthread_mutex_lock(m);
    if (*p).availCCtx != 0 {
        (*p).availCCtx -= 1;
        let c = *(*p).cctxs.add((*p).availCCtx as usize);
        pthread_mutex_unlock(m);
        c
    } else {
        pthread_mutex_unlock(m);
        ZSTD_createCCtx_advanced((*p).mem)
    }
}

unsafe fn release_cctx(p: *mut CCtxPool, c: *mut ZSTD_CCtx) {
    if c.is_null() {
        return;
    }
    let m = addr_of_mut!((*p).mutex);
    pthread_mutex_lock(m);
    if (*p).availCCtx < (*p).totalCCtx {
        *(*p).cctxs.add((*p).availCCtx as usize) = c;
        (*p).availCCtx += 1;
    } else {
        ZSTD_freeCCtx(c);
    }
    pthread_mutex_unlock(m);
}

fn window_init() -> Window {
    let base = b" \0".as_ptr();
    Window {
        nextSrc: base.wrapping_add(2),
        base,
        dictBase: base,
        dictLimit: 2,
        lowLimit: 2,
        nbOverflowCorrections: 0,
    }
}

fn distance(end: *const u8, start: *const u8) -> usize {
    (end as usize).wrapping_sub(start as usize)
}

fn window_update(w: &mut Window, src: Range) {
    if src.size == 0 {
        return;
    }
    if src.start != w.nextSrc {
        let dist = distance(w.nextSrc, w.base);
        w.lowLimit = w.dictLimit;
        w.dictLimit = dist as u32;
        w.dictBase = w.base;
        w.base = src.start.wrapping_sub(dist);
        if w.dictLimit.wrapping_sub(w.lowLimit) < 8 {
            w.lowLimit = w.dictLimit;
        }
    }
    w.nextSrc = src.start.wrapping_add(src.size);
    if w.nextSrc as usize > w.dictBase.wrapping_add(w.lowLimit as usize) as usize
        && (src.start as usize) < w.dictBase.wrapping_add(w.dictLimit as usize) as usize
    {
        w.lowLimit = distance(w.nextSrc, w.dictBase).min(w.dictLimit as usize) as u32;
    }
}

#[repr(C)]
struct SerialState {
    mutex: PthreadMutex,
    cond: PthreadCond,
    params: ZSTD_CCtx_params,
    ldmState: LdmState,
    xxhState: Xxh64,
    nextJobID: u32,
    ldmWindowMutex: PthreadMutex,
    ldmWindowCond: PthreadCond,
    ldmWindow: Window,
}

unsafe fn serial_init(s: *mut SerialState) -> i32 {
    let mut e = pthread_mutex_init(addr_of_mut!((*s).mutex), null());
    e |= pthread_cond_init(addr_of_mut!((*s).cond), null());
    e |= pthread_mutex_init(addr_of_mut!((*s).ldmWindowMutex), null());
    e |= pthread_cond_init(addr_of_mut!((*s).ldmWindowCond), null());
    e
}

unsafe fn serial_free(s: *mut SerialState) {
    let mem = (*s).params.customMem;
    pthread_mutex_destroy(addr_of_mut!((*s).mutex));
    pthread_cond_destroy(addr_of_mut!((*s).cond));
    pthread_mutex_destroy(addr_of_mut!((*s).ldmWindowMutex));
    pthread_cond_destroy(addr_of_mut!((*s).ldmWindowCond));
    dealloc((*s).ldmState.hashTable, mem);
    dealloc((*s).ldmState.bucketOffsets, mem);
}

unsafe fn serial_reset(
    s: *mut SerialState, pool: *mut BufferPool, mut params: ZSTD_CCtx_params,
    job_size: usize, dict: Range, dict_type: u32,
) -> bool {
    if params.ldmParams.enableLdm == LDM_ENABLE {
        ZSTD_ldm_adjustParameters(&mut params.ldmParams, &params.cParams);
    } else {
        write_bytes(&mut params.ldmParams, 0, 1);
    }
    (*s).nextJobID = 0;
    if params.fParams.checksumFlag != 0 {
        ZSTD_XXH64_reset(addr_of_mut!((*s).xxhState), 0);
    }
    if params.ldmParams.enableLdm == LDM_ENABLE {
        let p = params.ldmParams;
        let prev = (*s).params.ldmParams;
        let hash_size = (1usize << p.hashLog) * size_of::<LdmEntry>();
        let bucket_log = p.hashLog - p.bucketSizeLog;
        let prev_bucket_log = prev.hashLog - prev.bucketSizeLog;
        let buckets = 1usize << bucket_log;
        let state = addr_of_mut!((*s).ldmState);
        let mem = params.customMem;
        set_buffer_size(pool, ZSTD_ldm_getMaxNbSeq(p, job_size) * size_of::<RawSeq>());
        (*state).window = window_init();
        if (*state).hashTable.is_null() || prev.hashLog < p.hashLog {
            dealloc((*state).hashTable, mem);
            (*state).hashTable = alloc(hash_size, mem);
        }
        if (*state).bucketOffsets.is_null() || prev_bucket_log < bucket_log {
            dealloc((*state).bucketOffsets, mem);
            (*state).bucketOffsets = alloc(buckets, mem);
        }
        if (*state).hashTable.is_null() || (*state).bucketOffsets.is_null() {
            return false;
        }
        write_bytes((*state).hashTable.cast::<u8>(), 0, hash_size);
        write_bytes((*state).bucketOffsets, 0, buckets);
        (*state).loadedDictEnd = 0;
        if dict.size > 0 && dict_type == RAW_CONTENT {
            let end = dict.start.wrapping_add(dict.size);
            window_update(&mut (*state).window, dict);
            ZSTD_ldm_fillHashTable(state, dict.start, end, &params.ldmParams);
            if params.forceWindow == 0 {
                (*state).loadedDictEnd = distance(end, (*state).window.base) as u32;
            }
        }
        (*s).ldmWindow = (*state).window;
    }
    params.jobSize = job_size as u32 as usize;
    (*s).params = params;
    true
}

unsafe fn serial_generate(s: *mut SerialState, seq: *mut RawSeqStore, src: Range, job: u32) {
    let m = addr_of_mut!((*s).mutex);
    let c = addr_of_mut!((*s).cond);
    pthread_mutex_lock(m);
    while (*s).nextJobID < job {
        pthread_cond_wait(c, m);
    }
    if (*s).nextJobID == job {
        if (*s).params.ldmParams.enableLdm == LDM_ENABLE {
            let state = addr_of_mut!((*s).ldmState);
            window_update(&mut (*state).window, src);
            ZSTD_ldm_generateSequences(
                state, seq, addr_of!((*s).params.ldmParams), src.start.cast(), src.size,
            );
            let wm = addr_of_mut!((*s).ldmWindowMutex);
            pthread_mutex_lock(wm);
            (*s).ldmWindow = (*state).window;
            pthread_cond_signal(addr_of_mut!((*s).ldmWindowCond));
            pthread_mutex_unlock(wm);
        }
        if (*s).params.fParams.checksumFlag != 0 && src.size > 0 {
            ZSTD_XXH64_update(addr_of_mut!((*s).xxhState), src.start.cast(), src.size);
        }
    }
    (*s).nextJobID = (*s).nextJobID.wrapping_add(1);
    pthread_cond_broadcast(c);
    pthread_mutex_unlock(m);
}

unsafe fn serial_ensure_finished(s: *mut SerialState, job: u32) {
    let m = addr_of_mut!((*s).mutex);
    pthread_mutex_lock(m);
    if (*s).nextJobID <= job {
        (*s).nextJobID = job.wrapping_add(1);
        pthread_cond_broadcast(addr_of_mut!((*s).cond));
        let wm = addr_of_mut!((*s).ldmWindowMutex);
        pthread_mutex_lock(wm);
        let end = distance((*s).ldmWindow.nextSrc, (*s).ldmWindow.base) as u32;
        (*s).ldmWindow.lowLimit = end;
        (*s).ldmWindow.dictLimit = end;
        pthread_cond_signal(addr_of_mut!((*s).ldmWindowCond));
        pthread_mutex_unlock(wm);
    }
    pthread_mutex_unlock(m);
}

#[repr(C)]
struct Job {
    consumed: usize,
    cSize: usize,
    completed: u32,
    mutex: PthreadMutex,
    cond: PthreadCond,
    cctxPool: *mut CCtxPool,
    bufPool: *mut BufferPool,
    seqPool: *mut BufferPool,
    serial: *mut SerialState,
    dstBuff: Buffer,
    prefix: Range,
    src: Range,
    jobID: u32,
    firstJob: u32,
    lastJob: u32,
    params: ZSTD_CCtx_params,
    cdict: *const ZSTD_CDict,
    fullFrameSize: u64,
    dstFlushed: usize,
    frameChecksumNeeded: u32,
}

unsafe fn run_job(j: *mut Job, c: *mut ZSTD_CCtx, seq: &mut RawSeqStore) -> Result<usize, usize> {
    let mut p = (*j).params;
    let src = (*j).src;
    let first = (*j).firstJob != 0;
    let last = (*j).lastJob != 0;
    let mut dst = (*j).dstBuff;
    if c.is_null() {
        return Err(MEMORY_ERROR);
    }
    if dst.start.is_null() {
        dst = get_buffer((*j).bufPool);
        if dst.start.is_null() {
            return Err(MEMORY_ERROR);
        }
        (*j).dstBuff = dst;
    }
    if p.ldmParams.enableLdm == LDM_ENABLE && seq.seq.is_null() {
        return Err(MEMORY_ERROR);
    }
    if (*j).jobID != 0 {
        p.fParams.checksumFlag = 0;
    }
    p.ldmParams.enableLdm = LDM_DISABLE;
    p.nbWorkers = 0;
    serial_generate((*j).serial, seq, src, (*j).jobID);

    let result = if !(*j).cdict.is_null() {
        ZSTD_compressBegin_advanced_internal(c, null(), 0, 0, 0, (*j).cdict, &p, (*j).fullFrameSize)
    } else {
        let pledged = if first { (*j).fullFrameSize } else { src.size as u64 };
        let e = ZSTD_CCtxParams_setParameter(&mut p, 1000, (!first) as i32);
        if is_error(e) {
            return Err(e);
        }
        if !first {
            let e = ZSTD_CCtxParams_setParameter(&mut p, 1012, 0);
            if is_error(e) {
                return Err(e);
            }
        }
        let prefix = (*j).prefix;
        ZSTD_compressBegin_advanced_internal(
            c, prefix.start.cast(), prefix.size, RAW_CONTENT, 0, null(), &p, pledged,
        )
    };
    if is_error(result) {
        return Err(result);
    }
    if seq.size != 0 {
        ZSTD_referenceExternalSequences(c, seq.seq, seq.size);
    }
    if !first {
        let e = ZSTD_compressContinue_public(c, dst.start.cast(), dst.capacity, src.start.cast(), 0);
        if is_error(e) {
            return Err(e);
        }
        ZSTD_invalidateRepCodes(c);
    }

    let mut consumed = 0;
    let mut produced = 0;
    let m = addr_of_mut!((*j).mutex);
    while src.size - consumed > CHUNK_SIZE {
        let n = ZSTD_compressContinue_public(
            c, dst.start.add(produced).cast(), dst.capacity - produced,
            src.start.wrapping_add(consumed).cast(), CHUNK_SIZE,
        );
        if is_error(n) {
            return Err(n);
        }
        produced += n;
        consumed += CHUNK_SIZE;
        pthread_mutex_lock(m);
        (*j).cSize += n;
        (*j).consumed = consumed;
        pthread_cond_signal(addr_of_mut!((*j).cond));
        pthread_mutex_unlock(m);
    }
    let mut tail = 0;
    if consumed < src.size || last {
        let compress = if last { ZSTD_compressEnd_public } else { ZSTD_compressContinue_public };
        tail = compress(
            c, dst.start.add(produced).cast(), dst.capacity - produced,
            src.start.wrapping_add(consumed).cast(), src.size - consumed,
        );
        if is_error(tail) {
            return Err(tail);
        }
    }
    ZSTD_CCtx_trace(c, 0);
    Ok(tail)
}

unsafe extern "C" fn compression_job(opaque: *mut Void) {
    let j = opaque.cast::<Job>();
    let c = get_cctx((*j).cctxPool);
    let mut seq = get_sequences((*j).seqPool);
    let m = addr_of_mut!((*j).mutex);
    let tail = match run_job(j, c, &mut seq) {
        Ok(tail) => tail,
        Err(e) => {
            pthread_mutex_lock(m);
            (*j).cSize = e;
            pthread_mutex_unlock(m);
            0
        }
    };
    serial_ensure_finished((*j).serial, (*j).jobID);
    release_buffer(
        (*j).seqPool, Buffer { start: seq.seq.cast(), capacity: seq.capacity * size_of::<RawSeq>() },
    );
    release_cctx((*j).cctxPool, c);
    pthread_mutex_lock(m);
    (*j).cSize = (*j).cSize.wrapping_add(tail);
    (*j).consumed = (*j).src.size;
    (*j).completed = 1;
    pthread_cond_signal(addr_of_mut!((*j).cond));
    pthread_mutex_unlock(m);
}

#[repr(C)]
struct InBuff {
    prefix: Range,
    buffer: Buffer,
    filled: usize,
}

#[repr(C)]
struct RoundBuff {
    buffer: *mut u8,
    capacity: usize,
    pos: usize,
}

#[repr(C)]
struct RSyncState {
    hash: u64,
    hitMask: u64,
    primePower: u64,
}

#[repr(C)]
pub struct ZSTDMT_CCtx {
    factory: *mut POOL_ctx,
    jobs: *mut Job,
    bufPool: *mut BufferPool,
    cctxPool: *mut CCtxPool,
    seqPool: *mut BufferPool,
    params: ZSTD_CCtx_params,
    targetSectionSize: usize,
    targetPrefixSize: usize,
    jobReady: i32,
    inBuff: InBuff,
    roundBuff: RoundBuff,
    serial: SerialState,
    rsync: RSyncState,
    jobIDMask: u32,
    doneJobID: u32,
    nextJobID: u32,
    frameEnded: u32,
    allJobsCompleted: u32,
    frameContentSize: u64,
    consumed: u64,
    produced: u64,
    cMem: ZSTD_customMem,
    cdictLocal: *mut ZSTD_CDict,
    cdict: *const ZSTD_CDict,
    flags: u32,
}

unsafe fn free_jobs(jobs: *mut Job, count: u32, mem: ZSTD_customMem) {
    if jobs.is_null() {
        return;
    }
    for i in 0..count as usize {
        let j = jobs.add(i);
        pthread_mutex_destroy(addr_of_mut!((*j).mutex));
        pthread_cond_destroy(addr_of_mut!((*j).cond));
    }
    dealloc(jobs, mem);
}

unsafe fn create_jobs(count: &mut u32, mem: ZSTD_customMem) -> *mut Job {
    let new_count = 1u32.wrapping_shl(u32::BITS - count.leading_zeros());
    let jobs = alloc_zero::<Job>(new_count as usize, mem);
    if jobs.is_null() {
        return jobs;
    }
    *count = new_count;
    let mut e = 0;
    for i in 0..new_count as usize {
        let j = jobs.add(i);
        e |= pthread_mutex_init(addr_of_mut!((*j).mutex), null());
        e |= pthread_cond_init(addr_of_mut!((*j).cond), null());
    }
    if e != 0 {
        free_jobs(jobs, new_count, mem);
        return null_mut();
    }
    jobs
}

unsafe fn job_at(mt: *mut ZSTDMT_CCtx, id: u32) -> *mut Job {
    (*mt).jobs.add((id & (*mt).jobIDMask) as usize)
}

unsafe fn clear_jobs(mt: *mut ZSTDMT_CCtx) {
    if !(*mt).jobs.is_null() {
        for i in 0..=(*mt).jobIDMask as usize {
            let j = (*mt).jobs.add(i);
            release_buffer((*mt).bufPool, (*j).dstBuff);
            write_bytes(j.cast::<u8>(), 0, offset_of!(Job, mutex));
            let offset = offset_of!(Job, cctxPool);
            write_bytes(j.cast::<u8>().add(offset), 0, size_of::<Job>() - offset);
        }
    }
    (*mt).inBuff.buffer = NULL_BUFFER;
    (*mt).inBuff.filled = 0;
    (*mt).jobReady = 0;
    (*mt).allJobsCompleted = 1;
}

unsafe fn wait_for_all_jobs(mt: *mut ZSTDMT_CCtx) {
    while (*mt).doneJobID < (*mt).nextJobID {
        let j = job_at(mt, (*mt).doneJobID);
        let m = addr_of_mut!((*j).mutex);
        pthread_mutex_lock(m);
        while (*j).completed == 0 {
            pthread_cond_wait(addr_of_mut!((*j).cond), m);
        }
        pthread_mutex_unlock(m);
        (*mt).doneJobID += 1;
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTDMT_createCCtx_advanced(
    workers: u32, mem: ZSTD_customMem, pool: *mut POOL_ctx,
) -> *mut ZSTDMT_CCtx {
    if workers == 0 || mem.customAlloc.is_some() != mem.customFree.is_some() {
        return null_mut();
    }
    let mut count = workers.wrapping_add(2);
    let workers = workers.min(256);
    let mt = alloc_zero::<ZSTDMT_CCtx>(1, mem);
    if mt.is_null() {
        return mt;
    }
    ZSTD_CCtxParams_setParameter(addr_of_mut!((*mt).params), 400, workers as i32);
    (*mt).cMem = mem;
    (*mt).allJobsCompleted = 1;
    if pool.is_null() {
        (*mt).factory = POOL_create_advanced(workers as usize, 0, mem);
    } else {
        (*mt).factory = pool;
        (*mt).flags = 1;
    }
    (*mt).jobs = create_jobs(&mut count, mem);
    (*mt).jobIDMask = count.wrapping_sub(1);
    (*mt).bufPool = create_buffer_pool(2 * workers + 3, mem);
    (*mt).cctxPool = create_cctx_pool(workers as i32, mem);
    (*mt).seqPool = create_buffer_pool(workers, mem);
    if !(*mt).seqPool.is_null() {
        set_buffer_size((*mt).seqPool, 0);
    }
    let e = serial_init(addr_of_mut!((*mt).serial));
    if (*mt).factory.is_null() || (*mt).jobs.is_null() || (*mt).bufPool.is_null()
        || (*mt).cctxPool.is_null() || (*mt).seqPool.is_null() || e != 0
    {
        ZSTDMT_freeCCtx(mt);
        return null_mut();
    }
    mt
}

#[no_mangle]
pub unsafe extern "C" fn ZSTDMT_waitForPendingJobs(mt: *mut ZSTDMT_CCtx) {
    if (*mt).allJobsCompleted == 0 {
        wait_for_all_jobs(mt);
        clear_jobs(mt);
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTDMT_freeCCtx(mt: *mut ZSTDMT_CCtx) -> usize {
    if mt.is_null() {
        return 0;
    }
    ZSTDMT_waitForPendingJobs(mt);
    if (*mt).flags & 1 == 0 {
        POOL_free((*mt).factory);
    }
    clear_jobs(mt);
    let mem = (*mt).cMem;
    free_jobs((*mt).jobs, (*mt).jobIDMask.wrapping_add(1), mem);
    free_buffer_pool((*mt).bufPool);
    free_cctx_pool((*mt).cctxPool);
    free_buffer_pool((*mt).seqPool);
    serial_free(addr_of_mut!((*mt).serial));
    ZSTD_freeCDict((*mt).cdictLocal);
    dealloc((*mt).roundBuff.buffer, mem);
    dealloc(mt, mem);
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTDMT_sizeof_CCtx(mt: *mut ZSTDMT_CCtx) -> usize {
    if mt.is_null() {
        return 0;
    }
    size_of::<ZSTDMT_CCtx>()
        + POOL_sizeof((*mt).factory)
        + size_of_buffer_pool((*mt).bufPool)
        + ((*mt).jobIDMask as usize + 1) * size_of::<Job>()
        + size_of_cctx_pool((*mt).cctxPool)
        + size_of_buffer_pool((*mt).seqPool)
        + ZSTD_sizeof_CDict((*mt).cdictLocal)
        + (*mt).roundBuff.capacity
}

unsafe fn resize(mt: *mut ZSTDMT_CCtx, workers: u32) -> usize {
    if (*mt).flags & 1 == 0 && POOL_resize((*mt).factory, workers as usize) != 0 {
        return MEMORY_ERROR;
    }
    let mut count = workers + 2;
    if count > (*mt).jobIDMask + 1 {
        free_jobs((*mt).jobs, (*mt).jobIDMask + 1, (*mt).cMem);
        (*mt).jobIDMask = 0;
        (*mt).jobs = create_jobs(&mut count, (*mt).cMem);
        if (*mt).jobs.is_null() {
            return MEMORY_ERROR;
        }
        (*mt).jobIDMask = count - 1;
    }
    (*mt).bufPool = expand_buffer_pool((*mt).bufPool, 2 * workers + 3);
    if (*mt).bufPool.is_null() {
        return MEMORY_ERROR;
    }
    (*mt).cctxPool = expand_cctx_pool((*mt).cctxPool, workers as i32);
    if (*mt).cctxPool.is_null() {
        return MEMORY_ERROR;
    }
    (*mt).seqPool = expand_buffer_pool((*mt).seqPool, workers);
    if (*mt).seqPool.is_null() {
        return MEMORY_ERROR;
    }
    ZSTD_CCtxParams_setParameter(addr_of_mut!((*mt).params), 400, workers as i32);
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTDMT_updateCParams_whileCompressing(
    mt: *mut ZSTDMT_CCtx, params: *const ZSTD_CCtx_params,
) {
    let window = (*mt).params.cParams.windowLog;
    (*mt).params.compressionLevel = (*params).compressionLevel;
    let mut p = ZSTD_getCParamsFromCCtxParams(params, u64::MAX, 0, 0);
    p.windowLog = window;
    (*mt).params.cParams = p;
}

#[no_mangle]
pub unsafe extern "C" fn ZSTDMT_getFrameProgression(mt: *mut ZSTDMT_CCtx) -> ZSTD_frameProgression {
    let mut result = ZSTD_frameProgression {
        ingested: (*mt).consumed + (*mt).inBuff.filled as u64,
        consumed: (*mt).consumed,
        produced: (*mt).produced,
        flushed: (*mt).produced,
        currentJobID: (*mt).nextJobID,
        nbActiveWorkers: 0,
    };
    let last = (*mt).nextJobID.wrapping_add((*mt).jobReady as u32);
    for id in (*mt).doneJobID..last {
        let j = job_at(mt, id);
        let m = addr_of_mut!((*j).mutex);
        pthread_mutex_lock(m);
        result.ingested += (*j).src.size as u64;
        result.consumed += (*j).consumed as u64;
        if !is_error((*j).cSize) {
            result.produced += (*j).cSize as u64;
            result.flushed += (*j).dstFlushed as u64;
        }
        result.nbActiveWorkers += ((*j).consumed < (*j).src.size) as u32;
        pthread_mutex_unlock(m);
    }
    result
}

#[no_mangle]
pub unsafe extern "C" fn ZSTDMT_toFlushNow(mt: *mut ZSTDMT_CCtx) -> usize {
    if (*mt).doneJobID == (*mt).nextJobID {
        return 0;
    }
    let j = job_at(mt, (*mt).doneJobID);
    let m = addr_of_mut!((*j).mutex);
    pthread_mutex_lock(m);
    let result = if is_error((*j).cSize) { 0 } else { (*j).cSize - (*j).dstFlushed };
    pthread_mutex_unlock(m);
    result
}

unsafe fn target_job_log(p: &ZSTD_CCtx_params) -> u32 {
    if p.ldmParams.enableLdm == LDM_ENABLE {
        21.max(ZSTD_cycleLog(p.cParams.chainLog, p.cParams.strategy) + 3).min(30)
    } else {
        20.max(p.cParams.windowLog + 2).min(30)
    }
}

unsafe fn overlap_size(p: &ZSTD_CCtx_params) -> usize {
    let overlap_log = if p.overlapLog != 0 {
        p.overlapLog
    } else {
        match p.cParams.strategy {
            9 => 9,
            7 | 8 => 8,
            5 | 6 => 7,
            _ => 6,
        }
    };
    let reduction = 9 - overlap_log;
    let log = if p.ldmParams.enableLdm == LDM_ENABLE {
        p.cParams.windowLog.min(target_job_log(p) - 2) as i32 - reduction
    } else if reduction >= 8 {
        0
    } else {
        p.cParams.windowLog as i32 - reduction
    };
    if log == 0 { 0 } else { 1usize.wrapping_shl(log as u32) }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTDMT_initCStream_internal(
    mt: *mut ZSTDMT_CCtx, dict: *const Void, dict_size: usize, dict_type: u32,
    cdict: *const ZSTD_CDict, mut params: ZSTD_CCtx_params, pledged: u64,
) -> usize {
    ZSTDMT_waitForPendingJobs(mt);
    if params.nbWorkers != (*mt).params.nbWorkers {
        let e = resize(mt, params.nbWorkers as u32);
        if is_error(e) {
            return e;
        }
    }
    if params.jobSize != 0 {
        params.jobSize = params.jobSize.clamp(512 << 10, 1024 << 20);
    }
    (*mt).params = params;
    (*mt).frameContentSize = pledged;

    ZSTD_freeCDict((*mt).cdictLocal);
    if !dict.is_null() {
        (*mt).cdictLocal = ZSTD_createCDict_advanced(dict, dict_size, 0, dict_type, params.cParams, (*mt).cMem);
        (*mt).cdict = (*mt).cdictLocal;
        if (*mt).cdictLocal.is_null() {
            return MEMORY_ERROR;
        }
    } else {
        (*mt).cdictLocal = null_mut();
        (*mt).cdict = cdict;
    }

    let prefix = overlap_size(&params);
    let mut section = params.jobSize;
    if section == 0 {
        section = 1usize << target_job_log(&params);
    }
    if params.rsyncable != 0 {
        let bits = usize::BITS - 1 - (section >> 10).leading_zeros() + 10;
        (*mt).rsync.hash = 0;
        (*mt).rsync.hitMask = (1u64 << bits) - 1;
        (*mt).rsync.primePower = PRIME.wrapping_pow(31);
    }
    section = section.max(prefix);
    (*mt).targetPrefixSize = prefix;
    (*mt).targetSectionSize = section;
    set_buffer_size((*mt).bufPool, ZSTD_compressBound(section));

    let window_size = if params.ldmParams.enableLdm == LDM_ENABLE {
        1usize << params.cParams.windowLog
    } else {
        0
    };
    let capacity = window_size.max(section * params.nbWorkers.max(1) as usize)
        + section * (2 + (prefix != 0) as usize);
    if (*mt).roundBuff.capacity < capacity {
        dealloc((*mt).roundBuff.buffer, (*mt).cMem);
        (*mt).roundBuff.buffer = alloc(capacity, (*mt).cMem);
        if (*mt).roundBuff.buffer.is_null() {
            (*mt).roundBuff.capacity = 0;
            return MEMORY_ERROR;
        }
        (*mt).roundBuff.capacity = capacity;
    }
    (*mt).roundBuff.pos = 0;
    (*mt).inBuff.buffer = NULL_BUFFER;
    (*mt).inBuff.filled = 0;
    (*mt).inBuff.prefix = NULL_RANGE;
    (*mt).doneJobID = 0;
    (*mt).nextJobID = 0;
    (*mt).frameEnded = 0;
    (*mt).allJobsCompleted = 0;
    (*mt).consumed = 0;
    (*mt).produced = 0;

    ZSTD_freeCDict((*mt).cdictLocal);
    (*mt).cdictLocal = null_mut();
    (*mt).cdict = null();
    let range = Range { start: dict.cast(), size: dict_size };
    if !dict.is_null() {
        if dict_type == RAW_CONTENT {
            (*mt).inBuff.prefix = range;
        } else {
            (*mt).cdictLocal =
                ZSTD_createCDict_advanced(dict, dict_size, 1, dict_type, params.cParams, (*mt).cMem);
            (*mt).cdict = (*mt).cdictLocal;
            if (*mt).cdictLocal.is_null() {
                return MEMORY_ERROR;
            }
        }
    } else {
        (*mt).cdict = cdict;
    }
    if !serial_reset(addr_of_mut!((*mt).serial), (*mt).seqPool, params, section, range, dict_type) {
        return MEMORY_ERROR;
    }
    0
}

unsafe fn create_job(mt: *mut ZSTDMT_CCtx, size: usize, end: u32) {
    let id = (*mt).nextJobID;
    if id > (*mt).doneJobID.wrapping_add((*mt).jobIDMask) {
        return;
    }
    let j = job_at(mt, id);
    if (*mt).jobReady == 0 {
        let last = end == END;
        let src = (*mt).inBuff.buffer.start.cast_const();
        (*j).src = Range { start: src, size };
        (*j).prefix = (*mt).inBuff.prefix;
        (*j).consumed = 0;
        (*j).cSize = 0;
        (*j).completed = 0;
        (*j).params = (*mt).params;
        (*j).cdict = if id == 0 { (*mt).cdict } else { null() };
        (*j).fullFrameSize = (*mt).frameContentSize;
        (*j).dstBuff = NULL_BUFFER;
        (*j).cctxPool = (*mt).cctxPool;
        (*j).bufPool = (*mt).bufPool;
        (*j).seqPool = (*mt).seqPool;
        (*j).serial = addr_of_mut!((*mt).serial);
        (*j).jobID = id;
        (*j).firstJob = (id == 0) as u32;
        (*j).lastJob = last as u32;
        (*j).frameChecksumNeeded = ((*mt).params.fParams.checksumFlag != 0 && last && id > 0) as u32;
        (*j).dstFlushed = 0;
        (*mt).roundBuff.pos += size;
        (*mt).inBuff.buffer = NULL_BUFFER;
        (*mt).inBuff.filled = 0;
        if !last {
            let prefix_size = size.min((*mt).targetPrefixSize);
            (*mt).inBuff.prefix = Range { start: src.wrapping_add(size - prefix_size), size: prefix_size };
        } else {
            (*mt).inBuff.prefix = NULL_RANGE;
            (*mt).frameEnded = 1;
            if id == 0 {
                (*mt).params.fParams.checksumFlag = 0;
            } else if size == 0 {
                (*j).completed = 1;
                let b = get_buffer((*j).bufPool);
                (*j).dstBuff = b;
                if b.start.is_null() {
                    (*j).cSize = MEMORY_ERROR;
                } else {
                    (*j).src = NULL_RANGE;
                    (*j).cSize = ZSTD_writeLastEmptyBlock(b.start.cast(), b.capacity);
                }
                (*mt).nextJobID = id.wrapping_add(1);
                return;
            }
        }
    }
    if POOL_tryAdd((*mt).factory, compression_job, j.cast()) != 0 {
        (*mt).nextJobID = id.wrapping_add(1);
        (*mt).jobReady = 0;
    } else {
        (*mt).jobReady = 1;
    }
}

unsafe fn flush_produced(
    mt: *mut ZSTDMT_CCtx, out: *mut ZSTD_outBuffer, block: bool, end: u32,
) -> usize {
    let j = job_at(mt, (*mt).doneJobID);
    let m = addr_of_mut!((*j).mutex);
    pthread_mutex_lock(m);
    if block && (*mt).doneJobID < (*mt).nextJobID {
        while (*j).dstFlushed == (*j).cSize {
            if (*j).consumed == (*j).src.size {
                break;
            }
            pthread_cond_wait(addr_of_mut!((*j).cond), m);
        }
    }
    let mut size = (*j).cSize;
    let consumed = (*j).consumed;
    let src_size = (*j).src.size;
    pthread_mutex_unlock(m);
    if is_error(size) {
        wait_for_all_jobs(mt);
        clear_jobs(mt);
        return size;
    }
    if consumed == src_size && (*j).frameChecksumNeeded != 0 {
        let checksum = ZSTD_XXH64_digest(addr_of!((*mt).serial.xxhState)) as u32;
        (*j).dstBuff.start.add(size).cast::<u32>().write_unaligned(checksum.to_le());
        size += 4;
        (*j).cSize += 4;
        (*j).frameChecksumNeeded = 0;
    }
    if size > 0 {
        let n = (size - (*j).dstFlushed).min((*out).size - (*out).pos);
        if n > 0 {
            copy_nonoverlapping(
                (*j).dstBuff.start.add((*j).dstFlushed),
                (*out).dst.cast::<u8>().add((*out).pos), n,
            );
        }
        (*out).pos += n;
        (*j).dstFlushed += n;
        if consumed == src_size && (*j).dstFlushed == size {
            release_buffer((*mt).bufPool, (*j).dstBuff);
            (*j).dstBuff = NULL_BUFFER;
            (*j).cSize = 0;
            (*mt).consumed += src_size as u64;
            (*mt).produced += size as u64;
            (*mt).doneJobID = (*mt).doneJobID.wrapping_add(1);
        }
    }
    if size > (*j).dstFlushed {
        return size - (*j).dstFlushed;
    }
    if src_size > consumed || (*mt).doneJobID < (*mt).nextJobID
        || (*mt).jobReady != 0 || (*mt).inBuff.filled > 0
    {
        return 1;
    }
    (*mt).allJobsCompleted = (*mt).frameEnded;
    (end == END && (*mt).frameEnded == 0) as usize
}

unsafe fn input_in_use(mt: *mut ZSTDMT_CCtx) -> Range {
    if ((*mt).nextJobID as usize) < (*mt).roundBuff.capacity / (*mt).targetSectionSize {
        return NULL_RANGE;
    }
    for id in (*mt).doneJobID..(*mt).nextJobID {
        let j = job_at(mt, id);
        let m = addr_of_mut!((*j).mutex);
        pthread_mutex_lock(m);
        let consumed = (*j).consumed;
        pthread_mutex_unlock(m);
        if consumed < (*j).src.size {
            return if (*j).firstJob != 0 || (*j).prefix.size == 0 {
                (*j).src
            } else {
                (*j).prefix
            };
        }
    }
    NULL_RANGE
}

fn overlaps(b: Buffer, r: Range) -> bool {
    let bs = b.start as usize;
    let rs = r.start as usize;
    let be = bs.wrapping_add(b.capacity);
    let re = rs.wrapping_add(r.size);
    bs != 0 && rs != 0 && bs != be && rs != re && bs < re && rs < be
}

fn overlaps_window(b: Buffer, w: Window) -> bool {
    let prefix = w.base.wrapping_add(w.dictLimit as usize);
    overlaps(b, Range {
        start: w.dictBase.wrapping_add(w.lowLimit as usize),
        size: w.dictLimit.wrapping_sub(w.lowLimit) as usize,
    }) || overlaps(b, Range { start: prefix, size: distance(w.nextSrc, prefix) })
}

unsafe fn wait_for_ldm(mt: *mut ZSTDMT_CCtx, b: Buffer) {
    if (*mt).params.ldmParams.enableLdm == LDM_ENABLE {
        let s = addr_of_mut!((*mt).serial);
        let m = addr_of_mut!((*s).ldmWindowMutex);
        pthread_mutex_lock(m);
        while overlaps_window(b, (*s).ldmWindow) {
            pthread_cond_wait(addr_of_mut!((*s).ldmWindowCond), m);
        }
        pthread_mutex_unlock(m);
    }
}

unsafe fn try_input_range(mt: *mut ZSTDMT_CCtx) -> bool {
    let in_use = input_in_use(mt);
    let section = (*mt).targetSectionSize;
    let start = (*mt).roundBuff.buffer;
    if (*mt).roundBuff.capacity - (*mt).roundBuff.pos < section {
        let prefix = (*mt).inBuff.prefix;
        let b = Buffer { start, capacity: prefix.size };
        if overlaps(b, in_use) {
            return false;
        }
        wait_for_ldm(mt, b);
        if prefix.size != 0 {
            copy(prefix.start, start, prefix.size);
        }
        (*mt).inBuff.prefix.start = start;
        (*mt).roundBuff.pos = prefix.size;
    }
    let b = Buffer { start: start.add((*mt).roundBuff.pos), capacity: section };
    if overlaps(b, in_use) {
        return false;
    }
    wait_for_ldm(mt, b);
    (*mt).inBuff.buffer = b;
    (*mt).inBuff.filled = 0;
    true
}

unsafe fn hash_append(mut hash: u64, start: *const u8, n: usize) -> u64 {
    for i in 0..n {
        hash = hash.wrapping_mul(PRIME).wrapping_add(u64::from(*start.add(i)) + 10);
    }
    hash
}

unsafe fn synchronization_point(mt: *const ZSTDMT_CCtx, input: ZSTD_inBuffer) -> (usize, bool) {
    let available = input.size - input.pos;
    let filled = (*mt).inBuff.filled;
    let to_load = available.min((*mt).targetSectionSize - filled);
    if (*mt).params.rsyncable == 0 || filled + available < BLOCK_SIZE || filled + to_load < 32 {
        return (to_load, false);
    }
    let start = input.src.cast::<u8>().wrapping_add(input.pos);
    let mask = (*mt).rsync.hitMask;
    let power = (*mt).rsync.primePower;
    let mut pos = 0;
    let prev;
    let mut hash;
    if filled < BLOCK_SIZE {
        pos = BLOCK_SIZE - filled;
        if pos >= 32 {
            prev = start.add(pos - 32);
            hash = hash_append(0, prev, 32);
        } else {
            prev = (*mt).inBuff.buffer.start.add(filled - 32).cast_const();
            hash = hash_append(0, prev.add(pos), 32 - pos);
            hash = hash_append(hash, start, pos);
        }
    } else {
        prev = (*mt).inBuff.buffer.start.add(filled - 32).cast_const();
        hash = hash_append(0, prev, 32);
        if hash & mask == mask {
            return (0, true);
        }
    }
    while pos < to_load {
        let removed = if pos < 32 { *prev.add(pos) } else { *start.add(pos - 32) };
        let added = *start.add(pos);
        hash = hash.wrapping_sub((u64::from(removed) + 10).wrapping_mul(power))
            .wrapping_mul(PRIME).wrapping_add(u64::from(added) + 10);
        pos += 1;
        if hash & mask == mask {
            return (pos, true);
        }
    }
    (to_load, false)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTDMT_nextInputSizeHint(mt: *const ZSTDMT_CCtx) -> usize {
    let hint = (*mt).targetSectionSize - (*mt).inBuff.filled;
    if hint == 0 { (*mt).targetSectionSize } else { hint }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTDMT_isFrameEnded(mt: *const ZSTDMT_CCtx) -> u32 {
    (*mt).frameEnded
}

#[no_mangle]
pub unsafe extern "C" fn ZSTDMT_compressStream_generic(
    mt: *mut ZSTDMT_CCtx, out: *mut ZSTD_outBuffer, input: *mut ZSTD_inBuffer, mut end: u32,
) -> usize {
    if (*mt).frameEnded != 0 && end == CONTINUE {
        return STAGE_ERROR;
    }
    let mut forward_input = false;
    if (*mt).jobReady == 0 && (*mt).frameEnded == 0 && (*input).size > (*input).pos {
        if (*mt).inBuff.buffer.start.is_null() {
            try_input_range(mt);
        }
        if !(*mt).inBuff.buffer.start.is_null() {
            let (n, flush) = synchronization_point(mt, *input);
            if flush && end == CONTINUE {
                end = FLUSH;
            }
            if n != 0 {
                copy_nonoverlapping(
                    (*input).src.cast::<u8>().add((*input).pos),
                    (*mt).inBuff.buffer.start.add((*mt).inBuff.filled),
                    n,
                );
            }
            (*input).pos += n;
            (*mt).inBuff.filled += n;
            forward_input = n != 0;
        }
    }
    if (*input).pos < (*input).size && end == END {
        end = FLUSH;
    }
    if (*mt).jobReady != 0 || (*mt).inBuff.filled >= (*mt).targetSectionSize
        || (end != CONTINUE && (*mt).inBuff.filled > 0)
        || (end == END && (*mt).frameEnded == 0)
    {
        create_job(mt, (*mt).inBuff.filled, end);
    }
    let remaining = flush_produced(mt, out, !forward_input, end);
    if (*input).pos < (*input).size && (*mt).frameEnded == 0 {
        remaining.max(1)
    } else {
        remaining
    }
}
