pub fn lz4_compress_bound(size: i32) -> i32 {
    if size < 0 || size > 0x7E00_0000 {
        0
    } else {
        size + size / 255 + 16
    }
}
