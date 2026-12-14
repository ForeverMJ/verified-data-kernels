#![crate_type = "cdylib"]
#![allow(non_snake_case)]

use std::ffi::{c_int, c_uint, c_void};
use std::mem::size_of;
use std::ptr;

type CTable = usize;

const GENERIC: usize = error(1);
const CORRUPTION: usize = error(20);
const TABLE_LOG_TOO_LARGE: usize = error(44);
const SYMBOL_TOO_LARGE: usize = error(46);
const SYMBOL_TOO_SMALL: usize = error(48);
const WORKSPACE_TOO_SMALL: usize = error(66);
const DST_TOO_SMALL: usize = error(70);
const SRC_SIZE_WRONG: usize = error(72);
const HUF_LOG: u32 = 11;
const FSE_LOG: u32 = 6;
const BUILD_SIZE: usize = size_of::<BuildWorkspace>();

const fn error(code: usize) -> usize {
    0usize.wrapping_sub(code)
}

fn is_error(value: usize) -> bool {
    value > error(120)
}

fn highbit(value: u32) -> u32 {
    31u32.wrapping_sub(value.leading_zeros())
}

fn optimal_fse_log(max_log: u32, size: usize, max_symbol: u32, minus: u32) -> u32 {
    let source_limit = highbit(size.wrapping_sub(1) as u32).wrapping_sub(minus);
    let minimum = highbit(size as u32)
        .wrapping_add(1)
        .min(highbit(max_symbol).wrapping_add(2));
    let requested = if max_log == 0 { 11 } else { max_log };
    requested.min(source_limit).max(minimum).clamp(5, 12)
}

unsafe fn align_workspace<T>(workspace: *mut c_void, size: usize) -> Option<*mut T> {
    let mask = std::mem::align_of::<T>() - 1;
    let skip = (workspace as usize).wrapping_neg() & mask;
    if size < skip || size - skip < size_of::<T>() {
        None
    } else {
        Some(workspace.cast::<u8>().add(skip).cast())
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct HUF_CTableHeader {
    pub tableLog: u8,
    pub maxSymbolValue: u8,
    pub unused: [u8; 6],
}

#[no_mangle]
pub unsafe extern "C" fn HUF_readCTableHeader(table: *const CTable) -> HUF_CTableHeader {
    table.cast::<HUF_CTableHeader>().read_unaligned()
}

unsafe fn write_header(table: *mut CTable, log: u32, max_symbol: u32) {
    table.cast::<HUF_CTableHeader>().write_unaligned(HUF_CTableHeader {
        tableLog: log as u8,
        maxSymbolValue: max_symbol as u8,
        unused: [0; 6],
    });
}

#[inline]
fn nb_bits(elt: CTable) -> usize {
    elt & 255
}

#[no_mangle]
pub unsafe extern "C" fn HUF_getNbBitsFromCTable(table: *const CTable, symbol: u32) -> u32 {
    if symbol > u32::from(HUF_readCTableHeader(table).maxSymbolValue) {
        0
    } else {
        nb_bits(*table.add(symbol as usize + 1)) as u32
    }
}

#[no_mangle]
pub extern "C" fn HUF_compressBound(size: usize) -> usize {
    size.wrapping_add(size >> 8).wrapping_add(137)
}

#[no_mangle]
pub unsafe extern "C" fn HUF_cardinality(count: *const c_uint, max_symbol: c_uint) -> c_uint {
    let mut cardinality = 0;
    for i in 0..max_symbol.wrapping_add(1) as usize {
        cardinality += (*count.add(i) != 0) as u32;
    }
    cardinality
}

#[no_mangle]
pub extern "C" fn HUF_minTableLog(cardinality: c_uint) -> c_uint {
    u32::BITS - cardinality.leading_zeros()
}

#[no_mangle]
pub unsafe extern "C" fn HUF_estimateCompressedSize(
    table: *const CTable,
    count: *const c_uint,
    max_symbol: c_uint,
) -> usize {
    let mut bits = 0usize;
    for i in 0..=max_symbol as i32 {
        let i = i as usize;
        bits = bits.wrapping_add(nb_bits(*table.add(i + 1)).wrapping_mul(*count.add(i) as usize));
    }
    bits >> 3
}

#[no_mangle]
pub unsafe extern "C" fn HUF_validateCTable(
    table: *const CTable,
    count: *const c_uint,
    max_symbol: c_uint,
) -> c_int {
    if u32::from(HUF_readCTableHeader(table).maxSymbolValue) < max_symbol {
        return 0;
    }
    let mut bad = false;
    for i in 0..=max_symbol as usize {
        bad |= (*count.add(i) != 0) & (nb_bits(*table.add(i + 1)) == 0);
    }
    (!bad) as c_int
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Node {
    count: u32,
    parent: u16,
    symbol: u8,
    bits: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Rank {
    base: u16,
    curr: u16,
}

#[repr(C)]
struct BuildWorkspace {
    nodes: [Node; 512],
    ranks: [Rank; 192],
}

fn bucket(count: u32) -> usize {
    if count < 165 {
        count as usize
    } else {
        (highbit(count) + 158) as usize
    }
}

fn sort_bucket(nodes: &mut [Node], mut low: usize, mut end: usize) {
    if end - low <= 8 {
        for i in low + 1..end {
            let key = nodes[i];
            let mut j = i;
            while j > low && nodes[j - 1].count < key.count {
                nodes[j] = nodes[j - 1];
                j -= 1;
            }
            nodes[j] = key;
        }
        return;
    }
    while end - low > 1 {
        let high = end - 1;
        let pivot = nodes[high].count;
        let mut i = low;
        for j in low..high {
            if nodes[j].count > pivot {
                nodes.swap(i, j);
                i += 1;
            }
        }
        nodes.swap(i, high);
        if i - low < high - i {
            sort_bucket(nodes, low, i);
            low = i + 1;
        } else {
            sort_bucket(nodes, i + 1, end);
            end = i;
        }
    }
}

fn sort_nodes(nodes: &mut [Node], count: &[u32], ranks: &mut [Rank; 192]) {
    ranks.fill(Rank { base: 0, curr: 0 });
    for &n in count {
        ranks[bucket(n)].base += 1;
    }
    for i in (1..192).rev() {
        ranks[i - 1].base += ranks[i].base;
        ranks[i - 1].curr = ranks[i - 1].base;
    }
    for (symbol, &n) in count.iter().enumerate() {
        let rank = &mut ranks[bucket(n) + 1];
        let node = &mut nodes[rank.curr as usize];
        rank.curr += 1;
        node.count = n;
        node.symbol = symbol as u8;
    }
    for rank in &ranks[165..191] {
        if rank.curr > rank.base + 1 {
            sort_bucket(nodes, rank.base as usize, rank.curr as usize);
        }
    }
}

fn build_tree(nodes: &mut [Node], max_symbol: usize) -> Option<usize> {
    // Index zero is the sentinel; the upstream logical node index is one less.
    let last = (1..=max_symbol + 1).rev().find(|&i| nodes[i].count != 0)?;
    if last < 2 {
        return None;
    }
    let mut next = 257;
    let root = 255 + last;
    let mut leaf = last - 2;
    let mut branch = next;
    nodes[next].count = nodes[last].count.wrapping_add(nodes[last - 1].count);
    nodes[last].parent = (next - 1) as u16;
    nodes[last - 1].parent = (next - 1) as u16;
    next += 1;
    for node in &mut nodes[next..root + 1] {
        node.count = 1 << 30;
    }
    nodes[0].count = 1 << 31;
    while next <= root {
        let mut take = || {
            if nodes[leaf].count < nodes[branch].count {
                let result = leaf;
                leaf -= 1;
                result
            } else {
                let result = branch;
                branch += 1;
                result
            }
        };
        let a = take();
        let b = take();
        nodes[next].count = nodes[a].count.wrapping_add(nodes[b].count);
        nodes[a].parent = (next - 1) as u16;
        nodes[b].parent = (next - 1) as u16;
        next += 1;
    }
    nodes[root].bits = 0;
    for i in (257..root).rev().chain(1..=last) {
        nodes[i].bits = nodes[nodes[i].parent as usize + 1].bits + 1;
    }
    Some(last - 1)
}

fn limit_height(nodes: &mut [Node], last: usize, target: u32) -> Option<u32> {
    let largest = nodes[last].bits as u32;
    if largest <= target {
        return Some(largest);
    }
    if target == 0 || target > HUF_LOG || last + 1 > 1usize << target {
        return None;
    }
    let scale = largest - target;
    let base = 1i64 << scale;
    let mut cost = 0i64;
    let mut n = last as isize;
    while n >= 0 && nodes[n as usize].bits as u32 > target {
        let node = &mut nodes[n as usize];
        cost += base - (1i64 << (largest - node.bits as u32));
        node.bits = target as u8;
        n -= 1;
    }
    while n >= 0 && nodes[n as usize].bits as u32 == target {
        n -= 1;
    }
    cost >>= scale;
    const NONE: usize = usize::MAX;
    let mut rank = [NONE; 13];
    let mut current = target;
    for pos in (0..=n).rev() {
        let bits = nodes[pos as usize].bits as u32;
        if bits < current {
            current = bits;
            rank[(target - bits) as usize] = pos as usize;
        }
    }
    while cost > 0 {
        let mut d = (highbit(cost as u32) + 1) as usize;
        if d >= rank.len() {
            return None;
        }
        while d > 1 {
            let hi = rank[d];
            let lo = rank[d - 1];
            if hi != NONE
                && (lo == NONE || nodes[hi].count <= nodes[lo].count.wrapping_mul(2))
            {
                break;
            }
            d -= 1;
        }
        while d <= HUF_LOG as usize && rank[d] == NONE {
            d += 1;
        }
        let pos = rank[d];
        if pos == NONE {
            return None;
        }
        cost -= 1i64 << (d - 1);
        nodes[pos].bits += 1;
        if rank[d - 1] == NONE {
            rank[d - 1] = pos;
        }
        rank[d] = if pos > 0 && nodes[pos - 1].bits as usize == target as usize - d {
            pos - 1
        } else {
            NONE
        };
    }
    while cost < 0 {
        if rank[1] == NONE {
            while n >= 0 && nodes[n as usize].bits as u32 == target {
                n -= 1;
            }
            rank[1] = (n + 1) as usize;
        } else {
            rank[1] += 1;
        }
        nodes[rank[1]].bits -= 1;
        cost += 1;
    }
    Some(target)
}

unsafe fn assign_values(table: *mut CTable, symbols: usize, log: u32) {
    let mut counts = [0u16; 14];
    let mut next = [0u16; 14];
    for i in 0..symbols {
        counts[nb_bits(*table.add(i + 1))] += 1;
    }
    let mut min = 0u16;
    for i in (1..=log as usize).rev() {
        next[i] = min;
        min = (min + counts[i]) >> 1;
    }
    for i in 0..symbols {
        let elt = table.add(i + 1);
        let bits = nb_bits(*elt);
        if bits != 0 {
            *elt |= (next[bits] as usize) << (64 - bits);
        }
        next[bits] += 1;
    }
}

#[no_mangle]
pub unsafe extern "C" fn HUF_buildCTable_wksp(
    table: *mut CTable,
    count: *const c_uint,
    max_symbol: u32,
    max_bits: u32,
    workspace: *mut c_void,
    workspace_size: usize,
) -> usize {
    let Some(workspace) = align_workspace::<BuildWorkspace>(workspace, workspace_size) else {
        return WORKSPACE_TOO_SMALL;
    };
    if max_symbol > 255 {
        return SYMBOL_TOO_LARGE;
    }
    let max_bits = if max_bits == 0 { HUF_LOG } else { max_bits };
    let symbols = max_symbol as usize + 1;
    ptr::write_bytes(ptr::addr_of_mut!((*workspace).nodes), 0, 1);
    ptr::write_bytes(ptr::addr_of_mut!((*workspace).ranks), 0, 1);
    let work = &mut *workspace;
    sort_nodes(
        &mut work.nodes[1..],
        std::slice::from_raw_parts(count, symbols),
        &mut work.ranks,
    );
    let Some(last) = build_tree(&mut work.nodes, max_symbol as usize) else {
        return GENERIC;
    };
    let Some(log) = limit_height(&mut work.nodes[1..], last, max_bits) else {
        return GENERIC;
    };
    if log > HUF_LOG {
        return GENERIC;
    }
    for node in &work.nodes[1..symbols + 1] {
        *table.add(node.symbol as usize + 1) = node.bits as usize;
    }
    assign_values(table, symbols, log);
    write_header(table, log, max_symbol);
    log as usize
}

#[repr(C)]
struct WeightsWorkspace {
    ctable: [u32; 57],
    scratch: [u32; 40],
    count: [u32; 12],
    norm: [i16; 12],
}

#[repr(C)]
struct WriteWorkspace {
    fse: WeightsWorkspace,
    bits_to_weight: [u8; 12],
    weights: [u8; 255],
}

const WRITE_SIZE: usize = size_of::<WriteWorkspace>();

fn normalize_secondary(count: &[u32], norm: &mut [i16], size: usize, log: u32) -> bool {
    let mut total = size as u64;
    let mut distributed = 0usize;
    let low_threshold = total >> log;
    let mut low_one = total * 3 >> (log + 1);
    for (n, &c) in norm.iter_mut().zip(count) {
        let c = u64::from(c);
        *n = if c == 0 {
            0
        } else if c <= low_threshold || c <= low_one {
            distributed += 1;
            total -= c;
            1
        } else {
            -2
        };
    }
    let mut left = (1usize << log) - distributed;
    if left != 0 && total / left as u64 > low_one {
        low_one = total * 3 / (left as u64 * 2);
        for (n, &c) in norm.iter_mut().zip(count) {
            if *n == -2 && u64::from(c) <= low_one {
                *n = 1;
                distributed += 1;
                total -= u64::from(c);
            }
        }
        left = (1usize << log) - distributed;
    }
    if distributed == count.len() {
        let mut largest = 0;
        for i in 1..count.len() {
            if count[i] > count[largest] {
                largest = i;
            }
        }
        norm[largest] += left as i16;
        return true;
    }
    if total == 0 {
        while left != 0 {
            for n in norm.iter_mut() {
                if *n > 0 && left != 0 {
                    *n += 1;
                    left -= 1;
                }
            }
        }
        return true;
    }
    let shift = 62 - log;
    let mid = (1u64 << (shift - 1)) - 1;
    let step = (((1u64 << shift) * left as u64) + mid) / total;
    let mut previous = mid;
    for (n, &c) in norm.iter_mut().zip(count) {
        if *n == -2 {
            let end = previous + u64::from(c) * step;
            let weight = (end >> shift) - (previous >> shift);
            if weight < 1 {
                return false;
            }
            *n = weight as i16;
            previous = end;
        }
    }
    true
}

fn normalize(count: &[u32], norm: &mut [i16], size: usize, log: u32) -> bool {
    const ROUND: [u64; 8] = [0, 473195, 504333, 520860, 550000, 700000, 750000, 830000];
    let scale = 62 - log;
    let step = (1u64 << 62) / size as u64;
    let rounding_step = 1u64 << (scale - 20);
    let low_threshold = size >> log;
    let mut left = 1i32 << log;
    let mut largest = 0;
    let mut largest_value = 0;
    for (i, &c) in count.iter().enumerate() {
        if c == 0 {
            norm[i] = 0;
        } else if c as usize <= low_threshold {
            norm[i] = 1;
            left -= 1;
        } else {
            let product = u64::from(c) * step;
            let mut p = product >> scale;
            if p < 8 && product - (p << scale) > rounding_step * ROUND[p as usize] {
                p += 1;
            }
            if p > largest_value {
                largest_value = p;
                largest = i;
            }
            norm[i] = p as i16;
            left -= p as i32;
        }
    }
    if -left >= i32::from(norm[largest] >> 1) {
        normalize_secondary(count, norm, size, log)
    } else {
        norm[largest] += left as i16;
        true
    }
}

struct NCountWriter {
    word: u32,
    bits: u32,
    pos: usize,
    dst: *mut u8,
    size: usize,
}

impl NCountWriter {
    fn add(&mut self, value: u32, bits: u32) {
        self.word |= value << self.bits;
        self.bits += bits;
    }

    unsafe fn store(&self) -> bool {
        if self.size - self.pos < 2 {
            return false;
        }
        self.dst.add(self.pos).cast::<u16>().write_unaligned((self.word as u16).to_le());
        true
    }

    unsafe fn flush16(&mut self) -> bool {
        if !self.store() {
            return false;
        }
        self.word >>= 16;
        self.bits -= 16;
        self.pos += 2;
        true
    }
}

unsafe fn write_ncount(dst: *mut u8, size: usize, norm: &[i16], log: u32) -> usize {
    let mut out = NCountWriter { word: 0, bits: 0, pos: 0, dst, size };
    out.add(log - 5, 4);
    let mut threshold = 1i32 << log;
    let mut remaining = threshold + 1;
    let mut bits = log + 1;
    let mut i = 0;
    let mut previous_zero = false;
    while i < norm.len() && remaining > 1 {
        if previous_zero {
            let start = i;
            while i < norm.len() && norm[i] == 0 {
                i += 1;
            }
            if i == norm.len() {
                break;
            }
            let mut run = i - start;
            while run >= 24 {
                out.add(0xffff, 16);
                if !out.flush16() {
                    return DST_TOO_SMALL;
                }
                run -= 24;
            }
            while run >= 3 {
                out.add(3, 2);
                run -= 3;
            }
            out.add(run as u32, 2);
            if out.bits > 16 && !out.flush16() {
                return DST_TOO_SMALL;
            }
        }
        let max = 2 * threshold - 1 - remaining;
        let count = i32::from(norm[i]);
        i += 1;
        remaining -= count.abs();
        let mut code = count + 1;
        if code >= threshold {
            code += max;
        }
        out.add(code as u32, bits - (code < max) as u32);
        previous_zero = code == 1;
        if remaining < 1 {
            return GENERIC;
        }
        while remaining < threshold {
            threshold >>= 1;
            bits -= 1;
        }
        if out.bits > 16 && !out.flush16() {
            return DST_TOO_SMALL;
        }
    }
    if remaining != 1 {
        return GENERIC;
    }
    if !out.store() {
        return DST_TOO_SMALL;
    }
    out.pos + ((out.bits + 7) >> 3) as usize
}

fn spread_symbols(norm: &[i16], log: u32, spread: &mut [u8]) -> bool {
    let size = 1usize << log;
    let mut high = size;
    for (i, &n) in norm.iter().enumerate() {
        if n == -1 {
            high -= 1;
            spread[high] = i as u8;
        }
    }
    let mut pos = 0;
    let step = (size >> 1) + (size >> 3) + 3;
    for (i, &n) in norm.iter().enumerate() {
        for _ in 0..n {
            spread[pos] = i as u8;
            loop {
                pos = (pos + step) & (size - 1);
                if pos < high {
                    break;
                }
            }
        }
    }
    pos == 0
}

unsafe fn build_fse_ctable(work: &mut WeightsWorkspace, symbols: usize, log: u32) -> bool {
    let size = 1usize << log;
    let (cumulative, spread) = work.scratch.split_at_mut(7);
    let cumulative = std::slice::from_raw_parts_mut(cumulative.as_mut_ptr().cast::<u16>(), 14);
    let spread = std::slice::from_raw_parts_mut(spread.as_mut_ptr().cast::<u8>(), size);
    let norm = &work.norm[..symbols];
    cumulative[0] = 0;
    for (i, &n) in norm.iter().enumerate() {
        cumulative[i + 1] = cumulative[i] + n.unsigned_abs();
    }
    cumulative[symbols] = size as u16 + 1;
    if !spread_symbols(norm, log, spread) {
        return false;
    }
    work.ctable[0] = log | (((symbols - 1) as u32) << 16);
    let states = work.ctable.as_mut_ptr().add(1).cast::<u16>();
    for (i, &s) in spread.iter().enumerate() {
        let next = &mut cumulative[s as usize];
        states.add(*next as usize).write((size + i) as u16);
        *next += 1;
    }
    let mut total = 0i32;
    let tt = 1 + size / 2;
    for (i, &n) in norm.iter().enumerate() {
        let (find, delta) = match n {
            0 => {
                work.ctable[tt + 2 * i + 1] = ((log + 1) << 16) - size as u32;
                continue;
            }
            1 | -1 => (total - 1, (log << 16) - size as u32),
            n => {
                let max_bits = log - highbit(n as u32 - 1);
                (total - i32::from(n), (max_bits << 16) - ((n as u32) << max_bits))
            }
        };
        work.ctable[tt + 2 * i] = find as u32;
        work.ctable[tt + 2 * i + 1] = delta;
        total += i32::from(n).abs();
    }
    true
}

struct FseWriter {
    dst: *mut u8,
    pos: usize,
    end: usize,
    word: u64,
    bits: u32,
}

impl FseWriter {
    fn add(&mut self, value: u32, bits: u32) {
        self.word |= u64::from(value & ((1u32 << bits) - 1)) << self.bits;
        self.bits += bits;
    }

    unsafe fn flush(&mut self) {
        self.dst.add(self.pos).cast::<u64>().write_unaligned(self.word.to_le());
        let bytes = self.bits >> 3;
        self.pos = (self.pos + bytes as usize).min(self.end);
        self.bits &= 7;
        self.word >>= bytes * 8;
    }
}

struct FseEncoder<'a> {
    table: &'a [u32; 57],
    log: u32,
}

impl FseEncoder<'_> {
    fn transform(&self, symbol: u8) -> (i32, u32) {
        let i = 1 + (1usize << (self.log - 1)) + 2 * symbol as usize;
        (self.table[i] as i32, self.table[i + 1])
    }

    fn state(&self, index: i32) -> u32 {
        let index = index as usize;
        (self.table[1 + (index >> 1)] >> ((index & 1) * 16)) & 0xffff
    }

    fn init(&self, symbol: u8) -> u32 {
        let (find, delta) = self.transform(symbol);
        let bits = (delta + (1 << 15)) >> 16;
        let value = (bits << 16) - delta;
        self.state((value >> bits) as i32 + find)
    }

    fn encode(&self, out: &mut FseWriter, state: &mut u32, symbol: u8) {
        let (find, delta) = self.transform(symbol);
        let bits = (*state + delta) >> 16;
        out.add(*state, bits);
        *state = self.state((*state >> bits) as i32 + find);
    }
}

unsafe fn encode_weights(
    dst: *mut u8,
    capacity: usize,
    weights: &[u8],
    table: &[u32; 57],
    log: u32,
) -> usize {
    if weights.len() <= 2 || capacity <= 8 {
        return 0;
    }
    let mut out = FseWriter { dst, pos: 0, end: capacity - 8, word: 0, bits: 0 };
    let enc = FseEncoder { table, log };
    let mut input = weights.iter().rev().copied();
    let (mut s1, mut s2);
    if weights.len() & 1 != 0 {
        s1 = enc.init(input.next().unwrap());
        s2 = enc.init(input.next().unwrap());
        enc.encode(&mut out, &mut s1, input.next().unwrap());
        out.flush();
    } else {
        s2 = enc.init(input.next().unwrap());
        s1 = enc.init(input.next().unwrap());
    }
    if (weights.len() - 2) & 2 != 0 {
        enc.encode(&mut out, &mut s2, input.next().unwrap());
        enc.encode(&mut out, &mut s1, input.next().unwrap());
        out.flush();
    }
    while let Some(symbol) = input.next() {
        enc.encode(&mut out, &mut s2, symbol);
        enc.encode(&mut out, &mut s1, input.next().unwrap());
        enc.encode(&mut out, &mut s2, input.next().unwrap());
        enc.encode(&mut out, &mut s1, input.next().unwrap());
        out.flush();
    }
    out.add(s2, log);
    out.flush();
    out.add(s1, log);
    out.flush();
    out.add(1, 1);
    out.flush();
    if out.pos >= out.end {
        0
    } else {
        out.pos + (out.bits != 0) as usize
    }
}

unsafe fn compress_weights(
    dst: *mut u8,
    dst_size: usize,
    weights: &[u8],
    work: &mut WeightsWorkspace,
) -> usize {
    if weights.len() <= 1 {
        return 0;
    }
    work.count.fill(0);
    let mut largest = 0;
    let mut max_symbol = 0;
    for &symbol in weights {
        let s = symbol as usize;
        work.count[s] += 1;
        largest = largest.max(work.count[s]);
        max_symbol = max_symbol.max(s);
    }
    if largest as usize == weights.len() {
        return 1;
    }
    if largest == 1 {
        return 0;
    }
    let log = optimal_fse_log(FSE_LOG, weights.len(), max_symbol as u32, 2);
    let symbols = max_symbol + 1;
    if !normalize(&work.count[..symbols], &mut work.norm[..symbols], weights.len(), log) {
        return GENERIC;
    }
    let header = write_ncount(dst, dst_size, &work.norm[..symbols], log);
    if is_error(header) {
        return header;
    }
    if !build_fse_ctable(work, symbols, log) {
        return GENERIC;
    }
    let body = encode_weights(dst.add(header), dst_size - header, weights, &work.ctable, log);
    if body == 0 { 0 } else { header + body }
}

#[no_mangle]
pub unsafe extern "C" fn HUF_writeCTable_wksp(
    dst: *mut c_void,
    dst_size: usize,
    table: *const CTable,
    max_symbol: c_uint,
    log: c_uint,
    workspace: *mut c_void,
    workspace_size: usize,
) -> usize {
    let Some(work) = align_workspace::<WriteWorkspace>(workspace, workspace_size) else {
        return GENERIC;
    };
    if max_symbol > 255 {
        return SYMBOL_TOO_LARGE;
    }
    if log > HUF_LOG {
        return TABLE_LOG_TOO_LARGE;
    }
    let max_symbol = max_symbol as usize;
    let dst = dst.cast::<u8>();
    let map = ptr::addr_of_mut!((*work).bits_to_weight).cast::<u8>();
    let weights = ptr::addr_of_mut!((*work).weights).cast::<u8>();
    *map = 0;
    for n in 1..=log as usize {
        *map.add(n) = (log as usize + 1 - n) as u8;
    }
    for n in 0..max_symbol {
        let bits = nb_bits(*table.add(n + 1));
        if bits > log as usize {
            return GENERIC;
        }
        *weights.add(n) = *map.add(bits);
    }
    if dst_size == 0 {
        return DST_TOO_SMALL;
    }
    let fse = ptr::addr_of_mut!((*work).fse);
    ptr::write_bytes(fse, 0, 1);
    let compressed = compress_weights(
        dst.add(1),
        dst_size - 1,
        std::slice::from_raw_parts(weights, max_symbol),
        &mut *fse,
    );
    if is_error(compressed) {
        return compressed;
    }
    if compressed > 1 && compressed < max_symbol / 2 {
        *dst = compressed as u8;
        return compressed + 1;
    }
    if max_symbol > 128 {
        return GENERIC;
    }
    let size = (max_symbol + 1) / 2 + 1;
    if size > dst_size {
        return DST_TOO_SMALL;
    }
    *dst = (127 + max_symbol) as u8;
    *weights.add(max_symbol) = 0;
    for n in (0..max_symbol).step_by(2) {
        *dst.add(n / 2 + 1) = (*weights.add(n) << 4) | *weights.add(n + 1);
    }
    size
}

struct NCountReader<'a> {
    src: &'a [u8],
    pos: usize,
}

impl NCountReader<'_> {
    fn peek(&self, n: u32) -> u32 {
        let mut word = 0u32;
        let byte = self.pos >> 3;
        for i in 0..3 {
            word |= u32::from(self.src.get(byte + i).copied().unwrap_or(0)) << (i * 8);
        }
        (word >> (self.pos & 7)) & ((1u32 << n) - 1)
    }

    fn read(&mut self, n: u32) -> u32 {
        let v = self.peek(n);
        self.pos += n as usize;
        v
    }
}

fn read_ncount(src: &[u8], norm: &mut [i16; 256]) -> Result<(usize, usize, u32), usize> {
    if src.is_empty() {
        return Err(SRC_SIZE_WRONG);
    }
    let mut input = NCountReader { src, pos: 0 };
    let log = input.read(4) + 5;
    if log > 15 {
        return Err(TABLE_LOG_TOO_LARGE);
    }
    let mut threshold = 1i32 << log;
    let mut remaining = threshold + 1;
    let mut bits = log + 1;
    let mut previous_zero = false;
    let mut index = 0;
    while remaining > 1 && index < norm.len() {
        if previous_zero {
            loop {
                let skip = input.read(2) as usize;
                index += skip;
                if skip != 3 || index >= norm.len() {
                    break;
                }
            }
            if index >= norm.len() {
                break;
            }
        }
        let max = 2 * threshold - 1 - remaining;
        let low = input.peek(bits - 1) as i32;
        let count = if low < max {
            input.pos += (bits - 1) as usize;
            low
        } else {
            let full = input.read(bits) as i32;
            if full >= threshold { full - max } else { full }
        } - 1;
        norm[index] = count as i16;
        index += 1;
        remaining -= count.abs();
        previous_zero = count == 0;
        if remaining < threshold {
            if remaining <= 1 {
                break;
            }
            bits = highbit(remaining as u32) + 1;
            threshold = 1 << (bits - 1);
        }
    }
    if remaining != 1 {
        return Err(CORRUPTION);
    }
    if index > norm.len() {
        return Err(SYMBOL_TOO_SMALL);
    }
    let size = (input.pos + 7) >> 3;
    if size > src.len() {
        return Err(CORRUPTION);
    }
    Ok((size, index, log))
}

#[derive(Clone, Copy)]
struct FseDecode {
    base: u16,
    symbol: u8,
    bits: u8,
}

struct ReverseBits<'a> {
    src: &'a [u8],
    word: u64,
    pos: usize,
    consumed: u32,
}

impl<'a> ReverseBits<'a> {
    fn new(src: &'a [u8]) -> Result<Self, usize> {
        let last = *src.last().ok_or(SRC_SIZE_WRONG)?;
        if last == 0 {
            return Err(if src.len() >= 8 { GENERIC } else { CORRUPTION });
        }
        let pos = src.len().saturating_sub(8);
        let mut bytes = [0; 8];
        bytes[..src.len() - pos].copy_from_slice(&src[pos..]);
        Ok(Self {
            src,
            word: u64::from_le_bytes(bytes),
            pos,
            consumed: 1 + last.leading_zeros() + (8usize.saturating_sub(src.len()) * 8) as u32,
        })
    }

    fn read(&mut self, n: u32) -> usize {
        let shift = 64u32.wrapping_sub(self.consumed).wrapping_sub(n);
        self.consumed += n;
        (self.word.wrapping_shr(shift) & ((1u64 << n) - 1)) as usize
    }

    fn reload_overflow(&mut self) -> bool {
        if self.consumed > 64 {
            return true;
        }
        if self.pos != 0 {
            let skip = ((self.consumed >> 3) as usize).min(self.pos);
            self.pos -= skip;
            self.consumed -= (skip * 8) as u32;
            let mut bytes = [0; 8];
            bytes.copy_from_slice(&self.src[self.pos..self.pos + 8]);
            self.word = u64::from_le_bytes(bytes);
        }
        false
    }
}

fn decode_weights(dst: &mut [u8], src: &[u8]) -> Result<usize, usize> {
    let mut norm = [0i16; 256];
    let (size, symbols, log) = read_ncount(src, &mut norm)?;
    if log > FSE_LOG {
        return Err(TABLE_LOG_TOO_LARGE);
    }
    let table_size = 1usize << log;
    let dtable_bytes = (1 + table_size) * 4;
    let scratch_bytes = 2 * symbols + table_size + 8;
    const STATS_BYTES: usize = (65 + 1 + 23 + 128 + 1) * 4;
    if 512 + dtable_bytes + scratch_bytes > STATS_BYTES {
        return Err(WORKSPACE_TOO_SMALL);
    }
    let norm = &norm[..symbols];
    let mut spread = [0u8; 64];
    if !spread_symbols(norm, log, &mut spread) {
        return Err(GENERIC);
    }
    let mut next = [0u16; 256];
    for (n, &c) in next.iter_mut().zip(norm) {
        *n = c.unsigned_abs();
    }
    let mut table = [FseDecode { base: 0, symbol: 0, bits: 0 }; 64];
    for i in 0..table_size {
        let symbol = spread[i];
        let state = &mut next[symbol as usize];
        let bits = log - highbit(u32::from(*state));
        table[i] = FseDecode {
            base: (*state << bits) - table_size as u16,
            symbol,
            bits: bits as u8,
        };
        *state += 1;
    }

    let mut stream = ReverseBits::new(&src[size..])?;
    let mut states = [0usize; 2];
    for state in &mut states {
        *state = stream.read(log);
        stream.reload_overflow();
    }
    let mut out = 0;
    let mut lane = 0;
    loop {
        if dst.len() - out < 2 {
            return Err(DST_TOO_SMALL);
        }
        let entry = table[states[lane]];
        dst[out] = entry.symbol;
        out += 1;
        states[lane] = usize::from(entry.base) + stream.read(u32::from(entry.bits));
        lane ^= 1;
        if stream.reload_overflow() {
            dst[out] = table[states[lane]].symbol;
            return Ok(out + 1);
        }
    }
}

fn read_weights(src: &[u8], weights: &mut [u8; 256]) -> Result<(usize, usize, u32, bool), usize> {
    let first = usize::from(*src.first().ok_or(SRC_SIZE_WRONG)?);
    let (size, symbols) = if first >= 128 {
        let symbols = first - 127;
        let size = (symbols + 1) / 2 + 1;
        if size > src.len() {
            return Err(SRC_SIZE_WRONG);
        }
        for i in (0..symbols).step_by(2) {
            let byte = src[1 + (i >> 1)];
            weights[i] = byte >> 4;
            weights[i + 1] = byte & 15;
        }
        (size, symbols)
    } else {
        let size = first + 1;
        if size > src.len() {
            return Err(SRC_SIZE_WRONG);
        }
        (size, decode_weights(&mut weights[..255], &src[1..size])?)
    };
    let mut ranks = [0u32; 13];
    let mut total = 0u32;
    for &weight in &weights[..symbols] {
        if weight > 12 {
            return Err(CORRUPTION);
        }
        ranks[weight as usize] += 1;
        total += (1u32 << weight) >> 1;
    }
    if total == 0 {
        return Err(CORRUPTION);
    }
    let log = highbit(total) + 1;
    if log > 12 {
        return Err(CORRUPTION);
    }
    let rest = (1u32 << log) - total;
    if !rest.is_power_of_two() {
        return Err(CORRUPTION);
    }
    let last = highbit(rest) + 1;
    weights[symbols] = last as u8;
    ranks[last as usize] += 1;
    if ranks[1] < 2 || ranks[1] & 1 != 0 {
        return Err(CORRUPTION);
    }
    Ok((size, symbols + 1, log, ranks[0] != 0))
}

#[no_mangle]
pub unsafe extern "C" fn HUF_readCTable(
    table: *mut CTable,
    max_symbol: *mut c_uint,
    src: *const c_void,
    src_size: usize,
    has_zero_weights: *mut c_uint,
) -> usize {
    if src_size == 0 {
        return SRC_SIZE_WRONG;
    }
    let mut weights = [0u8; 256];
    let (size, symbols, log, has_zero) =
        match read_weights(std::slice::from_raw_parts(src.cast(), src_size), &mut weights) {
            Ok(value) => value,
            Err(err) => return err,
        };
    *has_zero_weights = has_zero as u32;
    if log > 12 {
        return TABLE_LOG_TOO_LARGE;
    }
    if symbols as u32 > (*max_symbol).wrapping_add(1) {
        return SYMBOL_TOO_SMALL;
    }
    *max_symbol = symbols as u32 - 1;
    write_header(table, log, *max_symbol);
    for (i, &weight) in weights[..symbols].iter().enumerate() {
        *table.add(i + 1) = if weight == 0 { 0 } else { (log + 1 - u32::from(weight)) as usize };
    }
    assign_values(table, symbols, log);
    size
}

struct HufWriter {
    word: [usize; 2],
    bits: [usize; 2],
    dst: *mut u8,
    pos: usize,
    end: usize,
}

impl HufWriter {
    #[inline(always)]
    fn add(&mut self, elt: CTable, lane: usize, fast: bool) {
        self.word[lane] = self.word[lane].wrapping_shr(nb_bits(elt) as u32)
            | if fast { elt } else { elt & !255 };
        self.bits[lane] = self.bits[lane].wrapping_add(elt);
    }

    #[inline(always)]
    fn merge(&mut self) {
        self.word[0] = self.word[0].wrapping_shr((self.bits[1] & 255) as u32) | self.word[1];
        self.bits[0] = self.bits[0].wrapping_add(self.bits[1]);
    }

    #[inline(always)]
    unsafe fn flush(&mut self, fast: bool) {
        let bits = self.bits[0] & 255;
        let word = self.word[0].wrapping_shr(64u32.wrapping_sub(bits as u32));
        self.bits[0] &= 7;
        self.dst.add(self.pos).cast::<usize>().write_unaligned(word.to_le());
        self.pos += bits >> 3;
        if !fast {
            self.pos = self.pos.min(self.end);
        }
    }
}

#[inline(always)]
unsafe fn encode_group<const UNROLL: usize, const LAST_FAST: bool>(
    out: &mut HufWriter,
    src: *const u8,
    end: usize,
    table: *const CTable,
    lane: usize,
) {
    for u in 1..UNROLL {
        out.add(*table.add(*src.add(end - u) as usize), lane, true);
    }
    out.add(*table.add(*src.add(end - UNROLL) as usize), lane, LAST_FAST);
}

#[inline(always)]
unsafe fn encode_loop<const UNROLL: usize, const FAST: bool, const LAST_FAST: bool>(
    out: &mut HufWriter,
    src: *const u8,
    len: usize,
    table: *const CTable,
) {
    let mut n = (len as i32).max(0) as usize;
    let rem = n % UNROLL;
    if rem != 0 {
        for _ in 0..rem {
            n -= 1;
            out.add(*table.add(*src.add(n) as usize), 0, false);
        }
        out.flush(FAST);
    }
    if n % (2 * UNROLL) != 0 {
        encode_group::<UNROLL, LAST_FAST>(out, src, n, table, 0);
        out.flush(FAST);
        n -= UNROLL;
    }
    while n != 0 {
        encode_group::<UNROLL, LAST_FAST>(out, src, n, table, 0);
        out.flush(FAST);
        out.word[1] = 0;
        out.bits[1] = 0;
        encode_group::<UNROLL, LAST_FAST>(out, src, n - UNROLL, table, 1);
        out.merge();
        out.flush(FAST);
        n -= 2 * UNROLL;
    }
}

#[inline(always)]
unsafe fn compress1_body(
    dst: *mut u8,
    dst_size: usize,
    src: *const u8,
    src_size: usize,
    table: *const CTable,
) -> usize {
    let log = usize::from(HUF_readCTableHeader(table).tableLog);
    if dst_size <= 8 {
        return 0;
    }
    let mut out = HufWriter { word: [0; 2], bits: [0; 2], dst, pos: 0, end: dst_size - 8 };
    let ct = table.add(1);
    let tight_bound = (src_size.wrapping_mul(log) >> 3).wrapping_add(8);
    if dst_size < tight_bound || log > HUF_LOG as usize {
        encode_loop::<4, false, false>(&mut out, src, src_size, ct);
    } else {
        match log {
            11 => encode_loop::<5, true, false>(&mut out, src, src_size, ct),
            10 => encode_loop::<5, true, true>(&mut out, src, src_size, ct),
            9 => encode_loop::<6, true, false>(&mut out, src, src_size, ct),
            8 => encode_loop::<7, true, false>(&mut out, src, src_size, ct),
            7 => encode_loop::<8, true, false>(&mut out, src, src_size, ct),
            _ => encode_loop::<9, true, true>(&mut out, src, src_size, ct),
        }
    }
    out.add((1usize << 63) | 1, 0, false);
    out.flush(false);
    if out.pos >= out.end {
        0
    } else {
        out.pos + (out.bits[0] != 0) as usize
    }
}

#[target_feature(enable = "lzcnt,bmi1,bmi2")]
unsafe fn compress1_bmi2(
    dst: *mut u8,
    dst_size: usize,
    src: *const u8,
    src_size: usize,
    table: *const CTable,
) -> usize {
    compress1_body(dst, dst_size, src, src_size, table)
}

#[no_mangle]
pub unsafe extern "C" fn HUF_compress1X_usingCTable(
    dst: *mut c_void,
    dst_size: usize,
    src: *const c_void,
    src_size: usize,
    table: *const CTable,
    flags: c_int,
) -> usize {
    if flags & 1 != 0 {
        compress1_bmi2(dst.cast(), dst_size, src.cast(), src_size, table)
    } else {
        compress1_body(dst.cast(), dst_size, src.cast(), src_size, table)
    }
}

#[no_mangle]
pub unsafe extern "C" fn HUF_compress4X_usingCTable(
    dst: *mut c_void,
    dst_size: usize,
    src: *const c_void,
    src_size: usize,
    table: *const CTable,
    flags: c_int,
) -> usize {
    if dst_size < 17 || src_size < 12 {
        return 0;
    }
    let dst = dst.cast::<u8>();
    let src = src.cast::<u8>();
    let segment = src_size.wrapping_add(3) / 4;
    let mut written = 6;
    for stream in 0..4 {
        let offset = stream * segment;
        let len = if stream == 3 { src_size - offset } else { segment };
        let size = HUF_compress1X_usingCTable(
            dst.add(written).cast(),
            dst_size - written,
            src.add(offset).cast(),
            len,
            table,
            flags,
        );
        if is_error(size) {
            return size;
        }
        if size == 0 || size > 65535 {
            return 0;
        }
        if stream != 3 {
            dst.add(stream * 2).cast::<u16>().write_unaligned((size as u16).to_le());
        }
        written += size;
    }
    written
}

#[no_mangle]
pub unsafe extern "C" fn HUF_optimalTableLog(
    max_log: c_uint,
    src_size: usize,
    max_symbol: c_uint,
    workspace: *mut c_void,
    workspace_size: usize,
    table: *mut CTable,
    count: *const c_uint,
    flags: c_int,
) -> c_uint {
    if flags & 2 == 0 {
        return optimal_fse_log(max_log, src_size, max_symbol, 1);
    }
    if workspace_size < BUILD_SIZE {
        return max_log;
    }
    let dst = workspace.cast::<u8>().add(WRITE_SIZE).cast();
    let dst_size = workspace_size - WRITE_SIZE;
    let min_log = HUF_minTableLog(HUF_cardinality(count, max_symbol));
    let mut best_size = usize::MAX - 1;
    let mut best_log = max_log;
    for guess in min_log..=max_log {
        let bits = HUF_buildCTable_wksp(table, count, max_symbol, guess, workspace, workspace_size);
        if is_error(bits) {
            continue;
        }
        if bits < guess as usize && guess > min_log {
            break;
        }
        let header = HUF_writeCTable_wksp(
            dst, dst_size, table, max_symbol, bits as u32, workspace, workspace_size,
        );
        if is_error(header) {
            continue;
        }
        let size = HUF_estimateCompressedSize(table, count, max_symbol).wrapping_add(header);
        if size > best_size + 1 {
            break;
        }
        if size < best_size {
            best_size = size;
            best_log = guess;
        }
    }
    best_log
}

#[repr(C)]
struct RepeatWorkspace {
    count: [u32; 256],
    table: [CTable; 257],
    work: [u32; BUILD_SIZE / size_of::<u32>()],
}

unsafe fn histogram(
    count: *mut u32,
    max_symbol: &mut u32,
    src: *const u8,
    size: usize,
    scratch: *mut u32,
) -> usize {
    if size < 1500 && *max_symbol == 255 {
        ptr::write_bytes(count, 0, 256);
        let mut largest = 0;
        for i in 0..size {
            let slot = count.add(*src.add(i) as usize);
            *slot += 1;
            largest = largest.max(*slot);
        }
        while *max_symbol != 0 && *count.add(*max_symbol as usize) == 0 {
            *max_symbol -= 1;
        }
        return largest as usize;
    }
    ptr::write_bytes(scratch, 0, 1024);
    for i in 0..size {
        let slot = scratch.add((i & 3) * 256 + *src.add(i) as usize);
        *slot += 1;
    }
    let mut largest = 0;
    for i in 0..256 {
        let slot = scratch.add(i);
        *slot += *scratch.add(256 + i) + *scratch.add(512 + i) + *scratch.add(768 + i);
        largest = largest.max(*slot);
    }
    let mut top = 255;
    while top != 0 && *scratch.add(top) == 0 {
        top -= 1;
    }
    if top > *max_symbol as usize {
        return SYMBOL_TOO_SMALL;
    }
    ptr::copy_nonoverlapping(scratch, count, *max_symbol as usize + 1);
    *max_symbol = top as u32;
    largest as usize
}

unsafe fn sample_largest(count: *mut u32, max_symbol: u32, src: *const u8) -> usize {
    ptr::write_bytes(count, 0, max_symbol as usize + 1);
    for i in 0..4096 {
        let slot = count.add(*src.add(i) as usize);
        *slot += 1;
    }
    let mut largest = 0;
    for i in 0..=max_symbol as usize {
        largest = largest.max(*count.add(i));
    }
    largest as usize
}

unsafe fn compress_with_header<const FOUR: bool>(
    dst: *mut c_void,
    dst_size: usize,
    prefix: usize,
    src: *const c_void,
    src_size: usize,
    table: *const CTable,
    flags: c_int,
) -> usize {
    let body = if FOUR {
        HUF_compress4X_usingCTable(
            dst.cast::<u8>().add(prefix).cast(), dst_size - prefix, src, src_size, table, flags,
        )
    } else {
        HUF_compress1X_usingCTable(
            dst.cast::<u8>().add(prefix).cast(), dst_size - prefix, src, src_size, table, flags,
        )
    };
    if is_error(body) {
        body
    } else if body == 0 || prefix + body >= src_size - 1 {
        0
    } else {
        prefix + body
    }
}

unsafe fn compress_repeat<const FOUR: bool>(
    dst: *mut c_void,
    dst_size: usize,
    src: *const c_void,
    src_size: usize,
    mut max_symbol: c_uint,
    mut log: c_uint,
    workspace: *mut c_void,
    workspace_size: usize,
    old_table: *mut CTable,
    repeat: *mut c_uint,
    flags: c_int,
) -> usize {
    let Some(workspace) = align_workspace::<RepeatWorkspace>(workspace, workspace_size) else {
        return WORKSPACE_TOO_SMALL;
    };
    if src_size == 0 || dst_size == 0 {
        return 0;
    }
    if src_size > 128 * 1024 {
        return SRC_SIZE_WRONG;
    }
    if log > HUF_LOG {
        return TABLE_LOG_TOO_LARGE;
    }
    if max_symbol > 255 {
        return SYMBOL_TOO_LARGE;
    }
    if max_symbol == 0 {
        max_symbol = 255;
    }
    if log == 0 {
        log = HUF_LOG;
    }
    if flags & 4 != 0 && !repeat.is_null() && *repeat == 2 {
        return compress_with_header::<FOUR>(dst, dst_size, 0, src, src_size, old_table, flags);
    }

    let count = ptr::addr_of_mut!((*workspace).count).cast::<u32>();
    let table = ptr::addr_of_mut!((*workspace).table).cast::<CTable>();
    let scratch = ptr::addr_of_mut!((*workspace).work).cast::<u32>();
    let input = src.cast::<u8>();
    if flags & 8 != 0 && src_size >= 4096 * 10 {
        let a = sample_largest(count, max_symbol, input);
        let b = sample_largest(count, max_symbol, input.add(src_size - 4096));
        if a + b <= ((2 * 4096) >> 7) + 4 {
            return 0;
        }
    }
    let largest = histogram(count, &mut max_symbol, input, src_size, scratch);
    if is_error(largest) {
        return largest;
    }
    if largest == src_size {
        *dst.cast::<u8>() = *input;
        return 1;
    }
    if largest <= (src_size >> 7) + 4 {
        return 0;
    }
    if !repeat.is_null()
        && *repeat == 1
        && HUF_validateCTable(old_table, count, max_symbol) == 0
    {
        *repeat = 0;
    }
    if flags & 4 != 0 && !repeat.is_null() && *repeat != 0 {
        return compress_with_header::<FOUR>(dst, dst_size, 0, src, src_size, old_table, flags);
    }
    log = HUF_optimalTableLog(
        log, src_size, max_symbol, scratch.cast(), BUILD_SIZE, table, count, flags,
    );
    let bits = HUF_buildCTable_wksp(table, count, max_symbol, log, scratch.cast(), BUILD_SIZE);
    if is_error(bits) {
        return bits;
    }
    let header = HUF_writeCTable_wksp(
        dst, dst_size, table, max_symbol, bits as u32, scratch.cast(), WRITE_SIZE,
    );
    if is_error(header) {
        return header;
    }
    if !repeat.is_null() && *repeat != 0 {
        let old_size = HUF_estimateCompressedSize(old_table, count, max_symbol);
        let new_size = HUF_estimateCompressedSize(table, count, max_symbol);
        if old_size <= header + new_size || header + 12 >= src_size {
            return compress_with_header::<FOUR>(dst, dst_size, 0, src, src_size, old_table, flags);
        }
    }
    if header + 12 >= src_size {
        return 0;
    }
    if !repeat.is_null() {
        *repeat = 0;
    }
    if !old_table.is_null() {
        ptr::copy_nonoverlapping(table, old_table, 257);
    }
    compress_with_header::<FOUR>(dst, dst_size, header, src, src_size, table, flags)
}

#[no_mangle]
pub unsafe extern "C" fn HUF_compress1X_repeat(
    dst: *mut c_void,
    dst_size: usize,
    src: *const c_void,
    src_size: usize,
    max_symbol: c_uint,
    log: c_uint,
    workspace: *mut c_void,
    workspace_size: usize,
    table: *mut CTable,
    repeat: *mut c_uint,
    flags: c_int,
) -> usize {
    compress_repeat::<false>(
        dst, dst_size, src, src_size, max_symbol, log, workspace, workspace_size, table, repeat,
        flags,
    )
}

#[no_mangle]
pub unsafe extern "C" fn HUF_compress4X_repeat(
    dst: *mut c_void,
    dst_size: usize,
    src: *const c_void,
    src_size: usize,
    max_symbol: c_uint,
    log: c_uint,
    workspace: *mut c_void,
    workspace_size: usize,
    table: *mut CTable,
    repeat: *mut c_uint,
    flags: c_int,
) -> usize {
    compress_repeat::<true>(
        dst, dst_size, src, src_size, max_symbol, log, workspace, workspace_size, table, repeat,
        flags,
    )
}
