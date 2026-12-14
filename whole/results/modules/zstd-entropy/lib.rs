#![crate_type = "cdylib"]
#![allow(non_snake_case)]

use std::ffi::{c_char, c_int, c_void, CStr};
use std::ptr;

const GENERIC: usize = 1;
const CORRUPTION: usize = 20;
const TABLE_LOG: usize = 44;
const SYMBOL_LARGE: usize = 46;
const SYMBOL_SMALL: usize = 48;
const WORKSPACE: usize = 66;
const DST_SIZE: usize = 70;
const SRC_SIZE: usize = 72;
const MIN_LOG: u32 = 5;
const MAX_LOG: u32 = 12;
const DEFAULT_LOG: u32 = 11;

#[inline]
const fn err(code: usize) -> usize {
    0usize.wrapping_sub(code)
}

#[inline]
const fn is_error(value: usize) -> bool {
    value > err(120)
}

fn error_name(value: usize) -> *const c_char {
    let code = if is_error(value) { err(value) } else { 0 };
    let text: &CStr = match code {
        0 => c"No error detected",
        1 => c"Error (generic)",
        10 => c"Unknown frame descriptor",
        12 => c"Version not supported",
        14 => c"Unsupported frame parameter",
        16 => c"Frame requires too much memory for decoding",
        20 => c"Data corruption detected",
        22 => c"Restored data doesn't match checksum",
        24 => c"Header of Literals' block doesn't respect format specification",
        30 => c"Dictionary is corrupted",
        32 => c"Dictionary mismatch",
        34 => c"Cannot create Dictionary from provided samples",
        40 => c"Unsupported parameter",
        41 => c"Unsupported combination of parameters",
        42 => c"Parameter is out of bound",
        44 => c"tableLog requires too much memory : unsupported",
        46 => c"Unsupported max Symbol Value : too large",
        48 => c"Specified maxSymbolValue is too small",
        49 => c"This mode cannot generate an uncompressed block",
        50 => c"pledged buffer stability condition is not respected",
        60 => c"Operation not authorized at current processing stage",
        62 => c"Context should be init first",
        64 => c"Allocation error : not enough memory",
        66 => c"workSpace buffer is not large enough",
        70 => c"Destination buffer is too small",
        72 => c"Src size is incorrect",
        74 => c"Operation on NULL destination buffer",
        80 => c"Operation made no progress over multiple calls, due to output buffer being full",
        82 => c"Operation made no progress over multiple calls, due to input being empty",
        100 => c"Frame index is too large",
        102 => c"An I/O error occurred when reading/seeking",
        104 => c"Destination buffer is wrong",
        105 => c"Source buffer is wrong",
        106 => c"Block-level external sequence producer returned an error code",
        107 => c"External sequences are not valid",
        _ => c"Unspecified error code",
    };
    text.as_ptr()
}

#[no_mangle]
pub extern "C" fn FSE_versionNumber() -> u32 {
    900
}

#[no_mangle]
pub extern "C" fn FSE_isError(code: usize) -> u32 {
    is_error(code) as u32
}

#[no_mangle]
pub extern "C" fn FSE_getErrorName(code: usize) -> *const c_char {
    error_name(code)
}

#[no_mangle]
pub extern "C" fn HUF_isError(code: usize) -> u32 {
    is_error(code) as u32
}

#[no_mangle]
pub extern "C" fn HUF_getErrorName(code: usize) -> *const c_char {
    error_name(code)
}

#[no_mangle]
pub extern "C" fn HIST_isError(code: usize) -> u32 {
    is_error(code) as u32
}

#[inline(always)]
fn highbit(x: u32) -> u32 {
    31u32.wrapping_sub(x.leading_zeros())
}

#[inline(always)]
unsafe fn load32(p: *const u8) -> u32 {
    u32::from_le(p.cast::<u32>().read_unaligned())
}

#[no_mangle]
pub unsafe extern "C" fn HIST_add(count: *mut u32, src: *const c_void, size: usize) {
    let src = src.cast::<u8>();
    for i in 0..size {
        let p = count.add(*src.add(i) as usize);
        *p = (*p).wrapping_add(1);
    }
}

#[no_mangle]
pub unsafe extern "C" fn HIST_count_simple(
    count: *mut u32,
    max_symbol: *mut u32,
    src: *const c_void,
    size: usize,
) -> u32 {
    let mut max = *max_symbol as usize;
    ptr::write_bytes(count, 0, max + 1);
    if size == 0 {
        *max_symbol = 0;
        return 0;
    }
    HIST_add(count, src, size);
    while max != 0 && *count.add(max) == 0 {
        max -= 1;
    }
    *max_symbol = max as u32;
    let mut largest = 0;
    for s in 0..=max {
        largest = largest.max(*count.add(s));
    }
    largest
}

unsafe fn hist_parallel(
    count: *mut u32,
    max_symbol: *mut u32,
    src: *const u8,
    size: usize,
    check: bool,
    ws: *mut u32,
) -> usize {
    let count_len = *max_symbol as usize + 1;
    if size == 0 {
        ptr::write_bytes(count, 0, count_len);
        *max_symbol = 0;
        return 0;
    }

    ptr::write_bytes(ws, 0, 1024);
    let striped = (size.saturating_sub(4) / 16) * 16;
    let mut i = 0;
    while i < striped {
        for offset in [0, 4, 8, 12] {
            let c = load32(src.add(i + offset));
            for lane in 0..4 {
                let s = ((c >> (lane * 8)) & 255) as usize;
                let p = ws.add(lane * 256 + s);
                *p = (*p).wrapping_add(1);
            }
        }
        i += 16;
    }
    while i < size {
        let p = ws.add(*src.add(i) as usize);
        *p = (*p).wrapping_add(1);
        i += 1;
    }
    let mut largest = 0;
    let mut actual_max = 0;
    for s in 0..256 {
        let n = (*ws.add(s))
            .wrapping_add(*ws.add(256 + s))
            .wrapping_add(*ws.add(512 + s))
            .wrapping_add(*ws.add(768 + s));
        *ws.add(s) = n;
        largest = largest.max(n);
        if n != 0 {
            actual_max = s as u32;
        }
    }
    if check && actual_max > *max_symbol {
        return err(SYMBOL_SMALL);
    }
    *max_symbol = actual_max;
    ptr::copy(ws, count, count_len);
    largest as usize
}

#[no_mangle]
pub unsafe extern "C" fn HIST_countFast_wksp(
    count: *mut u32,
    max_symbol: *mut u32,
    src: *const c_void,
    size: usize,
    workspace: *mut c_void,
    workspace_size: usize,
) -> usize {
    if size < 1500 {
        return HIST_count_simple(count, max_symbol, src, size) as usize;
    }
    if workspace as usize & 3 != 0 {
        return err(GENERIC);
    }
    if workspace_size < 4096 {
        return err(WORKSPACE);
    }
    hist_parallel(count, max_symbol, src.cast(), size, false, workspace.cast())
}

#[no_mangle]
pub unsafe extern "C" fn HIST_count_wksp(
    count: *mut u32,
    max_symbol: *mut u32,
    src: *const c_void,
    size: usize,
    workspace: *mut c_void,
    workspace_size: usize,
) -> usize {
    if workspace as usize & 3 != 0 {
        return err(GENERIC);
    }
    if workspace_size < 4096 {
        return err(WORKSPACE);
    }
    if *max_symbol < 255 {
        return hist_parallel(count, max_symbol, src.cast(), size, true, workspace.cast());
    }
    *max_symbol = 255;
    HIST_countFast_wksp(count, max_symbol, src, size, workspace, workspace_size)
}

#[no_mangle]
pub unsafe extern "C" fn HIST_countFast(
    count: *mut u32,
    max_symbol: *mut u32,
    src: *const c_void,
    size: usize,
) -> usize {
    let mut ws = std::mem::MaybeUninit::<[u32; 1024]>::uninit();
    HIST_countFast_wksp(count, max_symbol, src, size, ws.as_mut_ptr().cast(), 4096)
}

#[no_mangle]
pub unsafe extern "C" fn HIST_count(
    count: *mut u32,
    max_symbol: *mut u32,
    src: *const c_void,
    size: usize,
) -> usize {
    let mut ws = std::mem::MaybeUninit::<[u32; 1024]>::uninit();
    HIST_count_wksp(count, max_symbol, src, size, ws.as_mut_ptr().cast(), 4096)
}

#[no_mangle]
pub extern "C" fn FSE_NCountWriteBound(max_symbol: u32, table_log: u32) -> usize {
    if max_symbol == 0 {
        512
    } else {
        (max_symbol.wrapping_add(1).wrapping_mul(table_log).wrapping_add(6) / 8) as usize + 3
    }
}

#[inline]
fn block_bound(size: usize) -> usize {
    size.wrapping_add(size >> 7).wrapping_add(12)
}

#[no_mangle]
pub extern "C" fn FSE_compressBound(size: usize) -> usize {
    512usize.wrapping_add(block_bound(size))
}

#[no_mangle]
pub unsafe extern "C" fn FSE_writeNCount(
    buffer: *mut c_void,
    capacity: usize,
    norm: *const i16,
    max_symbol: u32,
    log: u32,
) -> usize {
    if log > MAX_LOG {
        return err(TABLE_LOG);
    }
    if log < MIN_LOG {
        return err(GENERIC);
    }
    let dst = buffer.cast::<u8>();
    let mut pos = 0usize;
    let mut stream = log - MIN_LOG;
    let mut bits = 4u32;
    let mut threshold = 1i32 << log;
    let mut remaining = threshold + 1;
    let mut width = log + 1;
    let mut symbol = 0usize;
    let alphabet = max_symbol as usize + 1;
    let mut previous_zero = false;
    let safe = capacity >= FSE_NCountWriteBound(max_symbol, log);

    macro_rules! write_word {
        () => {{
            if !safe && capacity.saturating_sub(pos) < 2 {
                return err(DST_SIZE);
            }
            dst.add(pos).cast::<u16>().write_unaligned((stream as u16).to_le());
        }};
    }

    while symbol < alphabet && remaining > 1 {
        if previous_zero {
            let mut start = symbol;
            while symbol < alphabet && *norm.add(symbol) == 0 {
                symbol += 1;
            }
            if symbol == alphabet {
                break;
            }
            while symbol - start >= 24 {
                start += 24;
                stream = stream.wrapping_add(0xffffu32 << bits);
                write_word!();
                pos += 2;
                stream >>= 16;
            }
            while symbol - start >= 3 {
                start += 3;
                stream = stream.wrapping_add(3 << bits);
                bits += 2;
            }
            stream = stream.wrapping_add(((symbol - start) as u32) << bits);
            bits += 2;
            if bits > 16 {
                write_word!();
                pos += 2;
                stream >>= 16;
                bits -= 16;
            }
        }

        let mut count = *norm.add(symbol) as i32;
        symbol += 1;
        let max = 2 * threshold - 1 - remaining;
        remaining -= count.abs();
        count += 1;
        if count >= threshold {
            count += max;
        }
        stream = stream.wrapping_add((count as u32) << bits);
        bits += width - (count < max) as u32;
        previous_zero = count == 1;
        if remaining < 1 {
            return err(GENERIC);
        }
        while remaining < threshold {
            width -= 1;
            threshold >>= 1;
        }
        if bits > 16 {
            write_word!();
            pos += 2;
            stream >>= 16;
            bits -= 16;
        }
    }
    if remaining != 1 {
        return err(GENERIC);
    }
    write_word!();
    pos + ((bits + 7) >> 3) as usize
}

#[inline(always)]
unsafe fn ncount_reload(src: *const u8, len: usize, pos: &mut usize, bits: &mut i32) -> u32 {
    let advance = (*bits >> 3) as usize;
    if *pos <= len - 7 || advance <= len - 4 - *pos {
        *pos += advance;
        *bits &= 7;
    } else {
        *bits -= (8 * (len - 4 - *pos)) as i32;
        *bits &= 31;
        *pos = len - 4;
    }
    load32(src.add(*pos)) >> *bits
}

#[inline(always)]
unsafe fn read_ncount_body(
    norm: *mut i16,
    max_symbol: *mut u32,
    log_out: *mut u32,
    src: *const u8,
    size: usize,
) -> usize {
    if size < 8 {
        let mut padded = [0u8; 8];
        if size != 0 {
            ptr::copy_nonoverlapping(src, padded.as_mut_ptr(), size);
        }
        let n = FSE_readNCount(norm, max_symbol, log_out, padded.as_ptr().cast(), 8);
        return if !is_error(n) && n > size { err(CORRUPTION) } else { n };
    }

    let alphabet = *max_symbol as usize + 1;
    ptr::write_bytes(norm, 0, alphabet);
    let mut stream = load32(src);
    let log = (stream & 15) + MIN_LOG;
    if log > 15 {
        return err(TABLE_LOG);
    }
    *log_out = log;
    stream >>= 4;
    let mut bits = 4i32;
    let mut width = log as i32 + 1;
    let mut threshold = 1i32 << log;
    let mut remaining = threshold + 1;
    let mut pos = 0usize;
    let mut symbol = 0usize;
    let mut previous_zero = false;

    loop {
        if previous_zero {
            let mut repeats = ((!stream | 0x8000_0000).trailing_zeros() >> 1) as i32;
            while repeats >= 12 {
                symbol += 36;
                if pos <= size - 7 {
                    pos += 3;
                } else {
                    bits = (bits + 8 * (pos - (size - 7)) as i32) & 31;
                    pos = size - 4;
                }
                stream = load32(src.add(pos)) >> bits;
                repeats = ((!stream | 0x8000_0000).trailing_zeros() >> 1) as i32;
            }
            symbol += (3 * repeats) as usize;
            stream >>= 2 * repeats;
            bits += 2 * repeats;
            symbol += (stream & 3) as usize;
            bits += 2;
            if symbol >= alphabet {
                break;
            }
            stream = ncount_reload(src, size, &mut pos, &mut bits);
        }

        let max = 2 * threshold - 1 - remaining;
        let short = (stream & (threshold - 1) as u32) as i32;
        let mut count;
        if (short as u32) < max as u32 {
            count = short;
            bits += width - 1;
        } else {
            count = (stream & (2 * threshold - 1) as u32) as i32;
            if count >= threshold {
                count -= max;
            }
            bits += width;
        }
        count -= 1;
        remaining -= count.abs();
        *norm.add(symbol) = count as i16;
        symbol += 1;
        previous_zero = count == 0;
        if remaining < threshold {
            if remaining <= 1 {
                break;
            }
            width = (highbit(remaining as u32) + 1) as i32;
            threshold = 1 << (width - 1);
        }
        if symbol >= alphabet {
            break;
        }
        stream = ncount_reload(src, size, &mut pos, &mut bits);
    }

    if remaining != 1 {
        return err(CORRUPTION);
    }
    if symbol > alphabet {
        return err(SYMBOL_SMALL);
    }
    if bits > 32 || *norm.add(symbol - 1) == ((1u32 << log) as i16) {
        return err(CORRUPTION);
    }
    *max_symbol = (symbol - 1) as u32;
    pos + ((bits + 7) >> 3) as usize
}

#[target_feature(enable = "lzcnt,bmi1,bmi2")]
unsafe fn read_ncount_native(
    norm: *mut i16,
    max_symbol: *mut u32,
    log: *mut u32,
    src: *const u8,
    size: usize,
) -> usize {
    read_ncount_body(norm, max_symbol, log, src, size)
}

#[no_mangle]
pub unsafe extern "C" fn FSE_readNCount(
    norm: *mut i16,
    max_symbol: *mut u32,
    log: *mut u32,
    src: *const c_void,
    size: usize,
) -> usize {
    read_ncount_body(norm, max_symbol, log, src.cast(), size)
}

#[no_mangle]
pub unsafe extern "C" fn FSE_readNCount_bmi2(
    norm: *mut i16,
    max_symbol: *mut u32,
    log: *mut u32,
    src: *const c_void,
    size: usize,
    bmi2: c_int,
) -> usize {
    if bmi2 != 0 {
        read_ncount_native(norm, max_symbol, log, src.cast(), size)
    } else {
        FSE_readNCount(norm, max_symbol, log, src, size)
    }
}

#[inline]
fn min_table_log(size: usize, max_symbol: u32) -> u32 {
    highbit(size as u32)
        .wrapping_add(1)
        .min(highbit(max_symbol).wrapping_add(2))
}

#[no_mangle]
pub extern "C" fn FSE_optimalTableLog_internal(
    max_log: u32,
    src_size: usize,
    max_symbol: u32,
    minus: u32,
) -> u32 {
    let source_log = highbit(src_size.wrapping_sub(1) as u32).wrapping_sub(minus);
    let log = if max_log == 0 { DEFAULT_LOG } else { max_log };
    log.min(source_log)
        .max(min_table_log(src_size, max_symbol))
        .clamp(MIN_LOG, MAX_LOG)
}

#[no_mangle]
pub extern "C" fn FSE_optimalTableLog(max_log: u32, src_size: usize, max_symbol: u32) -> u32 {
    FSE_optimalTableLog_internal(max_log, src_size, max_symbol, 2)
}

unsafe fn normalize_m2(
    norm: *mut i16,
    log: u32,
    counts: *const u32,
    mut total: usize,
    max_symbol: usize,
    low_prob: i16,
) -> usize {
    let low_threshold = (total >> log) as u32;
    let mut low_one = (total.wrapping_mul(3) >> (log + 1)) as u32;
    let mut distributed = 0u32;
    for s in 0..=max_symbol {
        let n = *counts.add(s);
        let value = if n == 0 {
            0
        } else if n <= low_threshold {
            low_prob
        } else if n <= low_one {
            1
        } else {
            -2
        };
        *norm.add(s) = value;
        if value == low_prob || value == 1 {
            distributed += 1;
            total = total.wrapping_sub(n as usize);
        }
    }

    let target = 1u32 << log;
    let mut left = target.wrapping_sub(distributed);
    if left == 0 {
        return 0;
    }
    if total / left as usize > low_one as usize {
        low_one = (total.wrapping_mul(3) / (left.wrapping_mul(2) as usize)) as u32;
        for s in 0..=max_symbol {
            let n = *counts.add(s);
            if *norm.add(s) == -2 && n <= low_one {
                *norm.add(s) = 1;
                distributed += 1;
                total = total.wrapping_sub(n as usize);
            }
        }
        left = target.wrapping_sub(distributed);
    }

    if distributed as usize == max_symbol + 1 {
        let mut max_count = 0;
        let mut max_index = 0;
        for s in 0..=max_symbol {
            if *counts.add(s) > max_count {
                max_count = *counts.add(s);
                max_index = s;
            }
        }
        let p = norm.add(max_index);
        *p = (*p).wrapping_add(left as i16);
        return 0;
    }
    if total == 0 {
        let mut s = 0;
        while left != 0 {
            let p = norm.add(s);
            if *p > 0 {
                left -= 1;
                *p = (*p).wrapping_add(1);
            }
            s = if s == max_symbol { 0 } else { s + 1 };
        }
        return 0;
    }

    let shift = 62 - log;
    let mid = (1u64 << (shift - 1)) - 1;
    let divisor = total as u32 as u64;
    if divisor == 0 {
        return err(GENERIC);
    }
    let step = ((1u64 << shift).wrapping_mul(left as u64).wrapping_add(mid)) / divisor;
    let mut accum = mid;
    for s in 0..=max_symbol {
        if *norm.add(s) == -2 {
            let end = accum.wrapping_add((*counts.add(s) as u64).wrapping_mul(step));
            let weight = ((end >> shift) as u32).wrapping_sub((accum >> shift) as u32);
            if weight == 0 {
                return err(GENERIC);
            }
            *norm.add(s) = weight as i16;
            accum = end;
        }
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn FSE_normalizeCount(
    norm: *mut i16,
    mut log: u32,
    counts: *const u32,
    total: usize,
    max_symbol: u32,
    use_low_prob: u32,
) -> usize {
    const ROUND: [u32; 8] = [0, 473195, 504333, 520860, 550000, 700000, 750000, 830000];

    if log == 0 {
        log = DEFAULT_LOG;
    }
    if log < MIN_LOG {
        return err(GENERIC);
    }
    if log > MAX_LOG {
        return err(TABLE_LOG);
    }
    if log < min_table_log(total, max_symbol) || total as u32 == 0 {
        return err(GENERIC);
    }

    let low_prob = if use_low_prob != 0 { -1 } else { 1 };
    let scale = 62 - log;
    let step = (1u64 << 62) / total as u32 as u64;
    let vstep = 1u64 << (scale - 20);
    let mut left = 1i32 << log;
    let mut largest = 0;
    let mut largest_p = 0i16;
    let low_threshold = (total >> log) as u32;
    let max_symbol = max_symbol as usize;
    for s in 0..=max_symbol {
        let n = *counts.add(s);
        if n as usize == total {
            return 0;
        }
        let p = if n == 0 {
            0
        } else if n <= low_threshold {
            left -= 1;
            low_prob
        } else {
            let scaled = (n as u64).wrapping_mul(step);
            let mut p = (scaled >> scale) as i16;
            if (0..8).contains(&p) {
                let rest = scaled - ((p as u64) << scale);
                p += (rest > vstep * ROUND[p as usize] as u64) as i16;
            }
            if p > largest_p {
                largest_p = p;
                largest = s;
            }
            left -= p as i32;
            p
        };
        *norm.add(s) = p;
    }

    if -left >= (*norm.add(largest) as i32 >> 1) {
        let result = normalize_m2(norm, log, counts, total, max_symbol, low_prob);
        if is_error(result) {
            return result;
        }
    } else {
        let p = norm.add(largest);
        *p = (*p).wrapping_add(left as i16);
    }
    log as usize
}

#[repr(C)]
#[derive(Clone, Copy)]
struct SymbolTransform {
    delta_find: i32,
    delta_bits: u32,
}

#[repr(C)]
struct DecodeHeader {
    log: u16,
    fast: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct DecodeEntry {
    new_state: u16,
    symbol: u8,
    bits: u8,
}

#[inline(always)]
fn table_step(size: usize) -> usize {
    (size >> 1) + (size >> 3) + 3
}

#[inline(always)]
unsafe fn spread_symbols(
    dst: *mut u8,
    stride: usize,
    spread: *mut u8,
    norm: *const i16,
    alphabet: usize,
    size: usize,
    high: usize,
) -> usize {
    let mask = size - 1;
    let step = table_step(size);
    let mut position = 0;
    if high == mask {
        let mut pos = 0;
        for s in 0..alphabet {
            let n = *norm.add(s) as usize;
            let repeated = (s as u64).wrapping_mul(0x0101_0101_0101_0101);
            spread.add(pos).cast::<u64>().write_unaligned(repeated.to_le());
            let mut i = 8;
            while i < n {
                spread.add(pos + i).cast::<u64>().write_unaligned(repeated.to_le());
                i += 8;
            }
            pos += n;
        }

        let mut i = 0;
        while i < size {
            *dst.add(position * stride) = *spread.add(i);
            let second = (position + step) & mask;
            *dst.add(second * stride) = *spread.add(i + 1);
            position = (position + 2 * step) & mask;
            i += 2;
        }
    } else {
        for s in 0..alphabet {
            let n = *norm.add(s);
            for _ in 0..n {
                *dst.add(position * stride) = s as u8;
                position = (position + step) & mask;
                while position > high {
                    position = (position + step) & mask;
                }
            }
        }
    }
    position
}

#[no_mangle]
pub unsafe extern "C" fn FSE_buildCTable_wksp(
    ct: *mut u32,
    norm: *const i16,
    max_symbol: u32,
    log: u32,
    workspace: *mut c_void,
    workspace_size: usize,
) -> usize {
    if log >= 32 {
        return err(TABLE_LOG);
    }
    let size = 1usize << log;
    let alphabet = max_symbol as usize + 1;
    let needed = 4 * ((alphabet + 1 + size) / 2 + 2);
    if workspace_size < needed {
        return err(TABLE_LOG);
    }

    let hdr = ct.cast::<u16>();
    *hdr = log as u16;
    *hdr.add(1) = max_symbol as u16;
    let states = hdr.add(2);
    let transforms = ct.add(1 + if log == 0 { 1 } else { size >> 1 }).cast::<SymbolTransform>();
    let cumulative = workspace.cast::<u16>();
    let symbols = cumulative.add(alphabet + 1).cast::<u8>();
    let mut high = size - 1;
    *cumulative = 0;
    for s in 0..alphabet {
        let n = *norm.add(s);
        let weight = if n == -1 {
            *symbols.add(high) = s as u8;
            high = high.wrapping_sub(1);
            1
        } else {
            n as u16
        };
        *cumulative.add(s + 1) = (*cumulative.add(s)).wrapping_add(weight);
    }
    *cumulative.add(alphabet) = (size + 1) as u16;
    spread_symbols(symbols, 1, symbols.add(size), norm, alphabet, size, high);

    for i in 0..size {
        let s = *symbols.add(i) as usize;
        let index = cumulative.add(s);
        *states.add(*index as usize) = (size + i) as u16;
        *index = (*index).wrapping_add(1);
    }
    let mut total = 0i32;
    for s in 0..alphabet {
        let n = *norm.add(s) as i32;
        let t = transforms.add(s);
        match n {
            0 => {
                ptr::addr_of_mut!((*t).delta_bits).write(((log + 1) << 16).wrapping_sub(size as u32));
            }
            -1 | 1 => {
                t.write(SymbolTransform {
                    delta_find: total - 1,
                    delta_bits: (log << 16).wrapping_sub(size as u32),
                });
                total += 1;
            }
            _ => {
                let bits = log.wrapping_sub(highbit((n as u32).wrapping_sub(1)));
                t.write(SymbolTransform {
                    delta_find: total.wrapping_sub(n),
                    delta_bits: (bits << 16).wrapping_sub((n as u32).wrapping_shl(bits)),
                });
                total = total.wrapping_add(n);
            }
        }
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn FSE_buildCTable_rle(ct: *mut u32, symbol: u8) -> usize {
    *ct.cast::<u16>() = 0;
    *ct.cast::<u16>().add(1) = symbol as u16;
    *ct.add(1) = 0;
    ct.add(2).cast::<SymbolTransform>().add(symbol as usize).write(SymbolTransform {
        delta_find: 0,
        delta_bits: 0,
    });
    0
}

#[inline(always)]
unsafe fn build_dtable(
    dt: *mut u32,
    norm: *const i16,
    max_symbol: u32,
    log: u32,
    workspace: *mut c_void,
    workspace_size: usize,
) -> usize {
    let alphabet = max_symbol as usize + 1;
    if log >= 63 || 2 * alphabet + (1usize << log) + 8 > workspace_size || max_symbol > 255 {
        return err(SYMBOL_LARGE);
    }
    if log > MAX_LOG {
        return err(TABLE_LOG);
    }

    let size = 1usize << log;
    let entries = dt.add(1).cast::<DecodeEntry>();
    let symbols = entries.cast::<u8>().add(2);
    let next = workspace.cast::<u16>();
    let spread = next.add(alphabet).cast::<u8>();
    let mut high = size - 1;
    let mut fast = 1;
    let large = (1u32.wrapping_shl(log.wrapping_sub(1))) as i16;
    for s in 0..alphabet {
        let n = *norm.add(s);
        if n == -1 {
            *symbols.add(4 * high) = s as u8;
            high = high.wrapping_sub(1);
            *next.add(s) = 1;
        } else {
            if n >= large {
                fast = 0;
            }
            *next.add(s) = n as u16;
        }
    }
    dt.cast::<DecodeHeader>().write(DecodeHeader { log: log as u16, fast });

    if spread_symbols(symbols, 4, spread, norm, alphabet, size, high) != 0 && high != size - 1 {
        return err(GENERIC);
    }
    for i in 0..size {
        let entry = entries.add(i);
        let s = ptr::addr_of!((*entry).symbol).read() as usize;
        let p = next.add(s);
        let state = *p as u32;
        *p = (*p).wrapping_add(1);
        let bits = log.wrapping_sub(highbit(state)) as u8;
        ptr::addr_of_mut!((*entry).bits).write(bits);
        ptr::addr_of_mut!((*entry).new_state)
            .write(state.wrapping_shl(bits as u32).wrapping_sub(size as u32) as u16);
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn FSE_buildDTable_wksp(
    dt: *mut u32,
    norm: *const i16,
    max_symbol: u32,
    log: u32,
    workspace: *mut c_void,
    workspace_size: usize,
) -> usize {
    build_dtable(dt, norm, max_symbol, log, workspace, workspace_size)
}

struct BitWriter {
    container: u64,
    bits: u32,
    dst: *mut u8,
    pos: usize,
    end: usize,
}

impl BitWriter {
    #[inline(always)]
    fn add(&mut self, value: u32, bits: u32) {
        let mask = (1u64 << bits) - 1;
        self.container |= (value as u64 & mask) << self.bits;
        self.bits += bits;
    }

    #[inline(always)]
    unsafe fn flush<const FAST: bool>(&mut self) {
        self.dst.add(self.pos).cast::<u64>().write_unaligned(self.container.to_le());
        let bytes = self.bits >> 3;
        self.pos += bytes as usize;
        if !FAST {
            self.pos = self.pos.min(self.end);
        }
        self.bits &= 7;
        self.container >>= bytes * 8;
    }
}

struct CTable {
    log: u32,
    states: *const u16,
    transforms: *const SymbolTransform,
}

impl CTable {
    #[inline(always)]
    unsafe fn new(ct: *const u32) -> Self {
        let log = *ct.cast::<u16>() as u32;
        Self {
            log,
            states: ct.cast::<u16>().add(2),
            transforms: ct.add(1 + if log == 0 { 1 } else { 1usize << (log - 1) }).cast(),
        }
    }

    #[inline(always)]
    unsafe fn init(&self, symbol: u8) -> u32 {
        let t = *self.transforms.add(symbol as usize);
        let bits = t.delta_bits.wrapping_add(1 << 15) >> 16;
        let value = (bits << 16).wrapping_sub(t.delta_bits);
        let index = (value >> bits) as isize + t.delta_find as isize;
        *self.states.offset(index) as u32
    }

    #[inline(always)]
    unsafe fn encode(&self, writer: &mut BitWriter, state: &mut u32, symbol: u8) {
        let t = *self.transforms.add(symbol as usize);
        let bits = state.wrapping_add(t.delta_bits) >> 16;
        writer.add(*state, bits);
        let index = (*state >> bits) as isize + t.delta_find as isize;
        *state = *self.states.offset(index) as u32;
    }
}

unsafe fn compress_table<const FAST: bool>(
    dst: *mut u8,
    capacity: usize,
    src: *const u8,
    size: usize,
    ct: *const u32,
) -> usize {
    if size <= 2 || capacity <= 8 {
        return 0;
    }

    let mut w = BitWriter { container: 0, bits: 0, dst, pos: 0, end: capacity - 8 };
    let table = CTable::new(ct);
    let mut i = size;
    let mut a;
    let mut b;
    macro_rules! pop {
        () => {{
            i -= 1;
            *src.add(i)
        }};
    }

    if size & 1 != 0 {
        a = table.init(pop!());
        b = table.init(pop!());
        table.encode(&mut w, &mut a, pop!());
        w.flush::<FAST>();
    } else {
        b = table.init(pop!());
        a = table.init(pop!());
    }
    if (size - 2) & 2 != 0 {
        table.encode(&mut w, &mut b, pop!());
        table.encode(&mut w, &mut a, pop!());
        w.flush::<FAST>();
    }
    while i != 0 {
        table.encode(&mut w, &mut b, pop!());
        table.encode(&mut w, &mut a, pop!());
        table.encode(&mut w, &mut b, pop!());
        table.encode(&mut w, &mut a, pop!());
        w.flush::<FAST>();
    }
    w.add(b, table.log);
    w.flush::<false>();
    w.add(a, table.log);
    w.flush::<false>();
    w.add(1, 1);
    w.flush::<false>();
    if w.pos >= w.end { 0 } else { w.pos + (w.bits != 0) as usize }
}

#[no_mangle]
pub unsafe extern "C" fn FSE_compress_usingCTable(
    dst: *mut c_void,
    capacity: usize,
    src: *const c_void,
    size: usize,
    ct: *const u32,
) -> usize {
    if capacity >= block_bound(size) {
        compress_table::<true>(dst.cast(), capacity, src.cast(), size, ct)
    } else {
        compress_table::<false>(dst.cast(), capacity, src.cast(), size, ct)
    }
}

#[derive(PartialEq, Eq)]
enum Reload {
    Unfinished,
    EndOfBuffer,
    Completed,
    Overflow,
}

struct BitReader {
    container: u64,
    consumed: u32,
    src: *const u8,
    pos: usize,
}

impl BitReader {
    #[inline(always)]
    unsafe fn new(src: *const u8, len: usize) -> Result<Self, usize> {
        if len == 0 {
            return Err(err(SRC_SIZE));
        }
        let last = *src.add(len - 1);
        if last == 0 {
            return Err(err(if len >= 8 { GENERIC } else { CORRUPTION }));
        }
        let pos = len.saturating_sub(8);
        let mut consumed = 8 - highbit(last as u32);
        let container = if len >= 8 {
            u64::from_le(src.add(pos).cast::<u64>().read_unaligned())
        } else {
            let mut value = 0;
            for i in 0..len {
                value |= (*src.add(i) as u64) << (8 * i);
            }
            consumed += ((8 - len) * 8) as u32;
            value
        };
        Ok(Self { container, consumed, src, pos })
    }

    #[inline(always)]
    fn read<const FAST: bool>(&mut self, bits: u32) -> usize {
        let value = if FAST {
            self.container.wrapping_shl(self.consumed).wrapping_shr(64u32.wrapping_sub(bits))
        } else {
            self.container.wrapping_shr(64u32.wrapping_sub(self.consumed).wrapping_sub(bits))
                & ((1u64 << bits) - 1)
        };
        self.consumed += bits;
        value as usize
    }

    #[inline(always)]
    unsafe fn reload(&mut self) -> Reload {
        if self.consumed > 64 {
            return Reload::Overflow;
        }
        if self.pos >= 8 {
            self.pos -= (self.consumed >> 3) as usize;
            self.consumed &= 7;
            self.container = u64::from_le(self.src.add(self.pos).cast::<u64>().read_unaligned());
            return Reload::Unfinished;
        }
        if self.pos == 0 {
            return if self.consumed < 64 { Reload::EndOfBuffer } else { Reload::Completed };
        }
        let mut bytes = (self.consumed >> 3) as usize;
        let status = if bytes > self.pos {
            bytes = self.pos;
            Reload::EndOfBuffer
        } else {
            Reload::Unfinished
        };
        self.pos -= bytes;
        self.consumed -= (8 * bytes) as u32;
        self.container = u64::from_le(self.src.add(self.pos).cast::<u64>().read_unaligned());
        status
    }
}

#[inline(always)]
unsafe fn decode_symbol<const FAST: bool>(
    state: &mut usize,
    table: *const DecodeEntry,
    reader: &mut BitReader,
) -> u8 {
    let entry = *table.add(*state);
    *state = entry.new_state as usize + reader.read::<FAST>(entry.bits as u32);
    entry.symbol
}

#[inline(always)]
unsafe fn decompress_table<const FAST: bool>(
    dst: *mut u8,
    capacity: usize,
    src: *const u8,
    size: usize,
    dt: *const u32,
) -> usize {
    let mut reader = match BitReader::new(src, size) {
        Ok(reader) => reader,
        Err(error) => return error,
    };
    let log = (*dt.cast::<DecodeHeader>()).log as u32;
    let table = dt.add(1).cast::<DecodeEntry>();
    let mut a = reader.read::<false>(log);
    reader.reload();
    let mut b = reader.read::<false>(log);
    reader.reload();
    if reader.reload() == Reload::Overflow {
        return err(CORRUPTION);
    }

    let mut pos = 0;
    while reader.reload() == Reload::Unfinished && capacity - pos >= 4 {
        *dst.add(pos) = decode_symbol::<FAST>(&mut a, table, &mut reader);
        *dst.add(pos + 1) = decode_symbol::<FAST>(&mut b, table, &mut reader);
        *dst.add(pos + 2) = decode_symbol::<FAST>(&mut a, table, &mut reader);
        *dst.add(pos + 3) = decode_symbol::<FAST>(&mut b, table, &mut reader);
        pos += 4;
    }
    loop {
        if capacity - pos < 2 {
            return err(DST_SIZE);
        }
        *dst.add(pos) = decode_symbol::<FAST>(&mut a, table, &mut reader);
        pos += 1;
        if reader.reload() == Reload::Overflow {
            *dst.add(pos) = decode_symbol::<FAST>(&mut b, table, &mut reader);
            return pos + 1;
        }

        if capacity - pos < 2 {
            return err(DST_SIZE);
        }
        *dst.add(pos) = decode_symbol::<FAST>(&mut b, table, &mut reader);
        pos += 1;
        if reader.reload() == Reload::Overflow {
            *dst.add(pos) = decode_symbol::<FAST>(&mut a, table, &mut reader);
            return pos + 1;
        }
    }
}

#[inline(always)]
fn decompress_workspace_size(log: u32, max_symbol: u32) -> usize {
    let size = 1usize << log;
    let build_bytes = 2 * (max_symbol as usize + 1) + size + 8;
    (1 + size + 1 + (build_bytes + 3) / 4 + 128 + 1) * 4
}

#[inline(always)]
unsafe fn decompress_body(
    dst: *mut u8,
    capacity: usize,
    src: *const u8,
    size: usize,
    max_log: u32,
    workspace: *mut c_void,
    workspace_size: usize,
) -> usize {
    if workspace_size < 512 {
        return err(GENERIC);
    }
    let ws = workspace.cast::<u8>();
    let norm = ws.cast::<i16>();
    let mut max_symbol = 255;
    let mut log = 0;
    let header = read_ncount_body(norm, &mut max_symbol, &mut log, src, size);
    if is_error(header) {
        return header;
    }
    if log > max_log {
        return err(TABLE_LOG);
    }
    if workspace_size < decompress_workspace_size(log, max_symbol) {
        return err(TABLE_LOG);
    }
    if header > size {
        return err(CORRUPTION);
    }
    let dt = ws.add(512).cast::<u32>();
    let offset = 512 + 4 * (1 + (1usize << log));
    let result = build_dtable(
        dt, norm, max_symbol, log, ws.add(offset).cast(), workspace_size - offset,
    );
    if is_error(result) {
        return result;
    }
    let payload = src.add(header);
    if (*dt.cast::<DecodeHeader>()).fast != 0 {
        decompress_table::<true>(dst, capacity, payload, size - header, dt)
    } else {
        decompress_table::<false>(dst, capacity, payload, size - header, dt)
    }
}

#[target_feature(enable = "lzcnt,bmi1,bmi2")]
unsafe fn decompress_native(
    dst: *mut u8,
    capacity: usize,
    src: *const u8,
    size: usize,
    max_log: u32,
    workspace: *mut c_void,
    workspace_size: usize,
) -> usize {
    decompress_body(dst, capacity, src, size, max_log, workspace, workspace_size)
}

#[no_mangle]
pub unsafe extern "C" fn FSE_decompress_wksp_bmi2(
    dst: *mut c_void,
    capacity: usize,
    src: *const c_void,
    size: usize,
    max_log: u32,
    workspace: *mut c_void,
    workspace_size: usize,
    bmi2: c_int,
) -> usize {
    if bmi2 != 0 {
        decompress_native(dst.cast(), capacity, src.cast(), size, max_log, workspace, workspace_size)
    } else {
        decompress_body(dst.cast(), capacity, src.cast(), size, max_log, workspace, workspace_size)
    }
}

#[inline(always)]
unsafe fn huf_read_stats_body(
    weights: *mut u8,
    weights_capacity: usize,
    ranks: *mut u32,
    symbols_out: *mut u32,
    log_out: *mut u32,
    src: *const u8,
    size: usize,
    workspace: *mut c_void,
    workspace_size: usize,
    max_log: u32,
) -> usize {
    if size == 0 {
        return err(SRC_SIZE);
    }

    let mut input = *src as usize;
    let output;
    if input >= 128 {
        output = input - 127;
        input = (output + 1) / 2;
        if input + 1 > size {
            return err(SRC_SIZE);
        }
        if output >= weights_capacity {
            return err(CORRUPTION);
        }
        let mut i = 0;
        while i < output {
            let packed = *src.add(1 + i / 2);
            *weights.add(i) = packed >> 4;
            *weights.add(i + 1) = packed & 15;
            i += 2;
        }
    } else {
        if input + 1 > size {
            return err(SRC_SIZE);
        }
        if weights_capacity == 0 {
            return err(CORRUPTION);
        }
        output = decompress_body(
            weights, weights_capacity - 1, src.add(1), input, 6, workspace, workspace_size,
        );
        if is_error(output) {
            return output;
        }
    }

    ptr::write_bytes(ranks, 0, max_log as usize + 1);
    let mut weight_total = 0u32;
    for i in 0..output {
        let w = *weights.add(i) as u32;
        if w > max_log {
            return err(CORRUPTION);
        }
        *ranks.add(w as usize) += 1;
        weight_total = weight_total.wrapping_add((1u32 << w) >> 1);
    }
    if weight_total == 0 {
        return err(CORRUPTION);
    }
    let log = highbit(weight_total) + 1;
    if log > max_log {
        return err(CORRUPTION);
    }
    *log_out = log;
    let rest = (1u32 << log) - weight_total;
    if !rest.is_power_of_two() {
        return err(CORRUPTION);
    }
    let last = highbit(rest) + 1;
    *weights.add(output) = last as u8;
    *ranks.add(last as usize) += 1;
    let ones = *ranks.add(1);
    if ones < 2 || ones & 1 != 0 {
        return err(CORRUPTION);
    }
    *symbols_out = (output + 1) as u32;
    input + 1
}

#[target_feature(enable = "lzcnt,bmi1,bmi2")]
unsafe fn huf_read_stats_native(
    weights: *mut u8,
    weights_capacity: usize,
    ranks: *mut u32,
    symbols_out: *mut u32,
    log_out: *mut u32,
    src: *const u8,
    size: usize,
    workspace: *mut c_void,
    workspace_size: usize,
    max_log: u32,
) -> usize {
    huf_read_stats_body(
        weights, weights_capacity, ranks, symbols_out, log_out, src, size,
        workspace, workspace_size, max_log,
    )
}

#[no_mangle]
pub unsafe extern "C" fn HUF_readStats_wksp(
    weights: *mut u8,
    weights_capacity: usize,
    ranks: *mut u32,
    symbols_out: *mut u32,
    log_out: *mut u32,
    src: *const c_void,
    size: usize,
    workspace: *mut c_void,
    workspace_size: usize,
    flags: c_int,
) -> usize {
    let max_log = if flags & (1 << 6) != 0 { 12 } else { 11 };
    if flags & 1 != 0 {
        huf_read_stats_native(
            weights, weights_capacity, ranks, symbols_out, log_out, src.cast(), size,
            workspace, workspace_size, max_log,
        )
    } else {
        huf_read_stats_body(
            weights, weights_capacity, ranks, symbols_out, log_out, src.cast(), size,
            workspace, workspace_size, max_log,
        )
    }
}

#[no_mangle]
pub unsafe extern "C" fn HUF_readStats(
    weights: *mut u8,
    weights_capacity: usize,
    ranks: *mut u32,
    symbols_out: *mut u32,
    log_out: *mut u32,
    src: *const c_void,
    size: usize,
) -> usize {
    let mut workspace = std::mem::MaybeUninit::<[u32; 219]>::uninit();
    HUF_readStats_wksp(
        weights, weights_capacity, ranks, symbols_out, log_out, src, size,
        workspace.as_mut_ptr().cast(), 219 * 4, 0,
    )
}
