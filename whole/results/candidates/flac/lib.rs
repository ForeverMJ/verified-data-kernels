#![crate_type = "cdylib"]

use std::ffi::c_int;

const FLAC_MAX_SAMPLE_RATE: u32 = 1_048_575;

#[no_mangle]
pub extern "C" fn FLAC__format_sample_rate_is_valid(sample_rate: u32) -> c_int {
    c_int::from(sample_rate <= FLAC_MAX_SAMPLE_RATE)
}

#[no_mangle]
pub extern "C" fn FLAC__format_sample_rate_is_subset(sample_rate: u32) -> c_int {
    const THRESHOLD: u32 = 1 << 16;

    c_int::from(
        FLAC__format_sample_rate_is_valid(sample_rate) != 0
            && sample_rate < THRESHOLD * 10
            && (sample_rate < THRESHOLD || sample_rate % 10 == 0),
    )
}

#[no_mangle]
pub extern "C" fn FLAC__format_blocksize_is_subset(blocksize: u32, sample_rate: u32) -> c_int {
    c_int::from(blocksize <= 16_384 && (sample_rate > 48_000 || blocksize <= 4_608))
}
