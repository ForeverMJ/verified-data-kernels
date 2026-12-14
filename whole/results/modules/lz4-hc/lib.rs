#![crate_type = "cdylib"]
#![allow(non_camel_case_types, non_snake_case)]

// Rust translation of the LZ4 HC codec.
// Original codec copyright (C) 2011-2020, Yann Collet.
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions are met:
// * Redistributions of source code must retain the above copyright notice,
//   this list of conditions and the following disclaimer.
// * Redistributions in binary form must reproduce the above copyright notice,
//   this list of conditions and the following disclaimer in the documentation
//   and/or other materials provided with the distribution.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
// AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
// IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
// ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE
// LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
// CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
// SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
// INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
// CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
// ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
// POSSIBILITY OF SUCH DAMAGE.

use std::alloc::{alloc, alloc_zeroed, dealloc, Layout};
use std::ffi::{c_char, c_int, c_void};
use std::mem::{align_of, size_of, ManuallyDrop};
use std::ptr::{self, null, null_mut};

const HASH_SIZE: usize = 1 << 15;
const MID_HALF: usize = HASH_SIZE / 2;
const WINDOW: u32 = 1 << 16;
const DISTANCE: u32 = WINDOW - 1;
const MAX_INPUT: u32 = 0x7e00_0000;
const MIN_MATCH: i32 = 4;
const LAST_LITERALS: i32 = 5;
const MF_LIMIT: i32 = 12;
const OPT_LIMIT: i32 = 1 << 12;

#[repr(C)]
struct Context {
    hash: [u32; HASH_SIZE],
    chain: [u16; WINDOW as usize],
    end: *const u8,
    prefix: *const u8,
    dict: *const u8,
    dict_limit: u32,
    low_limit: u32,
    next: u32,
    level: i16,
    favor: i8,
    workspace: i8,
    attached: *const Context,
}

#[repr(C)]
pub union LZ4_streamHC_t {
    min_size: [u8; 262200],
    context: ManuallyDrop<Context>,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Opt {
    price: i32,
    off: i32,
    len: i32,
    literals: i32,
}

const STATE_SIZE: usize = size_of::<LZ4_streamHC_t>();
const STATE_ALIGN: usize = align_of::<LZ4_streamHC_t>();
const OPT_COUNT: usize = OPT_LIMIT as usize + 3;
const WORK_SIZE: usize = size_of::<Opt>() * OPT_COUNT;
const FULL_SIZE: usize = STATE_SIZE + WORK_SIZE;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Strategy {
    Mid,
    Chain,
    Optimal,
}

#[derive(Clone, Copy)]
struct Params {
    strategy: Strategy,
    searches: i32,
    target: i32,
    seq_searches: i32,
    copy_min: i32,
}

fn level_value(level: i32) -> i32 {
    if level < 1 { 9 } else { level.min(12) }
}

fn params(level: i32) -> Params {
    let l = level_value(level);
    let (strategy, searches, target, seq_searches, copy_min) = match l {
        1 | 2 => (Strategy::Mid, 2, 16, 0, 4096),
        3..=9 => (Strategy::Chain, 1 << (l - 1), 16, 0, 4096),
        10 => (Strategy::Optimal, 96, 64, 1, 4096),
        11 => (Strategy::Optimal, 512, 128, 2, 2048),
        _ => (Strategy::Optimal, 16384, 4096, 64, 1024),
    };
    Params { strategy, searches, target, seq_searches, copy_min }
}

fn bound(n: i32) -> i32 {
    if n as u32 > MAX_INPUT { 0 } else { n + n / 255 + 16 }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Limit {
    None,
    Limited,
    Fill,
}

fn output_limit(n: i32, capacity: i32) -> Limit {
    if capacity < bound(n) { Limit::Limited } else { Limit::None }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DictMode {
    Local,
    Attached,
    PrefixOnly,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pattern {
    Off,
    Long,
    All,
}

#[derive(Clone, Copy, Default)]
struct Match {
    off: i32,
    len: i32,
    back: i32,
}

#[inline]
fn distance(end: *const u8, start: *const u8) -> usize {
    (end as usize).wrapping_sub(start as usize)
}

#[inline]
fn index(c: &Context, p: *const u8) -> u32 {
    c.dict_limit.wrapping_add(distance(p, c.prefix) as u32)
}

#[inline]
fn prefix_size(c: &Context) -> usize {
    distance(c.end, c.prefix)
}

#[inline]
unsafe fn read16(p: *const u8) -> u16 {
    p.cast::<u16>().read_unaligned()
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
unsafe fn hash(p: *const u8) -> usize {
    (read32(p).wrapping_mul(2654435761) >> 17) as usize
}

#[inline]
unsafe fn hash4(p: *const u8) -> usize {
    (read32(p).wrapping_mul(2654435761) >> 18) as usize
}

#[inline]
unsafe fn hash8(p: *const u8) -> usize {
    MID_HALF
        + (((u64::from_le(read64(p)) << 8).wrapping_mul(58295818150454627)) >> 50)
            as usize
}

#[inline]
fn common_bytes(v: u64) -> usize {
    (if cfg!(target_endian = "little") {
        v.trailing_zeros()
    } else {
        v.leading_zeros()
    } / 8) as usize
}

#[inline]
unsafe fn count(a: *const u8, b: *const u8, limit: usize) -> usize {
    let mut n = 0;
    while limit - n >= 8 {
        let diff = read64(a.add(n)) ^ read64(b.add(n));
        if diff != 0 {
            return n + common_bytes(diff);
        }
        n += 8;
    }
    while n < limit && *a.add(n) == *b.add(n) {
        n += 1;
    }
    n
}

#[inline]
unsafe fn count_back(a: *const u8, b: *const u8, limit: usize) -> usize {
    let mut n = 0;
    while limit - n >= 4 {
        let d = read32(a.sub(n + 4)) ^ read32(b.sub(n + 4));
        if d != 0 {
            return n + (if cfg!(target_endian = "little") {
                d.leading_zeros()
            } else {
                d.trailing_zeros()
            } / 8) as usize;
        }
        n += 4;
    }
    while n < limit && *a.sub(n + 1) == *b.sub(n + 1) {
        n += 1;
    }
    n
}

#[inline]
unsafe fn run_forward(p: *const u8, limit: usize, byte: u8) -> usize {
    let word = u64::from_ne_bytes([byte; 8]);
    let mut n = 0;
    while limit - n >= 8 {
        let d = read64(p.add(n)) ^ word;
        if d != 0 {
            return n + common_bytes(d);
        }
        n += 8;
    }
    while n < limit && *p.add(n) == byte {
        n += 1;
    }
    n
}

#[inline]
unsafe fn run_back(p: *const u8, limit: usize, byte: u8) -> usize {
    let word = u32::from_ne_bytes([byte; 4]);
    let mut n = 0;
    while limit - n >= 4 && read32(p.sub(n + 4)) == word {
        n += 4;
    }
    while n < limit && *p.sub(n + 1) == byte {
        n += 1;
    }
    n
}

fn init_internal(c: &mut Context, start: *const u8) {
    let mut base = prefix_size(c) + c.dict_limit as usize;
    if base > (1 << 30) {
        c.hash.fill(0);
        c.chain.fill(u16::MAX);
        base = 0;
    }
    let base = base as u32 + WINDOW;
    c.next = base;
    c.prefix = start;
    c.end = start;
    c.dict = start;
    c.dict_limit = base;
    c.low_limit = base;
}

unsafe fn insert(c: &mut Context, p: *const u8) {
    let target = index(c, p);
    let mut idx = c.next;
    while idx < target {
        let h = hash(c.prefix.add((idx - c.dict_limit) as usize));
        let delta = idx.wrapping_sub(c.hash[h]).min(DISTANCE);
        c.chain[idx as u16 as usize] = delta as u16;
        c.hash[h] = idx;
        idx += 1;
    }
    c.next = target;
}

unsafe fn mid_fill(c: &mut Context, size: usize) {
    if size <= 8 {
        return;
    }
    let target = c.dict_limit + (size - 8) as u32;
    let mut idx = c.next;
    while idx < target {
        let p = c.prefix.add((idx - c.dict_limit) as usize);
        c.hash[hash4(p)] = idx;
        c.hash[hash8(p.add(1))] = idx + 1;
        idx += 3;
    }
    idx = if size > 32768 + 8 { target - 32768 } else { c.next };
    while idx < target {
        c.hash[hash8(c.prefix.add((idx - c.dict_limit) as usize))] = idx;
        idx += 1;
    }
    c.next = target;
}

unsafe fn drop_positions(c: &mut Context, start: *const u8, n: usize, strategy: Strategy) {
    let start_idx = index(c, start);
    if n > HASH_SIZE {
        for v in &mut c.hash {
            if *v >= start_idx {
                *v = 0;
            }
        }
    } else {
        for i in 0..n {
            let idx = start_idx + i as u32;
            let p = start.add(i);
            if strategy == Strategy::Mid {
                let h4 = hash4(p);
                let h8 = hash8(p);
                if c.hash[h4] == idx {
                    c.hash[h4] = 0;
                }
                if c.hash[h8] == idx {
                    c.hash[h8] = 0;
                }
            } else {
                let h = hash(p);
                if c.hash[h] == idx {
                    c.hash[h] = 0;
                }
            }
        }
    }
}

unsafe fn set_external(c: &mut Context, block: *const u8) {
    let end_index = index(c, c.end);
    if params(c.level as i32).strategy != Strategy::Mid {
        if prefix_size(c) >= 4 {
            insert(c, c.end.sub(3));
        }
        for i in c.next..end_index {
            c.chain[i as u16 as usize] = 0;
        }
    }
    c.low_limit = c.dict_limit;
    c.dict = c.prefix;
    c.dict_limit = end_index;
    c.prefix = block;
    c.end = block;
    c.next = end_index;
    c.attached = null();
}

struct Output {
    src: *const u8,
    dst: *mut u8,
    pos: i32,
    anchor: i32,
    written: i32,
    capacity: i32,
    end: i32,
    limit: Limit,
}

impl Output {
    fn new(src: *const u8, dst: *mut u8, capacity: i32, limit: Limit) -> Self {
        Self {
            src,
            dst,
            pos: 0,
            anchor: 0,
            written: 0,
            capacity,
            end: capacity - if limit == Limit::Fill { LAST_LITERALS } else { 0 },
            limit,
        }
    }

    #[inline]
    unsafe fn put(&mut self, b: u8) {
        self.dst.add(self.written as usize).write(b);
        self.written += 1;
    }

    #[inline]
    unsafe fn extra(&mut self, mut n: i32) {
        while n >= 255 {
            self.put(255);
            n -= 255;
        }
        self.put(n as u8);
    }

    #[inline]
    unsafe fn copy_literals(&mut self, n: i32) {
        if n != 0 {
            ptr::copy_nonoverlapping(
                self.src.add(self.anchor as usize),
                self.dst.add(self.written as usize),
                n as usize,
            );
            self.written += n;
        }
    }

    unsafe fn sequence(&mut self, m: Match, limit: Limit) -> bool {
        let token = self.written;
        let ll = self.pos - self.anchor;
        if limit != Limit::None && self.end - token - 1 < ll / 255 + ll + 8 {
            return false;
        }
        self.put((ll.min(15) as u8) << 4);
        if ll >= 15 {
            self.extra(ll - 15);
        }
        self.copy_literals(ll);
        let off = (m.off as u16).to_le_bytes();
        self.put(off[0]);
        self.put(off[1]);
        let ml = m.len - MIN_MATCH;
        if limit != Limit::None && self.end - self.written < ml / 255 + 6 {
            self.written = token;
            return false;
        }
        *self.dst.add(token as usize) += ml.min(15) as u8;
        if ml >= 15 {
            self.extra(ml - 15);
        }
        self.pos += m.len;
        self.anchor = self.pos;
        true
    }

    unsafe fn last_sequence(&mut self, mut m: Match) {
        let ll = self.pos - self.anchor;
        let ll_cost = 1 + (ll + 240) / 255 + ll;
        let available = self.end - 3 - self.written;
        if ll_cost <= available {
            let largest = 18 + i64::from(available - ll_cost) * 255;
            m.len = i64::from(m.len).min(largest) as i32;
            if i64::from(self.capacity - self.written - ll_cost - 3) + i64::from(m.len)
                >= i64::from(MF_LIMIT)
            {
                self.sequence(m, Limit::None);
            }
        }
    }

    unsafe fn finish(&mut self, n: i32, consumed: *mut i32) -> i32 {
        let mut ll = n - self.anchor;
        let total = 1 + (ll + 240) / 255 + ll;
        if self.limit != Limit::None && self.capacity - self.written < total {
            if self.limit != Limit::Fill {
                return 0;
            }
            ll = self.capacity - self.written - 1;
            ll -= (ll + 241) / 256;
        }
        self.put((ll.min(15) as u8) << 4);
        if ll >= 15 {
            self.extra(ll - 15);
        }
        self.copy_literals(ll);
        self.pos = self.anchor + ll;
        consumed.write(self.pos);
        self.written
    }

    unsafe fn overflow(&mut self, m: Match, n: i32, consumed: *mut i32) -> i32 {
        if self.limit != Limit::Fill {
            return 0;
        }
        self.last_sequence(m);
        self.finish(n, consumed)
    }
}

unsafe fn attached_chain(
    d: &Context,
    ip: *const u8,
    ip_idx: u32,
    low: *const u8,
    high: *const u8,
    global_end: u32,
    mut best: Match,
    mut attempts: i32,
) -> Match {
    let end = index(d, d.end);
    let mut di = d.hash[hash(ip)];
    let mut gi = di.wrapping_add(global_end).wrapping_sub(end);
    let forward = distance(high, ip);
    let look_back = distance(ip, low);
    let max_len = distance(high, low) as i32;
    let pattern = read32(ip);
    while ip_idx.wrapping_sub(gi) <= DISTANCE && attempts > 0 && best.len < max_len {
        let p = d.prefix.wrapping_add(di.wrapping_sub(d.dict_limit) as usize);
        if read32(p) == pattern {
            let limit = forward.min((end - di) as usize);
            let back = count_back(ip, p, look_back.min(distance(p, d.prefix)));
            let len = (4 + count(ip.add(4), p.add(4), limit - 4) + back) as i32;
            if len > best.len {
                best = Match {
                    off: ip_idx.wrapping_sub(gi) as i32,
                    len,
                    back: -(back as i32),
                };
            }
        }
        let delta = d.chain[di as u16 as usize] as u32;
        di = di.wrapping_sub(delta);
        gi = gi.wrapping_sub(delta);
        attempts -= 1;
    }
    best
}

unsafe fn attached_mid(
    d: &Context,
    ip: *const u8,
    ip_idx: u32,
    high: *const u8,
    global_end: u32,
) -> Match {
    if params(d.level as i32).strategy != Strategy::Mid {
        return attached_chain(d, ip, ip_idx, ip, high, global_end,
                              Match { len: 3, ..Match::default() }, 2);
    }
    let end = index(d, d.end);
    for h in [hash8(ip), hash4(ip)] {
        let di = d.hash[h];
        let gi = di.wrapping_add(global_end).wrapping_sub(end);
        let off = ip_idx.wrapping_sub(gi);
        if off <= DISTANCE {
            let p = d.prefix.wrapping_add(di.wrapping_sub(d.dict_limit) as usize);
            let len = count(ip, p, distance(high, ip).min((end - di) as usize));
            if len >= 4 {
                return Match { off: off as i32, len: len as i32, back: 0 };
            }
        }
    }
    Match::default()
}

#[inline]
unsafe fn mid_count(c: &Context, ip: *const u8, idx: u32, pos: u32, high: *const u8) -> i32 {
    if idx.wrapping_sub(pos) > DISTANCE {
        return 0;
    }
    let n = distance(high, ip);
    if pos >= c.dict_limit {
        count(ip, c.prefix.add((pos - c.dict_limit) as usize), n) as i32
    } else if pos >= c.low_limit {
        count(
            ip,
            c.dict.add((pos - c.low_limit) as usize),
            n.min((c.dict_limit - pos) as usize),
        ) as i32
    } else {
        0
    }
}

unsafe fn compress_mid(c: &mut Context, mut out: Output, n: i32, consumed: *mut i32,
                       mode: DictMode) -> i32 {
    let mut referenced_end = 0;
    if n >= MF_LIMIT + 1 {
        let mf = n - MF_LIMIT;
        let high = out.src.add((n - LAST_LITERALS) as usize);
        let insert_limit = index(c, out.src.add((n - 8) as usize));
        while out.pos <= mf {
            let mut ip = out.src.add(out.pos as usize);
            let idx = index(c, ip);
            let h8 = hash8(ip);
            let h4 = hash4(ip);
            let pos8 = c.hash[h8];
            let pos4 = c.hash[h4];
            c.hash[h8] = idx;
            let mut len = mid_count(c, ip, idx, pos8, high);
            let mut off = idx.wrapping_sub(pos8);
            if len < 4 {
                c.hash[h4] = idx;
                len = mid_count(c, ip, idx, pos4, high);
                off = idx.wrapping_sub(pos4);
            }
            if len >= 4 {
                if len < 8 && out.pos < mf {
                    let next = ip.add(1);
                    let h = hash8(next);
                    let p = c.hash[h];
                    let next_len = mid_count(c, next, idx + 1, p, high);
                    if next_len > len && p != idx {
                        c.hash[h] = idx + 1;
                        out.pos += 1;
                        ip = next;
                        len = next_len;
                        off = (idx + 1).wrapping_sub(p);
                    }
                }
            } else if mode == DictMode::Attached
                && idx.wrapping_sub(c.low_limit) < DISTANCE - 8
            {
                let m = attached_mid(&*c.attached, ip, idx, high, c.low_limit);
                len = m.len;
                off = m.off as u32;
            }
            if len < 4 {
                out.pos += 1 + ((out.pos - out.anchor) >> 9);
                continue;
            }

            while out.pos > out.anchor
                && distance(ip, c.prefix) as u32 > off
                && *ip.sub(1) == *ip.sub(off as usize + 1)
            {
                out.pos -= 1;
                ip = ip.sub(1);
                len += 1;
            }
            let start = index(c, ip);
            c.hash[hash8(ip.add(1))] = start + 1;
            c.hash[hash8(ip.add(2))] = start + 2;
            c.hash[hash4(ip.add(1))] = start + 1;
            let m = Match { off: off as i32, len, back: 0 };
            if !out.sequence(m, out.limit) {
                if out.limit != Limit::Fill {
                    return 0;
                }
                referenced_end = out.pos + len;
                out.last_sequence(m);
                break;
            }

            ip = out.src.add(out.pos as usize);
            let end = index(c, ip);
            if end - 2 < insert_limit {
                if distance(ip, c.prefix) > 5 {
                    c.hash[hash8(ip.sub(5))] = end - 5;
                }
                c.hash[hash8(ip.sub(3))] = end - 3;
                c.hash[hash8(ip.sub(2))] = end - 2;
                c.hash[hash4(ip.sub(2))] = end - 2;
                c.hash[hash4(ip.sub(1))] = end - 1;
            }
        }
    }
    referenced_end = referenced_end.max(out.pos);
    let result = out.finish(n, consumed);
    if result != 0 && out.pos < referenced_end {
        let drop_end = referenced_end.min(n - 8);
        if out.pos < drop_end {
            drop_positions(c, out.src.add(out.pos as usize), (drop_end - out.pos) as usize,
                           Strategy::Mid);
        }
    }
    result
}

#[inline]
fn protects_dict_end(prefix: u32, idx: u32) -> bool {
    (prefix - 1).wrapping_sub(idx) >= 3
}

fn sparsest_chain(c: &Context, idx: u32, longest: i32, chain_pos: &mut u32) -> u32 {
    let mut best = 1;
    let end = longest - MIN_MATCH + 1;
    let mut accel = 16;
    let mut pos = 0;
    while pos < end {
        let delta = c.chain[idx.wrapping_add(pos as u32) as u16 as usize] as u32;
        let step = accel >> 4;
        accel += 1;
        if delta > best {
            best = delta;
            *chain_pos = pos as u32;
            accel = 16;
        }
        pos += step;
    }
    best
}

unsafe fn pattern_segment(
    c: &Context,
    candidate: u32,
    pattern: u32,
    high: *const u8,
    lowest: u32,
) -> Option<(usize, usize)> {
    let external = candidate < c.dict_limit;
    let dict_end = c.dict.wrapping_add((c.dict_limit - c.low_limit) as usize);
    let (p, start, end) = if external {
        (c.dict.add((candidate - c.low_limit) as usize), c.dict, dict_end)
    } else {
        (c.prefix.add((candidate - c.dict_limit) as usize), c.prefix, high)
    };
    if read32(p) != pattern {
        return None;
    }
    // Pattern analysis is entered only for a four-byte word of identical bytes.
    let byte = pattern as u8;
    let available = distance(end, p);
    let mut forward = 4 + run_forward(p.add(4), available - 4, byte);
    if external && forward == available {
        forward += run_forward(c.prefix, distance(high, c.prefix), byte);
    }
    let before = distance(p, start);
    let mut back = run_back(p, before, byte);
    if !external && back == before && c.low_limit < c.dict_limit {
        back += run_back(dict_end, distance(dict_end, c.dict), byte);
    }
    Some((forward, back.min((candidate - lowest) as usize)))
}

#[derive(Clone, Copy)]
struct Search {
    attempts: i32,
    pattern: Pattern,
    swap: bool,
    mode: DictMode,
    favor: bool,
}

unsafe fn wider(
    c: &mut Context,
    ip: *const u8,
    low: *const u8,
    high: *const u8,
    longest: i32,
    search: Search,
) -> Match {
    let ip_idx = index(c, ip);
    let within_start = c.low_limit.wrapping_add(WINDOW) > ip_idx;
    let lowest = if within_start { c.low_limit } else { ip_idx - DISTANCE };
    let look_back = distance(ip, low);
    let max_len = distance(high, low) as i32;
    let available = distance(high, ip);
    let pattern = read32(ip);
    let mut attempts = search.attempts;
    let mut best = Match { len: longest, ..Match::default() };
    let mut chain_pos = 0;
    let mut repeated_len = None;

    insert(c, ip);
    let mut mi = c.hash[hash(ip)];
    if best.len < max_len {
        while mi >= lowest && attempts > 0 {
            let next_delta = c.chain[mi.wrapping_add(chain_pos) as u16 as usize] as u32;
            let mut len = 0;
            let mut back = 0;
            attempts -= 1;

            if search.favor && ip_idx.wrapping_sub(mi) < 8 {
                // Short offsets are skipped when favoring the decoder.
            } else if search.mode == DictMode::PrefixOnly || mi >= c.dict_limit {
                let p = c.prefix.add((mi - c.dict_limit) as usize);
                let tail = (best.len - 1) as usize;
                if read16(low.add(tail)) == read16(p.add(tail - look_back))
                    && read32(p) == pattern
                {
                    back = count_back(ip, p, look_back.min(distance(p, c.prefix)));
                    len = (4 + count(ip.add(4), p.add(4), available - 4) + back) as i32;
                }
            } else if mi <= c.dict_limit - 4 {
                let p = c.dict.add((mi - c.low_limit) as usize);
                if read32(p) == pattern {
                    let span = available.min((c.dict_limit - mi) as usize);
                    let mut forward = 4 + count(ip.add(4), p.add(4), span - 4);
                    if forward == span && span < available {
                        forward += count(ip.add(forward), c.prefix, available - forward);
                    }
                    back = count_back(ip, p, look_back.min(distance(p, c.dict)));
                    len = (forward + back) as i32;
                }
            }

            if len > best.len {
                best = Match {
                    len,
                    off: ip_idx.wrapping_sub(mi) as i32,
                    back: -(back as i32),
                };
                if len >= max_len {
                    break;
                }
            }

            if search.swap && len == best.len && mi.wrapping_add(best.len as u32) <= ip_idx {
                let delta = sparsest_chain(c, mi, best.len, &mut chain_pos);
                if delta > 1 {
                    if delta > mi {
                        break;
                    }
                    mi -= delta;
                    continue;
                }
            }

            if search.pattern != Pattern::Off && chain_pos == 0 && next_delta == 1 {
                let candidate = mi - 1;
                let run = *repeated_len.get_or_insert_with(|| {
                    let byte = pattern as u8;
                    if pattern != u32::from_ne_bytes([byte; 4]) {
                        return 0;
                    }
                    let n = 4 + run_forward(ip.add(4), available - 4, byte);
                    if search.pattern == Pattern::Long && n < 24 { 0 } else { n }
                });
                if run != 0 && candidate >= lowest && protects_dict_end(c.dict_limit, candidate) {
                    if let Some((forward, back_len)) =
                        pattern_segment(c, candidate, pattern, high, lowest)
                    {
                        let segment = forward + back_len;
                        let full = segment >= run && forward <= run;
                        let next = if full {
                            candidate + forward as u32 - run as u32
                        } else {
                            candidate - back_len as u32
                        };
                        if !protects_dict_end(c.dict_limit, next) {
                            mi = c.dict_limit;
                            continue;
                        }
                        mi = next;
                        if !full && look_back == 0 {
                            let max = segment.min(run) as i32;
                            if best.len < max {
                                let off = ip_idx.wrapping_sub(mi);
                                if off > DISTANCE {
                                    break;
                                }
                                best.len = max;
                                best.off = off as i32;
                                if best.len >= max_len {
                                    break;
                                }
                            }
                            let delta = c.chain[mi as u16 as usize] as u32;
                            if delta > mi {
                                break;
                            }
                            mi -= delta;
                        }
                        continue;
                    }
                }
            }
            mi = mi.wrapping_sub(next_delta);
        }
    }
    if search.mode == DictMode::Attached && attempts > 0 && best.len < max_len && within_start {
        best = attached_chain(&*c.attached, ip, ip_idx, low, high, lowest, best, attempts);
    }
    best
}

unsafe fn compress_chain(c: &mut Context, mut out: Output, n: i32, consumed: *mut i32,
                         search: Search) -> i32 {
    consumed.write(0);
    if n < MF_LIMIT + 1 {
        return out.finish(n, consumed);
    }
    let src = out.src;
    let mf = n - MF_LIMIT;
    let high = src.add((n - LAST_LITERALS) as usize);
    'scan: while out.pos <= mf {
        let ip = src.add(out.pos as usize);
        let mut m1 = wider(c, ip, ip, high, 3, search);
        if m1.len < 4 {
            out.pos += 1;
            continue;
        }
        let mut start0 = out.pos;
        let mut m0 = m1;
        'second: loop {
            let mut start2 = 0;
            let mut m2 = Match::default();
            if out.pos + m1.len <= mf {
                start2 = out.pos + m1.len - 2;
                m2 = wider(c, src.add(start2 as usize), src.add(out.pos as usize),
                           high, m1.len, search);
                start2 += m2.back;
            }
            if m2.len <= m1.len {
                if !out.sequence(m1, out.limit) {
                    return out.overflow(m1, n, consumed);
                }
                continue 'scan;
            }
            if start0 < out.pos && start2 < out.pos + m0.len {
                out.pos = start0;
                m1 = m0;
            }
            if start2 - out.pos < 3 {
                out.pos = start2;
                m1 = m2;
                continue 'second;
            }

            loop {
                let gap = start2 - out.pos;
                if gap < 18 {
                    let new_len = m1.len.min(18).min(gap + m2.len - MIN_MATCH);
                    if new_len > gap {
                        start2 += new_len - gap;
                        m2.len -= new_len - gap;
                    }
                }

                let mut start3 = 0;
                let mut m3 = Match::default();
                if start2 + m2.len <= mf {
                    start3 = start2 + m2.len - 3;
                    m3 = wider(c, src.add(start3 as usize), src.add(start2 as usize),
                               high, m2.len, search);
                    start3 += m3.back;
                }

                let end1 = out.pos + m1.len;
                if m3.len > m2.len && start3 < end1 + 3 {
                    if start3 >= end1 {
                        if start2 < end1 {
                            m2.len -= end1 - start2;
                            start2 = end1;
                            if m2.len < MIN_MATCH {
                                start2 = start3;
                                m2 = m3;
                            }
                        }
                        if !out.sequence(m1, out.limit) {
                            return out.overflow(m1, n, consumed);
                        }
                        out.pos = start3;
                        m1 = m3;
                        start0 = start2;
                        m0 = m2;
                        continue 'second;
                    }
                    start2 = start3;
                    m2 = m3;
                    continue;
                }

                if start2 < end1 {
                    m1.len = start2 - out.pos;
                }
                if !out.sequence(m1, out.limit) {
                    return out.overflow(m1, n, consumed);
                }
                out.pos = start2;
                m1 = m2;
                if m3.len <= m1.len {
                    if !out.sequence(m1, out.limit) {
                        return out.overflow(m1, n, consumed);
                    }
                    continue 'scan;
                }
                start2 = start3;
                m2 = m3;
            }
        }
    }
    out.finish(n, consumed)
}

#[inline]
fn literals_price(n: i32) -> i32 {
    (n + if n >= 15 { 1 + (n - 15) / 255 } else { 0 }) * 4
}

#[inline]
fn sequence_price(ll: i32, ml: i32) -> i32 {
    (3 + if ml >= 19 { 1 + (ml - 19) / 255 } else { 0 }) * 4 + literals_price(ll)
}

#[inline]
fn priced_literals(n: i32) -> i32 {
    if n < 270 { n } else { 270 + (n - 15) % 255 }
}

#[inline]
unsafe fn opt_read(opt: *mut Opt, pos: i32) -> Opt {
    opt.add(pos as usize).read()
}

#[inline]
unsafe fn opt_write(opt: *mut Opt, pos: i32, value: Opt) {
    opt.add(pos as usize).write(value);
}

unsafe fn add_match(opt: *mut Opt, cur: i32, m: Match, mut last: i32, favor: bool) -> i32 {
    let ll = opt_read(opt, cur).literals;
    let bias = favor as i32;
    let base = (if ll <= cur { opt_read(opt, cur - ll).price } else { 0 }) + bias;
    for ml in MIN_MATCH..=m.len {
        let pos = cur + ml;
        let price = base + sequence_price(ll, ml);
        if pos > last + 3 || price <= opt_read(opt, pos).price - bias {
            opt_write(opt, pos, Opt { price, off: m.off, len: ml, literals: 0 });
            if ml == m.len && last < pos {
                last = pos;
            }
        }
    }
    let end_price = opt_read(opt, last).price;
    for ll in 1..=3 {
        opt_write(opt, last + ll, Opt { price: end_price + literals_price(ll),
                                       off: 0, len: 1, literals: ll });
    }
    last
}

unsafe fn longest(c: &mut Context, ip: *const u8, high: *const u8, search: Search) -> Match {
    let mut m = wider(c, ip, ip, high, 3, search);
    if m.len < 4 {
        return Match::default();
    }
    if search.favor && m.len > 18 && m.len <= 36 {
        m.len = 18;
    }
    m
}

unsafe fn compress_optimal(
    c: &mut Context,
    mut out: Output,
    n: i32,
    consumed: *mut i32,
    search: Search,
    p: Params,
    opt: *mut Opt,
) -> i32 {
    consumed.write(0);
    if n < MF_LIMIT + 1 {
        return out.finish(n, consumed);
    }
    let mf = n - MF_LIMIT;
    let high = out.src.add((n - LAST_LITERALS) as usize);
    let sufficient = p.target.min(OPT_LIMIT - 1);

    while out.pos <= mf {
        let ip = out.src.add(out.pos as usize);
        let ll = priced_literals(out.pos - out.anchor);
        let first = longest(c, ip, high, search);
        if first.len == 0 {
            out.pos += 1;
            continue;
        }
        let (last_seq_pos, last_seq) = 'choose: {
            if first.len > sufficient {
                break 'choose (0, first);
            }
            for pos in 0..4 {
                let literals = ll + pos;
                opt_write(opt, pos, Opt { price: literals_price(literals), off: 0,
                                          len: 1, literals });
            }
            let mut last = add_match(opt, 0, first, 0, search.favor);
            let mut cur = 1;
            while cur < last && out.pos + cur <= mf {
                let pos = cur;
                cur += 1;
                let price = opt_read(opt, pos).price;
                let next = opt_read(opt, pos + 1).price;
                if next <= price {
                    continue;
                }
                let mut seq_search = search;
                if search.favor && next < price + 4 {
                    if last - pos > 4 {
                        continue;
                    }
                    seq_search.attempts = p.seq_searches;
                }
                let m = longest(c, ip.add(pos as usize), high, seq_search);
                if m.len == 0 {
                    continue;
                }
                if m.len > sufficient || m.len + pos >= OPT_LIMIT {
                    break 'choose (pos, m);
                }
                last = add_match(opt, pos, m, last, search.favor);
            }
            let m = opt_read(opt, last);
            (last - m.len, Match { off: m.off, len: m.len, back: 0 })
        };

        let mut pos = last_seq_pos;
        let mut len = last_seq.len;
        let mut off = last_seq.off;
        while pos > 0 {
            let mut entry = opt_read(opt, pos);
            let prev = (entry.len, entry.off);
            entry.len = len;
            entry.off = off;
            opt_write(opt, pos, entry);
            (len, off) = prev;
            pos -= len;
        }
        opt_write(opt, 0, Opt { price: 0, off, len, literals: 0 });

        let mut pos = 0;
        while pos <= last_seq_pos {
            let m = opt_read(opt, pos);
            pos += m.len;
            if m.len == 1 {
                out.pos += 1;
            } else {
                let m = Match { off: m.off, len: m.len, back: 0 };
                if !out.sequence(m, out.limit) {
                    return out.overflow(m, n, consumed);
                }
            }
        }
    }
    out.finish(n, consumed)
}

unsafe fn generic_internal(
    c: &mut Context,
    src: *const u8,
    dst: *mut u8,
    consumed: *mut i32,
    capacity: i32,
    level: i32,
    limit: Limit,
    mode: DictMode,
) -> i32 {
    let n = consumed.read();
    if n as u32 > MAX_INPUT || capacity < 1 {
        return 0;
    }
    if n == 0 {
        dst.write(0);
        return 1;
    }
    c.end = c.end.wrapping_add(n as usize);
    let p = params(level);
    let out = Output::new(src, dst, capacity, limit);
    let mode = if mode == DictMode::Local && c.low_limit == c.dict_limit {
        DictMode::PrefixOnly
    } else {
        mode
    };
    let result = match p.strategy {
        Strategy::Mid => compress_mid(c, out, n, consumed, mode),
        Strategy::Chain => {
            let search = Search {
                attempts: p.searches,
                pattern: if p.searches > 128 { Pattern::Long } else { Pattern::Off },
                swap: false,
                mode,
                favor: false,
            };
            compress_chain(c, out, n, consumed, search)
        }
        Strategy::Optimal => {
            let search = Search {
                attempts: p.searches,
                pattern: if level <= 10 { Pattern::Long } else { Pattern::All },
                swap: true,
                mode,
                favor: c.favor != 0,
            };
            if c.workspace != 0 {
                let opt = (c as *mut Context).cast::<u8>().wrapping_add(STATE_SIZE).cast::<Opt>();
                compress_optimal(c, out, n, consumed, search, p, opt)
            } else {
                let layout = Layout::array::<Opt>(OPT_COUNT).unwrap();
                let opt = alloc(layout).cast::<Opt>();
                if opt.is_null() {
                    return 0;
                }
                let result = compress_optimal(c, out, n, consumed, search, p, opt);
                dealloc(opt.cast(), layout);
                result
            }
        }
    };

    if limit == Limit::Fill && result > 0 {
        let used = consumed.read();
        if used < n {
            let end = src.add(used as usize);
            let idx = index(c, end);
            if p.strategy != Strategy::Mid && c.next > idx {
                drop_positions(c, end, (c.next - idx) as usize, p.strategy);
                c.next = idx;
            }
            c.end = end;
        }
    }
    result
}

unsafe fn generic(
    state: *mut Context,
    src: *const u8,
    dst: *mut u8,
    consumed: *mut i32,
    capacity: i32,
    level: i32,
    limit: Limit,
) -> i32 {
    // Derive the workspace pointer from the allocation pointer, rather than
    // from a reference to the header, when dispatching to the internal codec.
    let mut mode = DictMode::Local;
    let d = (*state).attached;
    if !d.is_null() {
        let position = prefix_size(&*state) + ((*state).dict_limit - (*state).low_limit) as usize;
        if position >= WINDOW as usize {
            (*state).attached = null();
        } else if position == 0 && consumed.read() >= params(level).copy_min
            && (params((*state).level as i32).strategy == Strategy::Mid)
                == (params((*d).level as i32).strategy == Strategy::Mid)
        {
            let favor = (*state).favor;
            let workspace = (*state).workspace;
            ptr::copy_nonoverlapping(d, state, 1);
            set_external(&mut *state, src);
            (*state).level = level as i16;
            (*state).favor = favor;
            (*state).workspace = workspace;
        } else {
            mode = DictMode::Attached;
        }
    }
    generic_internal_from_state(state, src, dst, consumed, capacity, level, limit, mode)
}

unsafe fn generic_internal_from_state(
    state: *mut Context,
    src: *const u8,
    dst: *mut u8,
    consumed: *mut i32,
    capacity: i32,
    level: i32,
    limit: Limit,
    mode: DictMode,
) -> i32 {
    generic_internal(&mut *state, src, dst, consumed, capacity, level, limit, mode)
}

fn stream_layout() -> Layout {
    Layout::from_size_align(FULL_SIZE, STATE_ALIGN).unwrap()
}

#[no_mangle]
pub extern "C" fn LZ4_sizeofStateHC() -> c_int {
    STATE_SIZE as c_int
}

#[no_mangle]
pub extern "C" fn LZ4_sizeofStreamStateHC() -> c_int {
    STATE_SIZE as c_int
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_initStreamHC(buffer: *mut c_void, size: usize) -> *mut LZ4_streamHC_t {
    if buffer.is_null() || size < STATE_SIZE || (buffer as usize) & (STATE_ALIGN - 1) != 0 {
        return null_mut();
    }
    let c = buffer.cast::<Context>();
    c.write_bytes(0, 1);
    (*c).workspace = (size >= FULL_SIZE) as i8;
    (*c).level = 9;
    buffer.cast()
}

#[no_mangle]
pub extern "C" fn LZ4_createStreamHC() -> *mut LZ4_streamHC_t {
    unsafe {
        let state = alloc_zeroed(stream_layout()).cast::<LZ4_streamHC_t>();
        if !state.is_null() {
            let c = state.cast::<Context>();
            (*c).workspace = 1;
            (*c).level = 9;
        }
        state
    }
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_freeStreamHC(state: *mut LZ4_streamHC_t) -> c_int {
    if !state.is_null() {
        dealloc(state.cast(), stream_layout());
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_setCompressionLevel(state: *mut LZ4_streamHC_t, level: c_int) {
    (*state.cast::<Context>()).level = level_value(level) as i16;
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_favorDecompressionSpeed(state: *mut LZ4_streamHC_t, favor: c_int) {
    (*state.cast::<Context>()).favor = (favor != 0) as i8;
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_resetStreamHC(state: *mut LZ4_streamHC_t, level: c_int) {
    LZ4_initStreamHC(state.cast(), STATE_SIZE);
    LZ4_setCompressionLevel(state, level);
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_resetStreamHC_fast(state: *mut LZ4_streamHC_t, level: c_int) {
    let c = &mut *state.cast::<Context>();
    c.dict_limit = index(c, c.end);
    c.prefix = null();
    c.end = null();
    c.attached = null();
    c.level = level_value(level) as i16;
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_loadDictHC(
    state: *mut LZ4_streamHC_t,
    dictionary: *const c_char,
    dict_size: c_int,
) -> c_int {
    let size = dict_size.clamp(0, WINDOW as i32);
    let d = dictionary.cast::<u8>().wrapping_add((dict_size.max(size) - size) as usize);
    let c = state.cast::<Context>();
    let level = (*c).level as i32;
    let favor = (*c).favor;
    let state_size = if (*c).workspace != 0 { FULL_SIZE } else { STATE_SIZE };
    LZ4_initStreamHC(state.cast(), state_size);
    let c = &mut *c;
    c.level = level_value(level) as i16;
    c.favor = favor;
    init_internal(c, d);
    c.end = d.wrapping_add(size as usize);
    if params(level).strategy == Strategy::Mid {
        mid_fill(c, size as usize);
    } else if size >= 4 {
        insert(c, c.end.sub(3));
    }
    size
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_attach_HC_dictionary(
    working: *mut LZ4_streamHC_t,
    dictionary: *const LZ4_streamHC_t,
) {
    let c = working.cast::<Context>();
    let mut d = dictionary.cast::<Context>();
    if !d.is_null() && (*d).end == (*d).prefix {
        d = null();
    }
    if !dictionary.is_null() && !(*c).prefix.is_null() {
        LZ4_resetStreamHC_fast(working, (*c).level as i32);
    }
    (*c).attached = d;
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_saveDictHC(
    state: *mut LZ4_streamHC_t,
    safe_buffer: *mut c_char,
    dict_size: c_int,
) -> c_int {
    let c = &mut *state.cast::<Context>();
    if c.prefix.is_null() {
        return 0;
    }
    let requested = if dict_size < 4 { 0 } else { dict_size.min(WINDOW as i32) as usize };
    let size = requested.min(prefix_size(c));
    if size > 0 {
        ptr::copy(c.end.sub(size), safe_buffer.cast::<u8>(), size);
    }
    let end_index = index(c, c.end);
    c.prefix = safe_buffer.cast();
    c.end = c.prefix.wrapping_add(size);
    c.dict_limit = end_index - size as u32;
    c.low_limit = c.dict_limit;
    c.dict = c.prefix;
    c.next = c.next.max(c.dict_limit);
    size as c_int
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compress_HC_extStateHC_fastReset(
    state: *mut c_void,
    src: *const c_char,
    dst: *mut c_char,
    mut size: c_int,
    capacity: c_int,
    level: c_int,
) -> c_int {
    if state.is_null() || (state as usize) & (STATE_ALIGN - 1) != 0 {
        return 0;
    }
    LZ4_resetStreamHC_fast(state.cast(), level);
    let c = state.cast::<Context>();
    init_internal(&mut *c, src.cast());
    let limit = output_limit(size, capacity);
    generic(c, src.cast(), dst.cast(), &mut size, capacity, level, limit)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compress_HC_extStateHC(
    state: *mut c_void,
    src: *const c_char,
    dst: *mut c_char,
    size: c_int,
    capacity: c_int,
    level: c_int,
) -> c_int {
    if LZ4_initStreamHC(state, STATE_SIZE).is_null() {
        return 0;
    }
    LZ4_compress_HC_extStateHC_fastReset(state, src, dst, size, capacity, level)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compress_HC(
    src: *const c_char,
    dst: *mut c_char,
    size: c_int,
    capacity: c_int,
    level: c_int,
) -> c_int {
    let raw = alloc(stream_layout());
    let state = LZ4_initStreamHC(raw.cast(), FULL_SIZE);
    if state.is_null() {
        return 0;
    }
    let result = LZ4_compress_HC_extStateHC_fastReset(state.cast(), src, dst, size, capacity, level);
    LZ4_freeStreamHC(state);
    result
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compress_HC_destSize(
    state: *mut c_void,
    src: *const c_char,
    dst: *mut c_char,
    size: *mut c_int,
    capacity: c_int,
    level: c_int,
) -> c_int {
    let stream = LZ4_initStreamHC(state, STATE_SIZE);
    if stream.is_null() {
        return 0;
    }
    let c = stream.cast::<Context>();
    init_internal(&mut *c, src.cast());
    LZ4_setCompressionLevel(stream, level);
    generic(c, src.cast(), dst.cast(), size, capacity, level, Limit::Fill)
}

unsafe fn continue_generic(
    state: *mut LZ4_streamHC_t,
    src: *const c_char,
    dst: *mut c_char,
    size: *mut c_int,
    capacity: c_int,
    limit: Limit,
) -> c_int {
    let s = src.cast::<u8>();
    let c = state.cast::<Context>();
    if (*c).prefix.is_null() {
        init_internal(&mut *c, s);
    }
    if prefix_size(&*c) + (*c).dict_limit as usize > (2 << 30) {
        let n = prefix_size(&*c).min(WINDOW as usize);
        LZ4_loadDictHC(state, (*c).end.wrapping_sub(n).cast(), n as c_int);
    }
    if s != (*c).end {
        set_external(&mut *c, s);
    }
    let source_end = s.wrapping_offset(size.read() as isize);
    let dict_end = (*c).dict.wrapping_add(((*c).dict_limit - (*c).low_limit) as usize);
    if source_end as usize > (*c).dict as usize && (s as usize) < dict_end as usize {
        let end = (source_end as usize).min(dict_end as usize);
        let trim = end - (*c).dict as usize;
        (*c).low_limit += trim as u32;
        (*c).dict = (*c).dict.wrapping_add(trim);
        if (*c).dict_limit - (*c).low_limit < 4 {
            (*c).low_limit = (*c).dict_limit;
            (*c).dict = (*c).prefix;
        }
    }
    generic(c, s, dst.cast(), size, capacity, (*c).level as i32, limit)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compress_HC_continue(
    state: *mut LZ4_streamHC_t,
    src: *const c_char,
    dst: *mut c_char,
    mut size: c_int,
    capacity: c_int,
) -> c_int {
    let limit = output_limit(size, capacity);
    continue_generic(state, src, dst, &mut size, capacity, limit)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compress_HC_continue_destSize(
    state: *mut LZ4_streamHC_t,
    src: *const c_char,
    dst: *mut c_char,
    size: *mut c_int,
    capacity: c_int,
) -> c_int {
    continue_generic(state, src, dst, size, capacity, Limit::Fill)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compressHC(
    src: *const c_char, dst: *mut c_char, size: c_int,
) -> c_int {
    LZ4_compress_HC(src, dst, size, bound(size), 0)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compressHC_limitedOutput(
    src: *const c_char, dst: *mut c_char, size: c_int, capacity: c_int,
) -> c_int {
    LZ4_compress_HC(src, dst, size, capacity, 0)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compressHC2(
    src: *const c_char, dst: *mut c_char, size: c_int, level: c_int,
) -> c_int {
    LZ4_compress_HC(src, dst, size, bound(size), level)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compressHC2_limitedOutput(
    src: *const c_char, dst: *mut c_char, size: c_int, capacity: c_int, level: c_int,
) -> c_int {
    LZ4_compress_HC(src, dst, size, capacity, level)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compressHC_withStateHC(
    state: *mut c_void, src: *const c_char, dst: *mut c_char, size: c_int,
) -> c_int {
    LZ4_compress_HC_extStateHC(state, src, dst, size, bound(size), 0)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compressHC_limitedOutput_withStateHC(
    state: *mut c_void, src: *const c_char, dst: *mut c_char, size: c_int, capacity: c_int,
) -> c_int {
    LZ4_compress_HC_extStateHC(state, src, dst, size, capacity, 0)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compressHC2_withStateHC(
    state: *mut c_void, src: *const c_char, dst: *mut c_char, size: c_int, level: c_int,
) -> c_int {
    LZ4_compress_HC_extStateHC(state, src, dst, size, bound(size), level)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compressHC2_limitedOutput_withStateHC(
    state: *mut c_void, src: *const c_char, dst: *mut c_char, size: c_int, capacity: c_int,
    level: c_int,
) -> c_int {
    LZ4_compress_HC_extStateHC(state, src, dst, size, capacity, level)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compressHC_continue(
    state: *mut LZ4_streamHC_t, src: *const c_char, dst: *mut c_char, size: c_int,
) -> c_int {
    LZ4_compress_HC_continue(state, src, dst, size, bound(size))
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compressHC_limitedOutput_continue(
    state: *mut LZ4_streamHC_t, src: *const c_char, dst: *mut c_char, size: c_int,
    capacity: c_int,
) -> c_int {
    LZ4_compress_HC_continue(state, src, dst, size, capacity)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compressHC2_continue(
    state: *mut c_void, src: *const c_char, dst: *mut c_char, size: c_int, level: c_int,
) -> c_int {
    LZ4_setCompressionLevel(state.cast(), level);
    LZ4_compress_HC_continue(state.cast(), src, dst, size, bound(size))
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compressHC2_limitedOutput_continue(
    state: *mut c_void, src: *const c_char, dst: *mut c_char, size: c_int, capacity: c_int,
    level: c_int,
) -> c_int {
    LZ4_setCompressionLevel(state.cast(), level);
    LZ4_compress_HC_continue(state.cast(), src, dst, size, capacity)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_resetStreamStateHC(
    state: *mut c_void, input: *mut c_char,
) -> c_int {
    let stream = LZ4_initStreamHC(state, STATE_SIZE);
    if stream.is_null() {
        return 1;
    }
    init_internal(&mut *stream.cast::<Context>(), input.cast());
    0
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_createHC(input: *const c_char) -> *mut c_void {
    let stream = LZ4_createStreamHC();
    if !stream.is_null() {
        init_internal(&mut *stream.cast::<Context>(), input.cast());
    }
    stream.cast()
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_freeHC(state: *mut c_void) -> c_int {
    LZ4_freeStreamHC(state.cast())
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_slideInputBufferHC(state: *mut c_void) -> *mut c_char {
    let c = state.cast::<Context>();
    let start = (*c).prefix.wrapping_sub(((*c).dict_limit - (*c).low_limit) as usize);
    LZ4_resetStreamHC_fast(state.cast(), (*c).level as i32);
    start.cast_mut().cast()
}
