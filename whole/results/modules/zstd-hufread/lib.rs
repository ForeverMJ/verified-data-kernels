#![crate_type = "cdylib"]
#![allow(non_snake_case)]

use std::arch::asm;
use std::ffi::c_void;
use std::mem::size_of;
use std::ptr;

const GENERIC: usize = error(1);
const CORRUPTION: usize = error(20);
const TABLE_LOG_TOO_LARGE: usize = error(44);
const MAX_SYMBOL_TOO_SMALL: usize = error(48);
const DST_TOO_SMALL: usize = error(70);
const SRC_SIZE_WRONG: usize = error(72);

const BMI2: i32 = 1;
const DISABLE_ASM: i32 = 1 << 4;
const DISABLE_FAST: i32 = 1 << 5;
const MAX_LOG: usize = 12;
const FAST_LOG: u32 = 11;
const STATS_WORDS: usize = 65 + 1 + 24 + 128 + 1;

const fn error(code: usize) -> usize {
    0usize.wrapping_sub(code)
}

fn is_error(code: usize) -> bool {
    code > error(120)
}

#[repr(C)]
#[derive(Clone, Copy)]
struct DTableDesc {
    max_log: u8,
    kind: u8,
    log: u8,
    reserved: u8,
}

unsafe fn descriptor(table: *const u32) -> DTableDesc {
    table.cast::<DTableDesc>().read_unaligned()
}

#[repr(C)]
#[derive(Clone, Copy)]
struct BitStream {
    container: u64,
    consumed: u32,
    ip: *const u8,
    start: *const u8,
    limit: *const u8,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reload {
    Unfinished,
    EndOfBuffer,
    Completed,
    Overflow,
}

static ZERO_WORD: u64 = 0;

impl BitStream {
    unsafe fn new(src: *const u8, size: usize) -> Result<Self, usize> {
        if size == 0 {
            return Err(SRC_SIZE_WRONG);
        }
        let last = src.add(size - 1).read();
        if last == 0 {
            return Err(if size >= 8 { GENERIC } else { CORRUPTION });
        }
        let mut consumed = 1 + last.leading_zeros();
        let (ip, container) = if size >= 8 {
            let ip = src.add(size - 8);
            (ip, ip.cast::<u64>().read_unaligned())
        } else {
            let mut word = 0;
            for i in 0..size {
                word |= u64::from(src.add(i).read()) << (i * 8);
            }
            consumed += ((8 - size) * 8) as u32;
            (src, word)
        };
        Ok(Self {
            container,
            consumed,
            ip,
            start: src,
            limit: src.wrapping_add(8),
        })
    }

    #[inline(always)]
    fn look_fast(&self, n: u32) -> usize {
        (self.container.wrapping_shl(self.consumed) >> ((64 - n) & 63)) as usize
    }

    #[inline(always)]
    fn read_bits(&mut self, n: u32) -> usize {
        let shift = 64u32.wrapping_sub(self.consumed).wrapping_sub(n);
        let result = self.container.wrapping_shr(shift) & ((1u64 << n) - 1);
        self.consumed += n;
        result as usize
    }

    #[inline(always)]
    unsafe fn reload_internal(&mut self) {
        self.ip = self.ip.sub((self.consumed >> 3) as usize);
        self.consumed &= 7;
        self.container = self.ip.cast::<u64>().read_unaligned();
    }

    #[inline(always)]
    unsafe fn reload_fast(&mut self) -> bool {
        if self.ip < self.limit || self.consumed > 64 {
            return false;
        }
        self.reload_internal();
        true
    }

    #[inline(always)]
    unsafe fn reload(&mut self) -> Reload {
        if self.consumed > 64 {
            self.ip = ptr::addr_of!(ZERO_WORD).cast();
            return Reload::Overflow;
        }
        if self.ip >= self.limit {
            self.reload_internal();
            return Reload::Unfinished;
        }
        if self.ip == self.start {
            return if self.consumed == 64 {
                Reload::Completed
            } else {
                Reload::EndOfBuffer
            };
        }
        let available = (self.ip as usize) - (self.start as usize);
        let wanted = (self.consumed >> 3) as usize;
        let moved = wanted.min(available);
        self.ip = self.ip.sub(moved);
        self.consumed -= (moved * 8) as u32;
        self.container = self.ip.cast::<u64>().read_unaligned();
        if wanted > available {
            Reload::EndOfBuffer
        } else {
            Reload::Unfinished
        }
    }

    #[inline(always)]
    fn finished(&self) -> bool {
        self.ip == self.start && self.consumed == 64
    }
}

/* The FSE alphabet in a Huffman header is normalized in forward bit order.
 * Its two-state symbol stream, like the Huffman streams, is read backwards. */
struct ForwardBits {
    src: *const u8,
    size: usize,
    pos: usize,
}

impl ForwardBits {
    unsafe fn peek(&self, n: usize) -> usize {
        let offset = self.pos / 8;
        let mut word = 0u32;
        for i in 0..3 {
            if offset + i < self.size {
                word |= u32::from(self.src.add(offset + i).read()) << (8 * i);
            }
        }
        ((word >> (self.pos % 8)) as usize) & ((1 << n) - 1)
    }

    unsafe fn take(&mut self, n: usize) -> usize {
        let value = self.peek(n);
        self.pos += n;
        value
    }
}

unsafe fn read_normalized_counts(
    src: *const u8,
    size: usize,
    counts: &mut [i16; 256],
) -> Result<(usize, usize, usize), usize> {
    if size == 0 {
        return Err(SRC_SIZE_WRONG);
    }
    let mut bits = ForwardBits { src, size, pos: 0 };
    let log = bits.take(4) + 5;
    if log > 15 {
        return Err(TABLE_LOG_TOO_LARGE);
    }

    let mut remaining = (1 << log) + 1;
    let mut threshold = 1 << log;
    let mut width = log + 1;
    let mut symbol = 0usize;
    let mut previous_zero = false;

    while remaining > 1 && symbol < counts.len() {
        if previous_zero {
            loop {
                let repeat = bits.take(2);
                symbol += repeat;
                if symbol >= counts.len() || repeat != 3 {
                    break;
                }
            }
            if symbol >= counts.len() {
                break;
            }
        }

        let max = 2 * threshold - 1 - remaining;
        let mut count = if bits.peek(width - 1) < max {
            bits.take(width - 1)
        } else {
            let value = bits.take(width);
            if value >= threshold { value - max } else { value }
        } as i32;
        count -= 1;
        remaining -= count.unsigned_abs() as usize;
        counts[symbol] = count as i16;
        symbol += 1;
        previous_zero = count == 0;
        while remaining < threshold && remaining > 1 {
            width -= 1;
            threshold >>= 1;
        }
    }

    if remaining != 1 {
        return Err(CORRUPTION);
    }
    if symbol > counts.len() {
        return Err(MAX_SYMBOL_TOO_SMALL);
    }
    let bytes = bits.pos.div_ceil(8);
    if bytes > size {
        return Err(CORRUPTION);
    }
    Ok((bytes, log, symbol))
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FseEntry {
    base: u16,
    symbol: u8,
    bits: u8,
}

unsafe fn build_fse_table(
    table: *mut FseEntry,
    log: usize,
    counts: &[i16],
) -> Result<(), usize> {
    let size = 1usize << log;
    let mask = size - 1;
    let step = (size >> 1) + (size >> 3) + 3;
    let mut spread = [0u8; 64];
    let mut next = [0u16; 256];
    let mut high = size;
    for (s, &count) in counts.iter().enumerate() {
        if count == -1 {
            high = high.checked_sub(1).ok_or(CORRUPTION)?;
            spread[high] = s as u8;
            next[s] = 1;
        } else {
            next[s] = count as u16;
        }
    }
    let mut pos = 0;
    for (s, &count) in counts.iter().enumerate() {
        for _ in 0..count.max(0) {
            if pos >= high {
                return Err(CORRUPTION);
            }
            spread[pos] = s as u8;
            loop {
                pos = (pos + step) & mask;
                if pos < high {
                    break;
                }
            }
        }
    }
    if pos != 0 {
        return Err(CORRUPTION);
    }
    for (i, &symbol) in spread[..size].iter().enumerate() {
        let state = &mut next[symbol as usize];
        let n = *state;
        if n == 0 {
            return Err(CORRUPTION);
        }
        *state += 1;
        let bits = log as u32 - n.ilog2();
        table.add(i).write(FseEntry {
            base: (n << bits) - size as u16,
            symbol,
            bits: bits as u8,
        });
    }
    Ok(())
}

#[inline(always)]
unsafe fn fse_symbol(table: *const FseEntry, state: &mut usize, bits: &mut BitStream) -> u8 {
    let entry = table.add(*state).read();
    *state = entry.base as usize + bits.read_bits(entry.bits as u32);
    entry.symbol
}

unsafe fn decompress_weights(
    dst: &mut [u8],
    src: *const u8,
    size: usize,
    scratch: &mut [u32; STATS_WORDS],
) -> Result<usize, usize> {
    let counts = &mut *scratch.as_mut_ptr().cast::<[i16; 256]>();
    counts.fill(0);
    let (header, log, symbols) = read_normalized_counts(src, size, counts)?;
    if log > 6 {
        return Err(TABLE_LOG_TOO_LARGE);
    }
    let table = scratch.as_mut_ptr().add(128).cast::<FseEntry>();
    let counts = &*scratch.as_ptr().cast::<[i16; 256]>();
    build_fse_table(table, log, &counts[..symbols])?;
    let mut bits = BitStream::new(src.add(header), size - header)?;
    let mut states = [0usize; 2];
    for state in &mut states {
        *state = bits.read_bits(log as u32);
        bits.reload();
    }
    bits.reload();

    let mut written = 0;
    let mut turn = 0;
    loop {
        if dst.len() - written < 2 {
            return Err(DST_TOO_SMALL);
        }
        dst[written] = fse_symbol(table, &mut states[turn], &mut bits);
        written += 1;
        turn ^= 1;
        if bits.reload() == Reload::Overflow {
            dst[written] = fse_symbol(table, &mut states[turn], &mut bits);
            return Ok(written + 1);
        }
    }
}

unsafe fn read_stats(
    weights: &mut [u8; 256],
    ranks: &mut [u32; MAX_LOG + 1],
    scratch: &mut [u32; STATS_WORDS],
    src: *const u8,
    size: usize,
) -> Result<(usize, usize, usize), usize> {
    if size == 0 {
        return Err(SRC_SIZE_WRONG);
    }
    let first = src.read() as usize;
    let (header, count) = if first >= 128 {
        let count = first - 127;
        let bytes = count.div_ceil(2);
        if bytes + 1 > size {
            return Err(SRC_SIZE_WRONG);
        }
        for i in 0..bytes {
            let byte = src.add(i + 1).read();
            weights[2 * i] = byte >> 4;
            weights[2 * i + 1] = byte & 15;
        }
        (bytes + 1, count)
    } else {
        if first + 1 > size {
            return Err(SRC_SIZE_WRONG);
        }
        let count = decompress_weights(&mut weights[..255], src.add(1), first, scratch)?;
        (first + 1, count)
    };

    ranks.fill(0);
    let mut total = 0u32;
    for &weight in &weights[..count] {
        if weight as usize > MAX_LOG {
            return Err(CORRUPTION);
        }
        ranks[weight as usize] += 1;
        total += (1u32 << weight) >> 1;
    }
    if total == 0 {
        return Err(CORRUPTION);
    }
    let log = total.ilog2() as usize + 1;
    if log > MAX_LOG {
        return Err(CORRUPTION);
    }
    let last = (1u32 << log) - total;
    if !last.is_power_of_two() {
        return Err(CORRUPTION);
    }
    let last_weight = last.ilog2() as usize + 1;
    weights[count] = last_weight as u8;
    ranks[last_weight] += 1;
    if ranks[1] < 2 || ranks[1] & 1 != 0 {
        return Err(CORRUPTION);
    }
    Ok((header, count + 1, log))
}

#[repr(C)]
struct X1Workspace {
    ranks: [u32; MAX_LOG + 1],
    starts: [u32; MAX_LOG + 1],
    scratch: [u32; STATS_WORDS],
    sorted: [u8; 256],
    weights: [u8; 256],
}

#[repr(C)]
struct X2Workspace {
    values: [[u32; MAX_LOG + 1]; MAX_LOG],
    ranks: [u32; MAX_LOG + 1],
    starts: [u32; MAX_LOG + 3],
    sorted: [u8; 256],
    weights: [u8; 256],
    scratch: [u32; STATS_WORDS],
}

#[no_mangle]
pub unsafe extern "C" fn HUF_readDTableX1_wksp(
    table: *mut u32,
    src: *const c_void,
    src_size: usize,
    workspace: *mut c_void,
    workspace_size: usize,
    _flags: i32,
) -> usize {
    if workspace_size < size_of::<X1Workspace>() {
        return TABLE_LOG_TOO_LARGE;
    }
    let w = workspace.cast::<X1Workspace>();
    // The caller's scratch storage does not have to be initialized.
    ptr::write_bytes(w, 0, 1);
    let w = &mut *w;
    let (header, count, mut log) = match read_stats(
        &mut w.weights, &mut w.ranks, &mut w.scratch, src.cast(), src_size,
    ) {
        Ok(value) => value,
        Err(err) => return err,
    };

    let mut desc = descriptor(table);
    let max_log = desc.max_log as usize + 1;
    let target = max_log.min(FAST_LOG as usize);
    if log < target {
        let scale = target - log;
        for weight in &mut w.weights[..count] {
            if *weight != 0 {
                *weight += scale as u8;
            }
        }
        for rank in (scale + 1..=target).rev() {
            w.ranks[rank] = w.ranks[rank - scale];
        }
        w.ranks[1..=scale].fill(0);
        log = target;
    }
    if log > max_log {
        return TABLE_LOG_TOO_LARGE;
    }
    desc.kind = 0;
    desc.log = log as u8;
    table.cast::<DTableDesc>().write_unaligned(desc);

    let mut next = 0;
    for rank in 0..=log {
        w.starts[rank] = next;
        next += w.ranks[rank];
    }
    for (s, &weight) in w.weights[..count].iter().enumerate() {
        let next = &mut w.starts[weight as usize];
        w.sorted[*next as usize] = s as u8;
        *next += 1;
    }

    let entries = table.add(1).cast::<u16>();
    let mut symbol = w.ranks[0] as usize;
    let mut index = 0;
    for weight in 1..=log {
        let repeats = 1 << (weight - 1);
        let bits = (log + 1 - weight) as u16;
        for _ in 0..w.ranks[weight] {
            let entry = (u16::from(w.sorted[symbol]) << 8) | bits;
            for i in 0..repeats {
                entries.add(index + i).write(entry);
            }
            index += repeats;
            symbol += 1;
        }
    }
    header
}

#[inline]
unsafe fn fill_x2_rank(
    mut dst: *mut u32,
    symbols: &[u8],
    bits: usize,
    log: usize,
    first: Option<u8>,
) {
    let copies = 1usize << (log - bits);
    for &symbol in symbols {
        let entry = match first {
            Some(first) => u32::from(first) | (u32::from(symbol) << 8) | (2 << 24),
            None => u32::from(symbol) | (1 << 24),
        } | ((bits as u32) << 16);
        for i in 0..copies {
            dst.add(i).write(entry);
        }
        dst = dst.add(copies);
    }
}

#[no_mangle]
pub unsafe extern "C" fn HUF_readDTableX2_wksp(
    table: *mut u32,
    src: *const c_void,
    src_size: usize,
    workspace: *mut c_void,
    workspace_size: usize,
    _flags: i32,
) -> usize {
    let mut desc = descriptor(table);
    if workspace_size < size_of::<X2Workspace>() {
        return GENERIC;
    }
    let w = workspace.cast::<X2Workspace>();
    ptr::write_bytes(w, 0, 1);
    let w = &mut *w;
    let mut target = desc.max_log as usize;
    if target > MAX_LOG {
        return TABLE_LOG_TOO_LARGE;
    }
    let (header, count, log) = match read_stats(
        &mut w.weights, &mut w.ranks, &mut w.scratch, src.cast(), src_size,
    ) {
        Ok(value) => value,
        Err(err) => return err,
    };
    if log > target {
        return TABLE_LOG_TOO_LARGE;
    }
    if log <= FAST_LOG as usize && target > FAST_LOG as usize {
        target = FAST_LOG as usize;
    }

    let mut max_weight = log;
    while w.ranks[max_weight] == 0 {
        max_weight -= 1;
    }
    let mut next = 0;
    for rank in 1..=max_weight {
        w.starts[rank + 1] = next;
        next += w.ranks[rank];
    }
    w.starts[1] = next;
    w.starts[max_weight + 2] = next;
    for (s, &weight) in w.weights[..count].iter().enumerate() {
        let next = &mut w.starts[weight as usize + 1];
        w.sorted[*next as usize] = s as u8;
        *next += 1;
    }
    w.starts[1] = 0;

    let baseline = log + 1;
    let min_bits = baseline - max_weight;
    let mut next = 0;
    for rank in 1..=max_weight {
        w.values[0][rank] = next;
        next += w.ranks[rank] << (target - (baseline - rank));
    }
    for consumed in min_bits..=target - min_bits {
        for rank in 1..=max_weight {
            w.values[consumed][rank] = w.values[0][rank] >> consumed;
        }
    }

    let entries = table.add(1);
    for rank in 1..=max_weight {
        let begin = w.starts[rank] as usize;
        let end = w.starts[rank + 1] as usize;
        let bits = baseline - rank;
        let rank_dst = entries.add(w.values[0][rank] as usize);
        if target - bits < min_bits {
            fill_x2_rank(rank_dst, &w.sorted[begin..end], bits, target, None);
            continue;
        }

        let subtable_size = 1usize << (target - bits);
        let min_weight = (baseline + bits).saturating_sub(target).max(1);
        for (i, &first) in w.sorted[begin..end].iter().enumerate() {
            let subtable = rank_dst.add(i * subtable_size);
            let single = u32::from(first) | ((bits as u32) << 16) | (1 << 24);
            let skip = w.values[bits][min_weight] as usize;
            for j in 0..skip {
                subtable.add(j).write(single);
            }
            for second_rank in min_weight..=max_weight {
                let begin = w.starts[second_rank] as usize;
                let end = w.starts[second_rank + 1] as usize;
                fill_x2_rank(
                    subtable.add(w.values[bits][second_rank] as usize),
                    &w.sorted[begin..end],
                    bits + baseline - second_rank,
                    target,
                    Some(first),
                );
            }
        }
    }

    desc.kind = 1;
    desc.log = target as u8;
    table.cast::<DTableDesc>().write_unaligned(desc);
    header
}

#[inline(always)]
unsafe fn decode_entry<const X2: bool>(
    dst: *mut u8,
    bits: &mut BitStream,
    table: *const u8,
    log: u32,
) -> usize {
    let index = bits.look_fast(log);
    if X2 {
        let entry = table.cast::<u32>().add(index).read();
        dst.cast::<u16>().write_unaligned(entry as u16);
        bits.consumed += (entry >> 16) & 255;
        (entry >> 24) as usize
    } else {
        let entry = table.cast::<u16>().add(index).read();
        dst.write((entry >> 8) as u8);
        bits.consumed += u32::from(entry & 255);
        1
    }
}

#[inline(always)]
unsafe fn decode_last_x2(dst: *mut u8, bits: &mut BitStream, table: *const u8, log: u32) {
    let table = table.cast::<u32>();
    let index = bits.look_fast(log);
    let entry = table.add(index).read();
    dst.write(entry as u8);
    let used = if entry >> 24 == 1 {
        (entry >> 16) & 255
    } else {
        let mut k = 1;
        while k < log {
            let mask = (1usize << (log - k)) - 1;
            let left = table.add(index & !mask).cast::<u8>().read();
            let right = table.add(index | mask).cast::<u8>().read();
            if left == right {
                break;
            }
            k += 1;
        }
        k
    };
    bits.consumed += used;
}

#[inline(always)]
unsafe fn decode_stream<const X2: bool>(
    dst: *mut u8,
    size: usize,
    bits: &mut BitStream,
    table: *const u8,
    log: u32,
) {
    let mut pos = 0;
    if X2 {
        if size >= 8 {
            let batch = if log <= FAST_LOG { 5 } else { 4 };
            while (bits.reload() == Reload::Unfinished) & (size - pos >= batch * 2) {
                for _ in 0..batch {
                    pos += decode_entry::<X2>(dst.add(pos), bits, table, log);
                }
            }
        } else {
            bits.reload();
        }
        if size - pos >= 2 {
            while (bits.reload() == Reload::Unfinished) & (size - pos >= 2) {
                pos += decode_entry::<X2>(dst.add(pos), bits, table, log);
            }
            while size - pos >= 2 {
                pos += decode_entry::<X2>(dst.add(pos), bits, table, log);
            }
        }
        if pos < size {
            decode_last_x2(dst.add(pos), bits, table, log);
        }
    } else {
        if size > 3 {
            while (bits.reload() == Reload::Unfinished) & (size - pos >= 4) {
                for _ in 0..4 {
                    pos += decode_entry::<X2>(dst.add(pos), bits, table, log);
                }
            }
        } else {
            bits.reload();
        }
        while pos < size {
            pos += decode_entry::<X2>(dst.add(pos), bits, table, log);
        }
    }
}

unsafe fn split_streams(src: *const u8, size: usize) -> ([usize; 4], [usize; 4]) {
    let l1 = src.cast::<u16>().read_unaligned() as usize;
    let l2 = src.add(2).cast::<u16>().read_unaligned() as usize;
    let l3 = src.add(4).cast::<u16>().read_unaligned() as usize;
    let starts = [6, 6 + l1, 6 + l1 + l2, 6 + l1 + l2 + l3];
    (starts, [l1, l2, l3, size.wrapping_sub(starts[3])])
}

#[inline(always)]
unsafe fn decompress_body<const X2: bool, const FOUR: bool>(
    dst: *mut u8,
    dst_size: usize,
    src: *const u8,
    src_size: usize,
    dtable: *const u32,
) -> usize {
    let log = descriptor(dtable).log as u32;
    let table = dtable.add(1).cast::<u8>();
    if !FOUR {
        let mut bits = match BitStream::new(src, src_size) {
            Ok(value) => value,
            Err(err) => return err,
        };
        decode_stream::<X2>(dst, dst_size, &mut bits, table, log);
        return if bits.finished() { dst_size } else { CORRUPTION };
    }

    if src_size < 10 || dst_size < 6 {
        return CORRUPTION;
    }
    let (starts, lengths) = split_streams(src, src_size);
    let segment = dst_size.div_ceil(4);
    let mut pos = [0, segment, 2 * segment, 3 * segment];
    let ends = [segment, 2 * segment, 3 * segment, dst_size];
    if lengths[3] > src_size || pos[3] > dst_size {
        return CORRUPTION;
    }

    let mut streams = [BitStream {
        container: 0, consumed: 0, ip: src, start: src, limit: src,
    }; 4];
    for i in 0..4 {
        streams[i] = match BitStream::new(src.add(starts[i]), lengths[i]) {
            Ok(value) => value,
            Err(err) => return err,
        };
    }

    let batch = if X2 { 8 } else { 4 };
    if dst_size - pos[3] >= 8 {
        let mut more = true;
        while more && dst_size - pos[3] >= batch {
            for _ in 0..4 {
                for i in 0..4 {
                    pos[i] += decode_entry::<X2>(dst.add(pos[i]), &mut streams[i], table, log);
                }
            }
            for stream in &mut streams {
                more &= stream.reload_fast();
            }
        }
    }
    if (0..3).any(|i| pos[i] > ends[i]) {
        return CORRUPTION;
    }
    for i in 0..4 {
        decode_stream::<X2>(dst.add(pos[i]), ends[i] - pos[i], &mut streams[i], table, log);
    }
    if streams.iter().all(BitStream::finished) { dst_size } else { CORRUPTION }
}

#[target_feature(enable = "lzcnt,bmi1,bmi2")]
unsafe fn decompress_bmi2<const X2: bool, const FOUR: bool>(
    dst: *mut u8,
    dst_size: usize,
    src: *const u8,
    src_size: usize,
    table: *const u32,
) -> usize {
    decompress_body::<X2, FOUR>(dst, dst_size, src, src_size, table)
}

#[repr(C)]
pub struct HUF_DecompressFastArgs {
    pub ip: [*const u8; 4],
    pub op: [*mut u8; 4],
    pub bits: [u64; 4],
    pub dt: *const c_void,
    pub ilowest: *const u8,
    pub oend: *mut u8,
    pub iend: [*const u8; 4],
}

#[inline(always)]
unsafe fn fast_shift<const NATIVE: bool>(mut value: u64, shift: u32) -> u64 {
    if NATIVE {
        asm!(
            "shlx {value}, {value}, {count}",
            value = inout(reg) value,
            count = in(reg) u64::from(shift),
            options(pure, nomem, nostack, preserves_flags),
        );
        value
    } else {
        value.wrapping_shl(shift)
    }
}

#[inline(always)]
unsafe fn fast_ctz<const NATIVE: bool>(value: u64) -> usize {
    if NATIVE {
        let count: usize;
        asm!(
            "bsf {count}, {value}",
            count = lateout(reg) count,
            value = in(reg) value,
            options(pure, nomem, nostack),
        );
        count
    } else {
        value.trailing_zeros() as usize
    }
}

#[inline(always)]
unsafe fn fast_loop<const X2: bool, const NATIVE: bool>(args: *mut HUF_DecompressFastArgs) {
    let args = &mut *args;
    let mut bits = args.bits;
    let mut ip = args.ip;
    let mut op = args.op;
    let ends = [op[1], op[2], op[3], args.oend];

    loop {
        let mut iters = (ip[0] as usize).wrapping_sub(args.ilowest as usize) / 7;
        if X2 {
            for i in 0..4 {
                iters = iters.min((ends[i] as usize).wrapping_sub(op[i] as usize) / 10);
            }
        } else {
            iters = iters.min((args.oend as usize).wrapping_sub(op[3] as usize) / 5);
        }
        if iters == 0 || ip[1] < ip[0] || ip[2] < ip[1] || ip[3] < ip[2] {
            break;
        }

        let limit = op[3].wrapping_add(iters * 5);
        while op[3] < limit {
            for _ in 0..5 {
                for i in 0..4 {
                    let index = (bits[i] >> (64 - FAST_LOG)) as usize;
                    if X2 {
                        let entry = args.dt.cast::<u32>().add(index).read_unaligned();
                        op[i].cast::<u16>().write_unaligned(entry as u16);
                        bits[i] = fast_shift::<NATIVE>(bits[i], entry >> 16);
                        op[i] = op[i].add((entry >> 24) as usize);
                    } else {
                        let entry = args.dt.cast::<u16>().add(index).read_unaligned();
                        op[i].write((entry >> 8) as u8);
                        bits[i] = fast_shift::<NATIVE>(bits[i], u32::from(entry));
                        op[i] = op[i].add(1);
                    }
                }
            }
            for i in 0..4 {
                let consumed = fast_ctz::<NATIVE>(bits[i]);
                ip[i] = ip[i].sub(consumed >> 3);
                let word = ip[i].cast::<u64>().read_unaligned() | 1;
                bits[i] = fast_shift::<NATIVE>(word, (consumed & 7) as u32);
            }
        }
    }

    args.ip = ip;
    args.op = op;
    args.bits = bits;
}

#[no_mangle]
pub unsafe extern "C" fn HUF_decompress4X1_usingDTable_internal_fast_asm_loop(
    args: *mut HUF_DecompressFastArgs,
) {
    fast_loop::<false, true>(args);
}

#[no_mangle]
pub unsafe extern "C" fn HUF_decompress4X2_usingDTable_internal_fast_asm_loop(
    args: *mut HUF_DecompressFastArgs,
) {
    fast_loop::<true, true>(args);
}

#[no_mangle]
pub unsafe extern "C" fn _HUF_decompress4X1_usingDTable_internal_fast_asm_loop(
    args: *mut HUF_DecompressFastArgs,
) {
    HUF_decompress4X1_usingDTable_internal_fast_asm_loop(args);
}

#[no_mangle]
pub unsafe extern "C" fn _HUF_decompress4X2_usingDTable_internal_fast_asm_loop(
    args: *mut HUF_DecompressFastArgs,
) {
    HUF_decompress4X2_usingDTable_internal_fast_asm_loop(args);
}

#[target_feature(enable = "lzcnt,bmi1,bmi2")]
unsafe fn fast_rust_loop<const X2: bool>(args: *mut HUF_DecompressFastArgs) {
    fast_loop::<X2, false>(args);
}

#[target_feature(enable = "lzcnt,bmi1,bmi2")]
unsafe fn decompress_fast<const X2: bool>(
    dst: *mut u8,
    dst_size: usize,
    src: *const u8,
    src_size: usize,
    table: *const u32,
    flags: i32,
) -> usize {
    if dst_size == 0 {
        return 0;
    }
    if src_size < 10 {
        return CORRUPTION;
    }
    if descriptor(table).log as u32 != FAST_LOG {
        return 0;
    }
    let (starts, lengths) = split_streams(src, src_size);
    if lengths.iter().any(|&length| length < 8) {
        return 0;
    }
    if lengths[3] > src_size {
        return CORRUPTION;
    }

    let iend = starts.map(|offset| src.add(offset));
    let ip: [*const u8; 4] = std::array::from_fn(|i| iend[i].add(lengths[i] - 8));
    let last = ip.map(|p| p.add(7).read());
    if last.contains(&0) {
        return CORRUPTION;
    }
    let segment = dst_size.div_ceil(4);
    if 3 * segment >= dst_size {
        return 0;
    }

    let mut args = HUF_DecompressFastArgs {
        ip,
        op: std::array::from_fn(|i| dst.add(i * segment)),
        bits: std::array::from_fn(|i| {
            (ip[i].cast::<u64>().read_unaligned() | 1).wrapping_shl(1 + last[i].leading_zeros())
        }),
        dt: table.add(1).cast(),
        ilowest: src,
        oend: dst.add(dst_size),
        iend,
    };

    if flags & DISABLE_ASM != 0 {
        fast_rust_loop::<X2>(&mut args);
    } else if X2 {
        HUF_decompress4X2_usingDTable_internal_fast_asm_loop(&mut args);
    } else {
        HUF_decompress4X1_usingDTable_internal_fast_asm_loop(&mut args);
    }

    for i in 0..4 {
        let end = dst.add(((i + 1) * segment).min(dst_size));
        if args.op[i] > end || args.ip[i] < args.ilowest {
            return CORRUPTION;
        }
        let start = args.iend[i];
        let mut ip = args.ip[i];
        let mut consumed = args.bits[i].trailing_zeros();
        if ip < start {
            let delta = (start as usize) - (ip as usize);
            if delta > 8 {
                return CORRUPTION;
            }
            consumed += (delta * 8) as u32;
            if consumed > 64 {
                return CORRUPTION;
            }
            ip = start;
        }
        let mut stream = BitStream {
            container: ip.cast::<u64>().read_unaligned(),
            consumed,
            ip,
            start,
            limit: start.add(8),
        };
        decode_stream::<X2>(
            args.op[i],
            (end as usize) - (args.op[i] as usize),
            &mut stream,
            args.dt.cast(),
            FAST_LOG,
        );
        if !stream.finished() {
            return CORRUPTION;
        }
    }
    dst_size
}

unsafe fn decompress_using_table<const X2: bool, const FOUR: bool>(
    dst: *mut c_void,
    dst_size: usize,
    src: *const c_void,
    src_size: usize,
    table: *const u32,
    flags: i32,
) -> usize {
    if flags & BMI2 != 0 {
        if FOUR && flags & DISABLE_FAST == 0 {
            let result = decompress_fast::<X2>(
                dst.cast(), dst_size, src.cast(), src_size, table, flags,
            );
            if result != 0 {
                return result;
            }
        }
        decompress_bmi2::<X2, FOUR>(dst.cast(), dst_size, src.cast(), src_size, table)
    } else {
        decompress_body::<X2, FOUR>(dst.cast(), dst_size, src.cast(), src_size, table)
    }
}

unsafe fn decompress_with_header<const X2: bool, const FOUR: bool>(
    table: *mut u32,
    dst: *mut c_void,
    dst_size: usize,
    src: *const c_void,
    src_size: usize,
    workspace: *mut c_void,
    workspace_size: usize,
    flags: i32,
) -> usize {
    let header = if X2 {
        HUF_readDTableX2_wksp(table, src, src_size, workspace, workspace_size, flags)
    } else {
        HUF_readDTableX1_wksp(table, src, src_size, workspace, workspace_size, flags)
    };
    if is_error(header) {
        return header;
    }
    if header >= src_size {
        return SRC_SIZE_WRONG;
    }
    decompress_using_table::<X2, FOUR>(
        dst,
        dst_size,
        src.cast::<u8>().add(header).cast(),
        src_size - header,
        table,
        flags,
    )
}

#[no_mangle]
pub extern "C" fn HUF_selectDecoder(dst_size: usize, src_size: usize) -> u32 {
    const TIMES: [[(u32, u32); 2]; 16] = [
        [(0, 0), (1, 1)],
        [(0, 0), (1, 1)],
        [(150, 216), (381, 119)],
        [(170, 205), (514, 112)],
        [(177, 199), (539, 110)],
        [(197, 194), (644, 107)],
        [(221, 192), (735, 107)],
        [(256, 189), (881, 106)],
        [(359, 188), (1167, 109)],
        [(582, 187), (1570, 114)],
        [(688, 187), (1712, 122)],
        [(825, 186), (1965, 136)],
        [(976, 185), (2131, 150)],
        [(1180, 186), (2070, 175)],
        [(1377, 185), (1731, 202)],
        [(1412, 185), (1695, 202)],
    ];
    let q = if src_size >= dst_size {
        15
    } else {
        src_size.wrapping_mul(16) / dst_size
    };
    let blocks = (dst_size >> 8) as u32;
    let [(setup1, rate1), (setup2, rate2)] = TIMES[q];
    let x1 = setup1.wrapping_add(rate1.wrapping_mul(blocks));
    let x2 = setup2.wrapping_add(rate2.wrapping_mul(blocks));
    u32::from(x2.wrapping_add(x2 >> 5) < x1)
}

#[no_mangle]
pub unsafe extern "C" fn HUF_decompress1X1_DCtx_wksp(
    table: *mut u32,
    dst: *mut c_void,
    dst_size: usize,
    src: *const c_void,
    src_size: usize,
    workspace: *mut c_void,
    workspace_size: usize,
    flags: i32,
) -> usize {
    decompress_with_header::<false, false>(
        table, dst, dst_size, src, src_size, workspace, workspace_size, flags,
    )
}

#[no_mangle]
pub unsafe extern "C" fn HUF_decompress1X2_DCtx_wksp(
    table: *mut u32,
    dst: *mut c_void,
    dst_size: usize,
    src: *const c_void,
    src_size: usize,
    workspace: *mut c_void,
    workspace_size: usize,
    flags: i32,
) -> usize {
    decompress_with_header::<true, false>(
        table, dst, dst_size, src, src_size, workspace, workspace_size, flags,
    )
}

#[no_mangle]
pub unsafe extern "C" fn HUF_decompress1X_DCtx_wksp(
    table: *mut u32,
    dst: *mut c_void,
    dst_size: usize,
    src: *const c_void,
    src_size: usize,
    workspace: *mut c_void,
    workspace_size: usize,
    flags: i32,
) -> usize {
    if dst_size == 0 {
        return DST_TOO_SMALL;
    }
    if src_size > dst_size {
        return CORRUPTION;
    }
    if src_size == dst_size {
        ptr::copy_nonoverlapping(src.cast::<u8>(), dst.cast::<u8>(), dst_size);
        return dst_size;
    }
    if src_size == 1 {
        ptr::write_bytes(dst.cast::<u8>(), src.cast::<u8>().read(), dst_size);
        return dst_size;
    }
    if HUF_selectDecoder(dst_size, src_size) != 0 {
        HUF_decompress1X2_DCtx_wksp(
            table, dst, dst_size, src, src_size, workspace, workspace_size, flags,
        )
    } else {
        HUF_decompress1X1_DCtx_wksp(
            table, dst, dst_size, src, src_size, workspace, workspace_size, flags,
        )
    }
}

#[no_mangle]
pub unsafe extern "C" fn HUF_decompress1X_usingDTable(
    dst: *mut c_void,
    dst_size: usize,
    src: *const c_void,
    src_size: usize,
    table: *const u32,
    flags: i32,
) -> usize {
    if descriptor(table).kind != 0 {
        decompress_using_table::<true, false>(dst, dst_size, src, src_size, table, flags)
    } else {
        decompress_using_table::<false, false>(dst, dst_size, src, src_size, table, flags)
    }
}

#[no_mangle]
pub unsafe extern "C" fn HUF_decompress4X_usingDTable(
    dst: *mut c_void,
    dst_size: usize,
    src: *const c_void,
    src_size: usize,
    table: *const u32,
    flags: i32,
) -> usize {
    if descriptor(table).kind != 0 {
        decompress_using_table::<true, true>(dst, dst_size, src, src_size, table, flags)
    } else {
        decompress_using_table::<false, true>(dst, dst_size, src, src_size, table, flags)
    }
}

#[no_mangle]
pub unsafe extern "C" fn HUF_decompress4X_hufOnly_wksp(
    table: *mut u32,
    dst: *mut c_void,
    dst_size: usize,
    src: *const c_void,
    src_size: usize,
    workspace: *mut c_void,
    workspace_size: usize,
    flags: i32,
) -> usize {
    if dst_size == 0 {
        return DST_TOO_SMALL;
    }
    if src_size == 0 {
        return CORRUPTION;
    }
    if HUF_selectDecoder(dst_size, src_size) != 0 {
        decompress_with_header::<true, true>(
            table, dst, dst_size, src, src_size, workspace, workspace_size, flags,
        )
    } else {
        decompress_with_header::<false, true>(
            table, dst, dst_size, src, src_size, workspace, workspace_size, flags,
        )
    }
}
