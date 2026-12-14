#![allow(non_snake_case, non_camel_case_types)]

use std::ffi::{c_char, c_int, c_void};
use std::mem::{align_of, size_of, MaybeUninit};
use std::ptr;

const HASH_BYTES: usize = 1 << 14;
const HASH_WORDS: usize = HASH_BYTES / 4;
const WINDOW: usize = 65536;
const DISTANCE: u32 = 65535;
const MAX_INPUT: u32 = 0x7e00_0000;
const U16_LIMIT: c_int = 65547;
const MIN_LENGTH: usize = 13;

type Src = *const c_char;
type Dst = *mut c_char;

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

// Use the platform C allocator for objects whose ownership crosses the C ABI.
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

impl History {
    fn external(self) -> bool {
        matches!(self, Self::External | Self::Context)
    }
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
pub extern "C" fn LZ4_versionString() -> *const c_char {
    b"1.12.0\0".as_ptr().cast()
}

#[no_mangle]
pub extern "C" fn LZ4_compressBound(n: c_int) -> c_int {
    if n as u32 > MAX_INPUT {
        0
    } else {
        n + n / 255 + 16
    }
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
        || (buffer as usize & (align_of::<LZ4_stream_t>() - 1)) != 0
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
            || (table == Table::U32 && ctx.currentOffset > (1 << 30))
            || table == Table::Ptr
            || n >= (HASH_BYTES / 16) as c_int)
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

unsafe fn load_dict(
    stream: *mut LZ4_stream_t,
    dictionary: Src,
    n: c_int,
    slow: bool,
) -> c_int {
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
pub unsafe extern "C" fn LZ4_loadDict(
    stream: *mut LZ4_stream_t,
    dictionary: Src,
    size: c_int,
) -> c_int {
    load_dict(stream, dictionary, size, false)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_loadDictSlow(
    stream: *mut LZ4_stream_t,
    dictionary: Src,
    size: c_int,
) -> c_int {
    load_dict(stream, dictionary, size, true)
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
pub unsafe extern "C" fn LZ4_saveDict(
    stream: *mut LZ4_stream_t,
    buffer: Dst,
    size: c_int,
) -> c_int {
    let ctx = &mut *stream.cast::<LZ4_stream_t_internal>();
    let n = (size.max(0) as usize).min(WINDOW).min(ctx.dictSize as usize);
    if n != 0 {
        ptr::copy(
            ctx.dictionary.add(ctx.dictSize as usize - n),
            buffer.cast(),
            n,
        );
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
                    p.wrapping_sub(self.source as usize as u32)
                        .wrapping_add(self.start)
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
        let current = self.start + ip as u32;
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
            self.locate(next, current, 8)
                .filter(|m| read8(m.p) == read8(p))
        };
        let index = if extended.is_some() {
            next
        } else {
            self.resolve(table.get(h), h)
        };
        table.put(h, current);
        let m = extended.or_else(|| self.locate(index, current, 4))?;
        if read4(m.p) == read4(p) {
            Some((m, current - index))
        } else {
            None
        }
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
unsafe fn put_byte(dst: *mut u8, pos: &mut usize, b: u8) {
    *dst.add(*pos) = b;
    *pos += 1;
}

#[inline]
unsafe fn put_length(dst: *mut u8, pos: &mut usize, mut len: usize) {
    let whole = len / 255;
    if whole != 0 {
        ptr::write_bytes(dst.add(*pos), 255, whole);
        *pos += whole;
        len %= 255;
    }
    put_byte(dst, pos, len as u8);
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
    if input as u32 > MAX_INPUT
        || (output != Output::Unlimited && capacity <= 0)
        || dst.is_null()
    {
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
        (
            dict.dictionary,
            dict.dictSize,
            start.wrapping_sub(dict.currentOffset),
        )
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
    if n >= MIN_LENGTH {
        let table = HashTable {
            words: ctx.hashTable.as_mut_ptr(),
            kind,
            source: src,
            start,
        };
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
        let mut filled_ip = 0usize;
        let mut immediate = None;
        'sequences: loop {
            let (mut ip, m, offset) = if let Some((m, offset)) = immediate.take() {
                (anchor, m, offset)
            } else {
                let mut step = 1usize;
                let mut search = (acceleration as usize) << 6;
                let (mut ip, mut m, offset) = loop {
                    let ip = probe;
                    probe += step;
                    step = search >> 6;
                    search += 1;
                    if probe > mf {
                        break 'sequences;
                    }

                    let p = src.add(ip);
                    let h = hash(p, kind);
                    let current = start + ip as u32;
                    let index = space.resolve(table.get(h), h);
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
                (ip, m, offset)
            };

            let token = op;
            let literals = ip - anchor;
            op += 1;
            if output == Output::Limited && cap - op < literals + 8 + literals / 255 {
                return 0;
            }
            if output == Output::Fill
                && cap - op < literals + (literals + 240) / 255 + 11
            {
                op = token;
                break;
            }
            *dst.add(token) = (literals.min(15) as u8) << 4;
            if literals >= 15 {
                put_length(dst, &mut op, literals - 15);
            }
            if literals != 0 {
                ptr::copy_nonoverlapping(src.add(anchor), dst.add(op), literals);
                op += literals;
            }

            ptr::write_unaligned(dst.add(op).cast::<u16>(), (offset as u16).to_le());
            op += 2;

            let mut code = if m.external {
                let until = match_limit.min(ip + space.size as usize - m.back);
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
                put_length(dst, &mut op, code - 15);
            }

            anchor = ip;
            if ip >= sequence_limit {
                if ip >= mf {
                    break;
                }
                // The external-history pass can now resume using only this block.
                space.history = History::Prefix;
                space.size = 0;
                space.issue = Issue::None;
                sequence_limit = mf;
                output = Output::Limited;
            }
            immediate = space.immediate(&table, ip);
            probe = ip + 1;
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

#[inline]
fn clamp_accel(a: c_int) -> c_int {
    a.clamp(1, 65537)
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
    size_of::<usize>() == 4
        && 0usize.wrapping_sub(dst as usize) < LZ4_compressBound(n) as usize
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
    let issue = if kind == Table::U16 && ctx.currentOffset != 0 {
        Issue::Small
    } else {
        Issue::None
    };
    let output = if cap >= LZ4_compressBound(n) {
        Output::Unlimited
    } else {
        Output::Limited
    };
    compress_block(
        ctx, src, dst, n, ptr::null_mut(), cap, output, kind, History::None, issue,
        clamp_accel(acceleration),
    )
}

unsafe fn compress_exact(
    state: *mut c_void,
    src: Src,
    dst: Dst,
    n: c_int,
    cap: c_int,
    acceleration: c_int,
) -> c_int {
    let s = LZ4_initStream(state, size_of::<LZ4_stream_t>());
    if s.is_null() {
        return 0;
    }
    let ctx = &mut *s.cast::<LZ4_stream_t_internal>();
    prepare(ctx, n, Table::U32);
    compress_block(
        ctx, src, dst, n, ptr::null_mut(), cap, Output::Limited, Table::U32,
        History::None, Issue::None, clamp_accel(acceleration),
    )
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compress_fast_extState_fastReset(
    state: *mut c_void,
    src: Src,
    dst: Dst,
    n: c_int,
    cap: c_int,
    acceleration: c_int,
) -> c_int {
    if state.is_null() {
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
    state: *mut c_void,
    src: Src,
    dst: Dst,
    n: c_int,
    cap: c_int,
    acceleration: c_int,
) -> c_int {
    let s = LZ4_initStream(state, size_of::<LZ4_stream_t>());
    if s.is_null() {
        return 0;
    }
    LZ4_compress_fast_extState_fastReset(state, src, dst, n, cap, acceleration)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compress_fast(
    src: Src,
    dst: Dst,
    n: c_int,
    cap: c_int,
    acceleration: c_int,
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
        *n = if room > 16 {
            ((room - 16) / 256 * 255) as c_int
        } else {
            0
        };
    }
    let s = LZ4_initStream(state, size_of::<LZ4_stream_t>());
    if s.is_null() {
        return 0;
    }
    let input = *n;
    let ctx = &mut *s.cast::<LZ4_stream_t_internal>();
    let r = if cap >= LZ4_compressBound(input) {
        fast_reset(ctx, src, dst, input, cap, acceleration)
    } else {
        compress_block(
            ctx, src, dst, input, n, cap, Output::Fill, choose_table(src, input),
            History::None, Issue::None, clamp_accel(acceleration),
        )
    };
    if reset_after {
        LZ4_resetStream(s);
    }
    r
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compress_destSize_extState(
    state: *mut c_void,
    src: Src,
    dst: Dst,
    n: *mut c_int,
    cap: c_int,
    acceleration: c_int,
) -> c_int {
    dest_size(state, src, dst, n, cap, acceleration, true)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compress_destSize(
    src: Src,
    dst: Dst,
    n: *mut c_int,
    cap: c_int,
) -> c_int {
    let mut state = MaybeUninit::<LZ4_stream_t>::uninit();
    dest_size(state.as_mut_ptr().cast(), src, dst, n, cap, 1, false)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compress_fast_continue(
    stream: *mut LZ4_stream_t,
    src: Src,
    dst: Dst,
    n: c_int,
    cap: c_int,
    acceleration: c_int,
) -> c_int {
    if output_may_wrap(dst, n) {
        let r = compress_exact(stream.cast(), src, dst, n, cap, acceleration);
        LZ4_loadDict(stream, src, n);
        return r;
    }
    let ctx = &mut *stream.cast::<LZ4_stream_t_internal>();
    let src_bytes = src.cast::<u8>();
    let mut dict_end = if ctx.dictSize == 0 {
        ptr::null()
    } else {
        ctx.dictionary.wrapping_add(ctx.dictSize as usize)
    };

    if ctx.dictSize == 0 && ctx.dictCtx.is_null() && n >= (HASH_BYTES / 16) as c_int {
        prepare(ctx, n, Table::U32);
    }
    renorm(ctx, n);
    let acceleration = clamp_accel(acceleration);
    if ctx.dictSize < 4 && dict_end != src_bytes && n > 0 && ctx.dictCtx.is_null() {
        ctx.dictSize = 0;
        ctx.dictionary = src_bytes;
        dict_end = src_bytes;
    }
    let src_end = src_bytes.wrapping_offset(n as isize) as usize;
    if src_end > ctx.dictionary as usize && (src_bytes as usize) < dict_end as usize {
        let len = (dict_end as usize).saturating_sub(src_end).min(WINDOW);
        ctx.dictSize = if len < 4 { 0 } else { len as u32 };
        ctx.dictionary = dict_end.wrapping_sub(ctx.dictSize as usize);
    }

    if dict_end == src_bytes {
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
        if n >= ((HASH_BYTES / 8).min(4096)) as c_int {
            let d = ctx.dictCtx;
            ptr::copy(d, ctx as *mut LZ4_stream_t_internal, 1);
            (History::External, Issue::None)
        } else {
            (History::Context, Issue::None)
        }
    } else if small_dict(ctx) {
        (History::External, Issue::Small)
    } else {
        (History::External, Issue::None)
    };
    let r = compress_block(
        ctx, src, dst, n, ptr::null_mut(), cap, Output::Limited, Table::U32,
        history, issue, acceleration,
    );
    ctx.dictionary = src_bytes;
    ctx.dictSize = n as u32;
    r
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_compress_forceExtDict(
    stream: *mut LZ4_stream_t,
    src: Src,
    dst: Dst,
    n: c_int,
) -> c_int {
    let ctx = &mut *stream.cast::<LZ4_stream_t_internal>();
    renorm(ctx, n);
    let issue = if small_dict(ctx) { Issue::Small } else { Issue::None };
    let r = compress_block(
        ctx, src, dst, n, ptr::null_mut(), 0, Output::Unlimited, Table::U32,
        History::External, issue, 1,
    );
    ctx.dictionary = src.cast();
    ctx.dictSize = n as u32;
    r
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
        Self {
            prefix,
            external: dict,
            ext_size: size,
            external_mode: true,
            full_prefix: false,
        }
    }
}

fn dictionary_history(dst: Dst, dict: Src, size: usize, full_ok: bool) -> DecodeHistory {
    if size == 0 {
        DecodeHistory::EMPTY
    } else if dict.cast::<u8>().wrapping_add(size) == dst.cast_const().cast() {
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
        if b != 255 {
            return Some(length);
        }
        if size_of::<usize>() < 8 && length > usize::MAX / 2 {
            return None;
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
unsafe fn copy_match(
    dst: *mut u8,
    pos: usize,
    offset: usize,
    mut len: usize,
    hist: DecodeHistory,
    zero_offset: bool,
) {
    if len == 0 {
        return;
    }
    let mut out = dst.add(pos);
    if offset == 0 {
        if zero_offset {
            ptr::write_bytes(out, 0, len);
        }
        return;
    }
    let prefix_bytes = pos.saturating_add(hist.prefix);
    let mut from = if offset > prefix_bytes {
        let outside = offset - prefix_bytes;
        let take = outside.min(len);
        ptr::copy(hist.external.add(hist.ext_size - outside), out, take);
        if take == len {
            return;
        }
        out = out.add(take);
        len -= take;
        dst.wrapping_sub(hist.prefix).cast_const()
    } else {
        out.wrapping_sub(offset).cast_const()
    };
    let mut available = offset;
    while len > available {
        ptr::copy_nonoverlapping(from, out, available);
        out = out.add(available);
        len -= available;
        if available >= 2048 {
            from = from.add(available);
        } else {
            available *= 2;
        }
    }
    ptr::copy_nonoverlapping(from, out, len);
}

// The second return value is set only on rollback, as in the incomplete ABI.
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
            if mode == Decode::Partial || (input == 1 && (*src >> 4) == 0) {
                0
            } else if input > 1 {
                -2
            } else {
                -1
            },
            0,
        );
    }
    if input <= 0 {
        return (-1, 0);
    }
    let n = input as usize;
    let cap = capacity as usize;
    let mut ip = 0usize;
    let mut op = 0usize;
    let mut fast = cap >= 64;
    if fast && hist.external_mode {
        let end = if hist.external.is_null() {
            0
        } else {
            hist.external.wrapping_add(hist.ext_size) as usize
        };
        let low = dst.wrapping_sub(hist.prefix) as usize;
        fast = end.wrapping_sub(low).wrapping_sub(DISTANCE as usize) >= 64;
    }
    let partial = mode == Decode::Partial;
    loop {
        let seq_ip = ip;
        let seq_op = op;
        let failure = |code| {
            if mode == Decode::Incomplete {
                (seq_op as c_int, seq_ip)
            } else {
                (code, 0)
            }
        };
        if ip >= n {
            return failure(-1);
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
            let extra = match read_length(src, &mut ip, n.saturating_sub(15)) {
                Some(v) => v,
                None => return failure(-1),
            };
            ll += extra;
            if fast_sequence && (ll + 64 > cap - op || ll + 64 > n - ip) {
                ip = seq_ip;
                fast = false;
                continue;
            }
        }

        if !fast_sequence && !short && (ll + 12 > cap - op || ll + 8 > n - ip) {
            if mode == Decode::Incomplete {
                return failure(-1);
            }
            if partial {
                ll = ll.min(n - ip).min(cap - op);
            } else if ll != n - ip || ll > cap - op {
                return failure(if ll <= n - ip && ll + 12 > cap - op { -2 } else { -1 });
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
            if ll != 0 {
                ptr::copy(src.add(ip), dst.add(op), ll);
            }
            ip += ll;
            op += ll;
        }
        let offset = read_offset(src, &mut ip);
        let mut ml = (token & 15) as usize;
        if ml == 15 {
            let extra = match read_length(src, &mut ip, n.saturating_sub(6)) {
                Some(v) => v,
                None => return failure(-1),
            };
            ml += extra;
        }
        ml += 4;

        let prefix_available = op.saturating_add(hist.prefix);
        if fast_sequence && ml + 64 >= cap - op {
            fast = false;
        }
        if offset > prefix_available
            && (offset - prefix_available > hist.ext_size || hist.external.is_null())
        {
            return failure(-3);
        }
        if !fast && ml + 5 > cap - op {
            if !partial {
                return failure(-2);
            }
            ml = ml.min(cap - op);
        }
        copy_match(dst, op, offset, ml, hist, true);
        op += ml;
        if op == cap && offset <= prefix_available {
            return (op as c_int, 0);
        }
    }
}

unsafe fn decode_fast(src: Src, dst: Dst, size: c_int, hist: DecodeHistory) -> c_int {
    if size < 0 || src.is_null() {
        return -1;
    }
    let cap = size as usize;
    let src = src.cast::<u8>();
    let dst = dst.cast::<u8>();
    let mut ip = 0usize;
    let mut op = 0usize;
    loop {
        let token = *src.add(ip);
        ip += 1;
        let mut ll = (token >> 4) as usize;
        if ll == 15 {
            match read_length(src, &mut ip, usize::MAX) {
                Some(v) => ll += v,
                None => return -1,
            }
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
            match read_length(src, &mut ip, usize::MAX) {
                Some(v) => ml += v,
                None => return -1,
            }
        }
        ml += 4;
        if ml > cap - op {
            return -1;
        }
        let available = op.saturating_add(hist.prefix);
        if offset > available
            && (offset - available > hist.ext_size || hist.external.is_null())
        {
            return -1;
        }
        copy_match(dst, op, offset, ml, hist, false);
        op += ml;
        if cap - op < 5 {
            return -1;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_decompress_safe(
    src: Src, dst: Dst, n: c_int, cap: c_int,
) -> c_int {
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
    src: Src, dst: Dst, n: c_int, target: c_int, cap: c_int,
    dict: *const c_void, size: usize,
) -> c_int {
    decode_safe(
        src, dst, n, target.min(cap), DecodeHistory::external(0, dict.cast(), size),
        Decode::Partial,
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
    let (r, consumed) = decode_safe(
        src, dst, *n, cap, dictionary_history(dst, dict, size as usize, false),
        Decode::Incomplete,
    );
    if r >= 0 {
        *n = consumed as c_int;
    }
    r
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_decompress_fast(src: Src, dst: Dst, size: c_int) -> c_int {
    decode_fast(src, dst, size, DecodeHistory::EMPTY)
}

#[no_mangle]
pub unsafe extern "C" fn LZ4_decompress_fast_withPrefix64k(
    src: Src, dst: Dst, size: c_int,
) -> c_int {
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
    let ctx = &mut *stream.cast::<LZ4_streamDecode_t_internal>();
    ctx.prefixSize = size as usize;
    ctx.prefixEnd = dict.cast::<u8>().wrapping_add(size as usize);
    ctx.externalDict = ptr::null();
    ctx.extDictSize = 0;
    1
}

#[no_mangle]
pub extern "C" fn LZ4_decoderRingBufferSize(size: c_int) -> c_int {
    if size as u32 > MAX_INPUT {
        0
    } else {
        WINDOW as c_int + 64 + size.max(16)
    }
}

unsafe fn decode_continue(
    stream: *mut LZ4_streamDecode_t,
    src: Src,
    dst: Dst,
    n: c_int,
    cap: c_int,
    fast: bool,
) -> c_int {
    let ctx = &mut *stream.cast::<LZ4_streamDecode_t_internal>();
    let contiguous = ctx.prefixSize != 0 && ctx.prefixEnd == dst.cast_const().cast();
    let switched = ctx.prefixSize != 0 && !contiguous;
    let hist = if switched {
        DecodeHistory::external(
            0, ctx.prefixEnd.wrapping_sub(ctx.prefixSize), ctx.prefixSize,
        )
    } else if !contiguous {
        DecodeHistory::EMPTY
    } else if !fast && ctx.prefixSize >= WINDOW - 1 {
        DecodeHistory::prefix(WINDOW, true)
    } else if ctx.extDictSize == 0 {
        DecodeHistory::prefix(ctx.prefixSize, false)
    } else {
        DecodeHistory::external(ctx.prefixSize, ctx.externalDict, ctx.extDictSize)
    };
    let r = if fast {
        decode_fast(src, dst, cap, hist)
    } else {
        decode_safe(src, dst, n, cap, hist, Decode::Full).0
    };
    if r > 0 {
        let decoded = if fast { cap as usize } else { r as usize };
        if contiguous {
            ctx.prefixSize += decoded;
        } else {
            if switched {
                ctx.externalDict = hist.external;
                ctx.extDictSize = hist.ext_size;
            }
            ctx.prefixSize = decoded;
        }
        ctx.prefixEnd = dst.cast::<u8>().wrapping_add(decoded);
    }
    r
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
    ($name:ident($($arg:ident : $ty:ty),*) -> $ret:ty = $body:expr) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name($($arg: $ty),*) -> $ret {
            $body
        }
    };
}

export_forward!(LZ4_compress_default(src: Src, dst: Dst, n: c_int, cap: c_int)
    -> c_int = LZ4_compress_fast(src, dst, n, cap, 1));
export_forward!(LZ4_compress_limitedOutput(src: Src, dst: Dst, n: c_int, cap: c_int)
    -> c_int = LZ4_compress_default(src, dst, n, cap));
export_forward!(LZ4_compress(src: Src, dst: Dst, n: c_int)
    -> c_int = LZ4_compress_default(src, dst, n, LZ4_compressBound(n)));
export_forward!(LZ4_compress_limitedOutput_withState(
    state: *mut c_void, src: Src, dst: Dst, n: c_int, cap: c_int)
    -> c_int = LZ4_compress_fast_extState(state, src, dst, n, cap, 1));
export_forward!(LZ4_compress_withState(state: *mut c_void, src: Src, dst: Dst, n: c_int)
    -> c_int = LZ4_compress_fast_extState(state, src, dst, n, LZ4_compressBound(n), 1));
export_forward!(LZ4_compress_limitedOutput_continue(
    stream: *mut LZ4_stream_t, src: Src, dst: Dst, n: c_int, cap: c_int)
    -> c_int = LZ4_compress_fast_continue(stream, src, dst, n, cap, 1));
export_forward!(LZ4_compress_continue(stream: *mut LZ4_stream_t, src: Src, dst: Dst, n: c_int)
    -> c_int = LZ4_compress_fast_continue(stream, src, dst, n, LZ4_compressBound(n), 1));
export_forward!(LZ4_uncompress(src: Src, dst: Dst, size: c_int)
    -> c_int = LZ4_decompress_fast(src, dst, size));
export_forward!(LZ4_uncompress_unknownOutputSize(src: Src, dst: Dst, n: c_int, cap: c_int)
    -> c_int = LZ4_decompress_safe(src, dst, n, cap));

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
