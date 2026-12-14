#![crate_type = "cdylib"]
#![allow(non_camel_case_types)]

use std::cell::Cell;
use std::ffi::{c_char, c_int, c_long, c_void};
use std::ptr::{self, null, null_mut};
use std::slice;
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering::Relaxed};

pub type stbi_uc = u8;
pub type stbi_us = u16;

#[allow(non_upper_case_globals)]
pub const STBI_default: c_int = 0;
#[allow(non_upper_case_globals)]
pub const STBI_grey: c_int = 1;
#[allow(non_upper_case_globals)]
pub const STBI_grey_alpha: c_int = 2;
#[allow(non_upper_case_globals)]
pub const STBI_rgb: c_int = 3;
#[allow(non_upper_case_globals)]
pub const STBI_rgb_alpha: c_int = 4;
#[allow(non_upper_case_globals)]
pub const STBI_type_unsupported: c_int = 0;
#[allow(non_upper_case_globals)]
pub const STBI_type_jpeg: c_int = JPEG;
#[allow(non_upper_case_globals)]
pub const STBI_type_png: c_int = PNG;
#[allow(non_upper_case_globals)]
pub const STBI_type_gif: c_int = GIF;
#[allow(non_upper_case_globals)]
pub const STBI_type_bmp: c_int = BMP;
#[allow(non_upper_case_globals)]
pub const STBI_type_psd: c_int = PSD;
#[allow(non_upper_case_globals)]
pub const STBI_type_pnm: c_int = PNM;
#[allow(non_upper_case_globals)]
pub const STBI_type_hdr: c_int = HDR;
#[allow(non_upper_case_globals)]
pub const STBI_type_tga: c_int = TGA;

#[repr(C)]
pub struct FILE {
    _opaque: [u8; 0],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct stbi_io_callbacks {
    pub read: Option<unsafe extern "C" fn(*mut c_void, *mut c_char, c_int) -> c_int>,
    pub skip: Option<unsafe extern "C" fn(*mut c_void, c_int)>,
    pub eof: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct stbi_info_res {
    pub r#type: c_int,
    pub x: c_int,
    pub y: c_int,
    pub comp: c_int,
    pub is_16_bit: c_int,
    pub is_hdr: c_int,
    pub is_iphone_png: c_int,
}

extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn realloc(p: *mut c_void, n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn fopen(name: *const c_char, mode: *const c_char) -> *mut FILE;
    fn fclose(f: *mut FILE) -> c_int;
    fn fread(p: *mut c_void, size: usize, n: usize, f: *mut FILE) -> usize;
    fn fseek(f: *mut FILE, off: c_long, whence: c_int) -> c_int;
    fn ftell(f: *mut FILE) -> c_long;
    fn fgetc(f: *mut FILE) -> c_int;
    fn ungetc(ch: c_int, f: *mut FILE) -> c_int;
    fn feof(f: *mut FILE) -> c_int;
    fn ferror(f: *mut FILE) -> c_int;
}

const JPEG: i32 = 1;
const PNG: i32 = 2;
const GIF: i32 = 3;
const BMP: i32 = 4;
const PSD: i32 = 5;
const PNM: i32 = 6;
const HDR: i32 = 7;
const TGA: i32 = 8;
const MAX_DIM: usize = 1 << 24;
const MAX_SIZE: usize = i32::MAX as usize;

type R<T> = Result<T, &'static [u8]>;
const OOM: &[u8] = b"outofmem\0";
const LARGE: &[u8] = b"too large\0";
const UNKNOWN: &[u8] = b"unknown image type\0";
const CORRUPT: &[u8] = b"corrupt\0";
const HUFF: &[u8] = b"bad huffman code\0";
const EOF: &[u8] = b"outofdata\0";

thread_local! {
    static REASON: Cell<*const c_char> = const { Cell::new(null()) };
}

fn reason(s: &'static [u8]) {
    if !s.is_empty() {
        REASON.with(|r| r.set(s.as_ptr().cast()));
    }
}

#[no_mangle]
pub extern "C" fn stbi_failure_reason() -> *const c_char {
    REASON.with(Cell::get)
}

#[no_mangle]
pub unsafe extern "C" fn stbi_image_free(p: *mut c_void) {
    free(p);
}

macro_rules! option {
    ($global:ident, $local:ident, $set:ident, $thread:ident, $get:ident) => {
        static $global: AtomicI32 = AtomicI32::new(0);
        thread_local! {
            static $local: Cell<Option<i32>> = const { Cell::new(None) };
        }
        #[no_mangle]
        pub extern "C" fn $set(v: c_int) {
            $global.store(v, Relaxed);
        }
        #[no_mangle]
        pub extern "C" fn $thread(v: c_int) {
            $local.with(|c| c.set(Some(v)));
        }
        fn $get() -> bool {
            $local.with(|c| c.get().unwrap_or_else(|| $global.load(Relaxed))) != 0
        }
    };
}

option!(FLIP, TFLIP, stbi_set_flip_vertically_on_load, stbi_set_flip_vertically_on_load_thread, flip);
option!(IPHONE, TIPHONE, stbi_convert_iphone_png_to_rgb, stbi_convert_iphone_png_to_rgb_thread, iphone);
option!(UNPRE, TUNPRE, stbi_set_unpremultiply_on_load, stbi_set_unpremultiply_on_load_thread, unpre);

macro_rules! setting {
    ($state:ident, $set:ident, $initial:expr, $transform:expr) => {
        static $state: AtomicU32 = AtomicU32::new(($initial as f32).to_bits());
        #[no_mangle]
        pub extern "C" fn $set(v: f32) {
            $state.store(($transform)(v).to_bits(), Relaxed);
        }
    };
}

setting!(L2G, stbi_ldr_to_hdr_gamma, 2.2, |v: f32| v);
setting!(L2S, stbi_ldr_to_hdr_scale, 1.0, |v: f32| v);
setting!(H2G, stbi_hdr_to_ldr_gamma, 1.0f32 / 2.2f32, |v: f32| 1.0 / v);
setting!(H2S, stbi_hdr_to_ldr_scale, 1.0, |v: f32| 1.0 / v);

fn product(factors: &[usize]) -> R<usize> {
    let mut p = 1usize;
    for &f in factors {
        p = p.checked_mul(f).filter(|&v| v <= MAX_SIZE).ok_or(LARGE)?;
    }
    Ok(p)
}

fn zeros<T: Copy + Default>(n: usize) -> R<Vec<T>> {
    product(&[n, std::mem::size_of::<T>()])?;
    let mut v = Vec::new();
    v.try_reserve_exact(n).map_err(|_| OOM)?;
    v.resize(n, T::default());
    Ok(v)
}

fn extend<T: Copy>(v: &mut Vec<T>, data: &[T]) -> R<()> {
    v.try_reserve(data.len()).map_err(|_| OOM)?;
    v.extend_from_slice(data);
    Ok(())
}

unsafe fn assign<T>(p: *mut T, v: T) {
    if !p.is_null() {
        p.write(v);
    }
}

unsafe fn export<T: Copy>(v: &[T], extra: usize) -> R<*mut T> {
    let sz = product(&[v.len(), std::mem::size_of::<T>()])?;
    let n = sz.checked_add(extra).filter(|&n| n <= MAX_SIZE).ok_or(LARGE)?;
    let p = malloc(n).cast::<T>();
    if p.is_null() {
        return Err(OOM);
    }
    ptr::copy_nonoverlapping(v.as_ptr(), p, v.len());
    Ok(p)
}

unsafe fn input<'a>(p: *const u8, n: c_int) -> &'a [u8] {
    if p.is_null() || n <= 0 { &[] } else { slice::from_raw_parts(p, n as usize) }
}

struct Stream<'a> {
    mem: &'a [u8],
    io: Option<(stbi_io_callbacks, *mut c_void)>,
    buf: [u8; 128],
    p: usize,
    end: usize,
    original: usize,
    live: bool,
}

impl<'a> Stream<'a> {
    fn memory(mem: &'a [u8]) -> Self {
        Self { mem, io: None, buf: [0; 128], p: 0, end: mem.len(), original: mem.len(), live: false }
    }

    unsafe fn callbacks(c: *const stbi_io_callbacks, user: *mut c_void) -> Self {
        let mut s = Self::memory(&[]);
        if let Some(c) = c.as_ref().filter(|c| c.read.is_some()) {
            s.io = Some((*c, user));
            s.live = true;
            s.refill();
            s.original = s.end;
        }
        s
    }

    fn refill(&mut self) {
        if let Some((c, u)) = self.io {
            let n = unsafe { c.read.unwrap()(u, self.buf.as_mut_ptr().cast(), 128) };
            self.p = 0;
            self.end = n.clamp(0, 128) as usize;
            if self.end == 0 {
                self.live = false;
                self.buf[0] = 0;
                self.end = 1;
            }
        }
    }

    fn rewind(&mut self) {
        self.p = 0;
        self.end = self.original;
    }

    fn stop(&mut self) {
        if let Some((c, u)) = self.io {
            if self.p < self.end {
                if let Some(skip) = c.skip {
                    unsafe { skip(u, -((self.end - self.p) as i32)) };
                }
            }
        }
    }

    fn byte(&mut self) -> u8 {
        if self.p >= self.end && self.live {
            self.refill();
        }
        if self.p >= self.end {
            return 0;
        }
        let b = if self.io.is_some() { self.buf[self.p] } else { self.mem[self.p] };
        self.p += 1;
        b
    }

    fn eof(&self) -> bool {
        if let Some((c, u)) = self.io {
            if let Some(eof) = c.eof {
                if unsafe { eof(u) } == 0 {
                    return false;
                }
            }
            if !self.live {
                return true;
            }
        }
        self.p >= self.end
    }

    fn skip(&mut self, n: usize) {
        let have = self.end.saturating_sub(self.p);
        if n <= have {
            self.p += n;
        } else if let Some((c, u)) = self.io {
            self.p = self.end;
            if let Some(skip) = c.skip {
                let n = n - have;
                if n <= MAX_SIZE {
                    unsafe { skip(u, n as c_int) };
                }
            } else {
                for _ in 0..n - have {
                    if self.eof() { break; }
                    self.byte();
                }
            }
        } else {
            self.p = self.p.saturating_add(n);
        }
    }

    fn skip_c(&mut self, n: i32) {
        if n < 0 { self.p = self.end; } else { self.skip(n as usize); }
    }

    fn getn(&mut self, out: &mut [u8]) -> bool {
        let n = out.len();
        let have = self.end.saturating_sub(self.p);
        if let Some((c, u)) = self.io {
            let k = n.min(have);
            out[..k].copy_from_slice(&self.buf[self.p..self.p + k]);
            self.p += k;
            if n > k {
                if n - k > MAX_SIZE { return false; }
                let got = unsafe { c.read.unwrap()(u, out[k..].as_mut_ptr().cast(), (n - k) as i32) };
                return got == (n - k) as i32;
            }
            true
        } else if n <= have {
            out.copy_from_slice(&self.mem[self.p..self.p + n]);
            self.p += n;
            true
        } else {
            false
        }
    }

    fn bytes(&mut self, n: usize) -> R<Vec<u8>> {
        if self.io.is_none() && n > self.end.saturating_sub(self.p) {
            return Err(EOF);
        }
        let mut v = zeros(n)?;
        if self.getn(&mut v) { Ok(v) } else { Err(EOF) }
    }

    fn be(&mut self) -> u16 { u16::from_be_bytes([self.byte(), self.byte()]) }
    fn le(&mut self) -> u16 { u16::from_le_bytes([self.byte(), self.byte()]) }
    fn be32(&mut self) -> u32 { (u32::from(self.be()) << 16) | u32::from(self.be()) }
    fn le32(&mut self) -> u32 { u32::from(self.le()) | (u32::from(self.le()) << 16) }

    fn signature(&mut self, sig: &[u8]) -> bool {
        sig.iter().all(|&b| self.byte() == b)
    }

    fn test(&mut self, sig: &[u8]) -> bool {
        let yes = self.signature(sig);
        self.rewind();
        yes
    }
}

unsafe extern "C" fn stdio_read(u: *mut c_void, p: *mut c_char, n: c_int) -> c_int {
    fread(p.cast(), 1, n as usize, u.cast()) as c_int
}

unsafe extern "C" fn stdio_skip(u: *mut c_void, n: c_int) {
    let f = u.cast();
    fseek(f, n as c_long, 1);
    let ch = fgetc(f);
    if ch != -1 { ungetc(ch, f); }
}

unsafe extern "C" fn stdio_eof(u: *mut c_void) -> c_int {
    (feof(u.cast()) != 0 || ferror(u.cast()) != 0) as c_int
}

static STDIO: stbi_io_callbacks = stbi_io_callbacks {
    read: Some(stdio_read),
    skip: Some(stdio_skip),
    eof: Some(stdio_eof),
};

unsafe fn file_stream(f: *mut FILE) -> Stream<'static> {
    if f.is_null() { Stream::memory(&[]) } else { Stream::callbacks(&STDIO, f.cast()) }
}

unsafe fn by_name<T>(name: *const c_char, default: T, error: bool, f: impl FnOnce(*mut FILE) -> T) -> T {
    let file = if name.is_null() { null_mut() } else { fopen(name, c"rb".as_ptr()) };
    if file.is_null() {
        if error { reason(b"can't fopen\0"); }
        return default;
    }
    let result = f(file);
    fclose(file);
    result
}

#[derive(Clone)]
struct Codes {
    first: [u32; 17],
    offset: [usize; 17],
    count: [u32; 17],
    values: [u16; 288],
    depth: usize,
}

impl Codes {
    fn new(lens: &[u8], values: Option<&[u8]>, depth: usize) -> R<Self> {
        let mut t = Self { first: [0; 17], offset: [0; 17], count: [0; 17], values: [0; 288], depth };
        if lens.len() > 288 { return Err(b"bad size list\0"); }
        for &n in lens {
            if n as usize > depth { return Err(b"bad sizes\0"); }
            if n != 0 { t.count[n as usize] += 1; }
        }
        let mut c = 0;
        let mut n = 0;
        for i in 1..=depth {
            t.first[i] = c;
            t.offset[i] = n;
            if c + t.count[i] > 1 << i { return Err(b"bad codelengths\0"); }
            c = (c + t.count[i]) << 1;
            n += t.count[i] as usize;
        }
        let mut cursor = t.offset;
        for (i, &n) in lens.iter().enumerate() {
            if n != 0 {
                t.values[cursor[n as usize]] = values.map_or(i as u16, |v| v[i] as u16);
                cursor[n as usize] += 1;
            }
        }
        Ok(t)
    }

    fn decode(&self, mut bit: impl FnMut() -> R<u32>) -> R<usize> {
        let mut c = 0u32;
        for i in 1..=self.depth {
            c = (c << 1) | bit()?;
            let d = c.wrapping_sub(self.first[i]);
            if d < self.count[i] {
                return Ok(self.values[self.offset[i] + d as usize] as usize);
            }
        }
        Err(HUFF)
    }
}

struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    word: u32,
    count: u32,
    hit_eof: bool,
}

impl<'a> Bits<'a> {
    fn new(data: &'a [u8]) -> Self { Self { data, pos: 0, word: 0, count: 0, hit_eof: false } }

    fn byte(&mut self) -> u8 {
        match self.data.get(self.pos) {
            Some(&b) => { self.pos += 1; b }
            None => 0,
        }
    }

    fn fill(&mut self) {
        while self.count <= 24 {
            if self.word >= (1u32 << self.count) {
                self.pos = self.data.len();
                return;
            }
            let b = self.byte();
            self.word |= u32::from(b) << self.count;
            self.count += 8;
        }
    }

    fn take(&mut self, n: u32) -> R<u32> {
        if self.count < n { self.fill(); }
        if self.count < n { return Err(b"unexpected end\0"); }
        let v = self.word & ((1u32 << n) - 1);
        self.word >>= n;
        self.count -= n;
        Ok(v)
    }

    fn symbol(&mut self, t: &Codes) -> R<usize> {
        if self.count < 16 {
            if self.pos == self.data.len() {
                if self.hit_eof { return Err(HUFF); }
                self.hit_eof = true;
                self.count += 16;
            } else {
                self.fill();
            }
        }
        let word = self.word;
        let mut used = 0u32;
        let v = t.decode(|| {
            if used >= self.count { return Err(HUFF); }
            let bit = (word >> used) & 1;
            used += 1;
            Ok(bit)
        })?;
        self.word >>= used;
        self.count -= used;
        Ok(v)
    }
}

struct InflateOut {
    ptr: *mut u8,
    n: usize,
    cap: usize,
    expand: bool,
}

impl InflateOut {
    fn reserve(&mut self, n: usize) -> R<()> {
        let want = self.n.checked_add(n).filter(|&v| v <= u32::MAX as usize).ok_or(OOM)?;
        if want <= self.cap { return Ok(()); }
        if !self.expand { return Err(b"output buffer limit\0"); }
        let mut cap = self.cap.max(1);
        while cap < want {
            cap = cap.checked_mul(2).filter(|&v| v <= u32::MAX as usize).ok_or(OOM)?;
        }
        let q = unsafe { realloc(self.ptr.cast(), cap) }.cast::<u8>();
        if q.is_null() { return Err(OOM); }
        self.ptr = q;
        self.cap = cap;
        Ok(())
    }

    fn bytes(&mut self, b: &[u8]) -> R<()> {
        self.reserve(b.len())?;
        if !b.is_empty() {
            unsafe { ptr::copy_nonoverlapping(b.as_ptr(), self.ptr.add(self.n), b.len()); }
            self.n += b.len();
        }
        Ok(())
    }

    fn repeat(&mut self, distance: usize, n: usize) -> R<()> {
        if distance > self.n { return Err(b"bad dist\0"); }
        self.reserve(n)?;
        unsafe {
            for i in self.n..self.n + n {
                self.ptr.add(i).write(self.ptr.add(i - distance).read());
            }
        }
        self.n += n;
        Ok(())
    }
}

fn deflate_tables(b: &mut Bits<'_>, fixed: bool) -> R<(Codes, Codes)> {
    if fixed {
        let mut a = [8; 288];
        a[144..256].fill(9);
        a[256..280].fill(7);
        return Ok((Codes::new(&a, None, 15)?, Codes::new(&[5; 32], None, 15)?));
    }
    const ORDER: [usize; 19] = [16,17,18,0,8,7,9,6,10,5,11,4,12,3,13,2,14,1,15];
    let nl = b.take(5)? as usize + 257;
    let nd = b.take(5)? as usize + 1;
    let nc = b.take(4)? as usize + 4;
    let mut lengths = [0; 19];
    for &i in &ORDER[..nc] { lengths[i] = b.take(3)? as u8; }
    let table = Codes::new(&lengths, None, 15)?;
    let mut codes = [0; 320];
    let mut i = 0;
    while i < nl + nd {
        let s = b.symbol(&table).map_err(|_| b"bad codelengths\0" as &[u8])?;
        let (v, n) = match s {
            0..=15 => (s as u8, 1),
            16 if i != 0 => (codes[i - 1], b.take(2)? as usize + 3),
            17 => (0, b.take(3)? as usize + 3),
            18 => (0, b.take(7)? as usize + 11),
            _ => return Err(b"bad codelengths\0"),
        };
        if i + n > nl + nd { return Err(b"bad codelengths\0"); }
        codes[i..i+n].fill(v);
        i += n;
    }
    Ok((Codes::new(&codes[..nl], None, 15)?, Codes::new(&codes[nl..nl+nd], None, 15)?))
}

fn inflate(mut data: &[u8], out: &mut InflateOut, header: bool) -> R<()> {
    const LEN: [usize; 29] = [3,4,5,6,7,8,9,10,11,13,15,17,19,23,27,31,35,43,51,59,67,83,99,115,131,163,195,227,258];
    const DIST: [usize; 30] = [1,2,3,4,5,7,9,13,17,25,33,49,65,97,129,193,257,385,513,769,1025,1537,2049,3073,4097,6145,8193,12289,16385,24577];
    if header {
        if data.len() < 3 || u16::from_be_bytes([data[0],data[1]]) % 31 != 0 { return Err(b"bad zlib header\0"); }
        if data[1] & 32 != 0 { return Err(b"no preset dict\0"); }
        if data[0] & 15 != 8 { return Err(b"bad compression\0"); }
        data = &data[2..];
    }
    let mut b = Bits::new(data);
    loop {
        let last = b.take(1)? != 0;
        match b.take(2)? {
            0 => {
                b.take(b.count & 7)?;
                let mut stored = [0; 4];
                for v in &mut stored {
                    *v = if b.count != 0 { b.take(8)? as u8 } else { b.byte() };
                }
                let n = u16::from_le_bytes([stored[0], stored[1]]);
                let nn = u16::from_le_bytes([stored[2], stored[3]]);
                if n ^ nn != 65535 { return Err(b"zlib corrupt\0"); }
                let end = b.pos.checked_add(n as usize).ok_or(b"read past buffer\0" as &[u8])?;
                out.bytes(data.get(b.pos..end).ok_or(b"read past buffer\0" as &[u8])?)?;
                b.pos = end;
            }
            3 => return Err(b""),
            k => {
                let (lt, dt) = deflate_tables(&mut b, k == 1)?;
                loop {
                    match b.symbol(&lt)? {
                        v @ 0..=255 => out.bytes(&[v as u8])?,
                        256 => {
                            if b.hit_eof && b.count < 16 { return Err(b"unexpected end\0"); }
                            break;
                        }
                        v @ 257..=285 => {
                            let i = v - 257;
                            let extra = if (8..28).contains(&i) { ((i - 4) / 4) as u32 } else { 0 };
                            let len = LEN[i] + b.take(extra)? as usize;
                            let j = b.symbol(&dt)?;
                            let base = *DIST.get(j).ok_or(HUFF)?;
                            let dist = base + b.take((j / 2).saturating_sub(1) as u32)? as usize;
                            out.repeat(dist, len)?;
                        }
                        _ => return Err(HUFF),
                    }
                }
            }
        }
        if last { return Ok(()); }
    }
}

struct Inflated(InflateOut);
impl Drop for Inflated {
    fn drop(&mut self) { unsafe { free(self.0.ptr.cast()); } }
}
impl Inflated {
    fn decode(b: &[u8], initial: usize, header: bool) -> R<Self> {
        let p = unsafe { malloc(initial) }.cast::<u8>();
        if p.is_null() { return Err(b""); }
        let mut d = Self(InflateOut { ptr: p, n: 0, cap: initial, expand: true });
        inflate(b, &mut d.0, header)?;
        Ok(d)
    }
    fn bytes(&self) -> &[u8] { unsafe { slice::from_raw_parts(self.0.ptr, self.0.n) } }
    fn release(mut self) -> *mut c_char { std::mem::replace(&mut self.0.ptr, null_mut()).cast() }
}

#[no_mangle]
pub unsafe extern "C" fn stbi_zlib_decode_malloc_guesssize_headerflag(
    p: *const c_char, n: c_int, initial: c_int, outlen: *mut c_int, header: c_int,
) -> *mut c_char {
    if initial < 0 { return null_mut(); }
    match Inflated::decode(input(p.cast(), n), initial as usize, header != 0) {
        Ok(d) => { assign(outlen, d.0.n as c_int); d.release() }
        Err(e) => { reason(e); null_mut() }
    }
}

#[no_mangle]
pub unsafe extern "C" fn stbi_zlib_decode_malloc_guesssize(p: *const c_char, n: c_int, initial: c_int, len: *mut c_int) -> *mut c_char {
    stbi_zlib_decode_malloc_guesssize_headerflag(p, n, initial, len, 1)
}

#[no_mangle]
pub unsafe extern "C" fn stbi_zlib_decode_malloc(p: *const c_char, n: c_int, len: *mut c_int) -> *mut c_char {
    stbi_zlib_decode_malloc_guesssize_headerflag(p, n, 16384, len, 1)
}

#[no_mangle]
pub unsafe extern "C" fn stbi_zlib_decode_noheader_malloc(p: *const c_char, n: c_int, len: *mut c_int) -> *mut c_char {
    stbi_zlib_decode_malloc_guesssize_headerflag(p, n, 16384, len, 0)
}

unsafe fn z_buffer(out: *mut c_char, cap: c_int, p: *const c_char, n: c_int, header: bool) -> c_int {
    if cap < 0 || (cap != 0 && out.is_null()) { return -1; }
    let mut o = InflateOut { ptr: out.cast(), n: 0, cap: cap as usize, expand: false };
    match inflate(input(p.cast(), n), &mut o, header) {
        Ok(()) => o.n as c_int,
        Err(e) => { reason(e); -1 }
    }
}

#[no_mangle]
pub unsafe extern "C" fn stbi_zlib_decode_buffer(out: *mut c_char, cap: c_int, p: *const c_char, n: c_int) -> c_int {
    z_buffer(out, cap, p, n, true)
}

#[no_mangle]
pub unsafe extern "C" fn stbi_zlib_decode_noheader_buffer(out: *mut c_char, cap: c_int, p: *const c_char, n: c_int) -> c_int {
    z_buffer(out, cap, p, n, false)
}

fn meta(t: i32, w: usize, h: usize, n: usize) -> stbi_info_res {
    stbi_info_res { r#type: t, x: w as i32, y: h as i32, comp: n as i32, ..Default::default() }
}

fn dims(w: usize, h: usize) -> R<()> {
    if w > MAX_DIM || h > MAX_DIM { Err(LARGE) } else { Ok(()) }
}

enum Pixels {
    Byte(Vec<u8>),
    Word(Vec<u16>),
    Float(Vec<f32>),
}

struct Image {
    info: stbi_info_res,
    n: usize,
    pixels: Pixels,
}

impl Image {
    fn b(info: stbi_info_res, n: usize, v: Vec<u8>) -> Self {
        Self { info, n, pixels: Pixels::Byte(v) }
    }
    fn w(info: stbi_info_res, n: usize, v: Vec<u16>) -> Self {
        Self { info, n, pixels: Pixels::Word(v) }
    }
    fn f(info: stbi_info_res, n: usize, v: Vec<f32>) -> Self {
        Self { info, n, pixels: Pixels::Float(v) }
    }
}

fn luma(r: u32, g: u32, b: u32) -> u32 { (77*r + 150*g + 29*b) >> 8 }

trait Sample: Copy + Default + Into<u32> {
    const MAX: Self;
    fn sample(v: u32) -> Self;
}
impl Sample for u8 {
    const MAX: Self = u8::MAX;
    fn sample(v: u32) -> Self { v as Self }
}
impl Sample for u16 {
    const MAX: Self = u16::MAX;
    fn sample(v: u32) -> Self { v as Self }
}

fn convert<T: Sample>(v: Vec<T>, n: usize, req: usize) -> R<Vec<T>> {
    if req == 0 || n == req { return Ok(v); }
    let mut dst = zeros(product(&[v.len()/n, req])?)?;
    for (a,b) in v.chunks_exact(n).zip(dst.chunks_exact_mut(req)) {
        let alpha = if n & 1 == 0 { a[n-1] } else { T::MAX };
        if req < 3 {
            b[0] = if n < 3 { a[0] } else { T::sample(luma(a[0].into(),a[1].into(),a[2].into())) };
        } else if n < 3 {
            b[..3].fill(a[0]);
        } else {
            b[..3].copy_from_slice(&a[..3]);
        }
        if req & 1 == 0 { b[req-1] = alpha; }
    }
    Ok(dst)
}

fn vflip<T>(v: &mut [T], row: usize, height: usize) {
    for y in 0..height/2 {
        let lo = y*row;
        let hi = (height-1-y)*row;
        let (a,b) = v.split_at_mut(hi);
        a[lo..lo+row].swap_with_slice(&mut b[..row]);
    }
}

fn check_req(req: c_int) -> R<usize> {
    if (0..=4).contains(&req) { Ok(req as usize) } else { Err(b"bad req_comp\0") }
}

const PNG_SIG: &[u8] = b"\x89PNG\r\n\x1a\n";

struct Png {
    w: usize,
    h: usize,
    bits: usize,
    color: u8,
    n: usize,
    adam: bool,
    ios: bool,
    pn: usize,
    pl: usize,
    palette: [[u8; 4]; 256],
    tr: Option<[u16; 3]>,
    data: Vec<u8>,
}

impl Png {
    fn parse(s: &mut Stream<'_>, header: bool) -> R<Self> {
        if !s.signature(PNG_SIG) { return Err(b"bad png sig\0"); }
        let mut p = Self { w: 0,h: 0,bits: 0,color: 0,n: 0,adam: false,ios: false,pn: 0,pl: 0,palette: [[0;4];256],tr: None,data: Vec::new() };
        loop {
            let len = s.be32() as usize;
            let tag = [s.byte(),s.byte(),s.byte(),s.byte()];
            if p.bits == 0 && tag != *b"CgBI" && tag != *b"IHDR" { return Err(b"first not IHDR\0"); }
            match &tag {
                b"CgBI" => { p.ios = true; s.skip_c(len as i32); }
                b"IHDR" => {
                    if p.bits != 0 { return Err(b"multiple IHDR\0"); }
                    if len != 13 { return Err(b"bad IHDR len\0"); }
                    p.w = s.be32() as usize;
                    p.h = s.be32() as usize;
                    dims(p.w,p.h)?;
                    p.bits = s.byte() as usize;
                    if !matches!(p.bits,1|2|4|8|16) { return Err(b"1/2/4/8/16-bit only\0"); }
                    p.color = s.byte();
                    p.n = match p.color { 0|3 => 1, 2 => 3,4 => 2,6 => 4,_ => return Err(b"bad ctype\0") };
                    if (p.color == 3 && p.bits == 16) || (p.bits < 8 && !matches!(p.color,0|3)) { return Err(b"bad ctype\0"); }
                    if s.byte() != 0 { return Err(b"bad comp method\0"); }
                    if s.byte() != 0 { return Err(b"bad filter method\0"); }
                    p.adam = match s.byte() { 0 => false,1 => true,_ => return Err(b"bad interlace method\0") };
                    if p.w == 0 || p.h == 0 { return Err(b"0-pixel image\0"); }
                    if p.color == 3 { p.pn = 3; }
                    if (1usize << 30) / p.w / (if p.pn != 0 { 4 } else { p.n }) < p.h { return Err(LARGE); }
                    if p.pn != 0 { p.palette.fill([0; 4]); }
                }
                b"PLTE" => {
                    if len > 768 || len % 3 != 0 { return Err(b"invalid PLTE\0"); }
                    p.pl = len / 3;
                    for c in &mut p.palette[..p.pl] {
                        *c = [s.byte(),s.byte(),s.byte(),255];
                    }
                }
                b"tRNS" => {
                    if !p.data.is_empty() { return Err(b"tRNS after IDAT\0"); }
                    if p.pn != 0 {
                        p.pn = 4;
                        if header { return Ok(p); }
                        if p.pl == 0 { return Err(b"tRNS before PLTE\0"); }
                        if len > p.pl { return Err(b"bad tRNS len\0"); }
                        for c in &mut p.palette[..len] { c[3] = s.byte(); }
                    } else {
                        if p.n & 1 == 0 { return Err(b"tRNS with alpha\0"); }
                        if len != 2*p.n { return Err(b"bad tRNS len\0"); }
                        let mut key = [0; 3];
                        if !header {
                            for k in &mut key[..p.n] {
                                let v = s.be();
                                *k = if p.bits == 16 { v } else { (v as u8).wrapping_mul((255 / ((1u16 << p.bits)-1)) as u8) as u16 };
                            }
                        }
                        p.tr = Some(key);
                        if header { return Ok(p); }
                    }
                }
                b"IDAT" => {
                    if p.pn != 0 && p.pl == 0 { return Err(b"no PLTE\0"); }
                    if header { return Ok(p); }
                    if len > 1 << 30 || p.data.len() > MAX_SIZE - len { return Err(b"IDAT size limit\0"); }
                    let v = s.bytes(len)?;
                    extend(&mut p.data, &v)?;
                }
                b"IEND" => {
                    if !header && p.data.is_empty() { return Err(b"no IDAT\0"); }
                    if header { p.pn = 0; }
                    return Ok(p);
                }
                _ => {
                    if tag[0] & 32 == 0 { return Err(b"PNG chunk not known\0"); }
                    s.skip_c(len as i32);
                }
            }
            s.be32();
        }
    }

    fn info(&self) -> stbi_info_res {
        let mut m = meta(PNG,self.w,self.h,if self.pn != 0 { self.pn } else { self.n + usize::from(self.tr.is_some()) });
        m.is_16_bit = (self.bits == 16) as i32;
        m.is_iphone_png = self.ios as i32;
        m
    }

    fn passes(&self) -> &[(usize,usize,usize,usize)] {
        if self.adam { &[(0,0,8,8),(4,0,8,8),(0,4,4,8),(2,0,4,4),(0,2,2,4),(1,0,2,2),(0,1,1,2)] }
        else { &[(0,0,1,1)] }
    }

    fn reconstruct<T: Sample>(&self, mut raw: &[u8], n: usize) -> R<Vec<T>> {
        let mut v = zeros(product(&[self.w,self.h,n])?)?;
        let bpp = (self.n*self.bits).div_ceil(8);
        let mask = if self.bits == 16 { 65535 } else { (1u32 << self.bits)-1 };
        for &(x0,y0,dx,dy) in self.passes() {
            let w = self.w.saturating_sub(x0).div_ceil(dx);
            let h = self.h.saturating_sub(y0).div_ceil(dy);
            if w == 0 || h == 0 { continue; }
            let row = product(&[w,self.n,self.bits])?.div_ceil(8);
            let mut prior = zeros::<u8>(row)?;
            let mut cur = zeros::<u8>(row)?;
            for y in 0..h {
                let (&filter, rest) = raw.split_first().ok_or(b"not enough pixels\0" as &[u8])?;
                let enc = rest.get(..row).ok_or(b"not enough pixels\0" as &[u8])?;
                raw = &rest[row..];
                for i in 0..row {
                    let a = if i >= bpp { cur[i-bpp] as i32 } else { 0 };
                    let b = prior[i] as i32;
                    let c = if i >= bpp { prior[i-bpp] as i32 } else { 0 };
                    let d = match filter {
                        0 => 0,1 => a,2 => b,3 => (a+b)/2,
                        4 => {
                            let t = 3*c-a-b;
                            let lo = a.min(b);
                            let hi = a.max(b);
                            if t <= lo { hi } else if hi <= t { lo } else { c }
                        }
                        _ => return Err(b"invalid filter\0"),
                    };
                    cur[i] = enc[i].wrapping_add(d as u8);
                }
                for x in 0..w {
                    let idx = ((y0+y*dy)*self.w+x0+x*dx)*n;
                    let pixel = &mut v[idx..idx+n];
                    if n > self.n { pixel[n-1] = T::MAX; }
                    for k in 0..self.n {
                        let i = x*self.n+k;
                        let z = match self.bits {
                            16 => u16::from_be_bytes([cur[2*i],cur[2*i+1]]) as u32,
                            8 => cur[i] as u32,
                            b => {
                                let q = i*b;
                                let z = ((cur[q/8] >> (8-b-(q%8))) as u32) & mask;
                                if self.color == 0 { z*(255/mask) } else { z }
                            }
                        };
                        pixel[k] = T::sample(z);
                    }
                    if let Some(tr) = self.tr {
                        if (0..self.n).all(|k| pixel[k].into() == u32::from(tr[k])) {
                            pixel[n-1] = T::default();
                        }
                    }
                }
                std::mem::swap(&mut prior,&mut cur);
            }
        }
        Ok(v)
    }

    fn decode(self, s: &mut Stream<'_>, req: usize) -> R<Image> {
        let initial = (self.w*self.bits).div_ceil(8).checked_mul(self.h*self.n)
            .and_then(|v| v.checked_add(self.h)).ok_or(LARGE)?;
        let raw = Inflated::decode(&self.data,initial,!self.ios)?;
        let mut n = self.n;
        if self.tr.is_some() || (self.pn == 0 && req == n+1 && req != 3) { n += 1; }
        let m = self.info();
        let target = if req != 0 { req } else { m.comp as usize };
        let result = if self.bits == 16 {
            let mut v = self.reconstruct::<u16>(raw.bytes(),n)?;
            if self.ios && iphone() && n > 2 {
                let b = unsafe { slice::from_raw_parts_mut(v.as_mut_ptr().cast::<u8>(),v.len()*2) };
                deiphone(&mut b[..self.w*self.h*n],n);
            }
            s.be32();
            Image::w(m,target,convert(v,n,target)?)
        } else {
            let mut v = self.reconstruct::<u8>(raw.bytes(),n)?;
            if self.ios && iphone() && n > 2 { deiphone(&mut v,n); }
            if self.pn != 0 {
                let np = if req >= 3 { req } else { self.pn };
                let mut dest = zeros(product(&[v.len(),np])?)?;
                for (p,&i) in dest.chunks_exact_mut(np).zip(v.iter()) {
                    p.copy_from_slice(&self.palette[i as usize][..np]);
                }
                n = np;
                v = dest;
            }
            s.be32();
            Image::b(m,target,convert(v,n,target)?)
        };
        Ok(result)
    }
}

fn deiphone(v: &mut [u8], n: usize) {
    let undo = n == 4 && unpre();
    for p in v.chunks_exact_mut(n) {
        p.swap(0,2);
        if undo && p[3] != 0 {
            let a = p[3] as u32;
            for c in &mut p[..3] { *c = ((*c as u32 * 255+a/2)/a) as u8; }
        }
    }
}

struct Bmp {
    m: stbi_info_res,
    bpp: usize,
    hsz: usize,
    offset: usize,
    extra: usize,
    masks: [u32;4],
    all_a: u8,
}

impl Bmp {
    fn parse(s: &mut Stream<'_>) -> R<Self> {
        if !s.signature(b"BM") { return Err(b"not BMP\0"); }
        s.le32();
        s.le();
        s.le();
        let offset = s.le32() as usize;
        let hsz = s.le32() as usize;
        if offset > MAX_SIZE { return Err(b"bad BMP\0"); }
        if !matches!(hsz,12|40|56|108|124) { return Err(b"unknown BMP\0"); }
        let (w,h) = if hsz == 12 { (s.le() as usize,s.le() as usize) } else { (s.le32() as usize,s.le32() as usize) };
        if s.le() != 1 { return Err(b"bad BMP\0"); }
        let bpp = s.le() as usize;
        let mut masks = [0;4];
        let mut extra = 14;
        let mut all_a = 255;
        if hsz != 12 {
            let compress = s.le32() as i32;
            if matches!(compress,1|2) { return Err(b"BMP RLE\0"); }
            if compress >= 4 { return Err(b"BMP JPEG/PNG\0"); }
            if compress == 3 && !matches!(bpp,16|32) { return Err(b"bad BMP\0"); }
            for _ in 0..5 { s.le32(); }
            if hsz == 40 {
                if compress == 3 {
                    masks = [s.le32(),s.le32(),s.le32(),0];
                    extra += 12;
                    if masks[0] == masks[1] && masks[1] == masks[2] { return Err(b"bad BMP\0"); }
                } else if compress != 0 && matches!(bpp,16|32) {
                    return Err(b"bad BMP\0");
                }
            } else {
                for mask in &mut masks { *mask = s.le32(); }
                if hsz >= 108 { for _ in 0..13 { s.le32(); } }
                if hsz == 124 { for _ in 0..4 { s.le32(); } }
            }
            if compress == 0 {
                masks = match bpp {
                    16 => [0x7c00,0x03e0,0x001f,0],
                    32 => { all_a = 0; [0xff0000,0xff00,0xff,0] }
                    _ => [0;4],
                };
            }
        }
        let n = if masks[3] == 0 || (bpp == 24 && masks[3] == 0xff000000) { 3 } else { 4 };
        Ok(Self { m: meta(BMP,w,h,n), bpp,hsz,offset,extra,masks,all_a })
    }

    fn decode(mut self, s: &mut Stream<'_>, req: usize) -> R<Image> {
        let w = self.m.x as u32 as usize;
        let h_raw = self.m.y as u32 as usize;
        if w == 0 || h_raw == 0 || w > MAX_DIM || h_raw > MAX_DIM { return Err(b"bad size\0"); }
        let h = self.m.y.unsigned_abs() as usize;
        let flip_file = self.m.y > 0;
        self.m.y = h as i32;
        let gap = self.offset.checked_sub(self.hsz+self.extra).ok_or(b"bad header\0" as &[u8])?;
        let entry = if self.hsz == 12 { 3 } else { 4 };
        let pc = if (self.hsz == 12 && self.bpp < 24) || self.bpp < 16 { gap/entry } else { 0 };
        let mut pal = [[0u8;3];256];
        if pc == 0 {
            if gap > 1024 { return Err(b"bad offset\0"); }
            s.skip(gap);
        }
        let target = if req >= 3 { req } else { self.m.comp as usize };
        let mut out = zeros(product(&[w,h,target])?)?;
        if self.bpp < 16 {
            if pc == 0 || pc > 256 { return Err(b"invalid\0"); }
            for p in &mut pal[..pc] {
                let (b,g,r) = (s.byte(),s.byte(),s.byte());
                *p = [r,g,b];
                if entry == 4 { s.byte(); }
            }
            s.skip(gap-pc*entry);
            if !matches!(self.bpp,1|4|8) { return Err(b"bad bpp\0"); }
        }
        if self.bpp == 32 && self.hsz < 56 { self.masks[3] = 0; }
        if self.bpp >= 16 && self.bpp != 24 &&
            (self.masks[..3].contains(&0) || self.masks.iter().any(|v| v.count_ones() > 8)) {
            return Err(b"bad masks\0");
        }
        let width = match self.bpp { 1|4|8 => (w*self.bpp).div_ceil(8),16=>w*2,24=>w*3,_=>0 };
        let pad = (4-width%4)%4;
        for y in 0..h {
            let row = if flip_file { h-1-y } else { y };
            let mut packed = 0u8;
            for x in 0..w {
                let mut a = 255;
                let rgb = match self.bpp {
                    1|4|8 => {
                        let k = x*self.bpp%8;
                        if k == 0 { packed = s.byte(); }
                        pal[((packed >> (8-k-self.bpp)) & ((1u16 << self.bpp)-1) as u8) as usize]
                    }
                    24 => {
                        let (b,g,r) = (s.byte(),s.byte(),s.byte());
                        [r,g,b]
                    }
                    _ => {
                        let z = if self.bpp == 16 { s.le() as u32 } else { s.le32() };
                        if self.masks[3] != 0 { a = bmp_mask(z,self.masks[3]); }
                        [bmp_mask(z,self.masks[0]),bmp_mask(z,self.masks[1]),bmp_mask(z,self.masks[2])]
                    }
                };
                self.all_a |= a;
                let i = (row*w+x)*target;
                out[i..i+3].copy_from_slice(&rgb);
                if target == 4 { out[i+3] = a; }
            }
            s.skip(pad);
        }
        if target == 4 && self.all_a == 0 {
            for p in out.chunks_exact_mut(4) { p[3] = 255; }
        }
        let n = if req == 0 { target } else { req };
        Ok(Image::b(self.m,n,convert(out,target,n)?))
    }
}

fn bmp_mask(v: u32, m: u32) -> u8 {
    let n = m.count_ones();
    let high = 31-m.leading_zeros() as i32;
    let mut v = v&m;
    if high < 7 { v <<= 7-high; } else { v >>= high-7; }
    ((v >> (8-n)) * [0,255,85,73,17,33,65,129,1][n as usize] >> [0,0,0,1,0,2,4,6,0][n as usize]) as u8
}

struct Tga {
    m: stbi_info_res,
    skip: usize,
    indexed: bool,
    rle: bool,
    start: usize,
    entries: usize,
    rgb16: bool,
    bpp: u8,
    desc: u8,
}

impl Tga {
    fn info(s: &mut Stream<'_>) -> Option<stbi_info_res> {
        s.byte();
        let mode = s.byte();
        if mode > 1 { return None; }
        let kind = s.byte();
        let pal = if mode == 1 {
            if !matches!(kind, 1 | 9) { return None; }
            s.skip(4);
            let bits = s.byte();
            if !matches!(bits, 8 | 15 | 16 | 24 | 32) { return None; }
            s.skip(4);
            bits
        } else {
            if !matches!(kind, 2 | 3 | 10 | 11) { return None; }
            s.skip(9);
            0
        };
        let w = s.le() as usize;
        let h = s.le() as usize;
        if w == 0 || h == 0 { return None; }
        let bpp = s.byte();
        s.byte();
        if pal != 0 && !matches!(bpp, 8 | 16) { return None; }
        let n = match if pal == 0 { bpp } else { pal } {
            8 => 1,
            16 if matches!(kind, 3 | 11) => 2,
            15 | 16 | 24 => 3,
            32 => 4,
            _ => return None,
        };
        Some(meta(TGA,w,h,n))
    }

    fn parse(s: &mut Stream<'_>) -> R<Self> {
        let skip = s.byte() as usize;
        let mode = s.byte();
        let kind = s.byte();
        let indexed = mode == 1;
        if !(mode == 0 && matches!(kind,2|3|10|11) || indexed && matches!(kind,1|9)) { return Err(b"bad format\0"); }
        let start = s.le() as usize;
        let entries = s.le() as usize;
        let pal_bits = s.byte();
        s.le();
        s.le();
        let w = s.le() as usize;
        let h = s.le() as usize;
        let bpp = s.byte();
        let desc = s.byte();
        if w == 0 || h == 0 { return Err(b"zero size\0"); }
        if indexed && !matches!(bpp,8|16) { return Err(b"bad format\0"); }
        let (n,rgb16) = match if indexed { pal_bits } else { bpp } {
            8 => (1,false),
            16 if matches!(kind,3|11) => (2,false),
            15|16 => (3,true),
            24 => (3,false),
            32 => (4,false),
            _ => return Err(b"bad format\0"),
        };
        Ok(Self { m: meta(TGA,w,h,n),skip,indexed,rle:kind>=8,start,entries,rgb16,bpp,desc })
    }

    fn pixel(&self, s: &mut Stream<'_>, dst: &mut [u8]) {
        if self.rgb16 {
            let z = s.le();
            for (i,c) in dst.iter_mut().enumerate() { *c = (((z >> (10-5*i)) & 31)*255/31) as u8; }
        } else {
            for c in dst { *c = s.byte(); }
        }
    }

    fn decode(self, s: &mut Stream<'_>, req: usize) -> R<Image> {
        let (w,h,n) = (self.m.x as usize,self.m.y as usize,self.m.comp as usize);
        let mut out = zeros(product(&[w,h,n])?)?;
        s.skip(self.skip);
        if !self.indexed && !self.rle && !self.rgb16 {
            for row in out.chunks_exact_mut(w*n) {
                if !s.getn(row) { return Err(b"premature EOF\0"); }
            }
        } else {
            let mut pal = Vec::new();
            if self.indexed {
                if self.entries == 0 { return Err(b"bad palette\0"); }
                s.skip(self.start);
                if self.rgb16 {
                    pal = zeros(self.entries*n)?;
                    for p in pal.chunks_exact_mut(n) { self.pixel(s,p); }
                } else {
                    pal = s.bytes(self.entries*n).map_err(|_| b"bad palette\0" as &[u8])?;
                }
            }
            let mut left = 0;
            let mut repeat = false;
            let mut p = [0;4];
            for dst in out.chunks_exact_mut(n) {
                let mut first = false;
                if self.rle && left == 0 {
                    let cmd = s.byte();
                    left = (cmd & 127)+1;
                    repeat = cmd >= 128;
                    first = true;
                }
                if !repeat || first {
                    if self.indexed {
                        let mut idx = if self.bpp == 8 { s.byte() as usize } else { s.le() as usize };
                        if idx >= self.entries { idx = 0; }
                        p[..n].copy_from_slice(&pal[idx*n..idx*n+n]);
                    } else {
                        self.pixel(s,&mut p[..n]);
                    }
                }
                dst.copy_from_slice(&p[..n]);
                left = left.saturating_sub(1);
            }
        }
        if self.desc & 16 != 0 {
            for row in out.chunks_exact_mut(w*n) {
                for i in 0..w/2 {
                    for k in 0..n { row.swap(i*n+k,(w-1-i)*n+k); }
                }
            }
        }
        if self.desc & 32 == 0 { vflip(&mut out,w*n,h); }
        if n >= 3 && !self.rgb16 {
            for p in out.chunks_exact_mut(n) { p.swap(0,2); }
        }
        Ok(Image::b(self.m,if req==0 { n } else { req },convert(out,n,req)?))
    }
}

struct Psd {
    m: stbi_info_res,
    channels: usize,
    bits: usize,
}

impl Psd {
    fn parse(s: &mut Stream<'_>) -> R<Self> {
        if !s.signature(b"8BPS") { return Err(b"not PSD\0"); }
        if s.be() != 1 { return Err(b"wrong version\0"); }
        s.skip(6);
        let channels = s.be() as usize;
        if channels > 16 { return Err(b"wrong channel count\0"); }
        let h = s.be32() as usize;
        let w = s.be32() as usize;
        let bits = s.be() as usize;
        if !matches!(bits,8|16) { return Err(b"unsupported bit depth\0"); }
        if s.be() != 3 { return Err(b"wrong color format\0"); }
        let mut m = meta(PSD,w,h,4);
        m.is_16_bit = (bits==16) as i32;
        Ok(Self { m,channels,bits })
    }

    fn decode(self, s: &mut Stream<'_>, req: usize, bpc: usize) -> R<Image> {
        let (w,h) = (self.m.x as u32 as usize,self.m.y as u32 as usize);
        dims(w,h)?;
        for _ in 0..3 {
            let n = s.be32() as i32;
            s.skip_c(n);
        }
        let compression = s.be();
        if compression > 1 { return Err(b"bad compression\0"); }
        let n = if req != 0 { req } else { 4 };
        let count = product(&[w,h,4])?;
        if compression == 0 && self.bits == 16 && bpc == 16 {
            let mut v = zeros::<u16>(count)?;
            for c in 0..4.min(v.len()) {
                for p in v[c..].iter_mut().step_by(4) {
                    *p = if c < self.channels { s.be() } else if c == 3 { 65535 } else { 0 };
                }
            }
            if self.channels >= 4 { psd_matte(&mut v); }
            Ok(Image::w(self.m,n,convert(v,4,n)?))
        } else {
            let mut v = zeros::<u8>(count)?;
            if compression == 1 { s.skip(h*self.channels*2); }
            for c in 0..4 {
                if w == 0 || h == 0 { break; }
                if c >= self.channels || compression == 0 {
                    for p in v[c..].iter_mut().step_by(4) {
                        *p = if c < self.channels {
                            if self.bits == 16 { (s.be() >> 8) as u8 } else { s.byte() }
                        } else if c == 3 { 255 } else { 0 };
                    }
                } else {
                    let mut off = 0;
                    while off < count/4 {
                        let cmd = s.byte() as usize;
                        if cmd == 128 { continue; }
                        let len = if cmd < 128 { cmd+1 } else { 257-cmd };
                        if len > count/4-off { return Err(CORRUPT); }
                        let value = if cmd > 128 { s.byte() } else { 0 };
                        for i in off..off+len {
                            v[4*i+c] = if cmd > 128 { value } else { s.byte() };
                        }
                        off += len;
                    }
                }
            }
            if self.channels >= 4 { psd_matte(&mut v); }
            Ok(Image::b(self.m,n,convert(v,4,n)?))
        }
    }
}

fn psd_matte<T: Sample>(v: &mut [T]) {
    let max = T::MAX.into() as f32;
    for p in v.chunks_exact_mut(4) {
        let a = p[3].into() as f32;
        if a != 0.0 && a != max {
            let r = 1.0/(a/max);
            let inv = max*(1.0-r);
            for c in &mut p[..3] { *c = T::sample(((*c).into() as f32*r+inv) as i32 as u32); }
        }
    }
}

fn pnm_space(c: u8) -> bool { matches!(c,b' '|b'\t'|b'\n'|0x0b|0x0c|b'\r') }

fn pnm_number(s: &mut Stream<'_>, c: &mut u8) -> R<u32> {
    loop {
        while !s.eof() && pnm_space(*c) { *c = s.byte(); }
        if s.eof() || *c != b'#' { break; }
        while !s.eof() && !matches!(*c,b'\n'|b'\r') { *c = s.byte(); }
    }
    let mut v = 0u32;
    while !s.eof() && c.is_ascii_digit() {
        v = v*10 + (*c-b'0') as u32;
        *c = s.byte();
        if v > 214748364 || (v == 214748364 && *c > b'7') {
            reason(b"integer parse overflow\0");
            return Ok(0);
        }
    }
    Ok(v)
}

struct Pnm {
    m: stbi_info_res,
    max: u32,
    ascii: bool,
}

impl Pnm {
    fn parse(s: &mut Stream<'_>, partial: &mut stbi_info_res) -> R<Self> {
        let p = s.byte();
        let t = s.byte();
        if p != b'P' || !matches!(t,b'2'|b'3'|b'5'|b'6') { return Err(b""); }
        partial.comp = if matches!(t,b'3'|b'6') { 3 } else { 1 };
        let mut c = s.byte();
        partial.x = pnm_number(s,&mut c)? as i32;
        if partial.x == 0 { return Err(b"invalid width\0"); }
        partial.y = pnm_number(s,&mut c)? as i32;
        if partial.y == 0 { return Err(b"invalid width\0"); }
        let max = pnm_number(s,&mut c)?;
        if max == 0 { return Err(b"invalid maxv\0"); }
        if max > 65535 { return Err(b"max value > 65535\0"); }
        partial.r#type = PNM;
        partial.is_16_bit = (max > 255) as i32;
        Ok(Self { m:*partial,max,ascii:matches!(t,b'2'|b'3') })
    }

    fn decode(self, s: &mut Stream<'_>, req: usize) -> R<Image> {
        let (w,h,n) = (self.m.x as usize,self.m.y as usize,self.m.comp as usize);
        dims(w,h)?;
        let sixteen = self.m.is_16_bit != 0;
        let width = if sixteen { 2 } else { 1 };
        let samples = product(&[w,h,n])?;
        let len = product(&[samples,width])?;
        let target = if req == 0 { n } else { req };
        let max = if sixteen { 65535 } else { 255 };
        let scale = |v: u32| {
            if self.max == max { v }
            else { (if v >= self.max { self.max-1 } else { v })*max/self.max }
        };
        let mut data = if self.ascii { zeros(len)? } else { s.bytes(len).map_err(|_| b"bad PNM\0" as &[u8])? };
        if self.ascii {
            let mut c = s.byte();
            for d in data.chunks_exact_mut(width) {
                let v = pnm_number(s,&mut c)?;
                let v = if v > self.max { self.max-1 } else { v };
                if sixteen { d.copy_from_slice(&(v as u16).to_be_bytes()); } else { d[0] = v as u8; }
            }
        }
        if sixteen {
            let mut out = zeros(samples)?;
            for (d,p) in out.iter_mut().zip(data.chunks_exact(2)) { *d = scale(u16::from_be_bytes([p[0],p[1]]) as u32) as u16; }
            Ok(Image::w(self.m,target,convert(out,n,target)?))
        } else {
            for p in &mut data { *p = scale(*p as u32) as u8; }
            Ok(Image::b(self.m,target,convert(data,n,target)?))
        }
    }
}

fn is_hdr(s: &mut Stream<'_>) -> bool { s.test(b"#?RADIANCE\n") || s.test(b"#?RGBE\n") }

fn hdr_line(s: &mut Stream<'_>, buf: &mut [u8;1024]) -> usize {
    let mut n = 0;
    let mut c = s.byte();
    while !s.eof() && c != b'\n' {
        buf[n] = c;
        n += 1;
        if n == 1023 {
            while !s.eof() && s.byte() != b'\n' {}
            break;
        }
        c = s.byte();
    }
    buf[..n].iter().position(|&b| b == 0).unwrap_or(n)
}

fn hdr_int(line: &[u8]) -> (i32, &[u8]) {
    let mut i = 0;
    while i < line.len() && pnm_space(line[i]) { i += 1; }
    let neg = line.get(i) == Some(&b'-');
    if neg || line.get(i) == Some(&b'+') { i += 1; }
    let first = i;
    let mut n = 0i128;
    let limit = if neg { -(c_long::MIN as i128) } else { c_long::MAX as i128 };
    while let Some(&c) = line.get(i).filter(|c| c.is_ascii_digit()) {
        n = (n*10 + (c-b'0') as i128).min(limit);
        i += 1;
    }
    if i == first { return (0,line); }
    ((if neg { -n } else { n }) as i32,&line[i..])
}

fn hdr_header(s: &mut Stream<'_>) -> R<stbi_info_res> {
    let mut buf = [0;1024];
    let n = hdr_line(s,&mut buf);
    if !matches!(&buf[..n],b"#?RGBE"|b"#?RADIANCE") { return Err(b"not HDR\0"); }
    let mut valid = false;
    loop {
        let n = hdr_line(s,&mut buf);
        if n == 0 { break; }
        if &buf[..n] == b"FORMAT=32-bit_rle_rgbe" { valid = true; }
    }
    if !valid { return Err(b"unsupported format\0"); }
    let n = hdr_line(s,&mut buf);
    let layout: &[u8] = b"unsupported data layout\0";
    let (h,mut rest) = hdr_int(buf[..n].strip_prefix(b"-Y ").ok_or(layout)?);
    while let Some(xs) = rest.strip_prefix(b" ") { rest = xs; }
    let (w,_) = hdr_int(rest.strip_prefix(b"+X ").ok_or(layout)?);
    let mut m = meta(HDR,w as usize,h as usize,3);
    m.is_hdr = 1;
    Ok(m)
}

fn hdr_decode(s: &mut Stream<'_>, m: stbi_info_res, req: usize, report: impl FnOnce(stbi_info_res)) -> R<Image> {
    if m.x <= 0 || m.y <= 0 || m.x as usize > MAX_DIM || m.y as usize > MAX_DIM { return Err(b"invalid size\0"); }
    report(m);
    let (w,h,n) = (m.x as usize,m.y as usize,if req == 0 { 3 } else { req });
    let mut out = zeros::<f32>(product(&[w,h,n])?)?;
    let mut rle = (8..32768).contains(&w);
    let mut row = if rle { zeros::<u8>(w*4)? } else { Vec::new() };
    let mut lut = [0.0f32;256];
    for (i,v) in lut.iter_mut().enumerate().skip(1) {
        let p = f64::from_bits(((i as u64+887) << 52) as u64) as f32;
        *v = if n <= 2 { p/3.0 } else { p };
    }
    let decode = |d: &mut [f32], p: &[u8]| {
        let scale = lut[p[3] as usize];
        if n <= 2 {
            d[0] = (p[0] as f32+p[1] as f32+p[2] as f32+1.5)*scale;
        } else {
            for i in 0..3 { d[i] = (p[i] as f32+0.5)*scale; }
        }
        if n & 1 == 0 { d[n-1] = 1.0; }
    };
    for dst in out.chunks_exact_mut(w*n) {
        let mut p = [s.byte(),s.byte(),s.byte(),s.byte()];
        if !rle || p[0] != 2 || p[1] != 2 || p[2] & 128 != 0 {
            rle = false;
            for (i,d) in dst.chunks_exact_mut(n).enumerate() {
                if i != 0 { p = [s.byte(),s.byte(),s.byte(),s.byte()]; }
                decode(d,&p);
            }
        } else {
            if u16::from_be_bytes([p[2],p[3]]) as usize != w { return Err(b"invalid decoded scanline length\0"); }
            for c in 0..4 {
                let mut x = 0;
                while x < w {
                    let k = s.byte() as usize;
                    let count = if k > 128 { k-128 } else { k };
                    let val = if k > 128 { s.byte() } else { 0 };
                    if count == 0 || count > w-x { return Err(CORRUPT); }
                    for i in x..x+count { row[i*4+c] = if k > 128 { val } else { s.byte() }; }
                    x += count;
                }
            }
            for (d,p) in dst.chunks_exact_mut(n).zip(row.chunks_exact(4)) { decode(d,p); }
        }
    }
    Ok(Image::f(m,n,out))
}

fn gif_sig(s: &mut Stream<'_>) -> bool {
    s.signature(b"GIF8") && matches!(s.byte(),b'7'|b'9') && s.byte() == b'a'
}

fn gif_test(s: &mut Stream<'_>) -> bool {
    let r = gif_sig(s);
    s.rewind();
    r
}

fn gif_header(s: &mut Stream<'_>) -> R<(stbi_info_res,u8,usize)> {
    if !gif_sig(s) { return Err(b"not GIF\0"); }
    reason(b"\0");
    let (w,h) = (s.le() as usize,s.le() as usize);
    let flags = s.byte();
    let bg = s.byte() as usize;
    s.byte();
    if w == 0 || h == 0 { return Err(b"zero pixels\0"); }
    Ok((meta(GIF,w,h,4),flags,bg))
}

fn gif_table(s: &mut Stream<'_>, flags: u8, table: &mut [[u8;3];256]) {
    for p in &mut table[..2 << (flags & 7)] { *p = [s.byte(),s.byte(),s.byte()]; }
}

fn gif_subblocks(s: &mut Stream<'_>) {
    loop {
        let n = s.byte() as usize;
        if n == 0 { return; }
        s.skip(n);
    }
}

fn gif_raster(s: &mut Stream<'_>, mut paint: impl FnMut(u8)) -> R<()> {
    let size = s.byte() as usize;
    if !(2..=8).contains(&size) { return Err(b"bad code size\0"); }
    let clear = 1usize << size;
    let end = clear+1;
    let mut len = 0;
    let mut word = 0usize;
    let mut bits = 0usize;
    let mut width = size+1;
    let mut avail = end+1;
    let mut old = None;
    let mut first = true;
    let mut prefix = [0u16;4096];
    let mut suffix = [0u8;4096];
    let mut stack = [0u8;4096];
    let illegal: &[u8] = b"illegal code in raster\0";
    loop {
        while bits < width {
            if len == 0 {
                len = s.byte();
                if len == 0 { return Ok(()); }
            }
            len -= 1;
            word |= (s.byte() as usize) << bits;
            bits += 8;
        }
        let code = word & ((1 << width)-1);
        word >>= width;
        bits -= width;
        if code == clear {
            width = size+1;
            avail = end+1;
            old = None;
            first = false;
            continue;
        }
        if code == end {
            s.skip(len as usize);
            gif_subblocks(s);
            return Ok(());
        }
        if code > avail { return Err(illegal); }
        if first { return Err(b"no clear code\0"); }
        let special = code == avail;
        let mut cur = if special { old.ok_or(illegal)? } else { code };
        let mut count = 0;
        while cur >= clear {
            if cur >= avail || cur <= end || count >= stack.len()-1 { return Err(illegal); }
            stack[count] = suffix[cur];
            count += 1;
            cur = prefix[cur] as usize;
        }
        paint(cur as u8);
        for &v in stack[..count].iter().rev() { paint(v); }
        if special { paint(cur as u8); }
        if let Some(old) = old {
            if avail < 4096 {
                prefix[avail] = old as u16;
                suffix[avail] = cur as u8;
                avail += 1;
                if avail == 1 << width && avail < 4096 { width += 1; }
            }
        }
        old = Some(code);
    }
}

struct Gif {
    m: stbi_info_res,
    flags: u8,
    global: [[u8;3];256],
    local: [[u8;3];256],
    bg: usize,
    ef: u8,
    delay: i32,
    transparent: i32,
    rect: [usize;4],
    canvas: Vec<u8>,
    started: bool,
}

impl Gif {
    fn new(s: &mut Stream<'_>, report: impl FnOnce(stbi_info_res)) -> R<Self> {
        let (m,flags,bg) = gif_header(s)?;
        report(m);
        let mut global = [[0;3];256];
        if flags & 128 != 0 { gif_table(s,flags,&mut global); }
        let canvas = zeros(product(&[4,m.x as usize,m.y as usize])?)?;
        Ok(Self {
            m,flags,global,bg,canvas,local:[[0;3];256],ef:0,delay:0,transparent:-1,rect:[0;4],started:false,
        })
    }

    fn background(&self) -> [u8;4] {
        if self.flags & 128 != 0 && self.transparent < 0 {
            let c = self.global[self.bg];
            [c[0],c[1],c[2],255]
        } else { [0;4] }
    }

    fn next(&mut self, s: &mut Stream<'_>, saved: Option<&[u8]>) -> R<bool> {
        let width = self.m.x as usize;
        let height = self.m.y as usize;
        if self.started {
            let [x,y,w,h] = self.rect;
            let dispose = (self.ef >> 2) & 7;
            let bg = self.background();
            if dispose == 2 || dispose == 3 {
                for j in y..y+h {
                    let i = (j*width+x)*4;
                    let range = i..i+w*4;
                    if let Some(saved) = saved.filter(|_| dispose == 3) {
                        self.canvas[range.clone()].copy_from_slice(&saved[range]);
                    } else {
                        for p in self.canvas[range].chunks_exact_mut(4) { p.copy_from_slice(&bg); }
                    }
                }
            }
        }
        loop {
            match s.byte() {
                0x3b => return Ok(false),
                0x21 => {
                    if s.byte() == 0xf9 {
                        let len = s.byte();
                        if len != 4 { s.skip(len as usize); continue; }
                        self.ef = s.byte();
                        self.delay = 10*i32::from(s.le());
                        let t = s.byte();
                        self.transparent = if self.ef & 1 != 0 { t as i32 } else { -1 };
                    }
                    gif_subblocks(s);
                }
                0x2c => {
                    let (x,y,w,h) = (s.le() as usize,s.le() as usize,s.le() as usize,s.le() as usize);
                    if x+w > width || y+h > height { return Err(b"bad Image Descriptor\0"); }
                    let lf = s.byte();
                    if !self.started {
                        let bg = self.background();
                        for p in self.canvas.chunks_exact_mut(4) { p.copy_from_slice(&bg); }
                    }
                    let table = if lf & 128 != 0 {
                        gif_table(s,lf,&mut self.local);
                        &self.local
                    } else if self.flags & 128 != 0 { &self.global }
                    else { return Err(b"missing color table\0"); };
                    let mut col = 0;
                    let mut row = 0;
                    let mut step = if lf & 64 != 0 { 8 } else { 1 };
                    let mut pass = 0;
                    gif_raster(s,|idx| {
                        if w == 0 || row >= h { return; }
                        if idx as i32 != self.transparent {
                            let pos = ((y+row)*width+x+col)*4;
                            let t = table[idx as usize];
                            self.canvas[pos..pos+4].copy_from_slice(&[t[0],t[1],t[2],255]);
                        }
                        col += 1;
                        if col == w {
                            col = 0;
                            row += step;
                            if lf & 64 != 0 {
                                while row >= h && pass < 3 {
                                    pass += 1;
                                    row = [0,4,2,1][pass];
                                    step = [8,8,4,2][pass];
                                }
                            }
                        }
                    })?;
                    self.started = true;
                    self.rect = [x,y,w,h];
                    return Ok(true);
                }
                _ => return Err(b"unknown code\0"),
            }
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn stbi_load_gif_from_memory(
    p: *const u8, len: c_int, delays: *mut *mut c_int, x: *mut c_int, y: *mut c_int,
    z: *mut c_int, comp: *mut c_int, req: c_int,
) -> *mut u8 {
    let result = (|| -> R<*mut u8> {
        let req = check_req(req)?;
        assign(x,0); assign(y,0); assign(z,0); assign(comp,0); assign(delays,null_mut());
        let mut s = Stream::memory(input(p,len));
        if !gif_test(&mut s) { return Err(b"not GIF\0"); }
        let mut gif = Gif::new(&mut s, |m| assign(comp,m.comp))?;
        let stride = gif.canvas.len();
        let mut frames = Vec::new();
        let mut times = Vec::new();
        let mut saved = None;
        loop {
            let r = gif.next(&mut s,saved.map(|at: usize| &frames[at..at+stride]));
            let more = match r {
                Ok(v) => v,
                Err(e) => { assign(z,times.len() as i32); return Err(e); }
            };
            if !more { break; }
            assign(x,gif.m.x); assign(y,gif.m.y);
            if frames.len() > MAX_SIZE-stride {
                assign(z,times.len() as i32);
                return Err(b"toobig\0");
            }
            let at = frames.len();
            if let Err(e) = extend(&mut frames,&gif.canvas).and_then(|_| extend(&mut times,&[gif.delay])) {
                assign(z,times.len() as i32);
                return Err(e);
            }
            if gif.ef & 0x1c != 0x0c { saved = Some(at); }
        }
        assign(z,times.len() as i32);
        if flip() {
            for frame in frames.chunks_exact_mut(stride) { vflip(frame,gif.m.x as usize*4,gif.m.y as usize); }
        }
        let frames = convert(frames,4,req)?;
        let dp = if delays.is_null() { null_mut() } else { export(&times,0)? };
        match export(&frames,0) {
            Ok(p) => { assign(delays,dp); Ok(p) }
            Err(e) => { free(dp.cast()); Err(e) }
        }
    })();
    match result { Ok(p) => p, Err(e) => { reason(e); null_mut() } }
}

const ZIG: [usize;79] = [
    0,1,8,16,9,2,3,10,17,24,32,25,18,11,4,5,12,19,26,33,40,48,41,34,
    27,20,13,6,7,14,21,28,35,42,49,56,57,50,43,36,29,22,15,23,30,37,44,51,
    58,59,52,45,38,31,39,46,53,60,61,54,47,55,62,63,
    63,63,63,63,63,63,63,63,63,63,63,63,63,63,63,
];

#[derive(Default)]
struct JComp {
    id: u8,
    h: usize,
    v: usize,
    q: usize,
    x: usize,
    y: usize,
    stride: usize,
    coeff: Vec<[i16;64]>,
    data: Vec<u8>,
}

struct Jpeg {
    m: stbi_info_res,
    count: usize,
    ch: [JComp;4],
    dc: [Option<Codes>;4],
    ac: [Option<Codes>;4],
    q: [[u16;64];4],
    jfif: bool,
    rgb: bool,
    app: i32,
    prog: bool,
    ri: usize,
    hm: usize,
    vm: usize,
    mx: usize,
    my: usize,
}

fn j_marker(s: &mut Stream<'_>) -> u8 {
    if s.byte() != 255 { return 255; }
    loop {
        let m = s.byte();
        if m != 255 { return m; }
    }
}

fn j_end_scan(s: &mut Stream<'_>) -> u8 {
    while !s.eof() {
        let mut x = s.byte();
        while x == 255 {
            if s.eof() { return 255; }
            x = s.byte();
            if x != 0 && x != 255 { return x; }
        }
    }
    255
}

impl Jpeg {
    fn new(s: &mut Stream<'_>, load: bool) -> R<Self> {
        if j_marker(s) != 0xd8 { return Err(b"no SOI\0"); }
        let mut j = Self {
            m:Default::default(),count:0,ch:Default::default(),dc:Default::default(),ac:Default::default(),
            q:[[0;64];4],jfif:false,rgb:false,app:-1,prog:false,ri:0,hm:1,vm:1,mx:0,my:0,
        };
        let mut m = j_marker(s);
        while !matches!(m,0xc0..=0xc2) {
            j.segment(s,m)?;
            m = j_marker(s);
            while m == 255 {
                if s.eof() { return Err(b"no SOF\0"); }
                m = j_marker(s);
            }
        }
        j.prog = m == 0xc2;
        let len = s.be() as usize;
        if len < 11 { return Err(b"bad SOF len\0"); }
        if s.byte() != 8 { return Err(b"only 8-bit\0"); }
        let h = s.be() as usize;
        if h == 0 { return Err(b"no header height\0"); }
        let w = s.be() as usize;
        if w == 0 { return Err(b"0 width\0"); }
        let count = s.byte() as usize;
        if !matches!(count,1|3|4) { return Err(b"bad component count\0"); }
        if len != 8+3*count { return Err(b"bad SOF len\0"); }
        j.count = count;
        j.m = meta(JPEG,w,h,if count==1 {1} else {3});
        j.rgb = count == 3;
        for i in 0..count {
            let c = &mut j.ch[i];
            c.id = s.byte();
            if i < 3 && c.id != b"RGB"[i] { j.rgb = false; }
            let samp = s.byte();
            c.h = (samp >> 4) as usize;
            c.v = (samp & 15) as usize;
            if !(1..=4).contains(&c.h) { return Err(b"bad H\0"); }
            if !(1..=4).contains(&c.v) { return Err(b"bad V\0"); }
            c.q = s.byte() as usize;
            if c.q > 3 { return Err(b"bad TQ\0"); }
            j.hm = j.hm.max(c.h);
            j.vm = j.vm.max(c.v);
        }
        if !load { return Ok(j); }
        product(&[w,h,count])?;
        j.mx = w.div_ceil(j.hm*8);
        j.my = h.div_ceil(j.vm*8);
        for c in &mut j.ch[..count] {
            if j.hm % c.h != 0 { return Err(b"bad H\0"); }
            if j.vm % c.v != 0 { return Err(b"bad V\0"); }
            c.x = (w*c.h).div_ceil(j.hm);
            c.y = (h*c.v).div_ceil(j.vm);
            c.stride = j.mx*c.h*8;
            let pixels = product(&[c.stride,j.my*c.v*8])?;
            c.data = zeros(pixels)?;
            if j.prog {
                product(&[pixels,2])?;
                let n = pixels/64;
                c.coeff.try_reserve_exact(n).map_err(|_| OOM)?;
                c.coeff.resize(n,[0;64]);
            }
        }
        Ok(j)
    }

    fn segment(&mut self, s: &mut Stream<'_>, m: u8) -> R<()> {
        match m {
            0xff => Err(b"expected marker\0"),
            0xdd => {
                if s.be() != 4 { return Err(b"bad DRI len\0"); }
                self.ri = s.be() as usize;
                Ok(())
            }
            0xdb => {
                let mut len = s.be() as i32-2;
                while len > 0 {
                    let t = s.byte();
                    let high = t >> 4;
                    let idx = (t & 15) as usize;
                    if high > 1 { return Err(b"bad DQT type\0"); }
                    if idx > 3 { return Err(b"bad DQT table\0"); }
                    for &z in &ZIG[..64] {
                        self.q[idx][z] = if high == 1 { s.be() } else { s.byte() as u16 };
                    }
                    len -= if high == 1 { 129 } else { 65 };
                }
                if len == 0 { Ok(()) } else { Err(b"") }
            }
            0xc4 => {
                let mut len = s.be() as i32-2;
                while len > 0 {
                    let t = s.byte();
                    let cls = t >> 4;
                    let idx = (t & 15) as usize;
                    if cls > 1 || idx > 3 { return Err(b"bad DHT header\0"); }
                    let mut counts = [0u8;16];
                    for c in &mut counts { *c = s.byte(); }
                    let n = counts.iter().map(|&u| u as usize).sum::<usize>();
                    if n > 256 { return Err(b"bad DHT header\0"); }
                    let mut lens = [0u8;256];
                    let mut vals = [0u8;256];
                    let mut i = 0;
                    for (k,&count) in counts.iter().enumerate() {
                        let end = i+count as usize;
                        lens[i..end].fill((k+1) as u8);
                        i = end;
                    }
                    let mut code = Codes::new(&lens[..n],None,16).map_err(|_| b"bad code lengths\0" as &[u8])?;
                    for v in &mut vals[..n] { *v = s.byte(); }
                    for (dst,&src) in code.values[..n].iter_mut().zip(vals.iter()) { *dst = u16::from(src); }
                    if cls == 0 { self.dc[idx]=Some(code); } else { self.ac[idx]=Some(code); }
                    len -= 17+n as i32;
                }
                if len == 0 { Ok(()) } else { Err(b"") }
            }
            0xe0..=0xef | 0xfe => {
                let mut len = (s.be() as usize).checked_sub(2)
                    .ok_or(if m == 0xfe { b"bad COM len\0" as &[u8] } else { b"bad APP len\0" as &[u8] })?;
                if m == 0xe0 && len >= 5 {
                    let tag = [s.byte(),s.byte(),s.byte(),s.byte(),s.byte()];
                    if tag == *b"JFIF\0" { self.jfif = true; }
                    len -= 5;
                } else if m == 0xee && len >= 12 {
                    let tag = [s.byte(),s.byte(),s.byte(),s.byte(),s.byte(),s.byte()];
                    len -= 6;
                    if tag == *b"Adobe\0" {
                        s.byte(); s.be(); s.be();
                        self.app = s.byte() as i32;
                        len -= 6;
                    }
                }
                s.skip(len);
                Ok(())
            }
            _ => Err(b"unknown marker\0"),
        }
    }

    fn scan(&mut self, s: &mut Stream<'_>) -> R<u8> {
        let len = s.be() as usize;
        let ns = s.byte() as usize;
        if ns == 0 || ns > self.count { return Err(b"bad SOS component count\0"); }
        if len != 6+2*ns { return Err(b"bad SOS len\0"); }
        let mut list = [(0,0,0);4];
        for item in &mut list[..ns] {
            let id = s.byte();
            let t = s.byte() as usize;
            let k = self.ch[..self.count].iter().position(|c| c.id==id).ok_or(b"" as &[u8])?;
            let (dc,ac) = (t >> 4,t & 15);
            if dc > 3 { return Err(b"bad DC huff\0"); }
            if ac > 3 { return Err(b"bad AC huff\0"); }
            *item = (k,dc,ac);
        }
        let ss = s.byte() as usize;
        let se = s.byte() as usize;
        let aa = s.byte();
        let hi = aa >> 4;
        let lo = aa & 15;
        if self.prog {
            if ss > se || se > 63 || hi > 13 || lo > 13 { return Err(b"bad SOS\0"); }
            if (ns > 1 || ss == 0) && se != 0 { return Err(b"can't merge dc and ac\0"); }
        } else if ss != 0 || aa != 0 { return Err(b"bad SOS\0"); }
        let (w,h) = if ns == 1 {
            let c = &self.ch[list[0].0];
            (c.x.div_ceil(8),c.y.div_ceil(8))
        } else { (self.mx,self.my) };
        let mut b = JBits::new(s);
        let mut pred = [0i32;4];
        let mut eob = 0;
        let mut todo = self.ri;
        for y in 0..h {
            for x in 0..w {
                for &(k,dc,ac) in &list[..ns] {
                    let c = &mut self.ch[k];
                    let (cw,ch) = if ns == 1 { (1,1) } else { (c.h,c.v) };
                    for by in y*ch..(y+1)*ch {
                        for bx in x*cw..(x+1)*cw {
                            let tables = (self.dc[dc].as_ref(),self.ac[ac].as_ref());
                            let q = &self.q[c.q];
                            if self.prog {
                                if ns == 1 && b.marker != 255 { continue; }
                                let d = &mut c.coeff[by*(c.stride/8)+bx];
                                j_block(&mut b,d,tables,q,&mut pred[k],&mut eob,Some((ss,se,hi,lo)))?;
                            } else {
                                let mut d = [0i16;64];
                                j_block(&mut b,&mut d,tables,q,&mut pred[k],&mut eob,None)?;
                                j_idct(&mut c.data[by*8*c.stride+bx*8..],c.stride,&d);
                            }
                        }
                    }
                }
                if self.ri != 0 {
                    todo -= 1;
                    if todo == 0 {
                        if b.count < 24 { b.fill(); }
                        if !matches!(b.marker,0xd0..=0xd7) { return Ok(b.finish()); }
                        b.reset();
                        pred.fill(0);
                        eob = 0;
                        todo = self.ri;
                    }
                }
            }
        }
        Ok(b.finish())
    }

    fn decode(mut self, s: &mut Stream<'_>, req: usize) -> R<Image> {
        let mut m = j_marker(s);
        let mut got = false;
        while m != 0xd9 {
            if m == 0xda {
                got = true;
                m = self.scan(s)?;
                if (0xd0..=0xd7).contains(&m) { m = j_marker(s); }
            } else if m == 0xdc {
                if s.be() != 4 { return Err(b"bad DNL len\0"); }
                if s.be() as i32 != self.m.y { return Err(b"bad DNL height\0"); }
                m = j_marker(s);
            } else {
                self.segment(s,m)?;
                m = j_marker(s);
            }
        }
        if !got { return Err(b""); }
        if self.prog {
            for c in &mut self.ch[..self.count] {
                let q = &self.q[c.q];
                for y in 0..c.y.div_ceil(8) {
                    for x in 0..c.x.div_ceil(8) {
                        let mut d = c.coeff[y*(c.stride/8)+x];
                        for (z,&v) in d.iter_mut().zip(q.iter()) { *z = z.wrapping_mul(v as i16); }
                        j_idct(&mut c.data[y*8*c.stride+x*8..],c.stride,&d);
                    }
                }
            }
        }
        self.output(req)
    }

    fn output(&self, req: usize) -> R<Image> {
        let (w,h) = (self.m.x as usize,self.m.y as usize);
        let n = if req == 0 { self.m.comp as usize } else { req };
        let rgb = self.count == 3 && (self.rgb || self.app == 0 && !self.jfif);
        let decode = if self.count == 3 && n < 3 && !rgb { 1 } else { self.count };
        let mut out = zeros(product(&[w,h,n])?)?;
        let mut rows: [Vec<u8>;4] = Default::default();
        for r in &mut rows[..decode] { *r = zeros(w)?; }
        for y in 0..h {
            for (c,r) in self.ch[..decode].iter().zip(rows[..decode].iter_mut()) {
                j_resample(c,self.hm/c.h,self.vm/c.v,y,r);
            }
            for x in 0..w {
                let v = |i: usize| rows[i].get(x).copied().unwrap_or(0);
                let l = v(0);
                let dst = &mut out[(y*w+x)*n..(y*w+x+1)*n];
                let cmyk = self.count == 4 && self.app == 0;
                let ycck = self.count == 4 && self.app == 2;
                let m = v(3);
                if n >= 3 {
                    let mut r = if self.count == 1 { [l;3] }
                    else if rgb { [l,v(1),v(2)] }
                    else if cmyk { [blinn(l,m),blinn(v(1),m),blinn(v(2),m)] }
                    else { ycbcr(l,v(1),v(2),n==4 && x/8 < w/8 && j_simd()) };
                    if ycck { r = r.map(|c| blinn(255-c,m)); }
                    dst[..3].copy_from_slice(&r);
                } else {
                    dst[0] = if rgb { luma(l as u32,v(1) as u32,v(2) as u32) as u8 }
                    else if cmyk { luma(blinn(l,m) as u32,blinn(v(1),m) as u32,blinn(v(2),m) as u32) as u8 }
                    else if ycck { blinn(255-l,m) }
                    else { l };
                }
                if n & 1 == 0 { dst[n-1] = 255; }
            }
        }
        Ok(Image::b(self.m,n,out))
    }
}

struct JBits<'a,'b> {
    s: &'a mut Stream<'b>,
    word: u32,
    count: u32,
    marker: u8,
}

impl<'a,'b> JBits<'a,'b> {
    fn new(s: &'a mut Stream<'b>) -> Self { Self { s,word:0,count:0,marker:255 } }
    fn reset(&mut self) { self.word=0; self.count=0; self.marker=255; }

    fn fill(&mut self) {
        while self.count <= 24 {
            let mut v = 0;
            if self.marker == 255 {
                v = self.s.byte();
                if v == 255 {
                    let mut c = self.s.byte();
                    while c == 255 { c = self.s.byte(); }
                    if c != 0 {
                        self.marker = c;
                        return;
                    }
                }
            }
            self.word |= (v as u32) << (24-self.count);
            self.count += 8;
        }
    }

    fn discard(&mut self,n: u32) {
        self.word <<= n;
        self.count -= n;
    }

    fn take(&mut self,n: u32) -> u32 {
        if n == 0 { return 0; }
        if self.count < n { self.fill(); }
        if self.count < n { return 0; }
        let v = self.word >> (32-n);
        self.discard(n);
        v
    }

    fn signed(&mut self,n: usize) -> i32 {
        if n == 0 { return 0; }
        if self.count < n as u32 { self.fill(); }
        if self.count < n as u32 { return 0; }
        let v = self.take(n as u32) as i32;
        if v < 1 << (n-1) { v+1-(1<<n) } else { v }
    }

    fn fast_code(&self,t: &Codes) -> Option<(usize,usize)> {
        for i in 1..=9 {
            let code = (self.word >> (32-i)).wrapping_sub(t.first[i]);
            if code < t.count[i] {
                let k = t.offset[i]+code as usize;
                return if k < 255 { Some((i,t.values[k] as usize)) } else { None };
            }
        }
        None
    }

    fn fast_ac(&mut self,t: Option<&Codes>) -> R<Option<(usize,i32)>> {
        if self.count < 16 { self.fill(); }
        let Some((size,rs)) = t.and_then(|t| self.fast_code(t)) else { return Ok(None); };
        let n = rs & 15;
        if n == 0 || size+n > 9 { return Ok(None); }
        let len = size+n;
        let v = ((self.word >> (32-len)) & ((1 << n)-1)) as i32;
        let v = if v < 1 << (n-1) { v+1-(1<<n) } else { v };
        if !(-128..=127).contains(&v) { return Ok(None); }
        if len as u32 > self.count { return Err(HUFF); }
        self.discard(len as u32);
        Ok(Some((rs >> 4,v)))
    }

    fn sym(&mut self,t: Option<&Codes>) -> R<usize> {
        let t = t.ok_or(HUFF)?;
        if self.count < 16 { self.fill(); }
        if let Some((size,value)) = self.fast_code(t) {
            if size as u32 > self.count { return Err(HUFF); }
            self.discard(size as u32);
            return Ok(value);
        }
        let top = self.word >> 16;
        for i in 10..=16 {
            if top >= (t.first[i]+t.count[i]) << (16-i) { continue; }
            if i as u32 > self.count { return Err(HUFF); }
            let code = (self.word >> (32-i)).wrapping_sub(t.first[i]);
            if code >= t.count[i] { return Err(HUFF); }
            let val = t.values[t.offset[i]+code as usize] as usize;
            self.discard(i as u32);
            return Ok(val);
        }
        Err(HUFF)
    }

    fn finish(&mut self) -> u8 {
        if self.marker == 255 { j_end_scan(self.s) } else { self.marker }
    }
}

fn j_block(
    b: &mut JBits<'_,'_>, d: &mut [i16;64], table: (Option<&Codes>,Option<&Codes>),
    q: &[u16;64], pred: &mut i32, eob: &mut usize, prog: Option<(usize,usize,u8,u8)>,
) -> R<()> {
    let dc_err: &[u8] = b"can't merge dc and ac\0";
    let (ss,se,hi,lo) = prog.unwrap_or((0,63,0,0));
    let bit = 1i16 << lo;
    if ss == 0 {
        if b.count < 16 { b.fill(); }
        if hi == 0 {
            let n = b.sym(table.0).map_err(|_| if prog.is_some() { dc_err } else { HUFF })?;
            if n > 15 { return Err(if prog.is_some() { dc_err } else { HUFF }); }
            *pred = pred.checked_add(b.signed(n)).ok_or(b"bad delta\0" as &[u8])?;
            let scale = if prog.is_some() { bit as i32 } else { q[0] as i32 };
            d[0] = i16::try_from(*pred as i64*scale as i64).map_err(|_| dc_err)?;
        } else if b.take(1) != 0 {
            d[0] = d[0].wrapping_add(bit);
        }
        if prog.is_some() { return Ok(()); }
    }
    let mut k = ss.max(1);
    if hi == 0 {
        if *eob != 0 { *eob -= 1; return Ok(()); }
        while k <= se {
            if let Some((run,v)) = b.fast_ac(table.1)? {
                k += run;
                let z = ZIG[k];
                let scale = if prog.is_some() { bit as i32 } else { q[z] as i32 };
                d[z] = (v*scale) as i16;
                k += 1;
                continue;
            }
            let sym = b.sym(table.1)?;
            let (r,n) = (sym >> 4,sym & 15);
            if n == 0 {
                if r == 15 { k += 16; continue; }
                if prog.is_some() { *eob = (1 << r)+b.take(r as u32) as usize-1; }
                break;
            }
            k += r;
            let z = ZIG[k];
            let scale = if prog.is_some() { bit as i32 } else { q[z] as i32 };
            d[z] = (b.signed(n)*scale) as i16;
            k += 1;
        }
    } else {
        let refine = |b: &mut JBits<'_,'_>, v: &mut i16| {
            if b.take(1) != 0 && (*v & bit) == 0 {
                *v = if *v > 0 { v.wrapping_add(bit) } else { v.wrapping_sub(bit) };
            }
        };
        if *eob != 0 {
            *eob -= 1;
            for &z in &ZIG[k..=se] { if d[z] != 0 { refine(b,&mut d[z]); } }
            return Ok(());
        }
        while k <= se {
            let sym = b.sym(table.1)?;
            let (mut r,n) = (sym >> 4,sym & 15);
            let v = match n {
                0 => {
                    if r < 15 { *eob = (1 << r)+b.take(r as u32) as usize-1; r = 64; }
                    0
                }
                1 => if b.take(1) != 0 { bit } else { -bit },
                _ => return Err(HUFF),
            };
            while k <= se {
                let p = &mut d[ZIG[k]];
                k += 1;
                if *p != 0 { refine(b,p); }
                else if r == 0 { *p = v; break; }
                else { r -= 1; }
            }
        }
    }
    Ok(())
}

fn j_simd() -> bool {
    cfg!(any(target_arch="x86_64", all(target_arch="x86",target_feature="sse2")))
}

fn idct_1d(s: [i64;8], simd: bool, round: i64, shift: u32) -> [i64;8] {
    const fn f(v: f32) -> i64 { (v*4096.0+0.5) as i64 }
    let sum = |a: i64| if simd { a as i16 as i64 } else { a };
    let p = (s[2]+s[6])*f(0.5411961);
    let e2 = p+s[6]*f(-1.847759065);
    let e3 = p+s[2]*f(0.765366865);
    let e0 = sum(s[0]+s[4])*4096;
    let e1 = sum(s[0]-s[4])*4096;
    let x = [e0+e3,e1+e2,e1-e2,e0-e3];
    let (a,b,c,d) = (s[7],s[5],s[3],s[1]);
    let p1 = sum(a+d);
    let p2 = sum(b+c);
    let p3 = a+c;
    let p4 = b+d;
    let p5 = (p1+p2)*f(1.175875602);
    let t1 = p5+p1*f(-0.899976223);
    let t2 = p5+p2*f(-2.562915447);
    let t3 = p3*f(-1.961570560);
    let t4 = p4*f(-0.390180644);
    let y = [
        d*f(1.501321110)+t1+t4,
        c*f(3.072711026)+t2+t3,
        b*f(2.053119869)+t2+t4,
        a*f(0.298631336)+t1+t3,
    ];
    let mut out = [0;8];
    for i in 0..4 {
        let narrow = |v: i64| if simd { v as i32 as i64 } else { v };
        out[i] = narrow(x[i]+y[i]+round) >> shift;
        out[7-i] = narrow(x[i]-y[i]+round) >> shift;
    }
    out
}

fn j_idct(dst: &mut [u8], stride: usize, src: &[i16;64]) {
    let simd = j_simd();
    let mut tmp = [[0i64;8];8];
    for x in 0..8 {
        let v = idct_1d(std::array::from_fn(|y| src[y*8+x] as i64),simd,512,10);
        for i in 0..8 {
            tmp[i][x] = if simd { v[i].clamp(-32768,32767) } else { v[i] };
        }
    }
    for y in 0..8 {
        let v = idct_1d(tmp[y],simd,65536+(128<<17),17);
        for x in 0..8 { dst[y*stride+x] = v[x].clamp(0,255) as u8; }
    }
}

fn j_resample(c: &JComp, hs: usize, vs: usize, y: usize, dst: &mut [u8]) {
    let i = y+vs/2;
    let p = i/vs;
    let y0 = p.saturating_sub(1).min(c.y-1);
    let y1 = p.min(c.y-1);
    let (near,far) = if i%vs >= vs/2 { (y1,y0) } else { (y0,y1) };
    let near = &c.data[near*c.stride..][..c.x];
    let far = &c.data[far*c.stride..][..c.x];
    let mix = |i| 3*i32::from(near[i])+i32::from(far[i]);
    for (x,d) in dst.iter_mut().enumerate() {
        let i = x/hs;
        *d = match (hs,vs) {
            (1,2) => ((mix(i)+2)>>2) as u8,
            (2,1) => {
                let j = if x%2==0 { i.saturating_sub(1) } else { (i+1).min(c.x-1) };
                let (a,b) = if i == c.x-1 && i != 0 && x%2 == 0 { (j,i) } else { (i,j) };
                ((3*u16::from(near[a])+u16::from(near[b])+2)>>2) as u8
            }
            (2,2) => {
                let j = if x%2==0 { i.saturating_sub(1) } else { (i+1).min(c.x-1) };
                ((3*mix(i)+mix(j)+8)>>4) as u8
            }
            _ => near[i],
        };
    }
}

fn blinn(a: u8,b: u8) -> u8 {
    let x = u16::from(a)*u16::from(b)+128;
    ((x+(x>>8))>>8) as u8
}

fn ycbcr(y: u8,cb: u8,cr: u8,simd: bool) -> [u8;3] {
    const fn f(v: f32) -> i32 { (v*4096.0+0.5) as i32 }
    let (a,b,c,d) = (f(1.40200),-f(0.71414),-f(0.34414),f(1.77200));
    let (y,cb,cr) = (y as i32,cb as i32-128,cr as i32-128);
    let v = if simd {
        let y = y*16+8;
        [(y+(cr*a>>8))>>4,(y+(cb*c>>8)+(cr*b>>8))>>4,(y+(cb*d>>8))>>4]
    } else {
        let y = (y<<20)+(1<<19);
        [(y+cr*(a<<8))>>20,(y+cr*(b<<8)+((cb*(c<<8)) & !65535))>>20,(y+cb*(d<<8))>>20]
    };
    v.map(|i| i.clamp(0,255) as u8)
}

fn info2(s: &mut Stream<'_>) -> stbi_info_res {
    match Jpeg::new(s,false) { Ok(j) => return j.m, Err(e) => reason(e) }
    s.rewind();
    match Png::parse(s,true) { Ok(p) => return p.info(), Err(e) => reason(e) }
    s.rewind();
    match gif_header(s) { Ok((m,_,_)) => return m, Err(e) => reason(e) }
    s.rewind();
    match Bmp::parse(s) { Ok(b) => return b.m, Err(e) => reason(e) }
    s.rewind();
    if let Ok(p) = Psd::parse(s) { return p.m; }
    s.rewind();
    let mut m = stbi_info_res::default();
    match Pnm::parse(s,&mut m) {
        Ok(p) => return p.m,
        Err(e) => { reason(e); if e.is_empty() { s.rewind(); } }
    }
    if is_hdr(s) {
        if let Ok(h) = hdr_header(s) { return h; }
        s.rewind();
    }
    if let Some(t) = Tga::info(s) { return t; }
    s.rewind();
    reason(UNKNOWN);
    m
}

fn load_image(s: &mut Stream<'_>, req: usize, bpc: usize, report: impl Fn(stbi_info_res,u8)) -> R<Image> {
    if s.test(PNG_SIG) { return Png::parse(s,false)?.decode(s,req); }
    reason(b"bad png sig\0");
    let bmp = if s.signature(b"BM") {
        s.le32(); s.le(); s.le(); s.le32();
        matches!(s.le32(),12|40|56|108|124)
    } else { false };
    s.rewind();
    if bmp { return Bmp::parse(s)?.decode(s,req); }
    if gif_test(s) {
        let mut g = Gif::new(s, |m| report(m,4))?;
        if !g.next(s,None)? { return Err(b""); }
        report(g.m,3);
        let n = if req == 0 { 4 } else { req };
        return Ok(Image::b(g.m,n,convert(g.canvas,4,n)?));
    }
    let psd = s.be32() == 0x38425053;
    s.rewind();
    if psd { return Psd::parse(s)?.decode(s,req,bpc); }
    let jpg = j_marker(s) == 0xd8;
    s.rewind();
    if jpg { return Jpeg::new(s,true)?.decode(s,req); }
    reason(b"no SOI\0");
    let p = s.byte();
    let t = s.byte();
    s.rewind();
    if p == b'P' && matches!(t,b'2'|b'3'|b'5'|b'6') {
        let p = Pnm::parse(s,&mut stbi_info_res::default())?;
        dims(p.m.x as usize,p.m.y as usize)?;
        report(p.m,7);
        return p.decode(s,req);
    }
    if is_hdr(s) {
        let m = hdr_header(s)?;
        return hdr_decode(s,m,req,|m| report(m,7));
    }
    let t = Tga::info(s);
    s.rewind();
    if t.is_some() {
        let t = Tga::parse(s)?;
        report(t.m,7);
        return t.decode(s,req);
    }
    Err(UNKNOWN)
}

fn gamma(g: &AtomicU32) -> f32 { f32::from_bits(g.load(Relaxed)) }

fn hdr_byte(v: &[f32], n: usize) -> R<Vec<u8>> {
    let mut out = zeros(v.len())?;
    let g = gamma(&H2G);
    let s = gamma(&H2S);
    for (i,(&p,q)) in v.iter().zip(out.iter_mut()).enumerate() {
        let z = if n & 1 == 0 && i%n == n-1 { p }
            else { ((p*s) as f64).powf(g as f64) as f32 };
        *q = (z*255.0+0.5) as u8;
    }
    Ok(out)
}

unsafe fn postprocess(i: Image, bpc: usize) -> R<*mut c_void> {
    let w = i.info.x as usize;
    let h = i.info.y as usize;
    let n = i.n;
    let extra = usize::from(i.info.r#type == JPEG);
    let flip = flip();
    match (bpc,i.pixels) {
        (32,Pixels::Float(mut v)) => {
            if flip { vflip(&mut v,w*n,h); }
            Ok(export(&v,0)?.cast())
        }
        (16,Pixels::Word(mut v)) => {
            if flip { vflip(&mut v,w*n,h); }
            Ok(export(&v,0)?.cast())
        }
        (8,Pixels::Byte(mut v)) => {
            if flip { vflip(&mut v,w*n,h); }
            Ok(export(&v,extra)?.cast())
        }
        (bpc,data) => {
            let mut byte = match data {
                Pixels::Byte(v) => v,
                Pixels::Word(v) => {
                    let mut out = zeros(v.len())?;
                    for (o,&p) in out.iter_mut().zip(&v) { *o = (p >> 8) as u8; }
                    out
                }
                Pixels::Float(v) => hdr_byte(&v,n)?,
            };
            if flip { vflip(&mut byte,w*n,h); }
            match bpc {
                16 => {
                    let mut v = zeros(byte.len())?;
                    for (o,&p) in v.iter_mut().zip(&byte) { *o = u16::from(p)*257; }
                    Ok(export(&v,0)?.cast())
                }
                32 => {
                    let g = gamma(&L2G) as f64;
                    let s = gamma(&L2S) as f64;
                    let lut: [f32;256] = std::array::from_fn(|i| (((i as f32/255.0) as f64).powf(g)*s) as f32);
                    let mut v = zeros(byte.len())?;
                    for (i,(o,&p)) in v.iter_mut().zip(&byte).enumerate() {
                        *o = if n & 1 == 0 && i%n == n-1 { p as f32/255.0 } else { lut[p as usize] };
                    }
                    Ok(export(&v,0)?.cast())
                }
                _ => Ok(export(&byte,0)?.cast()),
            }
        }
    }
}

unsafe fn load(
    s: &mut Stream<'_>, x: *mut c_int, y: *mut c_int, c: *mut c_int, req: c_int, bpc: usize,
) -> *mut c_void {
    let direct_hdr = bpc == 32 && is_hdr(s);
    let report = |m: stbi_info_res, mask: u8| {
        if mask & 1 != 0 { assign(x,m.x); }
        if mask & 2 != 0 { assign(y,m.y); }
        if mask & 4 != 0 { assign(c,m.comp); }
    };
    let decoded = (|| -> R<Image> {
        let req = check_req(req)?;
        if direct_hdr {
            let m = hdr_header(s)?;
            hdr_decode(s,m,req,|m| report(m,7))
        } else {
            load_image(s,req,if bpc == 32 { 8 } else { bpc },report)
        }
    })();
    let image = match decoded {
        Ok(i) => i,
        Err(e) => {
            reason(e);
            if bpc == 32 && !direct_hdr { reason(UNKNOWN); }
            return null_mut();
        }
    };
    let m = image.info;
    match m.r#type {
        PSD => { assign(c,m.comp); assign(y,m.y); assign(x,m.x); }
        GIF | PNM | TGA | HDR => {}
        _ => report(m,7),
    }
    match postprocess(image,bpc) {
        Ok(p) => p,
        Err(e) => { reason(e); null_mut() }
    }
}

macro_rules! loads {
    ($mem:ident,$cb:ident,$file:ident,$name:ident,$ty:ty,$bpc:expr) => {
        #[no_mangle]
        pub unsafe extern "C" fn $mem(
            p: *const u8, len: c_int, x: *mut c_int, y: *mut c_int, c: *mut c_int, n: c_int,
        ) -> *mut $ty {
            load(&mut Stream::memory(input(p,len)),x,y,c,n,$bpc).cast()
        }

        #[no_mangle]
        pub unsafe extern "C" fn $cb(
            cb: *const stbi_io_callbacks, user: *mut c_void,
            x: *mut c_int, y: *mut c_int, c: *mut c_int, n: c_int,
        ) -> *mut $ty {
            let mut s = Stream::callbacks(cb,user);
            let p = load(&mut s,x,y,c,n,$bpc);
            s.stop();
            p.cast()
        }

        #[no_mangle]
        pub unsafe extern "C" fn $file(
            f: *mut FILE, x: *mut c_int, y: *mut c_int, c: *mut c_int, n: c_int,
        ) -> *mut $ty {
            let mut s = file_stream(f);
            let p = load(&mut s,x,y,c,n,$bpc);
            s.stop();
            p.cast()
        }

        #[no_mangle]
        pub unsafe extern "C" fn $name(
            name: *const c_char, x: *mut c_int, y: *mut c_int, c: *mut c_int, n: c_int,
        ) -> *mut $ty {
            by_name(name,null_mut(),true,|f| $file(f,x,y,c,n))
        }
    };
}

loads!(stbi_load_from_memory,stbi_load_from_callbacks,stbi_load_from_file,stbi_load,u8,8);
loads!(stbi_load_16_from_memory,stbi_load_16_from_callbacks,stbi_load_from_file_16,stbi_load_16,u16,16);
loads!(stbi_loadf_from_memory,stbi_loadf_from_callbacks,stbi_loadf_from_file,stbi_loadf,f32,32);

#[no_mangle]
pub unsafe extern "C" fn stbi_info2_from_memory(p: *const u8, len: c_int) -> stbi_info_res {
    info2(&mut Stream::memory(input(p,len)))
}

#[no_mangle]
pub unsafe extern "C" fn stbi_info2_from_callbacks(cb: *const stbi_io_callbacks, u: *mut c_void) -> stbi_info_res {
    info2(&mut Stream::callbacks(cb,u))
}

unsafe fn info_file(f: *mut FILE, stop: bool) -> stbi_info_res {
    if f.is_null() { return stbi_info_res::default(); }
    let pos = ftell(f);
    let mut s = file_stream(f);
    let m = info2(&mut s);
    if stop { s.stop(); }
    fseek(f,pos,0);
    m
}

#[no_mangle]
pub unsafe extern "C" fn stbi_info2_from_file(f: *mut FILE) -> stbi_info_res {
    info_file(f,false)
}

#[no_mangle]
pub unsafe extern "C" fn stbi_info2(name: *const c_char) -> stbi_info_res {
    by_name(name,stbi_info_res::default(),true,|f| stbi_info2_from_file(f))
}

unsafe fn write_info(m: stbi_info_res,x: *mut c_int,y: *mut c_int,c: *mut c_int) -> c_int {
    if m.r#type == 0 { return 0; }
    assign(x,m.x); assign(y,m.y); assign(c,m.comp);
    1
}

#[no_mangle]
pub unsafe extern "C" fn stbi_info_from_memory(p: *const u8,len: c_int,x: *mut c_int,y: *mut c_int,c: *mut c_int) -> c_int {
    write_info(stbi_info2_from_memory(p,len),x,y,c)
}

#[no_mangle]
pub unsafe extern "C" fn stbi_info_from_callbacks(
    cb: *const stbi_io_callbacks,u: *mut c_void,x: *mut c_int,y: *mut c_int,c: *mut c_int,
) -> c_int {
    let mut s = Stream::callbacks(cb,u);
    let r = write_info(info2(&mut s),x,y,c);
    s.stop();
    r
}

#[no_mangle]
pub unsafe extern "C" fn stbi_info_from_file(f: *mut FILE,x: *mut c_int,y: *mut c_int,c: *mut c_int) -> c_int {
    if f.is_null() { return 0; }
    let pos = ftell(f);
    let r = write_info(info2(&mut file_stream(f)),x,y,c);
    fseek(f,pos,0);
    r
}

#[no_mangle]
pub unsafe extern "C" fn stbi_info(name: *const c_char,x: *mut c_int,y: *mut c_int,c: *mut c_int) -> c_int {
    by_name(name,0,true,|f| stbi_info_from_file(f,x,y,c))
}

fn is_16(m: stbi_info_res) -> c_int { (m.r#type != 0 && m.is_16_bit != 0) as c_int }

#[no_mangle]
pub unsafe extern "C" fn stbi_is_16_bit_from_memory(p: *const u8,len: c_int) -> c_int {
    is_16(stbi_info2_from_memory(p,len))
}

#[no_mangle]
pub unsafe extern "C" fn stbi_is_16_bit_from_callbacks(cb: *const stbi_io_callbacks,u: *mut c_void) -> c_int {
    let mut s = Stream::callbacks(cb,u);
    let r = is_16(info2(&mut s));
    s.stop();
    r
}

#[no_mangle]
pub unsafe extern "C" fn stbi_is_16_bit_from_file(f: *mut FILE) -> c_int {
    is_16(info_file(f,true))
}

#[no_mangle]
pub unsafe extern "C" fn stbi_is_16_bit(name: *const c_char) -> c_int {
    by_name(name,0,true,|f| stbi_is_16_bit_from_file(f))
}

#[no_mangle]
pub unsafe extern "C" fn stbi_is_hdr_from_memory(p: *const u8,len: c_int) -> c_int {
    is_hdr(&mut Stream::memory(input(p,len))) as c_int
}

#[no_mangle]
pub unsafe extern "C" fn stbi_is_hdr_from_callbacks(cb: *const stbi_io_callbacks,u: *mut c_void) -> c_int {
    let mut s = Stream::callbacks(cb,u);
    let r = is_hdr(&mut s) as c_int;
    s.stop();
    r
}

#[no_mangle]
pub unsafe extern "C" fn stbi_is_hdr_from_file(f: *mut FILE) -> c_int {
    if f.is_null() { return 0; }
    stbi_is_hdr_from_callbacks(&STDIO,f.cast())
}

#[no_mangle]
pub unsafe extern "C" fn stbi_is_hdr(name: *const c_char) -> c_int {
    by_name(name,0,false,|f| stbi_is_hdr_from_file(f))
}
