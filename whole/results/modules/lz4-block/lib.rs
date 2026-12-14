#![allow(non_snake_case, non_camel_case_types)]

use std::ffi::{c_char, c_int, c_void};
use std::mem::{align_of, size_of, MaybeUninit};
use std::ptr;

type Src = *const c_char;
type Dst = *mut c_char;

const HASH_BYTES: usize = 1 << 14;
const HASH_WORDS: usize = HASH_BYTES / 4;
const WINDOW: usize = 65536;
const DISTANCE: u32 = 65535;
const MAX_INPUT: u32 = 0x7e00_0000;
const U16_LIMIT: c_int = 65547;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct LZ4_stream_t_internal {
    pub hashTable: [u32; HASH_WORDS],
    pub dictionary: *const u8,
    pub dictCtx: *const LZ4_stream_t_internal,
    pub currentOffset: u32,
    pub tableType: u32,
    pub dictSize: u32,
}

#[repr(C)]
pub union LZ4_stream_u {
    pub minStateSize: [c_char; HASH_BYTES + 32],
    pub internal_donotuse: LZ4_stream_t_internal,
}

pub type LZ4_stream_t = LZ4_stream_u;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct LZ4_streamDecode_t_internal {
    pub externalDict: *const u8,
    pub prefixEnd: *const u8,
    pub extDictSize: usize,
    pub prefixSize: usize,
}

#[repr(C)]
pub union LZ4_streamDecode_u {
    pub minStateSize: [c_char; 32],
    pub internal_donotuse: LZ4_streamDecode_t_internal,
}

pub type LZ4_streamDecode_t = LZ4_streamDecode_u;

// The legacy LZ4_create allocation can also be released by C free().
extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn calloc(count: usize, size: usize) -> *mut c_void;
    fn free(p: *mut c_void);
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
enum Table {
    Ptr = 1,
    U32 = 2,
    U16 = 3,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum History {
    None,
    Prefix,
    External,
    Context,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Issue {
    None,
    Small,
    Clamped,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Output {
    Unlimited,
    Limited,
    Fill,
}

#[no_mangle]
pub extern "C" fn LZ4_versionNumber() -> c_int {
    11200
}

#[no_mangle]
pub extern "C" fn LZ4_versionString() -> Src {
    c"1.12.0".as_ptr()
}

#[no_mangle]
pub extern "C" fn LZ4_compressBound(n: c_int) -> c_int {
    if n as u32 > MAX_INPUT { 0 } else { n + n / 255 + 16 }
}

#[no_mangle]
pub extern "C" fn LZ4_sizeofState() -> c_int {
    size_of::<LZ4_stream_t>() as c_int
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_initStream(
    buffer: *mut c_void,
    size: usize,
) -> *mut LZ4_stream_t {
    if buffer.is_null()
        || size < size_of::<LZ4_stream_t>()
        || buffer as usize & (align_of::<LZ4_stream_t>() - 1) != 0
    {
        return ptr::null_mut();
    }
    ptr::write_bytes(buffer.cast::<u8>(), 0, size_of::<LZ4_stream_t_internal>());
    buffer.cast()
}

#[no_mangle]
pub extern "C" fn LZ4_createStream() -> *mut LZ4_stream_t {
    unsafe {
        let size = size_of::<LZ4_stream_t>();
        LZ4_initStream(malloc(size), size)
    }
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_freeStream(stream: *mut LZ4_stream_t) -> c_int {
    free(stream.cast());
    0
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_resetStream(stream: *mut LZ4_stream_t) {
    ptr::write_bytes(stream.cast::<u8>(), 0, size_of::<LZ4_stream_t_internal>());
}

fn prepare(ctx: &mut LZ4_stream_t_internal, n: c_int, table: Table) {
    if ctx.tableType != 0
        && (ctx.tableType != table as u32
            || (table == Table::U16 && ctx.currentOffset.wrapping_add(n as u32) >= 0xffff)
            || (table == Table::U32 && ctx.currentOffset > 1 << 30)
            || table == Table::Ptr
            || n >= 1024)
    {
        ctx.hashTable.fill(0);
        ctx.currentOffset = 0;
        ctx.tableType = 0;
    }
    if ctx.currentOffset != 0 && table == Table::U32 {
        ctx.currentOffset = ctx.currentOffset.wrapping_add(WINDOW as u32);
    }
    ctx.dictCtx = ptr::null();
    ctx.dictionary = ptr::null();
    ctx.dictSize = 0;
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_resetStream_fast(stream: *mut LZ4_stream_t) {
    prepare(&mut *stream.cast(), 0, Table::U32);
}

#[inline]
unsafe fn read4(p: *const u8) -> u32 {
    ptr::read_unaligned(p.cast())
}

#[inline]
unsafe fn read8(p: *const u8) -> u64 {
    ptr::read_unaligned(p.cast())
}

#[inline]
unsafe fn hash(p: *const u8, table: Table) -> usize {
    if table == Table::U16 {
        (read4(p).wrapping_mul(2_654_435_761) >> 19) as usize
    } else {
        let v = read8(p);
        let product = if cfg!(target_endian = "little") {
            (v << 24).wrapping_mul(889_523_592_379)
        } else {
            (v >> 24).wrapping_mul(11_400_714_785_074_694_791)
        };
        (product >> 52) as usize
    }
}

unsafe fn load_dict(stream: *mut LZ4_stream_t, dictionary: Src, n: c_int, slow: bool) -> c_int {
    LZ4_resetStream(stream);
    let ctx = &mut *stream.cast::<LZ4_stream_t_internal>();
    ctx.currentOffset = WINDOW as u32;
    ctx.tableType = Table::U32 as u32;
    if n < 8 {
        return 0;
    }
    let len = (n as usize).min(WINDOW);
    let p = dictionary.cast::<u8>().add(n as usize - len);
    ctx.dictionary = p;
    ctx.dictSize = len as u32;
    let first = (WINDOW - len) as u32;
    for i in (0..=len - 8).step_by(3) {
        ctx.hashTable[hash(p.add(i), Table::U32)] = first + i as u32;
    }
    if slow {
        for i in 0..=len - 8 {
            let h = hash(p.add(i), Table::U32);
            if ctx.hashTable[h] == 0 {
                ctx.hashTable[h] = first + i as u32;
            }
        }
    }
    len as c_int
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_loadDict(stream: *mut LZ4_stream_t, dictionary: Src, n: c_int) -> c_int {
    load_dict(stream, dictionary, n, false)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_loadDictSlow(stream: *mut LZ4_stream_t, dictionary: Src, n: c_int) -> c_int {
    load_dict(stream, dictionary, n, true)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_attach_dictionary(
    working: *mut LZ4_stream_t,
    dictionary: *const LZ4_stream_t,
) {
    let w = working.cast::<LZ4_stream_t_internal>();
    let mut d = dictionary.cast::<LZ4_stream_t_internal>();
    if !d.is_null() {
        if (*w).currentOffset != 0 {
            LZ4_resetStream_fast(working);
        }
        if (*w).currentOffset == 0 {
            (*w).currentOffset = WINDOW as u32;
            (*w).tableType = Table::U32 as u32;
        }
        if (*d).dictSize == 0 {
            d = ptr::null();
        }
    }
    (*w).dictCtx = d;
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_saveDict(stream: *mut LZ4_stream_t, buffer: Dst, size: c_int) -> c_int {
    let ctx = &mut *stream.cast::<LZ4_stream_t_internal>();
    let n = (size.max(0) as usize).min(WINDOW).min(ctx.dictSize as usize);
    if n != 0 {
        ptr::copy(ctx.dictionary.add(ctx.dictSize as usize - n), buffer.cast(), n);
    }
    ctx.dictionary = buffer.cast();
    ctx.dictSize = n as u32;
    n as c_int
}

fn renorm(ctx: &mut LZ4_stream_t_internal, n: c_int) {
    if ctx.currentOffset.wrapping_add(n as u32) > 0x8000_0000 {
        let delta = ctx.currentOffset.wrapping_sub(WINDOW as u32);
        let end = ctx.dictionary.wrapping_add(ctx.dictSize as usize);
        for index in &mut ctx.hashTable {
            *index = index.saturating_sub(delta);
        }
        ctx.currentOffset = WINDOW as u32;
        ctx.dictSize = ctx.dictSize.min(WINDOW as u32);
        ctx.dictionary = end.wrapping_sub(ctx.dictSize as usize);
    }
}

fn small_dict(ctx: &LZ4_stream_t_internal) -> bool {
    ctx.dictSize < WINDOW as u32 && ctx.dictSize < ctx.currentOffset
}

struct HashTable {
    words: *mut u32,
    kind: Table,
    source: *const u8,
    start: u32,
}

impl HashTable {
    #[inline]
    unsafe fn get(&self, h: usize) -> u32 {
        match self.kind {
            Table::U16 => *self.words.cast::<u16>().add(h) as u32,
            Table::U32 => *self.words.add(h),
            Table::Ptr => {
                let p = *self.words.add(h);
                if p == 0 {
                    u32::MAX
                } else {
                    p.wrapping_sub(self.source as usize as u32).wrapping_add(self.start)
                }
            }
        }
    }

    #[inline]
    unsafe fn put(&self, h: usize, index: u32) {
        match self.kind {
            Table::U16 => *self.words.cast::<u16>().add(h) = index as u16,
            Table::U32 => *self.words.add(h) = index,
            Table::Ptr => {
                *self.words.add(h) = (self.source as usize as u32)
                    .wrapping_add(index.wrapping_sub(self.start));
            }
        }
    }

    #[inline]
    unsafe fn clear(&self, h: usize) {
        if self.kind == Table::U16 {
            *self.words.cast::<u16>().add(h) = 0;
        } else {
            *self.words.add(h) = 0;
        }
    }
}

#[derive(Clone, Copy)]
struct Match {
    p: *const u8,
    back: usize,
    external: bool,
}

struct MatchSpace {
    source: *const u8,
    dictionary: *const u8,
    size: u32,
    start: u32,
    history: History,
    issue: Issue,
    dictionary_ctx: *const LZ4_stream_t_internal,
    delta: u32,
}

impl MatchSpace {
    #[inline]
    unsafe fn resolve(&self, index: u32, h: usize) -> u32 {
        if self.history == History::Context && index < self.start {
            (*self.dictionary_ctx).hashTable[h].wrapping_add(self.delta)
        } else {
            index
        }
    }

    #[inline]
    fn locate(&self, index: u32, cur: u32, width: usize) -> Option<Match> {
        if index >= cur || cur - index > DISTANCE {
            return None;
        }
        if self.issue == Issue::Small && index < self.start.wrapping_sub(self.size) {
            return None;
        }
        if index >= self.start {
            let pos = (index - self.start) as usize;
            return Some(Match {
                p: self.source.wrapping_add(pos),
                back: pos,
                external: false,
            });
        }
        let distance = (self.start - index) as usize;
        let size = self.size as usize;
        if distance > size || self.history == History::None {
            return None;
        }
        if self.history == History::Prefix {
            Some(Match {
                p: self.source.wrapping_sub(distance),
                back: size - distance,
                external: false,
            })
        } else if distance >= width && !self.dictionary.is_null() {
            Some(Match {
                p: self.dictionary.wrapping_add(size - distance),
                back: size - distance,
                external: true,
            })
        } else {
            None
        }
    }

    #[inline]
    unsafe fn immediate(&self, table: &HashTable, ip: usize) -> Option<(Match, u32)> {
        let p = self.source.add(ip);
        let current = self.start.wrapping_add(ip as u32);
        let h = hash(p, table.kind);
        let hp = hash(p.sub(1), table.kind);
        let prev = table.get(hp);
        table.put(hp, current - 1);
        let prev = self.resolve(prev, hp);
        let next = if self.history == History::None && self.issue == Issue::Small {
            prev.max(self.start).wrapping_add(1)
        } else {
            prev.wrapping_add(1)
        };
        let extended = if table.kind == Table::Ptr && prev == u32::MAX {
            None
        } else {
            self.locate(next, current, 8).filter(|m| read8(m.p) == read8(p))
        };
        let index = if extended.is_some() { next } else { self.resolve(table.get(h), h) };
        table.put(h, current);
        let m = extended.or_else(|| self.locate(index, current, 4))?;
        if read4(m.p) == read4(p) { Some((m, current - index)) } else { None }
    }
}

#[inline]
unsafe fn common_bytes(a: *const u8, b: *const u8, len: usize) -> usize {
    let mut i = 0;
    while len - i >= 8 {
        let diff = read8(a.add(i)) ^ read8(b.add(i));
        if diff != 0 {
            let bits = if cfg!(target_endian = "little") {
                diff.trailing_zeros()
            } else {
                diff.leading_zeros()
            };
            return i + (bits as usize >> 3);
        }
        i += 8;
    }
    while i < len && *a.add(i) == *b.add(i) {
        i += 1;
    }
    i
}

#[inline]
unsafe fn wild_copy<const N: usize>(dst: *mut u8, src: *const u8, len: usize) {
    let mut i = 0;
    loop {
        ptr::copy(src.add(i), dst.add(i), N);
        i += N;
        if i >= len {
            break;
        }
    }
}

#[inline]
unsafe fn put_byte(dst: *mut u8, pos: &mut usize, b: u8) {
    *dst.add(*pos) = b;
    *pos += 1;
}

#[inline]
unsafe fn put_length(dst: *mut u8, pos: &mut usize, len: usize) {
    let whole = len / 255;
    ptr::write_bytes(dst.add(*pos), 255, whole);
    *pos += whole;
    put_byte(dst, pos, (len % 255) as u8);
}

unsafe fn compress_block(
    ctx: &mut LZ4_stream_t_internal,
    src: Src,
    dst: Dst,
    input: c_int,
    consumed: *mut c_int,
    capacity: c_int,
    mut output: Output,
    kind: Table,
    history: History,
    issue: Issue,
    acceleration: c_int,
) -> c_int {
    if input as u32 > MAX_INPUT || (output != Output::Unlimited && capacity <= 0) || dst.is_null() {
        return 0;
    }
    let dst = dst.cast::<u8>();
    if input == 0 {
        *dst = 0;
        if output == Output::Fill {
            *consumed = 0;
        }
        return 1;
    }
    if src.is_null() {
        return 0;
    }
    let src = src.cast::<u8>();
    let n = input as usize;
    let cap = if output == Output::Unlimited {
        LZ4_compressBound(input) as usize
    } else {
        capacity as usize
    };
    let start = ctx.currentOffset;
    let dictionary_ctx = ctx.dictCtx;
    let (dictionary, size, delta) = if history == History::Context {
        let dict = &*dictionary_ctx;
        (dict.dictionary, dict.dictSize, start.wrapping_sub(dict.currentOffset))
    } else {
        (ctx.dictionary, ctx.dictSize, 0)
    };
    let mut space = MatchSpace {
        source: src,
        dictionary,
        size,
        start,
        history,
        issue,
        dictionary_ctx,
        delta,
    };
    if history == History::Context {
        ctx.dictCtx = ptr::null();
        ctx.dictSize = input as u32;
    } else {
        ctx.dictSize = ctx.dictSize.wrapping_add(input as u32);
    }
    ctx.currentOffset = ctx.currentOffset.wrapping_add(input as u32);
    ctx.tableType = kind as u32;

    let mut op = 0usize;
    let mut anchor = 0usize;
    if n >= 13 {
        let table = HashTable { words: ctx.hashTable.as_mut_ptr(), kind, source: src, start };
        let mf = n - 11;
        let match_limit = n - 5;
        let mut sequence_limit = if history == History::External
            && issue == Issue::None
            && n > DISTANCE as usize + 11
        {
            DISTANCE as usize
        } else {
            mf
        };
        table.put(hash(src, kind), start);
        let mut probe = 1usize;
        let mut forward_hash = hash(src.add(probe), kind);
        let mut filled_ip = 0usize;
        let mut immediate = None;
        'sequences: loop {
            let token = op;
            let (mut ip, m, offset) = if let Some((m, offset)) = immediate.take() {
                put_byte(dst, &mut op, 0);
                (anchor, m, offset)
            } else {
                let mut step = 1usize;
                let mut search = (acceleration as usize) << 6;
                let (mut ip, mut m, offset) = loop {
                    let ip = probe;
                    let h = forward_hash;
                    probe += step;
                    step = search >> 6;
                    search += 1;
                    if probe > mf {
                        break 'sequences;
                    }

                    let p = src.add(ip);
                    let current = start.wrapping_add(ip as u32);
                    let index = space.resolve(table.get(h), h);
                    forward_hash = hash(src.add(probe), kind);
                    table.put(h, current);
                    if let Some(m) = space.locate(index, current, 4) {
                        if read4(m.p) == read4(p) {
                            break (ip, m, current - index);
                        }
                    }
                };
                filled_ip = ip;
                while ip > anchor && m.back != 0 && *src.add(ip - 1) == *m.p.sub(1) {
                    ip -= 1;
                    m.p = m.p.sub(1);
                    m.back -= 1;
                }

                let literals = ip - anchor;
                op += 1;
                if output == Output::Limited && cap - op < literals + 8 + literals / 255 {
                    return 0;
                }
                if output == Output::Fill && cap - op < literals + (literals + 240) / 255 + 11 {
                    op = token;
                    break;
                }
                *dst.add(token) = (literals.min(15) as u8) << 4;
                if literals >= 15 {
                    put_length(dst, &mut op, literals - 15);
                }
                wild_copy::<8>(dst.add(op), src.add(anchor), literals);
                op += literals;
                (ip, m, offset)
            };

            if output == Output::Fill && cap - op < 11 {
                op = token;
                break;
            }
            ptr::write_unaligned(dst.add(op).cast::<u16>(), (offset as u16).to_le());
            op += 2;

            let mut code = if m.external {
                let until = match_limit.min(ip + (space.size as usize - m.back));
                let count = common_bytes(src.add(ip + 4), m.p.add(4), until - ip - 4);
                if ip + 4 + count == until {
                    count + common_bytes(src.add(until), src, match_limit - until)
                } else {
                    count
                }
            } else {
                common_bytes(src.add(ip + 4), m.p.add(4), match_limit - ip - 4)
            };
            ip += code + 4;

            if output != Output::Unlimited && cap - op < 6 + (code + 240) / 255 {
                if output != Output::Fill {
                    return 0;
                }
                let shortened = 14 + (cap - op - 6) * 255;
                ip -= code - shortened;
                code = shortened;
                if ip - 1 <= filled_ip {
                    for pos in ip - 1..=filled_ip {
                        table.clear(hash(src.add(pos), kind));
                    }
                }
            }

            *dst.add(token) |= code.min(15) as u8;
            if code >= 15 {
                let mut extra = code - 15;
                ptr::write_bytes(dst.add(op), 255, 4);
                while extra >= 4 * 255 {
                    op += 4;
                    extra -= 4 * 255;
                    ptr::write_bytes(dst.add(op), 255, 4);
                }
                op += extra / 255;
                put_byte(dst, &mut op, (extra % 255) as u8);
            }

            anchor = ip;
            if ip >= sequence_limit {
                if ip >= mf {
                    break;
                }
                // Preserve the table and original index base across the prefix resume.
                space.history = History::Prefix;
                space.size = 0;
                space.issue = Issue::None;
                filled_ip = 0;
                sequence_limit = mf;
                output = Output::Limited;
            }
            immediate = space.immediate(&table, ip);
            if immediate.is_none() {
                probe = ip + 1;
                forward_hash = hash(src.add(probe), kind);
            }
        }
    }

    let mut last = n - anchor;
    if output != Output::Unlimited && cap - op < last + 1 + (last + 240) / 255 {
        if output != Output::Fill {
            return 0;
        }
        last = cap - op - 1;
        last -= (last + 241) / 256;
    }
    put_byte(dst, &mut op, (last.min(15) as u8) << 4);
    if last >= 15 {
        put_length(dst, &mut op, last - 15);
    }
    if last != 0 {
        ptr::copy_nonoverlapping(src.add(anchor), dst.add(op), last);
    }
    if output == Output::Fill {
        *consumed = (anchor + last) as c_int;
    }
    (op + last) as c_int
}

fn choose_table(src: Src, n: c_int) -> Table {
    if n < U16_LIMIT {
        Table::U16
    } else if size_of::<usize>() == 4 && src as usize > DISTANCE as usize {
        Table::Ptr
    } else {
        Table::U32
    }
}

fn output_may_wrap(dst: Dst, n: c_int) -> bool {
    size_of::<usize>() == 4 && 0usize.wrapping_sub(dst as usize) < LZ4_compressBound(n) as usize
}

unsafe fn fast_reset(
    ctx: &mut LZ4_stream_t_internal,
    src: Src,
    dst: Dst,
    n: c_int,
    cap: c_int,
    acceleration: c_int,
) -> c_int {
    let kind = choose_table(src, n);
    prepare(ctx, n, kind);
    let issue = if kind == Table::U16 && ctx.currentOffset != 0 { Issue::Small } else { Issue::None };
    let output = if cap >= LZ4_compressBound(n) { Output::Unlimited } else { Output::Limited };
    compress_block(
        ctx, src, dst, n, ptr::null_mut(), cap, output, kind, History::None, issue,
        acceleration.clamp(1, 65537),
    )
}

unsafe fn compress_exact(
    state: *mut c_void, src: Src, dst: Dst, n: c_int, cap: c_int, acceleration: c_int,
) -> c_int {
    let s = LZ4_initStream(state, size_of::<LZ4_stream_t>());
    if s.is_null() {
        return 0;
    }
    let ctx = &mut *s.cast::<LZ4_stream_t_internal>();
    prepare(ctx, n, Table::U32);
    compress_block(
        ctx, src, dst, n, ptr::null_mut(), cap, Output::Limited, Table::U32,
        History::None, Issue::None, acceleration.clamp(1, 65537),
    )
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compress_fast_extState_fastReset(
    state: *mut c_void, src: Src, dst: Dst, n: c_int, cap: c_int, acceleration: c_int,
) -> c_int {
    if state.is_null() || state as usize & (align_of::<LZ4_stream_t>() - 1) != 0 {
        return 0;
    }
    if output_may_wrap(dst, n) {
        compress_exact(state, src, dst, n, cap, acceleration)
    } else {
        fast_reset(&mut *state.cast(), src, dst, n, cap, acceleration)
    }
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compress_fast_extState(
    state: *mut c_void, src: Src, dst: Dst, n: c_int, cap: c_int, acceleration: c_int,
) -> c_int {
    if LZ4_initStream(state, size_of::<LZ4_stream_t>()).is_null() {
        return 0;
    }
    LZ4_compress_fast_extState_fastReset(state, src, dst, n, cap, acceleration)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compress_fast(
    src: Src, dst: Dst, n: c_int, cap: c_int, acceleration: c_int,
) -> c_int {
    let mut state = MaybeUninit::<LZ4_stream_t>::uninit();
    LZ4_compress_fast_extState(state.as_mut_ptr().cast(), src, dst, n, cap, acceleration)
}

unsafe fn dest_size(
    state: *mut c_void,
    src: Src,
    dst: Dst,
    n: *mut c_int,
    cap: c_int,
    acceleration: c_int,
    reset_after: bool,
) -> c_int {
    if n.is_null() {
        return 0;
    }
    if output_may_wrap(dst, *n) {
        let room = 0usize.wrapping_sub(dst as usize);
        *n = if room > 16 { ((room - 16) / 256 * 255) as c_int } else { 0 };
    }
    let s = LZ4_initStream(state, size_of::<LZ4_stream_t>());
    if s.is_null() {
        return 0;
    }
    let input = *n;
    let ctx = &mut *s.cast::<LZ4_stream_t_internal>();
    let result = if cap >= LZ4_compressBound(input) {
        fast_reset(ctx, src, dst, input, cap, acceleration)
    } else {
        compress_block(
            ctx, src, dst, input, n, cap, Output::Fill, choose_table(src, input),
            History::None, Issue::None, acceleration.clamp(1, 65537),
        )
    };
    if reset_after {
        LZ4_resetStream(s);
    }
    result
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compress_destSize_extState(
    state: *mut c_void, src: Src, dst: Dst, n: *mut c_int, cap: c_int, acceleration: c_int,
) -> c_int {
    dest_size(state, src, dst, n, cap, acceleration, true)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compress_destSize(src: Src, dst: Dst, n: *mut c_int, cap: c_int) -> c_int {
    let mut state = MaybeUninit::<LZ4_stream_t>::uninit();
    dest_size(state.as_mut_ptr().cast(), src, dst, n, cap, 1, false)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compress_fast_continue(
    stream: *mut LZ4_stream_t, src: Src, dst: Dst, n: c_int, cap: c_int, acceleration: c_int,
) -> c_int {
    if output_may_wrap(dst, n) {
        let result = compress_exact(stream.cast(), src, dst, n, cap, acceleration);
        LZ4_loadDict(stream, src, n);
        return result;
    }
    let ctx = &mut *stream.cast::<LZ4_stream_t_internal>();
    let source = src.cast::<u8>();
    let mut end = if ctx.dictSize == 0 {
        ptr::null()
    } else {
        ctx.dictionary.wrapping_add(ctx.dictSize as usize)
    };
    if ctx.dictSize == 0 && ctx.dictCtx.is_null() && n >= 1024 {
        prepare(ctx, n, Table::U32);
    }
    renorm(ctx, n);
    let acceleration = acceleration.clamp(1, 65537);
    if ctx.dictSize < 4 && end != source && n > 0 && ctx.dictCtx.is_null() {
        ctx.dictSize = 0;
        ctx.dictionary = source;
        end = source;
    }
    let source_end = source.wrapping_offset(n as isize) as usize;
    if source_end > ctx.dictionary as usize && (source as usize) < end as usize {
        let len = (end as usize).saturating_sub(source_end).min(WINDOW);
        ctx.dictSize = if len < 4 { 0 } else { len as u32 };
        ctx.dictionary = end.wrapping_sub(ctx.dictSize as usize);
    }
    if end == source {
        let issue = if small_dict(ctx) {
            Issue::Small
        } else if n >= (HASH_BYTES * 2) as c_int {
            let low = ctx.currentOffset.wrapping_sub(ctx.dictSize.min(WINDOW as u32));
            if low != 0 {
                for index in &mut ctx.hashTable {
                    *index = (*index).max(low);
                }
            }
            Issue::Clamped
        } else {
            Issue::None
        };
        return compress_block(
            ctx, src, dst, n, ptr::null_mut(), cap, Output::Limited, Table::U32,
            History::Prefix, issue, acceleration,
        );
    }

    let (history, issue) = if !ctx.dictCtx.is_null() {
        if n >= 2048 {
            ptr::copy(ctx.dictCtx, ctx as *mut LZ4_stream_t_internal, 1);
            (History::External, Issue::None)
        } else {
            (History::Context, Issue::None)
        }
    } else if small_dict(ctx) {
        (History::External, Issue::Small)
    } else {
        (History::External, Issue::None)
    };
    let result = compress_block(
        ctx, src, dst, n, ptr::null_mut(), cap, Output::Limited, Table::U32,
        history, issue, acceleration,
    );
    ctx.dictionary = source;
    ctx.dictSize = n as u32;
    result
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compress_forceExtDict(
    stream: *mut LZ4_stream_t, src: Src, dst: Dst, n: c_int,
) -> c_int {
    let ctx = &mut *stream.cast::<LZ4_stream_t_internal>();
    renorm(ctx, n);
    let issue = if small_dict(ctx) { Issue::Small } else { Issue::None };
    let result = compress_block(
        ctx, src, dst, n, ptr::null_mut(), 0, Output::Unlimited, Table::U32,
        History::External, issue, 1,
    );
    ctx.dictionary = src.cast();
    ctx.dictSize = n as u32;
    result
}

#[derive(Clone, Copy)]
struct DecodeHistory {
    prefix: usize,
    external: *const u8,
    ext_size: usize,
    external_mode: bool,
    full_prefix: bool,
}

impl DecodeHistory {
    const EMPTY: Self = Self {
        prefix: 0,
        external: ptr::null(),
        ext_size: 0,
        external_mode: false,
        full_prefix: false,
    };

    fn prefix(size: usize, full: bool) -> Self {
        Self { prefix: size, full_prefix: full, ..Self::EMPTY }
    }

    fn external(prefix: usize, dict: *const u8, size: usize) -> Self {
        Self { prefix, external: dict, ext_size: size, external_mode: true, full_prefix: false }
    }
}

fn dictionary_history(dst: Dst, dict: Src, size: usize, full_ok: bool) -> DecodeHistory {
    if size == 0 {
        DecodeHistory::EMPTY
    } else if dict.wrapping_add(size) == dst.cast_const() {
        if full_ok && size >= WINDOW - 1 {
            DecodeHistory::prefix(WINDOW, true)
        } else {
            DecodeHistory::prefix(size, false)
        }
    } else {
        DecodeHistory::external(0, dict.cast(), size)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Decode {
    Full,
    Partial,
    Incomplete,
}

#[inline]
unsafe fn read_length(src: *const u8, ip: &mut usize, limit: usize) -> Option<usize> {
    let mut length = 0usize;
    loop {
        if *ip >= limit {
            return None;
        }
        let b = *src.add(*ip) as usize;
        *ip += 1;
        length = length.checked_add(b)?;
        if size_of::<usize>() < 8 && length > usize::MAX / 2 {
            return None;
        }
        if b != 255 {
            return Some(length);
        }
    }
}

#[inline]
unsafe fn read_length_unbounded(src: *const u8, ip: &mut usize) -> usize {
    let mut length = 0usize;
    loop {
        let b = *src.add(*ip) as usize;
        *ip += 1;
        length = length.wrapping_add(b);
        if b != 255 {
            return length;
        }
    }
}

#[inline]
unsafe fn read_offset(src: *const u8, ip: &mut usize) -> usize {
    let offset = u16::from_le(ptr::read_unaligned(src.add(*ip).cast())) as usize;
    *ip += 2;
    offset
}

#[inline]
unsafe fn copy_match_exact(mut dst: *mut u8, mut src: *const u8, mut len: usize) {
    if len == 0 {
        return;
    }
    if src == dst.cast_const() {
        ptr::write_bytes(dst, 0, len);
        return;
    }
    loop {
        let available = dst as usize - src as usize;
        if len <= available {
            ptr::copy_nonoverlapping(src, dst, len);
            return;
        }
        ptr::copy_nonoverlapping(src, dst, available);
        dst = dst.add(available);
        len -= available;
        if available >= 2048 {
            src = src.add(available);
        }
    }
}

#[inline]
unsafe fn copy_external(
    out: *mut u8, low_prefix: *const u8, dict_end: *const u8, outside: usize, len: usize,
) {
    let take = len.min(outside);
    if take != 0 {
        ptr::copy(dict_end.wrapping_sub(outside), out, take);
    }
    if len > take {
        copy_match_exact(out.add(take), low_prefix, len - take);
    }
}

#[inline]
unsafe fn copy_offset_base(dst: *mut u8, mut src: *const u8, len: usize, offset: usize) {
    const INC32: [usize; 8] = [0, 1, 2, 1, 0, 4, 4, 4];
    const DEC64: [isize; 8] = [0, 0, 0, -1, -4, 1, 2, 3];
    if offset < 8 {
        ptr::write_bytes(dst, 0, 4);
        for i in 0..4 {
            ptr::copy(src.wrapping_add(i), dst.add(i), 1);
        }
        src = src.wrapping_add(INC32[offset]);
        ptr::copy(src, dst.add(4), 4);
        src = src.wrapping_offset(-DEC64[offset]);
    } else {
        ptr::copy(src, dst, 8);
        src = src.wrapping_add(8);
    }
    ptr::copy(src, dst.add(8), 8);
    if len > 16 {
        wild_copy::<8>(dst.add(16), src.wrapping_add(8), len - 16);
    }
}

#[inline]
unsafe fn copy_fast_match(dst: *mut u8, src: *const u8, len: usize, offset: usize) {
    match offset {
        1 | 2 | 4 => {
            let mut pattern = [0u8; 8];
            for i in 0..8 {
                pattern[i] = *src.wrapping_add(i % offset);
            }
            let mut i = 0;
            while i < len {
                ptr::copy_nonoverlapping(pattern.as_ptr(), dst.add(i), 8);
                i += 8;
            }
        }
        0..=15 => copy_offset_base(dst, src, len, offset),
        16..=63 => {
            let mut i = 0;
            while i < len {
                ptr::copy(src.wrapping_add(i), dst.add(i), 16);
                ptr::copy(src.wrapping_add(i + 16), dst.add(i + 16), 16);
                i += 32;
            }
        }
        _ => wild_copy::<64>(dst, src, len),
    }
}

#[inline]
unsafe fn copy_short_match(dst: *mut u8, src: *const u8) {
    ptr::copy(src, dst, 8);
    ptr::copy(src.wrapping_add(8), dst.add(8), 8);
    ptr::copy(src.wrapping_add(16), dst.add(16), 2);
}

unsafe fn decode_safe(
    src: Src,
    dst: Dst,
    input: c_int,
    capacity: c_int,
    hist: DecodeHistory,
    mode: Decode,
) -> (c_int, usize) {
    if src.is_null() || capacity < 0 {
        return (-1, 0);
    }
    let src = src.cast::<u8>();
    let dst = dst.cast::<u8>();
    if capacity == 0 {
        return (
            if mode == Decode::Partial || (input == 1 && *src >> 4 == 0) {
                0
            } else if input > 1 {
                -2
            } else {
                -1
            },
            0,
        );
    }
    if input <= 0 || dst.is_null() {
        return (-1, 0);
    }

    let n = input as usize;
    let cap = capacity as usize;
    let low_prefix = dst.wrapping_sub(hist.prefix).cast_const();
    let dict_end = if hist.external.is_null() {
        hist.external
    } else {
        hist.external.wrapping_add(hist.ext_size)
    };
    let partial = mode == Decode::Partial;
    let incomplete = mode == Decode::Incomplete;
    let mut fast = cap >= 64
        && (!hist.external_mode
            || (dict_end as usize).wrapping_sub(low_prefix as usize)
                .wrapping_sub(DISTANCE as usize) >= 64);
    let mut ip = 0usize;
    let mut op = 0usize;

    loop {
        // An incomplete block commits whole sequences only. Speculative
        // writes do not advance the returned input or output cursor.
        let seq_ip = ip;
        let seq_op = op;
        let fail = |code| if incomplete { (seq_op as c_int, seq_ip) } else { (code, 0) };
        if ip == n {
            return fail(-1);
        }
        let token = *src.add(ip);
        ip += 1;
        let mut ll = (token >> 4) as usize;
        if fast && n - ip < 17 {
            fast = false;
        }
        let fast_sequence = fast;
        let short = !fast_sequence && ll != 15 && n - ip > 16 && cap - op >= 32;
        if ll == 15 {
            let Some(extra) = read_length(src, &mut ip, n.saturating_sub(15)) else {
                return fail(-1);
            };
            ll += extra;
            if (dst.wrapping_add(op) as usize).checked_add(ll).is_none()
                || (src.wrapping_add(ip) as usize).checked_add(ll).is_none()
            {
                return fail(-1);
            }
        }
        if fast_sequence {
            if ll >= 15 {
                if ll + 64 > cap - op || ll + 64 > n - ip {
                    ip = seq_ip;
                    fast = false;
                    continue;
                }
                wild_copy::<64>(dst.add(op), src.add(ip), ll);
            } else {
                ptr::copy(src.add(ip), dst.add(op), 16);
            }
            ip += ll;
            op += ll;
        } else if short {
            ptr::copy(src.add(ip), dst.add(op), 16);
            ip += ll;
            op += ll;
        } else if ll + 12 > cap - op || ll + 8 > n - ip {
            if incomplete {
                return fail(-1);
            }
            if partial {
                ll = ll.min(n - ip).min(cap - op);
            } else if ll != n - ip || ll > cap - op {
                return fail(if ll <= n - ip && ll + 12 > cap - op { -2 } else { -1 });
            }
            if ll != 0 {
                ptr::copy(src.add(ip), dst.add(op), ll);
            }
            ip += ll;
            op += ll;
            if !partial || op == cap || n - ip <= 2 {
                return (op as c_int, 0);
            }
        } else {
            wild_copy::<8>(dst.add(op), src.add(ip), ll);
            ip += ll;
            op += ll;
        }

        let offset = read_offset(src, &mut ip);
        let mut ml = (token & 15) as usize;
        let short_match = ml != 15;
        if !short_match {
            let Some(extra) = read_length(src, &mut ip, n.saturating_sub(6)) else {
                return fail(-1);
            };
            ml += extra;
            if (dst.wrapping_add(op) as usize).checked_add(ml + 4).is_none() {
                return fail(-1);
            }
        }
        ml += 4;
        let out = dst.add(op);
        let from = out.wrapping_sub(offset).cast_const();
        let outside = offset.saturating_sub(op.saturating_add(hist.prefix));

        if fast_sequence && ml + 64 >= cap - op {
            // This sequence has already consumed its token and both lengths.
            // Finish at the bounded match-copy label, then stay in the safe loop.
            fast = false;
        }
        if (fast || short) && short_match && offset >= 8 && (hist.full_prefix || outside == 0) {
            copy_short_match(out, from);
            op += ml;
            continue;
        }
        if outside != 0
            && (!hist.external_mode || outside > hist.ext_size || hist.external.is_null())
        {
            return fail(-3);
        }

        if fast {
            if outside != 0 {
                if ml + 16 <= outside {
                    wild_copy::<16>(out, dict_end.wrapping_sub(outside), ml);
                } else {
                    copy_external(out, low_prefix, dict_end, outside, ml);
                }
            } else {
                copy_fast_match(out, from, ml, offset);
            }
            op += ml;
            continue;
        }

        if ml + 5 > cap - op {
            if !partial {
                return fail(-2);
            }
            ml = ml.min(cap - op);
        }
        if outside != 0 {
            copy_external(out, low_prefix, dict_end, outside, ml);
            op += ml;
            continue;
        }
        if ml + 12 > cap - op {
            copy_match_exact(out, from, ml);
            op += ml;
            if op == cap {
                return (op as c_int, 0);
            }
        } else {
            copy_offset_base(out, from, ml, offset);
            op += ml;
        }
    }
}

unsafe fn decode_fast(src: Src, dst: Dst, size: c_int, hist: DecodeHistory) -> c_int {
    if size < 0 || src.is_null() || (size != 0 && dst.is_null()) {
        return -1;
    }
    let cap = size as usize;
    let src = src.cast::<u8>();
    let dst = dst.cast::<u8>();
    let low_prefix = dst.wrapping_sub(hist.prefix).cast_const();
    let dict_end = hist.external.wrapping_add(hist.ext_size);
    let mut ip = 0usize;
    let mut op = 0usize;
    loop {
        let token = *src.add(ip);
        ip += 1;
        let mut ll = (token >> 4) as usize;
        if ll == 15 {
            ll = ll.wrapping_add(read_length_unbounded(src, &mut ip));
        }
        if ll > cap - op {
            return -1;
        }
        if ll != 0 {
            ptr::copy(src.add(ip), dst.add(op), ll);
        }
        op += ll;
        ip += ll;
        if cap - op < 12 {
            return if op == cap { ip as c_int } else { -1 };
        }

        let offset = read_offset(src, &mut ip);
        let mut ml = (token & 15) as usize;
        if ml == 15 {
            ml = ml.wrapping_add(read_length_unbounded(src, &mut ip));
        }
        ml = ml.wrapping_add(4);
        if ml > cap - op {
            return -1;
        }
        let outside = offset.saturating_sub(op.saturating_add(hist.prefix));
        if outside > hist.ext_size || (outside != 0 && hist.external.is_null()) {
            return -1;
        }
        let out = dst.add(op);
        if outside != 0 {
            copy_external(out, low_prefix, dict_end, outside, ml);
        } else if offset != 0 {
            copy_match_exact(out, out.wrapping_sub(offset), ml);
        }
        op += ml;
        if cap - op < 5 {
            return -1;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_decompress_safe(src: Src, dst: Dst, n: c_int, cap: c_int) -> c_int {
    decode_safe(src, dst, n, cap, DecodeHistory::EMPTY, Decode::Full).0
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_decompress_safe_partial(
    src: Src, dst: Dst, n: c_int, target: c_int, cap: c_int,
) -> c_int {
    decode_safe(src, dst, n, target.min(cap), DecodeHistory::EMPTY, Decode::Partial).0
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_decompress_safe_withPrefix64k(
    src: Src, dst: Dst, n: c_int, cap: c_int,
) -> c_int {
    decode_safe(src, dst, n, cap, DecodeHistory::prefix(WINDOW, true), Decode::Full).0
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_decompress_safe_forceExtDict(
    src: Src, dst: Dst, n: c_int, cap: c_int, dict: *const c_void, size: usize,
) -> c_int {
    decode_safe(src, dst, n, cap, DecodeHistory::external(0, dict.cast(), size), Decode::Full).0
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_decompress_safe_partial_forceExtDict(
    src: Src, dst: Dst, n: c_int, target: c_int, cap: c_int, dict: *const c_void, size: usize,
) -> c_int {
    decode_safe(
        src, dst, n, target.min(cap), DecodeHistory::external(0, dict.cast(), size), Decode::Partial,
    ).0
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_decompress_safe_usingDict(
    src: Src, dst: Dst, n: c_int, cap: c_int, dict: Src, size: c_int,
) -> c_int {
    if size < 0 {
        return -1;
    }
    decode_safe(src, dst, n, cap, dictionary_history(dst, dict, size as usize, true), Decode::Full).0
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_decompress_safe_partial_usingDict(
    src: Src, dst: Dst, n: c_int, target: c_int, cap: c_int, dict: Src, size: c_int,
) -> c_int {
    if size < 0 {
        return -1;
    }
    decode_safe(
        src, dst, n, target.min(cap), dictionary_history(dst, dict, size as usize, true),
        Decode::Partial,
    ).0
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_decompress_incomplete(
    src: Src, dst: Dst, n: *mut c_int, cap: c_int, dict: Src, size: c_int,
) -> c_int {
    if n.is_null() || *n < 0 || size < 0 {
        return -1;
    }
    if *n == 0 || cap == 0 {
        *n = 0;
        return 0;
    }
    let (result, consumed) = decode_safe(
        src, dst, *n, cap, dictionary_history(dst, dict, size as usize, false), Decode::Incomplete,
    );
    if result >= 0 {
        *n = consumed as c_int;
    }
    result
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_decompress_fast(src: Src, dst: Dst, size: c_int) -> c_int {
    decode_fast(src, dst, size, DecodeHistory::EMPTY)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_decompress_fast_withPrefix64k(src: Src, dst: Dst, size: c_int) -> c_int {
    decode_fast(src, dst, size, DecodeHistory::prefix(WINDOW, true))
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_decompress_fast_usingDict(
    src: Src, dst: Dst, size: c_int, dict: Src, dict_size: c_int,
) -> c_int {
    if dict_size < 0 {
        return -1;
    }
    decode_fast(src, dst, size, dictionary_history(dst, dict, dict_size as usize, false))
}

#[no_mangle]
pub extern "C" fn LZ4_createStreamDecode() -> *mut LZ4_streamDecode_t {
    unsafe { calloc(1, size_of::<LZ4_streamDecode_t>()).cast() }
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_freeStreamDecode(stream: *mut LZ4_streamDecode_t) -> c_int {
    free(stream.cast());
    0
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_setStreamDecode(
    stream: *mut LZ4_streamDecode_t, dict: Src, size: c_int,
) -> c_int {
    if size < 0 {
        return 0;
    }
    let ctx = stream.cast::<LZ4_streamDecode_t_internal>();
    (*ctx).prefixSize = size as usize;
    (*ctx).prefixEnd = dict.cast::<u8>().wrapping_add(size as usize);
    (*ctx).externalDict = ptr::null();
    (*ctx).extDictSize = 0;
    1
}

#[no_mangle]
pub extern "C" fn LZ4_decoderRingBufferSize(size: c_int) -> c_int {
    if size as u32 > MAX_INPUT { 0 } else { WINDOW as c_int + 64 + size.max(16) }
}

unsafe fn decode_continue(
    stream: *mut LZ4_streamDecode_t, src: Src, dst: Dst, n: c_int, cap: c_int, fast: bool,
) -> c_int {
    let ctx = &mut *stream.cast::<LZ4_streamDecode_t_internal>();
    let contiguous = ctx.prefixSize != 0 && ctx.prefixEnd == dst.cast_const().cast();
    let switched = ctx.prefixSize != 0 && !contiguous;
    let hist = if switched {
        DecodeHistory::external(0, ctx.prefixEnd.wrapping_sub(ctx.prefixSize), ctx.prefixSize)
    } else if !contiguous {
        DecodeHistory::EMPTY
    } else if !fast && ctx.prefixSize >= WINDOW - 1 {
        DecodeHistory::prefix(WINDOW, true)
    } else if ctx.extDictSize == 0 {
        DecodeHistory::prefix(ctx.prefixSize, false)
    } else {
        DecodeHistory::external(ctx.prefixSize, ctx.externalDict, ctx.extDictSize)
    };
    let result = if fast {
        decode_fast(src, dst, cap, hist)
    } else {
        decode_safe(src, dst, n, cap, hist, Decode::Full).0
    };
    if result > 0 {
        let decoded = if fast { cap as usize } else { result as usize };
        if contiguous {
            ctx.prefixSize += decoded;
            ctx.prefixEnd = ctx.prefixEnd.wrapping_add(decoded);
        } else {
            if switched {
                ctx.externalDict = hist.external;
                ctx.extDictSize = hist.ext_size;
            }
            ctx.prefixSize = decoded;
            ctx.prefixEnd = dst.cast::<u8>().wrapping_add(decoded);
        }
    }
    result
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_decompress_safe_continue(
    stream: *mut LZ4_streamDecode_t, src: Src, dst: Dst, n: c_int, cap: c_int,
) -> c_int {
    decode_continue(stream, src, dst, n, cap, false)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_decompress_fast_continue(
    stream: *mut LZ4_streamDecode_t, src: Src, dst: Dst, size: c_int,
) -> c_int {
    decode_continue(stream, src, dst, 0, size, true)
}

macro_rules! export_forward {
    ($name:ident($($arg:ident : $ty:ty),*) = $body:expr) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name($($arg: $ty),*) -> c_int {
            $body
        }
    };
}

export_forward!(LZ4_compress_default(src: Src, dst: Dst, n: c_int, cap: c_int)
    = LZ4_compress_fast(src, dst, n, cap, 1));
export_forward!(LZ4_compress_limitedOutput(src: Src, dst: Dst, n: c_int, cap: c_int)
    = LZ4_compress_default(src, dst, n, cap));
export_forward!(LZ4_compress(src: Src, dst: Dst, n: c_int)
    = LZ4_compress_default(src, dst, n, LZ4_compressBound(n)));
export_forward!(LZ4_compress_limitedOutput_withState(
    state: *mut c_void, src: Src, dst: Dst, n: c_int, cap: c_int)
    = LZ4_compress_fast_extState(state, src, dst, n, cap, 1));
export_forward!(LZ4_compress_withState(state: *mut c_void, src: Src, dst: Dst, n: c_int)
    = LZ4_compress_fast_extState(state, src, dst, n, LZ4_compressBound(n), 1));
export_forward!(LZ4_compress_limitedOutput_continue(
    stream: *mut LZ4_stream_t, src: Src, dst: Dst, n: c_int, cap: c_int)
    = LZ4_compress_fast_continue(stream, src, dst, n, cap, 1));
export_forward!(LZ4_compress_continue(stream: *mut LZ4_stream_t, src: Src, dst: Dst, n: c_int)
    = LZ4_compress_fast_continue(stream, src, dst, n, LZ4_compressBound(n), 1));
export_forward!(LZ4_uncompress(src: Src, dst: Dst, size: c_int)
    = LZ4_decompress_fast(src, dst, size));
export_forward!(LZ4_uncompress_unknownOutputSize(src: Src, dst: Dst, n: c_int, cap: c_int)
    = LZ4_decompress_safe(src, dst, n, cap));

#[no_mangle]
pub extern "C" fn LZ4_sizeofStreamState() -> c_int {
    LZ4_sizeofState()
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_resetStreamState(state: *mut c_void, _input: Dst) -> c_int {
    LZ4_resetStream(state.cast());
    0
}

#[no_mangle]
pub extern "C" fn LZ4_create(_input: Dst) -> *mut c_void {
    LZ4_createStream().cast()
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_slideInputBuffer(state: *mut c_void) -> Dst {
    (*state.cast::<LZ4_stream_t_internal>()).dictionary.cast_mut().cast()
}
