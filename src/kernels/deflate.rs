pub fn reverse_deflate_code(code: u16, len: u8) -> Option<u16> {
    if len == 0 || len > 15 {
        return None;
    }

    let mut code = code;
    let mut reversed = 0u16;
    for _ in 0..len {
        reversed = (reversed << 1) | (code & 1);
        code >>= 1;
    }
    Some(reversed)
}
