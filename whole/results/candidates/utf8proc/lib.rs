#![crate_type = "cdylib"]

const UTF8PROC_ERROR_INVALIDUTF8: isize = -3;

#[inline]
fn utf_cont(byte: i32) -> bool {
    byte & 0xc0 == 0x80
}

/// Decodes one UTF-8 code point, returning the bytes consumed or an error.
/// A negative `strlen` permits reading up to four bytes.
///
/// # Safety
/// `dst` must be aligned and writable for one `i32`. If `strlen` is nonzero,
/// `str` must be readable for each byte the decoder examines.
#[no_mangle]
pub unsafe extern "C" fn utf8proc_iterate(
    str: *const u8,
    strlen: isize,
    dst: *mut i32,
) -> isize {
    unsafe {
        dst.write(-1);
        if strlen == 0 {
            return 0;
        }

        let len = if strlen < 0 { 4 } else { strlen };
        let lead = i32::from(str.read());
        if lead < 0x80 {
            dst.write(lead);
            return 1;
        }
        if !(0xc2..=0xf4).contains(&lead) {
            return UTF8PROC_ERROR_INVALIDUTF8;
        }

        let width = if lead < 0xe0 {
            2
        } else if lead < 0xf0 {
            3
        } else {
            4
        };
        if len < width {
            return UTF8PROC_ERROR_INVALIDUTF8;
        }

        let b1 = i32::from(str.add(1).read());
        if !utf_cont(b1) {
            return UTF8PROC_ERROR_INVALIDUTF8;
        }
        if width == 2 {
            dst.write(((lead & 0x1f) << 6) | (b1 & 0x3f));
            return 2;
        }

        let b2 = i32::from(str.add(2).read());
        if !utf_cont(b2) {
            return UTF8PROC_ERROR_INVALIDUTF8;
        }
        if width == 3 {
            if lead == 0xed && b1 > 0x9f {
                return UTF8PROC_ERROR_INVALIDUTF8;
            }
            let uc = ((lead & 0x0f) << 12) | ((b1 & 0x3f) << 6) | (b2 & 0x3f);
            if uc < 0x800 {
                return UTF8PROC_ERROR_INVALIDUTF8;
            }
            dst.write(uc);
            return 3;
        }

        let b3 = i32::from(str.add(3).read());
        if !utf_cont(b3) || (lead == 0xf0 && b1 < 0x90) || (lead == 0xf4 && b1 > 0x8f) {
            return UTF8PROC_ERROR_INVALIDUTF8;
        }
        dst.write(((lead & 7) << 18) | ((b1 & 0x3f) << 12) | ((b2 & 0x3f) << 6) | (b3 & 0x3f));
        4
    }
}

#[no_mangle]
pub extern "C" fn utf8proc_codepoint_valid(uc: i32) -> bool {
    let uc = uc as u32;
    uc.wrapping_sub(0xd800) > 0x07ff && uc < 0x110000
}

/// Encodes one code point, including surrogate values for upstream compatibility.
///
/// # Safety
/// For `uc` in `0..0x110000`, `dst` must be writable for the number of bytes
/// required by the encoding. Otherwise, `dst` is not accessed.
#[no_mangle]
pub unsafe extern "C" fn utf8proc_encode_char(uc: i32, dst: *mut u8) -> isize {
    #[inline]
    fn continuation(bits: i32) -> u8 {
        0x80 | (bits & 0x3f) as u8
    }

    if !(0..0x110000).contains(&uc) {
        return 0;
    }

    unsafe {
        if uc < 0x80 {
            dst.write(uc as u8);
            1
        } else if uc < 0x800 {
            dst.write(0xc0 | (uc >> 6) as u8);
            dst.add(1).write(continuation(uc));
            2
        } else if uc < 0x10000 {
            dst.write(0xe0 | (uc >> 12) as u8);
            dst.add(1).write(continuation(uc >> 6));
            dst.add(2).write(continuation(uc));
            3
        } else {
            dst.write(0xf0 | (uc >> 18) as u8);
            dst.add(1).write(continuation(uc >> 12));
            dst.add(2).write(continuation(uc >> 6));
            dst.add(3).write(continuation(uc));
            4
        }
    }
}
