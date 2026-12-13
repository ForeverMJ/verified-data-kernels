//! Warm-cache single-thread scalar throughput, including input generation and a checksum.
use std::hint::black_box;
use std::time::Instant;
use verified_data_kernels::{audio, codec, image, tensor, text};

fn measure(name: &str, call: impl Fn(u32) -> u64) {
    let mut x = 71u32;
    let mut checksum = 0u64;
    let count = 4_000_000;
    let start = Instant::now();
    for _ in 0..count {
        x = x.wrapping_mul(1664525).wrapping_add(1013904223);
        checksum = checksum.wrapping_add(black_box(call(black_box(x))));
    }
    let ns = start.elapsed().as_secs_f64() * 1e9 / count as f64;
    println!("{name} {ns:.3} ns/call ({checksum:016x})");
}
fn main() {
    measure("lz4", |x| codec::lz4_compress_bound(x as i32) as u64);
    measure("xxhash", |x| codec::xxh32_avalanche(x) as u64);
    measure("deflate", |x| {
        codec::reverse_deflate_code(x as u16, ((x >> 16) % 15 + 1) as u8).unwrap() as u64
    });
    measure("utf8proc", |x| {
        let (b, n) = text::encode_codepoint((x % 0x110000) as i32);
        (u64::from(n) << 32) | u64::from(u32::from_le_bytes(b))
    });
    measure("alaw", |x| audio::alaw_to_pcm16(x as u8) as u16 as u64);
    measure("flac", |x| {
        audio::flac_crc8_update((x >> 8) as u8, x as u8) as u64
    });
    measure("stb", |x| {
        image::rgb8_luma(x as u8, (x >> 8) as u8, (x >> 16) as u8) as u64
    });
    measure("png", |x| {
        image::composite_channel(x as u8, (x >> 8) as u8, (x >> 16) as u8) as u64
    });
    measure("fp16", |x| tensor::fp16_to_fp32_bits(x as u16) as u64);
    measure("zstd", |x| {
        codec::zstd_skippable_magic(x.to_le_bytes()) as u64
    });
}
