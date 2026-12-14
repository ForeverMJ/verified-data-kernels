#![crate_type = "cdylib"]

// Linux x86-64, LP64 System V ABI. The embedding process supplies the
// z_stream entry points; the gzip file layer itself does not link libz.
use std::arch::naked_asm;
use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void, CStr};
use std::mem::{size_of, zeroed};
use std::ptr::{self, null_mut};

const READ: c_int = 7247;
const WRITE: c_int = 31153;
const APPEND: c_int = 1;
const LOOK: c_int = 0;
const COPY: c_int = 1;
const GZIP: c_int = 2;

const OK: c_int = 0;
const STREAM_END: c_int = 1;
const NEED_DICT: c_int = 2;
const ERRNO: c_int = -1;
const STREAM_ERROR: c_int = -2;
const DATA_ERROR: c_int = -3;
const MEM_ERROR: c_int = -4;
const BUF_ERROR: c_int = -5;

const NO_FLUSH: c_int = 0;
const FINISH: c_int = 4;
const BLOCK: c_int = 5;
const IO_MAX: c_uint = (c_uint::MAX >> 2) + 1;

const SEEK_SET: c_int = 0;
const SEEK_CUR: c_int = 1;
const SEEK_END: c_int = 2;
const O_WRONLY: c_int = 0o1;
const O_CREAT: c_int = 0o100;
const O_EXCL: c_int = 0o200;
const O_TRUNC: c_int = 0o1000;
const O_APPEND: c_int = 0o2000;
const O_NONBLOCK: c_int = 0o4000;
const O_CLOEXEC: c_int = 0o2000000;
const EAGAIN: c_int = 11;

#[repr(C)]
pub struct GzFileS {
    pub have: c_uint,
    pub next: *mut u8,
    pub pos: c_long,
}

pub type GzFile = *mut GzFileS;

type Alloc = unsafe extern "C" fn(*mut c_void, c_uint, c_uint) -> *mut c_void;
type Free = unsafe extern "C" fn(*mut c_void, *mut c_void);

#[repr(C)]
struct ZStream {
    next_in: *mut u8,
    avail_in: c_uint,
    total_in: c_ulong,
    next_out: *mut u8,
    avail_out: c_uint,
    total_out: c_ulong,
    msg: *mut c_char,
    state: *mut c_void,
    zalloc: Option<Alloc>,
    zfree: Option<Free>,
    opaque: *mut c_void,
    data_type: c_int,
    adler: c_ulong,
    reserved: c_ulong,
}

#[repr(C)]
struct State {
    x: GzFileS,
    mode: c_int,
    fd: c_int,
    path: *mut c_char,
    size: c_uint,
    want: c_uint,
    input: *mut u8,
    output: *mut u8,
    direct: c_int,
    junk: c_int,
    how: c_int,
    again: c_int,
    start: c_long,
    eof: c_int,
    past: c_int,
    level: c_int,
    strategy: c_int,
    reset: c_int,
    skip: c_long,
    err: c_int,
    msg: *mut c_char,
    strm: ZStream,
}

// SysV va_list is an array of one of these records. A va_list parameter
// therefore arrives as a pointer to the record.
#[repr(C)]
pub struct VaList {
    gp_offset: c_uint,
    fp_offset: c_uint,
    overflow_arg_area: *mut c_void,
    reg_save_area: *mut c_void,
}

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn strlen(s: *const c_char) -> usize;
    fn strerror(err: c_int) -> *mut c_char;
    fn __errno_location() -> *mut c_int;
    fn open(path: *const c_char, flags: c_int, ...) -> c_int;
    fn fcntl(fd: c_int, command: c_int, ...) -> c_int;
    fn lseek(fd: c_int, offset: c_long, whence: c_int) -> c_long;
    fn close(fd: c_int) -> c_int;
    fn read(fd: c_int, buf: *mut c_void, len: usize) -> isize;
    fn write(fd: c_int, buf: *const c_void, len: usize) -> isize;
    fn snprintf(buf: *mut c_char, len: usize, fmt: *const c_char, ...) -> c_int;
    fn vsnprintf(
        buf: *mut c_char,
        len: usize,
        fmt: *const c_char,
        args: *mut VaList,
    ) -> c_int;

    fn inflateInit2_(
        strm: *mut ZStream,
        window_bits: c_int,
        version: *const c_char,
        stream_size: c_int,
    ) -> c_int;
    fn inflateReset(strm: *mut ZStream) -> c_int;
    fn inflate(strm: *mut ZStream, flush: c_int) -> c_int;
    fn inflateEnd(strm: *mut ZStream) -> c_int;
    fn deflateInit2_(
        strm: *mut ZStream,
        level: c_int,
        method: c_int,
        window_bits: c_int,
        mem_level: c_int,
        strategy: c_int,
        version: *const c_char,
        stream_size: c_int,
    ) -> c_int;
    fn deflateReset(strm: *mut ZStream) -> c_int;
    fn deflate(strm: *mut ZStream, flush: c_int) -> c_int;
    fn deflateParams(strm: *mut ZStream, level: c_int, strategy: c_int) -> c_int;
    fn deflateEnd(strm: *mut ZStream) -> c_int;
}

const VERSION: &CStr = c"1.4.0.1-motley";
const STREAM_SIZE: c_int = size_of::<ZStream>() as c_int;

unsafe fn set_error(s: *mut State, err: c_int, msg: *const c_char) {
    free((*s).msg.cast());
    (*s).msg = null_mut();
    (*s).err = err;
    if msg.is_null() || err == MEM_ERROR {
        return;
    }
    let path_len = strlen((*s).path);
    let msg_len = strlen(msg);
    let Some(len) = path_len.checked_add(msg_len).and_then(|n| n.checked_add(3)) else {
        (*s).err = MEM_ERROR;
        return;
    };
    let dst = malloc(len).cast::<u8>();
    if dst.is_null() {
        (*s).err = MEM_ERROR;
        return;
    }
    ptr::copy_nonoverlapping((*s).path.cast::<u8>(), dst, path_len);
    ptr::copy_nonoverlapping(b": ".as_ptr(), dst.add(path_len), 2);
    ptr::copy_nonoverlapping(msg.cast::<u8>(), dst.add(path_len + 2), msg_len + 1);
    (*s).msg = dst.cast();
}

unsafe fn clear_error(s: *mut State) {
    set_error(s, OK, ptr::null());
}

unsafe fn reset_state(s: *mut State) {
    (*s).x.have = 0;
    (*s).past = 0;
    if (*s).mode == READ {
        (*s).eof = 0;
        (*s).how = LOOK;
        (*s).junk = -1;
    } else {
        (*s).reset = 0;
    }
    (*s).again = 0;
    (*s).skip = 0;
    clear_error(s);
    (*s).x.pos = 0;
    (*s).strm.avail_in = 0;
}

unsafe fn open_file(path: *const c_char, fd: c_int, mode: *const c_char) -> GzFile {
    if path.is_null() || mode.is_null() {
        return null_mut();
    }
    let mut access = 0;
    let mut level = -1;
    let mut strategy = 0;
    let mut direct = 0;
    let mut flags = 0;
    let mut exclusive = false;
    for &b in CStr::from_ptr(mode).to_bytes() {
        match b {
            b'0'..=b'9' => level = (b - b'0') as c_int,
            b'r' => access = READ,
            b'w' => access = WRITE,
            b'a' => access = APPEND,
            b'+' => return null_mut(),
            b'e' => flags |= O_CLOEXEC,
            b'x' => exclusive = true,
            b'f' => strategy = 1,
            b'h' => strategy = 2,
            b'R' => strategy = 3,
            b'F' => strategy = 4,
            b'G' => direct = -1,
            b'N' => flags |= O_NONBLOCK,
            b'T' => direct = 1,
            _ => {}
        }
    }
    if access == 0 || (access == READ && direct == 1) || (access != READ && direct == -1) {
        return null_mut();
    }
    if access == READ {
        if direct == 0 {
            direct = 1;
        }
    } else {
        flags |= O_WRONLY | O_CREAT;
        if exclusive {
            flags |= O_EXCL;
        }
        flags |= if access == WRITE { O_TRUNC } else { O_APPEND };
    }

    let s = malloc(size_of::<State>()).cast::<State>();
    if s.is_null() {
        return null_mut();
    }
    let path_len = strlen(path) + 1;
    let owned_path = malloc(path_len).cast::<c_char>();
    if owned_path.is_null() {
        free(s.cast());
        return null_mut();
    }
    ptr::copy_nonoverlapping(path, owned_path, path_len);
    let fd = if fd == -1 {
        open(path, flags, 0o666 as c_uint)
    } else {
        if flags & O_NONBLOCK != 0 {
            fcntl(fd, 4, fcntl(fd, 3) | O_NONBLOCK);
        }
        if flags & O_CLOEXEC != 0 {
            fcntl(fd, 2, fcntl(fd, 1) | 1);
        }
        fd
    };
    if fd == -1 {
        free(owned_path.cast());
        free(s.cast());
        return null_mut();
    }
    let mut start = 0;
    if access == APPEND {
        lseek(fd, 0, SEEK_END);
        access = WRITE;
    } else if access == READ {
        let offset = lseek(fd, 0, SEEK_CUR);
        if offset != -1 {
            start = offset;
        }
    }
    s.write(zeroed());
    (*s).path = owned_path;
    (*s).fd = fd;
    (*s).mode = access;
    (*s).want = 8192;
    (*s).level = level;
    (*s).strategy = strategy;
    (*s).direct = direct;
    (*s).start = start;
    reset_state(s);
    s.cast()
}

#[no_mangle]
pub unsafe extern "C" fn gzopen(path: *const c_char, mode: *const c_char) -> GzFile {
    open_file(path, -1, mode)
}

#[no_mangle]
pub unsafe extern "C" fn gzopen64(path: *const c_char, mode: *const c_char) -> GzFile {
    open_file(path, -1, mode)
}

#[no_mangle]
pub unsafe extern "C" fn gzdopen(fd: c_int, mode: *const c_char) -> GzFile {
    if fd < 0 {
        return null_mut();
    }
    let mut path = [0 as c_char; 7 + 3 * size_of::<c_int>()];
    snprintf(path.as_mut_ptr(), path.len(), c"<fd:%d>".as_ptr(), fd);
    open_file(path.as_ptr(), fd, mode)
}

unsafe fn valid(s: *mut State) -> bool {
    !s.is_null() && matches!((*s).mode, READ | WRITE)
}

unsafe fn read_error(s: *mut State) -> bool {
    !matches!((*s).err, OK | BUF_ERROR)
}

#[no_mangle]
pub unsafe extern "C" fn gzbuffer(file: GzFile, size: c_uint) -> c_int {
    let s = file.cast::<State>();
    if !valid(s) || (*s).size != 0 || size > c_uint::MAX / 2 {
        return -1;
    }
    (*s).want = size.max(8);
    0
}

#[no_mangle]
pub unsafe extern "C" fn gzrewind(file: GzFile) -> c_int {
    let s = file.cast::<State>();
    if s.is_null() || (*s).mode != READ || read_error(s) {
        return -1;
    }
    if lseek((*s).fd, (*s).start, SEEK_SET) == -1 {
        return -1;
    }
    reset_state(s);
    0
}

unsafe fn consume(s: *mut State, n: c_uint) {
    (*s).x.have -= n;
    (*s).x.next = (*s).x.next.wrapping_add(n as usize);
    (*s).x.pos = (*s).x.pos.wrapping_add(n as c_long);
}

unsafe fn skip_have(s: *mut State) {
    let n = ((*s).x.have as c_long).min((*s).skip) as c_uint;
    consume(s, n);
    (*s).skip -= n as c_long;
}

#[no_mangle]
pub unsafe extern "C" fn gzseek64(file: GzFile, offset: c_long, whence: c_int) -> c_long {
    let s = file.cast::<State>();
    if !valid(s) || read_error(s) {
        return -1;
    }
    let base = match whence {
        SEEK_SET => 0,
        SEEK_CUR => gztell64(file),
        _ => return -1,
    };
    let Some(pos) = base.checked_add(offset).filter(|&p| p >= 0) else {
        return -1;
    };
    if (*s).mode == READ && (*s).how == COPY {
        let Some(delta) = pos
            .checked_sub((*s).x.pos)
            .and_then(|n| n.checked_sub((*s).x.have as c_long))
        else {
            return -1;
        };
        if lseek((*s).fd, delta, SEEK_CUR) == -1 {
            return -1;
        }
        (*s).x.have = 0;
        (*s).eof = 0;
        (*s).past = 0;
        (*s).skip = 0;
        clear_error(s);
        (*s).strm.avail_in = 0;
        (*s).x.pos = pos;
        return pos;
    }
    if pos < (*s).x.pos && ((*s).mode != READ || gzrewind(file) == -1) {
        return -1;
    }
    let Some(skip) = pos.checked_sub((*s).x.pos) else {
        return -1;
    };
    (*s).skip = skip;
    if (*s).mode == READ {
        skip_have(s);
    }
    pos
}

#[no_mangle]
pub unsafe extern "C" fn gzseek(file: GzFile, offset: c_long, whence: c_int) -> c_long {
    gzseek64(file, offset, whence)
}

#[no_mangle]
pub unsafe extern "C" fn gztell64(file: GzFile) -> c_long {
    let s = file.cast::<State>();
    if !valid(s) {
        return -1;
    }
    (*s).x.pos.wrapping_add(if (*s).past != 0 { 0 } else { (*s).skip })
}

#[no_mangle]
pub unsafe extern "C" fn gztell(file: GzFile) -> c_long {
    gztell64(file)
}

#[no_mangle]
pub unsafe extern "C" fn gzoffset64(file: GzFile) -> c_long {
    let s = file.cast::<State>();
    if !valid(s) {
        return -1;
    }
    let offset = lseek((*s).fd, 0, SEEK_CUR);
    if offset != -1 && (*s).mode == READ {
        offset - (*s).strm.avail_in as c_long
    } else {
        offset
    }
}

#[no_mangle]
pub unsafe extern "C" fn gzoffset(file: GzFile) -> c_long {
    gzoffset64(file)
}

#[no_mangle]
pub unsafe extern "C" fn gzeof(file: GzFile) -> c_int {
    let s = file.cast::<State>();
    if !s.is_null() && (*s).mode == READ {
        (*s).past
    } else {
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn gzerror(file: GzFile, errnum: *mut c_int) -> *const c_char {
    let s = file.cast::<State>();
    if !valid(s) {
        return ptr::null();
    }
    if !errnum.is_null() {
        *errnum = (*s).err;
    }
    if (*s).err == MEM_ERROR {
        c"out of memory".as_ptr()
    } else if (*s).msg.is_null() {
        c"".as_ptr()
    } else {
        (*s).msg
    }
}

#[no_mangle]
pub unsafe extern "C" fn gzclearerr(file: GzFile) {
    let s = file.cast::<State>();
    if valid(s) {
        if (*s).mode == READ {
            (*s).eof = 0;
            (*s).past = 0;
        }
        clear_error(s);
    }
}

unsafe fn load(s: *mut State, buf: *mut u8, len: c_uint, have: *mut c_uint) -> c_int {
    (*s).again = 0;
    let errno = __errno_location();
    *errno = 0;
    *have = 0;
    loop {
        let get = (len - *have).min(IO_MAX);
        let n = read((*s).fd, buf.add(*have as usize).cast(), get as usize);
        if n < 0 {
            let code = *errno;
            if code == EAGAIN {
                (*s).again = 1;
                if *have != 0 {
                    return 0;
                }
            }
            set_error(s, ERRNO, strerror(code));
            return -1;
        }
        if n == 0 {
            (*s).eof = 1;
            return 0;
        }
        *have += n as c_uint;
        if *have == len {
            return 0;
        }
    }
}

unsafe fn avail(s: *mut State) -> c_int {
    if read_error(s) {
        return -1;
    }
    if (*s).eof == 0 {
        let st = ptr::addr_of_mut!((*s).strm);
        let n = (*st).avail_in as usize;
        if n != 0 && (*st).next_in != (*s).input {
            ptr::copy((*st).next_in, (*s).input, n);
        }
        let mut got = 0;
        if load(s, (*s).input.add(n), (*s).size - n as c_uint, &mut got) == -1 {
            // Keep next_in valid if the unread bytes have been moved.
            if n != 0 {
                (*st).next_in = (*s).input;
            }
            return -1;
        }
        (*st).avail_in += got;
        (*st).next_in = (*s).input;
    }
    0
}

unsafe fn look(s: *mut State) -> c_int {
    let st = ptr::addr_of_mut!((*s).strm);
    if (*s).size == 0 {
        let input = malloc((*s).want as usize).cast::<u8>();
        let output = malloc(2 * (*s).want as usize).cast::<u8>();
        if input.is_null() || output.is_null() {
            free(input.cast());
            free(output.cast());
            set_error(s, MEM_ERROR, c"out of memory".as_ptr());
            return -1;
        }
        (*st).zalloc = None;
        (*st).zfree = None;
        (*st).opaque = null_mut();
        (*st).avail_in = 0;
        (*st).next_in = null_mut();
        if inflateInit2_(st, 31, VERSION.as_ptr(), STREAM_SIZE) != OK {
            free(output.cast());
            free(input.cast());
            set_error(s, MEM_ERROR, c"out of memory".as_ptr());
            return -1;
        }
        (*s).input = input;
        (*s).output = output;
        (*s).size = (*s).want;
    }
    if (*s).direct == -1 || (*s).junk == 0 {
        if (*s).junk == 0 && (*st).avail_in == 0 {
            if avail(s) == -1 {
                return -1;
            }
            if (*st).avail_in == 0 {
                return 0;
            }
        }
        inflateReset(st);
        (*s).how = GZIP;
        (*s).junk = ((*s).junk != -1) as c_int;
        (*s).direct = 0;
        return 0;
    }
    if avail(s) == -1 {
        return -1;
    }
    let n = (*st).avail_in;
    if n == 0 || ((*s).again != 0 && n < 4) {
        return 0;
    }
    let p = (*st).next_in;
    if n >= 4 && *p == 31 && *p.add(1) == 139 && *p.add(2) == 8 && *p.add(3) < 32 {
        inflateReset(st);
        (*s).how = GZIP;
        (*s).junk = 0;
        (*s).direct = 0;
        return 0;
    }
    (*s).x.next = (*s).output;
    ptr::copy_nonoverlapping(p, (*s).x.next, n as usize);
    (*s).x.have = n;
    (*st).avail_in = 0;
    (*s).how = COPY;
    0
}

unsafe fn unexpected_end(s: *mut State) {
    set_error(s, BUF_ERROR, c"unexpected end of file".as_ptr());
}

unsafe fn decomp(s: *mut State) -> c_int {
    let st = ptr::addr_of_mut!((*s).strm);
    let had = (*st).avail_out;
    let output = (*st).next_out;
    let mut ret = OK;
    loop {
        if (*st).avail_in == 0 && avail(s) == -1 {
            ret = (*s).err;
            break;
        }
        if (*st).avail_in == 0 {
            if (*s).again == 0 {
                unexpected_end(s);
            }
            break;
        }
        ret = inflate(st, NO_FLUSH);
        if (*st).avail_out < had {
            (*s).junk = 0;
        }
        match ret {
            STREAM_ERROR | NEED_DICT => {
                set_error(s, STREAM_ERROR, c"internal error: inflate stream corrupt".as_ptr());
                break;
            }
            MEM_ERROR => {
                set_error(s, MEM_ERROR, c"out of memory".as_ptr());
                break;
            }
            DATA_ERROR => {
                if (*s).junk == 1 {
                    (*st).avail_in = 0;
                    (*s).eof = 1;
                    (*s).how = LOOK;
                    ret = OK;
                } else {
                    let msg = if (*st).msg.is_null() {
                        c"compressed data error".as_ptr()
                    } else {
                        (*st).msg
                    };
                    set_error(s, DATA_ERROR, msg);
                }
                break;
            }
            _ => {}
        }
        if (*st).avail_out == 0 || ret == STREAM_END {
            break;
        }
    }
    (*s).x.have = had - (*st).avail_out;
    (*s).x.next = output;
    if ret == STREAM_END {
        (*s).junk = 0;
        (*s).how = LOOK;
        0
    } else if ret == OK {
        0
    } else {
        -1
    }
}

unsafe fn fetch(s: *mut State) -> c_int {
    if read_error(s) && (*s).again == 0 {
        return -1;
    }
    loop {
        match (*s).how {
            LOOK => {
                if look(s) == -1 {
                    return -1;
                }
                if (*s).how == LOOK {
                    return 0;
                }
            }
            COPY => {
                if load(s, (*s).output, (*s).size * 2, ptr::addr_of_mut!((*s).x.have)) == -1 {
                    return -1;
                }
                (*s).x.next = (*s).output;
                return 0;
            }
            GZIP => {
                (*s).strm.avail_out = (*s).size * 2;
                (*s).strm.next_out = (*s).output;
                if decomp(s) == -1 {
                    return -1;
                }
            }
            _ => {
                set_error(s, STREAM_ERROR, c"state corrupt".as_ptr());
                return -1;
            }
        }
        if (*s).x.have != 0 || ((*s).eof != 0 && (*s).strm.avail_in == 0) {
            return 0;
        }
    }
}

unsafe fn at_input_end(s: *mut State) -> bool {
    if (*s).eof == 0 || (*s).strm.avail_in != 0 {
        return false;
    }
    if (*s).how == GZIP && (*s).err == OK {
        unexpected_end(s);
    }
    true
}

unsafe fn skip_read(s: *mut State) -> c_int {
    while (*s).skip != 0 {
        if (*s).x.have != 0 {
            skip_have(s);
        } else if at_input_end(s) {
            (*s).skip = 0;
            (*s).past = 1;
            break;
        } else if fetch(s) == -1 && (*s).x.have == 0 {
            return -1;
        }
    }
    0
}

unsafe fn read_bytes(s: *mut State, mut buf: *mut u8, mut len: usize) -> usize {
    if len == 0 || ((*s).skip != 0 && skip_read(s) == -1) {
        return 0;
    }
    let mut got = 0;
    while len != 0 {
        let mut n = len.min(c_uint::MAX as usize) as c_uint;
        let err;
        if (*s).x.have != 0 {
            n = n.min((*s).x.have);
            ptr::copy_nonoverlapping((*s).x.next, buf, n as usize);
            consume(s, n);
            err = (*s).err != OK;
        } else {
            if at_input_end(s) {
                break;
            }
            if (*s).how == LOOK || n < (*s).size * 2 {
                if fetch(s) == -1 && (*s).x.have == 0 {
                    break;
                }
                continue;
            }
            if (*s).how == COPY {
                let request = n;
                err = load(s, buf, request, &mut n) == -1;
            } else {
                (*s).strm.avail_out = n;
                (*s).strm.next_out = buf;
                err = decomp(s) == -1;
                n = (*s).x.have;
                (*s).x.have = 0;
            }
            (*s).x.pos = (*s).x.pos.wrapping_add(n as c_long);
        }
        len -= n as usize;
        buf = buf.add(n as usize);
        got += n as usize;
        if err {
            break;
        }
    }
    if len != 0 && (*s).eof != 0 {
        (*s).past = 1;
    }
    got
}

unsafe fn read_ready(s: *mut State) -> bool {
    if s.is_null()
        || (*s).mode != READ
        || (read_error(s) && (*s).again == 0 && (*s).x.have == 0)
    {
        return false;
    }
    if (*s).again != 0 {
        clear_error(s);
    }
    true
}

#[no_mangle]
pub unsafe extern "C" fn gzread(file: GzFile, buf: *mut c_void, len: c_uint) -> c_int {
    let s = file.cast::<State>();
    if !read_ready(s) {
        return -1;
    }
    if len > c_int::MAX as c_uint {
        if !read_error(s) {
            set_error(s, STREAM_ERROR, c"request does not fit in an int".as_ptr());
        }
        return -1;
    }
    let got = read_bytes(s, buf.cast(), len as usize);
    if got == 0 {
        if read_error(s) {
            return -1;
        }
        if (*s).again != 0 {
            set_error(s, ERRNO, strerror(*__errno_location()));
            return -1;
        }
    }
    got as c_int
}

#[no_mangle]
pub unsafe extern "C" fn gzfread(
    buf: *mut c_void,
    size: usize,
    nitems: usize,
    file: GzFile,
) -> usize {
    let s = file.cast::<State>();
    if !read_ready(s) {
        return 0;
    }
    let Some(len) = size.checked_mul(nitems) else {
        if !read_error(s) {
            set_error(s, STREAM_ERROR, c"request does not fit in a size_t".as_ptr());
        }
        return 0;
    };
    if len == 0 {
        0
    } else {
        read_bytes(s, buf.cast(), len) / size
    }
}

#[no_mangle]
pub unsafe extern "C" fn gzgetc(file: GzFile) -> c_int {
    let s = file.cast::<State>();
    if !read_ready(s) {
        return -1;
    }
    if (*s).x.have != 0 {
        let byte = *(*s).x.next;
        consume(s, 1);
        return byte as c_int;
    }
    let mut byte = 0;
    if read_bytes(s, &mut byte, 1) == 1 {
        byte as c_int
    } else {
        -1
    }
}

#[no_mangle]
pub unsafe extern "C" fn gzgetc_(file: GzFile) -> c_int {
    gzgetc(file)
}

#[no_mangle]
pub unsafe extern "C" fn gzungetc(c: c_int, file: GzFile) -> c_int {
    let s = file.cast::<State>();
    if s.is_null() || (*s).mode != READ {
        return -1;
    }
    if (*s).how == LOOK && (*s).x.have == 0 {
        look(s);
    }
    if (*s).size == 0 {
        return -1;
    }
    if (*s).again != 0 {
        clear_error(s);
    }
    if ((*s).skip != 0 && skip_read(s) == -1) || c < 0 {
        return -1;
    }
    let capacity = (*s).size * 2;
    let n = (*s).x.have;
    if n == capacity {
        if !read_error(s) {
            set_error(s, DATA_ERROR, c"out of room to push characters".as_ptr());
        }
        return -1;
    }
    if n == 0 {
        (*s).x.next = (*s).output.add(capacity as usize - 1);
    } else {
        if (*s).x.next == (*s).output {
            let dest = (*s).output.add((capacity - n) as usize);
            ptr::copy((*s).output, dest, n as usize);
            (*s).x.next = dest;
        }
        (*s).x.next = (*s).x.next.sub(1);
    }
    *(*s).x.next = c as u8;
    (*s).x.have += 1;
    (*s).x.pos = (*s).x.pos.wrapping_sub(1);
    (*s).past = 0;
    c
}

#[no_mangle]
pub unsafe extern "C" fn gzgets(file: GzFile, buf: *mut c_char, len: c_int) -> *mut c_char {
    let s = file.cast::<State>();
    if buf.is_null() || len < 1 || !read_ready(s) {
        return null_mut();
    }
    if (*s).skip != 0 && skip_read(s) == -1 {
        return null_mut();
    }
    let mut used = 0usize;
    let limit = len as usize - 1;
    while used < limit {
        if (*s).x.have == 0 && fetch(s) == -1 && (*s).x.have == 0 {
            break;
        }
        if (*s).x.have == 0 {
            (*s).past = 1;
            break;
        }
        let n = ((*s).x.have as usize).min(limit - used);
        let bytes = std::slice::from_raw_parts((*s).x.next, n);
        let newline = bytes.iter().position(|&b| b == b'\n');
        let take = newline.map_or(n, |i| i + 1);
        ptr::copy_nonoverlapping((*s).x.next, buf.cast::<u8>().add(used), take);
        consume(s, take as c_uint);
        used += take;
        if newline.is_some() {
            break;
        }
    }
    if used == 0 && len > 1 {
        return null_mut();
    }
    *buf.add(used) = 0;
    buf
}

#[no_mangle]
pub unsafe extern "C" fn gzdirect(file: GzFile) -> c_int {
    let s = file.cast::<State>();
    if s.is_null() {
        return 0;
    }
    if (*s).mode == READ && (*s).how == LOOK && (*s).x.have == 0 {
        look(s);
        skip_have(s);
    }
    ((*s).direct == 1) as c_int
}

#[no_mangle]
pub unsafe extern "C" fn gzclose_r(file: GzFile) -> c_int {
    let s = file.cast::<State>();
    if s.is_null() || (*s).mode != READ {
        return STREAM_ERROR;
    }
    if (*s).size != 0 {
        inflateEnd(ptr::addr_of_mut!((*s).strm));
        free((*s).output.cast());
        free((*s).input.cast());
    }
    let err = if (*s).err == BUF_ERROR { BUF_ERROR } else { OK };
    clear_error(s);
    free((*s).path.cast());
    let ret = close((*s).fd);
    free(s.cast());
    if ret != 0 { ERRNO } else { err }
}

unsafe fn init_write(s: *mut State) -> c_int {
    let input = malloc(2 * (*s).want as usize).cast::<u8>();
    if input.is_null() {
        set_error(s, MEM_ERROR, c"out of memory".as_ptr());
        return -1;
    }
    let st = ptr::addr_of_mut!((*s).strm);
    if (*s).direct == 0 {
        let output = malloc((*s).want as usize).cast::<u8>();
        if output.is_null() {
            free(input.cast());
            set_error(s, MEM_ERROR, c"out of memory".as_ptr());
            return -1;
        }
        (*st).zalloc = None;
        (*st).zfree = None;
        (*st).opaque = null_mut();
        if deflateInit2_(
            st,
            (*s).level,
            8,
            31,
            8,
            (*s).strategy,
            VERSION.as_ptr(),
            STREAM_SIZE,
        ) != OK
        {
            free(output.cast());
            free(input.cast());
            set_error(s, MEM_ERROR, c"out of memory".as_ptr());
            return -1;
        }
        (*s).output = output;
        (*st).avail_out = (*s).want;
        (*st).next_out = output;
        (*s).x.next = output;
    }
    (*s).input = input;
    (*st).next_in = null_mut();
    (*s).size = (*s).want;
    0
}

unsafe fn write_chunk(s: *mut State, p: *const u8, len: c_uint) -> isize {
    let errno = __errno_location();
    *errno = 0;
    (*s).again = 0;
    let n = write((*s).fd, p.cast(), len.min(IO_MAX) as usize);
    if n < 0 {
        let code = *errno;
        (*s).again = (code == EAGAIN) as c_int;
        set_error(s, ERRNO, strerror(code));
    }
    n
}

unsafe fn comp(s: *mut State, flush: c_int) -> c_int {
    if (*s).size == 0 && init_write(s) == -1 {
        return -1;
    }
    let st = ptr::addr_of_mut!((*s).strm);
    if (*s).direct != 0 {
        while (*st).avail_in != 0 {
            let n = write_chunk(s, (*st).next_in, (*st).avail_in);
            if n < 0 {
                return -1;
            }
            (*st).avail_in -= n as c_uint;
            (*st).next_in = (*st).next_in.add(n as usize);
        }
        return 0;
    }
    if (*s).reset != 0 {
        if (*st).avail_in == 0 && flush == NO_FLUSH {
            return 0;
        }
        deflateReset(st);
        (*s).reset = 0;
    }
    let mut ret = OK;
    loop {
        if (*st).avail_out == 0 || (flush != NO_FLUSH && (flush != FINISH || ret == STREAM_END)) {
            while (*st).next_out != (*s).x.next {
                let put = (*st).next_out.offset_from((*s).x.next) as c_uint;
                let n = write_chunk(s, (*s).x.next, put);
                if n < 0 {
                    return -1;
                }
                (*s).x.next = (*s).x.next.add(n as usize);
            }
            if (*st).avail_out == 0 {
                (*st).avail_out = (*s).size;
                (*st).next_out = (*s).output;
                (*s).x.next = (*s).output;
            }
        }
        let have = (*st).avail_out;
        ret = deflate(st, flush);
        if ret == STREAM_ERROR {
            set_error(s, STREAM_ERROR, c"internal error: deflate stream corrupt".as_ptr());
            return -1;
        }
        if have == (*st).avail_out {
            break;
        }
    }
    if flush == FINISH {
        (*s).reset = 1;
    }
    0
}

unsafe fn zero_fill(s: *mut State) -> c_int {
    if (*s).size == 0 && init_write(s) == -1 {
        return -1;
    }
    let st = ptr::addr_of_mut!((*s).strm);
    if (*st).avail_in != 0 && comp(s, NO_FLUSH) == -1 {
        return -1;
    }
    let first = (*s).skip.min((*s).size as c_long) as usize;
    ptr::write_bytes((*s).input, 0, first);
    while (*s).skip != 0 {
        let n = (*s).skip.min((*s).size as c_long) as c_uint;
        (*st).avail_in = n;
        (*st).next_in = (*s).input;
        let ret = comp(s, NO_FLUSH);
        let written = (n - (*st).avail_in) as c_long;
        (*s).x.pos = (*s).x.pos.wrapping_add(written);
        (*s).skip -= written;
        if ret == -1 {
            (*st).avail_in = 0;
            (*st).next_in = (*s).input;
            return -1;
        }
    }
    0
}

unsafe fn input_end(s: *mut State) -> usize {
    if (*s).strm.avail_in == 0 {
        (*s).strm.next_in = (*s).input;
        0
    } else {
        (*s).strm.next_in.offset_from((*s).input) as usize + (*s).strm.avail_in as usize
    }
}

unsafe fn write_bytes(s: *mut State, mut buf: *const u8, mut len: usize) -> usize {
    if len == 0
        || ((*s).size == 0 && init_write(s) == -1)
        || ((*s).skip != 0 && zero_fill(s) == -1)
    {
        return 0;
    }
    let total = len;
    let st = ptr::addr_of_mut!((*s).strm);
    if len < (*s).size as usize {
        loop {
            let have = input_end(s);
            // A nonblocking formatted write may have left bytes past size.
            let n = ((*s).size as usize).saturating_sub(have).min(len);
            ptr::copy_nonoverlapping(buf, (*s).input.add(have), n);
            (*st).avail_in += n as c_uint;
            (*s).x.pos = (*s).x.pos.wrapping_add(n as c_long);
            buf = buf.add(n);
            len -= n;
            if len == 0 {
                break;
            }
            if comp(s, NO_FLUSH) == -1 {
                return if (*s).again != 0 { total - len } else { 0 };
            }
        }
    } else {
        if (*st).avail_in != 0 && comp(s, NO_FLUSH) == -1 {
            return 0;
        }
        (*st).next_in = buf.cast_mut();
        while len != 0 {
            let n = len.min(c_uint::MAX as usize) as c_uint;
            (*st).avail_in = n;
            let ret = comp(s, NO_FLUSH);
            let used = (n - (*st).avail_in) as usize;
            (*s).x.pos = (*s).x.pos.wrapping_add(used as c_long);
            len -= used;
            if ret == -1 {
                (*st).avail_in = 0;
                (*st).next_in = (*s).input;
                return if (*s).again != 0 { total - len } else { 0 };
            }
        }
        (*st).next_in = (*s).input;
    }
    total
}

unsafe fn can_write(s: *mut State) -> bool {
    !s.is_null() && (*s).mode == WRITE && ((*s).err == OK || (*s).again != 0)
}

#[no_mangle]
pub unsafe extern "C" fn gzwrite(file: GzFile, buf: *const c_void, len: c_uint) -> c_int {
    let s = file.cast::<State>();
    if !can_write(s) {
        return 0;
    }
    clear_error(s);
    if len > c_int::MAX as c_uint {
        set_error(s, DATA_ERROR, c"requested length does not fit in int".as_ptr());
        return 0;
    }
    write_bytes(s, buf.cast(), len as usize) as c_int
}

#[no_mangle]
pub unsafe extern "C" fn gzfwrite(
    buf: *const c_void,
    size: usize,
    nitems: usize,
    file: GzFile,
) -> usize {
    let s = file.cast::<State>();
    if !can_write(s) {
        return 0;
    }
    clear_error(s);
    let Some(len) = size.checked_mul(nitems) else {
        set_error(s, STREAM_ERROR, c"request does not fit in a size_t".as_ptr());
        return 0;
    };
    if len == 0 {
        0
    } else {
        write_bytes(s, buf.cast(), len) / size
    }
}

#[no_mangle]
pub unsafe extern "C" fn gzputc(file: GzFile, c: c_int) -> c_int {
    let s = file.cast::<State>();
    if !can_write(s) {
        return -1;
    }
    clear_error(s);
    if (*s).skip != 0 && zero_fill(s) == -1 {
        return -1;
    }
    if (*s).size != 0 {
        let have = input_end(s);
        if have < (*s).size as usize {
            *(*s).input.add(have) = c as u8;
            (*s).strm.avail_in += 1;
            (*s).x.pos = (*s).x.pos.wrapping_add(1);
            return c & 0xff;
        }
    }
    let byte = c as u8;
    if write_bytes(s, &byte, 1) == 1 { c & 0xff } else { -1 }
}

#[no_mangle]
pub unsafe extern "C" fn gzputs(file: GzFile, string: *const c_char) -> c_int {
    let s = file.cast::<State>();
    if !can_write(s) {
        return -1;
    }
    clear_error(s);
    let len = strlen(string);
    if len > c_int::MAX as usize {
        set_error(s, STREAM_ERROR, c"string length does not fit in int".as_ptr());
        return -1;
    }
    let put = write_bytes(s, string.cast(), len);
    if len != 0 && put == 0 { -1 } else { put as c_int }
}

unsafe fn vacate(s: *mut State) -> bool {
    let st = ptr::addr_of_mut!((*s).strm);
    if (*st).next_in.is_null()
        || (*st).next_in.offset_from((*s).input) as usize + (*st).avail_in as usize
            <= (*s).size as usize
    {
        return false;
    }
    comp(s, NO_FLUSH);
    if (*st).avail_in != 0 {
        ptr::copy((*st).next_in, (*s).input, (*st).avail_in as usize);
    }
    (*st).next_in = (*s).input;
    (*st).avail_in > (*s).size
}

#[no_mangle]
pub unsafe extern "C" fn gzvprintf(
    file: GzFile,
    format: *const c_char,
    args: *mut VaList,
) -> c_int {
    let s = file.cast::<State>();
    if !can_write(s) {
        return STREAM_ERROR;
    }
    clear_error(s);
    if ((*s).size == 0 && init_write(s) == -1) || ((*s).skip != 0 && zero_fill(s) == -1) {
        return (*s).err;
    }
    let stalled = vacate(s);
    if (*s).err != OK {
        if stalled && (*s).again != 0 {
            set_error(s, BUF_ERROR, c"stalled write on gzprintf".as_ptr());
            return (*s).err;
        }
        if (*s).again == 0 {
            return (*s).err;
        }
    }
    let end = input_end(s);
    let next = (*s).input.add(end).cast::<c_char>();
    let size = (*s).size as usize;
    *next.add(size - 1) = 0;
    let len = vsnprintf(next, size, format, args);
    if len <= 0 || len as usize >= size || *next.add(size - 1) != 0 {
        return 0;
    }
    (*s).strm.avail_in += len as c_uint;
    (*s).x.pos = (*s).x.pos.wrapping_add(len as c_long);
    if vacate(s) {
        (*s).strm.avail_in -= len as c_uint;
        (*s).x.pos = (*s).x.pos.wrapping_sub(len as c_long);
        if (*s).again != 0 {
            set_error(s, BUF_ERROR, c"stalled write on gzprintf".as_ptr());
        }
        return (*s).err;
    }
    if (*s).err != OK && (*s).again == 0 {
        return (*s).err;
    }
    len
}

#[unsafe(naked)]
#[no_mangle]
pub unsafe extern "C" fn gzprintf(_file: GzFile, _format: *const c_char) -> c_int {
    // 176 bytes of register saves, then 24 bytes for va_list. On entry
    // rsp is 8 mod 16, so subtracting 200 aligns it for the call.
    naked_asm!(
        "sub rsp, 200",
        "mov [rsp + 0], rdi",
        "mov [rsp + 8], rsi",
        "mov [rsp + 16], rdx",
        "mov [rsp + 24], rcx",
        "mov [rsp + 32], r8",
        "mov [rsp + 40], r9",
        "test al, al",
        "jz 2f",
        "movaps [rsp + 48], xmm0",
        "movaps [rsp + 64], xmm1",
        "movaps [rsp + 80], xmm2",
        "movaps [rsp + 96], xmm3",
        "movaps [rsp + 112], xmm4",
        "movaps [rsp + 128], xmm5",
        "movaps [rsp + 144], xmm6",
        "movaps [rsp + 160], xmm7",
        "2:",
        "mov dword ptr [rsp + 176], 16",
        "mov dword ptr [rsp + 180], 48",
        "lea rax, [rsp + 208]",
        "mov [rsp + 184], rax",
        "mov [rsp + 192], rsp",
        "lea rdx, [rsp + 176]",
        "call {vprintf}",
        "add rsp, 200",
        "ret",
        vprintf = sym gzvprintf,
    );
}

#[no_mangle]
pub unsafe extern "C" fn gzflush(file: GzFile, flush: c_int) -> c_int {
    let s = file.cast::<State>();
    if !can_write(s) {
        return STREAM_ERROR;
    }
    clear_error(s);
    if !(NO_FLUSH..=FINISH).contains(&flush) {
        return STREAM_ERROR;
    }
    if (*s).skip != 0 && zero_fill(s) == -1 {
        return (*s).err;
    }
    comp(s, flush);
    (*s).err
}

#[no_mangle]
pub unsafe extern "C" fn gzsetparams(file: GzFile, level: c_int, strategy: c_int) -> c_int {
    let s = file.cast::<State>();
    if !can_write(s) || (*s).direct != 0 {
        return STREAM_ERROR;
    }
    clear_error(s);
    if level == (*s).level && strategy == (*s).strategy {
        return OK;
    }
    if (*s).skip != 0 && zero_fill(s) == -1 {
        return (*s).err;
    }
    if (*s).size != 0 {
        if (*s).strm.avail_in != 0 && comp(s, BLOCK) == -1 {
            return (*s).err;
        }
        deflateParams(ptr::addr_of_mut!((*s).strm), level, strategy);
    }
    (*s).level = level;
    (*s).strategy = strategy;
    OK
}

#[no_mangle]
pub unsafe extern "C" fn gzclose_w(file: GzFile) -> c_int {
    let s = file.cast::<State>();
    if s.is_null() || (*s).mode != WRITE {
        return STREAM_ERROR;
    }
    let mut ret = OK;
    if (*s).skip != 0 && zero_fill(s) == -1 {
        ret = (*s).err;
    }
    if comp(s, FINISH) == -1 {
        ret = (*s).err;
    }
    if (*s).size != 0 {
        if (*s).direct == 0 {
            deflateEnd(ptr::addr_of_mut!((*s).strm));
            free((*s).output.cast());
        }
        free((*s).input.cast());
    }
    clear_error(s);
    free((*s).path.cast());
    if close((*s).fd) == -1 {
        ret = ERRNO;
    }
    free(s.cast());
    ret
}

#[no_mangle]
pub unsafe extern "C" fn gzclose(file: GzFile) -> c_int {
    let s = file.cast::<State>();
    if s.is_null() {
        STREAM_ERROR
    } else if (*s).mode == READ {
        gzclose_r(file)
    } else {
        gzclose_w(file)
    }
}
