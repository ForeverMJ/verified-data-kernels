#![allow(non_camel_case_types, non_snake_case)]

use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void, CStr};
use std::mem::size_of;
use std::ptr::{self, addr_of_mut, null_mut};

pub type Byte = u8;
pub type uInt = c_uint;
pub type uLong = c_ulong;
pub type z_size_t = usize;
pub type alloc_func = Option<unsafe extern "C" fn(*mut c_void, uInt, uInt) -> *mut c_void>;
pub type free_func = Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>;
pub type z_streamp = *mut z_stream;
pub type gz_headerp = *mut gz_header;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct z_stream {
    pub next_in: *mut Byte,
    pub avail_in: uInt,
    pub total_in: uLong,
    pub next_out: *mut Byte,
    pub avail_out: uInt,
    pub total_out: uLong,
    pub msg: *mut c_char,
    pub state: *mut deflate_state,
    pub zalloc: alloc_func,
    pub zfree: free_func,
    pub opaque: *mut c_void,
    pub data_type: c_int,
    pub adler: uLong,
    pub reserved: uLong,
}

#[repr(C)]
pub struct gz_header {
    pub text: c_int,
    pub time: uLong,
    pub xflags: c_int,
    pub os: c_int,
    pub extra: *mut Byte,
    pub extra_len: uInt,
    pub extra_max: uInt,
    pub name: *mut Byte,
    pub name_max: uInt,
    pub comment: *mut Byte,
    pub comm_max: uInt,
    pub hcrc: c_int,
    pub done: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union ct_fc {
    pub freq: u16,
    pub code: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union ct_dl {
    pub dad: u16,
    pub len: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ct_data {
    pub fc: ct_fc,
    pub dl: ct_dl,
}

#[repr(C)]
pub struct static_tree_desc {
    pub static_tree: *const ct_data,
    pub extra_bits: *const c_int,
    pub extra_base: c_int,
    pub elems: c_int,
    pub max_length: c_int,
}

// The descriptors are immutable and point only to immutable static tables.
unsafe impl Sync for static_tree_desc {}

#[repr(C)]
pub struct tree_desc {
    pub dyn_tree: *mut ct_data,
    pub max_code: c_int,
    pub stat_desc: *const static_tree_desc,
}

const L_CODES: usize = 286;
const D_CODES: usize = 30;
const BL_CODES: usize = 19;
const HEAP_SIZE: usize = 2 * L_CODES + 1;
const END_BLOCK: usize = 256;
const MIN_MATCH: uInt = 3;
const MAX_MATCH: uInt = 258;
const MIN_LOOKAHEAD: uInt = MAX_MATCH + MIN_MATCH + 1;

#[repr(C)]
pub struct deflate_state {
    pub strm: z_streamp,
    pub status: c_int,
    pub pending_buf: *mut Byte,
    pub pending_buf_size: uLong,
    pub pending_out: *mut Byte,
    pub pending: uLong,
    pub wrap: c_int,
    pub gzhead: gz_headerp,
    pub gzindex: uLong,
    pub method: Byte,
    pub last_flush: c_int,
    pub w_size: uInt,
    pub w_bits: uInt,
    pub w_mask: uInt,
    pub window: *mut Byte,
    pub window_size: uLong,
    pub prev: *mut u16,
    pub head: *mut u16,
    pub ins_h: uInt,
    pub hash_size: uInt,
    pub hash_bits: uInt,
    pub hash_mask: uInt,
    pub hash_shift: uInt,
    pub block_start: c_long,
    pub match_length: uInt,
    pub prev_match: uInt,
    pub match_available: c_int,
    pub strstart: uInt,
    pub match_start: uInt,
    pub lookahead: uInt,
    pub prev_length: uInt,
    pub max_chain_length: uInt,
    pub max_lazy_match: uInt,
    pub level: c_int,
    pub strategy: c_int,
    pub good_match: uInt,
    pub nice_match: c_int,
    pub dyn_ltree: [ct_data; HEAP_SIZE],
    pub dyn_dtree: [ct_data; 2 * D_CODES + 1],
    pub bl_tree: [ct_data; 2 * BL_CODES + 1],
    pub l_desc: tree_desc,
    pub d_desc: tree_desc,
    pub bl_desc: tree_desc,
    pub bl_count: [u16; 16],
    pub heap: [c_int; HEAP_SIZE],
    pub heap_len: c_int,
    pub heap_max: c_int,
    pub depth: [u8; HEAP_SIZE],
    pub sym_buf: *mut Byte,
    pub lit_bufsize: uInt,
    pub sym_next: uInt,
    pub sym_end: uInt,
    pub opt_len: uLong,
    pub static_len: uLong,
    pub matches: uInt,
    pub insert: uInt,
    pub bi_buf: u16,
    pub bi_valid: c_int,
    pub bi_used: c_int,
    pub high_water: uLong,
    pub slid: c_int,
}

const VERSION: &[u8] = b"1.4.0.1-motley\0";
const COPYRIGHT: &[u8] = b" deflate 1.4.0.1 Copyright 1995-2026 Jean-loup Gailly and Mark Adler \0";

#[used]
#[no_mangle]
pub static deflate_copyright: [u8; COPYRIGHT.len()] =
    *b" deflate 1.4.0.1 Copyright 1995-2026 Jean-loup Gailly and Mark Adler \0";

const INIT_STATE: c_int = 42;
const GZIP_STATE: c_int = 57;
const EXTRA_STATE: c_int = 69;
const NAME_STATE: c_int = 73;
const COMMENT_STATE: c_int = 91;
const HCRC_STATE: c_int = 103;
const BUSY_STATE: c_int = 113;
const FINISH_STATE: c_int = 666;

const Z_NO_FLUSH: c_int = 0;
const Z_PARTIAL_FLUSH: c_int = 1;
const Z_FULL_FLUSH: c_int = 3;
const Z_FINISH: c_int = 4;
const Z_BLOCK: c_int = 5;
const Z_OK: c_int = 0;
const Z_STREAM_END: c_int = 1;
const Z_STREAM_ERROR: c_int = -2;
const Z_DATA_ERROR: c_int = -3;
const Z_MEM_ERROR: c_int = -4;
const Z_BUF_ERROR: c_int = -5;
const Z_VERSION_ERROR: c_int = -6;

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(address: *mut c_void);
}

unsafe extern "C" fn default_alloc(_: *mut c_void, items: uInt, size: uInt) -> *mut c_void {
    match (items as usize).checked_mul(size as usize) {
        Some(bytes) => malloc(bytes),
        None => null_mut(),
    }
}

unsafe extern "C" fn default_free(_: *mut c_void, address: *mut c_void) {
    free(address);
}

unsafe fn set_error(strm: z_streamp, code: c_int) -> c_int {
    let msg: &[u8] = match code {
        Z_STREAM_ERROR => b"stream error\0",
        Z_MEM_ERROR => b"insufficient memory\0",
        Z_BUF_ERROR => b"buffer error\0",
        _ => b"\0",
    };
    (*strm).msg = msg.as_ptr() as *mut c_char;
    code
}

unsafe fn adler32(adler: uLong, p: *const u8, len: usize) -> uLong {
    if p.is_null() {
        return 1;
    }
    let mut a = adler as u32 & 0xffff;
    let mut b = (adler as u32 >> 16) & 0xffff;
    let mut offset = 0;
    while offset < len {
        let n = (len - offset).min(5552);
        for i in 0..n {
            a += *p.add(offset + i) as u32;
            b += a;
        }
        a %= 65521;
        b %= 65521;
        offset += n;
    }
    ((b << 16) | a) as uLong
}

const fn make_crc_table() -> [u32; 256] {
    let mut table = [0; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut bit = 0;
        while bit < 8 {
            c = (c >> 1) ^ (0xedb88320 & (0u32.wrapping_sub(c & 1)));
            bit += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
}

static CRC_TABLE: [u32; 256] = make_crc_table();

unsafe fn crc32(crc: uLong, p: *const u8, len: usize) -> uLong {
    if p.is_null() {
        return 0;
    }
    let mut c = !(crc as u32);
    for i in 0..len {
        c = CRC_TABLE[((c as u8) ^ *p.add(i)) as usize] ^ (c >> 8);
    }
    (!c) as uLong
}

const EXTRA_LBITS: [c_int; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3,
    4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const EXTRA_DBITS: [c_int; D_CODES] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8,
    9, 9, 10, 10, 11, 11, 12, 12, 13, 13,
];
const EXTRA_BLBITS: [c_int; BL_CODES] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 3, 7,
];
const BL_ORDER: [usize; BL_CODES] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];
const BASE_LENGTH: [u16; 29] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 12, 14, 16, 20, 24, 28, 32, 40, 48, 56,
    64, 80, 96, 112, 128, 160, 192, 224, 0,
];
const BASE_DIST: [u16; D_CODES] = [
    0, 1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128, 192, 256, 384,
    512, 768, 1024, 1536, 2048, 3072, 4096, 6144, 8192, 12288, 16384, 24576,
];

static L_EXTRA: [c_int; 29] = EXTRA_LBITS;
static D_EXTRA: [c_int; D_CODES] = EXTRA_DBITS;
static BL_EXTRA: [c_int; BL_CODES] = EXTRA_BLBITS;

const fn make_length_codes() -> [u8; 256] {
    let mut table = [0; 256];
    let mut code = 0;
    while code < 28 {
        let mut i = BASE_LENGTH[code] as usize;
        let end = i + (1 << EXTRA_LBITS[code]);
        while i < end {
            table[i] = code as u8;
            i += 1;
        }
        code += 1;
    }
    table[255] = 28;
    table
}

const fn make_dist_codes() -> [u8; 512] {
    let mut table = [0; 512];
    let mut code = 0;
    while code < D_CODES {
        let mut i = BASE_DIST[code] as usize;
        let mut end = i + (1 << EXTRA_DBITS[code]);
        if code >= 16 {
            i = 256 + (i >> 7);
            end = 256 + (end >> 7);
        }
        while i < end {
            table[i] = code as u8;
            i += 1;
        }
        code += 1;
    }
    table
}

const LENGTH_CODE: [u8; 256] = make_length_codes();
const DIST_CODE: [u8; 512] = make_dist_codes();

fn dist_code(dist: uInt) -> usize {
    DIST_CODE[if dist < 256 { dist } else { 256 + (dist >> 7) } as usize] as usize
}

const fn bit_reverse(code: u16, len: u16) -> u16 {
    code.reverse_bits() >> (16 - len)
}

const fn code_entry(code: u16, len: u16) -> ct_data {
    ct_data {
        fc: ct_fc { code: bit_reverse(code, len) },
        dl: ct_dl { len },
    }
}

const fn make_static_ltree() -> [ct_data; L_CODES + 2] {
    let mut tree = [code_entry(0, 7); L_CODES + 2];
    let mut n = 0;
    while n < tree.len() {
        tree[n] = if n < 144 {
            code_entry(0x30 + n as u16, 8)
        } else if n < 256 {
            code_entry(0x190 + (n - 144) as u16, 9)
        } else if n < 280 {
            code_entry((n - 256) as u16, 7)
        } else {
            code_entry(0xc0 + (n - 280) as u16, 8)
        };
        n += 1;
    }
    tree
}

const fn make_static_dtree() -> [ct_data; D_CODES] {
    let mut tree = [code_entry(0, 5); D_CODES];
    let mut n = 0;
    while n < D_CODES {
        tree[n] = code_entry(n as u16, 5);
        n += 1;
    }
    tree
}

static STATIC_LTREE: [ct_data; L_CODES + 2] = make_static_ltree();
static STATIC_DTREE: [ct_data; D_CODES] = make_static_dtree();

static STATIC_L_DESC: static_tree_desc = static_tree_desc {
    static_tree: STATIC_LTREE.as_ptr(),
    extra_bits: L_EXTRA.as_ptr(),
    extra_base: 257,
    elems: L_CODES as c_int,
    max_length: 15,
};

static STATIC_D_DESC: static_tree_desc = static_tree_desc {
    static_tree: STATIC_DTREE.as_ptr(),
    extra_bits: D_EXTRA.as_ptr(),
    extra_base: 0,
    elems: D_CODES as c_int,
    max_length: 15,
};

static STATIC_BL_DESC: static_tree_desc = static_tree_desc {
    static_tree: ptr::null(),
    extra_bits: BL_EXTRA.as_ptr(),
    extra_base: 0,
    elems: BL_CODES as c_int,
    max_length: 7,
};

unsafe fn put_byte(s: &mut deflate_state, byte: u8) {
    s.pending_buf.add(s.pending as usize).write(byte);
    s.pending += 1;
}

unsafe fn put_short(s: &mut deflate_state, value: u16) {
    for byte in value.to_le_bytes() {
        put_byte(s, byte);
    }
}

unsafe fn put_short_msb(s: &mut deflate_state, value: u16) {
    for byte in value.to_be_bytes() {
        put_byte(s, byte);
    }
}

unsafe fn send_bits(s: &mut deflate_state, value: u16, len: c_int) {
    let valid = s.bi_valid;
    let combined = (s.bi_buf as u32) | ((value as u32) << valid);
    if valid > 16 - len {
        put_short(s, combined as u16);
        s.bi_buf = (combined >> 16) as u16;
        s.bi_valid = valid + len - 16;
    } else {
        s.bi_buf = combined as u16;
        s.bi_valid = valid + len;
    }
}

unsafe fn send_code(s: &mut deflate_state, entry: ct_data) {
    send_bits(s, entry.fc.code, entry.dl.len as c_int);
}

unsafe fn tr_flush_bits(s: &mut deflate_state) {
    if s.bi_valid == 16 {
        let bits = s.bi_buf;
        put_short(s, bits);
        s.bi_buf = 0;
        s.bi_valid = 0;
    } else if s.bi_valid >= 8 {
        let bits = s.bi_buf;
        put_byte(s, bits as u8);
        s.bi_buf >>= 8;
        s.bi_valid -= 8;
    }
}

unsafe fn bi_windup(s: &mut deflate_state) {
    let bits = s.bi_buf;
    if s.bi_valid > 8 {
        put_short(s, bits);
    } else if s.bi_valid > 0 {
        put_byte(s, bits as u8);
    }
    s.bi_used = ((s.bi_valid - 1) & 7) + 1;
    s.bi_buf = 0;
    s.bi_valid = 0;
}

fn init_block(s: &mut deflate_state) {
    for node in &mut s.dyn_ltree[..L_CODES] {
        node.fc.freq = 0;
    }
    for node in &mut s.dyn_dtree[..D_CODES] {
        node.fc.freq = 0;
    }
    for node in &mut s.bl_tree[..BL_CODES] {
        node.fc.freq = 0;
    }
    s.dyn_ltree[END_BLOCK].fc.freq = 1;
    s.opt_len = 0;
    s.static_len = 0;
    s.sym_next = 0;
    s.matches = 0;
}

unsafe fn bind_trees(s: *mut deflate_state) {
    (*s).l_desc.dyn_tree = addr_of_mut!((*s).dyn_ltree).cast();
    (*s).d_desc.dyn_tree = addr_of_mut!((*s).dyn_dtree).cast();
    (*s).bl_desc.dyn_tree = addr_of_mut!((*s).bl_tree).cast();
}

unsafe fn tr_init(s: &mut deflate_state) {
    bind_trees(s);
    s.l_desc.stat_desc = &STATIC_L_DESC;
    s.d_desc.stat_desc = &STATIC_D_DESC;
    s.bl_desc.stat_desc = &STATIC_BL_DESC;
    s.bi_buf = 0;
    s.bi_valid = 0;
    s.bi_used = 0;
    init_block(s);
}

unsafe fn smaller(s: &deflate_state, tree: *const ct_data, a: usize, b: usize) -> bool {
    let af = (*tree.add(a)).fc.freq;
    let bf = (*tree.add(b)).fc.freq;
    af < bf || (af == bf && s.depth[a] <= s.depth[b])
}

unsafe fn pqdownheap(s: &mut deflate_state, tree: *const ct_data, mut k: usize) {
    let v = s.heap[k];
    let mut j = k << 1;
    let end = s.heap_len as usize;
    while j <= end {
        if j < end && smaller(s, tree, s.heap[j + 1] as usize, s.heap[j] as usize) {
            j += 1;
        }
        if smaller(s, tree, v as usize, s.heap[j] as usize) {
            break;
        }
        s.heap[k] = s.heap[j];
        k = j;
        j <<= 1;
    }
    s.heap[k] = v;
}

unsafe fn gen_bitlen(
    s: &mut deflate_state,
    tree: *mut ct_data,
    max_code: usize,
    desc: &static_tree_desc,
) {
    let max_length = desc.max_length as usize;
    s.bl_count.fill(0);
    (*tree.add(s.heap[s.heap_max as usize] as usize)).dl.len = 0;
    let mut overflow = 0;
    for h in (s.heap_max as usize + 1)..HEAP_SIZE {
        let n = s.heap[h] as usize;
        let node = tree.add(n);
        let parent = (*node).dl.dad as usize;
        let mut bits = (*tree.add(parent)).dl.len as usize + 1;
        if bits > max_length {
            bits = max_length;
            overflow += 1;
        }
        (*node).dl.len = bits as u16;
        if n > max_code {
            continue;
        }
        s.bl_count[bits] += 1;
        let xbits = if n >= desc.extra_base as usize {
            *desc.extra_bits.add(n - desc.extra_base as usize) as uLong
        } else {
            0
        };
        let freq = (*node).fc.freq as uLong;
        s.opt_len = s.opt_len.wrapping_add(freq * (bits as uLong + xbits));
        if !desc.static_tree.is_null() {
            let len = (*desc.static_tree.add(n)).dl.len as uLong;
            s.static_len = s.static_len.wrapping_add(freq * (len + xbits));
        }
    }
    if overflow == 0 {
        return;
    }
    while overflow > 0 {
        let mut bits = max_length - 1;
        while s.bl_count[bits] == 0 {
            bits -= 1;
        }
        s.bl_count[bits] -= 1;
        s.bl_count[bits + 1] += 2;
        s.bl_count[max_length] -= 1;
        overflow -= 2;
    }
    let mut h = HEAP_SIZE;
    for bits in (1..=max_length).rev() {
        let mut count = s.bl_count[bits];
        while count != 0 {
            h -= 1;
            let m = s.heap[h] as usize;
            if m > max_code {
                continue;
            }
            let node = tree.add(m);
            let old = (*node).dl.len;
            if old as usize != bits {
                let delta = (bits as uLong).wrapping_sub(old as uLong);
                s.opt_len = s.opt_len.wrapping_add(delta.wrapping_mul((*node).fc.freq as uLong));
                (*node).dl.len = bits as u16;
            }
            count -= 1;
        }
    }
}

unsafe fn gen_codes(tree: *mut ct_data, max_code: usize, counts: &[u16; 16]) {
    let mut next_code = [0u16; 16];
    let mut code = 0u32;
    for bits in 1..=15 {
        code = (code + counts[bits - 1] as u32) << 1;
        next_code[bits] = code as u16;
    }
    for n in 0..=max_code {
        let node = tree.add(n);
        let len = (*node).dl.len;
        if len != 0 {
            let next = &mut next_code[len as usize];
            (*node).fc.code = bit_reverse(*next, len);
            *next = next.wrapping_add(1);
        }
    }
}

#[derive(Clone, Copy)]
enum TreeKind {
    Literal,
    Distance,
    BitLength,
}

// Use fresh pointers to the arrays from the active state borrow. The
// persistent C ABI pointers in the descriptors are for callers and copies.
unsafe fn tree_ptr(s: *mut deflate_state, kind: TreeKind) -> *mut ct_data {
    match kind {
        TreeKind::Literal => addr_of_mut!((*s).dyn_ltree).cast(),
        TreeKind::Distance => addr_of_mut!((*s).dyn_dtree).cast(),
        TreeKind::BitLength => addr_of_mut!((*s).bl_tree).cast(),
    }
}

unsafe fn build_tree(s: *mut deflate_state, kind: TreeKind) {
    let tree = tree_ptr(s, kind);
    let desc = match kind {
        TreeKind::Literal => &STATIC_L_DESC,
        TreeKind::Distance => &STATIC_D_DESC,
        TreeKind::BitLength => &STATIC_BL_DESC,
    };
    let elems = desc.elems as usize;
    (*s).heap_len = 0;
    (*s).heap_max = HEAP_SIZE as c_int;
    let mut max_code = -1;
    for n in 0..elems {
        if (*tree.add(n)).fc.freq != 0 {
            (*s).heap_len += 1;
            (*s).heap[(*s).heap_len as usize] = n as c_int;
            max_code = n as c_int;
            (*s).depth[n] = 0;
        } else {
            (*tree.add(n)).dl.len = 0;
        }
    }
    while (*s).heap_len < 2 {
        let n = if max_code < 2 {
            max_code += 1;
            max_code as usize
        } else {
            0
        };
        (*s).heap_len += 1;
        (*s).heap[(*s).heap_len as usize] = n as c_int;
        (*tree.add(n)).fc.freq = 1;
        (*s).depth[n] = 0;
        (*s).opt_len = (*s).opt_len.wrapping_sub(1);
        if !desc.static_tree.is_null() {
            (*s).static_len = (*s).static_len.wrapping_sub((*desc.static_tree.add(n)).dl.len as uLong);
        }
    }
    match kind {
        TreeKind::Literal => (*s).l_desc.max_code = max_code,
        TreeKind::Distance => (*s).d_desc.max_code = max_code,
        TreeKind::BitLength => (*s).bl_desc.max_code = max_code,
    }
    for k in (1..=((*s).heap_len as usize / 2)).rev() {
        pqdownheap_raw(s, tree, k);
    }
    let mut node = elems;
    loop {
        let n = (*s).heap[1] as usize;
        (*s).heap[1] = (*s).heap[(*s).heap_len as usize];
        (*s).heap_len -= 1;
        pqdownheap_raw(s, tree, 1);
        let m = (*s).heap[1] as usize;
        (*s).heap_max -= 1;
        (*s).heap[(*s).heap_max as usize] = n as c_int;
        (*s).heap_max -= 1;
        (*s).heap[(*s).heap_max as usize] = m as c_int;
        (*tree.add(node)).fc.freq = (*tree.add(n)).fc.freq.wrapping_add((*tree.add(m)).fc.freq);
        (*s).depth[node] = (*s).depth[n].max((*s).depth[m]) + 1;
        (*tree.add(n)).dl.dad = node as u16;
        (*tree.add(m)).dl.dad = node as u16;
        (*s).heap[1] = node as c_int;
        node += 1;
        pqdownheap_raw(s, tree, 1);
        if (*s).heap_len < 2 {
            break;
        }
    }
    (*s).heap_max -= 1;
    (*s).heap[(*s).heap_max as usize] = (*s).heap[1];
    gen_bitlen_raw(s, tree, max_code as usize, desc);
    let counts = (*s).bl_count;
    gen_codes(tree, max_code as usize, &counts);
}

// These helpers borrow only the heap or scalar fields they use, since the
// tree being built is itself part of the state.
unsafe fn pqdownheap_raw(s: *mut deflate_state, tree: *const ct_data, mut k: usize) {
    let v = (*s).heap[k];
    let mut j = k << 1;
    let end = (*s).heap_len as usize;
    let depth = &(*s).depth;
    let less = |a: c_int, b: c_int| {
        let a = a as usize;
        let b = b as usize;
        let af = (*tree.add(a)).fc.freq;
        let bf = (*tree.add(b)).fc.freq;
        af < bf || (af == bf && depth[a] <= depth[b])
    };
    while j <= end {
        if j < end && less((*s).heap[j + 1], (*s).heap[j]) {
            j += 1;
        }
        if less(v, (*s).heap[j]) {
            break;
        }
        (*s).heap[k] = (*s).heap[j];
        k = j;
        j <<= 1;
    }
    (*s).heap[k] = v;
}

unsafe fn gen_bitlen_raw(
    s: *mut deflate_state,
    tree: *mut ct_data,
    max_code: usize,
    desc: &static_tree_desc,
) {
    let limit = desc.max_length as usize;
    let heap = &(*s).heap;
    let counts = &mut (*s).bl_count;
    let opt_len = &mut (*s).opt_len;
    let static_len = &mut (*s).static_len;
    let root = (*s).heap_max as usize;
    counts.fill(0);
    (*tree.add(heap[root] as usize)).dl.len = 0;
    let mut overflow = 0;
    for &idx in &heap[root + 1..] {
        let n = idx as usize;
        let entry = tree.add(n);
        let parent = (*entry).dl.dad as usize;
        let mut len = (*tree.add(parent)).dl.len as usize + 1;
        if len > limit {
            len = limit;
            overflow += 1;
        }
        (*entry).dl.len = len as u16;
        if n <= max_code {
            counts[len] += 1;
            let extra = if n >= desc.extra_base as usize {
                *desc.extra_bits.add(n - desc.extra_base as usize) as uLong
            } else {
                0
            };
            let freq = (*entry).fc.freq as uLong;
            *opt_len = opt_len.wrapping_add(freq * (len as uLong + extra));
            if !desc.static_tree.is_null() {
                let fixed = (*desc.static_tree.add(n)).dl.len as uLong;
                *static_len = static_len.wrapping_add(freq * (fixed + extra));
            }
        }
    }
    if overflow == 0 {
        return;
    }
    while overflow > 0 {
        let mut len = limit - 1;
        while counts[len] == 0 {
            len -= 1;
        }
        counts[len] -= 1;
        counts[len + 1] += 2;
        counts[limit] -= 1;
        overflow -= 2;
    }
    let mut h = HEAP_SIZE;
    for len in (1..=limit).rev() {
        let mut count = counts[len];
        while count != 0 {
            h -= 1;
            let n = heap[h] as usize;
            if n > max_code {
                continue;
            }
            let entry = tree.add(n);
            let old = (*entry).dl.len;
            if len as u16 != old {
                let delta = (len as uLong).wrapping_sub(old as uLong);
                *opt_len = opt_len.wrapping_add(delta.wrapping_mul((*entry).fc.freq as uLong));
                (*entry).dl.len = len as u16;
            }
            count -= 1;
        }
    }
}

unsafe fn walk_tree(
    tree: *const ct_data,
    max_code: usize,
    mut emit: impl FnMut(usize, u16, c_int),
) {
    let mut prev = -1;
    let mut next = (*tree).dl.len as c_int;
    let (mut max_count, mut min_count) = if next == 0 { (138, 3) } else { (7, 4) };
    let mut count = 0;
    for n in 0..=max_code {
        let cur = next;
        next = (*tree.add(n + 1)).dl.len as c_int;
        count += 1;
        if count < max_count && cur == next {
            continue;
        }
        if count < min_count {
            for _ in 0..count {
                emit(cur as usize, 0, 0);
            }
        } else if cur != 0 {
            if cur != prev {
                emit(cur as usize, 0, 0);
                count -= 1;
            }
            emit(16, (count - 3) as u16, 2);
        } else if count <= 10 {
            emit(17, (count - 3) as u16, 3);
        } else {
            emit(18, (count - 11) as u16, 7);
        }
        count = 0;
        prev = cur;
        (max_count, min_count) = if next == 0 {
            (138, 3)
        } else if cur == next {
            (6, 3)
        } else {
            (7, 4)
        };
    }
}

unsafe fn build_bl_tree(s: *mut deflate_state) -> usize {
    for (kind, max) in [
        (TreeKind::Literal, (*s).l_desc.max_code as usize),
        (TreeKind::Distance, (*s).d_desc.max_code as usize),
    ] {
        let tree = tree_ptr(s, kind);
        (*tree.add(max + 1)).dl.len = 0xffff;
        walk_tree(tree, max, |code, _, _| {
            let entry = &mut (*s).bl_tree[code];
            entry.fc.freq = entry.fc.freq.wrapping_add(1);
        });
    }
    build_tree(s, TreeKind::BitLength);
    let mut index = BL_CODES - 1;
    while index >= 3 && (*s).bl_tree[BL_ORDER[index]].dl.len == 0 {
        index -= 1;
    }
    (*s).opt_len = (*s).opt_len.wrapping_add((3 * (index + 1) + 14) as uLong);
    index + 1
}

unsafe fn send_all_trees(s: &mut deflate_state, blcodes: usize) {
    let lmax = s.l_desc.max_code as usize;
    let dmax = s.d_desc.max_code as usize;
    send_bits(s, (lmax - 256) as u16, 5);
    send_bits(s, dmax as u16, 5);
    send_bits(s, (blcodes - 4) as u16, 4);
    for &index in &BL_ORDER[..blcodes] {
        let len = s.bl_tree[index].dl.len;
        send_bits(s, len, 3);
    }
    let mut runs = [(0usize, 0u16, 0i32); L_CODES + D_CODES];
    let mut count = 0;
    for (tree, max) in [(s.dyn_ltree.as_ptr(), lmax), (s.dyn_dtree.as_ptr(), dmax)] {
        walk_tree(tree, max, |code, value, bits| {
            runs[count] = (code, value, bits);
            count += 1;
        });
    }
    for &(code, value, bits) in &runs[..count] {
        let entry = s.bl_tree[code];
        send_code(s, entry);
        if bits != 0 {
            send_bits(s, value, bits);
        }
    }
}

unsafe fn tr_stored_block(s: &mut deflate_state, buf: *const u8, stored_len: uLong, last: bool) {
    send_bits(s, last as u16, 3);
    bi_windup(s);
    put_short(s, stored_len as u16);
    put_short(s, !(stored_len as u16));
    if stored_len != 0 {
        ptr::copy_nonoverlapping(buf, s.pending_buf.add(s.pending as usize), stored_len as usize);
        s.pending += stored_len;
    }
}

unsafe fn tr_align(s: &mut deflate_state) {
    send_bits(s, 2, 3);
    send_code(s, STATIC_LTREE[END_BLOCK]);
    tr_flush_bits(s);
}

unsafe fn compress_block(s: &mut deflate_state, fixed: bool) {
    let mut sx = 0usize;
    while sx < s.sym_next as usize {
        let sym = s.sym_buf.add(sx);
        let dist = u16::from_le_bytes([*sym, *sym.add(1)]) as uInt;
        let lc = *sym.add(2) as usize;
        sx += 3;
        if dist == 0 {
            let entry = if fixed { STATIC_LTREE[lc] } else { s.dyn_ltree[lc] };
            send_code(s, entry);
        } else {
            let lcode = LENGTH_CODE[lc] as usize;
            let li = lcode + END_BLOCK + 1;
            let entry = if fixed { STATIC_LTREE[li] } else { s.dyn_ltree[li] };
            send_code(s, entry);
            if EXTRA_LBITS[lcode] != 0 {
                send_bits(s, lc as u16 - BASE_LENGTH[lcode], EXTRA_LBITS[lcode]);
            }
            let dist = dist - 1;
            let dcode = dist_code(dist);
            let entry = if fixed { STATIC_DTREE[dcode] } else { s.dyn_dtree[dcode] };
            send_code(s, entry);
            if EXTRA_DBITS[dcode] != 0 {
                send_bits(s, dist as u16 - BASE_DIST[dcode], EXTRA_DBITS[dcode]);
            }
        }
    }
    let end = if fixed { STATIC_LTREE[END_BLOCK] } else { s.dyn_ltree[END_BLOCK] };
    send_code(s, end);
}

unsafe fn detect_data_type(s: &deflate_state) -> c_int {
    for n in 0..32 {
        if (0xf3ffc07fu32 >> n) & 1 != 0 && s.dyn_ltree[n].fc.freq != 0 {
            return 0;
        }
    }
    if [9, 10, 13].into_iter().chain(32..256).any(|n| s.dyn_ltree[n].fc.freq != 0) {
        1
    } else {
        0
    }
}

unsafe fn tr_flush_block(s: &mut deflate_state, buf: *const u8, stored_len: uLong, last: bool) {
    let mut blcodes = 0;
    let (mut opt_bytes, fixed_bytes);
    if s.level > 0 {
        if (*s.strm).data_type == 2 {
            (*s.strm).data_type = detect_data_type(s);
        }
        build_tree(s, TreeKind::Literal);
        build_tree(s, TreeKind::Distance);
        blcodes = build_bl_tree(s);
        opt_bytes = (s.opt_len + 10) >> 3;
        fixed_bytes = (s.static_len + 10) >> 3;
        if fixed_bytes <= opt_bytes || s.strategy == 4 {
            opt_bytes = fixed_bytes;
        }
    } else {
        opt_bytes = stored_len + 5;
        fixed_bytes = opt_bytes;
    }
    if stored_len + 4 <= opt_bytes && !buf.is_null() {
        tr_stored_block(s, buf, stored_len, last);
    } else if fixed_bytes == opt_bytes {
        send_bits(s, 2 + last as u16, 3);
        compress_block(s, true);
    } else {
        send_bits(s, 4 + last as u16, 3);
        send_all_trees(s, blcodes);
        compress_block(s, false);
    }
    init_block(s);
    if last {
        bi_windup(s);
    }
}

unsafe fn tally(s: &mut deflate_state, dist: uInt, lc: u8) -> bool {
    let p = s.sym_buf.add(s.sym_next as usize);
    let [lo, hi] = (dist as u16).to_le_bytes();
    p.write(lo);
    p.add(1).write(hi);
    p.add(2).write(lc);
    s.sym_next += 3;
    if dist == 0 {
        let node = &mut s.dyn_ltree[lc as usize];
        node.fc.freq = node.fc.freq.wrapping_add(1);
    } else {
        let lit = &mut s.dyn_ltree[LENGTH_CODE[lc as usize] as usize + END_BLOCK + 1];
        lit.fc.freq = lit.fc.freq.wrapping_add(1);
        let entry = &mut s.dyn_dtree[dist_code(dist - 1)];
        entry.fc.freq = entry.fc.freq.wrapping_add(1);
    }
    s.sym_next == s.sym_end
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Engine {
    Stored,
    Fast,
    Slow,
}

struct Config {
    good: uInt,
    lazy: uInt,
    nice: c_int,
    chain: uInt,
    engine: Engine,
}

const fn config(good: uInt, lazy: uInt, nice: c_int, chain: uInt, engine: Engine) -> Config {
    Config { good, lazy, nice, chain, engine }
}

static CONFIG: [Config; 10] = [
    config(0, 0, 0, 0, Engine::Stored),
    config(4, 4, 8, 4, Engine::Fast),
    config(4, 5, 16, 8, Engine::Fast),
    config(4, 6, 32, 32, Engine::Fast),
    config(4, 4, 16, 16, Engine::Slow),
    config(8, 16, 32, 32, Engine::Slow),
    config(8, 16, 128, 128, Engine::Slow),
    config(8, 32, 128, 256, Engine::Slow),
    config(32, 128, 258, 1024, Engine::Slow),
    config(32, 258, 258, 4096, Engine::Slow),
];

fn apply_config(s: &mut deflate_state) {
    let c = &CONFIG[s.level as usize];
    s.good_match = c.good;
    s.max_lazy_match = c.lazy;
    s.nice_match = c.nice;
    s.max_chain_length = c.chain;
}

unsafe fn clear_hash(s: &mut deflate_state) {
    ptr::write_bytes(s.head, 0, s.hash_size as usize);
    s.slid = 0;
}

unsafe fn slide_hash(s: &mut deflate_state) {
    for (base, count) in [(s.head, s.hash_size), (s.prev, s.w_size)] {
        for i in 0..count as usize {
            let p = base.add(i);
            // A slot not yet written by insert_string cannot be in a live
            // chain. Such slots are initialized before the first slide.
            let n = *p as uInt;
            p.write(n.saturating_sub(s.w_size) as u16);
        }
    }
    s.slid = 1;
}

unsafe fn read_buf(strm: z_streamp, dest: *mut u8, size: uInt, wrap: c_int) -> uInt {
    let len = (*strm).avail_in.min(size);
    if len == 0 {
        return 0;
    }
    (*strm).avail_in -= len;
    ptr::copy_nonoverlapping((*strm).next_in, dest, len as usize);
    match wrap {
        1 => (*strm).adler = adler32((*strm).adler, dest, len as usize),
        2 => (*strm).adler = crc32((*strm).adler, dest, len as usize),
        _ => {}
    }
    (*strm).next_in = (*strm).next_in.add(len as usize);
    (*strm).total_in = (*strm).total_in.wrapping_add(len as uLong);
    len
}

fn update_hash(s: &deflate_state, h: uInt, byte: u8) -> uInt {
    ((h << s.hash_shift) ^ byte as uInt) & s.hash_mask
}

unsafe fn seed_hash(s: &mut deflate_state, pos: uInt) {
    let p = s.window.add(pos as usize);
    s.ins_h = update_hash(s, *p as uInt, *p.add(1));
}

unsafe fn insert_string(s: &mut deflate_state, pos: uInt) -> uInt {
    s.ins_h = update_hash(s, s.ins_h, *s.window.add(pos as usize + 2));
    let head = s.head.add(s.ins_h as usize);
    let previous = *head;
    s.prev.add((pos & s.w_mask) as usize).write(previous);
    head.write(pos as u16);
    previous as uInt
}

unsafe fn fill_window(s: &mut deflate_state) {
    let wsize = s.w_size;
    loop {
        let mut more = (s.window_size - s.lookahead as uLong - s.strstart as uLong) as uInt;
        if s.strstart >= wsize + (wsize - MIN_LOOKAHEAD) {
            ptr::copy(
                s.window.add(wsize as usize),
                s.window,
                (wsize - more) as usize,
            );
            s.match_start = s.match_start.wrapping_sub(wsize);
            s.strstart -= wsize;
            s.block_start -= wsize as c_long;
            s.insert = s.insert.min(s.strstart);
            slide_hash(s);
            more += wsize;
        }
        if (*s.strm).avail_in == 0 {
            break;
        }
        let dest = s.window.add((s.strstart + s.lookahead) as usize);
        let n = read_buf(s.strm, dest, more, s.wrap);
        s.lookahead += n;
        if s.lookahead + s.insert >= MIN_MATCH {
            let mut pos = s.strstart - s.insert;
            seed_hash(s, pos);
            while s.insert != 0 {
                insert_string(s, pos);
                pos += 1;
                s.insert -= 1;
                if s.lookahead + s.insert < MIN_MATCH {
                    break;
                }
            }
        }
        if s.lookahead >= MIN_LOOKAHEAD || (*s.strm).avail_in == 0 {
            break;
        }
    }
    if s.high_water < s.window_size {
        let curr = s.strstart as uLong + s.lookahead as uLong;
        let end = (curr + MAX_MATCH as uLong).min(s.window_size);
        if s.high_water < end {
            let start = curr.max(s.high_water);
            ptr::write_bytes(s.window.add(start as usize), 0, (end - start) as usize);
            s.high_water = end;
        }
    }
}

unsafe fn flush_pending(s: &mut deflate_state) {
    tr_flush_bits(s);
    let strm = s.strm;
    let len = s.pending.min((*strm).avail_out as uLong);
    if len == 0 {
        return;
    }
    ptr::copy_nonoverlapping(s.pending_out, (*strm).next_out, len as usize);
    (*strm).next_out = (*strm).next_out.add(len as usize);
    s.pending_out = s.pending_out.add(len as usize);
    (*strm).total_out = (*strm).total_out.wrapping_add(len);
    (*strm).avail_out -= len as uInt;
    s.pending -= len;
    if s.pending == 0 {
        s.pending_out = s.pending_buf;
    }
}

unsafe fn flush_block(s: &mut deflate_state, last: bool) {
    let buf = if s.block_start >= 0 {
        s.window.add(s.block_start as usize) as *const u8
    } else {
        ptr::null()
    };
    let len = (s.strstart as c_long - s.block_start) as uLong;
    tr_flush_block(s, buf, len, last);
    s.block_start = s.strstart as c_long;
    flush_pending(s);
}

unsafe fn longest_match(s: &mut deflate_state, mut cur: uInt) -> uInt {
    let mut chain = s.max_chain_length;
    let scan = s.window.add(s.strstart as usize);
    let mut best = s.prev_length;
    let nice = (s.nice_match as uInt).min(s.lookahead);
    let limit = s.strstart.saturating_sub(s.w_size - MIN_LOOKAHEAD);
    if s.prev_length >= s.good_match {
        chain >>= 2;
    }
    loop {
        let candidate = s.window.add(cur as usize);
        if *candidate.add(best as usize) == *scan.add(best as usize)
            && *candidate.add(best as usize - 1) == *scan.add(best as usize - 1)
            && *candidate == *scan
            && *candidate.add(1) == *scan.add(1)
        {
            let mut len = 2;
            while len < MAX_MATCH && *scan.add(len as usize) == *candidate.add(len as usize) {
                len += 1;
            }
            if len > best {
                s.match_start = cur;
                best = len;
                if len >= nice {
                    break;
                }
            }
        }
        cur = *s.prev.add((cur & s.w_mask) as usize) as uInt;
        if cur <= limit {
            break;
        }
        chain = chain.wrapping_sub(1);
        if chain == 0 {
            break;
        }
    }
    best.min(s.lookahead)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BlockState {
    NeedMore,
    BlockDone,
    FinishStarted,
    FinishDone,
}

use BlockState::{BlockDone, FinishDone, FinishStarted, NeedMore};

unsafe fn end_compressed_block(s: &mut deflate_state, flush: c_int) -> BlockState {
    if flush == Z_FINISH {
        flush_block(s, true);
        if (*s.strm).avail_out == 0 && (s.pending != 0 || s.wrap != 0) {
            FinishStarted
        } else {
            FinishDone
        }
    } else {
        if s.sym_next != 0 {
            flush_block(s, false);
            if (*s.strm).avail_out == 0 {
                return NeedMore;
            }
        }
        BlockDone
    }
}

unsafe fn deflate_fast(s: &mut deflate_state, flush: c_int) -> BlockState {
    loop {
        if s.lookahead < MIN_LOOKAHEAD {
            fill_window(s);
            if s.lookahead < MIN_LOOKAHEAD && flush == Z_NO_FLUSH {
                return NeedMore;
            }
            if s.lookahead == 0 {
                break;
            }
        }
        let head = if s.lookahead >= MIN_MATCH { insert_string(s, s.strstart) } else { 0 };
        if head != 0 && s.strstart - head <= s.w_size - MIN_LOOKAHEAD {
            s.match_length = longest_match(s, head);
        }
        let full;
        if s.match_length >= MIN_MATCH {
            full = tally(s, s.strstart - s.match_start, (s.match_length - MIN_MATCH) as u8);
            s.lookahead -= s.match_length;
            if s.match_length <= s.max_lazy_match && s.lookahead >= MIN_MATCH {
                s.match_length -= 1;
                while s.match_length != 0 {
                    s.strstart += 1;
                    insert_string(s, s.strstart);
                    s.match_length -= 1;
                }
                s.strstart += 1;
            } else {
                s.strstart += s.match_length;
                s.match_length = 0;
                seed_hash(s, s.strstart);
            }
        } else {
            full = tally(s, 0, *s.window.add(s.strstart as usize));
            s.lookahead -= 1;
            s.strstart += 1;
        }
        if full {
            flush_block(s, false);
            if (*s.strm).avail_out == 0 {
                return NeedMore;
            }
        }
    }
    s.insert = s.strstart.min(MIN_MATCH - 1);
    end_compressed_block(s, flush)
}

unsafe fn deflate_slow(s: &mut deflate_state, flush: c_int) -> BlockState {
    loop {
        if s.lookahead < MIN_LOOKAHEAD {
            fill_window(s);
            if s.lookahead < MIN_LOOKAHEAD && flush == Z_NO_FLUSH {
                return NeedMore;
            }
            if s.lookahead == 0 {
                break;
            }
        }
        let head = if s.lookahead >= MIN_MATCH { insert_string(s, s.strstart) } else { 0 };
        s.prev_length = s.match_length;
        s.prev_match = s.match_start;
        s.match_length = MIN_MATCH - 1;
        if head != 0
            && s.prev_length < s.max_lazy_match
            && s.strstart - head <= s.w_size - MIN_LOOKAHEAD
        {
            s.match_length = longest_match(s, head);
            if s.match_length <= 5
                && (s.strategy == 1
                    || (s.match_length == MIN_MATCH && s.strstart.wrapping_sub(s.match_start) > 4096))
            {
                s.match_length = MIN_MATCH - 1;
            }
        }
        if s.prev_length >= MIN_MATCH && s.match_length <= s.prev_length {
            let max_insert = s.strstart + s.lookahead - MIN_MATCH;
            let full = tally(
                s,
                s.strstart.wrapping_sub(1).wrapping_sub(s.prev_match),
                (s.prev_length - MIN_MATCH) as u8,
            );
            s.lookahead -= s.prev_length - 1;
            s.prev_length -= 2;
            while s.prev_length != 0 {
                s.strstart += 1;
                if s.strstart <= max_insert {
                    insert_string(s, s.strstart);
                }
                s.prev_length -= 1;
            }
            s.match_available = 0;
            s.match_length = MIN_MATCH - 1;
            s.strstart += 1;
            if full {
                flush_block(s, false);
                if (*s.strm).avail_out == 0 {
                    return NeedMore;
                }
            }
        } else if s.match_available != 0 {
            if tally(s, 0, *s.window.add(s.strstart as usize - 1)) {
                flush_block(s, false);
            }
            s.strstart += 1;
            s.lookahead -= 1;
            if (*s.strm).avail_out == 0 {
                return NeedMore;
            }
        } else {
            s.match_available = 1;
            s.strstart += 1;
            s.lookahead -= 1;
        }
    }
    if s.match_available != 0 {
        tally(s, 0, *s.window.add(s.strstart as usize - 1));
        s.match_available = 0;
    }
    s.insert = s.strstart.min(MIN_MATCH - 1);
    end_compressed_block(s, flush)
}

unsafe fn deflate_literal_or_rle(s: &mut deflate_state, flush: c_int, rle: bool) -> BlockState {
    let threshold = if rle { MAX_MATCH } else { 0 };
    loop {
        if s.lookahead <= threshold {
            fill_window(s);
            if s.lookahead <= threshold && flush == Z_NO_FLUSH {
                return NeedMore;
            }
            if s.lookahead == 0 {
                break;
            }
        }
        s.match_length = 0;
        let scan = s.window.add(s.strstart as usize);
        if rle && s.lookahead >= MIN_MATCH && s.strstart != 0 {
            let prev = *scan.sub(1);
            let limit = s.lookahead.min(MAX_MATCH);
            let mut len = 0;
            while len < limit && *scan.add(len as usize) == prev {
                len += 1;
            }
            if len >= MIN_MATCH {
                s.match_length = len;
            }
        }
        let full = if s.match_length >= MIN_MATCH {
            let full = tally(s, 1, (s.match_length - MIN_MATCH) as u8);
            s.lookahead -= s.match_length;
            s.strstart += s.match_length;
            s.match_length = 0;
            full
        } else {
            let full = tally(s, 0, *scan);
            s.lookahead -= 1;
            s.strstart += 1;
            full
        };
        if full {
            flush_block(s, false);
            if (*s.strm).avail_out == 0 {
                return NeedMore;
            }
        }
    }
    s.insert = 0;
    end_compressed_block(s, flush)
}

unsafe fn advance_out(strm: z_streamp, len: uInt) {
    (*strm).next_out = (*strm).next_out.add(len as usize);
    (*strm).avail_out -= len;
    (*strm).total_out = (*strm).total_out.wrapping_add(len as uLong);
}

unsafe fn deflate_stored(s: &mut deflate_state, flush: c_int) -> BlockState {
    let strm = s.strm;
    let min_block = (s.pending_buf_size - 5).min(s.w_size as uLong) as uInt;
    let mut last = false;
    let input_before = (*strm).avail_in;
    loop {
        let overhead = (s.bi_valid as uInt + 42) >> 3;
        if (*strm).avail_out < overhead {
            break;
        }
        let have = (*strm).avail_out - overhead;
        let mut left = (s.strstart as c_long - s.block_start) as uInt;
        let mut len = 65535;
        if left < len && (*strm).avail_in < len - left {
            len = left + (*strm).avail_in;
        }
        len = len.min(have);
        let all = len >= left && len - left == (*strm).avail_in;
        if len < min_block && ((len == 0 && flush != Z_FINISH) || flush == Z_NO_FLUSH || !all) {
            break;
        }
        last = flush == Z_FINISH && all;
        tr_stored_block(s, ptr::null(), 0, last);
        let header = s.pending_buf.add(s.pending as usize - 4);
        let [lo, hi] = (len as u16).to_le_bytes();
        header.write(lo);
        header.add(1).write(hi);
        header.add(2).write(!lo);
        header.add(3).write(!hi);
        flush_pending(s);
        if left != 0 {
            left = left.min(len);
            if left != 0 {
                ptr::copy_nonoverlapping(
                    s.window.add(s.block_start as usize),
                    (*strm).next_out,
                    left as usize,
                );
                advance_out(strm, left);
                s.block_start += left as c_long;
                len -= left;
            }
        }
        if len != 0 {
            read_buf(strm, (*strm).next_out, len, s.wrap);
            advance_out(strm, len);
        }
        if last {
            break;
        }
    }
    let used = input_before - (*strm).avail_in;
    if used != 0 {
        if used >= s.w_size {
            s.matches = 2;
            ptr::copy_nonoverlapping(
                (*strm).next_in.sub(s.w_size as usize),
                s.window,
                s.w_size as usize,
            );
            s.strstart = s.w_size;
            s.insert = s.strstart;
        } else {
            if s.window_size - s.strstart as uLong <= used as uLong {
                s.strstart -= s.w_size;
                ptr::copy(s.window.add(s.w_size as usize), s.window, s.strstart as usize);
                if s.matches < 2 {
                    s.matches += 1;
                }
                s.insert = s.insert.min(s.strstart);
            }
            ptr::copy_nonoverlapping(
                (*strm).next_in.sub(used as usize),
                s.window.add(s.strstart as usize),
                used as usize,
            );
            s.strstart += used;
            s.insert += used.min(s.w_size - s.insert);
        }
        s.block_start = s.strstart as c_long;
    }
    s.high_water = s.high_water.max(s.strstart as uLong);
    if last {
        s.bi_used = 8;
        return FinishDone;
    }
    if flush != Z_NO_FLUSH
        && flush != Z_FINISH
        && (*strm).avail_in == 0
        && s.strstart as c_long == s.block_start
    {
        return BlockDone;
    }
    let mut have = (s.window_size - s.strstart as uLong) as uInt;
    if (*strm).avail_in > have && s.block_start >= s.w_size as c_long {
        s.block_start -= s.w_size as c_long;
        s.strstart -= s.w_size;
        ptr::copy(s.window.add(s.w_size as usize), s.window, s.strstart as usize);
        if s.matches < 2 {
            s.matches += 1;
        }
        have += s.w_size;
        s.insert = s.insert.min(s.strstart);
    }
    have = have.min((*strm).avail_in);
    if have != 0 {
        read_buf(strm, s.window.add(s.strstart as usize), have, s.wrap);
        s.strstart += have;
        s.insert += have.min(s.w_size - s.insert);
    }
    s.high_water = s.high_water.max(s.strstart as uLong);
    let overhead = (s.bi_valid as uInt + 42) >> 3;
    have = (s.pending_buf_size - overhead as uLong).min(65535) as uInt;
    let min_block = have.min(s.w_size);
    let left = (s.strstart as c_long - s.block_start) as uInt;
    if left >= min_block
        || ((left != 0 || flush == Z_FINISH)
            && flush != Z_NO_FLUSH
            && (*strm).avail_in == 0
            && left <= have)
    {
        let len = left.min(have);
        last = flush == Z_FINISH && (*strm).avail_in == 0 && len == left;
        let buf = s.window.add(s.block_start as usize);
        tr_stored_block(s, buf, len as uLong, last);
        s.block_start += len as c_long;
        flush_pending(s);
    }
    if last {
        s.bi_used = 8;
        FinishStarted
    } else {
        NeedMore
    }
}

unsafe fn checked_state(strm: z_streamp) -> *mut deflate_state {
    if strm.is_null() || (*strm).zalloc.is_none() || (*strm).zfree.is_none() {
        return null_mut();
    }
    let s = (*strm).state;
    if s.is_null()
        || (*s).strm != strm
        || !matches!(
            (*s).status,
            INIT_STATE | GZIP_STATE | EXTRA_STATE | NAME_STATE | COMMENT_STATE | HCRC_STATE
                | BUSY_STATE | FINISH_STATE
        )
    {
        null_mut()
    } else {
        s
    }
}

unsafe fn alloc_bytes(strm: z_streamp, items: uInt, size: uInt) -> *mut c_void {
    ((*strm).zalloc.unwrap_unchecked())((*strm).opaque, items, size)
}

unsafe fn alloc_work(strm: z_streamp, s: *mut deflate_state) -> bool {
    (*s).window = alloc_bytes(strm, (*s).w_size, 2).cast();
    (*s).prev = alloc_bytes(strm, (*s).w_size, size_of::<u16>() as uInt).cast();
    (*s).head = alloc_bytes(strm, (*s).hash_size, size_of::<u16>() as uInt).cast();
    (*s).pending_buf = alloc_bytes(strm, (*s).lit_bufsize, 4).cast();
    !((*s).window.is_null()
        || (*s).prev.is_null()
        || (*s).head.is_null()
        || (*s).pending_buf.is_null())
}

unsafe fn free_state(strm: z_streamp, s: *mut deflate_state) {
    for p in [
        (*s).pending_buf.cast::<c_void>(),
        (*s).head.cast(),
        (*s).prev.cast(),
        (*s).window.cast(),
    ] {
        if !p.is_null() {
            ((*strm).zfree.unwrap_unchecked())((*strm).opaque, p);
        }
    }
    ((*strm).zfree.unwrap_unchecked())((*strm).opaque, s.cast());
}

#[no_mangle]
pub unsafe extern "C" fn deflateInit_(
    strm: z_streamp,
    level: c_int,
    version: *const c_char,
    stream_size: c_int,
) -> c_int {
    deflateInit2_(strm, level, 8, 15, 8, 0, version, stream_size)
}

#[no_mangle]
pub unsafe extern "C" fn deflateInit2_(
    strm: z_streamp,
    mut level: c_int,
    method: c_int,
    mut window_bits: c_int,
    mem_level: c_int,
    strategy: c_int,
    version: *const c_char,
    stream_size: c_int,
) -> c_int {
    if version.is_null() || *version as u8 != VERSION[0] || stream_size != size_of::<z_stream>() as c_int {
        return Z_VERSION_ERROR;
    }
    if strm.is_null() {
        return Z_STREAM_ERROR;
    }
    (*strm).msg = null_mut();
    if (*strm).zalloc.is_none() {
        (*strm).zalloc = Some(default_alloc);
        (*strm).opaque = null_mut();
    }
    if (*strm).zfree.is_none() {
        (*strm).zfree = Some(default_free);
    }
    if level == -1 {
        level = 6;
    }
    let mut wrap = 1;
    if window_bits < 0 {
        if window_bits < -15 {
            return Z_STREAM_ERROR;
        }
        wrap = 0;
        window_bits = -window_bits;
    } else if window_bits > 15 {
        wrap = 2;
        window_bits -= 16;
    }
    if !(1..=9).contains(&mem_level)
        || method != 8
        || !(8..=15).contains(&window_bits)
        || !(0..=9).contains(&level)
        || !(0..=4).contains(&strategy)
        || (window_bits == 8 && wrap != 1)
    {
        return Z_STREAM_ERROR;
    }
    if window_bits == 8 {
        window_bits = 9;
    }
    let s = alloc_bytes(strm, 1, size_of::<deflate_state>() as uInt).cast::<deflate_state>();
    if s.is_null() {
        return Z_MEM_ERROR;
    }
    ptr::write_bytes(s, 0, 1);
    (*strm).state = s;
    (*s).strm = strm;
    (*s).status = INIT_STATE;
    (*s).wrap = wrap;
    (*s).w_bits = window_bits as uInt;
    (*s).w_size = 1 << (*s).w_bits;
    (*s).w_mask = (*s).w_size - 1;
    (*s).hash_bits = mem_level as uInt + 7;
    (*s).hash_size = 1 << (*s).hash_bits;
    (*s).hash_mask = (*s).hash_size - 1;
    (*s).hash_shift = ((*s).hash_bits + MIN_MATCH - 1) / MIN_MATCH;
    (*s).lit_bufsize = 1 << (mem_level + 6);
    let allocated = alloc_work(strm, s);
    (*s).pending_buf_size = (*s).lit_bufsize as uLong * 4;
    if !allocated {
        (*s).status = FINISH_STATE;
        set_error(strm, Z_MEM_ERROR);
        deflateEnd(strm);
        return Z_MEM_ERROR;
    }
    ptr::write_bytes((*s).prev, 0, (*s).w_size as usize);
    (*s).sym_buf = (*s).pending_buf.add((*s).lit_bufsize as usize);
    (*s).sym_end = ((*s).lit_bufsize - 1) * 3;
    (*s).level = level;
    (*s).strategy = strategy;
    (*s).method = method as Byte;
    deflateReset(strm)
}

#[no_mangle]
pub unsafe extern "C" fn deflateEnd(strm: z_streamp) -> c_int {
    let s = checked_state(strm);
    if s.is_null() {
        return Z_STREAM_ERROR;
    }
    let status = (*s).status;
    free_state(strm, s);
    (*strm).state = null_mut();
    if status == BUSY_STATE { Z_DATA_ERROR } else { Z_OK }
}

#[no_mangle]
pub unsafe extern "C" fn deflateResetKeep(strm: z_streamp) -> c_int {
    let s = checked_state(strm);
    if s.is_null() {
        return Z_STREAM_ERROR;
    }
    (*strm).total_in = 0;
    (*strm).total_out = 0;
    (*strm).msg = null_mut();
    (*strm).data_type = 2;
    let s = &mut *s;
    s.pending = 0;
    s.pending_out = s.pending_buf;
    if s.wrap < 0 {
        s.wrap = -s.wrap;
    }
    s.status = if s.wrap == 2 { GZIP_STATE } else { INIT_STATE };
    (*strm).adler = if s.wrap == 2 { 0 } else { 1 };
    s.last_flush = -2;
    s.gzhead = null_mut();
    let matches = if s.level == 0 { s.matches } else { 0 };
    tr_init(s);
    s.matches = matches;
    s.block_start = s.strstart as c_long;
    s.lookahead = 0;
    s.match_length = MIN_MATCH - 1;
    s.prev_length = MIN_MATCH - 1;
    s.match_available = 0;
    Z_OK
}

#[no_mangle]
pub unsafe extern "C" fn deflateReset(strm: z_streamp) -> c_int {
    let ret = deflateResetKeep(strm);
    if ret == Z_OK {
        let s = &mut *(*strm).state;
        s.window_size = 2 * s.w_size as uLong;
        clear_hash(s);
        s.matches = 0;
        apply_config(s);
        s.strstart = 0;
        s.block_start = 0;
        s.lookahead = 0;
        s.insert = 0;
        s.match_length = MIN_MATCH - 1;
        s.prev_length = MIN_MATCH - 1;
        s.match_available = 0;
        s.ins_h = 0;
    }
    ret
}

#[no_mangle]
pub unsafe extern "C" fn deflateCopy(dest: z_streamp, source: z_streamp) -> c_int {
    if dest.is_null() {
        return Z_STREAM_ERROR;
    }
    let ss = checked_state(source);
    if ss.is_null() {
        (*dest).state = null_mut();
        return Z_STREAM_ERROR;
    }
    let ds = alloc_bytes(source, 1, size_of::<deflate_state>() as uInt).cast::<deflate_state>();
    if ds.is_null() {
        (*dest).state = null_mut();
        return Z_MEM_ERROR;
    }
    ptr::copy_nonoverlapping(ss, ds, 1);
    if !alloc_work(source, ds) {
        free_state(source, ds);
        (*dest).state = null_mut();
        return Z_MEM_ERROR;
    }
    ptr::copy(source, dest, 1);
    (*dest).state = ds;
    (*ds).strm = dest;
    ptr::copy_nonoverlapping((*ss).window, (*ds).window, (*ss).high_water as usize);
    let written = (*ss).strstart.wrapping_sub((*ss).insert);
    let prev_count = if (*ss).slid != 0 { (*ds).w_size } else { written.min((*ds).w_size) };
    ptr::copy_nonoverlapping((*ss).prev, (*ds).prev, prev_count as usize);
    ptr::write_bytes(
        (*ds).prev.add(prev_count as usize),
        0,
        ((*ds).w_size - prev_count) as usize,
    );
    ptr::copy_nonoverlapping((*ss).head, (*ds).head, (*ds).hash_size as usize);
    let offset = (*ss).pending_out.offset_from((*ss).pending_buf) as usize;
    (*ds).pending_out = (*ds).pending_buf.add(offset);
    ptr::copy_nonoverlapping((*ss).pending_out, (*ds).pending_out, (*ss).pending as usize);
    (*ds).sym_buf = (*ds).pending_buf.add((*ds).lit_bufsize as usize);
    ptr::copy_nonoverlapping((*ss).sym_buf, (*ds).sym_buf, (*ss).sym_next as usize);
    bind_trees(ds);
    Z_OK
}

#[no_mangle]
pub unsafe extern "C" fn deflateSetDictionary(
    strm: z_streamp,
    mut dictionary: *const Byte,
    mut dict_length: uInt,
) -> c_int {
    let s = checked_state(strm);
    if s.is_null() || dictionary.is_null() {
        return Z_STREAM_ERROR;
    }
    let s = &mut *s;
    let wrap = s.wrap;
    if wrap == 2
        || (wrap == 1 && s.status != INIT_STATE)
        || s.lookahead != 0
        || (wrap == 0 && s.strstart as c_long != s.block_start)
    {
        return Z_STREAM_ERROR;
    }
    if wrap == 1 {
        (*strm).adler = adler32((*strm).adler, dictionary, dict_length as usize);
    }
    s.wrap = 0;
    if dict_length >= s.w_size {
        if wrap == 0 {
            clear_hash(s);
            s.strstart = 0;
            s.block_start = 0;
            s.insert = 0;
        }
        dictionary = dictionary.add((dict_length - s.w_size) as usize);
        dict_length = s.w_size;
    }
    let avail = (*strm).avail_in;
    let next = (*strm).next_in;
    (*strm).avail_in = dict_length;
    (*strm).next_in = dictionary as *mut Byte;
    fill_window(s);
    while s.lookahead >= MIN_MATCH {
        let start = s.strstart;
        let end = start + s.lookahead - (MIN_MATCH - 1);
        for pos in start..end {
            insert_string(s, pos);
        }
        s.strstart = end;
        s.lookahead = MIN_MATCH - 1;
        fill_window(s);
    }
    s.strstart += s.lookahead;
    s.block_start = s.strstart as c_long;
    s.insert = s.lookahead;
    s.lookahead = 0;
    s.match_length = MIN_MATCH - 1;
    s.prev_length = MIN_MATCH - 1;
    s.match_available = 0;
    (*strm).next_in = next;
    (*strm).avail_in = avail;
    s.wrap = wrap;
    Z_OK
}

#[no_mangle]
pub unsafe extern "C" fn deflateGetDictionary(
    strm: z_streamp,
    dictionary: *mut Byte,
    dict_length: *mut uInt,
) -> c_int {
    let s = checked_state(strm);
    if s.is_null() {
        return Z_STREAM_ERROR;
    }
    let end = (*s).strstart + (*s).lookahead;
    let len = end.min((*s).w_size);
    if !dictionary.is_null() && len != 0 {
        ptr::copy_nonoverlapping((*s).window.add((end - len) as usize), dictionary, len as usize);
    }
    if !dict_length.is_null() {
        *dict_length = len;
    }
    Z_OK
}

#[no_mangle]
pub unsafe extern "C" fn deflateSetHeader(strm: z_streamp, head: gz_headerp) -> c_int {
    let s = checked_state(strm);
    if s.is_null() || (*s).wrap != 2 {
        return Z_STREAM_ERROR;
    }
    (*s).gzhead = head;
    Z_OK
}

#[no_mangle]
pub unsafe extern "C" fn deflatePending(
    strm: z_streamp,
    pending: *mut c_uint,
    bits: *mut c_int,
) -> c_int {
    let s = checked_state(strm);
    if s.is_null() {
        return Z_STREAM_ERROR;
    }
    if !bits.is_null() {
        *bits = (*s).bi_valid;
    }
    if !pending.is_null() {
        let n = (*s).pending;
        *pending = n as c_uint;
        if *pending as uLong != n {
            *pending = c_uint::MAX;
            return Z_BUF_ERROR;
        }
    }
    Z_OK
}

#[no_mangle]
pub unsafe extern "C" fn deflateUsed(strm: z_streamp, bits: *mut c_int) -> c_int {
    let s = checked_state(strm);
    if s.is_null() {
        return Z_STREAM_ERROR;
    }
    if !bits.is_null() {
        *bits = (*s).bi_used;
    }
    Z_OK
}

#[no_mangle]
pub unsafe extern "C" fn deflatePrime(
    strm: z_streamp,
    mut bits: c_int,
    mut value: c_int,
) -> c_int {
    let s = checked_state(strm);
    if s.is_null() {
        return Z_STREAM_ERROR;
    }
    if !(0..=16).contains(&bits) {
        return Z_BUF_ERROR;
    }
    let s = &mut *s;
    if s.pending_out != s.pending_buf {
        ptr::copy(s.pending_out, s.pending_buf, s.pending as usize);
        s.pending_out = s.pending_buf;
    }
    let need = (s.bi_valid + bits) >> 3;
    if s.pending_buf_size - s.pending < need as uLong {
        return Z_BUF_ERROR;
    }
    loop {
        let put = (16 - s.bi_valid).min(bits);
        let mask = (1u32 << put) - 1;
        s.bi_buf |= (((value as u32) & mask) << s.bi_valid) as u16;
        s.bi_valid += put;
        tr_flush_bits(s);
        value >>= put;
        bits -= put;
        if bits == 0 {
            break;
        }
    }
    Z_OK
}

#[no_mangle]
pub unsafe extern "C" fn deflateParams(
    strm: z_streamp,
    mut level: c_int,
    strategy: c_int,
) -> c_int {
    let s = checked_state(strm);
    if s.is_null() {
        return Z_STREAM_ERROR;
    }
    if level == -1 {
        level = 6;
    }
    if !(0..=9).contains(&level) || !(0..=4).contains(&strategy) {
        return Z_STREAM_ERROR;
    }
    if (strategy != (*s).strategy
        || CONFIG[(*s).level as usize].engine != CONFIG[level as usize].engine)
        && (*s).last_flush != -2
    {
        let err = deflate(strm, Z_BLOCK);
        if err == Z_STREAM_ERROR {
            return err;
        }
        if (*strm).avail_in != 0
            || ((*s).strstart as c_long - (*s).block_start) + (*s).lookahead as c_long != 0
        {
            return Z_BUF_ERROR;
        }
    }
    let s = &mut *s;
    if s.level != level {
        if s.level == 0 && s.matches != 0 {
            if s.matches == 1 {
                slide_hash(s);
            } else {
                clear_hash(s);
            }
            s.matches = 0;
        }
        s.level = level;
        apply_config(s);
    }
    s.strategy = strategy;
    Z_OK
}

#[no_mangle]
pub unsafe extern "C" fn deflateTune(
    strm: z_streamp,
    good_length: c_int,
    max_lazy: c_int,
    nice_length: c_int,
    max_chain: c_int,
) -> c_int {
    let s = checked_state(strm);
    if s.is_null() {
        return Z_STREAM_ERROR;
    }
    (*s).good_match = good_length as uInt;
    (*s).max_lazy_match = max_lazy as uInt;
    (*s).nice_match = nice_length;
    (*s).max_chain_length = max_chain as uInt;
    Z_OK
}

#[no_mangle]
pub unsafe extern "C" fn deflateBound_z(strm: z_streamp, source_len: z_size_t) -> z_size_t {
    let n = source_len;
    let fixed = n.wrapping_add(n >> 3).wrapping_add(n >> 8).wrapping_add(n >> 9).wrapping_add(4);
    let fixed = if fixed < n { usize::MAX } else { fixed };
    let stored = n.wrapping_add(n >> 5).wrapping_add(n >> 7).wrapping_add(n >> 11).wrapping_add(7);
    let stored = if stored < n { usize::MAX } else { stored };
    let s = checked_state(strm);
    if s.is_null() {
        return fixed.max(stored).saturating_add(18);
    }
    let s = &*s;
    let wrap = match s.wrap.abs() {
        0 => 0,
        1 => 6 + if s.strstart != 0 { 4 } else { 0 },
        2 => {
            let mut len = 18usize;
            let head = s.gzhead;
            if !head.is_null() {
                if !(*head).extra.is_null() {
                    len = len.wrapping_add((*head).extra_len.wrapping_add(2) as usize);
                }
                for p in [(*head).name, (*head).comment] {
                    if !p.is_null() {
                        len = len.wrapping_add(CStr::from_ptr(p.cast()).to_bytes_with_nul().len());
                    }
                }
                if (*head).hcrc != 0 {
                    len = len.wrapping_add(2);
                }
            }
            len
        }
        _ => 18,
    };
    if s.w_bits != 15 || s.hash_bits != 15 {
        let bound = if s.w_bits <= s.hash_bits && s.level != 0 { fixed } else { stored };
        return bound.saturating_add(wrap);
    }
    let bound = n
        .wrapping_add(n >> 12)
        .wrapping_add(n >> 14)
        .wrapping_add(n >> 25)
        .wrapping_add(7)
        .wrapping_add(wrap);
    if bound < n { usize::MAX } else { bound }
}

#[no_mangle]
pub unsafe extern "C" fn deflateBound(strm: z_streamp, source_len: uLong) -> uLong {
    uLong::try_from(deflateBound_z(strm, source_len as usize)).unwrap_or(uLong::MAX)
}

fn flush_rank(flush: c_int) -> c_int {
    flush * 2 - if flush > Z_FINISH { 9 } else { 0 }
}

unsafe fn gzip_header_crc(s: &deflate_state, start: uLong) {
    if (*s.gzhead).hcrc != 0 && s.pending > start {
        (*s.strm).adler = crc32(
            (*s.strm).adler,
            s.pending_buf.add(start as usize),
            (s.pending - start) as usize,
        );
    }
}

// Returns false when the caller must supply more output space before the
// wrapper header can be completed.
unsafe fn write_header(s: &mut deflate_state) -> bool {
    let strm = s.strm;
    if s.status == INIT_STATE {
        if s.wrap == 0 {
            s.status = BUSY_STATE;
        } else {
            let mut header = (8 + ((s.w_bits - 8) << 4)) << 8;
            let flags = if s.strategy >= 2 || s.level < 2 {
                0
            } else if s.level < 6 {
                1
            } else if s.level == 6 {
                2
            } else {
                3
            };
            header |= flags << 6;
            if s.strstart != 0 {
                header |= 0x20;
            }
            header += 31 - header % 31;
            put_short_msb(s, header as u16);
            if s.strstart != 0 {
                let adler = (*strm).adler;
                put_short_msb(s, (adler >> 16) as u16);
                put_short_msb(s, adler as u16);
            }
            (*strm).adler = 1;
            s.status = BUSY_STATE;
            flush_pending(s);
            if s.pending != 0 {
                return false;
            }
        }
    }

    let head = s.gzhead;
    if s.status == GZIP_STATE {
        (*strm).adler = 0;
        for b in [31, 139, 8] {
            put_byte(s, b);
        }
        let xflags = if s.level == 9 { 2 } else if s.strategy >= 2 || s.level < 2 { 4 } else { 0 };
        if head.is_null() {
            for b in [0, 0, 0, 0, 0, xflags, 3] {
                put_byte(s, b);
            }
            s.status = BUSY_STATE;
            flush_pending(s);
            if s.pending != 0 {
                return false;
            }
        } else {
            let flags = ((*head).text != 0) as u8
                | (((*head).hcrc != 0) as u8) << 1
                | ((!(*head).extra.is_null()) as u8) << 2
                | ((!(*head).name.is_null()) as u8) << 3
                | ((!(*head).comment.is_null()) as u8) << 4;
            put_byte(s, flags);
            for b in ((*head).time as u32).to_le_bytes() {
                put_byte(s, b);
            }
            put_byte(s, xflags);
            put_byte(s, (*head).os as u8);
            if !(*head).extra.is_null() {
                put_short(s, (*head).extra_len as u16);
            }
            gzip_header_crc(s, 0);
            s.gzindex = 0;
            s.status = EXTRA_STATE;
        }
    }

    if s.status == EXTRA_STATE {
        if !(*head).extra.is_null() {
            let mut begin = s.pending;
            let mut left = ((*head).extra_len as u16 as uLong).wrapping_sub(s.gzindex);
            while s.pending + left > s.pending_buf_size {
                let count = s.pending_buf_size - s.pending;
                ptr::copy_nonoverlapping(
                    (*head).extra.add(s.gzindex as usize),
                    s.pending_buf.add(s.pending as usize),
                    count as usize,
                );
                s.pending = s.pending_buf_size;
                gzip_header_crc(s, begin);
                s.gzindex += count;
                flush_pending(s);
                if s.pending != 0 {
                    return false;
                }
                begin = 0;
                left -= count;
            }
            ptr::copy_nonoverlapping(
                (*head).extra.add(s.gzindex as usize),
                s.pending_buf.add(s.pending as usize),
                left as usize,
            );
            s.pending += left;
            gzip_header_crc(s, begin);
            s.gzindex = 0;
        }
        s.status = NAME_STATE;
    }

    for (status, next) in [(NAME_STATE, COMMENT_STATE), (COMMENT_STATE, HCRC_STATE)] {
        if s.status != status {
            continue;
        }
        let string = if status == NAME_STATE { (*head).name } else { (*head).comment };
        if !string.is_null() {
            let mut begin = s.pending;
            loop {
                if s.pending == s.pending_buf_size {
                    gzip_header_crc(s, begin);
                    flush_pending(s);
                    if s.pending != 0 {
                        return false;
                    }
                    begin = 0;
                }
                let b = *string.add(s.gzindex as usize);
                s.gzindex += 1;
                put_byte(s, b);
                if b == 0 {
                    break;
                }
            }
            gzip_header_crc(s, begin);
            if status == NAME_STATE {
                s.gzindex = 0;
            }
        }
        s.status = next;
    }

    if s.status == HCRC_STATE {
        if (*head).hcrc != 0 {
            if s.pending + 2 > s.pending_buf_size {
                flush_pending(s);
                if s.pending != 0 {
                    return false;
                }
            }
            put_short(s, (*strm).adler as u16);
            (*strm).adler = 0;
        }
        s.status = BUSY_STATE;
        flush_pending(s);
        if s.pending != 0 {
            return false;
        }
    }
    true
}

#[no_mangle]
pub unsafe extern "C" fn deflate(strm: z_streamp, flush: c_int) -> c_int {
    let s = checked_state(strm);
    if s.is_null() || !(Z_NO_FLUSH..=Z_BLOCK).contains(&flush) {
        return Z_STREAM_ERROR;
    }
    let s = &mut *s;
    if (*strm).next_out.is_null()
        || ((*strm).avail_in != 0 && (*strm).next_in.is_null())
        || (s.status == FINISH_STATE && flush != Z_FINISH)
    {
        return set_error(strm, Z_STREAM_ERROR);
    }
    if (*strm).avail_out == 0 {
        return set_error(strm, Z_BUF_ERROR);
    }

    let old_flush = s.last_flush;
    s.last_flush = flush;
    if s.pending != 0 {
        flush_pending(s);
        if (*strm).avail_out == 0 {
            s.last_flush = -1;
            return Z_OK;
        }
    } else if (*strm).avail_in == 0 && flush_rank(flush) <= flush_rank(old_flush) && flush != Z_FINISH {
        return set_error(strm, Z_BUF_ERROR);
    }

    if s.status == FINISH_STATE && (*strm).avail_in != 0 {
        return set_error(strm, Z_BUF_ERROR);
    }
    if !write_header(s) {
        s.last_flush = -1;
        return Z_OK;
    }

    if (*strm).avail_in != 0
        || s.lookahead != 0
        || (flush != Z_NO_FLUSH && s.status != FINISH_STATE)
    {
        let result = if s.level == 0 {
            deflate_stored(s, flush)
        } else if s.strategy == 2 || s.strategy == 3 {
            deflate_literal_or_rle(s, flush, s.strategy == 3)
        } else if CONFIG[s.level as usize].engine == Engine::Fast {
            deflate_fast(s, flush)
        } else {
            deflate_slow(s, flush)
        };

        if matches!(result, FinishStarted | FinishDone) {
            s.status = FINISH_STATE;
        }
        if matches!(result, NeedMore | FinishStarted) {
            if (*strm).avail_out == 0 {
                s.last_flush = -1;
            }
            return Z_OK;
        }
        if result == BlockDone {
            if flush == Z_PARTIAL_FLUSH {
                tr_align(s);
            } else if flush != Z_BLOCK {
                tr_stored_block(s, ptr::null(), 0, false);
                if flush == Z_FULL_FLUSH {
                    clear_hash(s);
                    if s.lookahead == 0 {
                        s.strstart = 0;
                        s.block_start = 0;
                        s.insert = 0;
                    }
                }
            }
            flush_pending(s);
            if (*strm).avail_out == 0 {
                s.last_flush = -1;
                return Z_OK;
            }
        }
    }

    if flush != Z_FINISH {
        return Z_OK;
    }
    if s.wrap <= 0 {
        return Z_STREAM_END;
    }

    let adler = (*strm).adler as u32;
    if s.wrap == 2 {
        for b in adler.to_le_bytes().into_iter().chain(((*strm).total_in as u32).to_le_bytes()) {
            put_byte(s, b);
        }
    } else {
        put_short_msb(s, (adler >> 16) as u16);
        put_short_msb(s, adler as u16);
    }
    flush_pending(s);
    s.wrap = -s.wrap;
    if s.pending != 0 { Z_OK } else { Z_STREAM_END }
}
