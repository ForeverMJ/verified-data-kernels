pub fn flac_crc8_update(state: u8, byte: u8) -> u8 {
    let mut crc = state ^ byte;
    let mut bits = 8;
    while bits != 0 {
        let high_bit = crc & 0x80;
        crc <<= 1;
        if high_bit != 0 {
            crc ^= 0x07;
        }
        bits -= 1;
    }
    crc
}
