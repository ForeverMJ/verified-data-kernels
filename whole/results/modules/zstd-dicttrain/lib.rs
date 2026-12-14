#![crate_type = "cdylib"]
#![allow(non_snake_case, non_camel_case_types)]

use std::ffi::{c_char, c_int, c_void};
use std::io::{self, Write};
use std::mem::{size_of, MaybeUninit};
use std::ptr::{self, null_mut};
use std::slice;

const MAGIC: u32 = 0xEC30_A437;
const GENERIC: usize = error(1);
const BAD_DICT: usize = error(30);
const CREATION_FAILED: usize = error(34);
const BAD_PARAM: usize = error(42);
const NO_MEMORY: usize = error(64);
const DST_SMALL: usize = error(70);
const BAD_SRC: usize = error(72);
const MIN_DICT: usize = 256;
const BLOCK: usize = 1 << 17;
const REPS: [u32; 3] = [1, 4, 8];

const fn error(code: usize) -> usize {
    0usize.wrapping_sub(code)
}

fn is_error(value: usize) -> bool {
    value > error(120)
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ZDICT_params_t {
    pub compressionLevel: c_int,
    pub notificationLevel: u32,
    pub dictID: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ZDICT_cover_params_t {
    pub k: u32,
    pub d: u32,
    pub steps: u32,
    pub nbThreads: u32,
    pub splitPoint: f64,
    pub shrinkDict: u32,
    pub shrinkDictMaxRegression: u32,
    pub zParams: ZDICT_params_t,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ZDICT_fastCover_params_t {
    pub k: u32,
    pub d: u32,
    pub f: u32,
    pub steps: u32,
    pub nbThreads: u32,
    pub splitPoint: f64,
    pub accel: u32,
    pub shrinkDict: u32,
    pub shrinkDictMaxRegression: u32,
    pub zParams: ZDICT_params_t,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ZDICT_legacy_params_t {
    pub selectivityLevel: u32,
    pub zParams: ZDICT_params_t,
}

#[repr(C, align(8))]
struct PthreadMutex([MaybeUninit<u8>; 40]);

#[repr(C, align(8))]
struct PthreadCond([MaybeUninit<u8>; 48]);

#[repr(C)]
pub struct COVER_best_t {
    mutex: PthreadMutex,
    cond: PthreadCond,
    pub liveJobs: usize,
    pub dict: *mut c_void,
    pub dictSize: usize,
    pub parameters: ZDICT_cover_params_t,
    pub compressedSize: usize,
}

#[repr(C)]
pub struct COVER_epoch_info_t {
    pub num: u32,
    pub size: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct COVER_dictSelection_t {
    pub dictContent: *mut u8,
    pub dictSize: usize,
    pub totalCompressedSize: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CompressionParameters {
    window_log: u32,
    chain_log: u32,
    hash_log: u32,
    search_log: u32,
    min_match: u32,
    target_length: u32,
    strategy: c_int,
}

#[repr(C)]
struct Parameters {
    compression: CompressionParameters,
    content_size_flag: c_int,
    checksum_flag: c_int,
    no_dict_id_flag: c_int,
}

#[repr(C)]
struct CustomMem {
    alloc: Option<unsafe extern "C" fn(*mut c_void, usize) -> *mut c_void>,
    free: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    opaque: *mut c_void,
}

#[repr(C)]
struct SeqDef {
    off_base: u32,
    lit_length: u16,
    ml_base: u16,
}

#[repr(C)]
struct SeqStore {
    sequences_start: *const SeqDef,
    sequences: *const SeqDef,
    lit_start: *const u8,
    lit: *const u8,
    ll_code: *const u8,
    ml_code: *const u8,
    of_code: *const u8,
    max_nb_seq: usize,
    max_nb_lit: usize,
    long_length_type: c_int,
    long_length_pos: u32,
}

#[repr(C)]
struct HufTables {
    table: [usize; 257],
    repeat: c_int,
}

#[repr(C)]
struct FseTables {
    of: [u32; 193],
    ml: [u32; 363],
    ll: [u32; 329],
    repeat: [c_int; 3],
}

#[repr(C)]
struct EntropyTables {
    huf: HufTables,
    fse: FseTables,
}

#[repr(C)]
struct CompressedBlockState {
    entropy: EntropyTables,
    rep: [u32; 3],
}

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn calloc(count: usize, size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
    fn clock() -> std::ffi::c_long;
    fn pthread_mutex_init(m: *mut PthreadMutex, attr: *const c_void) -> c_int;
    fn pthread_mutex_destroy(m: *mut PthreadMutex) -> c_int;
    fn pthread_mutex_lock(m: *mut PthreadMutex) -> c_int;
    fn pthread_mutex_unlock(m: *mut PthreadMutex) -> c_int;
    fn pthread_cond_init(c: *mut PthreadCond, attr: *const c_void) -> c_int;
    fn pthread_cond_destroy(c: *mut PthreadCond) -> c_int;
    fn pthread_cond_wait(c: *mut PthreadCond, m: *mut PthreadMutex) -> c_int;
    fn pthread_cond_signal(c: *mut PthreadCond) -> c_int;
    fn pthread_cond_broadcast(c: *mut PthreadCond) -> c_int;
}

// ABI imports from the companion common, compress, and divsufsort units.
extern "C" {
    fn ERR_getErrorString(code: c_int) -> *const c_char;
    fn ZSTD_XXH64(input: *const c_void, len: usize, seed: u64) -> u64;
    fn ZSTD_getParams(level: c_int, src_size: u64, dict_size: usize) -> Parameters;
    fn ZSTD_compressBound(src_size: usize) -> usize;
    fn ZSTD_createCCtx() -> *mut c_void;
    fn ZSTD_freeCCtx(ctx: *mut c_void) -> usize;
    fn ZSTD_createCDict(dict: *const c_void, size: usize, level: c_int) -> *mut c_void;
    fn ZSTD_createCDict_advanced(
        dict: *const c_void,
        size: usize,
        load_method: c_int,
        content_type: c_int,
        cp: CompressionParameters,
        mem: CustomMem,
    ) -> *mut c_void;
    fn ZSTD_freeCDict(dict: *mut c_void) -> usize;
    fn ZSTD_compress_usingCDict(
        ctx: *mut c_void,
        dst: *mut c_void,
        capacity: usize,
        src: *const c_void,
        size: usize,
        dict: *const c_void,
    ) -> usize;
    fn ZSTD_compressBegin_usingCDict_deprecated(ctx: *mut c_void, dict: *const c_void) -> usize;
    fn ZSTD_compressBlock_deprecated(
        ctx: *mut c_void,
        dst: *mut c_void,
        capacity: usize,
        src: *const c_void,
        size: usize,
    ) -> usize;
    fn ZSTD_getSeqStore(ctx: *const c_void) -> *const SeqStore;
    fn ZSTD_seqToCodes(store: *const SeqStore) -> c_int;
    fn ZSTD_reset_compressedBlockState(bs: *mut CompressedBlockState);
    fn ZSTD_loadCEntropy(
        bs: *mut CompressedBlockState,
        workspace: *mut c_void,
        dict: *const c_void,
        size: usize,
    ) -> usize;
    fn HUF_buildCTable_wksp(
        table: *mut usize,
        counts: *const u32,
        max_symbol: u32,
        max_bits: u32,
        workspace: *mut c_void,
        workspace_size: usize,
    ) -> usize;
    fn HUF_writeCTable_wksp(
        dst: *mut c_void,
        capacity: usize,
        table: *const usize,
        max_symbol: u32,
        log: u32,
        workspace: *mut c_void,
        workspace_size: usize,
    ) -> usize;
    fn FSE_normalizeCount(
        normalized: *mut i16,
        log: u32,
        counts: *const u32,
        total: usize,
        max_symbol: u32,
        low_prob: u32,
    ) -> usize;
    fn FSE_writeNCount(
        dst: *mut c_void,
        capacity: usize,
        normalized: *const i16,
        max_symbol: u32,
        log: u32,
    ) -> usize;
    fn POOL_create(threads: usize, queue_size: usize) -> *mut c_void;
    fn POOL_free(pool: *mut c_void);
    fn POOL_add(pool: *mut c_void, job: unsafe extern "C" fn(*mut c_void), opaque: *mut c_void);
    fn divsufsort(text: *const u8, suffix: *mut c_int, length: c_int, open_mp: c_int) -> c_int;
}

struct Heap<T>(*mut T);

impl<T> Heap<T> {
    fn alloc(len: usize) -> Self {
        Self(match len.checked_mul(size_of::<T>()) {
            Some(bytes) => unsafe { malloc(bytes).cast() },
            None => null_mut(),
        })
    }

    fn zeroed(len: usize) -> Self {
        Self(unsafe { calloc(len, size_of::<T>()).cast() })
    }

    fn into_raw(mut self) -> *mut T {
        let p = self.0;
        self.0 = null_mut();
        p
    }
}

impl<T> Drop for Heap<T> {
    fn drop(&mut self) {
        unsafe { free(self.0.cast()) }
    }
}

struct Compressor(*mut c_void);
struct CompressionDict(*mut c_void);
struct Pool(*mut c_void);

impl Drop for Compressor {
    fn drop(&mut self) {
        unsafe { ZSTD_freeCCtx(self.0) };
    }
}

impl Drop for CompressionDict {
    fn drop(&mut self) {
        unsafe { ZSTD_freeCDict(self.0) };
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        unsafe { POOL_free(self.0) }
    }
}

fn log(level: c_int, threshold: c_int, message: std::fmt::Arguments<'_>) {
    if level >= threshold {
        let mut stderr = io::stderr().lock();
        let _ = stderr.write_fmt(message);
        let _ = stderr.flush();
    }
}

unsafe fn read32(p: *const u8) -> u32 {
    u32::from_le(ptr::read_unaligned(p.cast()))
}

unsafe fn read64(p: *const u8) -> u64 {
    u64::from_le(ptr::read_unaligned(p.cast()))
}

unsafe fn write32(p: *mut u8, value: u32) {
    ptr::write_unaligned(p.cast(), value.to_le());
}

fn nonzero_default(value: u32, default: u32) -> u32 {
    if value == 0 { default } else { value }
}

#[no_mangle]
pub extern "C" fn ZDICT_isError(errorCode: usize) -> u32 {
    is_error(errorCode) as u32
}

#[no_mangle]
pub extern "C" fn ZDICT_getErrorName(errorCode: usize) -> *const c_char {
    let code = if is_error(errorCode) { error(errorCode) as c_int } else { 0 };
    unsafe { ERR_getErrorString(code) }
}

#[no_mangle]
pub unsafe extern "C" fn ZDICT_getDictID(dictBuffer: *const c_void, dictSize: usize) -> u32 {
    let dict = dictBuffer.cast::<u8>();
    if dictSize < 8 || read32(dict) != MAGIC {
        return 0;
    }
    read32(dict.add(4))
}

#[no_mangle]
pub unsafe extern "C" fn ZDICT_getDictHeaderSize(
    dictBuffer: *const c_void,
    dictSize: usize,
) -> usize {
    if dictSize <= 8 || read32(dictBuffer.cast()) != MAGIC {
        return BAD_DICT;
    }
    let state = Heap::<CompressedBlockState>::alloc(1);
    let workspace = Heap::<u32>::alloc(((8 << 10) + 512) / size_of::<u32>());
    if state.0.is_null() || workspace.0.is_null() {
        return NO_MEMORY;
    }
    ZSTD_reset_compressedBlockState(state.0);
    ZSTD_loadCEntropy(state.0, workspace.0.cast(), dictBuffer, dictSize)
}

#[no_mangle]
pub unsafe extern "C" fn COVER_sum(samplesSizes: *const usize, nbSamples: u32) -> usize {
    let mut total = 0usize;
    for i in 0..nbSamples as usize {
        total = total.wrapping_add(*samplesSizes.add(i));
    }
    total
}

struct EntropyCounts {
    lit: [u32; 256],
    of: [u32; 31],
    ml: [u32; 53],
    ll: [u32; 36],
    offsets: [u32; 1024],
}

impl EntropyCounts {
    unsafe fn add_sample(
        &mut self,
        ctx: *mut c_void,
        dict: *mut c_void,
        work: *mut c_void,
        src: *const u8,
        size: usize,
        level: c_int,
    ) {
        if is_error(ZSTD_compressBegin_usingCDict_deprecated(ctx, dict)) {
            log(level, 1, format_args!("warning : ZSTD_compressBegin_usingCDict failed \n"));
            return;
        }
        let compressed = ZSTD_compressBlock_deprecated(ctx, work, BLOCK, src.cast(), size);
        if is_error(compressed) {
            log(level, 3, format_args!("warning : could not compress sample size {} \n", size));
            return;
        }
        if compressed == 0 {
            return;
        }
        let store_ptr = ZSTD_getSeqStore(ctx);
        let lit_start = (*store_ptr).lit_start;
        let lit_end = (*store_ptr).lit;
        let mut p = lit_start;
        while p < lit_end {
            let count = &mut self.lit[*p as usize];
            *count = count.wrapping_add(1);
            p = p.add(1);
        }
        let seq = (*store_ptr).sequences_start;
        let n = (*store_ptr).sequences.offset_from(seq) as usize;
        ZSTD_seqToCodes(store_ptr);
        for (counts, codes) in [
            (&mut self.of[..], (*store_ptr).of_code),
            (&mut self.ml[..], (*store_ptr).ml_code),
            (&mut self.ll[..], (*store_ptr).ll_code),
        ] {
            for i in 0..n {
                let count = counts.get_unchecked_mut(*codes.add(i) as usize);
                *count = count.wrapping_add(1);
            }
        }
        if n >= 2 {
            for (i, increment) in [(0, 3), (1, 1)] {
                let offset = (*seq.add(i)).off_base.wrapping_sub(3) as usize;
                let offset = if offset < self.offsets.len() { offset } else { 0 };
                self.offsets[offset] = self.offsets[offset].wrapping_add(increment);
            }
        }
    }
}

unsafe fn normalize(
    dst: *mut i16,
    counts: &[u32],
    max_symbol: u32,
    table_log: u32,
    label: &str,
    level: c_int,
) -> Result<u32, usize> {
    let total = counts[..=max_symbol as usize]
        .iter()
        .fold(0u32, |sum, &n| sum.wrapping_add(n));
    let result = FSE_normalizeCount(dst, table_log, counts.as_ptr(), total as usize, max_symbol, 1);
    if is_error(result) {
        log(level, 1, format_args!("FSE_normalizeCount error with {} \n", label));
        Err(result)
    } else {
        Ok(result as u32)
    }
}

unsafe fn entropy(
    dst: *mut u8,
    capacity: usize,
    params: ZDICT_params_t,
    samples: *const c_void,
    sizes: *const usize,
    n: u32,
    dict: *const u8,
    dict_size: usize,
) -> Result<usize, usize> {
    let max_of = 31u32.wrapping_sub((dict_size as u32).wrapping_add(BLOCK as u32).leading_zeros());
    let display = params.notificationLevel as c_int;
    if max_of > 30 {
        return Err(CREATION_FAILED);
    }
    let mut counts = EntropyCounts {
        lit: [1; 256],
        of: [0; 31],
        ml: [1; 53],
        ll: [1; 36],
        offsets: [0; 1024],
    };
    counts.of[..=max_of as usize].fill(1);
    for &rep in &REPS {
        counts.offsets[rep as usize] = 1;
    }
    let level = if params.compressionLevel == 0 { 3 } else { params.compressionLevel };
    let avg = COVER_sum(sizes, n) / (n as usize).max(1);
    let cp = ZSTD_getParams(level, avg as u64, dict_size).compression;
    let cd = CompressionDict(ZSTD_createCDict_advanced(
        dict.cast(),
        dict_size,
        1,
        1,
        cp,
        CustomMem { alloc: None, free: None, opaque: null_mut() },
    ));
    let cc = Compressor(ZSTD_createCCtx());
    let work = Heap::<u8>::alloc(BLOCK);
    if cd.0.is_null() || cc.0.is_null() || work.0.is_null() {
        log(display, 1, format_args!("Not enough memory \n"));
        return Err(NO_MEMORY);
    }
    let max_block = BLOCK.min(1usize << cp.window_log);
    let mut pos = 0usize;
    for i in 0..n as usize {
        let size = *sizes.add(i);
        counts.add_sample(
            cc.0, cd.0, work.0.cast(), samples.cast::<u8>().wrapping_add(pos),
            size.min(max_block), display,
        );
        pos = pos.wrapping_add(size);
    }
    if display >= 4 {
        log(display, 4, format_args!("Offset Code Frequencies : \n"));
        for i in 0..=max_of as usize {
            log(display, 4, format_args!("{:2} :{:7} \n", i, counts.of[i]));
        }
    }

    let mut workspace = [MaybeUninit::<u32>::uninit(); 4 * 256 + 192];
    let mut table = [MaybeUninit::<usize>::uninit(); 257];
    let wk = workspace.as_mut_ptr().cast::<c_void>();
    let wk_size = size_of::<[u32; 4 * 256 + 192]>();
    let ct = table.as_mut_ptr().cast::<usize>();
    let mut hlog = HUF_buildCTable_wksp(ct, counts.lit.as_ptr(), 255, 11, wk, wk_size);
    if is_error(hlog) {
        log(display, 1, format_args!(" HUF_buildCTable error \n"));
        return Err(hlog);
    }
    if hlog == 8 {
        log(display, 2, format_args!(
            "warning : pathological dataset : literals are not compressible : samples are noisy or too regular \n"
        ));
        counts.lit.fill(2);
        counts.lit[0] = 4;
        counts.lit[253] = 1;
        counts.lit[254] = 1;
        hlog = HUF_buildCTable_wksp(ct, counts.lit.as_ptr(), 255, 11, wk, wk_size);
    }

    let mut of = [0i16; 31];
    let mut ml = [0i16; 53];
    let mut ll = [0i16; 36];
    let of_log = normalize(of.as_mut_ptr(), &counts.of, max_of, 8, "offcodeCount", display)?;
    let ml_log = normalize(ml.as_mut_ptr(), &counts.ml, 52, 9, "matchLengthCount", display)?;
    let ll_log = normalize(ll.as_mut_ptr(), &counts.ll, 35, 9, "litLengthCount", display)?;
    let mut written = HUF_writeCTable_wksp(dst.cast(), capacity, ct, 255, hlog as u32, wk, wk_size);
    if is_error(written) {
        log(display, 1, format_args!("HUF_writeCTable error \n"));
        return Err(written);
    }
    for (table, symbol, log_size, label) in [
        (&of[..], 30, of_log, "offcodeCount"),
        (&ml[..], 52, ml_log, "matchLengthCount"),
        (&ll[..], 35, ll_log, "litlengthCount"),
    ] {
        let count = FSE_writeNCount(dst.add(written).cast(), capacity - written, table.as_ptr(), symbol, log_size);
        if is_error(count) {
            log(display, 1, format_args!("FSE_writeNCount error with {} \n", label));
            return Err(count);
        }
        written += count;
    }
    if capacity - written < 12 {
        log(display, 1, format_args!("not enough space to write RepOffsets \n"));
        return Err(DST_SMALL);
    }
    for (i, &rep) in REPS.iter().enumerate() {
        write32(dst.add(written + i * 4), rep);
    }
    Ok(written + 12)
}

unsafe fn dictionary_id(content: *const u8, len: usize, requested: u32) -> u32 {
    let hash = ZSTD_XXH64(content.cast(), len, 0);
    nonzero_default(requested, (hash % ((1u64 << 31) - 32768) + 32768) as u32)
}

fn log_statistics(level: u32) {
    if level >= 2 {
        log(2, 2, format_args!("\r{:70}\rstatistics ... \n", ""));
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZDICT_finalizeDictionary(
    dstDictBuffer: *mut c_void,
    maxDictSize: usize,
    dictContent: *const c_void,
    dictContentSize: usize,
    samplesBuffer: *const c_void,
    samplesSizes: *const usize,
    nbSamples: u32,
    parameters: ZDICT_params_t,
) -> usize {
    if maxDictSize < dictContentSize || maxDictSize < MIN_DICT {
        return DST_SMALL;
    }
    let mut header = [0u8; MIN_DICT];
    let content = dictContent.cast::<u8>();
    write32(header.as_mut_ptr(), MAGIC);
    write32(header.as_mut_ptr().add(4), dictionary_id(content, dictContentSize, parameters.dictID));
    log_statistics(parameters.notificationLevel);
    let h = match entropy(
        header.as_mut_ptr().add(8), header.len() - 8, parameters,
        samplesBuffer, samplesSizes, nbSamples, content, dictContentSize,
    ) {
        Ok(size) => 8 + size,
        Err(e) => return e,
    };
    let keep = dictContentSize.min(maxDictSize - h);
    let padding = 8usize.saturating_sub(keep);
    if h + padding + keep > maxDictSize {
        return DST_SMALL;
    }
    let out = dstDictBuffer.cast::<u8>();
    if keep != 0 {
        ptr::copy(content.add(dictContentSize - keep), out.add(h + padding), keep);
    }
    ptr::copy_nonoverlapping(header.as_ptr(), out, h);
    ptr::write_bytes(out.add(h), 0, padding);
    h + padding + keep
}

unsafe fn add_entropy_advanced(
    dict: *mut u8,
    content_size: usize,
    capacity: usize,
    samples: *const c_void,
    sizes: *const usize,
    n: u32,
    params: ZDICT_params_t,
) -> usize {
    if capacity < 8 || content_size > capacity {
        return DST_SMALL;
    }
    let content = dict.add(capacity - content_size);
    log_statistics(params.notificationLevel);
    let h = match entropy(dict.add(8), capacity - 8, params, samples, sizes, n, content, content_size) {
        Ok(size) => size + 8,
        Err(e) => return e,
    };
    write32(dict, MAGIC);
    write32(dict.add(4), dictionary_id(content, content_size, params.dictID));
    if content_size < capacity - h {
        ptr::copy(content, dict.add(h), content_size);
    }
    capacity.min(h + content_size)
}

#[no_mangle]
pub unsafe extern "C" fn ZDICT_addEntropyTablesFromBuffer(
    dictBuffer: *mut c_void,
    dictContentSize: usize,
    dictBufferCapacity: usize,
    samplesBuffer: *const c_void,
    samplesSizes: *const usize,
    nbSamples: u32,
) -> usize {
    add_entropy_advanced(
        dictBuffer.cast(), dictContentSize, dictBufferCapacity, samplesBuffer,
        samplesSizes, nbSamples, ZDICT_params_t::default(),
    )
}

#[no_mangle]
pub extern "C" fn COVER_warnOnSmallCorpus(maxDictSize: usize, nbDmers: usize, displayLevel: c_int) {
    let ratio = nbDmers as f64 / maxDictSize as f64;
    if ratio >= 10.0 {
        return;
    }
    log(displayLevel, 1, format_args!(
        "WARNING: The maximum dictionary size {} is too large compared to the source size {}! \
         size(source)/size(dictionary) = {:.6}, but it should be >= 10! This may lead to a subpar \
         dictionary! We recommend training on sources at least 10x, and preferably 100x the size \
         of the dictionary! \n", maxDictSize as u32, nbDmers as u32, ratio,
    ));
}

#[no_mangle]
pub extern "C" fn COVER_computeEpochs(maxDictSize: u32, nbDmers: u32, k: u32, passes: u32) -> COVER_epoch_info_t {
    if k == 0 || passes == 0 || nbDmers == 0 {
        return COVER_epoch_info_t { num: 0, size: 0 };
    }
    let minimum = k.wrapping_mul(10);
    let num = (maxDictSize / k / passes).max(1);
    let size = nbDmers / num;
    if size >= minimum {
        return COVER_epoch_info_t { num, size };
    }
    let size = minimum.min(nbDmers);
    COVER_epoch_info_t { num: nbDmers / size, size }
}

#[no_mangle]
pub unsafe extern "C" fn COVER_checkTotalCompressedSize(
    parameters: ZDICT_cover_params_t,
    samplesSizes: *const usize,
    samples: *const u8,
    offsets: *mut usize,
    nbTrainSamples: usize,
    nbSamples: usize,
    dict: *mut u8,
    dictBufferCapacity: usize,
) -> usize {
    let first = if parameters.splitPoint < 1.0 { nbTrainSamples } else { 0 };
    let mut max_sample = 0;
    for i in first..nbSamples {
        max_sample = max_sample.max(*samplesSizes.add(i));
    }
    let cap = ZSTD_compressBound(max_sample);
    let dst = Heap::<u8>::alloc(cap);
    let cc = Compressor(ZSTD_createCCtx());
    let cd = CompressionDict(ZSTD_createCDict(
        dict.cast(), dictBufferCapacity, parameters.zParams.compressionLevel,
    ));
    if dst.0.is_null() || cc.0.is_null() || cd.0.is_null() {
        return GENERIC;
    }
    let mut total = dictBufferCapacity;
    for i in first..nbSamples {
        let r = ZSTD_compress_usingCDict(
            cc.0, dst.0.cast(), cap, samples.add(*offsets.add(i)).cast(), *samplesSizes.add(i), cd.0,
        );
        if is_error(r) {
            return r;
        }
        total = total.wrapping_add(r);
    }
    total
}

#[no_mangle]
pub unsafe extern "C" fn COVER_best_init(best: *mut COVER_best_t) {
    if best.is_null() {
        return;
    }
    pthread_mutex_init(ptr::addr_of_mut!((*best).mutex), ptr::null());
    pthread_cond_init(ptr::addr_of_mut!((*best).cond), ptr::null());
    ptr::addr_of_mut!((*best).liveJobs).write(0);
    ptr::addr_of_mut!((*best).dict).write(null_mut());
    ptr::addr_of_mut!((*best).dictSize).write(0);
    ptr::addr_of_mut!((*best).compressedSize).write(usize::MAX);
    ptr::addr_of_mut!((*best).parameters).cast::<u8>().write_bytes(
        0, size_of::<ZDICT_cover_params_t>(),
    );
}

#[no_mangle]
pub unsafe extern "C" fn COVER_best_wait(best: *mut COVER_best_t) {
    if best.is_null() {
        return;
    }
    let m = ptr::addr_of_mut!((*best).mutex);
    let c = ptr::addr_of_mut!((*best).cond);
    pthread_mutex_lock(m);
    while (*best).liveJobs != 0 {
        pthread_cond_wait(c, m);
    }
    pthread_mutex_unlock(m);
}

#[no_mangle]
pub unsafe extern "C" fn COVER_best_destroy(best: *mut COVER_best_t) {
    if best.is_null() {
        return;
    }
    COVER_best_wait(best);
    free((*best).dict);
    pthread_mutex_destroy(ptr::addr_of_mut!((*best).mutex));
    pthread_cond_destroy(ptr::addr_of_mut!((*best).cond));
}

#[no_mangle]
pub unsafe extern "C" fn COVER_best_start(best: *mut COVER_best_t) {
    if best.is_null() {
        return;
    }
    let m = ptr::addr_of_mut!((*best).mutex);
    pthread_mutex_lock(m);
    (*best).liveJobs = (*best).liveJobs.wrapping_add(1);
    pthread_mutex_unlock(m);
}

#[no_mangle]
pub unsafe extern "C" fn COVER_best_finish(
    best: *mut COVER_best_t,
    parameters: ZDICT_cover_params_t,
    selection: COVER_dictSelection_t,
) {
    if best.is_null() {
        return;
    }
    let m = ptr::addr_of_mut!((*best).mutex);
    let c = ptr::addr_of_mut!((*best).cond);
    pthread_mutex_lock(m);
    (*best).liveJobs = (*best).liveJobs.wrapping_sub(1);
    let remaining = (*best).liveJobs;
    if selection.totalCompressedSize < (*best).compressedSize {
        if (*best).dict.is_null() || (*best).dictSize < selection.dictSize {
            free((*best).dict);
            (*best).dict = malloc(selection.dictSize);
            if (*best).dict.is_null() {
                (*best).compressedSize = GENERIC;
                (*best).dictSize = 0;
                pthread_cond_signal(c);
                pthread_mutex_unlock(m);
                return;
            }
        }
        if !selection.dictContent.is_null() {
            ptr::copy_nonoverlapping(selection.dictContent, (*best).dict.cast(), selection.dictSize);
            (*best).dictSize = selection.dictSize;
            (*best).parameters = parameters;
            (*best).compressedSize = selection.totalCompressedSize;
        }
    }
    if remaining == 0 {
        pthread_cond_broadcast(c);
    }
    pthread_mutex_unlock(m);
}

#[no_mangle]
pub extern "C" fn COVER_dictSelectionError(error: usize) -> COVER_dictSelection_t {
    COVER_dictSelection_t { dictContent: null_mut(), dictSize: 0, totalCompressedSize: error }
}

#[no_mangle]
pub extern "C" fn COVER_dictSelectionIsError(selection: COVER_dictSelection_t) -> u32 {
    (is_error(selection.totalCompressedSize) || selection.dictContent.is_null()) as u32
}

#[no_mangle]
pub unsafe extern "C" fn COVER_dictSelectionFree(selection: COVER_dictSelection_t) {
    free(selection.dictContent.cast());
}

#[no_mangle]
pub unsafe extern "C" fn COVER_selectDict(
    customDictContent: *mut u8,
    dictBufferCapacity: usize,
    dictContentSize: usize,
    samplesBuffer: *const u8,
    samplesSizes: *const usize,
    nbFinalizeSamples: u32,
    nbCheckSamples: usize,
    nbSamples: usize,
    params: ZDICT_cover_params_t,
    offsets: *mut usize,
    _totalCompressedSize: usize,
) -> COVER_dictSelection_t {
    let largest = Heap::<u8>::alloc(dictBufferCapacity);
    let candidate = Heap::<u8>::alloc(dictBufferCapacity);
    if largest.0.is_null() || candidate.0.is_null() {
        return COVER_dictSelectionError(dictContentSize);
    }
    let evaluate = |dst: *mut u8, content: *const u8, len: usize| {
        let size = ZDICT_finalizeDictionary(
            dst.cast(), dictBufferCapacity, content.cast(), len, samplesBuffer.cast(),
            samplesSizes, nbFinalizeSamples, params.zParams,
        );
        if is_error(size) {
            return Err(size);
        }
        let compressed = COVER_checkTotalCompressedSize(
            params, samplesSizes, samplesBuffer, offsets, nbCheckSamples, nbSamples, dst, size,
        );
        if is_error(compressed) { Err(compressed) } else { Ok((size, compressed)) }
    };
    if dictContentSize != 0 {
        ptr::copy_nonoverlapping(customDictContent, largest.0, dictContentSize);
    }
    let (largest_size, largest_cost) = match evaluate(largest.0, customDictContent, dictContentSize) {
        Ok(result) => result,
        Err(e) => return COVER_dictSelectionError(e),
    };
    if params.shrinkDict != 0 {
        let tolerance = params.shrinkDictMaxRegression as f64 / 100.0 + 1.0;
        let mut len = MIN_DICT;
        while len < dictContentSize {
            ptr::copy_nonoverlapping(largest.0, candidate.0, largest_size);
            let suffix = customDictContent.add(dictContentSize - len);
            let (size, cost) = match evaluate(candidate.0, suffix, len) {
                Ok(result) => result,
                Err(e) => return COVER_dictSelectionError(e),
            };
            if cost as f64 <= largest_cost as f64 * tolerance {
                return COVER_dictSelection_t {
                    dictContent: candidate.into_raw(), dictSize: size, totalCompressedSize: cost,
                };
            }
            match len.checked_mul(2) {
                Some(next) => len = next,
                None => break,
            }
        }
    }
    COVER_dictSelection_t {
        dictContent: largest.into_raw(), dictSize: largest_size, totalCompressedSize: largest_cost,
    }
}

#[derive(Clone, Copy)]
enum Algorithm {
    Cover,
    Fast { f: u32, accel: u32 },
}

const FINALIZE_PERCENT: [usize; 11] = [100, 100, 50, 34, 25, 20, 17, 14, 13, 11, 10];

impl Algorithm {
    fn is_fast(self) -> bool {
        matches!(self, Self::Fast { .. })
    }

    fn label(self) -> &'static str {
        if self.is_fast() { "FASTCOVER" } else { "Cover" }
    }

    fn finalize_count(self, n: u32) -> u32 {
        match self {
            Self::Cover => n,
            Self::Fast { accel, .. } => (n as usize * FINALIZE_PERCENT[accel as usize] / 100) as u32,
        }
    }

    fn check(self, p: ZDICT_cover_params_t, capacity: usize) -> bool {
        if p.d == 0 || p.k == 0 || p.k as usize > capacity || p.d > p.k ||
            p.splitPoint <= 0.0 || p.splitPoint > 1.0
        {
            return false;
        }
        match self {
            Self::Cover => true,
            Self::Fast { f, accel } => {
                (p.d == 6 || p.d == 8) && (1..=31).contains(&f) && (1..=10).contains(&accel)
            }
        }
    }
}

unsafe fn fast_hash(p: *const u8, f: u32, d: u32) -> usize {
    let value = read64(p);
    let h = if d == 6 {
        (value << 16).wrapping_mul(227718039650203)
    } else {
        value.wrapping_mul(0xCF1B_BCDC_B7A5_6463)
    };
    (h >> (64 - f)) as usize
}

fn cover_params(p: ZDICT_fastCover_params_t) -> ZDICT_cover_params_t {
    ZDICT_cover_params_t {
        k: p.k, d: p.d, steps: p.steps, nbThreads: p.nbThreads, splitPoint: p.splitPoint,
        shrinkDict: p.shrinkDict, shrinkDictMaxRegression: 0, zParams: p.zParams,
    }
}

struct Corpus {
    samples: *const u8,
    sizes: *const usize,
    offsets: Heap<usize>,
    n: u32,
    train: u32,
    dmers: usize,
    d: u32,
    freq_len: usize,
    freqs: Heap<u32>,
    dmer_at: Heap<u32>,
    algorithm: Algorithm,
    display: c_int,
}

impl Corpus {
    unsafe fn new(
        samples: *const u8,
        sizes: *const usize,
        n: u32,
        d: u32,
        split: f64,
        algorithm: Algorithm,
        display: c_int,
    ) -> Result<Self, usize> {
        let total = COVER_sum(sizes, n);
        let train = if split < 1.0 { (n as f64 * split) as u32 } else { n };
        let test = if split < 1.0 { n - train } else { n };
        let train_size = if split < 1.0 { COVER_sum(sizes, train) } else { total };
        let test_size = total.wrapping_sub(if split < 1.0 { train_size } else { 0 });
        let read_len = (d as usize).max(8);
        if total < read_len || total >= u32::MAX as usize {
            log(display, 1, format_args!(
                "Total samples size is too large ({} MB), maximum size is {} MB\n",
                (total >> 20) as u32, u32::MAX >> 20,
            ));
            return Err(BAD_SRC);
        }
        if !algorithm.is_fast() && train_size < read_len {
            log(display, 1, format_args!(
                "Training samples size is too small ({}), minimum size is {}\n", train_size as u32, read_len,
            ));
            return Err(BAD_SRC);
        }
        if train < 5 {
            log(display, 1, format_args!(
                "Total number of training samples is {} and is invalid{}\n",
                train, if algorithm.is_fast() { "" } else { "." },
            ));
            return Err(BAD_SRC);
        }
        if test < 1 {
            log(display, 1, format_args!("Total number of testing samples is {} and is invalid.\n", test));
            return Err(BAD_SRC);
        }
        if train_size < read_len {
            log(display, 1, format_args!("Total training samples size is {} and is invalid.\n", train_size));
            return Err(BAD_SRC);
        }
        log(display, 2, format_args!("Training on {} samples of total size {}\n", train, train_size as u32));
        log(display, 2, format_args!("Testing on {} samples of total size {}\n", test, test_size as u32));
        let dmers = train_size - read_len + 1;
        let offsets = if algorithm.is_fast() {
            Heap::<usize>::zeroed(n as usize + 1)
        } else {
            Heap::<usize>::alloc(n as usize + 1)
        };
        if offsets.0.is_null() {
            log(display, 1, format_args!("Failed to allocate scratch buffers\n"));
            return Err(NO_MEMORY);
        }
        offsets.0.write(0);
        for i in 0..n as usize {
            offsets.0.add(i + 1).write((*offsets.0.add(i)).wrapping_add(*sizes.add(i)));
        }

        let (freqs, dmer_at, freq_len) = match algorithm {
            Algorithm::Cover => {
                let suffix = Heap::<u32>::alloc(dmers);
                let dmer_at = Heap::<u32>::alloc(dmers);
                if suffix.0.is_null() || dmer_at.0.is_null() {
                    log(display, 1, format_args!("Failed to allocate scratch buffers\n"));
                    return Err(NO_MEMORY);
                }
                for i in 0..dmers {
                    suffix.0.add(i).write(i as u32);
                }
                log(display, 2, format_args!("Constructing partial suffix array\n"));
                let cmp = |a: u32, b: u32| {
                    let pa = samples.add(a as usize);
                    let pb = samples.add(b as usize);
                    if d <= 8 {
                        let mask = u64::MAX >> (64 - 8 * d);
                        (read64(pa) & mask).cmp(&(read64(pb) & mask))
                    } else {
                        slice::from_raw_parts(pa, d as usize).cmp(slice::from_raw_parts(pb, d as usize))
                    }
                };
                slice::from_raw_parts_mut(suffix.0, dmers)
                    .sort_unstable_by(|&a, &b| cmp(a, b).then_with(|| a.cmp(&b)));
                log(display, 2, format_args!("Computing frequencies\n"));
                let sample_offsets = slice::from_raw_parts(offsets.0, n as usize + 1);
                let mut start = 0;
                while start < dmers {
                    let first = *suffix.0.add(start);
                    let mut end = start + 1;
                    while end < dmers && cmp(first, *suffix.0.add(end)).is_eq() {
                        end += 1;
                    }
                    let mut frequency = 0u32;
                    let mut low = 0;
                    let mut sample_end = 0;
                    for i in start..end {
                        let p = *suffix.0.add(i) as usize;
                        dmer_at.0.add(p).write(start as u32);
                        if p >= sample_end {
                            frequency = frequency.wrapping_add(1);
                            if i + 1 < end {
                                let rel = sample_offsets[low..n as usize].partition_point(|&x| x < p);
                                low += rel;
                                sample_end = sample_offsets[low];
                                low += 1;
                            }
                        }
                    }
                    suffix.0.add(start).write(frequency);
                    start = end;
                }
                (suffix, dmer_at, dmers)
            }
            Algorithm::Fast { f, accel } => {
                let len = match 1usize.checked_shl(f) {
                    Some(len) if f > 0 => len,
                    _ => return Err(NO_MEMORY),
                };
                let freqs = Heap::<u32>::zeroed(len);
                if freqs.0.is_null() {
                    log(display, 1, format_args!("Failed to allocate frequency table \n"));
                    return Err(NO_MEMORY);
                }
                log(display, 2, format_args!("Computing frequencies\n"));
                for i in 0..train as usize {
                    let mut p = *offsets.0.add(i);
                    let end = *offsets.0.add(i + 1);
                    while p + read_len <= end {
                        let cell = freqs.0.add(fast_hash(samples.add(p), f, d));
                        *cell = (*cell).wrapping_add(1);
                        p += accel as usize;
                    }
                }
                (freqs, Heap(null_mut()), len)
            }
        };
        Ok(Self {
            samples, sizes, offsets, n, train, dmers, d, freq_len, freqs, dmer_at, algorithm, display,
        })
    }

    unsafe fn id(&self, pos: usize) -> usize {
        match self.algorithm {
            Algorithm::Cover => *self.dmer_at.0.add(pos) as usize,
            Algorithm::Fast { f, .. } => fast_hash(self.samples.add(pos), f, self.d),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MapPair {
    key: u32,
    value: u32,
}

struct CoverMap {
    entries: Heap<MapPair>,
    log: u32,
    mask: usize,
}

impl CoverMap {
    fn new(window: u32) -> Result<Self, usize> {
        let log = 33 - window.leading_zeros();
        let size = match 1usize.checked_shl(log) {
            Some(size) if log <= 32 => size,
            _ => return Err(NO_MEMORY),
        };
        let entries: Heap<MapPair> = Heap::alloc(size);
        if entries.0.is_null() {
            return Err(NO_MEMORY);
        }
        Ok(Self { entries, log, mask: size - 1 })
    }

    unsafe fn clear(&mut self) {
        self.entries.0.write_bytes(255, self.mask + 1);
    }

    fn hash(&self, key: u32) -> usize {
        (key.wrapping_mul(2654435761) >> (32 - self.log)) as usize
    }

    unsafe fn index(&self, key: u32) -> usize {
        let mut i = self.hash(key);
        loop {
            let pair = *self.entries.0.add(i);
            if pair.value == u32::MAX || pair.key == key {
                return i;
            }
            i = (i + 1) & self.mask;
        }
    }

    unsafe fn add(&mut self, key: u32) -> bool {
        let cell = self.entries.0.add(self.index(key));
        if (*cell).value == u32::MAX {
            cell.write(MapPair { key, value: 1 });
            true
        } else {
            (*cell).value = (*cell).value.wrapping_add(1);
            false
        }
    }

    unsafe fn remove(&mut self, key: u32) -> bool {
        let mut i = self.index(key);
        let mut hole = self.entries.0.add(i);
        (*hole).value = (*hole).value.wrapping_sub(1);
        if (*hole).value != 0 {
            return false;
        }
        let mut shift = 1;
        loop {
            i = (i + 1) & self.mask;
            let current = self.entries.0.add(i);
            let pair = *current;
            if pair.value == u32::MAX {
                (*hole).value = u32::MAX;
                return true;
            }
            if i.wrapping_sub(self.hash(pair.key)) & self.mask >= shift {
                hole.write(pair);
                hole = current;
                shift = 1;
            } else {
                shift += 1;
            }
        }
    }
}

enum Active {
    Cover(CoverMap),
    Fast(Heap<u16>),
}

impl Active {
    fn new(ctx: &Corpus, k: u32) -> Result<Self, usize> {
        match ctx.algorithm {
            Algorithm::Cover => Ok(Self::Cover(CoverMap::new(k - ctx.d + 1)?)),
            Algorithm::Fast { .. } => {
                let counts: Heap<u16> = Heap::zeroed(ctx.freq_len);
                if counts.0.is_null() { Err(NO_MEMORY) } else { Ok(Self::Fast(counts)) }
            }
        }
    }

    unsafe fn add(&mut self, id: usize) -> bool {
        match self {
            Self::Cover(map) => map.add(id as u32),
            Self::Fast(counts) => {
                let count = &mut *counts.0.add(id);
                let first = *count == 0;
                *count = count.wrapping_add(1);
                first
            }
        }
    }

    unsafe fn remove(&mut self, id: usize) -> bool {
        match self {
            Self::Cover(map) => map.remove(id as u32),
            Self::Fast(counts) => {
                let count = &mut *counts.0.add(id);
                *count = count.wrapping_sub(1);
                *count == 0
            }
        }
    }
}

#[derive(Default)]
struct Segment {
    begin: usize,
    end: usize,
    score: u32,
}

unsafe fn select_segment(
    ctx: &Corpus,
    freqs: *mut u32,
    active: &mut Active,
    begin: usize,
    end: usize,
    k: u32,
) -> Segment {
    let window = (k - ctx.d + 1) as usize;
    if let Active::Cover(map) = active {
        map.clear();
    }
    let mut best = Segment::default();
    let mut left = begin;
    let mut score = 0u32;
    for right in begin..end {
        let id = ctx.id(right);
        if active.add(id) {
            score = score.wrapping_add(*freqs.add(id));
        }
        if right - left == window {
            let id = ctx.id(left);
            if active.remove(id) {
                score = score.wrapping_sub(*freqs.add(id));
            }
            left += 1;
        }
        if score > best.score {
            best = Segment { begin: left, end: right + 1, score };
        }
    }
    if ctx.algorithm.is_fast() {
        for i in left..end {
            active.remove(ctx.id(i));
        }
    } else if best.score != 0 {
        let mut first = best.end;
        let mut last = best.begin;
        for i in best.begin..best.end {
            if *freqs.add(ctx.id(i)) != 0 {
                first = first.min(i);
                last = i + 1;
            }
        }
        best.begin = first;
        best.end = last;
    }
    for i in best.begin..best.end {
        freqs.add(ctx.id(i)).write(0);
    }
    best
}

unsafe fn show_progress(level: c_int, previous: &mut std::ffi::c_long, percentage: u32) {
    if level >= 2 && (clock().wrapping_sub(*previous) > 150_000 || level >= 4) {
        *previous = clock();
        log(level, 2, format_args!("\r{}%       ", percentage));
    }
}

unsafe fn build_dictionary(
    ctx: &Corpus,
    frequencies: *mut u32,
    active: &mut Active,
    dst: *mut u8,
    capacity: usize,
    k: u32,
) -> usize {
    let fast = ctx.algorithm.is_fast();
    let epochs = COVER_computeEpochs(capacity as u32, ctx.dmers as u32, k, if fast { 1 } else { 4 });
    let max_empty = if fast { 10 } else { (epochs.num >> 3).clamp(10, 100) };
    let mut empty = 0;
    let mut tail = capacity;
    let mut epoch = 0;
    let mut progress = 0;
    log(ctx.display, 2, format_args!("Breaking content into {} epochs of size {}\n", epochs.num, epochs.size));
    while tail > 0 {
        let begin = (epoch * epochs.size) as usize;
        let end = begin + epochs.size as usize;
        epoch = (epoch + 1) % epochs.num;
        let seg = select_segment(ctx, frequencies, active, begin, end, k);
        if seg.score == 0 {
            empty += 1;
            if empty >= max_empty {
                break;
            }
            continue;
        }
        empty = 0;
        let size = (seg.end - seg.begin + ctx.d as usize - 1).min(tail);
        if size < ctx.d as usize {
            break;
        }
        tail -= size;
        ptr::copy_nonoverlapping(ctx.samples.add(seg.begin), dst.add(tail), size);
        show_progress(ctx.display, &mut progress, ((capacity - tail) * 100 / capacity) as u32);
    }
    log(ctx.display, 2, format_args!("\r{:79}\r", ""));
    tail
}

unsafe fn train(
    output: *mut c_void,
    capacity: usize,
    samples: *const c_void,
    sizes: *const usize,
    n: u32,
    mut p: ZDICT_cover_params_t,
    algorithm: Algorithm,
) -> usize {
    let display = p.zParams.notificationLevel as c_int;
    p.splitPoint = 1.0;
    if !algorithm.check(p, capacity) {
        log(display, 1, format_args!("{} parameters incorrect\n", algorithm.label()));
        return BAD_PARAM;
    }
    if n == 0 {
        log(display, 1, format_args!("{} must have at least one input file\n", algorithm.label()));
        return BAD_SRC;
    }
    if capacity < MIN_DICT {
        log(display, 1, format_args!("dictBufferCapacity must be at least {}\n", MIN_DICT));
        return DST_SMALL;
    }
    let ctx = match Corpus::new(samples.cast(), sizes, n, p.d, p.splitPoint, algorithm, display) {
        Ok(ctx) => ctx,
        Err(e) => {
            if algorithm.is_fast() {
                log(display, 1, format_args!("Failed to initialize context\n"));
            }
            return e;
        }
    };
    COVER_warnOnSmallCorpus(capacity, ctx.dmers, display);
    let mut active = match Active::new(&ctx, p.k) {
        Ok(active) => active,
        Err(e) => {
            log(display, 1, format_args!("Failed to allocate dmer map: out of memory\n"));
            return e;
        }
    };
    log(display, 2, format_args!("Building dictionary\n"));
    let tail = build_dictionary(&ctx, ctx.freqs.0, &mut active, output.cast(), capacity, p.k);
    let size = ZDICT_finalizeDictionary(
        output, capacity, output.cast::<u8>().add(tail).cast(), capacity - tail,
        samples, sizes, algorithm.finalize_count(ctx.train), p.zParams,
    );
    if !is_error(size) {
        log(display, 2, format_args!("Constructed dictionary of size {}\n", size as u32));
    }
    size
}

#[no_mangle]
pub unsafe extern "C" fn ZDICT_trainFromBuffer_cover(
    dictBuffer: *mut c_void,
    dictBufferCapacity: usize,
    samplesBuffer: *const c_void,
    samplesSizes: *const usize,
    nbSamples: u32,
    parameters: ZDICT_cover_params_t,
) -> usize {
    train(dictBuffer, dictBufferCapacity, samplesBuffer, samplesSizes, nbSamples, parameters, Algorithm::Cover)
}

#[no_mangle]
pub unsafe extern "C" fn ZDICT_trainFromBuffer_fastCover(
    dictBuffer: *mut c_void,
    dictBufferCapacity: usize,
    samplesBuffer: *const c_void,
    samplesSizes: *const usize,
    nbSamples: u32,
    parameters: ZDICT_fastCover_params_t,
) -> usize {
    let algorithm = Algorithm::Fast {
        f: nonzero_default(parameters.f, 20),
        accel: nonzero_default(parameters.accel, 1),
    };
    train(dictBuffer, dictBufferCapacity, samplesBuffer, samplesSizes, nbSamples, cover_params(parameters), algorithm)
}

struct Job {
    ctx: *const Corpus,
    best: *mut COVER_best_t,
    capacity: usize,
    parameters: ZDICT_cover_params_t,
}

unsafe extern "C" fn try_parameters(opaque: *mut c_void) {
    let data = Heap(opaque.cast::<Job>());
    let job = &*data.0;
    let ctx = &*job.ctx;
    let p = job.parameters;
    let dict = Heap::<u8>::alloc(job.capacity);
    let freqs = Heap::<u32>::alloc(ctx.freq_len);
    let mut selection = COVER_dictSelectionError(GENERIC);
    match Active::new(ctx, p.k) {
        Ok(mut active) if !dict.0.is_null() && !freqs.0.is_null() => {
            ptr::copy_nonoverlapping(ctx.freqs.0, freqs.0, ctx.freq_len);
            let tail = build_dictionary(ctx, freqs.0, &mut active, dict.0, job.capacity, p.k);
            selection = COVER_selectDict(
                dict.0.add(tail), job.capacity, job.capacity - tail, ctx.samples, ctx.sizes,
                ctx.algorithm.finalize_count(ctx.train), ctx.train as usize, ctx.n as usize,
                p, ctx.offsets.0, GENERIC,
            );
            if COVER_dictSelectionIsError(selection) != 0 {
                log(ctx.display, 1, format_args!("Failed to select dictionary\n"));
            }
        }
        Err(_) if !ctx.algorithm.is_fast() => {
            log(ctx.display, 1, format_args!("Failed to allocate dmer map: out of memory\n"));
        }
        _ => log(ctx.display, 1, format_args!("Failed to allocate buffers: out of memory\n")),
    }
    drop(dict);
    COVER_best_finish(job.best, p, selection);
    COVER_dictSelectionFree(selection);
}

struct BestGuard(*mut COVER_best_t);

impl Drop for BestGuard {
    fn drop(&mut self) {
        unsafe { COVER_best_destroy(self.0) }
    }
}

unsafe fn optimize(
    output: *mut c_void,
    capacity: usize,
    samples: *const c_void,
    sizes: *const usize,
    n: u32,
    parameters: ZDICT_cover_params_t,
    algorithm: Algorithm,
) -> Result<(usize, ZDICT_cover_params_t), usize> {
    let display = parameters.zParams.notificationLevel as c_int;
    let split = if parameters.splitPoint <= 0.0 {
        if algorithm.is_fast() { 0.75 } else { 1.0 }
    } else {
        parameters.splitPoint
    };
    let min_d = nonzero_default(parameters.d, 6);
    let max_d = nonzero_default(parameters.d, 8);
    let min_k = nonzero_default(parameters.k, 50);
    let max_k = nonzero_default(parameters.k, 2000);
    let steps = nonzero_default(parameters.steps, 40);
    let step = ((max_k - min_k) / steps).max(1);
    let iterations = (1 + (max_d - min_d) / 2) * (1 + (max_k - min_k) / step);
    if split <= 0.0 || split > 1.0 {
        log(display, 1, format_args!("{}\n", if algorithm.is_fast() { "Incorrect splitPoint" } else { "Incorrect parameters" }));
        return Err(BAD_PARAM);
    }
    if let Algorithm::Fast { accel, .. } = algorithm {
        if !(1..=10).contains(&accel) {
            log(display, 1, format_args!("Incorrect accel\n"));
            return Err(BAD_PARAM);
        }
    }
    if min_k < max_d || max_k < min_k {
        log(display, 1, format_args!("{}\n", if algorithm.is_fast() { "Incorrect k" } else { "Incorrect parameters" }));
        return Err(BAD_PARAM);
    }
    if n == 0 {
        log(display, 1, format_args!("{} must have at least one input file\n", algorithm.label()));
        return Err(BAD_SRC);
    }
    if capacity < MIN_DICT {
        log(display, 1, format_args!("dictBufferCapacity must be at least {}\n", MIN_DICT));
        return Err(DST_SMALL);
    }
    let pool = Pool(if parameters.nbThreads > 1 {
        let pool = POOL_create(parameters.nbThreads as usize, 1);
        if pool.is_null() {
            return Err(NO_MEMORY);
        }
        pool
    } else {
        null_mut()
    });
    let mut best_storage = MaybeUninit::<COVER_best_t>::uninit();
    let best = best_storage.as_mut_ptr();
    COVER_best_init(best);
    let _best_guard = BestGuard(best);
    let child_display = if display == 0 { 0 } else { display.wrapping_sub(1) };
    let mut iteration = 1u32;
    let mut progress = 0;
    log(display, 2, format_args!("Trying {} different sets of parameters\n", iterations));
    for d in (min_d..=max_d).step_by(2) {
        log(display, 3, format_args!("d={}\n", d));
        let ctx = match Corpus::new(samples.cast(), sizes, n, d, split, algorithm, child_display) {
            Ok(ctx) => ctx,
            Err(e) => {
                log(display, 1, format_args!("Failed to initialize context\n"));
                return Err(e);
            }
        };
        if d == min_d {
            COVER_warnOnSmallCorpus(capacity, ctx.dmers, display);
        }
        for k in (min_k..=max_k).step_by(step as usize) {
            let data = Heap::<Job>::alloc(1);
            log(display, 3, format_args!("k={}\n", k));
            if data.0.is_null() {
                log(display, 1, format_args!("Failed to allocate parameters\n"));
                COVER_best_wait(best);
                return Err(NO_MEMORY);
            }
            let mut trial = parameters;
            trial.k = k;
            trial.d = d;
            trial.splitPoint = split;
            trial.steps = steps;
            trial.shrinkDict = 0;
            trial.zParams.notificationLevel = child_display as u32;
            if !algorithm.check(trial, capacity) {
                log(display, 1, format_args!("{} parameters incorrect\n", algorithm.label()));
                continue;
            }
            data.0.write(Job { ctx: &ctx, best, capacity, parameters: trial });
            COVER_best_start(best);
            let opaque = data.into_raw().cast();
            if pool.0.is_null() {
                try_parameters(opaque);
            } else {
                POOL_add(pool.0, try_parameters, opaque);
            }
            show_progress(display, &mut progress, iteration.wrapping_mul(100) / iterations);
            iteration = iteration.wrapping_add(1);
        }
        COVER_best_wait(best);
    }
    log(display, 2, format_args!("\r{:79}\r", ""));
    if is_error((*best).compressedSize) {
        return Err((*best).compressedSize);
    }
    let size = (*best).dictSize;
    if size != 0 {
        ptr::copy_nonoverlapping((*best).dict.cast::<u8>(), output.cast(), size);
    }
    Ok((size, (*best).parameters))
}

#[no_mangle]
pub unsafe extern "C" fn ZDICT_optimizeTrainFromBuffer_cover(
    dictBuffer: *mut c_void,
    dictBufferCapacity: usize,
    samplesBuffer: *const c_void,
    samplesSizes: *const usize,
    nbSamples: u32,
    parameters: *mut ZDICT_cover_params_t,
) -> usize {
    match optimize(
        dictBuffer, dictBufferCapacity, samplesBuffer, samplesSizes, nbSamples,
        *parameters, Algorithm::Cover,
    ) {
        Ok((size, p)) => {
            parameters.write(p);
            size
        }
        Err(e) => e,
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZDICT_optimizeTrainFromBuffer_fastCover(
    dictBuffer: *mut c_void,
    dictBufferCapacity: usize,
    samplesBuffer: *const c_void,
    samplesSizes: *const usize,
    nbSamples: u32,
    parameters: *mut ZDICT_fastCover_params_t,
) -> usize {
    let original = *parameters;
    let f = nonzero_default(original.f, 20);
    let accel = nonzero_default(original.accel, 1);
    match optimize(
        dictBuffer, dictBufferCapacity, samplesBuffer, samplesSizes, nbSamples,
        cover_params(original), Algorithm::Fast { f, accel },
    ) {
        Ok((size, p)) => {
            parameters.write(ZDICT_fastCover_params_t {
                k: p.k, d: p.d, f, steps: p.steps, nbThreads: p.nbThreads,
                splitPoint: p.splitPoint, accel, shrinkDict: p.shrinkDict,
                shrinkDictMaxRegression: original.shrinkDictMaxRegression, zParams: p.zParams,
            });
            size
        }
        Err(e) => e,
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZDICT_trainFromBuffer(
    dictBuffer: *mut c_void,
    dictBufferCapacity: usize,
    samplesBuffer: *const c_void,
    samplesSizes: *const usize,
    nbSamples: u32,
) -> usize {
    let mut p = ZDICT_fastCover_params_t {
        d: 8,
        steps: 4,
        zParams: ZDICT_params_t { compressionLevel: 3, ..ZDICT_params_t::default() },
        ..ZDICT_fastCover_params_t::default()
    };
    ZDICT_optimizeTrainFromBuffer_fastCover(
        dictBuffer, dictBufferCapacity, samplesBuffer, samplesSizes, nbSamples, &mut p,
    )
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct DictItem {
    pos: u32,
    length: u32,
    savings: u32,
}

unsafe fn legacy_count(a: *const u8, b: *const u8) -> usize {
    let mut i = 0;
    loop {
        let diff = read64(a.add(i)) ^ read64(b.add(i));
        if diff != 0 {
            return i + (diff.trailing_zeros() as usize >> 3);
        }
        i += 8;
    }
}

unsafe fn legacy_analyze(
    done: *mut u8,
    suffix: *const u32,
    initial: usize,
    buffer: *const u8,
    min_ratio: u32,
    display: c_int,
) -> DictItem {
    let mut start = initial;
    let mut end = initial;
    let mut pos = *suffix.add(initial) as usize;
    done.add(pos).write(1);
    let a = buffer.add(pos);
    let word = |p: usize| u16::from_le(ptr::read_unaligned(a.add(p).cast::<u16>()));
    if word(0) == word(2) || word(1) == word(3) || word(2) == word(4) {
        let pattern = word(4);
        let mut end = 6;
        while word(end) == pattern {
            end += 2;
        }
        if *a.add(end) == *a.add(end - 1) {
            end += 1;
        }
        done.add(pos + 1).write_bytes(1, end - 1);
        return DictItem::default();
    }
    let suffix_pos = |i: usize| *suffix.add(i) as usize;
    let common = |i: usize, j: usize| legacy_count(buffer.add(i), buffer.add(j));
    loop {
        end += 1;
        if common(pos, suffix_pos(end)) < 7 {
            break;
        }
    }
    while common(pos, *suffix.wrapping_offset(start as isize - 1) as usize) >= 7 {
        start -= 1;
    }
    if end - start < min_ratio as usize {
        for i in start..end {
            done.add(suffix_pos(i)).write(1);
        }
        return DictItem::default();
    }
    log(display, 4, format_args!("\nfound {:3} matches of length >= {} at pos {:7}  \n", end - start, 7, pos));
    let mut refined_start = start;
    let mut refined_end = end;
    for length in 7usize.. {
        let mut current_char = 0;
        let mut current_count = 0;
        let mut current_id = refined_start;
        let mut selected_count = 0;
        let mut selected_id = current_id;
        for id in refined_start..refined_end {
            let ch = *buffer.add(suffix_pos(id) + length);
            if ch != current_char {
                if current_count > selected_count {
                    selected_count = current_count;
                    selected_id = current_id;
                }
                current_id = id;
                current_char = ch;
                current_count = 0;
            }
            current_count += 1;
        }
        if current_count > selected_count {
            selected_count = current_count;
            selected_id = current_id;
        }
        if selected_count < min_ratio {
            break;
        }
        refined_start = selected_id;
        refined_end = refined_start + selected_count as usize;
    }
    start = refined_start;
    end = start;
    pos = suffix_pos(start);
    let mut lengths = [0u32; 64];
    loop {
        end += 1;
        let length = common(pos, suffix_pos(end)).min(63);
        lengths[length] += 1;
        if length < 7 {
            break;
        }
    }
    while start > 0 {
        let length = common(pos, suffix_pos(start - 1)).min(63);
        lengths[length] += 1;
        if length < 7 {
            break;
        }
        start -= 1;
    }
    let mut maximum = 6;
    let mut cumulative = 0u32;
    for i in (7..64).rev() {
        cumulative = cumulative.wrapping_add(lengths[i]);
        if cumulative >= min_ratio {
            maximum = i;
            break;
        }
    }
    let ch = *buffer.add(pos + maximum - 1);
    while maximum >= 7 && *buffer.add(pos + maximum - 2) == ch {
        maximum -= 1;
    }
    if maximum < 7 {
        return DictItem::default();
    }
    let mut savings = 0u32;
    for i in 7..=maximum {
        savings = savings.wrapping_add(lengths[i].wrapping_mul((i - 3) as u32));
    }
    log(display, 4, format_args!(
        "Selected dict at position {}, of length {} : saves {} (ratio: {:.2})  \n",
        pos, maximum, savings, savings as f64 / maximum as f64,
    ));
    for id in start..end {
        let tested = suffix_pos(id);
        let len = if tested == pos { maximum } else { common(pos, tested).min(maximum) };
        done.add(tested).write_bytes(1, len);
    }
    DictItem { pos: pos as u32, length: maximum as u32, savings }
}

unsafe fn rank_up(table: *mut DictItem, mut i: usize, tracked: &mut usize) -> usize {
    let item = *table.add(i);
    let old = i;
    while i > 1 && (*table.add(i - 1)).savings < item.savings {
        table.add(i).write(*table.add(i - 1));
        i -= 1;
    }
    table.add(i).write(item);
    if i <= *tracked && *tracked < old {
        *tracked += 1;
    }
    i
}

unsafe fn legacy_try_merge(
    table: *mut DictItem,
    elt: DictItem,
    skip: &mut usize,
    buf: *const u8,
) -> usize {
    let count = (*table).pos as usize;
    let end = elt.pos.wrapping_add(elt.length);
    for i in 1..count {
        if i == *skip {
            continue;
        }
        let item = &mut *table.add(i);
        if item.pos > elt.pos && item.pos <= end {
            let added = item.pos - elt.pos;
            item.length = item.length.wrapping_add(added);
            item.pos = elt.pos;
            item.savings = item.savings
                .wrapping_add(elt.savings.wrapping_mul(added) / elt.length)
                .wrapping_add(elt.length / 8);
            return rank_up(table, i, skip);
        }
    }
    for i in 1..count {
        if i == *skip {
            continue;
        }
        let item = &mut *table.add(i);
        let item_end = item.pos.wrapping_add(item.length);
        if item_end >= elt.pos && item.pos < elt.pos {
            let added = end.wrapping_sub(item_end) as i32;
            item.savings = item.savings.wrapping_add(elt.length / 8);
            if added > 0 {
                item.length = item.length.wrapping_add(added as u32);
                item.savings = item.savings.wrapping_add(elt.savings.wrapping_mul(added as u32) / elt.length);
            }
            return rank_up(table, i, skip);
        }
        let a = buf.add(item.pos as usize);
        let b = buf.add(elt.pos as usize + 1);
        if read64(a) == read64(b) &&
            slice::from_raw_parts(a, item.length as usize) == slice::from_raw_parts(b, item.length as usize)
        {
            let added = elt.length.wrapping_sub(item.length).max(1) as usize;
            item.pos = elt.pos;
            item.savings = item.savings.wrapping_add(
                ((elt.savings as usize).wrapping_mul(added) / elt.length as usize) as u32,
            );
            item.length = elt.length.min(item.length.wrapping_add(1));
            return i;
        }
    }
    0
}

unsafe fn legacy_insert(table: *mut DictItem, max_size: u32, item: DictItem, buffer: *const u8) {
    let mut skip = 0;
    let mut merged = legacy_try_merge(table, item, &mut skip, buffer);
    if merged != 0 {
        while merged != 0 {
            let mut absorbed = merged;
            merged = legacy_try_merge(table, *table.add(absorbed), &mut absorbed, buffer);
            if merged != 0 {
                let count = (*table).pos as usize;
                ptr::copy(table.add(absorbed + 1), table.add(absorbed), count - absorbed - 1);
                (*table).pos -= 1;
                if merged > absorbed {
                    merged -= 1;
                }
            }
        }
        return;
    }
    let next = (*table).pos.min(max_size - 1) as usize;
    let mut i = next - 1;
    while (*table.add(i)).savings < item.savings {
        table.add(i + 1).write(*table.add(i));
        i -= 1;
    }
    table.add(i + 1).write(item);
    (*table).pos = (next + 1) as u32;
}

unsafe fn legacy_dict_size(table: *const DictItem) -> u32 {
    let mut total = 0u32;
    for i in 1..(*table).pos as usize {
        total = total.wrapping_add((*table.add(i)).length);
    }
    total
}

unsafe fn legacy_find_segments(
    table: *mut DictItem,
    table_size: u32,
    buffer: *const u8,
    mut size: usize,
    sizes: *const usize,
    mut n: u32,
    min_ratio: u32,
    display: c_int,
) -> usize {
    let suffix_alloc = Heap::<u32>::alloc(size + 2);
    let reverse = Heap::<u32>::alloc(size);
    let done = Heap::<u8>::alloc(size + 16);
    let file_pos = Heap::<u32>::alloc(n as usize);
    log(display, 2, format_args!("\r{:70}\r", ""));
    if suffix_alloc.0.is_null() || reverse.0.is_null() || done.0.is_null() || file_pos.0.is_null() {
        return NO_MEMORY;
    }
    done.0.write_bytes(0, size + 16);
    const LIMIT: usize = 2000 << 20;
    if size > LIMIT {
        log(display, 3, format_args!("sample set too large : reduced to {} MB ...\n", LIMIT >> 20));
    }
    while size > LIMIT {
        n -= 1;
        size -= *sizes.add(n as usize);
    }
    log(display, 2, format_args!("sorting {} files of total size {} MB ...\n", n, size >> 20));
    let suffix = suffix_alloc.0.add(1);
    if divsufsort(buffer, suffix.cast(), size as c_int, 0) != 0 {
        return GENERIC;
    }
    suffix_alloc.0.write(size as u32);
    suffix.add(size).write(size as u32);
    for i in 0..size {
        reverse.0.add(*suffix.add(i) as usize).write(i as u32);
    }
    file_pos.0.write(0);
    for i in 1..n as usize {
        file_pos.0.add(i).write((*file_pos.0.add(i - 1)).wrapping_add(*sizes.add(i - 1) as u32));
    }
    let ratio = min_ratio.max(4);
    log(display, 2, format_args!("finding patterns ... \n"));
    log(display, 3, format_args!("minimum ratio : {} \n", ratio));
    let mut pos = 0;
    let mut progress = 0;
    while pos < size {
        if *done.0.add(pos) != 0 {
            pos += 1;
            continue;
        }
        let item = legacy_analyze(done.0, suffix, *reverse.0.add(pos) as usize, buffer, ratio, display);
        if item.length == 0 {
            pos += 1;
            continue;
        }
        legacy_insert(table, table_size, item, buffer);
        pos += item.length as usize;
        if display >= 2 && clock().wrapping_sub(progress) > 300_000 {
            progress = clock();
            log(display, 2, format_args!("\r{:4.2} % \r", pos as f64 / size as f64 * 100.0));
        }
    }
    0
}

unsafe fn legacy_train(
    dict: *mut u8,
    capacity: usize,
    samples: *const u8,
    total: usize,
    sizes: *const usize,
    n: u32,
    parameters: ZDICT_legacy_params_t,
) -> usize {
    let table_size = 10000u32.max(n).max((capacity / 16) as u32);
    let list = Heap::<DictItem>::alloc(table_size as usize);
    if list.0.is_null() {
        return NO_MEMORY;
    }
    if capacity < MIN_DICT {
        return DST_SMALL;
    }
    let selectivity = nonzero_default(parameters.selectivityLevel, 9);
    let min_rep = if selectivity > 30 { 4 } else { n >> selectivity };
    let display = parameters.zParams.notificationLevel as c_int;
    list.0.write(DictItem { pos: 1, length: 0, savings: u32::MAX });
    legacy_find_segments(list.0, table_size, samples, total, sizes, n, min_rep, display);
    let content_size = legacy_dict_size(list.0);
    if display >= 3 {
        let end = (*list.0).pos.min(25);
        log(display, 3, format_args!(
            "\n {} segments found, of total size {} \nlist {} best segments \n",
            (*list.0).pos - 1, content_size, end - 1,
        ));
        for i in 1..end {
            let item = *list.0.add(i as usize);
            let pos = item.pos as usize;
            let len = item.length as usize;
            if pos > total || pos + len > total {
                return GENERIC;
            }
            log(display, 3, format_args!(
                "{:3}:{:3} bytes at pos {:8}, savings {:7} bytes |", i, len, pos, item.savings,
            ));
            for j in 0..len.min(40) {
                let ch = *samples.add(pos + j);
                log(display, 3, format_args!("{}", if (32..=126).contains(&ch) { ch as char } else { '.' }));
            }
            log(display, 3, format_args!("| \n"));
        }
    }
    if content_size < 128 {
        return CREATION_FAILED;
    }
    if (content_size as usize) < capacity / 4 {
        log(display, 2, format_args!(
            "!  warning : selected content significantly smaller than requested ({} < {}) \n",
            content_size, capacity as u32,
        ));
        if total < capacity.wrapping_mul(10) {
            log(display, 2, format_args!(
                "!  consider increasing the number of samples (total size : {} MB)\n", total >> 20,
            ));
        }
        if min_rep > 4 {
            log(display, 2, format_args!(
                "!  consider increasing selectivity to produce larger dictionary (-s{}) \n\
                 !  note : larger dictionaries are not necessarily better, test its efficiency on samples \n",
                selectivity.wrapping_add(1),
            ));
        }
    }
    if content_size as usize > capacity.wrapping_mul(3) && n > 8 && selectivity > 1 {
        let mut proposed = selectivity - 1;
        while n.wrapping_shr(proposed) <= 4 {
            proposed -= 1;
        }
        log(display, 2, format_args!(
            "!  note : calculated dictionary significantly larger than requested ({} > {}) \n\
             !  consider increasing dictionary size, or produce denser dictionary (-s{}) \n\
             !  always test dictionary efficiency on real samples \n",
            content_size, capacity as u32, proposed,
        ));
    }
    let mut used = 0u32;
    let mut end = 1;
    while end < (*list.0).pos as usize {
        let length = (*list.0.add(end)).length;
        let next = used.wrapping_add(length);
        if next as usize > capacity {
            break;
        }
        used = next;
        end += 1;
    }
    (*list.0).pos = end as u32;
    let mut tail = capacity;
    for i in 1..end {
        let item = *list.0.add(i);
        let len = item.length as usize;
        if tail < len {
            return GENERIC;
        }
        tail -= len;
        ptr::copy_nonoverlapping(samples.add(item.pos as usize), dict.add(tail), len);
    }
    add_entropy_advanced(dict, used as usize, capacity, samples.cast(), sizes, n, parameters.zParams)
}

#[no_mangle]
pub unsafe extern "C" fn ZDICT_trainFromBuffer_legacy(
    dictBuffer: *mut c_void,
    dictBufferCapacity: usize,
    samplesBuffer: *const c_void,
    samplesSizes: *const usize,
    nbSamples: u32,
    parameters: ZDICT_legacy_params_t,
) -> usize {
    let total = COVER_sum(samplesSizes, nbSamples);
    if total < 128 * 4 {
        return 0;
    }
    let alloc_size = match total.checked_add(32) {
        Some(size) => size,
        None => return NO_MEMORY,
    };
    let samples = Heap::<u8>::alloc(alloc_size);
    if samples.0.is_null() {
        return NO_MEMORY;
    }
    ptr::copy_nonoverlapping(samplesBuffer.cast::<u8>(), samples.0, total);
    let mut acc = 2654435761u32;
    for i in 0..32 {
        acc = acc.wrapping_mul(2246822519);
        samples.0.add(total + i).write((acc >> 21) as u8);
    }
    legacy_train(
        dictBuffer.cast(), dictBufferCapacity, samples.0, total, samplesSizes, nbSamples, parameters,
    )
}
