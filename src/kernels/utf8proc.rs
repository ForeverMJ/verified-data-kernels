pub fn encode_codepoint(code: i32) -> ([u8; 4], u8) {
    let mut bytes = [0u8; 4];
    let len = if code < 0 {
        0
    } else if code < 0x80 {
        bytes[0] = code as u8;
        1
    } else if code < 0x800 {
        bytes[0] = (0xC0 | (code >> 6)) as u8;
        bytes[1] = (0x80 | (code & 0x3F)) as u8;
        2
    } else if code < 0x10000 {
        bytes[0] = (0xE0 | (code >> 12)) as u8;
        bytes[1] = (0x80 | ((code >> 6) & 0x3F)) as u8;
        bytes[2] = (0x80 | (code & 0x3F)) as u8;
        3
    } else if code < 0x110000 {
        bytes[0] = (0xF0 | (code >> 18)) as u8;
        bytes[1] = (0x80 | ((code >> 12) & 0x3F)) as u8;
        bytes[2] = (0x80 | ((code >> 6) & 0x3F)) as u8;
        bytes[3] = (0x80 | (code & 0x3F)) as u8;
        4
    } else {
        0
    };
    (bytes, len)
}
