pub fn xxh32_avalanche(state: u32) -> u32 {
    let mut hash = state;
    hash ^= hash >> 15;
    hash = hash.wrapping_mul(0x85EB_CA77);
    hash ^= hash >> 13;
    hash = hash.wrapping_mul(0xC2B2_AE3D);
    hash ^ (hash >> 16)
}
