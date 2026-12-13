pub fn composite_channel(fg: u8, alpha: u8, bg: u8) -> u8 {
    let alpha = alpha as u16;
    let temp = fg as u16 * alpha + bg as u16 * (255 - alpha) + 128;
    ((temp + (temp >> 8)) >> 8) as u8
}
