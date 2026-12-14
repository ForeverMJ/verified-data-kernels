// SPDX-License-Identifier: BSD-3-Clause OR GPL-2.0-only
// Copyright (c) Meta Platforms, Inc. and affiliates.
// Rust port of Zstandard's fast and double-fast block match finders.
#![crate_type = "cdylib"]

use std::arch::asm;
use std::arch::x86_64::{
    __m128i, _mm_loadu_si128, _mm_prefetch, _mm_storeu_si128, _MM_HINT_T0,
    _MM_HINT_T1,
};
use std::ffi::c_void;
use std::mem::{size_of, swap};
use std::ptr;

type Byte = *const u8;

#[repr(C)]
pub struct ZSTD_window_t {
    pub next_src: Byte,
    pub base: Byte,
    pub dict_base: Byte,
    pub dict_limit: u32,
    pub low_limit: u32,
    pub nb_overflow_corrections: u32,
}

#[repr(C)]
pub struct ZSTD_compressionParameters {
    pub window_log: u32,
    pub chain_log: u32,
    pub hash_log: u32,
    pub search_log: u32,
    pub min_match: u32,
    pub target_length: u32,
    pub strategy: u32,
}

#[repr(C)]
pub struct ZSTD_match_t {
    pub off: u32,
    pub len: u32,
}

#[repr(C)]
pub struct ZSTD_optimal_t {
    pub price: i32,
    pub off: u32,
    pub mlen: u32,
    pub litlen: u32,
    pub rep: [u32; 3],
}

#[repr(C)]
pub struct optState_t {
    pub lit_freq: *mut u32,
    pub lit_length_freq: *mut u32,
    pub match_length_freq: *mut u32,
    pub off_code_freq: *mut u32,
    pub match_table: *mut ZSTD_match_t,
    pub price_table: *mut ZSTD_optimal_t,
    pub lit_sum: u32,
    pub lit_length_sum: u32,
    pub match_length_sum: u32,
    pub off_code_sum: u32,
    pub lit_sum_base_price: u32,
    pub lit_length_sum_base_price: u32,
    pub match_length_sum_base_price: u32,
    pub off_code_sum_base_price: u32,
    pub price_type: u32,
    pub symbol_costs: *const c_void,
    pub literal_compression_mode: u32,
}

#[repr(C)]
pub struct rawSeq {
    pub offset: u32,
    pub lit_length: u32,
    pub match_length: u32,
}

#[repr(C)]
pub struct RawSeqStore_t {
    pub seq: *mut rawSeq,
    pub pos: usize,
    pub pos_in_sequence: usize,
    pub size: usize,
    pub capacity: usize,
}

#[repr(C)]
pub struct ZSTD_MatchState_t {
    pub window: ZSTD_window_t,
    pub loaded_dict_end: u32,
    pub next_to_update: u32,
    pub hash_log3: u32,
    pub row_hash_log: u32,
    pub tag_table: *mut u8,
    pub hash_cache: [u32; 8],
    pub hash_salt: u64,
    pub hash_salt_entropy: u32,
    pub hash_table: *mut u32,
    pub hash_table3: *mut u32,
    pub chain_table: *mut u32,
    pub force_non_contiguous: i32,
    pub dedicated_dict_search: i32,
    pub opt: optState_t,
    pub dict_match_state: *const ZSTD_MatchState_t,
    pub c_params: ZSTD_compressionParameters,
    pub ldm_seq_store: *const RawSeqStore_t,
    pub prefetch_cdict_tables: i32,
    pub lazy_skipping: i32,
}

#[repr(C)]
pub struct SeqDef {
    pub off_base: u32,
    pub lit_length: u16,
    pub ml_base: u16,
}

#[repr(C)]
pub struct SeqStore_t {
    pub sequences_start: *mut SeqDef,
    pub sequences: *mut SeqDef,
    pub lit_start: *mut u8,
    pub lit: *mut u8,
    pub ll_code: *mut u8,
    pub ml_code: *mut u8,
    pub of_code: *mut u8,
    pub max_nb_seq: usize,
    pub max_nb_lit: usize,
    pub long_length_type: u32,
    pub long_length_pos: u32,
}

const _: () = {
    assert!(size_of::<ZSTD_window_t>() == 40);
    assert!(size_of::<optState_t>() == 104);
    assert!(size_of::<ZSTD_MatchState_t>() == 304);
    assert!(size_of::<SeqDef>() == 8);
    assert!(size_of::<SeqStore_t>() == 80);
};

#[inline(always)]
fn distance(p: Byte, base: Byte) -> usize {
    (p as usize).wrapping_sub(base as usize)
}

#[inline(always)]
fn index(p: Byte, base: Byte) -> u32 {
    distance(p, base) as u32
}

#[inline(always)]
fn at(base: Byte, i: u32) -> Byte {
    base.wrapping_add(i as usize)
}

#[inline(always)]
unsafe fn read16(p: Byte) -> u16 {
    p.cast::<u16>().read_unaligned()
}

#[inline(always)]
unsafe fn read32(p: Byte) -> u32 {
    p.cast::<u32>().read_unaligned()
}

#[inline(always)]
unsafe fn read64(p: Byte) -> u64 {
    p.cast::<u64>().read_unaligned()
}

#[inline(always)]
unsafe fn hash(p: Byte, bits: u32, mls: u32) -> usize {
    match mls {
        5 => ((read64(p) << 24).wrapping_mul(889523592379) >> (64 - bits)) as usize,
        6 => ((read64(p) << 16).wrapping_mul(227718039650203) >> (64 - bits)) as usize,
        7 => ((read64(p) << 8).wrapping_mul(58295818150454627) >> (64 - bits)) as usize,
        8 => (read64(p).wrapping_mul(0xCF1BBCDCB7A56463) >> (64 - bits)) as usize,
        _ => (read32(p).wrapping_mul(2654435761) >> (32 - bits)) as usize,
    }
}

#[inline(always)]
unsafe fn count(mut input: Byte, mut matched: Byte, end: Byte) -> usize {
    let start = input;
    while distance(end, input) >= 8 {
        let diff = read64(input) ^ read64(matched);
        if diff != 0 {
            return distance(input, start) + (diff.trailing_zeros() >> 3) as usize;
        }
        input = input.add(8);
        matched = matched.add(8);
    }
    if distance(end, input) >= 4 && read32(input) == read32(matched) {
        input = input.add(4);
        matched = matched.add(4);
    }
    if distance(end, input) >= 2 && read16(input) == read16(matched) {
        input = input.add(2);
        matched = matched.add(2);
    }
    if input < end && *input == *matched {
        input = input.add(1);
    }
    distance(input, start)
}

#[inline(always)]
unsafe fn count_two(input: Byte, matched: Byte, end: Byte, match_end: Byte, prefix: Byte) -> usize {
    let segment = distance(match_end, matched);
    let virtual_end = input.wrapping_add(segment.min(distance(end, input)));
    let n = count(input, matched, virtual_end);
    if n == segment {
        n + count(input.add(n), prefix, end)
    } else {
        n
    }
}

#[inline(always)]
unsafe fn catch_up(ip: &mut Byte, mut matched: Byte, anchor: Byte, low: Byte) -> usize {
    let start = *ip;
    while *ip > anchor && matched > low && *ip.wrapping_sub(1) == *matched.sub(1) {
        *ip = ip.wrapping_sub(1);
        matched = matched.sub(1);
    }
    distance(start, *ip)
}

#[inline(always)]
unsafe fn copy16(dst: *mut u8, src: Byte) {
    _mm_storeu_si128(dst.cast::<__m128i>(), _mm_loadu_si128(src.cast::<__m128i>()));
}

#[inline(always)]
unsafe fn wild_copy(mut dst: *mut u8, mut src: Byte, n: usize) {
    copy16(dst, src);
    if n > 16 {
        let end = dst.add(n);
        dst = dst.add(16);
        src = src.add(16);
        loop {
            copy16(dst, src);
            copy16(dst.add(16), src.add(16));
            dst = dst.add(32);
            src = src.add(32);
            if dst >= end {
                break;
            }
        }
    }
}

#[inline(always)]
unsafe fn store(seq: &mut SeqStore_t, anchor: Byte, ip: Byte, end: Byte, off: u32, len: usize) {
    let ll = distance(ip, anchor);
    let limit = end.wrapping_sub(32);
    if ip <= limit {
        copy16(seq.lit, anchor);
        if ll > 16 {
            wild_copy(seq.lit.add(16), anchor.add(16), ll - 16);
        }
    } else {
        let mut src = anchor;
        let mut dst = seq.lit;
        if src <= limit {
            let n = distance(limit, src);
            wild_copy(dst, src, n);
            src = limit;
            dst = dst.add(n);
        }
        while src < ip {
            *dst = *src;
            dst = dst.add(1);
            src = src.add(1);
        }
    }
    seq.lit = seq.lit.add(ll);
    let ml = len - 3;
    if ll > 0xffff || ml > 0xffff {
        seq.long_length_pos =
            ((seq.sequences as usize).wrapping_sub(seq.sequences_start as usize)
                / size_of::<SeqDef>()) as u32;
        seq.long_length_type = if ml > 0xffff { 2 } else { 1 };
    }
    seq.sequences.write(SeqDef {
        off_base: off,
        lit_length: ll as u16,
        ml_base: ml as u16,
    });
    seq.sequences = seq.sequences.add(1);
}

#[inline(always)]
fn lowest(ms: &ZSTD_MatchState_t, curr: u32, low: u32) -> u32 {
    let max_dist = 1u32 << ms.c_params.window_log;
    if ms.loaded_dict_end == 0 && curr.wrapping_sub(low) > max_dist {
        curr.wrapping_sub(max_dist)
    } else {
        low
    }
}

#[inline(always)]
fn overlap_ok(prefix: u32, i: u32) -> bool {
    prefix.wrapping_sub(1).wrapping_sub(i) >= 3
}

#[inline(always)]
unsafe fn cmov_index(mut i: u32, low: u32) -> u32 {
    asm!(
        "cmp {i:e}, {low:e}",
        "cmovb {i:e}, {low:e}",
        i = inout(reg) i,
        low = in(reg) low,
        options(pure, nomem, nostack)
    );
    i
}

#[inline(always)]
unsafe fn prefix_match4(ip: Byte, base: Byte, i: u32, low: u32, cmov: bool) -> bool {
    if cmov {
        if read32(ip) != read32(at(base, cmov_index(i, low))) {
            return false;
        }
        asm!("", options(nostack, preserves_flags));
        i >= low
    } else {
        let current = read32(ip);
        let candidate = if i >= low { read32(at(base, i)) } else { current ^ 1 };
        current == candidate
    }
}

#[inline(always)]
unsafe fn prefetch_ahead(ip: Byte) {
    _mm_prefetch::<_MM_HINT_T0>(ip.wrapping_add(64).cast());
    _mm_prefetch::<_MM_HINT_T0>(ip.wrapping_add(128).cast());
}

unsafe fn prefetch_table(t: *const u32, bits: u32) {
    let t = t.cast::<i8>();
    for pos in (0..((1usize << bits) * size_of::<u32>())).step_by(64) {
        _mm_prefetch::<_MM_HINT_T1>(t.add(pos));
    }
}

#[derive(Clone, Copy)]
struct Table {
    slots: *mut u32,
    bits: u32,
    mls: u32,
}

impl Table {
    #[inline(always)]
    unsafe fn key(self, p: Byte) -> usize {
        hash(p, self.bits, self.mls)
    }

    #[inline(always)]
    unsafe fn get(self, key: usize) -> u32 {
        *self.slots.add(key)
    }

    #[inline(always)]
    unsafe fn put(self, key: usize, i: u32) {
        *self.slots.add(key) = i;
    }

    #[inline(always)]
    unsafe fn insert(self, p: Byte, i: u32) {
        self.put(self.key(p), i);
    }

    #[inline(always)]
    unsafe fn tagged(self, key: usize) -> Option<u32> {
        let entry = self.get(key >> 8);
        if entry as u8 == key as u8 {
            Some(entry >> 8)
        } else {
            None
        }
    }
}

#[inline(always)]
fn long_table(ms: &ZSTD_MatchState_t, mls: u32) -> Table {
    Table { slots: ms.hash_table, bits: ms.c_params.hash_log, mls }
}

#[inline(always)]
fn short_table(ms: &ZSTD_MatchState_t, mls: u32) -> Table {
    Table { slots: ms.chain_table, bits: ms.c_params.chain_log, mls }
}

#[inline(always)]
fn tagged(table: Table) -> Table {
    Table { bits: table.bits + 8, ..table }
}

#[inline(always)]
unsafe fn fill<const DOUBLE: bool>(
    ms: &ZSTD_MatchState_t,
    end: Byte,
    load_method: u32,
    purpose: u32,
) {
    let is_tagged = purpose == 1;
    let mls = ms.c_params.min_match;
    let mut long = long_table(ms, if DOUBLE { 8 } else { mls });
    let mut short = short_table(ms, mls);
    if is_tagged {
        long = tagged(long);
        short = tagged(short);
    }
    let shift = if is_tagged { 8 } else { 0 };
    let base = ms.window.base;
    let mut i = ms.next_to_update;
    let mut ip = at(base, i);
    let last = end.wrapping_sub(8);
    while if DOUBLE { ip.wrapping_add(2) <= last } else { ip.wrapping_add(1) < last } {
        let n = if load_method == 0 { 1 } else { 3 };
        for j in 0..n {
            let p = ip.wrapping_add(j);
            let k = i.wrapping_add(j as u32) << shift;
            let long_key = long.key(p);
            if DOUBLE && j == 0 {
                let short_key = short.key(p);
                short.put(short_key >> shift, k | (short_key & ((1 << shift) - 1)) as u32);
            }
            if j == 0 || long.get(long_key >> shift) == 0 {
                long.put(long_key >> shift, k | (long_key & ((1 << shift) - 1)) as u32);
            }
        }
        ip = ip.wrapping_add(3);
        i = i.wrapping_add(3);
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_fillHashTable(
    ms: *mut ZSTD_MatchState_t,
    end: *const c_void,
    dtlm: u32,
    tfp: u32,
) {
    fill::<false>(&*ms, end.cast(), dtlm, tfp);
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_fillDoubleHashTable(
    ms: *mut ZSTD_MatchState_t,
    end: *const c_void,
    dtlm: u32,
    tfp: u32,
) {
    fill::<true>(&*ms, end.cast(), dtlm, tfp);
}

#[derive(Clone, Copy)]
struct Hit {
    p: Byte,
    low: Byte,
    end: Byte,
    i: u32,
}

struct History {
    base: Byte,
    end: Byte,
    prefix_i: u32,
    dict_base: Byte,
    dict_low_i: u32,
    dict_end: Byte,
    delta: u32,
}

impl History {
    #[inline(always)]
    fn prefix(&self) -> Byte {
        at(self.base, self.prefix_i)
    }

    #[inline(always)]
    fn prefix_hit(&self, i: u32) -> Hit {
        Hit { p: at(self.base, i), low: self.prefix(), end: self.end, i }
    }

    #[inline(always)]
    fn dict_hit(&self, physical: u32) -> Hit {
        Hit {
            p: at(self.dict_base, physical),
            low: at(self.dict_base, self.dict_low_i),
            end: self.dict_end,
            i: physical.wrapping_add(self.delta),
        }
    }

    #[inline(always)]
    fn resolve(&self, i: u32) -> Hit {
        if i < self.prefix_i {
            self.dict_hit(i.wrapping_sub(self.delta))
        } else {
            self.prefix_hit(i)
        }
    }

    #[inline(always)]
    unsafe fn extend(&self, ip: Byte, hit: Hit, n: usize) -> usize {
        n + count_two(ip.add(n), hit.p.add(n), self.end, hit.end, self.prefix())
    }
}

#[inline(always)]
fn external_history(ms: &ZSTD_MatchState_t, end: Byte) -> History {
    let base = ms.window.base;
    let low = lowest(ms, index(end, base), ms.window.low_limit);
    let prefix = low.max(ms.window.dict_limit);
    History {
        base,
        end,
        prefix_i: prefix,
        dict_base: ms.window.dict_base,
        dict_low_i: low,
        dict_end: at(ms.window.dict_base, prefix),
        delta: 0,
    }
}

#[inline(always)]
fn attached_history(ms: &ZSTD_MatchState_t, dms: &ZSTD_MatchState_t, end: Byte, prefix: u32) -> History {
    History {
        base: ms.window.base,
        end,
        prefix_i: prefix,
        dict_base: dms.window.base,
        dict_low_i: dms.window.dict_limit,
        dict_end: dms.window.next_src,
        delta: prefix.wrapping_sub(index(dms.window.next_src, dms.window.base)),
    }
}

#[inline(always)]
fn attached_empty(hist: &History, src: Byte) -> bool {
    distance(src, hist.prefix())
        .wrapping_add(distance(hist.dict_end, at(hist.dict_base, hist.dict_low_i))) as u32 == 0
}

struct Reps {
    first: u32,
    second: u32,
    saved_first: u32,
    saved_second: u32,
}

impl Reps {
    #[inline(always)]
    unsafe fn read(rep: *const u32) -> Self {
        Self { first: *rep, second: *rep.add(1), saved_first: 0, saved_second: 0 }
    }

    #[inline(always)]
    fn limit(&mut self, max: u32, inclusive: bool) {
        if self.second > max || (inclusive && self.second == max) {
            self.saved_second = self.second;
            self.second = 0;
        }
        if self.first > max || (inclusive && self.first == max) {
            self.saved_first = self.first;
            self.first = 0;
        }
    }

    #[inline(always)]
    fn push(&mut self, offset: u32) {
        self.second = self.first;
        self.first = offset;
    }

    #[inline(always)]
    fn flip(&mut self) {
        swap(&mut self.first, &mut self.second);
    }

    #[inline(always)]
    unsafe fn finish(self, rep: *mut u32) {
        let saved_second = if self.saved_first != 0 && self.first != 0 {
            self.saved_first
        } else {
            self.saved_second
        };
        *rep = if self.first != 0 { self.first } else { self.saved_first };
        *rep.add(1) = if self.second != 0 { self.second } else { saved_second };
    }
}

const PREFIX: u8 = 0;
const EXT: u8 = 1;
const ATTACHED: u8 = 2;

#[inline(always)]
unsafe fn after_match<const DOUBLE: bool, const MODE: u8>(
    hist: &History,
    long: Table,
    short: Table,
    seq: &mut SeqStore_t,
    reps: &mut Reps,
    mut ip: Byte,
    curr: u32,
    limit: Byte,
) -> Byte {
    if ip > limit {
        return ip;
    }

    let insert_i = curr.wrapping_add(2);
    let insert_p = at(hist.base, insert_i);
    long.insert(insert_p, insert_i);
    long.insert(ip.sub(2), index(ip.sub(2), hist.base));
    if DOUBLE {
        short.insert(insert_p, insert_i);
        short.insert(ip.sub(1), index(ip.sub(1), hist.base));
    }

    while ip <= limit {
        let curr = index(ip, hist.base);
        let ri = curr.wrapping_sub(reps.second);
        let hit;
        let len;
        if MODE == PREFIX {
            if reps.second == 0 {
                break;
            }
            let p = ip.wrapping_sub(reps.second as usize);
            if read32(ip) != read32(p) {
                break;
            }
            len = 4 + count(ip.add(4), p.add(4), hist.end);
        } else {
            let valid_offset = if MODE == ATTACHED {
                true
            } else if DOUBLE {
                reps.second <= curr.wrapping_sub(hist.dict_low_i)
            } else {
                reps.second != 0
            };
            if !valid_offset || !overlap_ok(hist.prefix_i, ri) {
                break;
            }
            hit = hist.resolve(ri);
            if read32(ip) != read32(hit.p) {
                break;
            }
            len = hist.extend(ip, hit, 4);
        }
        reps.flip();
        if MODE == PREFIX && !DOUBLE {
            long.insert(ip, curr);
            store(seq, ip, ip, hist.end, 1, len);
        } else if DOUBLE {
            short.insert(ip, curr);
            long.insert(ip, curr);
            store(seq, ip, ip, hist.end, 1, len);
        } else {
            store(seq, ip, ip, hist.end, 1, len);
            long.insert(ip, curr);
        }
        ip = ip.add(len);
    }

    ip
}

#[inline(always)]
unsafe fn fast_pipeline<const MLS: u32, const MODE: u8, const CMOV: bool>(
    ms: &ZSTD_MatchState_t,
    seq: &mut SeqStore_t,
    rep: *mut u32,
    src: Byte,
    size: usize,
) -> usize {
    let base = ms.window.base;
    let end = src.wrapping_add(size);
    let limit = end.wrapping_sub(8);
    let hist = if MODE == EXT {
        let hist = external_history(ms, end);
        if hist.prefix_i == hist.dict_low_i {
            return if ms.c_params.window_log < 19 {
                fast_pipeline::<MLS, PREFIX, true>(ms, seq, rep, src, size)
            } else {
                fast_pipeline::<MLS, PREFIX, false>(ms, seq, rep, src, size)
            };
        }
        hist
    } else {
        History {
            base,
            end,
            prefix_i: lowest(ms, index(end, base), ms.window.dict_limit),
            dict_base: base,
            dict_low_i: 0,
            dict_end: end,
            delta: 0,
        }
    };

    let long = long_table(ms, MLS);
    let target = ms.c_params.target_length;
    let initial_step = (target + u32::from(target == 0) + 1) as usize;
    let mut reps = Reps::read(rep);
    let mut anchor = src;
    let mut ip0 = src;
    if MODE == PREFIX && ip0 == hist.prefix() {
        ip0 = ip0.wrapping_add(1);
    }
    let curr = index(ip0, base);
    let rep_low = if MODE == EXT {
        hist.dict_low_i
    } else {
        lowest(ms, curr, ms.window.dict_limit)
    };
    reps.limit(curr.wrapping_sub(rep_low), MODE == EXT);

    'block: loop {
        let mut step = initial_step;
        let mut next_step = ip0.wrapping_add(128);
        let mut ip1 = ip0.wrapping_add(1);
        let mut ip2 = ip0.wrapping_add(step);
        let mut ip3 = ip2.wrapping_add(1);
        if ip3 >= limit {
            break;
        }
        let mut h0 = long.key(ip0);
        let mut h1 = long.key(ip1);
        let mut mi = long.get(h0);

        let (curr, hit, off, initial_len) = loop {
            let curr = index(ip0, base);
            let ri = index(ip2, base).wrapping_sub(reps.first);
            let rh = if MODE == EXT { hist.resolve(ri) } else { hist.prefix_hit(ri) };
            let rep_ok = if MODE == EXT {
                reps.first != 0
                    && hist.prefix_i.wrapping_sub(ri) >= 4
                    && read32(ip2) == read32(rh.p)
            } else {
                (read32(ip2) == read32(rh.p)) & (reps.first != 0)
            };

            long.put(h0, curr);
            if rep_ok {
                ip0 = ip2;
                let back = usize::from(*ip0.sub(1) == *rh.p.sub(1));
                ip0 = ip0.sub(back);
                let hit = Hit { p: rh.p.sub(back), ..rh };
                if MODE == PREFIX {
                    long.put(h1, index(ip1, base));
                }
                break (curr, hit, 1, 4 + back);
            }

            let hit = hist.resolve(mi);
            let found = if MODE == EXT {
                mi >= hist.dict_low_i && read32(ip0) == read32(hit.p)
            } else {
                prefix_match4(ip0, base, mi, hist.prefix_i, CMOV)
            };
            if found {
                if MODE == PREFIX {
                    long.put(h1, index(ip1, base));
                }
                let offset = curr.wrapping_sub(mi);
                reps.push(offset);
                let len = 4 + catch_up(&mut ip0, hit.p, anchor, hit.low);
                let hit = Hit { p: hit.p.sub(len - 4), ..hit };
                break (curr, hit, offset.wrapping_add(3), len);
            }

            mi = long.get(h1);
            h0 = h1;
            h1 = long.key(ip2);
            ip0 = ip1;
            ip1 = ip2;
            ip2 = ip3;
            let curr = index(ip0, base);
            long.put(h0, curr);

            let hit = hist.resolve(mi);
            let found = if MODE == EXT {
                mi >= hist.dict_low_i && read32(ip0) == read32(hit.p)
            } else {
                prefix_match4(ip0, base, mi, hist.prefix_i, CMOV)
            };
            if found {
                if MODE == PREFIX && step <= 4 {
                    long.put(h1, index(ip1, base));
                }
                let offset = curr.wrapping_sub(mi);
                reps.push(offset);
                let len = 4 + catch_up(&mut ip0, hit.p, anchor, hit.low);
                let hit = Hit { p: hit.p.sub(len - 4), ..hit };
                break (curr, hit, offset.wrapping_add(3), len);
            }

            mi = long.get(h1);
            h0 = h1;
            h1 = long.key(ip2);
            ip0 = ip1;
            ip1 = ip2;
            ip2 = ip0.wrapping_add(step);
            ip3 = ip1.wrapping_add(step);
            if ip2 >= next_step {
                step += 1;
                prefetch_ahead(ip1);
                next_step = next_step.wrapping_add(128);
            }
            if ip3 >= limit {
                break 'block;
            }
        };

        let len = if MODE == EXT {
            hist.extend(ip0, hit, initial_len)
        } else {
            initial_len + count(ip0.add(initial_len), hit.p.add(initial_len), end)
        };
        store(seq, anchor, ip0, end, off, len);
        ip0 = ip0.add(len);
        if MODE == EXT && ip1 < ip0 {
            long.put(h1, index(ip1, base));
        }
        ip0 = after_match::<false, MODE>(&hist, long, long, seq, &mut reps, ip0, curr, limit);
        anchor = ip0;
    }

    reps.finish(rep);
    distance(end, anchor)
}

#[inline(always)]
unsafe fn fast_attached<const MLS: u32>(
    ms: &ZSTD_MatchState_t,
    seq: &mut SeqStore_t,
    rep: *mut u32,
    src: Byte,
    size: usize,
) -> usize {
    let end = src.wrapping_add(size);
    let limit = end.wrapping_sub(8);
    let dms = &*ms.dict_match_state;
    let hist = attached_history(ms, dms, end, ms.window.dict_limit);
    let base = hist.base;
    let table = long_table(ms, MLS);
    let dict = tagged(long_table(dms, MLS));
    if ms.prefetch_cdict_tables != 0 {
        prefetch_table(dict.slots, dict.bits - 8);
    }

    let step_size = ms.c_params.target_length.max(1) as usize;
    let mut ip0 = src.wrapping_add(usize::from(attached_empty(&hist, src)));
    let mut ip1 = src.wrapping_add(step_size);
    let mut anchor = src;
    let mut reps = Reps::read(rep);

    'block: while ip1 <= limit {
        let mut h0 = table.key(ip0);
        let mut di = dict.tagged(dict.key(ip0));
        let mut mi = table.get(h0);
        let mut curr = index(ip0, base);
        let mut step = step_size;
        let mut next_step = ip0.wrapping_add(256);

        let (len, off) = loop {
            let ri = curr.wrapping_add(1).wrapping_sub(reps.first);
            let rh = hist.resolve(ri);
            let h1 = table.key(ip1);
            let dh1 = dict.key(ip1);
            table.put(h0, curr);

            if overlap_ok(hist.prefix_i, ri) && read32(rh.p) == read32(ip0.add(1)) {
                ip0 = ip0.add(1);
                break (hist.extend(ip0, rh, 4), 1);
            }

            if let Some(i) = di {
                let hit = hist.dict_hit(i);
                if i > hist.dict_low_i && read32(hit.p) == read32(ip0) && mi <= hist.prefix_i {
                    let offset = curr.wrapping_sub(hit.i);
                    let len = hist.extend(ip0, hit, 4) + catch_up(&mut ip0, hit.p, anchor, hit.low);
                    reps.push(offset);
                    break (len, offset.wrapping_add(3));
                }
            }
            if prefix_match4(ip0, base, mi, hist.prefix_i, true) {
                let hit = hist.prefix_hit(mi);
                let offset = curr.wrapping_sub(mi);
                let len = 4 + count(ip0.add(4), hit.p.add(4), end)
                    + catch_up(&mut ip0, hit.p, anchor, hit.low);
                reps.push(offset);
                break (len, offset.wrapping_add(3));
            }

            di = dict.tagged(dh1);
            mi = table.get(h1);
            if ip1 >= next_step {
                step += 1;
                next_step = next_step.wrapping_add(256);
            }
            ip0 = ip1;
            ip1 = ip1.wrapping_add(step);
            if ip1 > limit {
                break 'block;
            }
            curr = index(ip0, base);
            h0 = h1;
        };

        store(seq, anchor, ip0, end, off, len);
        ip0 = ip0.add(len);
        ip0 = after_match::<false, ATTACHED>(&hist, table, table, seq, &mut reps, ip0, curr, limit);
        anchor = ip0;
        ip1 = ip0.wrapping_add(step_size);
    }

    reps.finish(rep);
    distance(end, anchor)
}

#[inline(always)]
unsafe fn double_prefix<const MLS: u32>(
    ms: &ZSTD_MatchState_t,
    seq: &mut SeqStore_t,
    rep: *mut u32,
    src: Byte,
    size: usize,
) -> usize {
    let end = src.wrapping_add(size);
    let limit = end.wrapping_sub(8);
    let base = ms.window.base;
    let prefix_i = lowest(ms, index(end, base), ms.window.dict_limit);
    let hist = History {
        base,
        end,
        prefix_i,
        dict_base: base,
        dict_low_i: 0,
        dict_end: end,
        delta: 0,
    };
    let prefix = hist.prefix();
    let long = long_table(ms, 8);
    let short = short_table(ms, MLS);
    let mut reps = Reps::read(rep);
    let mut ip = src.wrapping_add(usize::from(src == prefix));
    let mut anchor = src;
    let initial_i = index(ip, base);
    reps.limit(initial_i.wrapping_sub(lowest(ms, initial_i, ms.window.dict_limit)), false);

    'block: loop {
        let mut step = 1;
        let mut next_step = ip.wrapping_add(256);
        let mut ip1 = ip.wrapping_add(step);
        if ip1 > limit {
            break;
        }
        let mut hl0 = long.key(ip);
        let mut il0 = long.get(hl0);

        let (curr, len, off) = loop {
            let hs = short.key(ip);
            let is = short.get(hs);
            let curr = index(ip, base);
            short.put(hs, curr);
            long.put(hl0, curr);

            let next = ip.add(1);
            let rp = next.wrapping_sub(reps.first as usize);
            if (reps.first > 0) & (read32(rp) == read32(next)) {
                ip = next;
                break (curr, 4 + count(ip.add(4), rp.add(4), end), 1);
            }

            let hl1 = long.key(ip1);
            let ml0 = at(base, cmov_index(il0, prefix_i));
            if read64(ml0) == read64(ip) && il0 >= prefix_i {
                let len = 8 + count(ip.add(8), ml0.add(8), end)
                    + catch_up(&mut ip, ml0, anchor, prefix);
                let offset = curr.wrapping_sub(il0);
                reps.push(offset);
                if step < 4 {
                    long.put(hl1, index(ip1, base));
                }
                break (curr, len, offset.wrapping_add(3));
            }

            let il1 = long.get(hl1);
            let ms0 = at(base, cmov_index(is, prefix_i));
            if read32(ms0) == read32(ip) && is >= prefix_i {
                let mut len = 4 + count(ip.add(4), ms0.add(4), end);
                let mut offset = curr.wrapping_sub(is);
                let mut match_p = ms0;
                let ml1 = at(base, il1);
                if il1 > prefix_i && read64(ml1) == read64(ip1) {
                    let len1 = 8 + count(ip1.add(8), ml1.add(8), end);
                    if len1 > len {
                        ip = ip1;
                        len = len1;
                        offset = index(ip, base).wrapping_sub(il1);
                        match_p = ml1;
                    }
                }
                len += catch_up(&mut ip, match_p, anchor, prefix);
                reps.push(offset);
                if step < 4 {
                    long.put(hl1, index(ip1, base));
                }
                break (curr, len, offset.wrapping_add(3));
            }

            if ip1 >= next_step {
                prefetch_ahead(ip1);
                step += 1;
                next_step = next_step.wrapping_add(256);
            }
            ip = ip1;
            ip1 = ip1.wrapping_add(step);
            hl0 = hl1;
            il0 = il1;
            if ip1 > limit {
                break 'block;
            }
        };

        store(seq, anchor, ip, end, off, len);
        ip = ip.add(len);
        ip = after_match::<true, PREFIX>(&hist, long, short, seq, &mut reps, ip, curr, limit);
        anchor = ip;
    }

    reps.finish(rep);
    distance(end, anchor)
}

#[inline(always)]
unsafe fn dict_long_hit<const MODE: u8>(
    hist: &History,
    ip: Byte,
    match_i: u32,
    dict_i: Option<u32>,
) -> Option<Hit> {
    if MODE == EXT {
        if match_i > hist.dict_low_i {
            let hit = hist.resolve(match_i);
            if read64(hit.p) == read64(ip) {
                return Some(hit);
            }
        }
    } else {
        if match_i >= hist.prefix_i {
            let hit = hist.prefix_hit(match_i);
            if read64(hit.p) == read64(ip) {
                return Some(hit);
            }
        }
        if let Some(i) = dict_i {
            if i > hist.dict_low_i {
                let hit = hist.dict_hit(i);
                if read64(hit.p) == read64(ip) {
                    return Some(hit);
                }
            }
        }
    }
    None
}

#[inline(always)]
unsafe fn dict_short_hit<const MODE: u8>(
    hist: &History,
    ip: Byte,
    match_i: u32,
    dict_i: Option<u32>,
) -> Option<Hit> {
    let hit = if MODE == EXT {
        if match_i <= hist.dict_low_i {
            return None;
        }
        hist.resolve(match_i)
    } else if match_i > hist.prefix_i {
        hist.prefix_hit(match_i)
    } else if let Some(i) = dict_i {
        if i <= hist.dict_low_i {
            return None;
        }
        hist.dict_hit(i)
    } else {
        return None;
    };
    if read32(hit.p) == read32(ip) { Some(hit) } else { None }
}

#[inline(always)]
unsafe fn double_dict<const MLS: u32, const MODE: u8>(
    ms: &ZSTD_MatchState_t,
    seq: &mut SeqStore_t,
    rep: *mut u32,
    src: Byte,
    size: usize,
) -> usize {
    let end = src.wrapping_add(size);
    let limit = end.wrapping_sub(8);
    let base = ms.window.base;
    let long = long_table(ms, 8);
    let short = short_table(ms, MLS);
    let mut dict_long = long;
    let mut dict_short = short;
    let mut ip = src;
    let mut anchor = src;

    let hist = if MODE == EXT {
        let hist = external_history(ms, end);
        if hist.prefix_i == hist.dict_low_i {
            return double_prefix::<MLS>(ms, seq, rep, src, size);
        }
        hist
    } else {
        let dms = &*ms.dict_match_state;
        let prefix_i = lowest(ms, index(end, base), ms.window.dict_limit);
        let hist = attached_history(ms, dms, end, prefix_i);
        dict_long = tagged(long_table(dms, 8));
        dict_short = tagged(short_table(dms, MLS));
        if ms.prefetch_cdict_tables != 0 {
            prefetch_table(dict_long.slots, dict_long.bits - 8);
            prefetch_table(dict_short.slots, dict_short.bits - 8);
        }
        ip = ip.wrapping_add(usize::from(attached_empty(&hist, src)));
        hist
    };
    let mut reps = Reps::read(rep);

    while ip < limit {
        let hl = long.key(ip);
        let hs = short.key(ip);
        let (dl, ds) = if MODE == ATTACHED {
            (dict_long.tagged(dict_long.key(ip)), dict_short.tagged(dict_short.key(ip)))
        } else {
            (None, None)
        };
        let il = long.get(hl);
        let is = short.get(hs);
        let curr = index(ip, base);
        let next_i = curr.wrapping_add(1);
        let ri = next_i.wrapping_sub(reps.first);
        let rh = hist.resolve(ri);
        short.put(hs, curr);
        long.put(hl, curr);

        let len;
        let off;
        if overlap_ok(hist.prefix_i, ri)
            && (MODE == ATTACHED || reps.first <= next_i.wrapping_sub(hist.dict_low_i))
            && read32(rh.p) == read32(ip.add(1))
        {
            ip = ip.add(1);
            len = hist.extend(ip, rh, 4);
            off = 1;
        } else {
            let (hit, initial_len) = if let Some(hit) = dict_long_hit::<MODE>(&hist, ip, il, dl) {
                (hit, 8)
            } else if let Some(short_hit) = dict_short_hit::<MODE>(&hist, ip, is, ds) {
                let next = ip.add(1);
                let hl1 = long.key(next);
                let il1 = long.get(hl1);
                let dl1 = if MODE == ATTACHED {
                    dict_long.tagged(dict_long.key(next))
                } else {
                    None
                };
                long.put(hl1, next_i);
                if let Some(hit) = dict_long_hit::<MODE>(&hist, next, il1, dl1) {
                    ip = next;
                    (hit, 8)
                } else {
                    (short_hit, 4)
                }
            } else {
                ip = ip.wrapping_add((distance(ip, anchor) >> 8) + 1);
                continue;
            };
            let offset = index(ip, base).wrapping_sub(hit.i);
            let forward = if MODE == ATTACHED && hit.i >= hist.prefix_i {
                initial_len + count(ip.add(initial_len), hit.p.add(initial_len), end)
            } else {
                hist.extend(ip, hit, initial_len)
            };
            len = forward + catch_up(&mut ip, hit.p, anchor, hit.low);
            reps.push(offset);
            off = offset.wrapping_add(3);
        }

        store(seq, anchor, ip, end, off, len);
        ip = ip.add(len);
        ip = after_match::<true, MODE>(&hist, long, short, seq, &mut reps, ip, curr, limit);
        anchor = ip;
    }

    reps.finish(rep);
    distance(end, anchor)
}

macro_rules! dispatch_mls {
    ($ms:ident, $function:ident $(, $extra:expr)* ; $seq:ident, $rep:ident, $src:ident, $size:ident) => {
        match $ms.c_params.min_match {
            5 => $function::<5 $(, $extra)*>($ms, $seq, $rep, $src, $size),
            6 => $function::<6 $(, $extra)*>($ms, $seq, $rep, $src, $size),
            7 => $function::<7 $(, $extra)*>($ms, $seq, $rep, $src, $size),
            _ => $function::<4 $(, $extra)*>($ms, $seq, $rep, $src, $size),
        }
    };
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressBlock_fast(
    ms: *mut ZSTD_MatchState_t,
    seq: *mut SeqStore_t,
    rep: *mut u32,
    src: *const c_void,
    size: usize,
) -> usize {
    let ms = &*ms;
    let seq = &mut *seq;
    let src = src.cast();
    if ms.c_params.window_log < 19 {
        dispatch_mls!(ms, fast_pipeline, PREFIX, true; seq, rep, src, size)
    } else {
        dispatch_mls!(ms, fast_pipeline, PREFIX, false; seq, rep, src, size)
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressBlock_fast_dictMatchState(
    ms: *mut ZSTD_MatchState_t,
    seq: *mut SeqStore_t,
    rep: *mut u32,
    src: *const c_void,
    size: usize,
) -> usize {
    let ms = &*ms;
    let seq = &mut *seq;
    let src = src.cast();
    dispatch_mls!(ms, fast_attached; seq, rep, src, size)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressBlock_fast_extDict(
    ms: *mut ZSTD_MatchState_t,
    seq: *mut SeqStore_t,
    rep: *mut u32,
    src: *const c_void,
    size: usize,
) -> usize {
    let ms = &*ms;
    let seq = &mut *seq;
    let src = src.cast();
    dispatch_mls!(ms, fast_pipeline, EXT, false; seq, rep, src, size)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressBlock_doubleFast(
    ms: *mut ZSTD_MatchState_t,
    seq: *mut SeqStore_t,
    rep: *mut u32,
    src: *const c_void,
    size: usize,
) -> usize {
    let ms = &*ms;
    let seq = &mut *seq;
    let src = src.cast();
    dispatch_mls!(ms, double_prefix; seq, rep, src, size)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressBlock_doubleFast_dictMatchState(
    ms: *mut ZSTD_MatchState_t,
    seq: *mut SeqStore_t,
    rep: *mut u32,
    src: *const c_void,
    size: usize,
) -> usize {
    let ms = &*ms;
    let seq = &mut *seq;
    let src = src.cast();
    dispatch_mls!(ms, double_dict, ATTACHED; seq, rep, src, size)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressBlock_doubleFast_extDict(
    ms: *mut ZSTD_MatchState_t,
    seq: *mut SeqStore_t,
    rep: *mut u32,
    src: *const c_void,
    size: usize,
) -> usize {
    let ms = &*ms;
    let seq = &mut *seq;
    let src = src.cast();
    dispatch_mls!(ms, double_dict, EXT; seq, rep, src, size)
}
