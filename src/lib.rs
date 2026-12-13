#![forbid(unsafe_code)]
//! Safe Rust data-processing primitives from pinned C upstreams.
pub mod audio {
    include!("kernels/alaw.rs");
    include!("kernels/flac.rs");
}
pub mod codec {
    include!("kernels/lz4.rs");
    include!("kernels/xxhash.rs");
    include!("kernels/deflate.rs");
    include!("kernels/zstd.rs");
}
pub mod image {
    include!("kernels/stb.rs");
    include!("kernels/png.rs");
}
pub mod tensor {
    include!("kernels/fp16.rs");
}
pub mod text {
    include!("kernels/utf8proc.rs");
}
