#![allow(non_snake_case, non_camel_case_types)]

use std::ffi::{c_char, c_int, c_long, c_uint, c_void};
use std::mem::{size_of, zeroed, MaybeUninit};
use std::ptr::{self, addr_of, null, null_mut};

const K64: usize = 64 << 10;
const K128: usize = 128 << 10;
const MAGIC: u32 = 0x184D2204;
const SKIP_MAGIC: u32 = 0x184D2A50;
const RAW: u32 = 0x80000000;
const FAST: usize = 16416;
const HC: usize = 262200;
const HC_WORK: usize = HC + 65584;
const VERSION: u32 = 100;

const fn err(code: usize) -> usize { 0usize.wrapping_sub(code) }
const fn failed(n: usize) -> bool { n > err(25) }

extern "C" {
    fn malloc(n: usize) -> *mut u8;
    fn calloc(n: usize, s: usize) -> *mut u8;
    fn free(p: *mut u8);

    fn LZ4_initStream(p: *mut u8, n: usize) -> *mut u8;
    fn LZ4_initStreamHC(p: *mut u8, n: usize) -> *mut u8;
    fn LZ4_resetStream_fast(p: *mut u8);
    fn LZ4_resetStreamHC_fast(p: *mut u8, level: c_int);
    fn LZ4_setCompressionLevel(p: *mut u8, level: c_int);
    fn LZ4_favorDecompressionSpeed(p: *mut u8, favor: c_int);
    fn LZ4_loadDict(p: *mut u8, d: *const u8, n: c_int) -> c_int;
    fn LZ4_loadDictSlow(p: *mut u8, d: *const u8, n: c_int) -> c_int;
    fn LZ4_loadDictHC(p: *mut u8, d: *const u8, n: c_int) -> c_int;
    fn LZ4_attach_dictionary(p: *mut u8, d: *const u8);
    fn LZ4_attach_HC_dictionary(p: *mut u8, d: *const u8);
    fn LZ4_saveDict(p: *mut u8, d: *mut u8, n: c_int) -> c_int;
    fn LZ4_saveDictHC(p: *mut u8, d: *mut u8, n: c_int) -> c_int;
    fn LZ4_compress_fast_continue(
        p: *mut u8, s: *const u8, d: *mut u8, n: c_int, cap: c_int, a: c_int,
    ) -> c_int;
    fn LZ4_compress_fast_extState_fastReset(
        p: *mut u8, s: *const u8, d: *mut u8, n: c_int, cap: c_int, a: c_int,
    ) -> c_int;
    fn LZ4_compress_HC_continue(
        p: *mut u8, s: *const u8, d: *mut u8, n: c_int, cap: c_int,
    ) -> c_int;
    fn LZ4_compress_HC_extStateHC_fastReset(
        p: *mut u8, s: *const u8, d: *mut u8, n: c_int, cap: c_int, level: c_int,
    ) -> c_int;
    fn LZ4_decompress_safe_usingDict(
        s: *const u8, d: *mut u8, n: c_int, cap: c_int, dict: *const u8, dn: c_int,
    ) -> c_int;
    fn LZ4_decompress_incomplete(
        s: *const u8, d: *mut u8, n: *mut c_int, cap: c_int, dict: *const u8, dn: c_int,
    ) -> c_int;

    fn XXH32(p: *const u8, n: usize, seed: u32) -> u32;
    fn XXH32_reset(p: *mut XState, seed: u32) -> c_int;
    fn XXH32_update(p: *mut XState, s: *const u8, n: usize) -> c_int;
    fn XXH32_digest(p: *const XState) -> u32;

    fn fread(p: *mut u8, size: usize, count: usize, fp: *mut FILE) -> usize;
    fn fwrite(p: *const u8, size: usize, count: usize, fp: *mut FILE) -> usize;
    fn ferror(fp: *mut FILE) -> c_int;
    fn ftell(fp: *mut FILE) -> c_long;
    fn fseek(fp: *mut FILE, offset: c_long, origin: c_int) -> c_int;
}

#[repr(C)]
pub struct FILE { _opaque: [u8; 0] }

#[repr(C)]
struct XState { words: [u32; 12] }

pub type LZ4F_errorCode_t = usize;
pub type LZ4F_errorCodes = c_uint;
pub type LZ4F_blockSizeID_t = c_uint;
pub type LZ4F_compressionContext_t = *mut LZ4F_cctx;
pub type LZ4F_decompressionContext_t = *mut LZ4F_dctx;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct LZ4F_frameInfo_t {
    pub blockSizeID: c_uint,
    pub blockMode: c_uint,
    pub contentChecksumFlag: c_uint,
    pub frameType: c_uint,
    pub contentSize: u64,
    pub dictID: c_uint,
    pub blockChecksumFlag: c_uint,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct LZ4F_preferences_t {
    pub frameInfo: LZ4F_frameInfo_t,
    pub compressionLevel: c_int,
    pub autoFlush: c_uint,
    pub favorDecSpeed: c_uint,
    pub nbWorkers: c_uint,
    pub reserved1: c_uint,
    pub reserved0: c_uint,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct LZ4F_compressOptions_t {
    pub stableSrc: c_uint,
    pub uncompressed: c_uint,
    pub reserved1: c_uint,
    pub reserved0: c_uint,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct LZ4F_decompressOptions_t {
    pub stableDst: c_uint,
    pub skipChecksums: c_uint,
    pub reserved1: c_uint,
    pub reserved0: c_uint,
}

pub type LZ4F_AllocFunction = Option<unsafe extern "C" fn(*mut c_void, usize) -> *mut c_void>;
pub type LZ4F_CallocFunction = LZ4F_AllocFunction;
pub type LZ4F_FreeFunction = Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct LZ4F_CustomMem {
    pub customAlloc: LZ4F_AllocFunction,
    pub customCalloc: LZ4F_CallocFunction,
    pub customFree: LZ4F_FreeFunction,
    pub opaqueState: *mut c_void,
}

const DEFAULT_MEM: LZ4F_CustomMem = LZ4F_CustomMem {
    customAlloc: None, customCalloc: None, customFree: None, opaqueState: null_mut(),
};

impl LZ4F_CustomMem {
    fn valid(self) -> bool {
        (self.customAlloc.is_none() && self.customCalloc.is_none() && self.customFree.is_none())
            || (self.customAlloc.is_some() && self.customFree.is_some())
    }

    unsafe fn alloc(self, n: usize) -> *mut u8 {
        match self.customAlloc {
            Some(f) => f(self.opaqueState, n).cast(),
            None => malloc(n),
        }
    }

    unsafe fn clear_alloc<T>(self) -> *mut T {
        let n = size_of::<T>();
        let p: *mut u8 = match (self.customCalloc, self.customAlloc) {
            (Some(f), _) => f(self.opaqueState, n).cast(),
            (None, Some(f)) => {
                let p: *mut u8 = f(self.opaqueState, n).cast();
                if !p.is_null() { p.write_bytes(0, n); }
                p
            }
            _ => calloc(1, n),
        };
        p.cast()
    }

    unsafe fn release<T>(self, p: *mut T) {
        if !p.is_null() {
            match self.customFree {
                Some(f) => f(self.opaqueState, p.cast()),
                None => free(p.cast()),
            }
        }
    }
}

unsafe fn copy(s: *const u8, d: *mut u8, n: usize) {
    if n != 0 { ptr::copy(s, d, n); }
}
unsafe fn r32(p: *const u8) -> u32 { u32::from_le(p.cast::<u32>().read_unaligned()) }
unsafe fn r64(p: *const u8) -> u64 { u64::from_le(p.cast::<u64>().read_unaligned()) }
unsafe fn w32(p: *mut u8, n: u32) { p.cast::<u32>().write_unaligned(n.to_le()); }
unsafe fn w64(p: *mut u8, n: u64) { p.cast::<u64>().write_unaligned(n.to_le()); }
unsafe fn hash(p: *const u8, n: usize) -> u32 { XXH32(p, n, 0) }
unsafe fn header_hash(p: *const u8, n: usize) -> u8 { (hash(p, n) >> 8) as u8 }

#[no_mangle]
pub extern "C" fn LZ4F_isError(code: usize) -> c_uint { failed(code) as c_uint }

#[no_mangle]
pub extern "C" fn LZ4F_getErrorCode(code: usize) -> LZ4F_errorCodes {
    if failed(code) { 0usize.wrapping_sub(code) as c_uint } else { 0 }
}

#[no_mangle]
pub extern "C" fn LZ4F_getErrorName(code: usize) -> *const c_char {
    match LZ4F_getErrorCode(code) {
        1 => c"ERROR_GENERIC",
        2 => c"ERROR_maxBlockSize_invalid",
        3 => c"ERROR_blockMode_invalid",
        4 => c"ERROR_parameter_invalid",
        5 => c"ERROR_compressionLevel_invalid",
        6 => c"ERROR_headerVersion_wrong",
        7 => c"ERROR_blockChecksum_invalid",
        8 => c"ERROR_reservedFlag_set",
        9 => c"ERROR_allocation_failed",
        10 => c"ERROR_srcSize_tooLarge",
        11 => c"ERROR_dstCapacity_tooSmall",
        12 => c"ERROR_frameHeader_incomplete",
        13 => c"ERROR_frameType_unknown",
        14 => c"ERROR_frameSize_wrong",
        15 => c"ERROR_srcPtr_wrong",
        16 => c"ERROR_decompressionFailed",
        17 => c"ERROR_headerChecksum_invalid",
        18 => c"ERROR_contentChecksum_invalid",
        19 => c"ERROR_frameDecoding_alreadyStarted",
        20 => c"ERROR_compressionState_uninitialized",
        21 => c"ERROR_parameter_null",
        22 => c"ERROR_io_write",
        23 => c"ERROR_io_read",
        24 => c"ERROR_decompressionState_needsReset",
        _ => c"Unspecified error code",
    }.as_ptr()
}

#[no_mangle]
pub extern "C" fn LZ4F_getVersion() -> c_uint { VERSION }
#[no_mangle]
pub extern "C" fn LZ4F_compressionLevel_max() -> c_int { 12 }
#[no_mangle]
pub extern "C" fn LZ4F_getMaxNbWorkers() -> c_uint { 0 }

#[no_mangle]
pub extern "C" fn LZ4F_getBlockSize(id: LZ4F_blockSizeID_t) -> usize {
    match id { 0 | 4 => K64, 5 => 256 << 10, 6 => 1 << 20, 7 => 4 << 20, _ => err(2) }
}

fn job_size(b: usize) -> usize { if b >= 512 << 10 { b } else { ((512 << 10) / b) * b } }
fn mt_eligible(p: &LZ4F_preferences_t) -> bool { p.nbWorkers != 0 && p.frameInfo.blockMode == 0 }
fn blocks_bound(n: usize, b: usize, crc: usize) -> usize {
    n.wrapping_add(n.wrapping_add(b - 1).wrapping_div(b).wrapping_mul(4 + 4 * crc))
}
fn auto_bound(n: usize, b: usize, f: LZ4F_frameInfo_t) -> usize {
    n.wrapping_add(n.div_ceil(b).wrapping_mul(4 + 4 * f.blockChecksumFlag as usize))
        .wrapping_add(4 + 4 * f.contentChecksumFlag as usize)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_compressFrameBound(n: usize, p: *const LZ4F_preferences_t) -> usize {
    let p = p.as_ref().copied().unwrap_or_default();
    let b = LZ4F_getBlockSize(p.frameInfo.blockSizeID);
    if failed(b) { return b; }
    19usize.wrapping_add(auto_bound(n, b, p.frameInfo))
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_compressBound(n: usize, p: *const LZ4F_preferences_t) -> usize {
    let mut defaults = LZ4F_preferences_t::default();
    defaults.frameInfo.blockChecksumFlag = 1;
    defaults.frameInfo.contentChecksumFlag = 1;
    let p = p.as_ref().unwrap_or(&defaults);
    let f = p.frameInfo;
    let b = LZ4F_getBlockSize(f.blockSizeID);
    if failed(b) { return b; }
    let end = 4 + 4 * f.contentChecksumFlag as usize;
    if p.autoFlush != 0 {
        return auto_bound(n, b, f).wrapping_add((n == 0) as usize);
    }
    if mt_eligible(p) {
        let j = job_size(b);
        return n.div_ceil(j).max(1).wrapping_mul(blocks_bound(j, b, f.blockChecksumFlag as usize))
            .wrapping_add(end);
    }
    (n / b + 1).wrapping_mul(b + 4 + 4 * f.blockChecksumFlag as usize).wrapping_add(end)
}

#[repr(C)]
pub struct LZ4F_CDict {
    mem: LZ4F_CustomMem,
    content: *mut u8,
    fast: *mut u8,
    hc: *mut u8,
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_createCDict_advanced(
    m: LZ4F_CustomMem, dict: *const u8, n: usize,
) -> *mut LZ4F_CDict {
    if dict.is_null() || !m.valid() { return null_mut(); }
    let p = m.alloc(size_of::<LZ4F_CDict>()).cast::<LZ4F_CDict>();
    if p.is_null() { return p; }
    let len = n.min(K64);
    p.write(LZ4F_CDict {
        mem: m, content: m.alloc(len), fast: m.alloc(FAST), hc: m.alloc(HC),
    });
    let c = &mut *p;
    if c.content.is_null() || c.fast.is_null() || c.hc.is_null() {
        LZ4F_freeCDict(p);
        return null_mut();
    }
    copy(dict.add(n - len), c.content, len);
    LZ4_initStream(c.fast, FAST);
    LZ4_loadDictSlow(c.fast, c.content, len as c_int);
    LZ4_initStreamHC(c.hc, HC);
    LZ4_setCompressionLevel(c.hc, 9);
    LZ4_loadDictHC(c.hc, c.content, len as c_int);
    p
}
#[no_mangle]
pub unsafe extern "C" fn LZ4F_createCDict(dict: *const u8, n: usize) -> *mut LZ4F_CDict {
    LZ4F_createCDict_advanced(DEFAULT_MEM, dict, n)
}
#[no_mangle]
pub unsafe extern "C" fn LZ4F_freeCDict(p: *mut LZ4F_CDict) {
    if let Some(c) = p.as_ref() {
        let m = c.mem;
        m.release(c.content);
        m.release(c.fast);
        m.release(c.hc);
        m.release(p);
    }
}

#[repr(C)]
pub struct LZ4F_cctx {
    mem: LZ4F_CustomMem,
    prefs: LZ4F_preferences_t,
    version: u32,
    stage: u32,
    cdict: *const LZ4F_CDict,
    block: usize,
    tmp_cap: usize,
    tmp: *mut u8,
    input: *mut u8,
    input_size: usize,
    total: u64,
    xxh: XState,
    stream: *mut u8,
    stream_alloc: u16,
    stream_type: u16,
    mode: u32,
    mt: *mut Mt,
    mt_active: u32,
    flush_stage: u32,
    pending: *const u8,
    pending_size: usize,
    staged: *mut u8,
    stage_cap: usize,
    footer: [u8; 8],
    raw: LZ4F_CDict,
    raw_fast: *mut u8,
    raw_hc: *mut u8,
}

/* In this build the pool has zero worker threads and exactly one usable slot. */
#[repr(C)]
struct Job {
    mt: *mut Mt,
    src: *const u8,
    size: usize,
    prefix: usize,
    input: *mut u8,
    output: *mut u8,
    mode: u32,
    compressed: usize,
    pending: c_int,
}

#[repr(C)]
struct Mt {
    mem: LZ4F_CustomMem,
    pool: *mut c_void,
    hash_pool: *mut c_void,
    pool_requested: u32,
    states: *mut *mut u8,
    nb_states: u32,
    states_type: u32,
    job: *mut Job,
    nb_slots: u32,
    in_cap: usize,
    out_cap: usize,
    in_buffers: *mut *mut u8,
    in_free: *mut *mut u8,
    nb_in: u32,
    nb_free: u32,
    max_in: u32,
    oldest: u32,
    emitted: usize,
    submitted: u32,
    filling: c_int,
    history: *mut u8,
    history_size: usize,
    stable_end: *const u8,
    stable_run: usize,
    prefs: *const LZ4F_preferences_t,
    cdict: *const LZ4F_CDict,
    block: usize,
    job_size: usize,
    xxh: *mut XState,
}

impl Mt {
    unsafe fn retire_input(&mut self) {
        if !self.job.is_null() && !(*self.job).input.is_null() {
            *self.in_free = (*self.job).input;
            self.nb_free = 1;
            (*self.job).input = null_mut();
        }
    }

    unsafe fn abort(&mut self) {
        self.retire_input();
        self.submitted = 0;
        self.filling = 0;
        self.emitted = 0;
        self.stable_end = null();
    }

    unsafe fn free_inputs(&mut self) {
        if self.nb_in != 0 { self.mem.release(*self.in_buffers); }
        self.mem.release(self.in_buffers);
        self.mem.release(self.in_free);
        self.in_buffers = null_mut();
        self.in_free = null_mut();
        self.nb_in = 0;
        self.nb_free = 0;
        self.max_in = 0;
    }

    unsafe fn free_all(p: *mut Self) {
        if let Some(m) = p.as_mut() {
            m.abort();
            m.mem.release(m.states);
            if !m.job.is_null() { m.mem.release((*m.job).output); }
            m.mem.release(m.job);
            m.free_inputs();
            m.mem.release(m.history);
            m.mem.release(p);
        }
    }

    unsafe fn memory_size(&self) -> usize {
        size_of::<Self>() + K64
            + self.nb_states as usize * size_of::<*mut u8>()
            + self.nb_slots as usize * size_of::<Job>()
            + self.max_in as usize * 2 * size_of::<*mut u8>()
            + self.nb_in as usize * self.in_cap
            + if !self.job.is_null() && !(*self.job).output.is_null() { self.out_cap } else { 0 }
    }

    unsafe fn submit(&mut self) {
        let j = &mut *self.job;
        let p = &*self.prefs;
        let stream = *self.states;
        if j.mode == 0 {
            if j.prefix != 0 {
                start_stream(stream, p, null(), j.src.sub(j.prefix), j.prefix);
            } else {
                start_stream(stream, p, self.cdict, null(), 0);
            }
        }
        j.compressed = compress_blocks(
            p, stream, self.cdict, j.mode, self.block, j.output, self.out_cap, j.src, j.size,
        );
        if !self.xxh.is_null() { XXH32_update(self.xxh, j.src, j.size); }
        if j.size >= K64 {
            copy(j.src.add(j.size - K64), self.history, K64);
            self.history_size = K64;
        } else {
            let keep = self.history_size.min(K64 - j.size);
            copy(self.history.add(self.history_size - keep), self.history, keep);
            copy(j.src, self.history.add(keep), j.size);
            self.history_size = keep + j.size;
        }
        self.filling = 0;
        self.submitted = 1;
    }

    unsafe fn emit(&mut self, dst: *mut u8, capacity: usize, partial: bool) -> usize {
        if self.submitted == 0 { return 0; }
        let j = &*self.job;
        if failed(j.compressed) { return j.compressed; }
        let remaining = j.compressed - self.emitted;
        if !partial && remaining > capacity { return err(11); }
        let n = remaining.min(capacity);
        copy(j.output.add(self.emitted), dst, n);
        self.emitted += n;
        if n == remaining {
            self.retire_input();
            self.submitted = 0;
            self.emitted = 0;
        }
        n
    }

    unsafe fn update(
        &mut self, dst: *mut u8, cap: usize, src: *const u8, n: usize, stable: u32, mode: u32,
    ) -> usize {
        let auto = (*self.prefs).autoFlush != 0;
        let stable_until_flush = stable == 2;
        let prev = if stable_until_flush && n != 0 && src == self.stable_end {
            self.stable_run
        } else { 0 };
        let mut i = 0;
        let mut o = 0;
        if self.filling != 0 && (*self.job).mode != mode { self.submit(); }
        while i < n {
            if self.filling == 0 {
                if self.submitted != 0 {
                    let r = self.emit(dst.wrapping_add(o), cap - o, false);
                    if failed(r) { return r; }
                    o += r;
                }
                let j = &mut *self.job;
                if j.output.is_null() {
                    j.output = self.mem.alloc(self.out_cap);
                    if j.output.is_null() { return err(9); }
                }
                j.mode = mode;
                j.prefix = self.history_size;
                self.filling = 1;
                if (auto || stable_until_flush) && (n - i >= self.job_size || auto)
                    && prev + i >= j.prefix
                {
                    let take = (n - i).min(self.job_size);
                    j.src = src.add(i);
                    j.size = take;
                    self.submit();
                    i += take;
                    continue;
                }
                j.input = if self.nb_free != 0 {
                    self.nb_free = 0;
                    *self.in_free
                } else {
                    let p = self.mem.alloc(self.in_cap);
                    if p.is_null() {
                        self.filling = 0;
                        return err(9);
                    }
                    *self.in_buffers = p;
                    self.nb_in = 1;
                    p
                };
                j.src = j.input.add(K64);
                j.size = 0;
                copy(self.history, j.input.add(K64 - j.prefix), j.prefix);
            }
            let j = &mut *self.job;
            let take = (self.job_size - j.size).min(n - i);
            copy(src.add(i), j.input.add(K64 + j.size), take);
            j.size += take;
            i += take;
            if j.size == self.job_size { self.submit(); }
        }
        if n != 0 {
            self.stable_end = if stable_until_flush { src.add(n) } else { null() };
            self.stable_run = prev.wrapping_add(n).min(K64);
        }
        if auto && self.filling != 0 { self.submit(); }
        if self.submitted != 0 {
            let j = &*self.job;
            if auto || j.compressed.wrapping_sub(self.emitted) <= cap - o {
                let r = self.emit(dst.wrapping_add(o), cap - o, false);
                if failed(r) { return r; }
                o += r;
            }
        }
        o
    }
}

fn state_size(kind: u16) -> usize {
    match kind { 1 => FAST, 2 => HC_WORK, _ => 0 }
}

impl LZ4F_cctx {
    unsafe fn invalidate(&mut self) {
        if self.mt_active != 0 { (*self.mt).abort(); }
        self.stage = 0;
    }

    unsafe fn begin_mt(&mut self) -> usize {
        let m = self.mem;
        if self.mt.is_null() {
            let p = m.clear_alloc::<Mt>();
            if p.is_null() { return err(9); }
            (*p).history = m.alloc(K64);
            if (*p).history.is_null() {
                m.release(p);
                return err(9);
            }
            (*p).mem = m;
            self.mt = p;
        }
        let mt = &mut *self.mt;
        let bs = self.block;
        let js = job_size(bs);
        let in_cap = K64 + js;
        let out_cap = blocks_bound(js, bs, 1);
        if mt.nb_states != 1 || mt.states_type != self.stream_type as u32 {
            m.release(mt.states);
            mt.nb_states = 0;
            mt.states = m.clear_alloc::<*mut u8>();
            if mt.states.is_null() { return err(9); }
            mt.nb_states = 1;
            mt.states_type = self.stream_type as u32;
        }
        *mt.states = self.stream;
        if mt.nb_slots != 1 {
            mt.job = m.clear_alloc::<Job>();
            if mt.job.is_null() { return err(9); }
            mt.nb_slots = 1;
        }
        if mt.out_cap < out_cap {
            m.release((*mt.job).output);
            (*mt.job).output = null_mut();
            mt.out_cap = out_cap;
        }
        if mt.max_in != 1 || mt.in_cap < in_cap {
            mt.free_inputs();
            mt.in_buffers = m.alloc(size_of::<*mut u8>()).cast();
            mt.in_free = m.alloc(size_of::<*mut u8>()).cast();
            if mt.in_buffers.is_null() || mt.in_free.is_null() {
                mt.free_inputs();
                return err(9);
            }
            mt.max_in = 1;
            mt.in_cap = in_cap;
        }
        (*mt.job).mt = self.mt;
        mt.prefs = &self.prefs;
        mt.cdict = self.cdict;
        mt.block = bs;
        mt.job_size = js;
        mt.xxh = if self.prefs.frameInfo.contentChecksumFlag != 0 { &mut self.xxh } else { null_mut() };
        mt.oldest = 0;
        mt.emitted = 0;
        mt.submitted = 0;
        mt.filling = 0;
        mt.history_size = 0;
        mt.stable_end = null();
        mt.stable_run = 0;
        self.mt_active = 1;
        0
    }

    unsafe fn digest_dict(&mut self, dict: *const u8, n: usize) -> *const LZ4F_CDict {
        let len = n.min(K64);
        let p = dict.add(n - len);
        self.raw = LZ4F_CDict { mem: self.mem, content: null_mut(), fast: null_mut(), hc: null_mut() };
        if self.prefs.compressionLevel < 2 {
            if self.raw_fast.is_null() { self.raw_fast = self.mem.alloc(FAST); }
            if self.raw_fast.is_null() { return null(); }
            LZ4_initStream(self.raw_fast, FAST);
            LZ4_loadDict(self.raw_fast, p, len as c_int);
            self.raw.fast = self.raw_fast;
        } else {
            if self.raw_hc.is_null() { self.raw_hc = self.mem.alloc(HC); }
            if self.raw_hc.is_null() { return null(); }
            LZ4_initStreamHC(self.raw_hc, HC);
            LZ4_setCompressionLevel(self.raw_hc, self.prefs.compressionLevel);
            LZ4_loadDictHC(self.raw_hc, p, len as c_int);
            self.raw.hc = self.raw_hc;
        }
        addr_of!(self.raw)
    }

    unsafe fn save_dict(&mut self) {
        let n = if self.prefs.compressionLevel < 2 {
            LZ4_saveDict(self.stream, self.tmp, K64 as c_int)
        } else {
            LZ4_saveDictHC(self.stream, self.tmp, K64 as c_int)
        };
        self.input = self.tmp.wrapping_add(n as usize);
    }

    fn input_offset(&self) -> usize { (self.input as usize).wrapping_sub(self.tmp as usize) }

    unsafe fn copy_pending(&mut self, dst: *mut u8, cap: usize) -> usize {
        let n = cap.min(self.pending_size);
        copy(self.pending, dst, n);
        self.pending = self.pending.wrapping_add(n);
        self.pending_size -= n;
        n
    }

    unsafe fn flush_block(&mut self, dst: *mut u8, cap: usize) -> usize {
        if self.input_size == 0 { return 0; }
        let r = make_block(&self.prefs, self.stream, self.cdict, self.mode, dst, cap, self.input, self.input_size);
        if failed(r) { self.invalidate(); return r; }
        if self.prefs.frameInfo.blockMode == 0 {
            self.input = self.input.add(self.input_size);
        }
        self.input_size = 0;
        if self.input_offset() + self.block > self.tmp_cap { self.save_dict(); }
        r
    }

    unsafe fn flush_point(&mut self, dst: *mut u8, cap: usize) -> usize {
        let r = if self.mt_active != 0 {
            let mt = &mut *self.mt;
            if mt.filling != 0 { mt.submit(); }
            0
        } else if self.input_size == 0 || cap >= self.input_size + 4 + 4 * self.prefs.frameInfo.blockChecksumFlag as usize {
            self.flush_block(dst, cap)
        } else {
            let need = self.block + 8;
            if self.stage_cap < need {
                self.mem.release(self.staged);
                self.stage_cap = 0;
                self.staged = self.mem.alloc(need);
                if self.staged.is_null() { self.invalidate(); return err(9); }
                self.stage_cap = need;
            }
            let n = self.flush_block(self.staged, self.stage_cap);
            if failed(n) { return n; }
            self.pending = self.staged;
            self.pending_size = n;
            0
        };
        if !failed(r) { self.flush_stage = 1; }
        r
    }

    unsafe fn emit_pending(&mut self, dst: *mut u8, cap: usize, mut pos: usize) -> usize {
        pos += self.copy_pending(dst.wrapping_add(pos), cap - pos);
        if self.mt_active != 0 && self.pending_size == 0 {
            let r = (*self.mt).emit(dst.wrapping_add(pos), cap - pos, true);
            if failed(r) { self.invalidate(); return r; }
            pos += r;
        }
        pos
    }

    unsafe fn output_pending(&self) -> bool {
        self.pending_size != 0 || (self.mt_active != 0 && (*self.mt).submitted != 0)
    }
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_createCompressionContext_advanced(
    m: LZ4F_CustomMem, v: c_uint,
) -> *mut LZ4F_cctx {
    if !m.valid() { return null_mut(); }
    let p = m.clear_alloc::<LZ4F_cctx>();
    if !p.is_null() { (*p).mem = m; (*p).version = v; (*p).stage = 0; }
    p
}
#[no_mangle]
pub unsafe extern "C" fn LZ4F_createCompressionContext(out: *mut *mut LZ4F_cctx, v: c_uint) -> usize {
    if out.is_null() { return err(21); }
    *out = LZ4F_createCompressionContext_advanced(DEFAULT_MEM, v);
    if (*out).is_null() { err(9) } else { 0 }
}
#[no_mangle]
pub unsafe extern "C" fn LZ4F_freeCompressionContext(p: *mut LZ4F_cctx) -> usize {
    if let Some(c) = p.as_ref() {
        let m = c.mem;
        Mt::free_all(c.mt);
        m.release(c.stream);
        m.release(c.tmp);
        m.release(c.staged);
        m.release(c.raw_fast);
        m.release(c.raw_hc);
        m.release(p);
    }
    0
}
#[no_mangle]
pub unsafe extern "C" fn LZ4F_cctx_size(p: *const LZ4F_cctx) -> usize {
    let Some(c) = p.as_ref() else { return 0; };
    size_of::<LZ4F_cctx>() + c.tmp_cap + c.stage_cap + state_size(c.stream_alloc)
        + if c.raw_fast.is_null() { 0 } else { FAST }
        + if c.raw_hc.is_null() { 0 } else { HC }
        + c.mt.as_ref().map_or(0, |m| m.memory_size())
}

unsafe fn init_stream(s: *mut u8, d: *const LZ4F_CDict, level: c_int, linked: bool) {
    if level < 2 {
        if !d.is_null() {
            LZ4_resetStream_fast(s);
            LZ4_attach_dictionary(s, (*d).fast);
        } else if linked {
            LZ4_initStream(s, FAST);
        }
    } else {
        LZ4_resetStreamHC_fast(s, level);
        if !d.is_null() { LZ4_attach_HC_dictionary(s, (*d).hc); }
    }
}

unsafe fn start_stream(
    s: *mut u8, p: &LZ4F_preferences_t, cd: *const LZ4F_CDict, d: *const u8, n: usize,
) {
    let level = p.compressionLevel;
    if p.frameInfo.blockMode == 0 { init_stream(s, cd, level, true); }
    if level >= 2 { LZ4_favorDecompressionSpeed(s, p.favorDecSpeed as c_int); }
    if !d.is_null() {
        if level < 2 { LZ4_loadDict(s, d, n as c_int); }
        else { LZ4_loadDictHC(s, d, n as c_int); }
    }
}

unsafe fn begin(
    c: *mut LZ4F_cctx, dst: *mut u8, cap: usize, mut dict: *const u8, mut dn: usize,
    mut cd: *const LZ4F_CDict, p: *const LZ4F_preferences_t,
) -> usize {
    let mut prefs = p.as_ref().copied().unwrap_or_default();
    let mut f = prefs.frameInfo;
    let h = 7 + if f.contentSize != 0 { 8 } else { 0 } + if f.dictID != 0 { 4 } else { 0 };
    if cap < h { return err(11); }
    let bs = LZ4F_getBlockSize(f.blockSizeID);
    if failed(bs) { return bs; }
    if f.blockMode > 1 { return err(3); }
    if f.blockChecksumFlag > 1 || f.contentChecksumFlag > 1 || dn > c_int::MAX as usize {
        return err(4);
    }
    if c.is_null() || dst.is_null() { return err(21); }
    let c = &mut *c;
    c.invalidate();
    c.mt_active = 0;
    c.flush_stage = 0;
    c.pending_size = 0;
    c.prefs = prefs;
    let mt = mt_eligible(&prefs);
    let kind = if prefs.compressionLevel < 2 { 1 } else { 2 };
    let need = state_size(kind);
    if state_size(c.stream_alloc) < need {
        c.mem.release(c.stream);
        c.stream_alloc = 0;
        c.stream = c.mem.alloc(need);
        if c.stream.is_null() { return err(9); }
        c.stream_alloc = kind;
        c.stream_type = 0;
    }
    if c.stream_type != kind {
        if kind == 1 { LZ4_initStream(c.stream, FAST); }
        else {
            LZ4_initStreamHC(c.stream, HC_WORK);
            LZ4_setCompressionLevel(c.stream, prefs.compressionLevel);
        }
        c.stream_type = kind;
    }
    if !dict.is_null() && (f.blockMode == 1 || mt) {
        cd = c.digest_dict(dict, dn);
        if cd.is_null() { return err(9); }
        dict = null();
        dn = 0;
    }
    if f.blockSizeID == 0 { f.blockSizeID = 4; }
    prefs.frameInfo = f;
    c.prefs = prefs;
    c.block = bs;
    let need = if mt { 0 } else {
        (if prefs.autoFlush == 0 { bs } else { 0 }) + if f.blockMode == 0 { K128 } else { 0 }
    };
    if c.tmp_cap < need {
        c.tmp_cap = 0;
        c.mem.release(c.tmp);
        c.tmp = c.mem.alloc(need);
        if c.tmp.is_null() { return err(9); }
        c.tmp_cap = need;
    }
    c.input = c.tmp;
    c.input_size = 0;
    if !dict.is_null() {
        let n = dn.min(K64);
        copy(dict.add(dn - n), c.tmp, n);
        dn = n;
        dict = c.tmp;
        c.input = c.tmp.wrapping_add(n);
    }
    XXH32_reset(&mut c.xxh, 0);
    c.cdict = cd;
    c.mode = 0;
    start_stream(c.stream, &prefs, cd, dict, dn);
    w32(dst, MAGIC);
    *dst.add(4) = (0x40 | (f.blockMode << 5) | (f.blockChecksumFlag << 4)
        | (((f.contentSize != 0) as u32) << 3) | (f.contentChecksumFlag << 2)
        | (f.dictID != 0) as u32) as u8;
    *dst.add(5) = (f.blockSizeID << 4) as u8;
    let mut pos = 6;
    if f.contentSize != 0 {
        w64(dst.add(pos), f.contentSize);
        pos += 8;
        c.total = 0;
    }
    if f.dictID != 0 {
        w32(dst.add(pos), f.dictID);
        pos += 4;
    }
    *dst.add(pos) = header_hash(dst.add(4), pos - 4);
    if mt {
        let r = c.begin_mt();
        if failed(r) { return r; }
    }
    c.stage = 1;
    pos + 1
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_compressBegin(
    c: *mut LZ4F_cctx, dst: *mut u8, cap: usize, p: *const LZ4F_preferences_t,
) -> usize { begin(c, dst, cap, null(), 0, null(), p) }
#[no_mangle]
pub unsafe extern "C" fn LZ4F_compressBegin_usingCDict(
    c: *mut LZ4F_cctx, dst: *mut u8, cap: usize, cd: *const LZ4F_CDict, p: *const LZ4F_preferences_t,
) -> usize { begin(c, dst, cap, null(), 0, cd, p) }
#[no_mangle]
pub unsafe extern "C" fn LZ4F_compressBegin_usingDict(
    c: *mut LZ4F_cctx, dst: *mut u8, cap: usize, d: *const u8, dn: usize, p: *const LZ4F_preferences_t,
) -> usize { begin(c, dst, cap, d, dn, null(), p) }

unsafe fn make_block(
    p: &LZ4F_preferences_t, st: *mut u8, cd: *const LZ4F_CDict, mode: u32,
    dst: *mut u8, cap: usize, src: *const u8, n: usize,
) -> usize {
    let crc = p.frameInfo.blockChecksumFlag != 0;
    let overhead = if crc { 8 } else { 4 };
    if cap <= overhead { return err(11); }
    let limit = (n.saturating_sub(1).max(1)).min(cap - overhead) as c_int;
    let level = p.compressionLevel;
    let independent = p.frameInfo.blockMode == 1;
    let d = dst.add(4);
    let mut result = 0;
    if mode == 0 {
        if independent { init_stream(st, cd, level, false); }
        if level < 2 {
            let a = 1 + level.saturating_neg().clamp(0, 65536);
            result = if independent && cd.is_null() {
                LZ4_compress_fast_extState_fastReset(st, src, d, n as c_int, limit, a)
            } else { LZ4_compress_fast_continue(st, src, d, n as c_int, limit, a) };
        } else {
            result = if independent && cd.is_null() {
                LZ4_compress_HC_extStateHC_fastReset(st, src, d, n as c_int, limit, level)
            } else { LZ4_compress_HC_continue(st, src, d, n as c_int, limit) };
        }
    }
    let stored = if result <= 0 || result as usize >= n {
        if cap - overhead < n { return err(11); }
        w32(dst, n as u32 | RAW);
        copy(src, d, n);
        n
    } else {
        w32(dst, result as u32);
        result as usize
    };
    if crc { w32(d.add(stored), hash(d, stored)); }
    stored + overhead
}

unsafe fn compress_blocks(
    p: &LZ4F_preferences_t, st: *mut u8, cd: *const LZ4F_CDict, mode: u32, block: usize,
    dst: *mut u8, cap: usize, src: *const u8, n: usize,
) -> usize {
    let mut i = 0;
    let mut o = 0;
    while i < n {
        let take = (n - i).min(block);
        let r = make_block(p, st, cd, mode, dst.wrapping_add(o), cap - o, src.add(i), take);
        if failed(r) { return r; }
        i += take;
        o += r;
    }
    o
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_compressUpdate(
    c: *mut LZ4F_cctx, dst: *mut u8, cap: usize, src: *const u8, n: usize,
    opt: *const LZ4F_compressOptions_t,
) -> usize {
    let Some(c) = c.as_mut() else { return err(21); };
    if c.stage != 1 { return err(20); }
    if (src.is_null() && n != 0) || (dst.is_null() && cap != 0) { return err(21); }
    let opt = opt.as_ref().copied().unwrap_or_default();
    let mode = (opt.uncompressed == 1) as u32;
    c.flush_stage = 0;
    if c.mt_active != 0 {
        let r = (*c.mt).update(dst, cap, src, n, opt.stableSrc, mode);
        if failed(r) { c.invalidate(); }
        else { c.total = c.total.wrapping_add(n as u64); }
        return r;
    }
    if c.pending_size > cap { c.invalidate(); return err(11); }
    let mut o = c.copy_pending(dst, cap);
    let mut i = 0;
    let block = c.block;
    let linked = c.prefs.frameInfo.blockMode == 0;
    let auto = c.prefs.autoFlush != 0;
    if c.mode != mode {
        let r = c.flush_block(dst.wrapping_add(o), cap - o);
        if failed(r) { return r; }
        o += r;
        c.mode = mode;
        if mode != 0 && linked { start_stream(c.stream, &c.prefs, null(), null(), 0); }
    }
    if c.input_size != 0 {
        let take = (block - c.input_size).min(n);
        copy(src, c.input.add(c.input_size), take);
        c.input_size += take;
        i += take;
        if c.input_size == block {
            let r = make_block(&c.prefs, c.stream, c.cdict, mode,
                dst.wrapping_add(o), cap - o, c.input, block);
            if failed(r) { c.invalidate(); return r; }
            o += r;
            if linked { c.input = c.input.add(block); }
            c.input_size = 0;
        }
    }
    let remaining = n - i;
    let emit = if auto { remaining } else { remaining - remaining % block };
    if emit != 0 {
        if auto && linked && opt.stableSrc == 0 && mode == 0 && emit < K64 {
            if c.input_offset() + emit > c.tmp_cap { c.save_dict(); }
            copy(src.add(i), c.input, emit);
            let r = make_block(&c.prefs, c.stream, c.cdict, mode,
                dst.wrapping_add(o), cap - o, c.input, emit);
            if failed(r) { c.invalidate(); return r; }
            o += r;
            c.input = c.input.add(emit);
        } else {
            let r = compress_blocks(&c.prefs, c.stream, c.cdict, mode, block,
                dst.wrapping_add(o), cap - o, src.add(i), emit);
            if failed(r) { c.invalidate(); return r; }
            o += r;
            if linked {
                if opt.stableSrc != 0 { c.input = c.tmp; }
                else { c.save_dict(); }
            }
        }
        i += emit;
    }
    if !auto && c.input_offset() + block > c.tmp_cap { c.save_dict(); }
    if i < n {
        copy(src.add(i), c.input, n - i);
        c.input_size = n - i;
    }
    if c.prefs.frameInfo.contentChecksumFlag != 0 { XXH32_update(&mut c.xxh, src, n); }
    c.total = c.total.wrapping_add(n as u64);
    o
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_uncompressedUpdate(
    c: *mut LZ4F_cctx, dst: *mut u8, cap: usize, src: *const u8, n: usize,
    opt: *const LZ4F_compressOptions_t,
) -> usize {
    let mut opt = opt.as_ref().copied().unwrap_or_default();
    opt.uncompressed = 1;
    LZ4F_compressUpdate(c, dst, cap, src, n, &opt)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_flush(
    c: *mut LZ4F_cctx, dst: *mut u8, cap: usize, _opt: *const LZ4F_compressOptions_t,
) -> usize {
    let Some(c) = c.as_mut() else { return err(21); };
    if c.stage != 1 { return err(20); }
    if cap == 0 {
        if c.output_pending() || if c.mt_active != 0 { (*c.mt).filling != 0 } else { c.input_size != 0 } {
            return err(11);
        }
        c.flush_stage = 0;
        return 0;
    }
    if dst.is_null() { return err(21); }
    let pos = if c.flush_stage == 0 { c.flush_point(dst, cap) } else { 0 };
    if failed(pos) { return pos; }
    let pos = c.emit_pending(dst, cap, pos);
    if !failed(pos) && pos < cap { c.flush_stage = 0; }
    pos
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_compressEnd(
    c: *mut LZ4F_cctx, dst: *mut u8, cap: usize, _opt: *const LZ4F_compressOptions_t,
) -> usize {
    let Some(c) = c.as_mut() else { return err(21); };
    if c.stage != 1 && c.stage != 2 { return err(20); }
    if cap == 0 { return err(11); }
    if dst.is_null() { return err(21); }
    let mut o = 0;
    if c.stage == 1 {
        let size = c.prefs.frameInfo.contentSize;
        if size != 0 && size != c.total { c.invalidate(); return err(14); }
        c.stage = 2;
        if c.flush_stage == 0 {
            o = c.flush_point(dst, cap);
            if failed(o) { return o; }
        }
    }
    if c.flush_stage == 1 {
        o = c.emit_pending(dst, cap, o);
        if failed(o) || c.output_pending() { return o; }
        c.footer[..4].fill(0);
        c.pending_size = 4;
        if c.prefs.frameInfo.contentChecksumFlag != 0 {
            c.footer[4..].copy_from_slice(&XXH32_digest(&c.xxh).to_le_bytes());
            c.pending_size = 8;
        }
        c.pending = c.footer.as_ptr();
        c.flush_stage = 2;
    }
    if c.flush_stage == 2 {
        o += c.copy_pending(dst.add(o), cap - o);
        if c.pending_size != 0 { return o; }
        c.flush_stage = 3;
    }
    if o < cap { c.stage = 0; c.flush_stage = 0; }
    o
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_compressFrame_usingCDict(
    c: *mut LZ4F_cctx, dst: *mut u8, cap: usize, src: *const u8, n: usize,
    cd: *const LZ4F_CDict, p: *const LZ4F_preferences_t,
) -> usize {
    let mut p = p.as_ref().copied().unwrap_or_default();
    if p.frameInfo.contentSize != 0 { p.frameInfo.contentSize = n as u64; }
    let mut id = p.frameInfo.blockSizeID;
    let b = LZ4F_getBlockSize(id);
    if failed(b) { return b; }
    if id > 4 {
        let mut proposed = 4;
        while proposed < id {
            if n <= LZ4F_getBlockSize(proposed) { id = proposed; break; }
            proposed += 1;
        }
    }
    p.frameInfo.blockSizeID = id;
    p.autoFlush = 1;
    let b = LZ4F_getBlockSize(id);
    if n <= b { p.frameInfo.blockMode = 1; }
    if mt_eligible(&p) && n <= job_size(b) { p.nbWorkers = 0; }
    let opt = LZ4F_compressOptions_t { stableSrc: 2, ..Default::default() };
    let h = LZ4F_compressBegin_usingCDict(c, dst, cap, cd, &p);
    if failed(h) { return h; }
    let k = LZ4F_compressUpdate(c, dst.add(h), cap - h, src, n, &opt);
    if failed(k) { return k; }
    let t = LZ4F_compressEnd(c, dst.add(h + k), cap - h - k, &opt);
    if failed(t) || ((*c).stage != 0 && (*c).flush_stage != 3) {
        (*c).invalidate();
        return if failed(t) { t } else { err(11) };
    }
    (*c).stage = 0;
    (*c).flush_stage = 0;
    h + k + t
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_compressFrame(
    dst: *mut u8, cap: usize, src: *const u8, n: usize, p: *const LZ4F_preferences_t,
) -> usize {
    #[repr(C, align(8))]
    struct FastState([MaybeUninit<u8>; FAST]);
    let mut stack = MaybeUninit::<FastState>::uninit();
    let mut c: LZ4F_cctx = zeroed();
    c.version = VERSION;
    c.tmp_cap = 5 << 20;
    let fast = p.as_ref().map_or(true, |p| p.compressionLevel < 2);
    if fast {
        c.stream = stack.as_mut_ptr().cast();
        LZ4_initStream(c.stream, FAST);
        c.stream_alloc = 1;
        c.stream_type = 1;
    }
    let r = LZ4F_compressFrame_usingCDict(&mut c, dst, cap, src, n, null(), p);
    if !fast { c.mem.release(c.stream); }
    Mt::free_all(c.mt);
    c.mem.release(c.staged);
    r
}

const D_HEADER: u32 = 0;
const D_STORE_HEADER: u32 = 1;
const D_INIT: u32 = 2;
const D_BLOCK: u32 = 3;
const D_RAW: u32 = 4;
const D_BLOCK_CRC: u32 = 5;
const D_COMPRESSED: u32 = 6;
const D_OUTPUT: u32 = 7;
const D_SUFFIX: u32 = 8;
const D_SKIP_SIZE: u32 = 9;
const D_SKIP: u32 = 10;
const D_ERROR: u32 = 11;

#[repr(C)]
pub struct LZ4F_dctx {
    mem: LZ4F_CustomMem,
    info: LZ4F_frameInfo_t,
    version: u32,
    stage: u32,
    remaining: u64,
    block: usize,
    out_cap: usize,
    input: *mut u8,
    in_cap: usize,
    in_size: usize,
    target: usize,
    progressive: u32,
    progressive_frame: u32,
    in_decoded: usize,
    in_next_decode: usize,
    block_decoded: usize,
    block_dict: *const u8,
    block_dict_size: usize,
    block_nb: u32,
    out_buf: *mut u8,
    dict: *const u8,
    dict_size: usize,
    output: *mut u8,
    out_size: usize,
    out_start: usize,
    xxh: XState,
    block_hash: XState,
    skip_block: c_int,
    skip_content: c_int,
    ended: u32,
    header: [u8; 19],
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_createDecompressionContext_advanced(
    m: LZ4F_CustomMem, v: c_uint,
) -> *mut LZ4F_dctx {
    if !m.valid() { return null_mut(); }
    let p = m.clear_alloc::<LZ4F_dctx>();
    if !p.is_null() { (*p).mem = m; (*p).version = v; }
    p
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_createDecompressionContext(out: *mut *mut LZ4F_dctx, v: c_uint) -> usize {
    if out.is_null() { return err(21); }
    *out = LZ4F_createDecompressionContext_advanced(DEFAULT_MEM, v);
    if (*out).is_null() { err(9) } else { 0 }
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_freeDecompressionContext(p: *mut LZ4F_dctx) -> usize {
    if let Some(d) = p.as_ref() {
        let result = d.stage as usize;
        let m = d.mem;
        m.release(d.input);
        m.release(d.out_buf);
        m.release(p);
        result
    } else { 0 }
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_dctx_size(p: *const LZ4F_dctx) -> usize {
    p.as_ref().map_or(0, |d| size_of::<LZ4F_dctx>() + d.in_cap + d.out_cap)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_setProgressiveDecoding(d: *mut LZ4F_dctx, enable: c_uint) {
    (*d).progressive = (enable != 0) as u32;
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_resetDecompressionContext(d: *mut LZ4F_dctx) {
    (*d).reset();
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_headerSize(src: *const u8, n: usize) -> usize {
    if src.is_null() { return err(15); }
    if n < 5 { return err(12); }
    let magic = r32(src);
    if magic & !15 == SKIP_MAGIC { return 8; }
    if magic != MAGIC { return err(13); }
    frame_header_size(*src.add(4))
}

fn frame_header_size(flg: u8) -> usize { 7 + (flg & 8) as usize + 4 * (flg & 1) as usize }

impl LZ4F_dctx {
    fn reset(&mut self) {
        self.stage = D_HEADER;
        self.dict = null();
        self.dict_size = 0;
        self.skip_block = 0;
        self.skip_content = 0;
        self.remaining = 0;
        self.ended = 0;
    }

    fn end_frame(&mut self) {
        self.reset();
        self.ended = 1;
    }

    unsafe fn decode_header(&mut self, s: *const u8, n: usize) -> usize {
        self.info = LZ4F_frameInfo_t::default();
        self.ended = 0;
        let magic = r32(s);
        if magic & !15 == SKIP_MAGIC {
            self.info.frameType = 1;
            self.stage = D_SKIP_SIZE;
            if s == self.header.as_ptr() {
                self.in_size = n - 4;
                return n;
            }
            self.in_size = 0;
            return 4;
        }
        if magic != MAGIC { return err(13); }
        let flg = *s.add(4);
        if flg & 2 != 0 { return err(8); }
        if flg >> 6 != 1 { return err(6); }
        let h = frame_header_size(flg);
        if n < h { self.target = h; return n; }
        let bd = *s.add(5);
        let id = (bd >> 4) & 7;
        if bd & 128 != 0 { return err(8); }
        if id < 4 { return err(2); }
        if bd & 15 != 0 { return err(8); }
        if header_hash(s.add(4), h - 5) != *s.add(h - 1) { return err(17); }
        self.info.blockSizeID = id as u32;
        self.info.blockMode = ((flg >> 5) & 1) as u32;
        self.info.blockChecksumFlag = ((flg >> 4) & 1) as u32;
        self.info.contentChecksumFlag = ((flg >> 2) & 1) as u32;
        self.block = LZ4F_getBlockSize(id as u32);
        if flg & 8 != 0 {
            self.remaining = r64(s.add(6));
            self.info.contentSize = self.remaining;
        }
        if flg & 1 != 0 { self.info.dictID = r32(s.add(h - 5)); }
        self.stage = D_INIT;
        h
    }

    unsafe fn init_frame(&mut self) -> usize {
        if self.info.contentChecksumFlag != 0 { XXH32_reset(&mut self.xxh, 0); }
        let in_need = self.block + 4;
        let out_need = self.block + if self.info.blockMode == 0 || self.progressive != 0 { K128 } else { 0 };
        if in_need > self.in_cap || out_need > self.out_cap {
            self.mem.release(self.input);
            self.in_cap = 0;
            self.input = self.mem.alloc(in_need);
            if self.input.is_null() { return err(9); }
            self.in_cap = in_need;
            self.mem.release(self.out_buf);
            self.out_cap = 0;
            self.out_buf = self.mem.alloc(out_need);
            if self.out_buf.is_null() { return err(9); }
            self.out_cap = out_need;
        }
        self.in_size = 0;
        self.target = 0;
        self.progressive_frame = self.progressive;
        self.in_decoded = 0;
        self.in_next_decode = 0;
        self.block_decoded = 0;
        self.block_nb = 0;
        self.output = self.out_buf;
        self.out_start = 0;
        self.out_size = 0;
        self.stage = D_BLOCK;
        0
    }

    unsafe fn gather(&mut self, buf: *mut u8, wanted: usize, s: &mut DInput) -> *const u8 {
        if self.in_size == 0 && s.available() >= wanted {
            let p = s.current();
            s.pos += wanted;
            return p;
        }
        let n = (wanted - self.in_size).min(s.available());
        copy(s.current(), buf.wrapping_add(self.in_size), n);
        self.in_size += n;
        s.pos += n;
        if self.in_size < wanted { return null(); }
        self.in_size = 0;
        buf
    }

    unsafe fn move_dict_before_output(&mut self, flushing: usize) {
        let reserve = (self.output as usize).wrapping_sub(self.out_buf as usize);
        let keep = K64.saturating_sub(self.out_size).min(reserve);
        let end = self.dict.wrapping_add(self.dict_size).wrapping_sub(self.out_start);
        copy(end.wrapping_sub(keep), self.out_buf.add(reserve - keep), keep);
        self.dict = self.out_buf;
        self.dict_size = reserve + self.out_start + flushing;
    }

    unsafe fn update_dict(&mut self, dst: *mut u8, n: usize, start: *mut u8, within_tmp: bool) {
        if self.dict_size == 0 { self.dict = dst; }
        if self.dict.wrapping_add(self.dict_size) == dst
            && !(self.dict == self.out_buf && self.dict_size >= self.out_cap)
        {
            self.dict_size += n;
            return;
        }
        let produced = (dst as usize).wrapping_sub(start as usize) + n;
        if produced >= K64 {
            self.dict = start;
            self.dict_size = produced;
            return;
        }
        if within_tmp {
            if self.dict == self.out_buf { self.dict_size += n; }
            else { self.move_dict_before_output(n); }
            return;
        }
        if self.dict == self.out_buf {
            if self.dict_size + n > self.out_cap {
                let keep = K64 - n;
                copy(self.dict.add(self.dict_size - keep), self.out_buf, keep);
                self.dict_size = keep;
            }
            copy(dst, self.out_buf.add(self.dict_size), n);
            self.dict_size += n;
        } else {
            let keep = (K64 - n).min(self.dict_size);
            copy(self.dict.wrapping_add(self.dict_size - keep), self.out_buf, keep);
            copy(dst, self.out_buf.add(keep), n);
            self.dict = self.out_buf;
            self.dict_size = keep + n;
        }
    }

    unsafe fn decode_block(
        &mut self, s: *const u8, n: usize, dst: *mut u8, cap: usize, seq: Option<&mut usize>,
    ) -> usize {
        let mut dict = self.dict;
        let mut dn = self.dict_size;
        if !dict.is_null() && dn > 1 << 30 {
            dict = dict.add(dn - K64);
            dn = K64;
        }
        let result = if let Some(seq) = seq {
            let mut read = n as c_int;
            let r = LZ4_decompress_incomplete(s, dst, &mut read, cap as c_int, dict, dn as c_int);
            *seq = read as usize;
            r
        } else {
            decode_detached(s, n, dst, cap, dict, dn)
        };
        if result < 0 { return err(16); }
        let n = result as usize;
        let r = self.account(dst, n);
        if failed(r) { return r; }
        n
    }

    unsafe fn account(&mut self, p: *const u8, n: usize) -> usize {
        if self.info.contentSize != 0 && n as u64 > self.remaining { return err(14); }
        if self.info.contentChecksumFlag != 0 && self.skip_content == 0 {
            XXH32_update(&mut self.xxh, p, n);
        }
        if self.info.contentSize != 0 { self.remaining -= n as u64; }
        0
    }

    unsafe fn decode_progressive(&mut self, dst: *mut u8, cap: usize, start: *mut u8) -> usize {
        let pending = self.in_size - self.in_decoded;
        if cap == 0 || pending == 0 || self.in_size < self.in_next_decode { return 0; }
        let mut seq = 0;
        let r = self.decode_block(self.input.add(self.in_decoded), pending, dst,
            cap.min(self.block - self.block_decoded), Some(&mut seq));
        if failed(r) { return r; }
        if r == 0 {
            self.in_next_decode = self.in_size + pending;
            return 0;
        }
        if self.block_decoded == 0 {
            self.block_dict = self.dict;
            self.block_dict_size = self.dict_size;
        }
        self.update_dict(dst, r, if self.info.blockMode == 0 { start } else { dst }, false);
        self.in_decoded += seq;
        self.in_next_decode = 0;
        self.block_decoded += r;
        r
    }

    fn end_block(&mut self) {
        if self.block_decoded != 0 && self.info.blockMode == 1 {
            self.dict = self.block_dict;
            self.dict_size = self.block_dict_size;
        }
        self.in_decoded = 0;
        self.in_next_decode = 0;
        self.block_decoded = 0;
    }

    unsafe fn run(&mut self, s: &mut DInput, d: &mut DOutput) -> usize {
        loop {
            match self.stage {
                D_HEADER => {
                    if s.available() >= 19 {
                        let n = self.decode_header(s.current(), s.available());
                        if failed(n) { return n; }
                        s.pos += n;
                    } else {
                        self.in_size = 0;
                        if s.available() == 0 { return 7; }
                        self.target = 7;
                        self.stage = D_STORE_HEADER;
                    }
                }
                D_STORE_HEADER => {
                    let n = (self.target - self.in_size).min(s.available());
                    copy(s.current(), self.header.as_mut_ptr().add(self.in_size), n);
                    self.in_size += n;
                    s.pos += n;
                    if self.in_size < self.target { return self.target - self.in_size + 4; }
                    let n = self.decode_header(self.header.as_ptr(), self.target);
                    if failed(n) { return n; }
                }
                D_INIT => {
                    let r = self.init_frame();
                    if failed(r) { return r; }
                }
                D_BLOCK => {
                    let p = self.gather(self.input, 4, s);
                    if p.is_null() { return 4 - self.in_size; }
                    let h = r32(p);
                    if h == 0 { self.stage = D_SUFFIX; continue; }
                    self.block_nb = (self.block_nb + 1).min(2);
                    let n = (h & !RAW) as usize;
                    if n > self.block { return err(2); }
                    if h & RAW != 0 {
                        if self.info.contentSize != 0 && n as u64 > self.remaining { return err(14); }
                        self.target = n;
                        if self.info.blockChecksumFlag != 0 { XXH32_reset(&mut self.block_hash, 0); }
                        self.stage = D_RAW;
                    } else {
                        self.target = n + 4 * self.info.blockChecksumFlag as usize;
                        self.stage = D_COMPRESSED;
                        if d.available() == 0 || s.available() == 0 { return self.target + 4; }
                    }
                }
                D_RAW => {
                    let n = self.target.min(s.available()).min(d.available());
                    if !d.base.is_null() {
                        copy(s.current(), d.current(), n);
                        if self.info.blockChecksumFlag != 0 && self.skip_block == 0 {
                            XXH32_update(&mut self.block_hash, s.current(), n);
                        }
                        let r = self.account(s.current(), n);
                        if failed(r) { return r; }
                        if self.info.blockMode == 0
                            && !(n == self.target && s.end_mark(n + 4 * self.info.blockChecksumFlag as usize))
                        {
                            self.update_dict(d.current(), n, d.base, false);
                        }
                        s.pos += n;
                        d.pos += n;
                    }
                    if n == self.target {
                        self.stage = if self.info.blockChecksumFlag != 0 { D_BLOCK_CRC } else { D_BLOCK };
                    } else {
                        self.target -= n;
                        return self.target + 4 * self.info.blockChecksumFlag as usize + 4;
                    }
                }
                D_BLOCK_CRC => {
                    let p = self.gather(self.input, 4, s);
                    if p.is_null() { return 8 - self.in_size; }
                    if self.skip_block == 0 && r32(p) != XXH32_digest(&self.block_hash) { return err(7); }
                    self.stage = D_BLOCK;
                }
                D_COMPRESSED => {
                    let p = self.gather(self.input, self.target, s);
                    if p.is_null() {
                        if self.progressive_frame != 0 && self.block_nb == 1
                            && self.info.blockChecksumFlag == 0 && !d.base.is_null()
                        {
                            let r = self.decode_progressive(d.current(), d.available(), d.base);
                            if failed(r) { return r; }
                            d.pos += r;
                        }
                        return self.target - self.in_size + 4;
                    }
                    let mut n = self.target;
                    if self.info.blockChecksumFlag != 0 {
                        n -= 4;
                        if self.skip_block == 0 && r32(p.add(n)) != hash(p, n) { return err(7); }
                    }
                    let cap = self.block - self.block_decoded;
                    let input = p.add(self.in_decoded);
                    let count = n - self.in_decoded;
                    if d.available() >= cap
                        && (self.block_decoded != 0 || self.dict.is_null()
                            || self.dict.wrapping_add(self.dict_size) != self.output)
                    {
                        let r = self.decode_block(input, count, d.current(), cap, None);
                        if failed(r) { return r; }
                        if self.info.blockMode == 0 && !s.end_mark(0) {
                            self.update_dict(d.current(), r, d.base, false);
                        }
                        d.pos += r;
                        self.end_block();
                        self.stage = D_BLOCK;
                        continue;
                    }
                    if self.info.blockMode == 0 || self.block_decoded != 0 {
                        if self.dict == self.out_buf {
                            if self.dict_size > K128 {
                                copy(self.dict.add(self.dict_size - K64), self.out_buf, K64);
                                self.dict_size = K64;
                            }
                            self.output = self.out_buf.add(self.dict_size);
                        } else {
                            self.output = self.out_buf.add(self.dict_size.min(K64));
                        }
                    }
                    let r = self.decode_block(input, count, self.output, cap, None);
                    if failed(r) { return r; }
                    self.end_block();
                    self.out_size = r;
                    self.out_start = 0;
                    self.stage = D_OUTPUT;
                }
                D_OUTPUT => {
                    if !d.base.is_null() {
                        let n = (self.out_size - self.out_start).min(d.available());
                        copy(self.output.add(self.out_start), d.current(), n);
                        if self.info.blockMode == 0
                            && !(self.out_start + n == self.out_size && s.end_mark(0))
                        {
                            self.update_dict(d.current(), n, d.base, true);
                        }
                        self.out_start += n;
                        d.pos += n;
                    }
                    if self.out_start != self.out_size { return 4; }
                    self.stage = D_BLOCK;
                }
                D_SUFFIX => {
                    if self.remaining != 0 { return err(14); }
                    if self.info.contentChecksumFlag != 0 {
                        let p = self.gather(self.input, 4, s);
                        if p.is_null() { return 4 - self.in_size; }
                        if self.skip_content == 0 && r32(p) != XXH32_digest(&self.xxh) { return err(18); }
                    }
                    self.end_frame();
                    return 0;
                }
                D_SKIP_SIZE => {
                    let buffer = self.header.as_mut_ptr().add(4);
                    let p = self.gather(buffer, 4, s);
                    if p.is_null() { return 4 - self.in_size; }
                    self.target = r32(p) as usize;
                    self.info.contentSize = self.target as u64;
                    self.stage = D_SKIP;
                }
                D_SKIP => {
                    let n = self.target.min(s.available());
                    s.pos += n;
                    self.target -= n;
                    let hint = self.target;
                    if hint == 0 { self.end_frame(); }
                    return hint;
                }
                _ => return err(24),
            }
        }
    }
}

unsafe fn decode_detached(
    s: *const u8, n: usize, d: *mut u8, cap: usize, dict: *const u8, dn: usize,
) -> c_int {
    if cap > K64 + 512 && dn != 0 && dict.wrapping_add(dn) != d
        && ((s.wrapping_add(n) as usize) <= d as usize
            || s as usize >= d.wrapping_add(cap) as usize)
    {
        let mut used = n as c_int;
        let prefix = LZ4_decompress_incomplete(s, d, &mut used, (K64 + 512) as c_int, dict, dn as c_int);
        if prefix >= 0 {
            let r = LZ4_decompress_safe_usingDict(s.add(used as usize), d.add(prefix as usize),
                n as c_int - used, cap as c_int - prefix, d, prefix);
            if r >= 0 { return prefix + r; }
        }
    }
    LZ4_decompress_safe_usingDict(s, d, n as c_int, cap as c_int, dict, dn as c_int)
}

struct DInput { base: *const u8, len: usize, pos: usize }
impl DInput {
    fn available(&self) -> usize { self.len - self.pos }
    fn current(&self) -> *const u8 { self.base.wrapping_add(self.pos) }
    unsafe fn end_mark(&self, skip: usize) -> bool {
        self.available() >= skip + 4 && r32(self.current().add(skip)) == 0
    }
}
struct DOutput { base: *mut u8, len: usize, pos: usize }
impl DOutput {
    fn available(&self) -> usize { self.len - self.pos }
    fn current(&self) -> *mut u8 { self.base.wrapping_add(self.pos) }
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_decompress(
    d: *mut LZ4F_dctx, dst: *mut u8, dn: *mut usize, src: *const u8, sn: *mut usize,
    opt: *const LZ4F_decompressOptions_t,
) -> usize {
    static EMPTY: u8 = 0;
    if dn.is_null() || sn.is_null() { return err(21); }
    let mut input = DInput {
        base: if src.is_null() { &EMPTY } else { src },
        len: if src.is_null() { 0 } else { *sn }, pos: 0,
    };
    let mut output = DOutput { base: dst, len: if dst.is_null() { 0 } else { *dn }, pos: 0 };
    *sn = 0;
    *dn = 0;
    let Some(d) = d.as_mut() else { return err(21); };
    let o = opt.as_ref().copied().unwrap_or_default();
    match o.skipChecksums {
        0 => {}
        1 => { d.skip_block = 1; d.skip_content = 1; }
        2 => d.skip_content = 1,
        3 => d.skip_block = 1,
        _ => return err(4),
    }
    let r = d.run(&mut input, &mut output);
    if failed(r) {
        d.stage = D_ERROR;
    } else if (d.info.blockMode == 0 || (d.block_decoded != 0 && d.stage == D_COMPRESSED))
        && d.dict != d.out_buf && !d.dict.is_null() && o.stableDst == 0
        && (D_INIT..D_SUFFIX).contains(&d.stage)
    {
        if d.stage == D_OUTPUT {
            d.move_dict_before_output(0);
        } else {
            let keep = d.dict_size.min(K64);
            copy(d.dict.add(d.dict_size - keep), d.out_buf, keep);
            d.dict = d.out_buf;
            d.dict_size = keep;
            d.output = d.out_buf.add(keep);
        }
    }
    *sn = input.pos;
    *dn = output.pos;
    r
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_decompress_usingDict(
    d: *mut LZ4F_dctx, dst: *mut u8, dn: *mut usize, src: *const u8, sn: *mut usize,
    dict: *const u8, n: usize, opt: *const LZ4F_decompressOptions_t,
) -> usize {
    if !d.is_null() && (*d).stage <= D_INIT {
        (*d).dict = dict;
        (*d).dict_size = n;
    }
    LZ4F_decompress(d, dst, dn, src, sn, opt)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_getFrameInfo(
    d: *mut LZ4F_dctx, info: *mut LZ4F_frameInfo_t, src: *const u8, sn: *mut usize,
) -> usize {
    if d.is_null() || info.is_null() || sn.is_null() { return err(21); }
    match (*d).stage {
        D_ERROR => { *sn = 0; return err(24); }
        D_STORE_HEADER => { *sn = 0; return err(19); }
        D_HEADER => {}
        _ => {
            *sn = 0;
            *info = (*d).info;
            let mut i = 0;
            let mut o = 0;
            return LZ4F_decompress(d, null_mut(), &mut o, null(), &mut i, null());
        }
    }
    if (*d).ended != 0 && *sn == 0 { *info = (*d).info; return 0; }
    let h = LZ4F_headerSize(src, *sn);
    if failed(h) { *sn = 0; return h; }
    if *sn < h { *sn = 0; return err(12); }
    let saved = (*d).info;
    let ended = (*d).ended;
    let r = (*d).decode_header(src, h);
    if failed(r) { (*d).info = saved; (*d).ended = ended; *sn = 0; }
    else { *sn = r; }
    *info = (*d).info;
    if failed(r) { r } else { 4 }
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_resumeFrame(
    d: *mut LZ4F_dctx, f: *const LZ4F_frameInfo_t, pos: u64, dict: *const u8, n: usize,
) -> usize {
    if f.is_null() || d.is_null() { return err(21); }
    let f = *f;
    if f.frameType != 0 { return err(13); }
    if !(4..=7).contains(&f.blockSizeID) { return err(2); }
    if f.blockMode > 1 { return err(3); }
    if f.blockChecksumFlag > 1 || f.contentChecksumFlag > 1 { return err(4); }
    if f.contentSize != 0 && pos > f.contentSize { return err(14); }
    let d = &mut *d;
    d.reset();
    d.info = f;
    d.block = LZ4F_getBlockSize(f.blockSizeID);
    if f.contentSize != 0 { d.remaining = f.contentSize - pos; }
    d.dict = dict;
    d.dict_size = n;
    d.skip_content = 1;
    d.stage = D_INIT;
    0
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ResumePoint {
    compressed: u64,
    decoded: u64,
    frame_decoded: u64,
    info: LZ4F_frameInfo_t,
    is_block: c_int,
}

#[repr(C)]
pub struct LZ4_readFile_t {
    dctx: *mut LZ4F_dctx,
    fp: *mut FILE,
    src: *mut u8,
    next: usize,
    size: usize,
    capacity: usize,
    src_pos: u64,
    decoded: u64,
    frame_decoded: u64,
    hint: usize,
    error: usize,
    seekable: c_int,
    points: *mut ResumePoint,
    nb_points: usize,
    points_capacity: usize,
    skip: *mut u8,
    mem: LZ4F_CustomMem,
}

impl LZ4_readFile_t {
    unsafe fn release(p: *mut Self) {
        let r = &*p;
        let m = r.mem;
        LZ4F_freeDecompressionContext(r.dctx);
        m.release(r.src);
        m.release(r.points);
        m.release(r.skip);
        m.release(p);
    }

    unsafe fn read_header(&mut self) -> usize {
        let mut header = [0u8; 19];
        let n = fread(header.as_mut_ptr(), 1, header.len(), self.fp);
        if n < 8 { return err(23); }
        let mut used = n;
        let mut info = LZ4F_frameInfo_t::default();
        let hint = LZ4F_getFrameInfo(self.dctx, &mut info, header.as_ptr(), &mut used);
        if failed(hint) { return hint; }
        self.hint = hint;
        if info.frameType != 1 && n < 11 { return err(23); }
        self.capacity = LZ4F_getBlockSize(info.blockSizeID);
        if failed(self.capacity) { return err(2); }
        self.src = self.mem.alloc(self.capacity);
        if self.src.is_null() { return err(9); }
        if used > n || n - used > self.capacity { return err(1); }
        self.src_pos = used as u64;
        self.size = n - used;
        copy(header.as_ptr().add(used), self.src, self.size);
        self.next = 0;
        0
    }

    fn input_limit(&self) -> usize { if self.hint == 0 { 7 } else { self.hint } }

    unsafe fn add_point(&mut self, compressed: u64, f: Option<LZ4F_frameInfo_t>) {
        let last = if self.nb_points == 0 { 0 } else { (*self.points.add(self.nb_points - 1)).decoded };
        if self.decoded < last || self.decoded - last < 1 << 20 { return; }
        if self.nb_points == self.points_capacity {
            let max = usize::MAX / size_of::<ResumePoint>();
            if self.points_capacity > max / 2 { return; }
            let cap = if self.points_capacity == 0 { 64 } else { self.points_capacity * 2 };
            if cap > max { return; }
            let p = self.mem.alloc(cap * size_of::<ResumePoint>()).cast::<ResumePoint>();
            if p.is_null() { return; }
            if self.nb_points != 0 { ptr::copy_nonoverlapping(self.points, p, self.nb_points); }
            self.mem.release(self.points);
            self.points = p;
            self.points_capacity = cap;
        }
        self.points.add(self.nb_points).write(ResumePoint {
            compressed, decoded: self.decoded, frame_decoded: self.frame_decoded,
            info: f.unwrap_or_default(), is_block: f.is_some() as c_int,
        });
        self.nb_points += 1;
    }

    unsafe fn track(&mut self, status: usize, provided: usize, consumed: usize) {
        let cpos = self.src_pos.wrapping_add(self.next as u64);
        if status == 0 {
            self.hint = 0;
            self.frame_decoded = self.decoded;
            self.add_point(cpos, None);
            return;
        }
        if consumed == provided && provided == self.input_limit() && status > 4 {
            let mut info = LZ4F_frameInfo_t::default();
            let mut n = 0;
            let r = LZ4F_getFrameInfo(self.dctx, &mut info, null(), &mut n);
            if !failed(r) && info.frameType == 0 && info.blockMode == 1 && cpos >= 4 {
                self.add_point(cpos - 4, Some(info));
            }
        }
        self.hint = status;
    }

    unsafe fn find_point(&self, pos: u64) -> Option<ResumePoint> {
        let mut lo = 0;
        let mut hi = self.nb_points;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if (*self.points.add(mid)).decoded <= pos { lo = mid + 1; }
            else { hi = mid; }
        }
        if lo == 0 { None } else { Some(*self.points.add(lo - 1)) }
    }

    unsafe fn restart(&mut self, p: Option<ResumePoint>) -> usize {
        let cpos = p.map_or(0, |p| p.compressed);
        let Some(file_pos) = self.src_pos.checked_add(self.size as u64) else { return err(23); };
        if self.seekable == 0 { return err(23); }
        let mut remaining = file_pos.abs_diff(cpos);
        while remaining != 0 {
            let step = remaining.min(1 << 30);
            let offset = if cpos >= file_pos { step as c_long } else { -(step as c_long) };
            if fseek(self.fp, offset, 1) != 0 { return err(23); }
            remaining -= step;
        }
        self.src_pos = cpos;
        self.size = 0;
        self.next = 0;
        self.decoded = p.map_or(0, |p| p.decoded);
        if let Some(p) = p.filter(|p| p.is_block != 0) {
            let r = LZ4F_resumeFrame(self.dctx, &p.info, p.decoded - p.frame_decoded, null(), 0);
            if failed(r) { self.error = r; return r; }
            self.hint = 4;
            self.frame_decoded = p.frame_decoded;
        } else {
            LZ4F_resetDecompressionContext(self.dctx);
            self.hint = 0;
            self.frame_decoded = self.decoded;
        }
        self.error = 0;
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_readOpen_advanced(
    out: *mut *mut LZ4_readFile_t, fp: *mut FILE, m: LZ4F_CustomMem,
) -> usize {
    if out.is_null() { return err(21); }
    *out = null_mut();
    if fp.is_null() { return err(21); }
    let d = LZ4F_createDecompressionContext_advanced(m, VERSION);
    if d.is_null() { return err(9); }
    let p = m.alloc(size_of::<LZ4_readFile_t>()).cast::<LZ4_readFile_t>();
    if p.is_null() { LZ4F_freeDecompressionContext(d); return err(9); }
    p.write(zeroed());
    (*p).dctx = d;
    (*p).fp = fp;
    (*p).mem = m;
    (*p).seekable = (ftell(fp) != -1) as c_int;
    let r = (*p).read_header();
    if failed(r) { LZ4_readFile_t::release(p); return r; }
    *out = p;
    0
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_readOpen(out: *mut *mut LZ4_readFile_t, fp: *mut FILE) -> usize {
    LZ4F_readOpen_advanced(out, fp, DEFAULT_MEM)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_read(p: *mut LZ4_readFile_t, dst: *mut u8, n: usize) -> usize {
    if p.is_null() || dst.is_null() { return err(21); }
    if failed(n) { return err(4); }
    let r = &mut *p;
    if failed(r.error) { return r.error; }
    let mut total = 0;
    while total < n {
        let mut have = r.size - r.next;
        if have == 0 {
            r.src_pos = r.src_pos.wrapping_add(r.size as u64);
            r.size = 0;
            r.next = 0;
            let read = fread(r.src, 1, r.capacity, r.fp);
            if read == 0 {
                if ferror(r.fp) != 0 || r.hint != 0 { return err(23); }
                break;
            }
            r.size = read;
            have = read;
        }
        let provided = have.min(r.input_limit());
        let mut consume = provided;
        let mut produce = n - total;
        let status = LZ4F_decompress(r.dctx, dst.add(total), &mut produce,
            r.src.add(r.next), &mut consume, null());
        if failed(status) { r.error = status; return status; }
        r.next += consume;
        r.decoded = r.decoded.wrapping_add(produce as u64);
        total += produce;
        r.track(status, provided, consume);
    }
    total
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_seek(p: *mut LZ4_readFile_t, offset: i64, origin: c_int) -> usize {
    if p.is_null() { return err(21); }
    let target = match origin {
        0 if offset >= 0 => offset as u64,
        1 => match (*p).decoded.checked_add_signed(offset) {
            Some(x) => x, None => return err(4),
        },
        _ => return err(4),
    };
    let point = (*p).find_point(target);
    if target < (*p).decoded
        || ((*p).seekable != 0 && point.is_some_and(|pt| pt.decoded > (*p).decoded))
    {
        let r = (*p).restart(point);
        if failed(r) { return r; }
    }
    if (*p).decoded < target && (*p).skip.is_null() {
        (*p).skip = (*p).mem.alloc(K64);
        if (*p).skip.is_null() { return err(9); }
    }
    while (*p).decoded < target {
        let n = (target - (*p).decoded).min(K64 as u64) as usize;
        let r = LZ4F_read(p, (*p).skip, n);
        if failed(r) { return r; }
        if r == 0 { return err(4); }
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_tell(p: *const LZ4_readFile_t) -> u64 {
    p.as_ref().map_or(0, |r| r.decoded)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_readClose(p: *mut LZ4_readFile_t) -> usize {
    if p.is_null() { return err(21); }
    LZ4_readFile_t::release(p);
    0
}

#[repr(C)]
pub struct LZ4_writeFile_t {
    cctx: *mut LZ4F_cctx,
    fp: *mut FILE,
    dst: *mut u8,
    max_write: usize,
    capacity: usize,
    error: usize,
    mem: LZ4F_CustomMem,
}

impl LZ4_writeFile_t {
    unsafe fn release(p: *mut Self) {
        let w = &*p;
        let m = w.mem;
        LZ4F_freeCompressionContext(w.cctx);
        m.release(w.dst);
        m.release(p);
    }
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_writeOpen_advanced(
    out: *mut *mut LZ4_writeFile_t, fp: *mut FILE, prefs: *const LZ4F_preferences_t, m: LZ4F_CustomMem,
) -> usize {
    if out.is_null() { return err(21); }
    *out = null_mut();
    if fp.is_null() { return err(21); }
    let bs = LZ4F_getBlockSize(prefs.as_ref().map_or(0, |p| p.frameInfo.blockSizeID));
    if failed(bs) { return err(2); }
    let c = LZ4F_createCompressionContext_advanced(m, VERSION);
    if c.is_null() { return err(9); }
    let p = m.alloc(size_of::<LZ4_writeFile_t>()).cast::<LZ4_writeFile_t>();
    if p.is_null() { LZ4F_freeCompressionContext(c); return err(9); }
    let capacity = LZ4F_compressBound(bs, prefs);
    p.write(LZ4_writeFile_t {
        cctx: c, fp, dst: m.alloc(capacity), max_write: bs, capacity, error: 0, mem: m,
    });
    if (*p).dst.is_null() { LZ4_writeFile_t::release(p); return err(9); }
    let mut header = [0u8; 19];
    let h = LZ4F_compressBegin(c, header.as_mut_ptr(), header.len(), prefs);
    if failed(h) { LZ4_writeFile_t::release(p); return h; }
    if fwrite(header.as_ptr(), 1, h, fp) != h { LZ4_writeFile_t::release(p); return err(22); }
    *out = p;
    0
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_writeOpen(
    out: *mut *mut LZ4_writeFile_t, fp: *mut FILE, prefs: *const LZ4F_preferences_t,
) -> usize { LZ4F_writeOpen_advanced(out, fp, prefs, DEFAULT_MEM) }

#[no_mangle]
pub unsafe extern "C" fn LZ4F_write(p: *mut LZ4_writeFile_t, src: *const u8, n: usize) -> usize {
    if p.is_null() || src.is_null() { return err(21); }
    if failed(n) { return err(4); }
    let w = &mut *p;
    if failed(w.error) { return w.error; }
    let mut pos = 0;
    while pos < n {
        let take = (n - pos).min(w.max_write);
        let r = LZ4F_compressUpdate(w.cctx, w.dst, w.capacity, src.add(pos), take, null());
        if failed(r) { w.error = r; return r; }
        if r != 0 && fwrite(w.dst, 1, r, w.fp) != r { w.error = err(22); return w.error; }
        pos += take;
    }
    n
}

#[no_mangle]
pub unsafe extern "C" fn LZ4F_writeClose(p: *mut LZ4_writeFile_t) -> usize {
    if p.is_null() { return err(21); }
    let w = &*p;
    let mut ret = w.error;
    if ret == 0 {
        loop {
            let n = LZ4F_compressEnd(w.cctx, w.dst, w.capacity, null());
            if failed(n) { ret = n; break; }
            if fwrite(w.dst, 1, n, w.fp) != n { ret = err(22); break; }
            if n < w.capacity { break; }
        }
    }
    LZ4_writeFile_t::release(p);
    ret
}
