#![crate_type = "cdylib"]
#![allow(non_snake_case, non_camel_case_types)]

use std::arch::x86_64::{
    __m128i, _mm_cmpeq_epi8, _mm_loadu_si128, _mm_movemask_epi8, _mm_prefetch,
    _mm_set1_epi8, _mm_storeu_si128, _MM_HINT_T0,
};
use std::ffi::{c_int, c_void};
use std::mem::{offset_of, size_of};
use std::ptr::{addr_of_mut, read_unaligned, write_unaligned};

#[repr(C)]
pub struct ZSTD_window_t {
    pub nextSrc: *const u8,
    pub base: *const u8,
    pub dictBase: *const u8,
    pub dictLimit: u32,
    pub lowLimit: u32,
    pub nbOverflowCorrections: u32,
}

#[repr(C)]
pub struct ZSTD_compressionParameters {
    pub windowLog: u32,
    pub chainLog: u32,
    pub hashLog: u32,
    pub searchLog: u32,
    pub minMatch: u32,
    pub targetLength: u32,
    pub strategy: c_int,
}

#[repr(C)]
pub struct ZSTD_match_t {
    pub off: u32,
    pub len: u32,
}

#[repr(C)]
pub struct ZSTD_optimal_t {
    pub price: c_int,
    pub off: u32,
    pub mlen: u32,
    pub litlen: u32,
    pub rep: [u32; 3],
}

#[repr(C)]
pub struct ZSTD_entropyCTables_t {
    _opaque: [u64; 0],
}

#[repr(C)]
pub struct optState_t {
    pub litFreq: *mut u32,
    pub litLengthFreq: *mut u32,
    pub matchLengthFreq: *mut u32,
    pub offCodeFreq: *mut u32,
    pub matchTable: *mut ZSTD_match_t,
    pub priceTable: *mut ZSTD_optimal_t,
    pub litSum: u32,
    pub litLengthSum: u32,
    pub matchLengthSum: u32,
    pub offCodeSum: u32,
    pub litSumBasePrice: u32,
    pub litLengthSumBasePrice: u32,
    pub matchLengthSumBasePrice: u32,
    pub offCodeSumBasePrice: u32,
    pub priceType: c_int,
    pub symbolCosts: *const ZSTD_entropyCTables_t,
    pub literalCompressionMode: c_int,
}

#[repr(C)]
pub struct rawSeq {
    pub offset: u32,
    pub litLength: u32,
    pub matchLength: u32,
}

#[repr(C)]
pub struct RawSeqStore_t {
    pub seq: *mut rawSeq,
    pub pos: usize,
    pub posInSequence: usize,
    pub size: usize,
    pub capacity: usize,
}

#[repr(C)]
pub struct ZSTD_MatchState_t {
    pub window: ZSTD_window_t,
    pub loadedDictEnd: u32,
    pub nextToUpdate: u32,
    pub hashLog3: u32,
    pub rowHashLog: u32,
    pub tagTable: *mut u8,
    pub hashCache: [u32; 8],
    pub hashSalt: u64,
    pub hashSaltEntropy: u32,
    pub hashTable: *mut u32,
    pub hashTable3: *mut u32,
    pub chainTable: *mut u32,
    pub forceNonContiguous: c_int,
    pub dedicatedDictSearch: c_int,
    pub opt: optState_t,
    pub dictMatchState: *const ZSTD_MatchState_t,
    pub cParams: ZSTD_compressionParameters,
    pub ldmSeqStore: *const RawSeqStore_t,
    pub prefetchCDictTables: c_int,
    pub lazySkipping: c_int,
}

#[repr(C)]
pub struct SeqDef {
    pub offBase: u32,
    pub litLength: u16,
    pub mlBase: u16,
}

#[repr(C)]
pub struct SeqStore_t {
    pub sequencesStart: *mut SeqDef,
    pub sequences: *mut SeqDef,
    pub litStart: *mut u8,
    pub lit: *mut u8,
    pub llCode: *mut u8,
    pub mlCode: *mut u8,
    pub ofCode: *mut u8,
    pub maxNbSeq: usize,
    pub maxNbLit: usize,
    pub longLengthType: c_int,
    pub longLengthPos: u32,
}

const _: () = {
    assert!(size_of::<ZSTD_window_t>() == 40);
    assert!(size_of::<optState_t>() == 104);
    assert!(offset_of!(ZSTD_MatchState_t, opt) == 144);
    assert!(offset_of!(ZSTD_MatchState_t, cParams) == 256);
    assert!(size_of::<ZSTD_MatchState_t>() == 304);
    assert!(size_of::<SeqDef>() == 8);
    assert!(size_of::<SeqStore_t>() == 80);
};

const NONE: u8 = 0;
const EXT: u8 = 1;
const DMS: u8 = 2;
const DDS: u8 = 3;
const CHAIN: u8 = 0;
const TREE: u8 = 1;
const ROW: u8 = 2;
const HASH_CACHE: u32 = 8;
const INITIAL_OFFBASE: usize = 999_999_999;

#[inline(always)]
fn distance(a: *const u8, b: *const u8) -> isize {
    (a as usize).wrapping_sub(b as usize) as isize
}

#[inline(always)]
fn index(p: *const u8, base: *const u8) -> u32 {
    distance(p, base) as u32
}

#[inline(always)]
fn at(base: *const u8, idx: u32) -> *const u8 {
    base.wrapping_add(idx as usize)
}

#[inline(always)]
unsafe fn read32(p: *const u8) -> u32 {
    read_unaligned(p.cast::<u32>())
}

#[inline(always)]
unsafe fn read64(p: *const u8) -> u64 {
    read_unaligned(p.cast::<u64>())
}

#[inline(always)]
unsafe fn hash(p: *const u8, bits: u32, mls: u32, salt: u64) -> usize {
    let (shift, prime) = match mls {
        5 => (24, 889_523_592_379),
        6 => (16, 227_718_039_650_203),
        7 => (8, 58_295_818_150_454_627),
        8 => (0, 0xCF1B_BCDC_B7A5_6463),
        _ => {
            return ((read32(p).wrapping_mul(2_654_435_761) ^ salt as u32)
                >> (32 - bits)) as usize;
        }
    };
    ((((read64(p) << shift).wrapping_mul(prime)) ^ salt) >> (64 - bits)) as usize
}

#[inline(always)]
fn highbit(value: u32) -> i32 {
    31 - value.leading_zeros() as i32
}

#[inline(always)]
fn gain(len: usize, scale: i32, off: usize, bias: i32) -> i32 {
    len as i32 * scale - highbit(off as u32) + bias
}

#[inline(always)]
fn offbase(curr: u32, idx: u32) -> usize {
    curr.wrapping_sub(idx).wrapping_add(3) as usize
}

#[inline(always)]
fn match_low(ms: &ZSTD_MatchState_t, curr: u32, low: u32, keep_dict: bool) -> u32 {
    let max_dist = 1u32 << ms.cParams.windowLog;
    if (!keep_dict || ms.loadedDictEnd == 0) && curr.wrapping_sub(low) > max_dist {
        curr.wrapping_sub(max_dist)
    } else {
        low
    }
}

#[inline(always)]
unsafe fn prefetch<T>(p: *const T) {
    _mm_prefetch::<_MM_HINT_T0>(p.cast::<i8>());
}

#[inline]
unsafe fn count(mut p: *const u8, mut m: *const u8, end: *const u8) -> usize {
    let start = p;
    while distance(end, p) >= 8 {
        let diff = read64(p) ^ read64(m);
        if diff != 0 {
            return distance(p, start) as usize + (diff.trailing_zeros() as usize >> 3);
        }
        p = p.add(8);
        m = m.add(8);
    }
    if distance(end, p) >= 4 && read32(p) == read32(m) {
        p = p.add(4);
        m = m.add(4);
    }
    if distance(end, p) >= 2
        && read_unaligned(p.cast::<u16>()) == read_unaligned(m.cast::<u16>())
    {
        p = p.add(2);
        m = m.add(2);
    }
    if distance(end, p) > 0 && *p == *m {
        p = p.add(1);
    }
    distance(p, start) as usize
}

#[inline]
unsafe fn count_two(
    p: *const u8,
    m: *const u8,
    end: *const u8,
    m_end: *const u8,
    prefix: *const u8,
) -> usize {
    let remaining = distance(m_end, m);
    let limit = p.wrapping_offset(remaining.min(distance(end, p)));
    let len = count(p, m, limit);
    if m.wrapping_add(len) == m_end {
        len + count(p.add(len), prefix, end)
    } else {
        len
    }
}

#[inline(always)]
unsafe fn copy16(dst: *mut u8, src: *const u8) {
    _mm_storeu_si128(dst.cast::<__m128i>(), _mm_loadu_si128(src.cast::<__m128i>()));
}

#[inline]
unsafe fn wildcopy(mut dst: *mut u8, mut src: *const u8, len: usize) {
    copy16(dst, src);
    if len <= 16 {
        return;
    }
    let mut copied = 16;
    dst = dst.add(16);
    src = src.add(16);
    loop {
        copy16(dst, src);
        copy16(dst.add(16), src.add(16));
        copied += 32;
        if copied >= len {
            break;
        }
        dst = dst.add(32);
        src = src.add(32);
    }
}

#[inline]
unsafe fn store_seq(
    ss: *mut SeqStore_t,
    lit: *const u8,
    lit_len: usize,
    limit: *const u8,
    off: u32,
    match_len: usize,
) {
    let mut dst = (*ss).lit;
    let lit_end = lit.add(lit_len);
    let wild_limit = limit.wrapping_sub(32);
    if distance(wild_limit, lit_end) >= 0 {
        copy16(dst, lit);
        if lit_len > 16 {
            wildcopy(dst.add(16), lit.add(16), lit_len - 16);
        }
    } else {
        let mut src = lit;
        if distance(wild_limit, src) >= 0 {
            let n = distance(wild_limit, src) as usize;
            wildcopy(dst, src, n);
            dst = dst.add(n);
            src = src.add(n);
        }
        while src != lit_end {
            *dst = *src;
            dst = dst.add(1);
            src = src.add(1);
        }
    }
    (*ss).lit = (*ss).lit.add(lit_len);

    let seq = (*ss).sequences;
    let ml_base = match_len - 3;
    if lit_len > 0xffff || ml_base > 0xffff {
        (*ss).longLengthType = if ml_base > 0xffff { 2 } else { 1 };
        (*ss).longLengthPos = seq.offset_from((*ss).sequencesStart) as u32;
    }
    seq.write(SeqDef {
        offBase: off,
        litLength: lit_len as u16,
        mlBase: ml_base as u16,
    });
    (*ss).sequences = seq.add(1);
}

#[inline]
unsafe fn insert_chain(
    ms: &mut ZSTD_MatchState_t,
    ip: *const u8,
    mls: u32,
    skipping: bool,
) -> u32 {
    let base = ms.window.base;
    let target = index(ip, base);
    let mask = (1u32 << ms.cParams.chainLog) - 1;
    let hash_log = ms.cParams.hashLog;
    let mut idx = ms.nextToUpdate;
    while idx < target {
        let head = ms.hashTable.add(hash(at(base, idx), hash_log, mls, 0));
        *ms.chainTable.add((idx & mask) as usize) = *head;
        *head = idx;
        idx += 1;
        if skipping {
            break;
        }
    }
    ms.nextToUpdate = target;
    *ms.hashTable.add(hash(ip, hash_log, mls, 0))
}

/// # Safety
/// `ms` and `ip` must satisfy the upstream match-state and input-buffer contract.
#[no_mangle]
pub unsafe extern "C" fn ZSTD_insertAndFindFirstIndex(
    ms: *mut ZSTD_MatchState_t,
    ip: *const u8,
) -> u32 {
    let mls = (*ms).cParams.minMatch;
    insert_chain(&mut *ms, ip, mls, false)
}

/// # Safety
/// `ms` must hold initialized dedicated-dictionary tables and a dictionary
/// readable through the hash lookahead at each index before `ip`.
#[no_mangle]
pub unsafe extern "C" fn ZSTD_dedicatedDictSearch_lazy_loadDictionary(
    ms: *mut ZSTD_MatchState_t,
    ip: *const u8,
) {
    let ms = &mut *ms;
    let base = ms.window.base;
    let target = index(ip, base);
    let table = ms.hashTable;
    let chain = ms.chainTable;
    let first = ms.nextToUpdate;
    let chain_size = 1u32 << ms.cParams.chainLog;
    let min_chain = if chain_size < target.wrapping_sub(first) {
        target - chain_size
    } else {
        first
    };
    let chain_limit = (1u32 << ms.cParams.searchLog).wrapping_sub(3).min(255);
    let hash_log = ms.cParams.hashLog - 2;
    let buckets = 1usize << hash_log;
    let tmp_chain = table.add(buckets);
    let tmp_size = (3 * buckets) as u32;
    let tmp_min = if tmp_size < target { target - tmp_size } else { first };
    let mls = ms.cParams.minMatch;

    for idx in first..target {
        let head = table.add(hash(at(base, idx), hash_log, mls, 0));
        if idx >= tmp_min {
            *tmp_chain.add((idx - tmp_min) as usize) = *head;
        }
        *head = idx;
    }

    let mut chain_pos = 0u32;
    for bucket in 0..buckets {
        let head = table.add(bucket);
        let mut idx = *head;
        let mut count = 0;
        let mut beyond_min = 0;
        while idx >= tmp_min && count < 3 {
            if idx < min_chain {
                beyond_min += 1;
            }
            idx = *tmp_chain.add((idx - tmp_min) as usize);
            count += 1;
        }
        if count == 3 {
            count = 0;
            while count < chain_limit {
                if idx < min_chain {
                    if idx == 0 {
                        break;
                    }
                    beyond_min += 1;
                    if beyond_min > 3 {
                        break;
                    }
                }
                *chain.add(chain_pos as usize) = idx;
                chain_pos += 1;
                count += 1;
                if idx < tmp_min {
                    break;
                }
                idx = *tmp_chain.add((idx - tmp_min) as usize);
            }
        } else {
            count = 0;
        }
        *head = if count == 0 { 0 } else { ((chain_pos - count) << 8) + count };
    }

    for bucket in (0..buckets).rev() {
        let packed = *table.add(bucket);
        let row = table.add(bucket << 2);
        row.write(0);
        row.add(1).write(0);
        row.add(2).write(0);
        row.add(3).write(packed);
    }
    for idx in first..target {
        let row = table.add(hash(at(base, idx), hash_log, mls, 0) << 2);
        *row.add(2) = *row.add(1);
        *row.add(1) = *row;
        *row = idx;
    }
    ms.nextToUpdate = target;
}

#[derive(Clone, Copy)]
struct Attached {
    base: *const u8,
    end: *const u8,
    low: u32,
    high: u32,
    delta: u32,
}

impl Attached {
    #[inline(always)]
    fn new(ms: &ZSTD_MatchState_t, prefix_idx: u32) -> Self {
        let w = &ms.window;
        let high = index(w.nextSrc, w.base);
        Self {
            base: w.base,
            end: w.nextSrc,
            low: w.dictLimit,
            high,
            delta: prefix_idx.wrapping_sub(high),
        }
    }

    #[inline(always)]
    unsafe fn length(
        self,
        idx: u32,
        ip: *const u8,
        end: *const u8,
        prefix: *const u8,
    ) -> usize {
        let m = at(self.base, idx);
        if read32(m) == read32(ip) {
            4 + count_two(ip.add(4), m.add(4), end, self.end, prefix)
        } else {
            0
        }
    }
}

#[inline]
unsafe fn dds_search(
    ms: &ZSTD_MatchState_t,
    bucket: *const u32,
    attempts: u32,
    ip: *const u8,
    end: *const u8,
    prefix: *const u8,
    curr: u32,
    prefix_idx: u32,
    off: &mut usize,
    mut best: usize,
) -> usize {
    let dict = Attached::new(ms, prefix_idx);
    for i in 0..3 {
        prefetch(at(dict.base, *bucket.add(i)));
    }
    let packed = *bucket.add(3);
    let chain = ms.chainTable.add((packed >> 8) as usize);
    prefetch(chain);
    let cache_attempts = attempts.min(3);
    for i in 0..cache_attempts {
        let idx = *bucket.add(i as usize);
        if idx == 0 {
            return best;
        }
        let len = dict.length(idx, ip, end, prefix);
        if len > best {
            best = len;
            *off = offbase(curr, idx.wrapping_add(dict.delta));
            if ip.add(len) == end {
                return best;
            }
        }
    }
    let n = (attempts - cache_attempts).min(packed & 255) as usize;
    for i in 0..n {
        prefetch(at(dict.base, *chain.add(i)));
    }
    for i in 0..n {
        let idx = *chain.add(i);
        let len = dict.length(idx, ip, end, prefix);
        if len > best {
            best = len;
            *off = offbase(curr, idx.wrapping_add(dict.delta));
            if ip.add(len) == end {
                break;
            }
        }
    }
    best
}

#[inline(always)]
unsafe fn local_length<const MODE: u8>(
    ms: &ZSTD_MatchState_t,
    idx: u32,
    ip: *const u8,
    end: *const u8,
    best: usize,
) -> usize {
    let w = &ms.window;
    if MODE != EXT || idx >= w.dictLimit {
        let m = at(w.base, idx);
        if read32(m.add(best - 3)) == read32(ip.add(best - 3)) {
            count(ip, m, end)
        } else {
            0
        }
    } else {
        let m = at(w.dictBase, idx);
        if read32(m) == read32(ip) {
            4 + count_two(
                ip.add(4),
                m.add(4),
                end,
                at(w.dictBase, w.dictLimit),
                at(w.base, w.dictLimit),
            )
        } else {
            0
        }
    }
}

#[inline]
unsafe fn chain_search<const MODE: u8>(
    ms: &mut ZSTD_MatchState_t,
    ip: *const u8,
    end: *const u8,
    off: &mut usize,
    mls: u32,
) -> usize {
    let curr = index(ip, ms.window.base);
    let low = match_low(ms, curr, ms.window.lowLimit, true);
    let chain_size = 1u32 << ms.cParams.chainLog;
    let min_chain = curr.saturating_sub(chain_size);
    let mut attempts = 1u32 << ms.cParams.searchLog;
    let mut best = 3;
    let dms = ms.dictMatchState;
    let mut bucket = std::ptr::null();
    if MODE == DDS {
        bucket = (*dms).hashTable.add(hash(ip, (*dms).cParams.hashLog - 2, mls, 0) << 2);
        prefetch(bucket);
    }

    let mut idx = insert_chain(ms, ip, mls, ms.lazySkipping != 0);
    while idx >= low && attempts != 0 {
        let len = local_length::<MODE>(ms, idx, ip, end, best);
        if len > best {
            best = len;
            *off = offbase(curr, idx);
            if ip.add(len) == end {
                break;
            }
        }
        if idx <= min_chain {
            break;
        }
        idx = *ms.chainTable.add((idx & (chain_size - 1)) as usize);
        attempts -= 1;
    }

    if MODE == DDS || MODE == DMS {
        let dms = &*dms;
        let prefix_idx = ms.window.dictLimit;
        let prefix = at(ms.window.base, prefix_idx);
        if MODE == DDS {
            return dds_search(dms, bucket, attempts, ip, end, prefix, curr, prefix_idx, off, best);
        }

        let dict = Attached::new(dms, prefix_idx);
        let size = 1u32 << dms.cParams.chainLog;
        let min_chain = dict.high.saturating_sub(size);
        idx = *dms.hashTable.add(hash(ip, dms.cParams.hashLog, mls, 0));
        while idx >= dict.low && attempts != 0 {
            let len = dict.length(idx, ip, end, prefix);
            if len > best {
                best = len;
                *off = offbase(curr, idx.wrapping_add(dict.delta));
                if ip.add(len) == end {
                    break;
                }
            }
            if idx <= min_chain {
                break;
            }
            idx = *dms.chainTable.add((idx & (size - 1)) as usize);
            attempts -= 1;
        }
    }
    best
}

#[inline(always)]
fn row_log(ms: &ZSTD_MatchState_t) -> u32 {
    ms.cParams.searchLog.clamp(4, 6)
}

#[inline(always)]
fn relative_row(h: u32, log: u32) -> usize {
    ((h >> 8) as usize) << log
}

#[inline(always)]
unsafe fn row_prefetch(table: *const u32, tags: *const u8, row: usize, log: u32) {
    prefetch(table.wrapping_add(row));
    if log >= 5 {
        prefetch(table.wrapping_add(row + 16));
    }
    prefetch(tags.wrapping_add(row));
    if log == 6 {
        prefetch(tags.wrapping_add(row + 32));
    }
}

#[inline(always)]
unsafe fn row_hash(ms: &ZSTD_MatchState_t, ip: *const u8, mls: u32) -> u32 {
    hash(ip, ms.rowHashLog + 8, mls, ms.hashSalt) as u32
}

#[inline]
unsafe fn fill_cache(ms: &mut ZSTD_MatchState_t, idx: u32, limit: *const u8, mls: u32, log: u32) {
    let p = at(ms.window.base, idx);
    let n = if distance(limit, p) < 0 {
        0
    } else {
        HASH_CACHE.min(distance(limit, p) as u32 + 1)
    };
    for i in idx..idx + n {
        let h = row_hash(ms, at(ms.window.base, i), mls);
        row_prefetch(ms.hashTable, ms.tagTable, relative_row(h, log), log);
        ms.hashCache[(i & (HASH_CACHE - 1)) as usize] = h;
    }
}

#[inline(always)]
unsafe fn next_cached(ms: &mut ZSTD_MatchState_t, idx: u32, mls: u32, log: u32) -> u32 {
    let new = row_hash(ms, at(ms.window.base, idx + HASH_CACHE), mls);
    row_prefetch(ms.hashTable, ms.tagTable, relative_row(new, log), log);
    let slot = &mut ms.hashCache[(idx & (HASH_CACHE - 1)) as usize];
    std::mem::replace(slot, new)
}

#[inline(always)]
unsafe fn row_insert(row: *mut u32, tags: *mut u8, mask: u32, h: u32, idx: u32) {
    let mut pos = u32::from(*tags).wrapping_sub(1) & mask;
    if pos == 0 {
        pos = mask;
    }
    *tags = pos as u8;
    *tags.add(pos as usize) = h as u8;
    *row.add(pos as usize) = idx;
}

#[inline]
unsafe fn update_rows<const CACHED: bool>(
    ms: &mut ZSTD_MatchState_t,
    start: u32,
    end: u32,
    mls: u32,
    log: u32,
) {
    let mask = (1u32 << log) - 1;
    for idx in start..end {
        let h = if CACHED {
            next_cached(ms, idx, mls, log)
        } else {
            row_hash(ms, at(ms.window.base, idx), mls)
        };
        let rel = relative_row(h, log);
        row_insert(ms.hashTable.add(rel), ms.tagTable.add(rel), mask, h, idx);
    }
}

#[inline]
unsafe fn update_row_to<const CACHED: bool>(
    ms: &mut ZSTD_MatchState_t,
    ip: *const u8,
    mls: u32,
    log: u32,
) {
    let mut idx = ms.nextToUpdate;
    let target = index(ip, ms.window.base);
    if CACHED && target.wrapping_sub(idx) > 384 {
        update_rows::<true>(ms, idx, idx + 96, mls, log);
        idx = target - 32;
        fill_cache(ms, idx, ip.wrapping_add(1), mls, log);
    }
    update_rows::<CACHED>(ms, idx, target, mls, log);
    ms.nextToUpdate = target;
}

/// # Safety
/// `ms` must hold initialized row tables and a valid prefix through the
/// hash lookahead for all positions updated before `ip`.
#[no_mangle]
pub unsafe extern "C" fn ZSTD_row_update(ms: *mut ZSTD_MatchState_t, ip: *const u8) {
    let ms = &mut *ms;
    let log = row_log(ms);
    let mls = ms.cParams.minMatch.min(6);
    update_row_to::<false>(ms, ip, mls, log);
}

#[inline(always)]
unsafe fn tag_mask(src: *const u8, tag: u8, head: u32, log: u32) -> u64 {
    let needle = _mm_set1_epi8(tag as i8);
    let mut bits = 0u64;
    for i in 0..(1usize << (log - 4)) {
        let chunk = _mm_loadu_si128(src.add(i * 16).cast::<__m128i>());
        let equal = _mm_cmpeq_epi8(chunk, needle);
        bits |= (_mm_movemask_epi8(equal) as u64) << (i * 16);
    }
    match log {
        4 => (bits as u16).rotate_right(head) as u64,
        5 => (bits as u32).rotate_right(head) as u64,
        _ => bits.rotate_right(head),
    }
}

#[inline]
unsafe fn row_candidates<const SPLIT: bool>(
    row: *const u32,
    tags: *const u8,
    h: u32,
    log: u32,
    base: *const u8,
    dict_base: *const u8,
    dict_limit: u32,
    low: u32,
    attempts: &mut u32,
    buf: &mut [u32; 64],
) -> usize {
    let mask = (1u32 << log) - 1;
    let head = u32::from(*tags) & mask;
    let mut matches = tag_mask(tags, h as u8, head, log);
    let mut n = 0;
    while matches != 0 && *attempts != 0 {
        let pos = (head + matches.trailing_zeros()) & mask;
        matches &= matches - 1;
        if pos == 0 {
            continue;
        }
        let idx = *row.add(pos as usize);
        if idx < low {
            break;
        }
        let m_base = if SPLIT && idx < dict_limit { dict_base } else { base };
        prefetch(at(m_base, idx));
        buf[n] = idx;
        n += 1;
        *attempts -= 1;
    }
    n
}

#[inline]
unsafe fn row_search<const MODE: u8>(
    ms: &mut ZSTD_MatchState_t,
    ip: *const u8,
    end: *const u8,
    off: &mut usize,
    mls: u32,
    log: u32,
) -> usize {
    let base = ms.window.base;
    let prefix_idx = ms.window.dictLimit;
    let prefix = at(base, prefix_idx);
    let curr = index(ip, base);
    let low = match_low(ms, curr, ms.window.lowLimit, true);
    let mut attempts = 1u32 << ms.cParams.searchLog.min(log);
    let mut extra = 0;
    let mut bucket = std::ptr::null();
    let mut dict_hash = 0;
    let mut dict_row = 0;
    let dms = ms.dictMatchState;
    if MODE == DDS {
        bucket = (*dms).hashTable.add(hash(ip, (*dms).cParams.hashLog - 2, mls, 0) << 2);
        prefetch(bucket);
        if ms.cParams.searchLog > log {
            extra = 1u32 << (ms.cParams.searchLog - log);
        }
    } else if MODE == DMS {
        dict_hash = hash(ip, (*dms).rowHashLog + 8, mls, 0) as u32;
        dict_row = relative_row(dict_hash, log);
        row_prefetch((*dms).hashTable, (*dms).tagTable, dict_row, log);
    }

    let h = if ms.lazySkipping == 0 {
        update_row_to::<true>(ms, ip, mls, log);
        next_cached(ms, curr, mls, log)
    } else {
        ms.nextToUpdate = curr;
        row_hash(ms, ip, mls)
    };
    ms.hashSaltEntropy = ms.hashSaltEntropy.wrapping_add(h);
    let rel = relative_row(h, log);
    let row = ms.hashTable.add(rel);
    let tags = ms.tagTable.add(rel);
    let mut buf = [0; 64];
    let n = if MODE == EXT {
        row_candidates::<true>(
            row, tags, h, log, base, ms.window.dictBase, prefix_idx, low, &mut attempts, &mut buf,
        )
    } else {
        row_candidates::<false>(
            row, tags, h, log, base, ms.window.dictBase, prefix_idx, low, &mut attempts, &mut buf,
        )
    };
    row_insert(row, tags, (1u32 << log) - 1, h, ms.nextToUpdate);
    ms.nextToUpdate += 1;

    let mut best = 3;
    for &idx in &buf[..n] {
        let len = local_length::<MODE>(ms, idx, ip, end, best);
        if len > best {
            best = len;
            *off = offbase(curr, idx);
            if ip.add(len) == end {
                break;
            }
        }
    }

    if MODE == DDS {
        best = dds_search(
            &*dms, bucket, attempts + extra, ip, end, prefix, curr, prefix_idx, off, best,
        );
    } else if MODE == DMS {
        let dms = &*dms;
        let dict = Attached::new(dms, prefix_idx);
        let n = row_candidates::<false>(
            dms.hashTable.add(dict_row),
            dms.tagTable.add(dict_row),
            dict_hash,
            log,
            dict.base,
            dict.base,
            0,
            dict.low,
            &mut attempts,
            &mut buf,
        );
        for &idx in &buf[..n] {
            let len = dict.length(idx, ip, end, prefix);
            if len > best {
                best = len;
                *off = offbase(curr, idx.wrapping_add(dict.delta));
                if ip.add(len) == end {
                    break;
                }
            }
        }
    }
    best
}

#[inline(always)]
unsafe fn tree_node(table: *mut u32, mask: u32, idx: u32) -> *mut u32 {
    table.add(2 * (idx & mask) as usize)
}

#[inline]
unsafe fn tree_length<const MODE: u8>(
    w: &ZSTD_window_t,
    ip: *const u8,
    end: *const u8,
    idx: u32,
    common: usize,
    input_in_dict: bool,
) -> (usize, *const u8) {
    let in_dict = MODE == EXT && idx as usize + common < w.dictLimit as usize;
    let mut m = at(if in_dict { w.dictBase } else { w.base }, idx);
    let len = if in_dict && !input_in_dict {
        let len = common + count_two(
            ip.add(common),
            m.add(common),
            end,
            at(w.dictBase, w.dictLimit),
            at(w.base, w.dictLimit),
        );
        if idx as usize + len >= w.dictLimit as usize {
            m = at(w.base, idx);
        }
        len
    } else {
        common + count(ip.add(common), m.add(common), end)
    };
    (len, m)
}

#[inline]
unsafe fn sort_tree_node<const MODE: u8>(
    ms: &ZSTD_MatchState_t,
    curr: u32,
    input_end: *const u8,
    mask: u32,
    mut attempts: u32,
    tree_low: u32,
) {
    let w = &ms.window;
    let in_dict = curr < w.dictLimit;
    let ip = at(if in_dict { w.dictBase } else { w.base }, curr);
    let end = if in_dict { at(w.dictBase, w.dictLimit) } else { input_end };
    let low = match_low(ms, curr, w.lowLimit, false);
    let mut smaller = tree_node(ms.chainTable, mask, curr);
    let mut larger = smaller.add(1);
    let mut idx = *smaller;
    let mut common_smaller = 0;
    let mut common_larger = 0;
    let mut dummy = 0u32;

    while attempts != 0 && idx > low {
        let node = tree_node(ms.chainTable, mask, idx);
        let (len, m) = tree_length::<MODE>(w, ip, end, idx, common_smaller.min(common_larger), in_dict);
        if ip.add(len) == end {
            break;
        }
        if *m.wrapping_add(len) < *ip.add(len) {
            *smaller = idx;
            common_smaller = len;
            if idx <= tree_low {
                smaller = addr_of_mut!(dummy);
                break;
            }
            smaller = node.add(1);
            idx = *smaller;
        } else {
            *larger = idx;
            common_larger = len;
            if idx <= tree_low {
                larger = addr_of_mut!(dummy);
                break;
            }
            larger = node;
            idx = *larger;
        }
        attempts -= 1;
    }
    *larger = 0;
    *smaller = 0;
}

#[inline]
unsafe fn tree_dict_search(
    ms: &ZSTD_MatchState_t,
    ip: *const u8,
    end: *const u8,
    mls: u32,
    mut attempts: u32,
    off: &mut usize,
    mut best: usize,
) -> usize {
    let dms = &*ms.dictMatchState;
    let dict = Attached::new(dms, ms.window.lowLimit);
    let dict_low = dms.window.lowLimit;
    let mask = (1u32 << (dms.cParams.chainLog - 1)) - 1;
    let tree_low = dict.high.saturating_sub(mask).max(dict_low);
    let base = ms.window.base;
    let curr = index(ip, base);
    let prefix = at(base, ms.window.dictLimit);
    let mut idx = *dms.hashTable.add(hash(ip, dms.cParams.hashLog, mls, 0));
    let mut common_smaller = 0;
    let mut common_larger = 0;

    while attempts != 0 && idx > dict_low {
        let node = tree_node(dms.chainTable, mask, idx);
        let common = common_smaller.min(common_larger);
        let mut m = at(dict.base, idx);
        let len = common + count_two(ip.add(common), m.add(common), end, dict.end, prefix);
        let mapped = idx.wrapping_add(dict.delta);
        if idx as usize + len >= dict.high as usize {
            // The virtual dictionary index can be negative relative to base.
            m = base.wrapping_offset(idx as isize + dict.delta as i32 as isize);
        }
        if len > best {
            let cost = highbit(curr.wrapping_sub(mapped).wrapping_add(1))
                - highbit((*off as u32).wrapping_add(1));
            if 4 * (len - best) as i32 > cost {
                best = len;
                *off = offbase(curr, mapped);
            }
            if ip.add(len) == end {
                break;
            }
        }
        if idx <= tree_low {
            break;
        }
        if *m.wrapping_add(len) < *ip.add(len) {
            common_smaller = len;
            idx = *node.add(1);
        } else {
            common_larger = len;
            idx = *node;
        }
        attempts -= 1;
    }
    best
}

#[inline]
unsafe fn tree_search<const MODE: u8>(
    ms: &mut ZSTD_MatchState_t,
    ip: *const u8,
    end: *const u8,
    off: &mut usize,
    mls: u32,
) -> usize {
    let base = ms.window.base;
    let curr = index(ip, base);
    if distance(ip, at(base, ms.nextToUpdate)) < 0 {
        return 0;
    }
    let mask = (1u32 << (ms.cParams.chainLog - 1)) - 1;
    let hash_log = ms.cParams.hashLog;
    for idx in ms.nextToUpdate..curr {
        let head = ms.hashTable.add(hash(at(base, idx), hash_log, mls, 0));
        let node = tree_node(ms.chainTable, mask, idx);
        *node = *head;
        *node.add(1) = 1;
        *head = idx;
    }
    ms.nextToUpdate = curr;

    let head = ms.hashTable.add(hash(ip, hash_log, mls, 0));
    let low = match_low(ms, curr, ms.window.lowLimit, true);
    let tree_low = curr.saturating_sub(mask);
    let unsort_low = tree_low.max(low);
    let mut attempts = 1u32 << ms.cParams.searchLog;
    let mut candidates = attempts;
    let mut idx = *head;
    let mut node = tree_node(ms.chainTable, mask, idx);
    let mut prev = 0;
    while idx > unsort_low && *node.add(1) == 1 && candidates > 1 {
        *node.add(1) = prev;
        prev = idx;
        idx = *node;
        node = tree_node(ms.chainTable, mask, idx);
        candidates -= 1;
    }
    if idx > unsort_low && *node.add(1) == 1 {
        *node = 0;
        *node.add(1) = 0;
    }
    while prev != 0 {
        let next = *tree_node(ms.chainTable, mask, prev).add(1);
        sort_tree_node::<MODE>(ms, prev, end, mask, candidates, unsort_low);
        prev = next;
        candidates += 1;
    }

    let mut smaller = tree_node(ms.chainTable, mask, curr);
    let mut larger = smaller.add(1);
    let mut dummy = 0u32;
    let mut common_smaller = 0;
    let mut common_larger = 0;
    let mut match_end = curr + 9;
    let mut best = 0;
    idx = *head;
    *head = curr;
    while attempts != 0 && idx > low {
        let node = tree_node(ms.chainTable, mask, idx);
        let (len, m) = tree_length::<MODE>(
            &ms.window, ip, end, idx, common_smaller.min(common_larger), false,
        );
        if len > best {
            if len > match_end.wrapping_sub(idx) as usize {
                match_end = idx.wrapping_add(len as u32);
            }
            let cost = highbit(curr.wrapping_sub(idx).wrapping_add(1)) - highbit(*off as u32);
            if 4 * (len - best) as i32 > cost {
                best = len;
                *off = offbase(curr, idx);
            }
            if ip.add(len) == end {
                if MODE == DMS {
                    attempts = 0;
                }
                break;
            }
        }
        if *m.wrapping_add(len) < *ip.add(len) {
            *smaller = idx;
            common_smaller = len;
            if idx <= tree_low {
                smaller = addr_of_mut!(dummy);
                break;
            }
            smaller = node.add(1);
            idx = *smaller;
        } else {
            *larger = idx;
            common_larger = len;
            if idx <= tree_low {
                larger = addr_of_mut!(dummy);
                break;
            }
            larger = node;
            idx = *larger;
        }
        attempts -= 1;
    }
    *larger = 0;
    *smaller = 0;

    if MODE == DMS && attempts != 0 {
        best = tree_dict_search(ms, ip, end, mls, attempts, off, best);
    }
    ms.nextToUpdate = match_end - 8;
    best
}

#[inline(always)]
unsafe fn search<const METHOD: u8, const MODE: u8>(
    ms: &mut ZSTD_MatchState_t,
    ip: *const u8,
    end: *const u8,
    mls: u32,
    log: u32,
) -> (usize, usize) {
    let mut off = INITIAL_OFFBASE;
    let len = if METHOD == ROW {
        row_search::<MODE>(ms, ip, end, &mut off, mls, log)
    } else if METHOD == TREE {
        tree_search::<MODE>(ms, ip, end, &mut off, mls)
    } else {
        chain_search::<MODE>(ms, ip, end, &mut off, mls)
    };
    (len, off)
}

#[inline(always)]
fn no_overlap(prefix_idx: u32, match_idx: u32) -> bool {
    prefix_idx.wrapping_sub(1).wrapping_sub(match_idx) >= 3
}

#[inline(always)]
unsafe fn rep_length<const MODE: u8>(
    ms: &ZSTD_MatchState_t,
    dict: Option<Attached>,
    p: *const u8,
    end: *const u8,
    offset: u32,
) -> usize {
    if MODE == NONE {
        let m = p.wrapping_sub(offset as usize);
        if offset != 0 && read32(p) == read32(m) {
            return 4 + count(p.add(4), m.add(4), end);
        }
        return 0;
    }

    let w = &ms.window;
    let curr = index(p, w.base);
    let idx = curr.wrapping_sub(offset);
    if !no_overlap(w.dictLimit, idx) {
        return 0;
    }
    if MODE == EXT && offset > curr.wrapping_sub(match_low(ms, curr, w.lowLimit, true)) {
        return 0;
    }

    let (m, m_end) = if idx >= w.dictLimit {
        (at(w.base, idx), end)
    } else if MODE == EXT {
        (at(w.dictBase, idx), at(w.dictBase, w.dictLimit))
    } else if let Some(d) = dict {
        (at(d.base, idx.wrapping_sub(d.delta)), d.end)
    } else {
        return 0;
    };
    if read32(p) == read32(m) {
        4 + count_two(p.add(4), m.add(4), end, m_end, at(w.base, w.dictLimit))
    } else {
        0
    }
}

#[inline(always)]
unsafe fn catch_up<const MODE: u8>(
    ms: &ZSTD_MatchState_t,
    dict: Option<Attached>,
    anchor: *const u8,
    mut start: *const u8,
    mut len: usize,
    offset: u32,
) -> (*const u8, usize) {
    let w = &ms.window;
    let idx = index(start, w.base).wrapping_sub(offset);
    let (mut m, floor) = if MODE == NONE || idx >= w.dictLimit {
        (start.wrapping_sub(offset as usize), at(w.base, w.dictLimit))
    } else if MODE == EXT {
        (at(w.dictBase, idx), at(w.dictBase, w.lowLimit))
    } else if let Some(d) = dict {
        (at(d.base, idx.wrapping_sub(d.delta)), at(d.base, d.low))
    } else {
        return (start, len);
    };

    while distance(start, anchor) > 0 && distance(m, floor) > 0
        && *start.sub(1) == *m.sub(1)
    {
        start = start.sub(1);
        m = m.sub(1);
        len += 1;
    }
    (start, len)
}

#[inline]
unsafe fn compress_block<const METHOD: u8, const MODE: u8, const DEPTH: u32>(
    ms: *mut ZSTD_MatchState_t,
    ss: *mut SeqStore_t,
    rep: *mut u32,
    src: *const c_void,
    size: usize,
) -> usize {
    let ms = &mut *ms;
    let src = src.cast::<u8>();
    let mut anchor = src;
    let end = src.wrapping_add(size);
    let limit = end.wrapping_sub(if METHOD == ROW { 8 + HASH_CACHE as usize } else { 8 });
    let base = ms.window.base;
    let prefix_idx = ms.window.dictLimit;
    let prefix = at(base, prefix_idx);
    let mls = ms.cParams.minMatch.clamp(4, 6);
    let log = row_log(ms);
    let dict = if MODE == DMS || MODE == DDS {
        Some(Attached::new(&*ms.dictMatchState, prefix_idx))
    } else {
        None
    };
    let dict_len = dict.map_or(0, |d| d.high.wrapping_sub(d.low));
    let advance = if MODE == EXT {
        src == prefix
    } else {
        index(src, prefix).wrapping_add(dict_len) == 0
    };
    let mut ip = src.wrapping_add(usize::from(advance));

    let mut offset1 = *rep;
    let mut offset2 = *rep.add(1);
    let mut saved1 = 0;
    let mut saved2 = 0;
    if MODE == NONE {
        let curr = index(ip, base);
        let max_rep = curr.wrapping_sub(match_low(ms, curr, prefix_idx, true));
        if offset2 > max_rep {
            saved2 = offset2;
            offset2 = 0;
        }
        if offset1 > max_rep {
            saved1 = offset1;
            offset1 = 0;
        }
    }

    ms.lazySkipping = 0;
    if METHOD == ROW {
        fill_cache(ms, ms.nextToUpdate, limit, mls, log);
    }
    while distance(limit, ip) > 0 {
        let mut start = ip.add(1);
        let mut len = rep_length::<MODE>(ms, dict, start, end, offset1);
        let mut off = 1;
        if DEPTH != 0 || len == 0 {
            let (found, candidate) = search::<METHOD, MODE>(ms, ip, end, mls, log);
            if found > len {
                len = found;
                start = ip;
                off = candidate;
            }
            if len < 4 {
                let step = (distance(ip, anchor) as usize) >> 8;
                ip = ip.wrapping_add(step + 1);
                ms.lazySkipping = c_int::from(if MODE == EXT { step > 8 } else { step + 1 > 8 });
                continue;
            }

            if DEPTH >= 1 {
                'lookahead: while distance(limit, ip) > 0 {
                    for turn in 0..DEPTH {
                        if turn != 0 && distance(limit, ip) <= 0 {
                            break;
                        }
                        ip = ip.add(1);
                        let rep_len = rep_length::<MODE>(ms, dict, ip, end, offset1);
                        let scale = if turn == 0 { 3 } else { 4 };
                        if rep_len >= 4 && rep_len as i32 * scale > gain(len, scale, off, 1) {
                            len = rep_len;
                            off = 1;
                            start = ip;
                        }
                        let (found, candidate) = search::<METHOD, MODE>(ms, ip, end, mls, log);
                        let bias = if turn == 0 { 4 } else { 7 };
                        if found >= 4 && gain(found, 4, candidate, 0) > gain(len, 4, off, bias) {
                            len = found;
                            off = candidate;
                            start = ip;
                            continue 'lookahead;
                        }
                    }
                    break;
                }
            }

            if off > 3 {
                let offset = (off - 3) as u32;
                (start, len) = catch_up::<MODE>(ms, dict, anchor, start, len, offset);
                offset2 = offset1;
                offset1 = offset;
            }
        }

        store_seq(ss, anchor, distance(start, anchor) as usize, end, off as u32, len);
        ip = start.add(len);
        anchor = ip;
        if ms.lazySkipping != 0 {
            if METHOD == ROW {
                fill_cache(ms, ms.nextToUpdate, limit, mls, log);
            }
            ms.lazySkipping = 0;
        }
        while distance(limit, ip) >= 0 {
            let len = rep_length::<MODE>(ms, dict, ip, end, offset2);
            if len == 0 {
                break;
            }
            std::mem::swap(&mut offset1, &mut offset2);
            store_seq(ss, anchor, 0, end, 1, len);
            ip = ip.add(len);
            anchor = ip;
        }
    }

    if saved1 != 0 && offset1 != 0 {
        saved2 = saved1;
    }
    *rep = if offset1 != 0 { offset1 } else { saved1 };
    *rep.add(1) = if offset2 != 0 { offset2 } else { saved2 };
    distance(end, anchor) as usize
}

macro_rules! block_exports {
    ($(($name:ident, $method:ident, $mode:ident, $depth:literal)),+ $(,)?) => {
        $(
            /// # Safety
            /// The match state, sequence store, repeat offsets, and input must
            /// satisfy the upstream block compressor's buffer and history contract.
            #[no_mangle]
            pub unsafe extern "C" fn $name(
                ms: *mut ZSTD_MatchState_t,
                seqStore: *mut SeqStore_t,
                rep: *mut u32,
                src: *const c_void,
                srcSize: usize,
            ) -> usize {
                compress_block::<$method, $mode, $depth>(ms, seqStore, rep, src, srcSize)
            }
        )+
    };
}

block_exports!(
    (ZSTD_compressBlock_greedy, CHAIN, NONE, 0),
    (ZSTD_compressBlock_greedy_row, ROW, NONE, 0),
    (ZSTD_compressBlock_greedy_extDict, CHAIN, EXT, 0),
    (ZSTD_compressBlock_greedy_extDict_row, ROW, EXT, 0),
    (ZSTD_compressBlock_greedy_dictMatchState, CHAIN, DMS, 0),
    (ZSTD_compressBlock_greedy_dictMatchState_row, ROW, DMS, 0),
    (ZSTD_compressBlock_greedy_dedicatedDictSearch, CHAIN, DDS, 0),
    (ZSTD_compressBlock_greedy_dedicatedDictSearch_row, ROW, DDS, 0),
    (ZSTD_compressBlock_lazy, CHAIN, NONE, 1),
    (ZSTD_compressBlock_lazy_row, ROW, NONE, 1),
    (ZSTD_compressBlock_lazy_extDict, CHAIN, EXT, 1),
    (ZSTD_compressBlock_lazy_extDict_row, ROW, EXT, 1),
    (ZSTD_compressBlock_lazy_dictMatchState, CHAIN, DMS, 1),
    (ZSTD_compressBlock_lazy_dictMatchState_row, ROW, DMS, 1),
    (ZSTD_compressBlock_lazy_dedicatedDictSearch, CHAIN, DDS, 1),
    (ZSTD_compressBlock_lazy_dedicatedDictSearch_row, ROW, DDS, 1),
    (ZSTD_compressBlock_lazy2, CHAIN, NONE, 2),
    (ZSTD_compressBlock_lazy2_row, ROW, NONE, 2),
    (ZSTD_compressBlock_lazy2_extDict, CHAIN, EXT, 2),
    (ZSTD_compressBlock_lazy2_extDict_row, ROW, EXT, 2),
    (ZSTD_compressBlock_lazy2_dictMatchState, CHAIN, DMS, 2),
    (ZSTD_compressBlock_lazy2_dictMatchState_row, ROW, DMS, 2),
    (ZSTD_compressBlock_lazy2_dedicatedDictSearch, CHAIN, DDS, 2),
    (ZSTD_compressBlock_lazy2_dedicatedDictSearch_row, ROW, DDS, 2),
    (ZSTD_compressBlock_btlazy2, TREE, NONE, 2),
    (ZSTD_compressBlock_btlazy2_dictMatchState, TREE, DMS, 2),
    (ZSTD_compressBlock_btlazy2_extDict, TREE, EXT, 2),
);
