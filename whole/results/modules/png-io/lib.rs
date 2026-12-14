#![crate_type = "cdylib"]
#![allow(non_camel_case_types)]

use std::arch::naked_asm;
use std::ffi::{c_char, c_int, c_void};
use std::mem::{offset_of, size_of, MaybeUninit};
use std::ptr::{self, null, null_mut};

#[cfg(not(all(target_os = "linux", target_arch = "x86_64", target_env = "gnu")))]
compile_error!("This libpng ABI requires Linux x86-64 with glibc.");

#[repr(C, align(8))]
pub struct png_jmp_buf {
    storage: [MaybeUninit<u8>; 200],
}

pub type png_error_ptr = Option<unsafe extern "C" fn(*mut png_struct, *const c_char)>;
pub type png_rw_ptr = Option<unsafe extern "C" fn(*mut png_struct, *mut u8, usize)>;
pub type png_flush_ptr = Option<unsafe extern "C" fn(*mut png_struct)>;
pub type png_longjmp_ptr = Option<unsafe extern "C" fn(*mut png_jmp_buf, c_int)>;
pub type png_malloc_ptr =
    Option<unsafe extern "C" fn(*mut png_struct, usize) -> *mut c_void>;
pub type png_free_ptr = Option<unsafe extern "C" fn(*mut png_struct, *mut c_void)>;
pub type png_warning_parameters = *mut [c_char; 32];

#[repr(C)]
pub struct png_struct {
    jmp_buf_local: png_jmp_buf,
    longjmp_fn: png_longjmp_ptr,
    jmp_buf_ptr: *mut png_jmp_buf,
    jmp_buf_size: usize,
    error_fn: png_error_ptr,
    warning_fn: png_error_ptr,
    error_ptr: *mut c_void,
    write_data_fn: png_rw_ptr,
    read_data_fn: png_rw_ptr,
    io_ptr: *mut c_void,
    opaque_272: [MaybeUninit<u8>; 28],
    mode: u32,
    flags: u32,
    opaque_308: [MaybeUninit<u8>; 236],
    chunk_name: u32,
    opaque_548: [MaybeUninit<u8>; 116],
    output_flush_fn: png_flush_ptr,
    opaque_672: [MaybeUninit<u8>; 392],
    mem_ptr: *mut c_void,
    malloc_fn: png_malloc_ptr,
    free_fn: png_free_ptr,
    opaque_1088: [MaybeUninit<u8>; 160],
}

#[repr(C)]
pub struct png_control {
    png_ptr: *mut png_struct,
    info_ptr: *mut c_void,
    error_buf: *mut c_void,
    memory: *const u8,
    size: usize,
    file_flags: u32,
}

#[repr(C)]
pub struct png_image {
    opaque: *mut png_control,
    version: u32,
    width: u32,
    height: u32,
    format: u32,
    flags: u32,
    colormap_entries: u32,
    warning_or_error: u32,
    message: [c_char; 64],
}

const _: () = {
    assert!(size_of::<png_jmp_buf>() == 200);
    assert!(size_of::<png_struct>() == 1248);
    assert!(offset_of!(png_struct, jmp_buf_local) == 0);
    assert!(offset_of!(png_struct, longjmp_fn) == 200);
    assert!(offset_of!(png_struct, jmp_buf_ptr) == 208);
    assert!(offset_of!(png_struct, jmp_buf_size) == 216);
    assert!(offset_of!(png_struct, error_fn) == 224);
    assert!(offset_of!(png_struct, warning_fn) == 232);
    assert!(offset_of!(png_struct, error_ptr) == 240);
    assert!(offset_of!(png_struct, write_data_fn) == 248);
    assert!(offset_of!(png_struct, read_data_fn) == 256);
    assert!(offset_of!(png_struct, io_ptr) == 264);
    assert!(offset_of!(png_struct, mode) == 300);
    assert!(offset_of!(png_struct, flags) == 304);
    assert!(offset_of!(png_struct, chunk_name) == 544);
    assert!(offset_of!(png_struct, output_flush_fn) == 664);
    assert!(offset_of!(png_struct, mem_ptr) == 1064);
    assert!(offset_of!(png_struct, malloc_fn) == 1072);
    assert!(offset_of!(png_struct, free_fn) == 1080);
    assert!(size_of::<png_control>() == 48);
    assert!(offset_of!(png_control, error_buf) == 16);
    assert!(offset_of!(png_image, opaque) == 0);
    assert!(offset_of!(png_image, warning_or_error) == 32);
    assert!(offset_of!(png_image, message) == 36);
};

extern "C" {
    static mut stderr: *mut c_void;

    fn fprintf(stream: *mut c_void, format: *const c_char, ...) -> c_int;
    fn fread(data: *mut c_void, size: usize, count: usize, stream: *mut c_void) -> usize;
    fn fwrite(data: *const c_void, size: usize, count: usize, stream: *mut c_void) -> usize;
    fn fflush(stream: *mut c_void) -> c_int;
    fn malloc(size: usize) -> *mut c_void;
    fn free(data: *mut c_void);
    fn abort() -> !;

    fn _setjmp(buf: *mut png_jmp_buf) -> c_int;
    fn longjmp(buf: *mut png_jmp_buf, value: c_int) -> !;
    fn png_image_free(image: *mut png_image);
}

const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
const MODE_READ: u32 = 0x8000;
const BENIGN_WARN: u32 = 0x10_0000;
const APP_WARN: u32 = 0x20_0000;
const APP_ERROR_WARN: u32 = 0x40_0000;
const MAX_ERROR_TEXT: usize = 195;
const IO_CONFLICT: &std::ffi::CStr =
    c"Can't set both read_data_fn and write_data_fn in the same structure";

#[no_mangle]
pub unsafe extern "C" fn png_error(png: *const png_struct, message: *const c_char) -> ! {
    if !png.is_null() {
        if let Some(callback) = (*png).error_fn {
            callback(png.cast_mut(), message);
        }
    }
    fprintf(
        stderr,
        c"libpng error: %s\n".as_ptr(),
        if message.is_null() {
            c"undefined".as_ptr()
        } else {
            message
        },
    );
    png_longjmp(png, 1)
}

#[no_mangle]
pub unsafe extern "C" fn png_safecat(
    buffer: *mut c_char,
    size: usize,
    mut pos: usize,
    mut string: *const c_char,
) -> usize {
    if !buffer.is_null() && pos < size {
        if !string.is_null() {
            while pos < size - 1 && *string != 0 {
                *buffer.add(pos) = *string;
                pos += 1;
                string = string.add(1);
            }
        }
        *buffer.add(pos) = 0;
    }
    pos
}

#[no_mangle]
pub unsafe extern "C" fn png_format_number(
    start: *const c_char,
    mut end: *mut c_char,
    format: c_int,
    mut number: usize,
) -> *mut c_char {
    let mut count = 0;
    let mut min_count = 1;
    let mut fractional_output = false;
    end = end.sub(1);
    *end = 0;

    while end.cast_const() > start && (number != 0 || count < min_count) {
        match format {
            5 => {
                min_count = 5;
                let digit = number % 10;
                if fractional_output || digit != 0 {
                    end = end.sub(1);
                    *end = DIGITS[digit] as c_char;
                    fractional_output = true;
                }
                number /= 10;
            }
            1 | 2 => {
                if format == 2 {
                    min_count = 2;
                }
                end = end.sub(1);
                *end = DIGITS[number % 10] as c_char;
                number /= 10;
            }
            3 | 4 => {
                if format == 4 {
                    min_count = 2;
                }
                end = end.sub(1);
                *end = DIGITS[number & 0xf] as c_char;
                number >>= 4;
            }
            _ => number = 0,
        }
        count += 1;
        if format == 5 && count == 5 && end.cast_const() > start {
            if fractional_output {
                end = end.sub(1);
                *end = b'.' as c_char;
            } else if number == 0 {
                end = end.sub(1);
                *end = b'0' as c_char;
            }
        }
    }
    end
}

#[no_mangle]
pub unsafe extern "C" fn png_warning(png: *const png_struct, message: *const c_char) {
    if !png.is_null() {
        if let Some(callback) = (*png).warning_fn {
            callback(png.cast_mut(), message);
            return;
        }
    }
    fprintf(stderr, c"libpng warning: %s\n".as_ptr(), message);
}

#[no_mangle]
pub unsafe extern "C" fn png_warning_parameter(
    parameters: png_warning_parameters,
    number: c_int,
    string: *const c_char,
) {
    if (1..=8).contains(&number) {
        png_safecat(parameters.add((number - 1) as usize).cast(), 32, 0, string);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_warning_parameter_unsigned(
    parameters: png_warning_parameters,
    number: c_int,
    format: c_int,
    value: usize,
) {
    let mut buffer = [0 as c_char; 24];
    let start = buffer.as_mut_ptr();
    let text = png_format_number(start, start.add(buffer.len()), format, value);
    png_warning_parameter(parameters, number, text);
}

#[no_mangle]
pub unsafe extern "C" fn png_warning_parameter_signed(
    parameters: png_warning_parameters,
    number: c_int,
    format: c_int,
    value: i32,
) {
    let mut buffer = [0 as c_char; 24];
    let start = buffer.as_mut_ptr();
    let mut text = png_format_number(
        start,
        start.add(buffer.len()),
        format,
        value.unsigned_abs() as usize,
    );
    if value < 0 && text > start {
        text = text.sub(1);
        *text = b'-' as c_char;
    }
    png_warning_parameter(parameters, number, text);
}

#[no_mangle]
pub unsafe extern "C" fn png_formatted_warning(
    png: *const png_struct,
    parameters: png_warning_parameters,
    mut message: *const c_char,
) {
    let mut buffer = [0 as c_char; 192];
    let mut i = 0;
    while i < buffer.len() - 1 && *message != 0 {
        if !parameters.is_null() && *message as u8 == b'@' && *message.add(1) != 0 {
            message = message.add(1);
            let digit = *message as u8;
            if (b'1'..=b'9').contains(&digit) {
                let row = parameters.add((digit - b'1') as usize).cast::<c_char>();
                let mut j = 0;
                while i < buffer.len() - 1 && j < 32 && *row.add(j) != 0 {
                    buffer[i] = *row.add(j);
                    i += 1;
                    j += 1;
                }
                message = message.add(1);
                continue;
            }
        }
        buffer[i] = *message;
        i += 1;
        message = message.add(1);
    }
    buffer[i] = 0;
    png_warning(png, buffer.as_ptr());
}

#[no_mangle]
pub unsafe extern "C" fn png_benign_error(png: *const png_struct, message: *const c_char) {
    let is_chunk = (*png).mode & MODE_READ != 0 && (*png).chunk_name != 0;
    match ((*png).flags & BENIGN_WARN != 0, is_chunk) {
        (true, true) => png_chunk_warning(png, message),
        (true, false) => png_warning(png, message),
        (false, true) => png_chunk_error(png, message),
        (false, false) => png_error(png, message),
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_app_warning(png: *const png_struct, message: *const c_char) {
    if (*png).flags & APP_WARN != 0 {
        png_warning(png, message);
    } else {
        png_error(png, message);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_app_error(png: *const png_struct, message: *const c_char) {
    if (*png).flags & APP_ERROR_WARN != 0 {
        png_warning(png, message);
    } else {
        png_error(png, message);
    }
}

unsafe fn format_chunk_message(
    png: *const png_struct,
    buffer: &mut [c_char; 214],
    message: *const c_char,
) {
    let mut pos = 0;
    for byte in (*png).chunk_name.to_be_bytes() {
        if byte.is_ascii_alphabetic() {
            buffer[pos] = byte as c_char;
            pos += 1;
        } else {
            buffer[pos] = b'[' as c_char;
            buffer[pos + 1] = DIGITS[(byte >> 4) as usize] as c_char;
            buffer[pos + 2] = DIGITS[(byte & 0xf) as usize] as c_char;
            buffer[pos + 3] = b']' as c_char;
            pos += 4;
        }
    }
    if !message.is_null() {
        buffer[pos] = b':' as c_char;
        buffer[pos + 1] = b' ' as c_char;
        pos += 2;
        png_safecat(buffer.as_mut_ptr(), pos + MAX_ERROR_TEXT + 1, pos, message);
    } else {
        buffer[pos] = 0;
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_chunk_error(png: *const png_struct, message: *const c_char) -> ! {
    if png.is_null() {
        png_error(png, message);
    }
    let mut buffer = [0 as c_char; 214];
    format_chunk_message(png, &mut buffer, message);
    png_error(png, buffer.as_ptr())
}

#[no_mangle]
pub unsafe extern "C" fn png_chunk_warning(png: *const png_struct, message: *const c_char) {
    if png.is_null() {
        png_warning(png, message);
    } else {
        let mut buffer = [0 as c_char; 214];
        format_chunk_message(png, &mut buffer, message);
        png_warning(png, buffer.as_ptr());
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_chunk_benign_error(
    png: *const png_struct,
    message: *const c_char,
) {
    if (*png).flags & BENIGN_WARN != 0 {
        png_chunk_warning(png, message);
    } else {
        png_chunk_error(png, message);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_chunk_report(
    png: *const png_struct,
    message: *const c_char,
    error: c_int,
) {
    if (*png).mode & MODE_READ != 0 {
        if error < 2 {
            png_chunk_warning(png, message);
        } else {
            png_chunk_benign_error(png, message);
        }
    } else if error < 1 {
        png_app_warning(png, message);
    } else {
        png_app_error(png, message);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_fixed_error(png: *const png_struct, name: *const c_char) -> ! {
    const PREFIX: &[u8] = b"fixed point overflow in ";
    let mut buffer = [0 as c_char; PREFIX.len() + MAX_ERROR_TEXT + 1];
    ptr::copy_nonoverlapping(PREFIX.as_ptr(), buffer.as_mut_ptr().cast(), PREFIX.len());
    png_safecat(buffer.as_mut_ptr(), buffer.len(), PREFIX.len(), name);
    png_error(png, buffer.as_ptr())
}

#[no_mangle]
pub unsafe extern "C" fn png_set_longjmp_fn(
    png: *mut png_struct,
    callback: png_longjmp_ptr,
    size: usize,
) -> *mut png_jmp_buf {
    if png.is_null() {
        return null_mut();
    }
    let local = ptr::addr_of_mut!((*png).jmp_buf_local);
    if (*png).jmp_buf_ptr.is_null() {
        (*png).jmp_buf_size = 0;
        if size <= size_of::<png_jmp_buf>() {
            (*png).jmp_buf_ptr = local;
        } else {
            (*png).jmp_buf_ptr = png_malloc_warn(png, size).cast();
            if (*png).jmp_buf_ptr.is_null() {
                return null_mut();
            }
            (*png).jmp_buf_size = size;
        }
    } else {
        let mut current_size = (*png).jmp_buf_size;
        if current_size == 0 {
            current_size = size_of::<png_jmp_buf>();
            if (*png).jmp_buf_ptr != local {
                png_error(png, c"Libpng jmp_buf still allocated".as_ptr());
            }
        }
        if current_size != size {
            png_warning(png, c"Application jmp_buf size changed".as_ptr());
            return null_mut();
        }
    }
    (*png).longjmp_fn = callback;
    (*png).jmp_buf_ptr
}

// Keep the returns-twice edge in assembly, where neither the jump buffer
// nor live values across _setjmp depend on Rust's call optimization.
#[unsafe(naked)]
#[no_mangle]
pub unsafe extern "C" fn png_free_jmpbuf(_png: *mut png_struct) {
    naked_asm!(
        "test rdi, rdi",
        "jz 5f",
        "push rbx",
        "sub rsp, 208",
        "mov rbx, rdi",
        "mov rax, [rbx + {jb}]",
        "test rax, rax",
        "jz 4f",
        "cmp qword ptr [rbx + {size}], 0",
        "je 4f",
        "lea rcx, [rbx + {local}]",
        "cmp rax, rcx",
        "je 4f",
        "mov [rsp + 200], rax",
        "mov rdi, rsp",
        "call {setjmp}@PLT",
        "test eax, eax",
        "jnz 4f",
        "mov [rbx + {jb}], rsp",
        "mov qword ptr [rbx + {size}], 0",
        "mov rax, [rip + {jump}@GOTPCREL]",
        "mov [rbx + {callback}], rax",
        "mov rdi, rbx",
        "mov rsi, [rsp + 200]",
        "call {free_png}@PLT",
        "4:",
        "mov qword ptr [rbx + {size}], 0",
        "mov qword ptr [rbx + {jb}], 0",
        "mov qword ptr [rbx + {callback}], 0",
        "add rsp, 208",
        "pop rbx",
        "5:",
        "ret",
        jb = const offset_of!(png_struct, jmp_buf_ptr),
        size = const offset_of!(png_struct, jmp_buf_size),
        local = const offset_of!(png_struct, jmp_buf_local),
        callback = const offset_of!(png_struct, longjmp_fn),
        setjmp = sym _setjmp,
        jump = sym longjmp,
        free_png = sym png_free,
    );
}

#[no_mangle]
pub unsafe extern "C" fn png_longjmp(png: *const png_struct, value: c_int) -> ! {
    if !png.is_null() {
        if let Some(callback) = (*png).longjmp_fn {
            let jump_buffer = (*png).jmp_buf_ptr;
            if !jump_buffer.is_null() {
                callback(jump_buffer, value);
            }
        }
    }
    abort()
}

#[no_mangle]
pub unsafe extern "C" fn png_set_error_fn(
    png: *mut png_struct,
    error_ptr: *mut c_void,
    error_fn: png_error_ptr,
    warning_fn: png_error_ptr,
) {
    if !png.is_null() {
        (*png).error_ptr = error_ptr;
        (*png).error_fn = error_fn;
        (*png).warning_fn = warning_fn;
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_get_error_ptr(png: *const png_struct) -> *mut c_void {
    if png.is_null() {
        null_mut()
    } else {
        (*png).error_ptr
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_safe_error(png: *mut png_struct, message: *const c_char) -> ! {
    let image = (*png).error_ptr.cast::<png_image>();
    if !image.is_null() {
        let buffer = ptr::addr_of_mut!((*image).message).cast::<c_char>();
        png_safecat(buffer, 64, 0, message);
        (*image).warning_or_error |= 2;
        let control = (*image).opaque;
        if !control.is_null() {
            let jump_buffer = (*control).error_buf;
            if !jump_buffer.is_null() {
                longjmp(jump_buffer.cast(), 1);
            }
        }
        let pos = png_safecat(buffer, 64, 0, c"bad longjmp: ".as_ptr());
        png_safecat(buffer, 64, pos, message);
    }
    abort()
}

#[no_mangle]
pub unsafe extern "C" fn png_safe_warning(png: *mut png_struct, message: *const c_char) {
    let image = (*png).error_ptr.cast::<png_image>();
    if (*image).warning_or_error == 0 {
        png_safecat(ptr::addr_of_mut!((*image).message).cast(), 64, 0, message);
        (*image).warning_or_error |= 1;
    }
}

#[unsafe(naked)]
#[no_mangle]
pub unsafe extern "C" fn png_safe_execute(
    _image: *mut png_image,
    _function: unsafe extern "C" fn(*mut c_void) -> c_int,
    _arg: *mut c_void,
) -> c_int {
    naked_asm!(
        "push rbx",
        "push r12",
        "sub rsp, 216",
        "mov rbx, rdi",
        "mov [rsp + 200], rsi",
        "mov [rsp + 208], rdx",
        "mov rax, [rbx + {opaque}]",
        "mov r12, [rax + {error_buf}]",
        "mov rdi, rsp",
        "call {setjmp}@PLT",
        "test eax, eax",
        "jnz 3f",
        "mov rax, [rbx + {opaque}]",
        "mov [rax + {error_buf}], rsp",
        "mov rdi, [rsp + 208]",
        "call qword ptr [rsp + 200]",
        "mov rcx, [rbx + {opaque}]",
        "mov [rcx + {error_buf}], r12",
        "test eax, eax",
        "jz 3f",
        "mov eax, 1",
        "jmp 5f",
        "3:",
        "mov rax, [rbx + {opaque}]",
        "mov [rax + {error_buf}], r12",
        "test r12, r12",
        "jnz 4f",
        "mov rdi, rbx",
        "call {image_free}@PLT",
        "4:",
        "xor eax, eax",
        "5:",
        "add rsp, 216",
        "pop r12",
        "pop rbx",
        "ret",
        opaque = const offset_of!(png_image, opaque),
        error_buf = const offset_of!(png_control, error_buf),
        setjmp = sym _setjmp,
        image_free = sym png_image_free,
    );
}

#[no_mangle]
pub unsafe extern "C" fn png_destroy_png_struct(png: *mut png_struct) {
    if !png.is_null() {
        let mut dummy = MaybeUninit::<png_struct>::uninit();
        let copy = dummy.as_mut_ptr();
        ptr::copy_nonoverlapping(png, copy, 1);
        ptr::write_bytes(png.cast::<u8>(), 0, size_of::<png_struct>());
        png_free(copy, png.cast());
        png_free_jmpbuf(copy);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_calloc(png: *const png_struct, size: usize) -> *mut c_void {
    let result = png_malloc(png, size);
    if !result.is_null() {
        ptr::write_bytes(result.cast::<u8>(), 0, size);
    }
    result
}

#[no_mangle]
pub unsafe extern "C" fn png_malloc_base(png: *const png_struct, size: usize) -> *mut c_void {
    if !png.is_null() {
        if let Some(callback) = (*png).malloc_fn {
            return callback(png.cast_mut(), size);
        }
    }
    malloc(size)
}

unsafe fn malloc_array_checked(
    png: *const png_struct,
    count: c_int,
    element_size: usize,
) -> *mut c_void {
    match (count as usize).checked_mul(element_size) {
        Some(size) => png_malloc_base(png, size),
        None => null_mut(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_malloc_array(
    png: *const png_struct,
    count: c_int,
    element_size: usize,
) -> *mut c_void {
    if count <= 0 || element_size == 0 {
        png_error(png, c"internal error: array alloc".as_ptr());
    }
    malloc_array_checked(png, count, element_size)
}

#[no_mangle]
pub unsafe extern "C" fn png_realloc_array(
    png: *const png_struct,
    old_array: *const c_void,
    old_count: c_int,
    add_count: c_int,
    element_size: usize,
) -> *mut c_void {
    if add_count <= 0 || element_size == 0 || old_count < 0
        || (old_array.is_null() && old_count > 0)
    {
        png_error(png, c"internal error: array realloc".as_ptr());
    }
    let Some(count) = old_count.checked_add(add_count) else {
        return null_mut();
    };
    let new_array = malloc_array_checked(png, count, element_size).cast::<u8>();
    if !new_array.is_null() {
        let old_size = old_count as usize * element_size;
        if old_count > 0 {
            ptr::copy_nonoverlapping(old_array.cast::<u8>(), new_array, old_size);
        }
        ptr::write_bytes(new_array.add(old_size), 0, add_count as usize * element_size);
    }
    new_array.cast()
}

#[no_mangle]
pub unsafe extern "C" fn png_malloc(png: *const png_struct, size: usize) -> *mut c_void {
    if png.is_null() {
        return null_mut();
    }
    let result = png_malloc_base(png, size);
    if result.is_null() {
        png_error(png, c"Out of memory".as_ptr());
    }
    result
}

#[no_mangle]
pub unsafe extern "C" fn png_malloc_default(
    png: *const png_struct,
    size: usize,
) -> *mut c_void {
    if png.is_null() {
        return null_mut();
    }
    let result = png_malloc_base(null(), size);
    if result.is_null() {
        png_error(png, c"Out of Memory".as_ptr());
    }
    result
}

#[no_mangle]
pub unsafe extern "C" fn png_malloc_warn(png: *const png_struct, size: usize) -> *mut c_void {
    if png.is_null() {
        return null_mut();
    }
    let result = png_malloc_base(png, size);
    if result.is_null() {
        png_warning(png, c"Out of memory".as_ptr());
    }
    result
}

#[no_mangle]
pub unsafe extern "C" fn png_free(png: *const png_struct, data: *mut c_void) {
    if !png.is_null() && !data.is_null() {
        if let Some(callback) = (*png).free_fn {
            callback(png.cast_mut(), data);
        } else {
            png_free_default(png, data);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_free_default(png: *const png_struct, data: *mut c_void) {
    if !png.is_null() && !data.is_null() {
        free(data);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_mem_fn(
    png: *mut png_struct,
    mem_ptr: *mut c_void,
    malloc_fn: png_malloc_ptr,
    free_fn: png_free_ptr,
) {
    if !png.is_null() {
        (*png).mem_ptr = mem_ptr;
        (*png).malloc_fn = malloc_fn;
        (*png).free_fn = free_fn;
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_get_mem_ptr(png: *const png_struct) -> *mut c_void {
    if png.is_null() {
        null_mut()
    } else {
        (*png).mem_ptr
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_read_data(png: *mut png_struct, data: *mut u8, length: usize) {
    if let Some(callback) = (*png).read_data_fn {
        callback(png, data, length);
    } else {
        png_error(png, c"Call to NULL read function".as_ptr());
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_default_read_data(
    png: *mut png_struct,
    data: *mut u8,
    length: usize,
) {
    if !png.is_null() && fread(data.cast(), 1, length, (*png).io_ptr) != length {
        png_error(png, c"Read Error".as_ptr());
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_read_fn(
    png: *mut png_struct,
    io_ptr: *mut c_void,
    read_data_fn: png_rw_ptr,
) {
    if png.is_null() {
        return;
    }
    (*png).io_ptr = io_ptr;
    (*png).read_data_fn = Some(read_data_fn.unwrap_or(png_default_read_data));
    if (*png).write_data_fn.is_some() {
        (*png).write_data_fn = None;
        png_warning(png, IO_CONFLICT.as_ptr());
    }
    (*png).output_flush_fn = None;
}

#[no_mangle]
pub unsafe extern "C" fn png_write_data(
    png: *mut png_struct,
    data: *const u8,
    length: usize,
) {
    if let Some(callback) = (*png).write_data_fn {
        callback(png, data.cast_mut(), length);
    } else {
        png_error(png, c"Call to NULL write function".as_ptr());
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_default_write_data(
    png: *mut png_struct,
    data: *mut u8,
    length: usize,
) {
    if !png.is_null() && fwrite(data.cast(), 1, length, (*png).io_ptr) != length {
        png_error(png, c"Write Error".as_ptr());
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_flush(png: *mut png_struct) {
    if let Some(callback) = (*png).output_flush_fn {
        callback(png);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_default_flush(png: *mut png_struct) {
    if !png.is_null() {
        fflush((*png).io_ptr);
    }
}

#[no_mangle]
pub unsafe extern "C" fn png_set_write_fn(
    png: *mut png_struct,
    io_ptr: *mut c_void,
    write_data_fn: png_rw_ptr,
    output_flush_fn: png_flush_ptr,
) {
    if png.is_null() {
        return;
    }
    (*png).io_ptr = io_ptr;
    (*png).write_data_fn = Some(write_data_fn.unwrap_or(png_default_write_data));
    (*png).output_flush_fn = Some(output_flush_fn.unwrap_or(png_default_flush));
    if (*png).read_data_fn.is_some() {
        (*png).read_data_fn = None;
        png_warning(png, IO_CONFLICT.as_ptr());
    }
}
