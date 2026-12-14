/*
 * Copyright (c) 2014-2021 Steven G. Johnson, Jiahao Chen, Peter Colberg,
 * Tony Kelman, Scott P. Jones, and other contributors.
 * Copyright (c) 2009 Public Software Group e. V., Berlin, Germany
 *
 * Permission is hereby granted, free of charge, to any person obtaining a
 * copy of this software and associated documentation files (the "Software"),
 * to deal in the Software without restriction, including without limitation
 * the rights to use, copy, modify, merge, publish, distribute, sublicense,
 * and/or sell copies of the Software, and to permit persons to whom the
 * Software is furnished to do so, subject to the following conditions:
 *
 * The above copyright notice and this permission notice shall be included in
 * all copies or substantial portions of the Software.
 *
 * THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
 * IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
 * FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL
 * THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
 * LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
 * FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
 * DEALINGS IN THE SOFTWARE.
 *
 * The generated tables contain derived data from the Unicode data files:
 * https://www.unicode.org/Public/UNIDATA/
 */

#![allow(non_upper_case_globals)]

use std::ffi::{c_char, c_int, c_uint, c_void};
use std::mem::size_of;
use std::ptr;

// The generated file also defines RawProperty with the upstream C layout.
include!("tables.rs");

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn realloc(allocation: *mut c_void, size: usize) -> *mut c_void;
    fn free(allocation: *mut c_void);
}

pub type Utf8procCustomFunc = Option<unsafe extern "C" fn(i32, *mut c_void) -> i32>;

pub const UTF8PROC_NULLTERM: c_uint = 1 << 0;
pub const UTF8PROC_STABLE: c_uint = 1 << 1;
pub const UTF8PROC_COMPAT: c_uint = 1 << 2;
pub const UTF8PROC_COMPOSE: c_uint = 1 << 3;
pub const UTF8PROC_DECOMPOSE: c_uint = 1 << 4;
pub const UTF8PROC_IGNORE: c_uint = 1 << 5;
pub const UTF8PROC_REJECTNA: c_uint = 1 << 6;
pub const UTF8PROC_NLF2LS: c_uint = 1 << 7;
pub const UTF8PROC_NLF2PS: c_uint = 1 << 8;
pub const UTF8PROC_NLF2LF: c_uint = UTF8PROC_NLF2LS | UTF8PROC_NLF2PS;
pub const UTF8PROC_STRIPCC: c_uint = 1 << 9;
pub const UTF8PROC_CASEFOLD: c_uint = 1 << 10;
pub const UTF8PROC_CHARBOUND: c_uint = 1 << 11;
pub const UTF8PROC_LUMP: c_uint = 1 << 12;
pub const UTF8PROC_STRIPMARK: c_uint = 1 << 13;
pub const UTF8PROC_STRIPNA: c_uint = 1 << 14;

pub const UTF8PROC_ERROR_NOMEM: isize = -1;
pub const UTF8PROC_ERROR_OVERFLOW: isize = -2;
pub const UTF8PROC_ERROR_INVALIDUTF8: isize = -3;
pub const UTF8PROC_ERROR_NOTASSIGNED: isize = -4;
pub const UTF8PROC_ERROR_INVALIDOPTS: isize = -5;

const NORMALIZE: c_uint = UTF8PROC_COMPOSE | UTF8PROC_DECOMPOSE;
const BREAK_SENTINEL: i32 = -1;
const CODEPOINT_LIMIT: i32 = 0x110000;

const S_BASE: i32 = 0xac00;
const L_BASE: i32 = 0x1100;
const V_BASE: i32 = 0x1161;
const T_BASE: i32 = 0x11a7;
const L_COUNT: i32 = 19;
const V_COUNT: i32 = 21;
const T_COUNT: i32 = 28;
const N_COUNT: i32 = V_COUNT * T_COUNT;
const S_COUNT: i32 = L_COUNT * N_COUNT;

const fn make_utf8class() -> [i8; 256] {
    let mut table = [0; 256];
    let mut i = 0;
    while i < table.len() {
        table[i] = match i {
            0x00..=0x7f => 1,
            0xc0..=0xdf => 2,
            0xe0..=0xef => 3,
            0xf0..=0xf7 => 4,
            _ => 0,
        };
        i += 1;
    }
    table
}

#[no_mangle]
pub static utf8proc_utf8class: [i8; 256] = make_utf8class();

#[no_mangle]
pub extern "C" fn utf8proc_version() -> *const c_char {
    c"2.12.0".as_ptr()
}

#[no_mangle]
pub extern "C" fn utf8proc_unicode_version() -> *const c_char {
    c"18.0.0".as_ptr()
}

#[no_mangle]
pub extern "C" fn utf8proc_errmsg(errcode: isize) -> *const c_char {
    let message = match errcode {
        UTF8PROC_ERROR_NOMEM => c"Memory for processing UTF-8 data could not be allocated.",
        UTF8PROC_ERROR_OVERFLOW => c"UTF-8 string is too long to be processed.",
        UTF8PROC_ERROR_INVALIDUTF8 => c"Invalid UTF-8 string",
        UTF8PROC_ERROR_NOTASSIGNED => c"Unassigned Unicode code point found in UTF-8 string.",
        UTF8PROC_ERROR_INVALIDOPTS => c"Invalid options for UTF-8 processing chosen.",
        _ => c"An unknown error occurred while processing UTF-8 data.",
    };
    message.as_ptr()
}

#[no_mangle]
pub extern "C" fn utf8proc_codepoint_valid(codepoint: i32) -> bool {
    (0..CODEPOINT_LIMIT).contains(&codepoint) && !(0xd800..=0xdfff).contains(&codepoint)
}

#[no_mangle]
pub unsafe extern "C" fn utf8proc_iterate(
    input: *const u8,
    len: isize,
    codepoint: *mut i32,
) -> isize {
    *codepoint = -1;
    if len == 0 {
        return 0;
    }

    let first = *input;
    if first < 0x80 {
        *codepoint = i32::from(first);
        return 1;
    }

    let (width, mask, minimum) = match first {
        0xc2..=0xdf => (2, 0x1f, 0x80),
        0xe0..=0xef => (3, 0x0f, 0x800),
        0xf0..=0xf4 => (4, 0x07, 0x10000),
        _ => return UTF8PROC_ERROR_INVALIDUTF8,
    };
    if len >= 0 && len < width {
        return UTF8PROC_ERROR_INVALIDUTF8;
    }

    let mut value = i32::from(first & mask);
    for i in 1..width {
        let byte = *input.offset(i);
        if byte & 0xc0 != 0x80 {
            return UTF8PROC_ERROR_INVALIDUTF8;
        }
        value = (value << 6) | i32::from(byte & 0x3f);
    }
    if value < minimum || !utf8proc_codepoint_valid(value) {
        return UTF8PROC_ERROR_INVALIDUTF8;
    }

    *codepoint = value;
    width
}

#[no_mangle]
pub unsafe extern "C" fn utf8proc_encode_char(codepoint: i32, dst: *mut u8) -> isize {
    let (width, prefix) = match codepoint {
        0..=0x7f => {
            *dst = codepoint as u8;
            return 1;
        }
        0x80..=0x7ff => (2, 0xc0),
        0x800..=0xffff => (3, 0xe0),
        0x10000..=0x10ffff => (4, 0xf0),
        _ => return 0,
    };

    // Like the C API, this encoder also accepts surrogate codepoints.
    let mut value = codepoint as u32;
    for i in (1..width).rev() {
        *dst.offset(i) = 0x80 | (value & 0x3f) as u8;
        value >>= 6;
    }
    *dst = prefix | value as u8;
    width
}

impl RawProperty {
    fn word(&self, offset: usize) -> u16 {
        u16::from_le_bytes([self.0[offset], self.0[offset + 1]])
    }

    fn category(&self) -> c_uint {
        self.word(0) as i16 as c_uint
    }

    fn combining_class(&self) -> i16 {
        self.word(2) as i16
    }

    fn decomposition_type(&self) -> i16 {
        self.word(6) as i16
    }

    fn boundclass(&self) -> i32 {
        i32::from(self.0[21] & 0x3f)
    }

    fn indic_break(&self) -> i32 {
        i32::from(self.0[21] >> 6)
    }
}

fn property(codepoint: i32) -> &'static RawProperty {
    let index = if (0..CODEPOINT_LIMIT).contains(&codepoint) {
        let cp = codepoint as usize;
        let base = utf8proc_stage1table[cp >> 8] as usize;
        utf8proc_stage2table[base + (cp & 0xff)] as usize
    } else {
        0
    };
    &utf8proc_properties[index]
}

#[no_mangle]
pub extern "C" fn utf8proc_get_property(codepoint: i32) -> *const RawProperty {
    property(codepoint)
}

#[no_mangle]
pub extern "C" fn utf8proc_category(codepoint: i32) -> c_uint {
    property(codepoint).category()
}

#[no_mangle]
pub extern "C" fn utf8proc_category_string(codepoint: i32) -> *const c_char {
    static NAMES: [[u8; 3]; 30] = [
        *b"Cn\0", *b"Lu\0", *b"Ll\0", *b"Lt\0", *b"Lm\0", *b"Lo\0",
        *b"Mn\0", *b"Mc\0", *b"Me\0", *b"Nd\0", *b"Nl\0", *b"No\0",
        *b"Pc\0", *b"Pd\0", *b"Ps\0", *b"Pe\0", *b"Pi\0", *b"Pf\0",
        *b"Po\0", *b"Sm\0", *b"Sc\0", *b"Sk\0", *b"So\0", *b"Zs\0",
        *b"Zl\0", *b"Zp\0", *b"Cc\0", *b"Cf\0", *b"Cs\0", *b"Co\0",
    ];
    NAMES[utf8proc_category(codepoint) as usize].as_ptr().cast()
}

#[no_mangle]
pub extern "C" fn utf8proc_charwidth(codepoint: i32) -> c_int {
    c_int::from((property(codepoint).0[20] >> 4) & 3)
}

#[no_mangle]
pub extern "C" fn utf8proc_charwidth_ambiguous(codepoint: i32) -> bool {
    property(codepoint).0[20] & 0x40 != 0
}

fn sequence_next(index: &mut usize) -> i32 {
    let head = i32::from(utf8proc_sequences[*index]);
    *index += 1;
    if head & 0xf800 == 0xd800 {
        let tail = i32::from(utf8proc_sequences[*index]);
        *index += 1;
        0x10000 + (((head & 0x03ff) << 10) | (tail & 0x03ff))
    } else {
        head
    }
}

fn map_case(codepoint: i32, offset: usize) -> i32 {
    let index = property(codepoint).word(offset);
    if index == u16::MAX {
        codepoint
    } else {
        let mut index = usize::from(index);
        sequence_next(&mut index)
    }
}

#[no_mangle]
pub extern "C" fn utf8proc_tolower(codepoint: i32) -> i32 {
    map_case(codepoint, 14)
}

#[no_mangle]
pub extern "C" fn utf8proc_toupper(codepoint: i32) -> i32 {
    map_case(codepoint, 12)
}

#[no_mangle]
pub extern "C" fn utf8proc_totitle(codepoint: i32) -> i32 {
    map_case(codepoint, 16)
}

#[no_mangle]
pub extern "C" fn utf8proc_islower(codepoint: i32) -> c_int {
    let p = property(codepoint);
    (p.word(14) == u16::MAX && p.word(12) != u16::MAX) as c_int
}

#[no_mangle]
pub extern "C" fn utf8proc_isupper(codepoint: i32) -> c_int {
    let p = property(codepoint);
    (p.word(12) == u16::MAX && p.word(14) != u16::MAX && p.category() != 3) as c_int
}

const BC_START: i32 = 0;
const BC_OTHER: i32 = 1;
const BC_CR: i32 = 2;
const BC_LF: i32 = 3;
const BC_CONTROL: i32 = 4;
const BC_EXTEND: i32 = 5;
const BC_L: i32 = 6;
const BC_V: i32 = 7;
const BC_T: i32 = 8;
const BC_LV: i32 = 9;
const BC_LVT: i32 = 10;
const BC_RI: i32 = 11;
const BC_SPACINGMARK: i32 = 12;
const BC_PREPEND: i32 = 13;
const BC_ZWJ: i32 = 14;
const BC_PICTOGRAPHIC: i32 = 19;
const BC_E_ZWG: i32 = 20;
const ICB_LINKER: i32 = 1;
const ICB_CONSONANT: i32 = 2;
const ICB_EXTEND: i32 = 3;

fn grapheme_break_simple(left: i32, right: i32) -> bool {
    if left == BC_START {
        return true;
    }
    if left == BC_CR && right == BC_LF {
        return false;
    }
    if (BC_CR..=BC_CONTROL).contains(&left) || (BC_CR..=BC_CONTROL).contains(&right) {
        return true;
    }

    !((left == BC_L && matches!(right, BC_L | BC_V | BC_LV | BC_LVT))
        || (matches!(left, BC_LV | BC_V) && matches!(right, BC_V | BC_T))
        || (matches!(left, BC_LVT | BC_T) && right == BC_T)
        || matches!(right, BC_EXTEND | BC_ZWJ | BC_SPACINGMARK)
        || left == BC_PREPEND
        || (left == BC_E_ZWG && right == BC_PICTOGRAPHIC)
        || (left == BC_RI && right == BC_RI))
}

unsafe fn grapheme_break_extended(
    left: i32,
    right: i32,
    left_indic: i32,
    right_indic: i32,
    state: *mut i32,
) -> bool {
    if state.is_null() {
        return grapheme_break_simple(left, right);
    }

    let previous = *state;
    let (bc, indic) = if previous == 0 {
        (left, left_indic)
    } else {
        (previous & 0xff, previous >> 8)
    };

    let boundary = grapheme_break_simple(bc, right)
        && !(indic == ICB_LINKER && right_indic == ICB_CONSONANT);

    let next_indic = if indic == ICB_LINKER && right_indic == ICB_EXTEND {
        ICB_LINKER
    } else {
        right_indic
    };
    let next_bc = match (bc, right) {
        (BC_RI, BC_RI) => BC_OTHER,
        (BC_PICTOGRAPHIC, BC_EXTEND) => BC_PICTOGRAPHIC,
        (BC_PICTOGRAPHIC, BC_ZWJ) => BC_E_ZWG,
        _ => right,
    };
    *state = next_bc + (next_indic << 8);
    boundary
}

#[no_mangle]
pub unsafe extern "C" fn utf8proc_grapheme_break_stateful(
    left: i32,
    right: i32,
    state: *mut i32,
) -> bool {
    let p = property(left);
    let q = property(right);
    grapheme_break_extended(
        p.boundclass(),
        q.boundclass(),
        p.indic_break(),
        q.indic_break(),
        state,
    )
}

#[no_mangle]
pub extern "C" fn utf8proc_grapheme_break(left: i32, right: i32) -> bool {
    grapheme_break_simple(property(left).boundclass(), property(right).boundclass())
}

unsafe fn write_codepoints(dst: *mut i32, capacity: isize, values: &[i32]) -> isize {
    if !dst.is_null() && capacity > 0 {
        for (i, &value) in values.iter().take(capacity as usize).enumerate() {
            dst.add(i).write(value);
        }
    }
    values.len() as isize
}

fn remaining_output(dst: *mut i32, capacity: isize, written: isize) -> (*mut i32, isize) {
    if !dst.is_null() && capacity > written {
        (dst.wrapping_offset(written), capacity - written)
    } else {
        (ptr::null_mut(), 0)
    }
}

unsafe fn decompose_sequence(
    sequence: u16,
    dst: *mut i32,
    capacity: isize,
    options: c_uint,
    state: *mut i32,
) -> isize {
    let mut index = usize::from(sequence & 0x3fff);
    let mut count_minus_one = usize::from(sequence >> 14);
    if count_minus_one == 3 {
        count_minus_one = usize::from(utf8proc_sequences[index]);
        index += 1;
    }

    let mut written = 0;
    for _ in 0..=count_minus_one {
        let codepoint = sequence_next(&mut index);
        let (output, room) = remaining_output(dst, capacity, written);
        let count = utf8proc_decompose_char(codepoint, output, room, options, state);
        if count < 0 {
            return count;
        }
        written += count;
    }
    written
}

fn lump_replacement(codepoint: i32, category: c_uint, options: c_uint) -> Option<i32> {
    Some(match (category, codepoint) {
        (23, _) => 0x0020,
        (_, 0x2018 | 0x2019 | 0x02bc | 0x02c8) => 0x0027,
        (13, _) | (_, 0x2212) => 0x002d,
        (_, 0x2044 | 0x2215) => 0x002f,
        (_, 0x2236) => 0x003a,
        (_, 0x2039 | 0x2329 | 0x3008) => 0x003c,
        (_, 0x203a | 0x232a | 0x3009) => 0x003e,
        (_, 0x2216) => 0x005c,
        (_, 0x02c4 | 0x02c6 | 0x2038 | 0x2303) => 0x005e,
        (12, _) | (_, 0x02cd) => 0x005f,
        (_, 0x02cb) => 0x0060,
        (_, 0x2223) => 0x007c,
        (_, 0x223c) => 0x007e,
        (24 | 25, _) if options & UTF8PROC_NLF2LF == UTF8PROC_NLF2LF => 0x000a,
        _ => return None,
    })
}

#[no_mangle]
pub unsafe extern "C" fn utf8proc_decompose_char(
    codepoint: i32,
    dst: *mut i32,
    capacity: isize,
    options: c_uint,
    last_boundclass: *mut i32,
) -> isize {
    if !(0..CODEPOINT_LIMIT).contains(&codepoint) {
        return UTF8PROC_ERROR_NOTASSIGNED;
    }

    if options & NORMALIZE != 0 {
        let syllable = codepoint - S_BASE;
        if (0..S_COUNT).contains(&syllable) {
            let l = L_BASE + syllable / N_COUNT;
            let v = V_BASE + (syllable % N_COUNT) / T_COUNT;
            let t = syllable % T_COUNT;
            // Upstream emits the Jamo directly, without updating break state.
            return if t == 0 {
                write_codepoints(dst, capacity, &[l, v])
            } else {
                write_codepoints(dst, capacity, &[l, v, T_BASE + t])
            };
        }
    }

    let p = property(codepoint);
    let category = p.category();
    if options & UTF8PROC_REJECTNA != 0 && category == 0 {
        return UTF8PROC_ERROR_NOTASSIGNED;
    }
    if (options & UTF8PROC_IGNORE != 0 && p.0[20] & 0x04 != 0)
        || (options & UTF8PROC_STRIPNA != 0 && category == 0)
    {
        return 0;
    }

    if options & UTF8PROC_LUMP != 0 {
        if let Some(replacement) = lump_replacement(codepoint, category, options) {
            return utf8proc_decompose_char(
                replacement, dst, capacity, options & !UTF8PROC_LUMP, last_boundclass,
            );
        }
    }
    if options & UTF8PROC_STRIPMARK != 0 && matches!(category, 6..=8) {
        return 0;
    }
    if options & UTF8PROC_CASEFOLD != 0 {
        let sequence = p.word(10);
        if sequence != u16::MAX {
            return decompose_sequence(sequence, dst, capacity, options, last_boundclass);
        }
    }
    if options & NORMALIZE != 0 {
        let sequence = p.word(8);
        if sequence != u16::MAX
            && (p.decomposition_type() == 0 || options & UTF8PROC_COMPAT != 0)
        {
            return decompose_sequence(sequence, dst, capacity, options, last_boundclass);
        }
    }
    if options & UTF8PROC_CHARBOUND != 0
        && grapheme_break_extended(BC_START, p.boundclass(), 0, p.indic_break(), last_boundclass)
    {
        return write_codepoints(dst, capacity, &[BREAK_SENTINEL, codepoint]);
    }
    write_codepoints(dst, capacity, &[codepoint])
}

unsafe fn canonical_order(buffer: *mut i32, len: isize) {
    let mut pos = 0;
    while pos < len - 1 {
        let left = *buffer.offset(pos);
        if left < 0 {
            pos += 1;
            continue;
        }
        let right = *buffer.offset(pos + 1);
        if right < 0 {
            pos += 2;
            continue;
        }
        let right_class = property(right).combining_class();
        if right_class > 0 && property(left).combining_class() > right_class {
            *buffer.offset(pos) = right;
            *buffer.offset(pos + 1) = left;
            pos = if pos == 0 { 1 } else { pos - 1 };
        } else {
            pos += 1;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn utf8proc_decompose_custom(
    input: *const u8,
    len: isize,
    buffer: *mut i32,
    capacity: isize,
    options: c_uint,
    custom_func: Utf8procCustomFunc,
    custom_data: *mut c_void,
) -> isize {
    if options & NORMALIZE == NORMALIZE
        || (options & UTF8PROC_STRIPMARK != 0 && options & NORMALIZE == 0)
    {
        return UTF8PROC_ERROR_INVALIDOPTS;
    }

    const MAX_DECOMPOSED: isize = isize::MAX / size_of::<i32>() as isize / 2;
    let nullterm = options & UTF8PROC_NULLTERM != 0;
    let mut read = 0;
    let mut written = 0;
    let mut state = BC_START;
    while nullterm || read < len {
        let mut codepoint = -1;
        let available = if nullterm { -1 } else { len - read };
        let consumed = utf8proc_iterate(input.offset(read), available, &mut codepoint);
        if codepoint < 0 {
            return UTF8PROC_ERROR_INVALIDUTF8;
        }
        if consumed > isize::MAX - read {
            return UTF8PROC_ERROR_OVERFLOW;
        }
        read += consumed;
        if nullterm && codepoint == 0 {
            break;
        }
        if let Some(callback) = custom_func {
            codepoint = callback(codepoint, custom_data);
        }

        let (dst, room) = remaining_output(buffer, capacity, written);
        let count = utf8proc_decompose_char(codepoint, dst, room, options, &mut state);
        if count < 0 {
            return count;
        }
        if count > MAX_DECOMPOSED - written {
            return UTF8PROC_ERROR_OVERFLOW;
        }
        written += count;
    }

    if options & NORMALIZE != 0 && capacity >= written && !buffer.is_null() {
        canonical_order(buffer, written);
    }
    written
}

#[no_mangle]
pub unsafe extern "C" fn utf8proc_decompose(
    input: *const u8,
    len: isize,
    buffer: *mut i32,
    capacity: isize,
    options: c_uint,
) -> isize {
    utf8proc_decompose_custom(input, len, buffer, capacity, options, None, ptr::null_mut())
}

unsafe fn normalize_controls(buffer: *mut i32, len: isize, options: c_uint) -> isize {
    let strip = options & UTF8PROC_STRIPCC != 0;
    let replacement = match options & UTF8PROC_NLF2LF {
        UTF8PROC_NLF2LF => 0x000a,
        UTF8PROC_NLF2LS => 0x2028,
        UTF8PROC_NLF2PS => 0x2029,
        _ => 0x0020,
    };
    let mut read = 0;
    let mut written = 0;
    while read < len {
        let codepoint = *buffer.offset(read);
        read += 1;
        if codepoint == 0x0d && read < len && *buffer.offset(read) == 0x0a {
            read += 1;
        }

        let value = if matches!(codepoint, 0x0a | 0x0d | 0x85)
            || (strip && matches!(codepoint, 0x0b | 0x0c))
        {
            replacement
        } else if strip && matches!(codepoint, 0x00..=0x1f | 0x7f..=0x9f) {
            if codepoint == 0x09 {
                0x0020
            } else {
                if options & UTF8PROC_CHARBOUND != 0
                    && written > 0
                    && *buffer.offset(written - 1) == BREAK_SENTINEL
                {
                    written -= 1;
                }
                continue;
            }
        } else {
            codepoint
        };

        *buffer.offset(written) = value;
        written += 1;
    }
    written
}

fn compose_pair(starter: i32, current: i32, current_property: &RawProperty) -> Option<i32> {
    let l = starter - L_BASE;
    let v = current - V_BASE;
    if (0..L_COUNT).contains(&l) && (0..V_COUNT).contains(&v) {
        return Some(S_BASE + (l * V_COUNT + v) * T_COUNT);
    }

    let s = starter - S_BASE;
    let t = current - T_BASE;
    if (0..S_COUNT).contains(&s) && s % T_COUNT == 0 && (1..T_COUNT).contains(&t) {
        return Some(starter + t);
    }

    // The pinned upstream uses this table with or without UTF8PROC_STABLE.
    let row = property(starter).word(18);
    let start = usize::from(row & 0x03ff);
    if start == 0x03ff || current_property.word(18) & 0x8000 == 0 {
        return None;
    }
    let len = usize::from((row >> 10) & 0x1f);
    for index in start..start + len {
        let second = utf8proc_combinations_second[index];
        if current == second {
            return Some(utf8proc_combinations_combined[index]);
        }
        if current < second {
            break;
        }
    }
    None
}

unsafe fn compose(buffer: *mut i32, len: isize) -> isize {
    let mut written = 0;
    let mut starter: *mut i32 = ptr::null_mut();
    let mut max_class = -1;

    for read in 0..len {
        let current = *buffer.offset(read);
        if !(0..CODEPOINT_LIMIT).contains(&current) {
            *buffer.offset(written) = current;
            written += 1;
            starter = ptr::null_mut();
            max_class = -1;
            continue;
        }

        let p = property(current);
        let class = p.combining_class();
        if !starter.is_null() && class > max_class {
            if let Some(combined) = compose_pair(*starter, current, p) {
                *starter = combined;
                continue;
            }
        }

        let slot = buffer.offset(written);
        *slot = current;
        written += 1;
        if class == 0 {
            starter = slot;
            max_class = -1;
        } else {
            max_class = max_class.max(class);
        }
    }
    written
}

#[no_mangle]
pub unsafe extern "C" fn utf8proc_normalize_utf32(
    buffer: *mut i32,
    mut len: isize,
    options: c_uint,
) -> isize {
    if options & (UTF8PROC_NLF2LF | UTF8PROC_STRIPCC) != 0 {
        len = normalize_controls(buffer, len, options);
    }
    if options & UTF8PROC_COMPOSE != 0 {
        len = compose(buffer, len);
    }
    len
}

#[no_mangle]
pub unsafe extern "C" fn utf8proc_reencode(
    buffer: *mut i32,
    len: isize,
    options: c_uint,
) -> isize {
    let len = utf8proc_normalize_utf32(buffer, len, options);
    if len < 0 {
        return len;
    }

    let bytes = buffer.cast::<u8>();
    let mut written = 0;
    for read in 0..len {
        let codepoint = *buffer.offset(read);
        let dst = bytes.offset(written);
        if options & UTF8PROC_CHARBOUND != 0 && codepoint == BREAK_SENTINEL {
            *dst = 0xff;
            written += 1;
        } else {
            written += utf8proc_encode_char(codepoint, dst);
        }
    }
    *bytes.offset(written) = 0;
    written
}

#[no_mangle]
pub unsafe extern "C" fn utf8proc_map_custom(
    input: *const u8,
    len: isize,
    dst: *mut *mut u8,
    options: c_uint,
    custom_func: Utf8procCustomFunc,
    custom_data: *mut c_void,
) -> isize {
    *dst = ptr::null_mut();
    let capacity = utf8proc_decompose_custom(
        input, len, ptr::null_mut(), 0, options, custom_func, custom_data,
    );
    if capacity < 0 {
        return capacity;
    }

    let allocation = malloc(capacity as usize * size_of::<i32>() + 1);
    if allocation.is_null() {
        return UTF8PROC_ERROR_NOMEM;
    }
    let buffer = allocation.cast::<i32>();
    let count = utf8proc_decompose_custom(
        input, len, buffer, capacity, options, custom_func, custom_data,
    );
    if count < 0 || count > capacity {
        free(allocation);
        return if count < 0 { count } else { UTF8PROC_ERROR_OVERFLOW };
    }

    let bytes = utf8proc_reencode(buffer, count, options);
    if bytes < 0 {
        free(allocation);
        return bytes;
    }

    let resized = realloc(allocation, bytes as usize + 1);
    *dst = if resized.is_null() {
        allocation.cast()
    } else {
        resized.cast()
    };
    bytes
}

#[no_mangle]
pub unsafe extern "C" fn utf8proc_map(
    input: *const u8,
    len: isize,
    dst: *mut *mut u8,
    options: c_uint,
) -> isize {
    utf8proc_map_custom(input, len, dst, options, None, ptr::null_mut())
}

unsafe fn normalize_string(input: *const u8, options: c_uint) -> *mut u8 {
    let mut output = ptr::null_mut();
    utf8proc_map(input, 0, &mut output, options | UTF8PROC_NULLTERM | UTF8PROC_STABLE);
    output
}

#[no_mangle]
pub unsafe extern "C" fn utf8proc_NFC(input: *const u8) -> *mut u8 {
    normalize_string(input, UTF8PROC_COMPOSE)
}

#[no_mangle]
pub unsafe extern "C" fn utf8proc_NFD(input: *const u8) -> *mut u8 {
    normalize_string(input, UTF8PROC_DECOMPOSE)
}

#[no_mangle]
pub unsafe extern "C" fn utf8proc_NFKC(input: *const u8) -> *mut u8 {
    normalize_string(input, UTF8PROC_COMPOSE | UTF8PROC_COMPAT)
}

#[no_mangle]
pub unsafe extern "C" fn utf8proc_NFKD(input: *const u8) -> *mut u8 {
    normalize_string(input, UTF8PROC_DECOMPOSE | UTF8PROC_COMPAT)
}

#[no_mangle]
pub unsafe extern "C" fn utf8proc_NFKC_Casefold(input: *const u8) -> *mut u8 {
    normalize_string(
        input,
        UTF8PROC_COMPOSE | UTF8PROC_COMPAT | UTF8PROC_CASEFOLD | UTF8PROC_IGNORE,
    )
}

#[no_mangle]
pub unsafe extern "C" fn utf8proc_free(allocation: *mut u8) {
    free(allocation.cast());
}
