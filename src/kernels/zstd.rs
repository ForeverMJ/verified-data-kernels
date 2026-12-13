pub fn zstd_skippable_magic(header: [u8; 4]) -> bool {
    (u32::from_le_bytes(header) & 0xFFFF_FFF0) == 0x184D_2A50
}
