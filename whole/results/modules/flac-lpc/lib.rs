#![crate_type = "cdylib"]
#![allow(non_snake_case)]

use std::f64::consts::{LN_2, PI};
use std::os::raw::c_long;

extern "C" {
    fn frexp(value: f64, exponent: *mut i32) -> f64;
    fn lround(value: f64) -> c_long;
}

const MAX_ORDER: usize = 32;
const QLP_SHIFT_MIN: i32 = -16;
const QLP_SHIFT_MAX: i32 = 15;

macro_rules! lpc_window {
    ($full:ident, $partial:ident, $sample:ty) => {
        #[no_mangle]
        pub unsafe extern "C" fn $full(
            input: *const $sample,
            window: *const f32,
            out: *mut f32,
            data_len: u32,
        ) {
            for i in 0..data_len as usize {
                *out.add(i) = (*input.add(i) as f32) * *window.add(i);
            }
        }

        #[no_mangle]
        pub unsafe extern "C" fn $partial(
            input: *const $sample,
            window: *const f32,
            out: *mut f32,
            data_len: u32,
            part_size: u32,
            data_shift: u32,
        ) {
            let end = part_size.wrapping_add(data_shift);
            if end < data_len {
                for i in 0..part_size {
                    *out.add(i as usize) =
                        (*input.add(data_shift.wrapping_add(i) as usize) as f32)
                            * *window.add(i as usize);
                }
                let mut i = part_size.min(data_len - end);
                for j in data_len.wrapping_sub(part_size)..data_len {
                    *out.add(i as usize) =
                        (*input.add(data_shift.wrapping_add(i) as usize) as f32)
                            * *window.add(j as usize);
                    i = i.wrapping_add(1);
                }
                if i < data_len {
                    *out.add(i as usize) = 0.0;
                }
            }
        }
    };
}

lpc_window!(FLAC__lpc_window_data, FLAC__lpc_window_data_partial, i32);
lpc_window!(
    FLAC__lpc_window_data_wide,
    FLAC__lpc_window_data_partial_wide,
    i64
);

#[no_mangle]
pub unsafe extern "C" fn FLAC__lpc_compute_autocorrelation(
    data: *const f32,
    data_len: u32,
    lag: u32,
    autoc: *mut f64,
) {
    let n = data_len as usize;
    let k = lag as usize;
    if k == 0 {
        return;
    }

    #[cfg(target_arch = "x86_64")]
    if n >= 32 && k <= 16 {
        if std::is_x86_feature_detected!("avx") && std::is_x86_feature_detected!("fma") {
            match k {
                1..=8 => x86::autoc_fma::<2>(data, n, k, autoc),
                9..=12 => x86::autoc_fma::<3>(data, n, k, autoc),
                _ => x86::autoc_fma::<4>(data, n, k, autoc),
            }
            return;
        }
        if k <= 14 && std::is_x86_feature_detected!("sse2") {
            match k {
                1..=8 => x86::autoc_sse2::<4>(data, n, k, autoc),
                9..=10 => x86::autoc_sse2::<5>(data, n, k, autoc),
                _ => x86::autoc_sse2::<7>(data, n, k, autoc),
            }
            return;
        }
    }

    for j in 0..k {
        *autoc.add(j) = 0.0;
    }
    for i in 0..n {
        let x = *data.add(i) as f64;
        for j in 0..k.min(n - i) {
            *autoc.add(j) += x * *data.add(i + j) as f64;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__lpc_compute_lp_coefficients(
    autoc: *const f64,
    max_order: *mut u32,
    lp_coeff: *mut [f32; MAX_ORDER],
    error: *mut f64,
) {
    let mut lpc = [0.0_f64; MAX_ORDER];
    let mut err = *autoc;

    for i in 0..*max_order as usize {
        let next_autoc = *autoc.add(i + 1);
        let mut r = if i < 2 {
            -next_autoc
        } else {
            // Match the pinned build's two-lane reduction before subtracting autoc[i + 1].
            #[cfg(target_arch = "x86_64")]
            let paired = x86::lp_paired_sum(autoc, lpc.as_ptr(), i);
            #[cfg(not(target_arch = "x86_64"))]
            let paired = {
                let mut even = -(lpc[0] * *autoc.add(i));
                let mut odd = -(lpc[1] * *autoc.add(i - 1));
                for j in (2..(i & !1)).step_by(2) {
                    even -= lpc[j] * *autoc.add(i - j);
                    odd -= lpc[j + 1] * *autoc.add(i - j - 1);
                }
                odd + even
            };
            paired - next_autoc
        };
        if i & 1 != 0 {
            r -= lpc[i - 1] * *autoc.add(1);
        }
        r /= err;
        lpc[i] = r;
        for j in 0..i / 2 {
            let k = i - 1 - j;
            let tmp = lpc[j];
            lpc[j] = r * lpc[k] + tmp;
            lpc[k] = tmp * r + lpc[k];
        }
        if i & 1 != 0 {
            let j = i / 2;
            lpc[j] = (r + 1.0) * lpc[j];
        }
        err *= 1.0 - r * r;
        let row = lp_coeff.add(i).cast::<f32>();
        for j in 0..=i {
            *row.add(j) = -(lpc[j] as f32);
        }
        *error.add(i) = err;
        if err == 0.0 {
            *max_order = i as u32 + 1;
            return;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__lpc_quantize_coefficients(
    lp_coeff: *const f32,
    order: u32,
    precision: u32,
    qlp_coeff: *mut i32,
    shift: *mut i32,
) -> i32 {
    let precision = precision.wrapping_sub(1);
    let bound = 1_i32.wrapping_shl(precision);
    let qmin = bound.wrapping_neg();
    let qmax = bound.wrapping_sub(1);
    let mut cmax = 0.0_f64;

    for i in 0..order as usize {
        let value = (*lp_coeff.add(i) as f64).abs();
        if value > cmax {
            cmax = value;
        }
    }
    if cmax <= 0.0 {
        return 2;
    }

    let mut exponent = 0;
    frexp(cmax, &mut exponent);
    let s = (precision as i32).wrapping_sub(exponent).min(QLP_SHIFT_MAX);
    *shift = s;
    if s < QLP_SHIFT_MIN {
        return 1;
    }

    let scale = (1_i32 << s.unsigned_abs()) as f32;
    let mut error = 0.0_f64;
    for i in 0..order as usize {
        let c = *lp_coeff.add(i);
        error += (if s >= 0 { c * scale } else { c / scale }) as f64;
        let q = lround(error) as i32;
        let q = if q > qmax {
            qmax
        } else if q < qmin {
            qmin
        } else {
            q
        };
        error -= q as f64;
        *qlp_coeff.add(i) = q;
    }
    if s < 0 {
        *shift = 0;
    }
    0
}

#[inline]
fn switch_order(order: u32) -> usize {
    if order <= MAX_ORDER as u32 {
        order as usize
    } else {
        0
    }
}

#[inline]
fn unrolled_order(order: u32) -> usize {
    if order == 0 { 1 } else { switch_order(order) }
}

#[inline]
fn sample_count(data_len: u32) -> usize {
    (data_len as i32).max(0) as usize
}

#[inline]
unsafe fn predict32(data: *const i32, coeff: *const i32, order: usize, shift: u32) -> i32 {
    let mut sum = 0_i32;
    for j in (0..order).rev() {
        sum = sum.wrapping_add((*coeff.add(j)).wrapping_mul(*data.sub(j + 1)));
    }
    sum.wrapping_shr(shift)
}

#[inline]
unsafe fn predict64<T: Copy + Into<i64>>(
    data: *const T,
    coeff: *const i32,
    order: usize,
    shift: u32,
) -> i64 {
    let mut sum = 0_i64;
    for j in (0..order).rev() {
        sum = sum.wrapping_add((*coeff.add(j) as i64).wrapping_mul((*data.sub(j + 1)).into()));
    }
    sum.wrapping_shr(shift)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__lpc_compute_residual_from_qlp_coefficients(
    data: *const i32,
    data_len: u32,
    qlp_coeff: *const i32,
    order: u32,
    lp_quantization: i32,
    residual: *mut i32,
) {
    let n = sample_count(data_len);
    let k = unrolled_order(order);
    let s = lp_quantization as u32 & 31;
    #[cfg(target_arch = "x86_64")]
    let start = x86::residual32(data, n, qlp_coeff, k, s, residual);
    #[cfg(not(target_arch = "x86_64"))]
    let start = 0;

    for i in start..n {
        let x = data.add(i);
        *residual.add(i) = (*x).wrapping_sub(predict32(x, qlp_coeff, k, s));
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__lpc_compute_residual_from_qlp_coefficients_wide(
    data: *const i32,
    data_len: u32,
    qlp_coeff: *const i32,
    order: u32,
    lp_quantization: i32,
    residual: *mut i32,
) {
    let n = sample_count(data_len);
    let k = unrolled_order(order);
    let s = lp_quantization as u32 & 63;
    #[cfg(target_arch = "x86_64")]
    let start = x86::residual64(data, n, qlp_coeff, k, s, residual);
    #[cfg(not(target_arch = "x86_64"))]
    let start = 0;

    for i in start..n {
        let x = data.add(i);
        *residual.add(i) = (*x).wrapping_sub(predict64(x, qlp_coeff, k, s) as i32);
    }
}

unsafe fn residual_checked<T: Copy + Into<i64>>(
    data: *const T,
    data_len: u32,
    coeff: *const i32,
    order: u32,
    shift: i32,
    residual: *mut i32,
) -> i32 {
    let k = switch_order(order);
    for i in 0..sample_count(data_len) {
        let x = data.add(i);
        let value = (*x).into().wrapping_sub(predict64(x, coeff, k, shift as u32));
        if value <= i32::MIN as i64 || value > i32::MAX as i64 {
            return 0;
        }
        *residual.add(i) = value as i32;
    }
    1
}

macro_rules! checked_residual {
    ($name:ident, $sample:ty) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(
            data: *const $sample,
            data_len: u32,
            qlp_coeff: *const i32,
            order: u32,
            lp_quantization: i32,
            residual: *mut i32,
        ) -> i32 {
            residual_checked(data, data_len, qlp_coeff, order, lp_quantization, residual)
        }
    };
}

checked_residual!(FLAC__lpc_compute_residual_from_qlp_coefficients_limit_residual, i32);
checked_residual!(
    FLAC__lpc_compute_residual_from_qlp_coefficients_limit_residual_33bit,
    i64
);

#[no_mangle]
pub unsafe extern "C" fn FLAC__lpc_restore_signal(
    residual: *const i32,
    data_len: u32,
    qlp_coeff: *const i32,
    order: u32,
    lp_quantization: i32,
    data: *mut i32,
) {
    let k = unrolled_order(order);
    for i in 0..sample_count(data_len) {
        let x = data.add(i);
        let pred = predict32(x, qlp_coeff, k, lp_quantization as u32);
        *x = (*residual.add(i)).wrapping_add(pred);
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__lpc_restore_signal_wide(
    residual: *const i32,
    data_len: u32,
    qlp_coeff: *const i32,
    order: u32,
    lp_quantization: i32,
    data: *mut i32,
) {
    let k = unrolled_order(order);
    for i in 0..sample_count(data_len) {
        let x = data.add(i);
        let pred = predict64(x, qlp_coeff, k, lp_quantization as u32);
        *x = (*residual.add(i)).wrapping_add(pred as i32);
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__lpc_restore_signal_wide_33bit(
    residual: *const i32,
    data_len: u32,
    qlp_coeff: *const i32,
    order: u32,
    lp_quantization: i32,
    data: *mut i64,
) {
    let k = switch_order(order);
    for i in 0..sample_count(data_len) {
        let x = data.add(i);
        let pred = predict64(x, qlp_coeff, k, lp_quantization as u32);
        *x = (*residual.add(i) as i64).wrapping_add(pred);
    }
}

#[inline]
fn max_sample(bps: u32) -> u64 {
    1_u64.wrapping_shl(bps.wrapping_sub(1))
}

#[inline]
fn signed_log2(value: i64) -> u32 {
    match value {
        0 => 0,
        -1 => 2,
        _ => {
            let magnitude = (if value < 0 { !value } else { value }) as u64;
            66 - magnitude.leading_zeros() - 1
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__lpc_max_prediction_value_before_shift(
    subframe_bps: u32,
    qlp_coeff: *const i32,
    order: u32,
) -> u64 {
    let mut total = 0_u32;
    for i in 0..order as usize {
        total = total.wrapping_add((*qlp_coeff.add(i)).unsigned_abs());
    }
    max_sample(subframe_bps).wrapping_mul(total as u64)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__lpc_max_prediction_before_shift_bps(
    subframe_bps: u32,
    qlp_coeff: *const i32,
    order: u32,
) -> u32 {
    let pred = FLAC__lpc_max_prediction_value_before_shift(subframe_bps, qlp_coeff, order);
    signed_log2(pred as i64)
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__lpc_max_residual_bps(
    subframe_bps: u32,
    qlp_coeff: *const i32,
    order: u32,
    lp_quantization: i32,
) -> u32 {
    let pred =
        FLAC__lpc_max_prediction_value_before_shift(subframe_bps, qlp_coeff, order) as i64;
    let shifted = pred
        .wrapping_neg()
        .wrapping_shr(lp_quantization as u32)
        .wrapping_neg() as u64;
    signed_log2(max_sample(subframe_bps).wrapping_add(shifted) as i64)
}

#[no_mangle]
pub extern "C" fn FLAC__lpc_compute_expected_bits_per_residual_sample(
    lpc_error: f64,
    total_samples: u32,
) -> f64 {
    FLAC__lpc_compute_expected_bits_per_residual_sample_with_error_scale(
        lpc_error,
        0.5 / total_samples as f64,
    )
}

#[no_mangle]
pub extern "C" fn FLAC__lpc_compute_expected_bits_per_residual_sample_with_error_scale(
    lpc_error: f64,
    error_scale: f64,
) -> f64 {
    if lpc_error > 0.0 {
        let bits = 0.5 * (error_scale * lpc_error).ln() / LN_2;
        if bits >= 0.0 { bits } else { 0.0 }
    } else if lpc_error < 0.0 {
        1e32
    } else {
        0.0
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__lpc_compute_best_order(
    lpc_error: *const f64,
    max_order: u32,
    total_samples: u32,
    overhead_bits_per_order: u32,
) -> u32 {
    let scale = 0.5 / total_samples as f64;
    let mut best_bits = u32::MAX as f64;
    let mut best_order = 1;
    for i in 0..max_order {
        let order = i + 1;
        let bits = FLAC__lpc_compute_expected_bits_per_residual_sample_with_error_scale(
            *lpc_error.add(i as usize),
            scale,
        ) * total_samples.wrapping_sub(order) as f64
            + order.wrapping_mul(overhead_bits_per_order) as f64;
        if bits < best_bits {
            best_bits = bits;
            best_order = order;
        }
    }
    best_order
}

#[cfg(target_arch = "x86_64")]
mod x86 {
    use std::arch::x86_64::*;

    #[target_feature(enable = "sse2")]
    pub(super) unsafe fn lp_paired_sum(autoc: *const f64, lpc: *const f64, i: usize) -> f64 {
        let a = _mm_loadu_pd(autoc.add(i - 1));
        let products = _mm_mul_pd(_mm_shuffle_pd::<1>(a, a), _mm_loadu_pd(lpc));
        let mut sum = _mm_xor_pd(products, _mm_set1_pd(-0.0));
        for j in (2..(i & !1)).step_by(2) {
            let a = _mm_loadu_pd(autoc.add(i - j - 1));
            let products = _mm_mul_pd(_mm_shuffle_pd::<1>(a, a), _mm_loadu_pd(lpc.add(j)));
            sum = _mm_sub_pd(sum, products);
        }
        _mm_cvtsd_f64(_mm_add_sd(_mm_unpackhi_pd(sum, sum), sum))
    }

    // Lanes accumulate independent lags in increasing sample order.
    #[target_feature(enable = "sse2")]
    pub(super) unsafe fn autoc_sse2<const GROUPS: usize>(
        data: *const f32,
        n: usize,
        lag: usize,
        out: *mut f64,
    ) {
        let pairs = lag / 2;
        let mut sums = [_mm_setzero_pd(); GROUPS];
        let mut unpaired = 0.0_f64;

        for i in 0..n {
            let x = *data.add(i) as f64;
            let vx = _mm_set1_pd(x);
            let active = lag.min(n - i);
            for g in 0..active / 2 {
                let j = i + 2 * g;
                let y = _mm_set_pd(*data.add(j + 1) as f64, *data.add(j) as f64);
                sums[g] = _mm_add_pd(sums[g], _mm_mul_pd(vx, y));
            }
            if active & 1 != 0 {
                let k = active - 1;
                let product = x * *data.add(i + k) as f64;
                if k / 2 < pairs {
                    sums[k / 2] = _mm_add_sd(sums[k / 2], _mm_set_sd(product));
                } else {
                    unpaired += product;
                }
            }
        }
        for g in 0..pairs {
            _mm_storeu_pd(out.add(2 * g), sums[g]);
        }
        if lag & 1 != 0 {
            *out.add(lag - 1) = unpaired;
        }
    }

    #[target_feature(enable = "avx,fma")]
    pub(super) unsafe fn autoc_fma<const GROUPS: usize>(
        data: *const f32,
        n: usize,
        lag: usize,
        out: *mut f64,
    ) {
        let mut sums = [_mm256_setzero_pd(); GROUPS];
        let groups = (lag + 3) / 4;
        let vector_end = n - groups * 4 + 1;

        for i in 0..vector_end {
            let x = _mm256_set1_pd(*data.add(i) as f64);
            for g in 0..groups {
                let y = _mm256_cvtps_pd(_mm_loadu_ps(data.add(i + 4 * g)));
                sums[g] = _mm256_fmadd_pd(x, y, sums[g]);
            }
        }

        for g in 0..groups {
            let left = lag - 4 * g;
            if left >= 4 {
                _mm256_storeu_pd(out.add(4 * g), sums[g]);
            } else {
                let mut lanes = [0.0_f64; 4];
                _mm256_storeu_pd(lanes.as_mut_ptr(), sums[g]);
                for j in 0..left {
                    *out.add(4 * g + j) = lanes[j];
                }
            }
        }
        for i in vector_end..n {
            let x = *data.add(i) as f64;
            for j in 0..lag.min(n - i) {
                let acc = out.add(j);
                *acc = x.mul_add(*data.add(i + j) as f64, *acc);
            }
        }
    }

    pub(super) unsafe fn residual32(
        data: *const i32,
        n: usize,
        coeff: *const i32,
        k: usize,
        shift: u32,
        out: *mut i32,
    ) -> usize {
        if n < 4 || k == 0 {
            return 0;
        }
        let packed = n >= 64 && fits_i16(data, n, coeff, k);
        if n >= 8 && std::is_x86_feature_detected!("avx2") {
            if packed {
                residual_avx2::<true, false>(data, n, coeff, k, shift, out)
            } else {
                residual_avx2::<false, false>(data, n, coeff, k, shift, out)
            }
        } else if packed {
            residual_sse2::<true>(data, n, coeff, k, shift, out)
        } else if std::is_x86_feature_detected!("sse4.1") {
            residual_sse41::<false>(data, n, coeff, k, shift, out)
        } else {
            residual_sse2::<false>(data, n, coeff, k, shift, out)
        }
    }

    pub(super) unsafe fn residual64(
        data: *const i32,
        n: usize,
        coeff: *const i32,
        k: usize,
        shift: u32,
        out: *mut i32,
    ) -> usize {
        if n < 4 || k == 0 || shift > 32 {
            return 0;
        }
        if n >= 8 && std::is_x86_feature_detected!("avx2") {
            residual_avx2::<false, true>(data, n, coeff, k, shift, out)
        } else if std::is_x86_feature_detected!("sse4.1") {
            residual_sse41::<true>(data, n, coeff, k, shift, out)
        } else {
            0
        }
    }

    unsafe fn fits_i16(data: *const i32, n: usize, coeff: *const i32, k: usize) -> bool {
        for j in 0..k {
            let c = *coeff.add(j);
            if c != c as i16 as i32 {
                return false;
            }
        }
        for j in -(k as isize)..n as isize - 1 {
            let x = *data.offset(j);
            if x != x as i16 as i32 {
                return false;
            }
        }
        true
    }

    #[target_feature(enable = "sse2")]
    unsafe fn low32_interleave(even: __m128i, odd: __m128i) -> __m128i {
        _mm_unpacklo_epi32(
            _mm_shuffle_epi32::<0x88>(even),
            _mm_shuffle_epi32::<0x88>(odd),
        )
    }

    #[target_feature(enable = "sse2")]
    unsafe fn residual_sse2<const PACKED: bool>(
        data: *const i32,
        n: usize,
        coeff: *const i32,
        k: usize,
        shift: u32,
        out: *mut i32,
    ) -> usize {
        let count = _mm_cvtsi32_si128(shift as i32);
        let mask = _mm_set1_epi32(0xffff);
        let end = n & !3;

        for i in (0..end).step_by(4) {
            let x = data.add(i);
            let mut sum = _mm_setzero_si128();
            if PACKED {
                let mut j = 0;
                while j + 1 < k {
                    let a = _mm_loadu_si128(x.sub(j + 1).cast());
                    let b = _mm_loadu_si128(x.sub(j + 2).cast());
                    let ab = _mm_or_si128(_mm_and_si128(a, mask), _mm_slli_epi32::<16>(b));
                    let c = (*coeff.add(j) & 0xffff) | (*coeff.add(j + 1) << 16);
                    sum = _mm_add_epi32(sum, _mm_madd_epi16(ab, _mm_set1_epi32(c)));
                    j += 2;
                }
                if j < k {
                    let a = _mm_loadu_si128(x.sub(j + 1).cast());
                    let c = _mm_set1_epi32(*coeff.add(j) & 0xffff);
                    sum = _mm_add_epi32(sum, _mm_madd_epi16(a, c));
                }
            } else {
                for j in 0..k {
                    let a = _mm_loadu_si128(x.sub(j + 1).cast());
                    let c = _mm_set1_epi32(*coeff.add(j));
                    let even = _mm_mul_epu32(a, c);
                    let odd = _mm_mul_epu32(_mm_srli_epi64::<32>(a), c);
                    sum = _mm_add_epi32(sum, low32_interleave(even, odd));
                }
            }
            let current = _mm_loadu_si128(x.cast());
            let pred = _mm_sra_epi32(sum, count);
            _mm_storeu_si128(out.add(i).cast(), _mm_sub_epi32(current, pred));
        }
        end
    }

    #[target_feature(enable = "sse4.1")]
    unsafe fn residual_sse41<const WIDE: bool>(
        data: *const i32,
        n: usize,
        coeff: *const i32,
        k: usize,
        shift: u32,
        out: *mut i32,
    ) -> usize {
        let count = _mm_cvtsi32_si128(shift as i32);
        let end = n & !3;

        for i in (0..end).step_by(4) {
            let x = data.add(i);
            let mut even = _mm_setzero_si128();
            let mut odd = _mm_setzero_si128();
            for j in 0..k {
                let a = _mm_loadu_si128(x.sub(j + 1).cast());
                let c = _mm_set1_epi32(*coeff.add(j));
                if WIDE {
                    even = _mm_add_epi64(even, _mm_mul_epi32(a, c));
                    odd = _mm_add_epi64(odd, _mm_mul_epi32(_mm_srli_epi64::<32>(a), c));
                } else {
                    even = _mm_add_epi32(even, _mm_mullo_epi32(a, c));
                }
            }
            let pred = if WIDE {
                // A shift of at most 32 leaves sign fill above the retained bits.
                low32_interleave(_mm_srl_epi64(even, count), _mm_srl_epi64(odd, count))
            } else {
                _mm_sra_epi32(even, count)
            };
            let current = _mm_loadu_si128(x.cast());
            _mm_storeu_si128(out.add(i).cast(), _mm_sub_epi32(current, pred));
        }
        end
    }

    #[target_feature(enable = "avx2")]
    unsafe fn residual_avx2<const PACKED: bool, const WIDE: bool>(
        data: *const i32,
        n: usize,
        coeff: *const i32,
        k: usize,
        shift: u32,
        out: *mut i32,
    ) -> usize {
        let count = _mm_cvtsi32_si128(shift as i32);
        let mask = _mm256_set1_epi32(0xffff);
        let end = n & !7;

        for i in (0..end).step_by(8) {
            let x = data.add(i);
            let mut even = _mm256_setzero_si256();
            let mut odd = _mm256_setzero_si256();
            if PACKED {
                let mut j = 0;
                while j + 1 < k {
                    let a = _mm256_loadu_si256(x.sub(j + 1).cast());
                    let b = _mm256_loadu_si256(x.sub(j + 2).cast());
                    let ab = _mm256_or_si256(
                        _mm256_and_si256(a, mask),
                        _mm256_slli_epi32::<16>(b),
                    );
                    let c = (*coeff.add(j) & 0xffff) | (*coeff.add(j + 1) << 16);
                    even = _mm256_add_epi32(even, _mm256_madd_epi16(ab, _mm256_set1_epi32(c)));
                    j += 2;
                }
                if j < k {
                    let a = _mm256_loadu_si256(x.sub(j + 1).cast());
                    let c = _mm256_set1_epi32(*coeff.add(j) & 0xffff);
                    even = _mm256_add_epi32(even, _mm256_madd_epi16(a, c));
                }
            } else {
                for j in 0..k {
                    let a = _mm256_loadu_si256(x.sub(j + 1).cast());
                    let c = _mm256_set1_epi32(*coeff.add(j));
                    if WIDE {
                        even = _mm256_add_epi64(even, _mm256_mul_epi32(a, c));
                        odd = _mm256_add_epi64(
                            odd,
                            _mm256_mul_epi32(_mm256_srli_epi64::<32>(a), c),
                        );
                    } else {
                        even = _mm256_add_epi32(even, _mm256_mullo_epi32(a, c));
                    }
                }
            }
            let pred = if WIDE {
                let e = _mm256_shuffle_epi32::<0x88>(_mm256_srl_epi64(even, count));
                let o = _mm256_shuffle_epi32::<0x88>(_mm256_srl_epi64(odd, count));
                _mm256_unpacklo_epi32(e, o)
            } else {
                _mm256_sra_epi32(even, count)
            };
            let current = _mm256_loadu_si256(x.cast());
            _mm256_storeu_si256(out.add(i).cast(), _mm256_sub_epi32(current, pred));
        }
        end
    }
}

#[inline]
fn window_cos(n: i32, denom: i32, harmonic: i32) -> f32 {
    (((2 * harmonic) as f64 * PI * n as f64 / denom as f64) as f32).cos()
}

macro_rules! cosine_window {
    ($name:ident, $base:literal $(, $op:tt $coef:literal * $harmonic:literal)+ $(,)?) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(window: *mut f32, len: i32) {
            let denom = len.wrapping_sub(1);
            for n in 0..len {
                *window.add(n as usize) =
                    ($base as f32) $($op ($coef as f32) * window_cos(n, denom, $harmonic))+;
            }
        }
    };
}

cosine_window!(FLAC__window_blackman, 0.42, - 0.5 * 1, + 0.08 * 2);
cosine_window!(
    FLAC__window_blackman_harris_4term_92db_sidelobe,
    0.35875, - 0.48829 * 1, + 0.14128 * 2, - 0.01168 * 3,
);
cosine_window!(
    FLAC__window_flattop,
    0.21557895, - 0.41663158 * 1, + 0.277263158 * 2, - 0.083578947 * 3, + 0.006947368 * 4,
);
cosine_window!(FLAC__window_hamming, 0.54, - 0.46 * 1);
cosine_window!(FLAC__window_hann, 0.5, - 0.5 * 1);
cosine_window!(FLAC__window_kaiser_bessel, 0.402, - 0.498 * 1, + 0.098 * 2, - 0.001 * 3);
cosine_window!(
    FLAC__window_nuttall,
    0.3635819, - 0.4891775 * 1, + 0.1365995 * 2, - 0.0106411 * 3,
);

#[no_mangle]
pub unsafe extern "C" fn FLAC__window_bartlett(window: *mut f32, len: i32) {
    let denom = len.wrapping_sub(1);
    let middle = if len & 1 != 0 { denom / 2 } else { len / 2 - 1 };
    for n in 0..len {
        let x = 2.0_f32 * n as f32 / denom as f32;
        *window.add(n as usize) = if n <= middle { x } else { 2.0_f32 - x };
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__window_bartlett_hann(window: *mut f32, len: i32) {
    let denom = len.wrapping_sub(1) as f32;
    for n in 0..len {
        let x = n as f32 / denom;
        *window.add(n as usize) = 0.62_f32
            - 0.48_f32 * (x - 0.5_f32).abs()
            - 0.38_f32 * ((2.0 * PI * x as f64) as f32).cos();
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__window_connes(window: *mut f32, len: i32) {
    let half = len.wrapping_sub(1) as f64 / 2.0;
    for n in 0..len {
        let k = (n as f64 - half) / half;
        let v = 1.0 - k * k;
        *window.add(n as usize) = (v * v) as f32;
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__window_gauss(window: *mut f32, len: i32, stddev: f32) {
    let s = if stddev > 0.0 && stddev <= 0.5 { stddev } else { 0.25 };
    let half = len.wrapping_sub(1) as f64 / 2.0;
    for n in 0..len {
        let k = (n as f64 - half) / (s as f64 * half);
        *window.add(n as usize) = (-0.5 * k * k).exp() as f32;
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__window_rectangle(window: *mut f32, len: i32) {
    for n in 0..len {
        *window.add(n as usize) = 1.0;
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__window_triangle(window: *mut f32, len: i32) {
    let middle = if len & 1 != 0 { len.wrapping_add(1) / 2 } else { len / 2 };
    let denom = len as f32 + 1.0_f32;
    for n in 1..=len {
        let num = if n <= middle {
            2.0_f32 * n as f32
        } else {
            (len - n + 1).wrapping_mul(2) as f32
        };
        *window.add((n - 1) as usize) = num / denom;
    }
}

#[inline]
fn tukey_ramp(n: i32, denom: i32) -> f32 {
    0.5_f32 - 0.5_f32 * ((PI * n as f64 / denom as f64) as f32).cos()
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__window_tukey(window: *mut f32, len: i32, p: f32) {
    if p <= 0.0 {
        FLAC__window_rectangle(window, len);
    } else if p >= 1.0 {
        FLAC__window_hann(window, len);
    } else {
        let p = if p.is_nan() { 0.5 } else { p };
        let np = ((p / 2.0_f32 * len as f32) as i32).wrapping_sub(1);
        FLAC__window_rectangle(window, len);
        if np > 0 {
            for n in 0..=np {
                *window.add(n as usize) = tukey_ramp(n, np);
                *window.add((len - np - 1 + n) as usize) = tukey_ramp(n + np, np);
            }
        }
    }
}

#[inline]
fn section_tukey_p(p: f32) -> f32 {
    if p <= 0.0 {
        0.05
    } else if p >= 1.0 {
        0.95
    } else if p.is_nan() {
        0.5
    } else {
        p
    }
}

#[inline]
unsafe fn window_run(
    window: *mut f32,
    cursor: &mut i32,
    stop: i32,
    len: i32,
    mut value: impl FnMut(i32) -> f32,
) {
    let first = *cursor;
    let stop = stop.min(len);
    while *cursor < stop {
        *window.add(*cursor as usize) = value(*cursor - first);
        *cursor += 1;
    }
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__window_partial_tukey(
    window: *mut f32,
    len: i32,
    p: f32,
    start: f32,
    end: f32,
) {
    let start_n = (start * len as f32) as i32;
    let end_n = (end * len as f32) as i32;
    let p = section_tukey_p(p);
    let np = (p / 2.0_f32 * end_n.wrapping_sub(start_n) as f32) as i32;
    let mut n = 0;
    window_run(window, &mut n, start_n, len, |_| 0.0);
    window_run(window, &mut n, start_n.wrapping_add(np), len, |i| tukey_ramp(i + 1, np));
    window_run(window, &mut n, end_n.wrapping_sub(np), len, |_| 1.0);
    window_run(window, &mut n, end_n, len, |i| tukey_ramp(np.wrapping_sub(i), np));
    window_run(window, &mut n, len, len, |_| 0.0);
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__window_punchout_tukey(
    window: *mut f32,
    len: i32,
    p: f32,
    start: f32,
    end: f32,
) {
    let start_n = (start * len as f32) as i32;
    let end_n = (end * len as f32) as i32;
    let p = section_tukey_p(p);
    let ns = (p / 2.0_f32 * start_n as f32) as i32;
    let ne = (p / 2.0_f32 * len.wrapping_sub(end_n) as f32) as i32;
    let mut n = 0;
    window_run(window, &mut n, ns, len, |i| tukey_ramp(i + 1, ns));
    window_run(window, &mut n, start_n.wrapping_sub(ns), len, |_| 1.0);
    window_run(window, &mut n, start_n, len, |i| tukey_ramp(ns.wrapping_sub(i), ns));
    window_run(window, &mut n, end_n, len, |_| 0.0);
    window_run(window, &mut n, end_n.wrapping_add(ne), len, |i| tukey_ramp(i + 1, ne));
    window_run(window, &mut n, len.wrapping_sub(ne), len, |_| 1.0);
    window_run(window, &mut n, len, len, |i| tukey_ramp(ne.wrapping_sub(i), ne));
}

#[no_mangle]
pub unsafe extern "C" fn FLAC__window_welch(window: *mut f32, len: i32) {
    let half = len.wrapping_sub(1) as f64 / 2.0;
    for n in 0..len {
        let k = (n as f64 - half) / half;
        *window.add(n as usize) = (1.0 - k * k) as f32;
    }
}
