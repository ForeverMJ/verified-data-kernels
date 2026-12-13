pub fn alaw_to_pcm16(sample: u8) -> i16 {
    let decoded = sample ^ 0xD5;
    let segment = (decoded >> 4) & 0x07;
    let mantissa = ((decoded & 0x0F) as i16) << 4;

    let magnitude = match segment {
        0 => mantissa + 8,
        1 => mantissa + 0x108,
        _ => (mantissa + 0x108) << (segment - 1),
    };

    if decoded & 0x80 != 0 {
        magnitude
    } else {
        -magnitude
    }
}
