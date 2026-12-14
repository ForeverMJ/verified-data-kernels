#![crate_type = "cdylib"]

#[inline]
fn decode_alaw(byte: u8) -> i16 {
    let code = byte ^ 0x55;
    let segment = (code >> 4) & 7;
    let mantissa = i32::from(code & 15) << 4;
    let magnitude = if segment == 0 {
        mantissa + 8
    } else {
        (mantissa + 0x108) << (segment - 1)
    };

    if code & 0x80 == 0 {
        -magnitude as i16
    } else {
        magnitude as i16
    }
}

#[inline]
fn decode_mulaw(byte: u8) -> i16 {
    let code = !byte;
    let segment = (code >> 4) & 7;
    let biased = ((i32::from(code & 15) << 3) + 0x84) << segment;
    let magnitude = biased - 0x84;

    if code & 0x80 == 0 {
        magnitude as i16
    } else {
        -magnitude as i16
    }
}

#[inline]
unsafe fn convert<T>(
    out: *mut T,
    input: *const u8,
    sample_count: usize,
    mut decode: impl FnMut(u8) -> T,
) {
    for i in 0..sample_count {
        // Read each input byte before writing the corresponding output sample.
        let byte = unsafe { input.add(i).read() };
        unsafe { out.add(i).write(decode(byte)) };
    }
}

/// # Safety
/// For nonzero `sample_count`, `input` must be readable for that many bytes
/// and `out` must be aligned and writable for that many `i16` samples.
#[no_mangle]
pub unsafe extern "C" fn drwav_alaw_to_s16(
    out: *mut i16,
    input: *const u8,
    sample_count: usize,
) {
    unsafe { convert(out, input, sample_count, decode_alaw) };
}

/// # Safety
/// For nonzero `sample_count`, `input` must be readable for that many bytes
/// and `out` must be aligned and writable for that many `i16` samples.
#[no_mangle]
pub unsafe extern "C" fn drwav_mulaw_to_s16(
    out: *mut i16,
    input: *const u8,
    sample_count: usize,
) {
    unsafe { convert(out, input, sample_count, decode_mulaw) };
}

/// # Safety
/// If neither pointer is null and `sample_count` is nonzero, `input` must be
/// readable for that many bytes and `out` aligned and writable for that many
/// `f32` samples.
#[no_mangle]
pub unsafe extern "C" fn drwav_alaw_to_f32(
    out: *mut f32,
    input: *const u8,
    sample_count: usize,
) {
    if out.is_null() || input.is_null() {
        return;
    }

    unsafe {
        convert(out, input, sample_count, |byte| {
            f32::from(decode_alaw(byte)) / 32768.0_f32
        })
    };
}

/// # Safety
/// If neither pointer is null and `sample_count` is nonzero, `input` must be
/// readable for that many bytes and `out` aligned and writable for that many
/// `f32` samples.
#[no_mangle]
pub unsafe extern "C" fn drwav_mulaw_to_f32(
    out: *mut f32,
    input: *const u8,
    sample_count: usize,
) {
    if out.is_null() || input.is_null() {
        return;
    }

    unsafe {
        convert(out, input, sample_count, |byte| {
            f32::from(decode_mulaw(byte)) / 32768.0_f32
        })
    };
}

/// # Safety
/// If neither pointer is null and `sample_count` is nonzero, `input` must be
/// readable for that many bytes and `out` aligned and writable for that many
/// `i32` samples.
#[no_mangle]
pub unsafe extern "C" fn drwav_alaw_to_s32(
    out: *mut i32,
    input: *const u8,
    sample_count: usize,
) {
    if out.is_null() || input.is_null() {
        return;
    }

    unsafe {
        convert(out, input, sample_count, |byte| {
            i32::from(decode_alaw(byte)) * 65536
        })
    };
}

/// # Safety
/// If neither pointer is null and `sample_count` is nonzero, `input` must be
/// readable for that many bytes and `out` aligned and writable for that many
/// `i32` samples.
#[no_mangle]
pub unsafe extern "C" fn drwav_mulaw_to_s32(
    out: *mut i32,
    input: *const u8,
    sample_count: usize,
) {
    if out.is_null() || input.is_null() {
        return;
    }

    unsafe {
        convert(out, input, sample_count, |byte| {
            i32::from(decode_mulaw(byte)) * 65536
        })
    };
}
