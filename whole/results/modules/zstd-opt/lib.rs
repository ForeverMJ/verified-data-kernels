#![crate_type = "cdylib"]
#![allow(non_snake_case, non_camel_case_types)]

use std::arch::x86_64::{__m128i, _mm_loadu_si128, _mm_storeu_si128};
use std::ffi::c_void;
use std::mem::MaybeUninit;
use std::ptr;

const NO_DICT: u8 = 0;
const EXT_DICT: u8 = 1;
const DICT_MATCH_STATE: u8 = 2;
const OPT_NUM: u32 = 4096;
const INF: i32 = 1 << 30;

#[repr(C)]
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
pub struct ZSTD_window_t {
    nextSrc: *const u8,
    base: *const u8,
    dictBase: *const u8,
    dictLimit: u32,
    lowLimit: u32,
    nbOverflowCorrections: u32,
}

#[repr(C)]
struct HufTables {
    CTable: [usize; 257],
    repeatMode: u32,
}

#[repr(C)]
struct FseTables {
    offcodeCTable: [u32; 193],
    matchlengthCTable: [u32; 363],
    litlengthCTable: [u32; 329],
    offcode_repeatMode: u32,
    matchlength_repeatMode: u32,
    litlength_repeatMode: u32,
}

#[repr(C)]
struct EntropyTables {
    huf: HufTables,
    fse: FseTables,
}

#[repr(C)]
#[derive(Clone, Copy)]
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
#[derive(Clone, Copy)]
struct RawSeq {
    offset: u32,
    litLength: u32,
    matchLength: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RawSeqStore {
    seq: *mut RawSeq,
    pos: usize,
    posInSequence: usize,
    size: usize,
    capacity: usize,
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
    ldmSeqStore: *const RawSeqStore,
    prefetchCDictTables: i32,
    lazySkipping: i32,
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
    longLengthType: u32,
    longLengthPos: u32,
}

const LL_BITS: [u8; 36] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    1, 1, 1, 1, 2, 2, 3, 3, 4, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16,
];

const ML_BITS: [u8; 53] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    1, 1, 1, 1, 2, 2, 3, 3, 4, 4, 5, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16,
];

#[inline]
fn highbit(v: u32) -> u32 {
    31u32.wrapping_sub(v.leading_zeros())
}

#[inline]
fn ll_code(n: u32) -> usize {
    (match n {
        0..=15 => n,
        16..=23 => 16 + (n - 16) / 2,
        24..=31 => 20 + (n - 24) / 4,
        32..=47 => 22 + (n - 32) / 8,
        48..=63 => 24,
        _ => highbit(n) + 19,
    }) as usize
}

#[inline]
fn ml_code(n: u32) -> usize {
    (match n {
        0..=31 => n,
        32..=39 => 32 + (n - 32) / 2,
        40..=47 => 36 + (n - 40) / 4,
        48..=63 => 38 + (n - 48) / 8,
        64..=95 => 40 + (n - 64) / 16,
        96..=127 => 42,
        _ => highbit(n) + 36,
    }) as usize
}

#[inline]
fn weight<const LEVEL: u8>(raw: u32) -> u32 {
    let stat = raw.wrapping_add(1);
    let hb = highbit(stat);
    let base = hb.wrapping_mul(256);
    if LEVEL != 0 {
        base.wrapping_add((stat << 8).wrapping_shr(hb))
    } else {
        base
    }
}

#[inline]
unsafe fn set_base_prices<const LEVEL: u8>(o: *mut OptState) {
    if (*o).literalCompressionMode != 2 {
        (*o).litSumBasePrice = weight::<LEVEL>((*o).litSum);
    }
    (*o).litLengthSumBasePrice = weight::<LEVEL>((*o).litLengthSum);
    (*o).matchLengthSumBasePrice = weight::<LEVEL>((*o).matchLengthSum);
    (*o).offCodeSumBasePrice = weight::<LEVEL>((*o).offCodeSum);
}

unsafe fn downscale(table: *mut u32, n: usize, shift: u32, base_one: bool) -> u32 {
    let mut sum = 0u32;
    for i in 0..n {
        let p = table.add(i);
        let v = *p;
        let scaled = u32::from(base_one || v != 0).wrapping_add(v >> shift);
        *p = scaled;
        sum = sum.wrapping_add(scaled);
    }
    sum
}

unsafe fn scale_stats(table: *mut u32, n: usize, log_target: u32) -> u32 {
    let mut sum = 0u32;
    for i in 0..n {
        sum = sum.wrapping_add(*table.add(i));
    }
    let factor = sum >> log_target;
    if factor <= 1 {
        sum
    } else {
        downscale(table, n, highbit(factor), true)
    }
}

#[inline]
fn freq_from_bit_cost(cost: u32, log: u32) -> u32 {
    if cost > 0 && cost < log {
        1 << (log - cost)
    } else {
        1
    }
}

unsafe fn fse_freqs(freq: *mut u32, ct: *const u32, n: usize) -> u32 {
    let log = ct.cast::<u16>().read() as u32;
    let tt = ct.add(1 + if log == 0 { 1 } else { 1usize << (log - 1) });
    let mut sum = 0;
    for i in 0..n {
        let bits = (*tt.add(i * 2 + 1)).wrapping_add(65535) >> 16;
        let f = freq_from_bit_cost(bits, 10);
        freq.add(i).write(f);
        sum += f;
    }
    sum
}

unsafe fn rescale_freqs<const LEVEL: u8>(o: *mut OptState, src: *const u8, size: usize) {
    let compressed = (*o).literalCompressionMode != 2;
    (*o).priceType = 0;
    if (*o).litLengthSum == 0 {
        (*o).priceType = u32::from(size <= 8);
        let costs = (*o).symbolCosts;
        if (*costs).huf.repeatMode == 2 {
            (*o).priceType = 0;
            if compressed {
                let ct = ptr::addr_of!((*costs).huf.CTable).cast::<usize>();
                let last_symbol = *ct.cast::<u8>().add(1) as usize;
                let mut sum = 0;
                for lit in 0..256 {
                    let bits = if lit <= last_symbol {
                        (*ct.add(lit + 1) & 0xff) as u32
                    } else {
                        0
                    };
                    let f = freq_from_bit_cost(bits, 11);
                    (*o).litFreq.add(lit).write(f);
                    sum += f;
                }
                (*o).litSum = sum;
            }
            (*o).litLengthSum = fse_freqs(
                (*o).litLengthFreq,
                ptr::addr_of!((*costs).fse.litlengthCTable).cast(),
                36,
            );
            (*o).matchLengthSum = fse_freqs(
                (*o).matchLengthFreq,
                ptr::addr_of!((*costs).fse.matchlengthCTable).cast(),
                53,
            );
            (*o).offCodeSum = fse_freqs(
                (*o).offCodeFreq,
                ptr::addr_of!((*costs).fse.offcodeCTable).cast(),
                32,
            );
        } else {
            if compressed {
                let freq = (*o).litFreq;
                ptr::write_bytes(freq, 0, 256);
                for i in 0..size {
                    *freq.add(*src.add(i) as usize) += 1;
                }
                (*o).litSum = downscale(freq, 256, 8, false);
            }
            let mut ll = [1u32; 36];
            ll[0] = 4;
            ll[1] = 2;
            const OF: [u32; 32] = [
                6, 2, 1, 1, 2, 3, 4, 4, 4, 3, 2, 1, 1, 1, 1, 1,
                1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
            ];
            ptr::copy_nonoverlapping(ll.as_ptr(), (*o).litLengthFreq, 36);
            (*o).litLengthSum = 40;
            for i in 0..53 {
                (*o).matchLengthFreq.add(i).write(1);
            }
            (*o).matchLengthSum = 53;
            ptr::copy_nonoverlapping(OF.as_ptr(), (*o).offCodeFreq, 32);
            (*o).offCodeSum = OF.iter().sum();
        }
    } else {
        if compressed {
            (*o).litSum = scale_stats((*o).litFreq, 256, 12);
        }
        (*o).litLengthSum = scale_stats((*o).litLengthFreq, 36, 11);
        (*o).matchLengthSum = scale_stats((*o).matchLengthFreq, 53, 11);
        (*o).offCodeSum = scale_stats((*o).offCodeFreq, 32, 11);
    }
    set_base_prices::<LEVEL>(o);
}

#[inline]
unsafe fn literal_price<const LEVEL: u8>(byte: *const u8, o: *const OptState) -> i32 {
    if (*o).literalCompressionMode == 2 {
        return 8 * 256;
    }
    if (*o).priceType == 1 {
        return 6 * 256;
    }
    let base = (*o).litSumBasePrice;
    let w = weight::<LEVEL>(*(*o).litFreq.add(*byte as usize));
    base.wrapping_sub(w.min(base.wrapping_sub(256))) as i32
}

#[inline]
unsafe fn ll_price<const LEVEL: u8>(mut n: u32, o: *const OptState) -> i32 {
    if (*o).priceType == 1 {
        return weight::<LEVEL>(n) as i32;
    }
    let extra = if n == 1 << 17 {
        n -= 1;
        256
    } else {
        0
    };
    let code = ll_code(n);
    (extra + u32::from(LL_BITS[code]) * 256 + (*o).litLengthSumBasePrice)
        .wrapping_sub(weight::<LEVEL>(*(*o).litLengthFreq.add(code))) as i32
}

#[inline]
unsafe fn match_price<const LEVEL: u8>(off: u32, len: u32, o: *const OptState) -> i32 {
    let of = highbit(off);
    let ml_base = len - 3;
    if (*o).priceType == 1 {
        return (weight::<LEVEL>(ml_base) + (16 + of) * 256) as i32;
    }
    let mut price = (of * 256 + (*o).offCodeSumBasePrice)
        .wrapping_sub(weight::<LEVEL>(*(*o).offCodeFreq.add(of as usize)));
    if LEVEL < 2 && of >= 20 {
        price = price.wrapping_add((of - 19) * 512);
    }
    let ml = ml_code(ml_base);
    price
        .wrapping_add(
            (u32::from(ML_BITS[ml]) * 256 + (*o).matchLengthSumBasePrice)
                .wrapping_sub(weight::<LEVEL>(*(*o).matchLengthFreq.add(ml))),
        )
        .wrapping_add(256 / 5) as i32
}

unsafe fn update_stats(o: *mut OptState, llen: u32, literals: *const u8, off: u32, mlen: u32) {
    if (*o).literalCompressionMode != 2 {
        for i in 0..llen as usize {
            *(*o).litFreq.add(*literals.add(i) as usize) += 2;
        }
        (*o).litSum += 2 * llen;
    }
    *(*o).litLengthFreq.add(ll_code(llen)) += 1;
    (*o).litLengthSum += 1;
    *(*o).offCodeFreq.add(highbit(off) as usize) += 1;
    (*o).offCodeSum += 1;
    *(*o).matchLengthFreq.add(ml_code(mlen - 3)) += 1;
    (*o).matchLengthSum += 1;
}

#[inline]
fn new_rep(mut rep: [u32; 3], off: u32, ll0: u32) -> [u32; 3] {
    if off > 3 {
        rep = [off - 3, rep[0], rep[1]];
    } else {
        let code = off - 1 + ll0;
        if code != 0 {
            let offset = if code == 3 {
                rep[0].wrapping_sub(1)
            } else {
                rep[code as usize]
            };
            rep = [offset, rep[0], if code >= 2 { rep[1] } else { rep[2] }];
        }
    }
    rep
}

#[inline]
unsafe fn copy16(dst: *mut u8, src: *const u8) {
    _mm_storeu_si128(dst.cast::<__m128i>(), _mm_loadu_si128(src.cast::<__m128i>()));
}

#[inline]
unsafe fn wildcopy(mut dst: *mut u8, mut src: *const u8, len: usize) {
    copy16(dst, src);
    if len <= 16 {
        return;
    }
    let end = dst.add(len);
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

unsafe fn store_sequence(
    ss: *mut SeqStore_t,
    llen: u32,
    literals: *const u8,
    limit: *const u8,
    off: u32,
    mlen: u32,
) {
    let len = llen as usize;
    let dst = (*ss).lit;
    let remaining = (limit as usize).wrapping_sub(literals as usize);
    if remaining >= 32 && len <= remaining - 32 {
        copy16(dst, literals);
        if len > 16 {
            wildcopy(dst.add(16), literals.add(16), len - 16);
        }
    } else {
        let mut copied = 0;
        if remaining >= 32 {
            copied = remaining - 32;
            wildcopy(dst, literals, copied);
        }
        while copied < len {
            dst.add(copied).write(*literals.add(copied));
            copied += 1;
        }
    }
    (*ss).lit = dst.add(len);
    let seq = (*ss).sequences;
    let ml_base = mlen - 3;
    if llen > 65535 {
        (*ss).longLengthType = 1;
        (*ss).longLengthPos = seq.offset_from((*ss).sequencesStart) as u32;
    }
    if ml_base > 65535 {
        (*ss).longLengthType = 2;
        (*ss).longLengthPos = seq.offset_from((*ss).sequencesStart) as u32;
    }
    seq.write(SeqDef {
        offBase: off,
        litLength: llen as u16,
        mlBase: ml_base as u16,
    });
    (*ss).sequences = seq.add(1);
}

#[inline]
fn index(p: *const u8, base: *const u8) -> u32 {
    (p as usize).wrapping_sub(base as usize) as u32
}

#[inline]
fn distance(end: *const u8, start: *const u8) -> usize {
    (end as usize).wrapping_sub(start as usize)
}

#[inline]
unsafe fn read32(p: *const u8) -> u32 {
    p.cast::<u32>().read_unaligned()
}

#[inline]
unsafe fn read64(p: *const u8) -> u64 {
    p.cast::<u64>().read_unaligned()
}

#[inline]
unsafe fn read_min(p: *const u8, m: u32) -> u32 {
    let word = read32(p);
    if m == 3 { word << 8 } else { word }
}

#[inline]
unsafe fn hash3(p: *const u8, log: u32) -> usize {
    ((read32(p) << 8).wrapping_mul(506832829) >> (32 - log)) as usize
}

#[inline]
unsafe fn hash(p: *const u8, log: u32, mls: u32) -> usize {
    let (shift, prime) = match mls {
        5 => (24, 889523592379u64),
        6 => (16, 227718039650203),
        7 => (8, 58295818150454627),
        8 => (0, 0xCF1BBCDCB7A56463),
        _ => return (read32(p).wrapping_mul(2654435761) >> (32 - log)) as usize,
    };
    (((read64(p) << shift).wrapping_mul(prime)) >> (64 - log)) as usize
}

#[inline]
unsafe fn count(mut ip: *const u8, mut mat: *const u8, end: *const u8) -> usize {
    let start = ip;
    let mut tail = distance(end, ip);
    while tail >= 8 {
        let diff = read64(ip) ^ read64(mat);
        if diff != 0 {
            return distance(ip, start) + (diff.trailing_zeros() as usize >> 3);
        }
        ip = ip.add(8);
        mat = mat.add(8);
        tail -= 8;
    }
    if tail >= 4 && read32(ip) == read32(mat) {
        ip = ip.add(4);
        mat = mat.add(4);
        tail -= 4;
    }
    if tail >= 2 && ip.cast::<u16>().read_unaligned() == mat.cast::<u16>().read_unaligned() {
        ip = ip.add(2);
        mat = mat.add(2);
        tail -= 2;
    }
    distance(ip, start) + usize::from(tail != 0 && *ip == *mat)
}

#[inline]
unsafe fn count_2segments(
    ip: *const u8,
    mat: *const u8,
    end: *const u8,
    dict_end: *const u8,
    prefix: *const u8,
) -> usize {
    let span = distance(dict_end, mat);
    let first = count(ip, mat, ip.add(span.min(distance(end, ip))));
    if first == span {
        first + count(ip.add(first), prefix, end)
    } else {
        first
    }
}

#[inline]
unsafe fn lowest(ms: *const ZSTD_MatchState_t, curr: u32) -> u32 {
    let lo = (*ms).window.lowLimit;
    let max_dist = 1u32 << (*ms).cParams.windowLog;
    if (*ms).loadedDictEnd == 0 && curr.wrapping_sub(lo) > max_dist {
        curr.wrapping_sub(max_dist)
    } else {
        lo
    }
}

#[inline]
fn bt_node(bt: *mut u32, idx: u32, mask: u32) -> *mut u32 {
    bt.wrapping_add(2 * (idx & mask) as usize)
}

#[inline]
unsafe fn count_tree_match(
    ext: bool,
    idx: u32,
    known: usize,
    ip: *const u8,
    end: *const u8,
    base: *const u8,
    dict_base: *const u8,
    dict_limit: u32,
) -> (*const u8, usize) {
    if !ext || idx.wrapping_add(known as u32) >= dict_limit {
        let mat = base.wrapping_add(idx as usize);
        return (mat, known + count(ip.add(known), mat.wrapping_add(known), end));
    }
    let mut mat = dict_base.wrapping_add(idx as usize);
    let len = known + count_2segments(
        ip.add(known),
        mat.wrapping_add(known),
        end,
        dict_base.wrapping_add(dict_limit as usize),
        base.wrapping_add(dict_limit as usize),
    );
    if idx.wrapping_add(len as u32) >= dict_limit {
        mat = base.wrapping_add(idx as usize);
    }
    (mat, len)
}

unsafe fn insert_bt1<const MODE: u8>(
    ms: *const ZSTD_MatchState_t,
    ip: *const u8,
    end: *const u8,
    target: u32,
    mls: u32,
) -> u32 {
    let base = (*ms).window.base;
    let dict_base = (*ms).window.dictBase;
    let dict_limit = (*ms).window.dictLimit;
    let curr = index(ip, base);
    let window_low = lowest(ms, target);
    let slot = (*ms).hashTable.add(hash(ip, (*ms).cParams.hashLog, mls));
    let mut idx = *slot;
    *slot = curr;

    let bt = (*ms).chainTable;
    let mask = (1u32 << ((*ms).cParams.chainLog - 1)) - 1;
    let bt_low = curr.saturating_sub(mask);
    let mut smaller = bt_node(bt, curr, mask);
    let mut larger = smaller.add(1);
    let mut dummy = MaybeUninit::<u32>::uninit();
    let mut common_small = 0;
    let mut common_large = 0;
    let mut best = 8;
    let mut match_end = curr.wrapping_add(9);

    for _ in 0..(1u32 << (*ms).cParams.searchLog) {
        if idx < window_low {
            break;
        }
        let node = bt_node(bt, idx, mask);
        let (mat, len) = count_tree_match(
            MODE == EXT_DICT, idx, common_small.min(common_large), ip, end,
            base, dict_base, dict_limit,
        );
        if len > best {
            best = len;
            if len as u32 > match_end.wrapping_sub(idx) {
                match_end = idx.wrapping_add(len as u32);
            }
        }
        if ip.add(len) == end {
            break;
        }
        if *mat.wrapping_add(len) < *ip.add(len) {
            *smaller = idx;
            common_small = len;
            if idx <= bt_low {
                smaller = dummy.as_mut_ptr();
                break;
            }
            smaller = node.add(1);
            idx = *smaller;
        } else {
            *larger = idx;
            common_large = len;
            if idx <= bt_low {
                larger = dummy.as_mut_ptr();
                break;
            }
            larger = node;
            idx = *larger;
        }
    }
    larger.write(0);
    smaller.write(0);
    let positions = best.saturating_sub(384).min(192) as u32;
    positions.max(match_end.wrapping_sub(curr.wrapping_add(8)))
}

#[inline]
unsafe fn update_tree<const MODE: u8>(
    ms: *mut ZSTD_MatchState_t,
    ip: *const u8,
    end: *const u8,
    mls: u32,
) {
    let base = (*ms).window.base;
    let target = index(ip, base);
    let mut idx = (*ms).nextToUpdate;
    while idx < target {
        let forward = insert_bt1::<MODE>(ms, base.wrapping_add(idx as usize), end, target, mls);
        idx = idx.wrapping_add(forward);
    }
    (*ms).nextToUpdate = target;
}

/// The match state, its tables, and the input window must meet the upstream
/// `ZSTD_updateTree` preconditions.
#[no_mangle]
pub unsafe extern "C" fn ZSTD_updateTree(ms: *mut ZSTD_MatchState_t, ip: *const u8, iend: *const u8) {
    update_tree::<NO_DICT>(ms, ip, iend, (*ms).cParams.minMatch);
}

unsafe fn insert_find_hash3(ms: *const ZSTD_MatchState_t, next: &mut u32, ip: *const u8) -> u32 {
    let base = (*ms).window.base;
    let target = index(ip, base);
    let log = (*ms).hashLog3;
    let table = (*ms).hashTable3;
    let h = hash3(ip, log);
    let mut idx = *next;
    while idx < target {
        *table.add(hash3(base.wrapping_add(idx as usize), log)) = idx;
        idx += 1;
    }
    *next = target;
    *table.add(h)
}

#[inline]
fn avoids_dict_overlap(prefix: u32, idx: u32) -> bool {
    prefix.wrapping_sub(1).wrapping_sub(idx) >= 3
}

#[inline]
unsafe fn push_match(out: *mut Match, n: &mut usize, off: u32, len: u32) {
    out.add(*n).write(Match { off, len });
    *n += 1;
}

unsafe fn get_matches<const MODE: u8, const MLS: u32>(
    matches: *mut Match,
    ms: *mut ZSTD_MatchState_t,
    next3: &mut u32,
    ip: *const u8,
    end: *const u8,
    rep: [u32; 3],
    ll0: u32,
    length_to_beat: u32,
) -> usize {
    let base = (*ms).window.base;
    let curr = index(ip, base);
    if ip < base.wrapping_add((*ms).nextToUpdate as usize) {
        return 0;
    }
    update_tree::<MODE>(ms, ip, end, MLS);

    let sufficient = (*ms).cParams.targetLength.min(OPT_NUM - 1);
    let min_match = if MLS == 3 { 3 } else { 4 };
    let hash_slot = (*ms).hashTable.add(hash(ip, (*ms).cParams.hashLog, MLS));
    let mut idx = *hash_slot;
    let bt = (*ms).chainTable;
    let mask = (1u32 << ((*ms).cParams.chainLog - 1)) - 1;
    let bt_low = curr.saturating_sub(mask);
    let dict_base = (*ms).window.dictBase;
    let dict_limit = (*ms).window.dictLimit;
    let prefix = base.wrapping_add(dict_limit as usize);
    let dict_end = dict_base.wrapping_add(dict_limit as usize);
    let window_low = lowest(ms, curr);
    let match_low = window_low.max(1);

    let dms = (*ms).dictMatchState;
    let mut dbase = ptr::null();
    let mut dend = ptr::null();
    let mut dhigh = 0;
    let mut dlow = 0;
    let mut delta = 0;
    let mut dmask = 0;
    let mut dbt_low = 0;
    if MODE == DICT_MATCH_STATE {
        dbase = (*dms).window.base;
        dend = (*dms).window.nextSrc;
        dhigh = index(dend, dbase);
        dlow = (*dms).window.lowLimit;
        delta = window_low.wrapping_sub(dhigh);
        dmask = (1u32 << ((*dms).cParams.chainLog - 1)) - 1;
        dbt_low = if dmask < dhigh.wrapping_sub(dlow) {
            dhigh.wrapping_sub(dmask)
        } else {
            dlow
        };
    }

    let mut best = length_to_beat - 1;
    let mut n = 0;
    for code in ll0..3 + ll0 {
        let off = if code == 3 { rep[0].wrapping_sub(1) } else { rep[code as usize] };
        let ri = curr.wrapping_sub(off);
        let mut len = 0;
        if off.wrapping_sub(1) < curr.wrapping_sub(dict_limit) {
            let m = ip.wrapping_sub(off as usize);
            if (ri >= window_low) & (read_min(ip, min_match) == read_min(m, min_match)) {
                len = min_match + count(ip.add(min_match as usize), m.add(min_match as usize), end) as u32;
            }
        } else if MODE == EXT_DICT
            && off.wrapping_sub(1) < curr.wrapping_sub(window_low)
            && avoids_dict_overlap(dict_limit, ri)
        {
            let m = dict_base.wrapping_add(ri as usize);
            if read_min(ip, min_match) == read_min(m, min_match) {
                len = min_match + count_2segments(
                    ip.add(min_match as usize), m.add(min_match as usize), end, dict_end, prefix,
                ) as u32;
            }
        } else if MODE == DICT_MATCH_STATE
            && off.wrapping_sub(1) < curr.wrapping_sub(dlow.wrapping_add(delta))
            && avoids_dict_overlap(dict_limit, ri)
        {
            let m = dbase.wrapping_add(ri as usize).wrapping_sub(delta as usize);
            if read_min(ip, min_match) == read_min(m, min_match) {
                len = min_match + count_2segments(
                    ip.add(min_match as usize), m.add(min_match as usize), end, dend, prefix,
                ) as u32;
            }
        }
        if len > best {
            best = len;
            push_match(matches, &mut n, code - ll0 + 1, len);
            if len > sufficient || ip.add(len as usize) == end {
                return n;
            }
        }
    }

    if MLS == 3 && best < MLS {
        let idx3 = insert_find_hash3(ms, next3, ip);
        if idx3 >= match_low && curr.wrapping_sub(idx3) < (1 << 18) {
            let len = if MODE != EXT_DICT || idx3 >= dict_limit {
                count(ip, base.wrapping_add(idx3 as usize), end)
            } else {
                count_2segments(ip, dict_base.wrapping_add(idx3 as usize), end, dict_end, prefix)
            } as u32;
            if len >= MLS {
                best = len;
                n = 0;
                push_match(matches, &mut n, curr.wrapping_sub(idx3).wrapping_add(3), len);
                if len > sufficient || ip.add(len as usize) == end {
                    (*ms).nextToUpdate = curr.wrapping_add(1);
                    return 1;
                }
            }
        }
    }

    let mut smaller = bt_node(bt, curr, mask);
    let mut larger = smaller.add(1);
    let mut dummy = MaybeUninit::<u32>::uninit();
    let mut common_small = 0;
    let mut common_large = 0;
    let mut match_end = curr.wrapping_add(9);
    let mut compares = 1u32 << (*ms).cParams.searchLog;
    *hash_slot = curr;
    while compares != 0 && idx >= match_low {
        let node = bt_node(bt, idx, mask);
        let (mat, len) = count_tree_match(
            MODE == EXT_DICT, idx, common_small.min(common_large), ip, end,
            base, dict_base, dict_limit,
        );
        let len32 = len as u32;
        if len32 > best {
            if len32 > match_end.wrapping_sub(idx) {
                match_end = idx.wrapping_add(len32);
            }
            best = len32;
            push_match(matches, &mut n, curr.wrapping_sub(idx).wrapping_add(3), len32);
            if len32 > OPT_NUM || ip.add(len) == end {
                if MODE == DICT_MATCH_STATE {
                    compares = 0;
                }
                break;
            }
        }
        if *mat.wrapping_add(len) < *ip.add(len) {
            *smaller = idx;
            common_small = len;
            if idx <= bt_low {
                smaller = dummy.as_mut_ptr();
                break;
            }
            smaller = node.add(1);
            idx = *smaller;
        } else {
            *larger = idx;
            common_large = len;
            if idx <= bt_low {
                larger = dummy.as_mut_ptr();
                break;
            }
            larger = node;
            idx = *larger;
        }
        compares -= 1;
    }
    larger.write(0);
    smaller.write(0);

    if MODE == DICT_MATCH_STATE && compares != 0 {
        let h = hash(ip, (*dms).cParams.hashLog, MLS);
        let mut didx = *(*dms).hashTable.add(h);
        common_small = 0;
        common_large = 0;
        while compares != 0 && didx > dlow {
            let node = bt_node((*dms).chainTable, didx, dmask);
            let known = common_small.min(common_large);
            let mut mat = dbase.wrapping_add(didx as usize);
            let len = known + count_2segments(ip.add(known), mat.add(known), end, dend, prefix);
            let len32 = len as u32;
            if didx.wrapping_add(len32) >= dhigh {
                mat = base.wrapping_add(didx as usize).wrapping_add(delta as usize);
            }
            if len32 > best {
                let mapped = didx.wrapping_add(delta);
                if len32 > match_end.wrapping_sub(mapped) {
                    match_end = mapped.wrapping_add(len32);
                }
                best = len32;
                push_match(matches, &mut n, curr.wrapping_sub(mapped).wrapping_add(3), len32);
                if len32 > OPT_NUM || ip.add(len) == end {
                    break;
                }
            }
            if didx <= dbt_low {
                break;
            }
            if *mat.wrapping_add(len) < *ip.add(len) {
                common_small = len;
                didx = *node.add(1);
            } else {
                common_large = len;
                didx = *node;
            }
            compares -= 1;
        }
    }
    (*ms).nextToUpdate = match_end.wrapping_sub(8);
    n
}

struct OptLdm {
    seqs: RawSeqStore,
    start: u32,
    end: u32,
    offset: u32,
}

impl OptLdm {
    unsafe fn new(seqs: *const RawSeqStore, size: u32) -> Self {
        let mut state = Self {
            seqs: if seqs.is_null() {
                RawSeqStore {
                    seq: ptr::null_mut(),
                    pos: 0,
                    posInSequence: 0,
                    size: 0,
                    capacity: 0,
                }
            } else {
                *seqs
            },
            start: 0,
            end: 0,
            offset: 0,
        };
        state.next(0, size);
        state
    }

    unsafe fn skip(&mut self, bytes: u32) {
        let mut pos = (self.seqs.posInSequence as u32).wrapping_add(bytes);
        while pos != 0 && self.seqs.pos < self.seqs.size {
            let seq = *self.seqs.seq.add(self.seqs.pos);
            let span = seq.litLength.wrapping_add(seq.matchLength);
            if pos < span {
                self.seqs.posInSequence = pos as usize;
                break;
            }
            pos -= span;
            self.seqs.pos += 1;
        }
        if pos == 0 || self.seqs.pos == self.seqs.size {
            self.seqs.posInSequence = 0;
        }
    }

    unsafe fn next(&mut self, pos: u32, remaining: u32) {
        if self.seqs.pos >= self.seqs.size {
            self.start = u32::MAX;
            self.end = u32::MAX;
            return;
        }
        let seq = *self.seqs.seq.add(self.seqs.pos);
        let in_seq = self.seqs.posInSequence as u32;
        let literals = seq.litLength.saturating_sub(in_seq);
        let len = if literals == 0 {
            seq.matchLength.wrapping_sub(in_seq.wrapping_sub(seq.litLength))
        } else {
            seq.matchLength
        };
        if literals >= remaining {
            self.start = u32::MAX;
            self.end = u32::MAX;
            self.skip(remaining);
            return;
        }
        let block_end = pos.wrapping_add(remaining);
        self.start = pos.wrapping_add(literals);
        self.end = self.start.wrapping_add(len);
        self.offset = seq.offset;
        if self.end > block_end {
            self.end = block_end;
            self.skip(remaining);
        } else {
            self.skip(literals.wrapping_add(len));
        }
    }

    unsafe fn process(
        &mut self,
        matches: *mut Match,
        n: &mut usize,
        pos: u32,
        remaining: u32,
        min_match: u32,
    ) {
        if self.seqs.pos >= self.seqs.size {
            return;
        }
        if pos >= self.end {
            if pos > self.end {
                self.skip(pos - self.end);
            }
            self.next(pos, remaining);
        }
        if pos >= self.start && pos < self.end {
            let len = self.end - pos;
            if len >= min_match
                && (*n == 0 || (len > (*matches.add(*n - 1)).len && *n < OPT_NUM as usize))
            {
                push_match(matches, n, self.offset.wrapping_add(3), len);
            }
        }
    }
}

#[inline]
fn opt_at(opt: *mut Optimal, pos: u32) -> *mut Optimal {
    opt.wrapping_add(pos as usize)
}

unsafe fn compress_opt<const LEVEL: u8, const MODE: u8, const MLS: u32>(
    ms: *mut ZSTD_MatchState_t,
    ss: *mut SeqStore_t,
    reps: *mut u32,
    src: *const u8,
    size: usize,
) -> usize {
    let o = ptr::addr_of_mut!((*ms).opt);
    let opt = (*o).priceTable;
    let matches = (*o).matchTable;
    let end = src.wrapping_add(size);
    let limit = end.wrapping_sub(8);
    let prefix = (*ms).window.base.wrapping_add((*ms).window.dictLimit as usize);
    let sufficient = (*ms).cParams.targetLength.min(OPT_NUM - 1);
    let min_match = if (*ms).cParams.minMatch == 3 { 3 } else { 4 };
    let mut next3 = (*ms).nextToUpdate;
    let mut ldm = OptLdm::new((*ms).ldmSeqStore, size as u32);
    let mut last = MaybeUninit::<Optimal>::zeroed();
    let last = last.as_mut_ptr();
    let mut ip = src.wrapping_add(usize::from(src == prefix));
    let mut anchor = src;
    rescale_freqs::<LEVEL>(o, src, size);

    while size > 8 && ip < limit {
        let litlen = distance(ip, anchor) as u32;
        let rep = reps.cast::<[u32; 3]>().read();
        let mut n = get_matches::<MODE, MLS>(
            matches, ms, &mut next3, ip, end, rep, u32::from(litlen == 0), min_match,
        );
        ldm.process(matches, &mut n, index(ip, src), index(end, ip), min_match);
        if n == 0 {
            ip = ip.add(1);
            continue;
        }

        (*opt).mlen = 0;
        (*opt).litlen = litlen;
        (*opt).price = ll_price::<LEVEL>(litlen, o);
        (*opt).rep = rep;

        let (mut cur, last_pos) = 'parse: {
            let longest = *matches.add(n - 1);
            if longest.len > sufficient {
                (*last).litlen = 0;
                (*last).mlen = longest.len;
                (*last).off = longest.off;
                break 'parse (0, longest.len);
            }

            let mut pos = 1;
            while pos < min_match {
                let p = opt_at(opt, pos);
                (*p).price = INF;
                (*p).mlen = 0;
                (*p).litlen = litlen + pos;
                pos += 1;
            }
            for j in 0..n {
                let m = *matches.add(j);
                while pos <= m.len {
                    let p = opt_at(opt, pos);
                    (*p).mlen = pos;
                    (*p).off = m.off;
                    (*p).litlen = 0;
                    (*p).price = (*opt).price + match_price::<LEVEL>(m.off, pos, o) + ll_price::<LEVEL>(0, o);
                    pos += 1;
                }
            }
            let mut last_pos = pos - 1;
            (*opt_at(opt, pos)).price = INF;

            let mut cur = 1;
            while cur <= last_pos {
                let inr = ip.add(cur as usize);
                let p = opt_at(opt, cur);
                let prev = opt_at(opt, cur - 1);
                let llen = (*prev).litlen + 1;
                let price = (*prev).price + literal_price::<LEVEL>(inr.sub(1), o)
                    + (ll_price::<LEVEL>(llen, o) - ll_price::<LEVEL>(llen - 1, o));

                if price <= (*p).price {
                    let mut prev_match = MaybeUninit::<Optimal>::uninit();
                    ptr::copy_nonoverlapping(p, prev_match.as_mut_ptr(), 1);
                    let old = prev_match.as_ptr();
                    ptr::copy_nonoverlapping(prev, p, 1);
                    (*p).litlen = llen;
                    (*p).price = price;
                    if LEVEL >= 1 && (*old).litlen == 0 {
                        let delta1 = ll_price::<LEVEL>(1, o) - ll_price::<LEVEL>(0, o);
                        if delta1 < 0 && inr < end {
                            let lit = literal_price::<LEVEL>(inr, o);
                            let with_one = (*old).price + lit + delta1;
                            let with_more = price + lit
                                + (ll_price::<LEVEL>(llen + 1, o) - ll_price::<LEVEL>(llen, o));
                            let next = opt_at(opt, cur + 1);
                            if with_one < with_more && with_one < (*next).price {
                                let from = opt_at(opt, cur - (*old).mlen);
                                let new = new_rep((*from).rep, (*old).off, u32::from((*from).litlen == 0));
                                ptr::copy_nonoverlapping(old, next, 1);
                                (*next).rep = new;
                                (*next).litlen = 1;
                                (*next).price = with_one;
                                last_pos = last_pos.max(cur + 1);
                            }
                        }
                    }
                }

                if (*p).litlen == 0 {
                    let from = opt_at(opt, cur - (*p).mlen);
                    (*p).rep = new_rep((*from).rep, (*p).off, u32::from((*from).litlen == 0));
                }
                if inr > limit {
                    cur += 1;
                    continue;
                }
                if cur == last_pos {
                    break;
                }
                if LEVEL == 0 && (*opt_at(opt, cur + 1)).price <= (*p).price + 128 {
                    cur += 1;
                    continue;
                }

                let base_price = (*p).price + ll_price::<LEVEL>(0, o);
                n = get_matches::<MODE, MLS>(
                    matches, ms, &mut next3, inr, end, (*p).rep, u32::from((*p).litlen == 0), min_match,
                );
                ldm.process(matches, &mut n, index(inr, src), index(end, inr), min_match);
                if n == 0 {
                    cur += 1;
                    continue;
                }

                let longest = *matches.add(n - 1);
                if longest.len > sufficient
                    || cur + longest.len >= OPT_NUM
                    || inr.add(longest.len as usize) >= end
                {
                    (*last).mlen = longest.len;
                    (*last).off = longest.off;
                    (*last).litlen = 0;
                    break 'parse (cur, cur + longest.len);
                }

                let mut start_ml = min_match;
                for j in 0..n {
                    let m = *matches.add(j);
                    for mlen in (start_ml..=m.len).rev() {
                        let pos = cur + mlen;
                        let to = opt_at(opt, pos);
                        let price = base_price + match_price::<LEVEL>(m.off, mlen, o);
                        if pos > last_pos || price < (*to).price {
                            while last_pos < pos {
                                last_pos += 1;
                                let init = opt_at(opt, last_pos);
                                (*init).price = INF;
                                (*init).litlen = 1;
                            }
                            (*to).mlen = mlen;
                            (*to).off = m.off;
                            (*to).litlen = 0;
                            (*to).price = price;
                        } else if LEVEL == 0 {
                            break;
                        }
                    }
                    start_ml = m.len + 1;
                }
                (*opt_at(opt, last_pos + 1)).price = INF;
                cur += 1;
            }
            ptr::copy_nonoverlapping(opt_at(opt, last_pos), last, 1);
            (last_pos - (*last).mlen, last_pos)
        };

        if (*last).mlen == 0 {
            ip = ip.add(last_pos as usize);
            continue;
        }
        if (*last).litlen == 0 {
            let from = opt_at(opt, cur);
            reps.cast::<[u32; 3]>().write(new_rep(
                (*from).rep, (*last).off, u32::from((*from).litlen == 0),
            ));
        } else {
            reps.cast::<[u32; 3]>().write((*last).rep);
            cur -= (*last).litlen;
        }

        let store_end = cur + 2;
        let mut store_start = store_end;
        let mut stretch_pos = cur;
        ptr::copy_nonoverlapping(last, opt_at(opt, store_end), 1);
        loop {
            let from = opt_at(opt, stretch_pos);
            let llen = (*from).litlen;
            let mlen = (*from).mlen;
            (*opt_at(opt, store_start)).litlen = llen;
            if mlen == 0 {
                break;
            }
            store_start -= 1;
            ptr::copy(from, opt_at(opt, store_start), 1);
            stretch_pos -= llen + mlen;
        }

        for pos in store_start..=store_end {
            let p = opt_at(opt, pos);
            let llen = (*p).litlen;
            let mlen = (*p).mlen;
            if mlen == 0 {
                ip = anchor.add(llen as usize);
                continue;
            }
            let off = (*p).off;
            update_stats(o, llen, anchor, off, mlen);
            store_sequence(ss, llen, anchor, end, off, mlen);
            anchor = anchor.add((llen + mlen) as usize);
            ip = anchor;
        }
        set_base_prices::<LEVEL>(o);
    }
    distance(end, anchor)
}

#[inline]
unsafe fn compress<const LEVEL: u8, const MODE: u8>(
    ms: *mut ZSTD_MatchState_t,
    seq_store: *mut SeqStore_t,
    rep: *mut u32,
    src: *const c_void,
    src_size: usize,
) -> usize {
    let src = src.cast::<u8>();
    match (*ms).cParams.minMatch.clamp(3, 6) {
        3 => compress_opt::<LEVEL, MODE, 3>(ms, seq_store, rep, src, src_size),
        4 => compress_opt::<LEVEL, MODE, 4>(ms, seq_store, rep, src, src_size),
        5 => compress_opt::<LEVEL, MODE, 5>(ms, seq_store, rep, src, src_size),
        _ => compress_opt::<LEVEL, MODE, 6>(ms, seq_store, rep, src, src_size),
    }
}

macro_rules! export_compressor {
    ($name:ident, $level:literal, $mode:ident) => {
        /// The input window, match tables, sequence store, and three repeat
        /// offsets must meet the upstream block-compressor preconditions.
        #[no_mangle]
        pub unsafe extern "C" fn $name(
            ms: *mut ZSTD_MatchState_t,
            seqStore: *mut SeqStore_t,
            rep: *mut u32,
            src: *const c_void,
            srcSize: usize,
        ) -> usize {
            compress::<$level, $mode>(ms, seqStore, rep, src, srcSize)
        }
    };
}

export_compressor!(ZSTD_compressBlock_btopt, 0, NO_DICT);
export_compressor!(ZSTD_compressBlock_btopt_dictMatchState, 0, DICT_MATCH_STATE);
export_compressor!(ZSTD_compressBlock_btopt_extDict, 0, EXT_DICT);
export_compressor!(ZSTD_compressBlock_btultra, 2, NO_DICT);
export_compressor!(ZSTD_compressBlock_btultra_dictMatchState, 2, DICT_MATCH_STATE);
export_compressor!(ZSTD_compressBlock_btultra_extDict, 2, EXT_DICT);

/// The input window, match tables, sequence store, and three repeat offsets
/// must meet the upstream block-compressor preconditions.
#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressBlock_btultra2(
    ms: *mut ZSTD_MatchState_t,
    seqStore: *mut SeqStore_t,
    rep: *mut u32,
    src: *const c_void,
    srcSize: usize,
) -> usize {
    let curr = index(src.cast(), (*ms).window.base);
    if (*ms).opt.litLengthSum == 0
        && (*seqStore).sequences == (*seqStore).sequencesStart
        && (*ms).window.dictLimit == (*ms).window.lowLimit
        && curr == (*ms).window.dictLimit
        && srcSize > 8
    {
        let mut temp_rep = rep.cast::<[u32; 3]>().read();
        compress::<2, NO_DICT>(ms, seqStore, temp_rep.as_mut_ptr(), src, srcSize);
        (*seqStore).lit = (*seqStore).litStart;
        (*seqStore).sequences = (*seqStore).sequencesStart;
        (*seqStore).longLengthType = 0;
        (*ms).window.base = (*ms).window.base.wrapping_sub(srcSize);
        (*ms).window.dictLimit = (*ms).window.dictLimit.wrapping_add(srcSize as u32);
        (*ms).window.lowLimit = (*ms).window.dictLimit;
        (*ms).nextToUpdate = (*ms).window.dictLimit;
    }
    compress::<2, NO_DICT>(ms, seqStore, rep, src, srcSize)
}
