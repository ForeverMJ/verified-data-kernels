// Compile alongside the exact Boulder-generated source, copied as provider.rs.
#[allow(dead_code)]
mod provider;

fn main() {
    const OUT: usize = 136;
    const KEY: usize = 288;
    let mut bytes = [0u8; KEY];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = (i * 13 + i / 7) as u8;
    }
    let mut expected = [0u8; OUT];
    let mut post_copy = bytes;
    post_copy.copy_within(0..OUT, OUT);
    unsafe {
        let status = provider::XXH3_generateSecret(
            expected.as_mut_ptr().cast(), OUT, post_copy.as_ptr().cast(), KEY,
        );
        assert_eq!(status, 0);
    }
    // Derive both raw addresses from a single allocation. Their first OUT
    // bytes are disjoint. The final hash consumes the whole KEY-byte seed.
    let base = bytes.as_mut_ptr();
    unsafe {
        let status = provider::XXH3_generateSecret(
            base.add(OUT).cast(), OUT, base.cast(), KEY,
        );
        assert_eq!(status, 0);
    }
    assert_eq!(bytes[OUT..2 * OUT], expected);
    assert_eq!(bytes[..OUT], post_copy[..OUT]);
    assert_eq!(bytes[2 * OUT..], post_copy[2 * OUT..]);
}
