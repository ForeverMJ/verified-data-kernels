#![crate_type = "cdylib"]

// The configured x86 build has no exports from lpc_intrin_neon.c.
// All buffers are borrowed. In particular, fixed predictors read four
// warmup samples before data, and LPC residual kernels read order samples
// before data. Autocorrelation kernels write their full named lag width.

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fixed {
    Narrow,
    Wide,
    Limit,
}

const DIFFERENCES: [[i32; 5]; 5] = [
    [1, 0, 0, 0, 0],
    [1, -1, 0, 0, 0],
    [1, -2, 1, 0, 0],
    [1, -3, 3, -1, 0],
    [1, -4, 6, -4, 1],
];

#[inline]
unsafe fn difference(data: *const i32, i: isize, order: usize) -> i64 {
    let mut value = 0i64;
    for j in 0..=order {
        value += i64::from(*data.offset(i - j as isize)) * i64::from(DIFFERENCES[order][j]);
    }
    value
}

#[inline]
unsafe fn fixed_seed(data: *const i32, start: usize, mode: Fixed) -> [i64; 4] {
    let p = data.add(start);
    if mode == Fixed::Limit {
        return std::array::from_fn(|k| difference(p, -1, k));
    }

    let a = *p.offset(-1);
    let b = *p.offset(-2);
    let c = *p.offset(-3);
    let d = *p.offset(-4);
    // In the non-limiting AVX2 kernel the parenthesized expressions
    // are evaluated in 32 bits before being widened.
    let d1 = i64::from(a.wrapping_sub(b));
    let d2 = d1 - i64::from(b.wrapping_sub(c));
    let d3 = d2 - i64::from(b.wrapping_sub(c.wrapping_mul(2)).wrapping_add(d));
    [i64::from(a), d1, d2, d3]
}

#[inline]
fn fixed_lane_start(n: u32, lane: usize, lanes: usize, mode: Fixed) -> usize {
    if lanes == 4 && mode != Fixed::Narrow {
        (n.wrapping_mul(lane as u32) / 4) as usize
    } else {
        (n as usize / lanes) * lane
    }
}

unsafe fn fixed_finish(
    data: *const i32,
    n: u32,
    tail: usize,
    out: *mut f32,
    mode: Fixed,
    mut sums: [u64; 5],
    mut masks: [u64; 5],
) -> u32 {
    if mode == Fixed::Limit {
        for i in -4isize..0 {
            for k in 0..=(i + 4) as usize {
                let mag = difference(data, i, k).unsigned_abs();
                sums[k] = sums[k].wrapping_add(mag);
                masks[k] |= mag;
            }
        }
    }

    // The non-limiting AVX2 entry point has no scalar remainder loop.
    if mode != Fixed::Wide {
        for i in tail..n as usize {
            for k in 0..5 {
                let d = difference(data, i as isize, k);
                let mag = if mode == Fixed::Narrow {
                    u64::from((d as i32).unsigned_abs())
                } else {
                    d.unsigned_abs()
                };
                sums[k] = sums[k].wrapping_add(mag);
                masks[k] |= mag;
            }
        }
    }

    let mut best = u64::MAX;
    let mut order = 0;
    for k in 0..5 {
        if mode == Fixed::Narrow {
            sums[k] = u64::from(sums[k] as u32);
        }
        let bits = if mode == Fixed::Limit && masks[k] > i32::MAX as u64 {
            34.0
        } else {
            if sums[k] < best {
                best = sums[k];
                order = k as u32;
            }
            if sums[k] == 0 {
                0.0
            } else {
                const LN2: f64 = std::f64::consts::LN_2;
                ((LN2 * sums[k] as f64 / f64::from(n)).ln() / LN2) as f32
            }
        };
        out.add(k).write(bits);
    }
    order
}

unsafe fn fixed_scalar(
    data: *const i32,
    n: u32,
    out: *mut f32,
    lanes: usize,
    mode: Fixed,
) -> u32 {
    let stride = n as usize / lanes;
    let mut sums = [0u64; 5];
    let mut masks = [0u64; 5];

    for lane in 0..lanes {
        let mut prev = fixed_seed(data, stride * lane, mode);
        let start = fixed_lane_start(n, lane, lanes, mode);
        for i in 0..stride {
            let mut d = i64::from(*data.add(start + i));
            for k in 0..5 {
                let mag = if mode == Fixed::Narrow {
                    u64::from((d as i32).unsigned_abs())
                } else {
                    d.unsigned_abs()
                };
                sums[k] = sums[k].wrapping_add(mag);
                masks[k] |= mag;
                if k < 4 {
                    let next = d.wrapping_sub(prev[k]);
                    prev[k] = d;
                    d = next;
                }
            }
        }
    }

    fixed_finish(data, n, stride * lanes, out, mode, sums, masks)
}

#[derive(Clone, Copy)]
enum Lpc {
    Packed16,
    Narrow,
    Wide,
}

#[inline]
unsafe fn lpc_scalar(
    data: *const i32,
    start: usize,
    n: usize,
    coeff: *const i32,
    order: usize,
    shift: i32,
    out: *mut i32,
    mode: Lpc,
    vector_end: usize,
) {
    for i in start..n {
        let p = data.add(i);
        let prediction = match mode {
            Lpc::Wide => {
                let mut sum = 0i64;
                for k in (0..order).rev() {
                    let product = i64::from(*coeff.add(k)) * i64::from(*p.sub(k + 1));
                    sum = sum.wrapping_add(product);
                }
                if i < vector_end {
                    (sum as u64).checked_shr(shift as u32).unwrap_or(0) as i32
                } else {
                    sum.wrapping_shr(shift as u32) as i32
                }
            }
            Lpc::Narrow | Lpc::Packed16 => {
                let mut sum = 0i32;
                for k in (0..order).rev() {
                    let q = *coeff.add(k);
                    let x = *p.sub(k + 1);
                    let product = if matches!(mode, Lpc::Packed16) && i < vector_end {
                        i32::from(q as i16) * i32::from(x as i16)
                    } else {
                        q.wrapping_mul(x)
                    };
                    sum = sum.wrapping_add(product);
                }
                if i < vector_end {
                    sum >> (shift as u32).min(31)
                } else {
                    sum.wrapping_shr(shift as u32)
                }
            }
        };
        out.add(i).write((*p).wrapping_sub(prediction));
    }
}

// The pinned FMA build reduces full eight-sample blocks in four lanes,
// folds an optional four-sample block into two lanes, and only then adds
// the triangular prefix. The final one to three samples are fused into
// that result. These reduction boundaries affect the encoded output.
#[inline]
fn autoc_fma_bounds<const WIDTH: usize>(n: usize) -> (usize, usize, usize) {
    let body = n.saturating_sub(WIDTH);
    let blocks = body / 8;
    let paired = if WIDTH == 12 { blocks.saturating_sub(1) / 2 } else { 0 };
    (WIDTH + paired * 16, WIDTH + blocks * 8, WIDTH + (body & !3))
}

#[inline(always)]
unsafe fn autoc_fma_prefix<const WIDTH: usize>(data: *const f32, n: usize) -> [f64; WIDTH] {
    let mut prefix = [0.0; WIDTH];
    for i in 0..n.min(WIDTH) {
        let x = f64::from(*data.add(i));
        for k in 0..=i {
            prefix[k] = x.mul_add(f64::from(*data.add(i - k)), prefix[k]);
        }
    }
    prefix
}

#[inline(always)]
unsafe fn autoc_fma_tail<const WIDTH: usize>(
    data: *const f32,
    start: usize,
    n: usize,
    sums: &mut [f64; WIDTH],
) {
    for i in start..n {
        let x = f64::from(*data.add(i));
        for k in 0..WIDTH {
            sums[k] = x.mul_add(f64::from(*data.add(i - k)), sums[k]);
        }
    }
}

unsafe fn autoc_fma_reduced_scalar<const WIDTH: usize>(
    data: *const f32,
    n: usize,
    out: *mut f64,
) {
    let mut sums = autoc_fma_prefix::<WIDTH>(data, n);
    let (pair_end, eight_end, four_end) = autoc_fma_bounds::<WIDTH>(n);
    let sample = |i| f64::from(*data.add(i));
    for k in 0..WIDTH {
        let mut lanes = [0.0; 4];
        for i in (WIDTH..pair_end).step_by(16) {
            for (lane, acc) in lanes.iter_mut().enumerate() {
                let p = i + lane;
                let a = if k == 8 {
                    // The two eight-sample blocks share lag-8 factors.
                    sample(p).mul_add(sample(p - 8) + sample(p + 8),
                        sample(p + 4) * (sample(p - 4) + sample(p + 12)))
                } else {
                    let lo = sample(p).mul_add(sample(p - k), sample(p + 4) * sample(p + 4 - k));
                    let hi = sample(p + 8).mul_add(sample(p + 8 - k), sample(p + 12) * sample(p + 12 - k));
                    lo + hi
                };
                *acc += a;
            }
        }
        for i in (pair_end..eight_end).step_by(8) {
            for (lane, acc) in lanes.iter_mut().enumerate() {
                let p = i + lane;
                *acc += sample(p).mul_add(sample(p - k), sample(p + 4) * sample(p + 4 - k));
            }
        }
        let mut even = lanes[0] + lanes[2];
        let mut odd = lanes[1] + lanes[3];
        if eight_end != four_end {
            let p = eight_end;
            even += sample(p).mul_add(sample(p - k), sample(p + 2) * sample(p + 2 - k));
            odd += sample(p + 1).mul_add(sample(p + 1 - k), sample(p + 3) * sample(p + 3 - k));
        }
        sums[k] += even + odd;
    }
    autoc_fma_tail(data, four_end, n, &mut sums);
    std::ptr::copy_nonoverlapping(sums.as_ptr(), out, WIDTH);
}

unsafe fn autoc_scalar<const WIDTH: usize, const FUSED: bool>(
    data: *const f32,
    n: usize,
    out: *mut f64,
) {
    if FUSED && (WIDTH == 12 || WIDTH == 16) {
        return autoc_fma_reduced_scalar::<WIDTH>(data, n, out);
    }
    let mut sums = [0.0f64; WIDTH];
    let mut history = [0.0f64; WIDTH];
    for step in 0..n {
        let i = if FUSED { step } else { n - 1 - step };
        history.copy_within(..WIDTH - 1, 1);
        let x = f64::from(*data.add(i));
        history[0] = x;
        for k in 0..WIDTH {
            sums[k] = if FUSED {
                history[k].mul_add(x, sums[k])
            } else {
                sums[k] + history[k] * x
            };
        }
    }
    std::ptr::copy_nonoverlapping(sums.as_ptr(), out, WIDTH);
}

#[inline]
unsafe fn partition_sums(
    out: *mut u64,
    samples: u32,
    predictor: u32,
    min_order: u32,
    max_order: u32,
    bps: u32,
    mut sum_partition: impl FnMut(usize, usize, bool) -> u64,
) {
    let size = samples.wrapping_add(predictor) >> max_order;
    let narrow = bps.wrapping_add(4) < size.leading_zeros() + 1;
    let mut partitions = 1usize << max_order;
    let mut start = 0usize;
    let mut end = 0u32.wrapping_sub(predictor);
    for part in 0..partitions {
        end = end.wrapping_add(size);
        out.add(part).write(sum_partition(start, end as usize, narrow));
        start = end as usize;
    }

    let mut from = 0usize;
    let mut to = partitions;
    for _ in min_order..max_order {
        partitions >>= 1;
        for _ in 0..partitions {
            let sum = (*out.add(from)).wrapping_add(*out.add(from + 1));
            out.add(to).write(sum);
            from += 2;
            to += 1;
        }
    }
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
mod x86 {
    use super::*;
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;

    #[target_feature(enable = "sse2")]
    unsafe fn abs_sse2(x: __m128i) -> __m128i {
        let sign = _mm_srai_epi32::<31>(x);
        _mm_sub_epi32(_mm_xor_si128(x, sign), sign)
    }

    macro_rules! fixed32 {
        ($name:ident, $isa:literal, $abs:ident) => {
            #[target_feature(enable = $isa)]
            pub(super) unsafe fn $name(data: *const i32, n: u32, out: *mut f32) -> u32 {
                let stride = n as usize / 4;
                let seeds: [[i64; 4]; 4] =
                    std::array::from_fn(|lane| fixed_seed(data, lane * stride, Fixed::Narrow));
                let mut prev: [__m128i; 4] = std::array::from_fn(|k| {
                    let row: [i32; 4] = std::array::from_fn(|lane| seeds[lane][k] as i32);
                    _mm_loadu_si128(row.as_ptr().cast())
                });
                let mut sums = [_mm_setzero_si128(); 5];
                for i in 0..stride {
                    let mut d = _mm_setr_epi32(
                        *data.add(i),
                        *data.add(i + stride),
                        *data.add(i + 2 * stride),
                        *data.add(i + 3 * stride),
                    );
                    for k in 0..4 {
                        sums[k] = _mm_add_epi32(sums[k], $abs(d));
                        let next = _mm_sub_epi32(d, prev[k]);
                        prev[k] = d;
                        d = next;
                    }
                    sums[4] = _mm_add_epi32(sums[4], $abs(d));
                }
                let totals = sums.map(|s| u64::from(horizontal32(s)));
                fixed_finish(data, n, 4 * stride, out, Fixed::Narrow, totals, [0; 5])
            }
        };
    }

    fixed32!(fixed_sse2, "sse2", abs_sse2);
    fixed32!(fixed_ssse3, "ssse3", _mm_abs_epi32);

    macro_rules! fixed64 {
        ($name:ident, $isa:literal, $lanes:literal, $vec:ty,
         $zero:ident, $load:ident, $store:ident, $add:ident, $sub:ident,
         $cmp:ident, $xor:ident, $or:ident) => {
            #[target_feature(enable = $isa)]
            pub(super) unsafe fn $name(
                data: *const i32,
                n: u32,
                out: *mut f32,
                mode: Fixed,
            ) -> u32 {
                let stride = n as usize / $lanes;
                let seeds: [[i64; 4]; $lanes] =
                    std::array::from_fn(|lane| fixed_seed(data, lane * stride, mode));
                let starts: [usize; $lanes] =
                    std::array::from_fn(|lane| fixed_lane_start(n, lane, $lanes, mode));
                let mut prev: [$vec; 4] = std::array::from_fn(|k| {
                    let row: [i64; $lanes] = std::array::from_fn(|lane| seeds[lane][k]);
                    $load(row.as_ptr().cast())
                });
                let zero = $zero();
                let mut sums = [zero; 5];
                let mut masks = [zero; 5];
                for i in 0..stride {
                    let row: [i64; $lanes] =
                        std::array::from_fn(|lane| i64::from(*data.add(starts[lane] + i)));
                    let mut d = $load(row.as_ptr().cast());
                    for k in 0..5 {
                        let sign = $cmp(zero, d);
                        let mag = $sub($xor(d, sign), sign);
                        sums[k] = $add(sums[k], mag);
                        if mode == Fixed::Limit {
                            masks[k] = $or(masks[k], mag);
                        }
                        if k < 4 {
                            let next = $sub(d, prev[k]);
                            prev[k] = d;
                            d = next;
                        }
                    }
                }
                let mut totals = [0u64; 5];
                let mut shadow = [0u64; 5];
                let mut row = [0u64; $lanes];
                for k in 0..5 {
                    $store(row.as_mut_ptr().cast(), sums[k]);
                    totals[k] = row.into_iter().fold(0, u64::wrapping_add);
                    if mode == Fixed::Limit {
                        $store(row.as_mut_ptr().cast(), masks[k]);
                        shadow[k] = row.into_iter().fold(0, |a, b| a | b);
                    }
                }
                fixed_finish(data, n, stride * $lanes, out, mode, totals, shadow)
            }
        };
    }

    fixed64!(
        fixed_sse42, "sse4.2", 2, __m128i, _mm_setzero_si128, _mm_loadu_si128,
        _mm_storeu_si128, _mm_add_epi64, _mm_sub_epi64, _mm_cmpgt_epi64,
        _mm_xor_si128, _mm_or_si128
    );
    fixed64!(
        fixed_avx2, "avx2", 4, __m256i, _mm256_setzero_si256, _mm256_loadu_si256,
        _mm256_storeu_si256, _mm256_add_epi64, _mm256_sub_epi64, _mm256_cmpgt_epi64,
        _mm256_xor_si256, _mm256_or_si256
    );

    #[target_feature(enable = "sse2")]
    pub(super) unsafe fn autoc_sse2<const PAIRS: usize>(
        data: *const f32,
        n: usize,
        out: *mut f64,
    ) {
        let zero = _mm_setzero_pd();
        let mut history = [zero; PAIRS];
        let mut sums = [zero; PAIRS];
        for i in (0..n).rev() {
            let x = _mm_set1_pd(f64::from(*data.add(i)));
            let mut prev = x;
            for k in 0..PAIRS {
                let old = history[k];
                let next = _mm_shuffle_pd::<1>(prev, old);
                history[k] = next;
                sums[k] = _mm_add_pd(sums[k], _mm_mul_pd(next, x));
                prev = old;
            }
        }
        for (k, sum) in sums.into_iter().enumerate() {
            _mm_storeu_pd(out.add(2 * k), sum);
        }
    }

    #[inline]
    #[target_feature(enable = "avx")]
    unsafe fn autoc_load4(p: *const f32) -> __m256d {
        _mm256_cvtps_pd(_mm_loadu_ps(p))
    }

    #[inline]
    #[target_feature(enable = "avx,fma")]
    unsafe fn autoc_block8(lo: __m256d, hi: __m256d, y: *const f32) -> __m256d {
        _mm256_fmadd_pd(lo, autoc_load4(y), _mm256_mul_pd(hi, autoc_load4(y.add(4))))
    }

    #[target_feature(enable = "avx,fma")]
    unsafe fn autoc_fma_reduced<const WIDTH: usize>(data: *const f32, n: usize, out: *mut f64) {
        let mut sums = autoc_fma_prefix::<WIDTH>(data, n);
        let (pair_end, eight_end, four_end) = autoc_fma_bounds::<WIDTH>(n);
        let mut accum = [_mm256_setzero_pd(); WIDTH];
        for i in (WIDTH..pair_end).step_by(16) {
            let x = data.add(i);
            let a0 = autoc_load4(x);
            let a1 = autoc_load4(x.add(4));
            let b0 = autoc_load4(x.add(8));
            let b1 = autoc_load4(x.add(12));
            for (k, acc) in accum.iter_mut().enumerate() {
                let both = if k == 8 {
                    let y0 = _mm256_add_pd(autoc_load4(x.sub(8)), b0);
                    let y1 = _mm256_add_pd(autoc_load4(x.sub(4)), b1);
                    _mm256_fmadd_pd(a0, y0, _mm256_mul_pd(a1, y1))
                } else {
                    let a = autoc_block8(a0, a1, x.sub(k));
                    let b = autoc_block8(b0, b1, x.add(8).sub(k));
                    _mm256_add_pd(a, b)
                };
                *acc = _mm256_add_pd(*acc, both);
            }
        }
        for i in (pair_end..eight_end).step_by(8) {
            let x = data.add(i);
            let lo = autoc_load4(x);
            let hi = autoc_load4(x.add(4));
            for (k, acc) in accum.iter_mut().enumerate() {
                *acc = _mm256_add_pd(*acc, autoc_block8(lo, hi, x.sub(k)));
            }
        }
        for (k, acc) in accum.into_iter().enumerate() {
            let mut folded = _mm_add_pd(_mm256_castpd256_pd128(acc), _mm256_extractf128_pd::<1>(acc));
            if eight_end != four_end {
                let x = _mm_loadu_ps(data.add(eight_end));
                let y = _mm_loadu_ps(data.add(eight_end - k));
                let hi = _mm_mul_pd(_mm_cvtps_pd(_mm_movehl_ps(x, x)), _mm_cvtps_pd(_mm_movehl_ps(y, y)));
                folded = _mm_add_pd(folded, _mm_fmadd_pd(_mm_cvtps_pd(x), _mm_cvtps_pd(y), hi));
            }
            sums[k] += _mm_cvtsd_f64(_mm_add_sd(folded, _mm_unpackhi_pd(folded, folded)));
        }
        autoc_fma_tail(data, four_end, n, &mut sums);
        std::ptr::copy_nonoverlapping(sums.as_ptr(), out, WIDTH);
        _mm256_zeroupper();
    }

    #[target_feature(enable = "avx,fma")]
    pub(super) unsafe fn autoc_fma<const QUADS: usize>(
        data: *const f32,
        n: usize,
        out: *mut f64,
    ) {
        if QUADS == 3 {
            return autoc_fma_reduced::<12>(data, n, out);
        }
        if QUADS == 4 {
            return autoc_fma_reduced::<16>(data, n, out);
        }
        let zero = _mm256_setzero_pd();
        let mut history = [zero; QUADS];
        let mut sums = [zero; QUADS];
        for i in 0..n {
            let x = _mm256_set1_pd(f64::from(*data.add(i)));
            let mut prev = x;
            for k in 0..QUADS {
                let old = history[k];
                let cross = _mm256_permute2f128_pd::<0x21>(prev, old);
                let next = _mm256_blend_pd::<0x5>(
                    _mm256_permute_pd::<0x5>(old),
                    _mm256_permute_pd::<0x5>(cross),
                );
                history[k] = next;
                sums[k] = _mm256_fmadd_pd(next, x, sums[k]);
                prev = old;
            }
        }
        for (k, sum) in sums.into_iter().enumerate() {
            _mm256_storeu_pd(out.add(4 * k), sum);
        }
        _mm256_zeroupper();
    }

    // Specialize the inner dot product for each order handled by the SIMD
    // branches. Orders 13 through 32 use the full-width scalar dot product.
    macro_rules! lpc_dispatch {
        ($kernel:ident, $data:ident, $n:ident, $coeff:ident, $order:ident,
         $shift:ident, $out:ident, $mode:expr) => {
            match $order {
                1 => $kernel::<1>($data, $n, $coeff, $shift, $out),
                2 => $kernel::<2>($data, $n, $coeff, $shift, $out),
                3 => $kernel::<3>($data, $n, $coeff, $shift, $out),
                4 => $kernel::<4>($data, $n, $coeff, $shift, $out),
                5 => $kernel::<5>($data, $n, $coeff, $shift, $out),
                6 => $kernel::<6>($data, $n, $coeff, $shift, $out),
                7 => $kernel::<7>($data, $n, $coeff, $shift, $out),
                8 => $kernel::<8>($data, $n, $coeff, $shift, $out),
                9 => $kernel::<9>($data, $n, $coeff, $shift, $out),
                10 => $kernel::<10>($data, $n, $coeff, $shift, $out),
                11 => $kernel::<11>($data, $n, $coeff, $shift, $out),
                12 => $kernel::<12>($data, $n, $coeff, $shift, $out),
                _ => lpc_scalar($data, 0, $n, $coeff, $order, $shift, $out, $mode, 0),
            }
        };
    }

    macro_rules! lpc32 {
        ($entry:ident, $kernel:ident, $isa:literal, $mode:expr, $lanes:literal,
         $vec:ty, $set:ident, $load:ident, $store:ident, $zero:ident,
         $mul:ident, $add:ident, $sub:ident, $sra:ident, $clear:block) => {
            #[target_feature(enable = $isa)]
            unsafe fn $kernel<const ORDER: usize>(
                data: *const i32,
                n: usize,
                coeff: *const i32,
                shift: i32,
                out: *mut i32,
            ) {
                let q: [$vec; ORDER] = std::array::from_fn(|k| {
                    let q = *coeff.add(k);
                    $set(if matches!($mode, Lpc::Packed16) { q & 0xffff } else { q })
                });
                let cnt = _mm_cvtsi32_si128(shift);
                let end = n / $lanes * $lanes;
                for i in (0..end).step_by($lanes) {
                    let p = data.add(i);
                    let mut sum = $zero();
                    for k in (0..ORDER).rev() {
                        sum = $add(sum, $mul(q[k], $load(p.sub(k + 1).cast())));
                    }
                    let r = $sub($load(p.cast()), $sra(sum, cnt));
                    $store(out.add(i).cast(), r);
                }
                lpc_scalar(data, end, n, coeff, ORDER, shift, out, $mode, 0);
            }

            #[target_feature(enable = $isa)]
            pub(super) unsafe fn $entry(
                data: *const i32,
                n: usize,
                coeff: *const i32,
                order: usize,
                shift: i32,
                out: *mut i32,
            ) {
                lpc_dispatch!($kernel, data, n, coeff, order, shift, out, $mode);
                $clear
            }
        };
    }

    lpc32!(
        lpc_16_sse2, lpc_16_sse2_order, "sse2", Lpc::Packed16, 4, __m128i,
        _mm_set1_epi32, _mm_loadu_si128, _mm_storeu_si128, _mm_setzero_si128,
        _mm_madd_epi16, _mm_add_epi32, _mm_sub_epi32, _mm_sra_epi32, {}
    );
    lpc32!(
        lpc_sse41, lpc_sse41_order, "sse4.1", Lpc::Narrow, 4, __m128i,
        _mm_set1_epi32, _mm_loadu_si128, _mm_storeu_si128, _mm_setzero_si128,
        _mm_mullo_epi32, _mm_add_epi32, _mm_sub_epi32, _mm_sra_epi32, {}
    );
    lpc32!(
        lpc_16_avx2, lpc_16_avx2_order, "avx2", Lpc::Packed16, 8, __m256i,
        _mm256_set1_epi32, _mm256_loadu_si256, _mm256_storeu_si256,
        _mm256_setzero_si256, _mm256_madd_epi16, _mm256_add_epi32,
        _mm256_sub_epi32, _mm256_sra_epi32, { _mm256_zeroupper(); }
    );
    lpc32!(
        lpc_avx2, lpc_avx2_order, "avx2", Lpc::Narrow, 8, __m256i,
        _mm256_set1_epi32, _mm256_loadu_si256, _mm256_storeu_si256,
        _mm256_setzero_si256, _mm256_mullo_epi32, _mm256_add_epi32,
        _mm256_sub_epi32, _mm256_sra_epi32, { _mm256_zeroupper(); }
    );

    static PACK_ARR: [i32; 8] = [0, 2, 4, 6, 1, 3, 5, 7];

    #[target_feature(enable = "avx2")]
    unsafe fn lpc_wide_avx2_order<const ORDER: usize>(
        data: *const i32,
        n: usize,
        coeff: *const i32,
        shift: i32,
        out: *mut i32,
    ) {
        let q: [__m256i; ORDER] = std::array::from_fn(|k| {
            _mm256_cvtepu32_epi64(_mm_set1_epi32(*coeff.add(k)))
        });
        let cnt = _mm_cvtsi32_si128(shift);
        let pack = _mm256_loadu_si256(PACK_ARR.as_ptr().cast());
        let end = n / 4 * 4;
        for i in (0..end).step_by(4) {
            let p = data.add(i);
            let mut sum = _mm256_setzero_si256();
            for k in (0..ORDER).rev() {
                let x = _mm256_cvtepu32_epi64(_mm_loadu_si128(p.sub(k + 1).cast()));
                sum = _mm256_add_epi64(sum, _mm256_mul_epi32(q[k], x));
            }
            let packed = _mm256_permutevar8x32_epi32(_mm256_srl_epi64(sum, cnt), pack);
            let residual = _mm_sub_epi32(_mm_loadu_si128(p.cast()), _mm256_castsi256_si128(packed));
            _mm_storeu_si128(out.add(i).cast(), residual);
        }
        lpc_scalar(data, end, n, coeff, ORDER, shift, out, Lpc::Wide, 0);
    }

    #[target_feature(enable = "avx2")]
    pub(super) unsafe fn lpc_wide_avx2(
        data: *const i32,
        n: usize,
        coeff: *const i32,
        order: usize,
        shift: i32,
        out: *mut i32,
    ) {
        lpc_dispatch!(lpc_wide_avx2_order, data, n, coeff, order, shift, out, Lpc::Wide);
        _mm256_zeroupper();
    }

    #[target_feature(enable = "sse2")]
    unsafe fn horizontal32(sum: __m128i) -> u32 {
        let sum = _mm_add_epi32(sum, _mm_shuffle_epi32::<0x4e>(sum));
        _mm_cvtsi128_si32(_mm_add_epi32(sum, _mm_shuffle_epi32::<0xb1>(sum))) as u32
    }

    #[target_feature(enable = "sse2")]
    unsafe fn horizontal64(sum: __m128i) -> u64 {
        let sum = _mm_add_epi64(sum, _mm_srli_si128::<8>(sum));
        let mut low = 0u64;
        _mm_storel_epi64((&mut low as *mut u64).cast(), sum);
        low
    }

    macro_rules! partition128 {
        ($name:ident, $isa:literal, $abs:ident) => {
            #[target_feature(enable = $isa)]
            pub(super) unsafe fn $name(
                data: *const i32,
                mut i: usize,
                end: usize,
                narrow: bool,
            ) -> u64 {
                let zero = _mm_setzero_si128();
                let mut sum = zero;
                if narrow {
                    let prefix = ((i + 3) & !3).min(end);
                    while i < prefix {
                        sum = _mm_add_epi32(sum, $abs(_mm_cvtsi32_si128(*data.add(i))));
                        i += 1;
                    }
                    while i + 4 <= end {
                        sum = _mm_add_epi32(sum, $abs(_mm_loadu_si128(data.add(i).cast())));
                        i += 4;
                    }
                    while i < end {
                        sum = _mm_add_epi32(sum, $abs(_mm_cvtsi32_si128(*data.add(i))));
                        i += 1;
                    }
                    u64::from(horizontal32(sum))
                } else {
                    if i < end && i & 1 != 0 {
                        sum = $abs(_mm_cvtsi32_si128(*data.add(i)));
                        i += 1;
                    }
                    while i + 2 <= end {
                        let mag = $abs(_mm_loadl_epi64(data.add(i).cast()));
                        sum = _mm_add_epi64(sum, _mm_unpacklo_epi32(mag, zero));
                        i += 2;
                    }
                    if i < end {
                        sum = _mm_add_epi64(sum, $abs(_mm_cvtsi32_si128(*data.add(i))));
                    }
                    horizontal64(sum)
                }
            }
        };
    }

    partition128!(partition_sse2, "sse2", abs_sse2);
    partition128!(partition_ssse3, "ssse3", _mm_abs_epi32);

    #[target_feature(enable = "avx2")]
    pub(super) unsafe fn partition_avx2(
        data: *const i32,
        mut i: usize,
        end: usize,
        narrow: bool,
    ) -> u64 {
        let mut sum = _mm256_setzero_si256();
        if narrow {
            while i + 8 <= end {
                let mag = _mm256_abs_epi32(_mm256_loadu_si256(data.add(i).cast()));
                sum = _mm256_add_epi32(sum, mag);
                i += 8;
            }
            let mut sum = _mm_add_epi32(_mm256_extracti128_si256::<1>(sum), _mm256_castsi256_si128(sum));
            if i + 4 <= end {
                sum = _mm_add_epi32(sum, _mm_abs_epi32(_mm_loadu_si128(data.add(i).cast())));
                i += 4;
            }
            while i < end {
                sum = _mm_add_epi32(sum, _mm_abs_epi32(_mm_cvtsi32_si128(*data.add(i))));
                i += 1;
            }
            u64::from(horizontal32(sum))
        } else {
            while i + 4 <= end {
                let mag = _mm_abs_epi32(_mm_loadu_si128(data.add(i).cast()));
                sum = _mm256_add_epi64(sum, _mm256_cvtepu32_epi64(mag));
                i += 4;
            }
            let mut sum = _mm_add_epi64(_mm256_extracti128_si256::<1>(sum), _mm256_castsi256_si128(sum));
            if i + 2 <= end {
                let mag = _mm_abs_epi32(_mm_loadl_epi64(data.add(i).cast()));
                sum = _mm_add_epi64(sum, _mm_cvtepu32_epi64(mag));
                i += 2;
            }
            if i < end {
                sum = _mm_add_epi64(sum, _mm_abs_epi32(_mm_cvtsi32_si128(*data.add(i))));
            }
            horizontal64(sum)
        }
    }
}

macro_rules! fixed_export {
    ($name:ident, $isa:tt, $native:ident, $lanes:literal, $mode:expr $(, $arg:expr)?) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(data: *const i32, n: u32, out: *mut f32) -> u32 {
            #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
            if std::arch::is_x86_feature_detected!($isa) {
                return x86::$native(data, n, out $(, $arg)?);
            }
            fixed_scalar(data, n, out, $lanes, $mode)
        }
    };
}

fixed_export!(FLAC__fixed_compute_best_predictor_intrin_sse2, "sse2", fixed_sse2, 4, Fixed::Narrow);
fixed_export!(FLAC__fixed_compute_best_predictor_intrin_ssse3, "ssse3", fixed_ssse3, 4, Fixed::Narrow);
fixed_export!(FLAC__fixed_compute_best_predictor_limit_residual_intrin_sse42, "sse4.2", fixed_sse42, 2, Fixed::Limit, Fixed::Limit);
fixed_export!(FLAC__fixed_compute_best_predictor_limit_residual_intrin_avx2, "avx2", fixed_avx2, 4, Fixed::Limit, Fixed::Limit);
fixed_export!(FLAC__fixed_compute_best_predictor_wide_intrin_avx2, "avx2", fixed_avx2, 4, Fixed::Wide, Fixed::Wide);

macro_rules! autoc_export {
    ($name:ident, $isa:tt, $native:ident, $width:literal, $groups:literal, $fused:literal) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(data: *const f32, n: u32, _lag: u32, out: *mut f64) {
            #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
            if std::arch::is_x86_feature_detected!($isa)
                && (!$fused || std::arch::is_x86_feature_detected!("avx"))
            {
                return x86::$native::<$groups>(data, n as usize, out);
            }
            autoc_scalar::<$width, $fused>(data, n as usize, out);
        }
    };
}

autoc_export!(FLAC__lpc_compute_autocorrelation_intrin_sse2_lag_8, "sse2", autoc_sse2, 8, 4, false);
autoc_export!(FLAC__lpc_compute_autocorrelation_intrin_sse2_lag_10, "sse2", autoc_sse2, 10, 5, false);
autoc_export!(FLAC__lpc_compute_autocorrelation_intrin_sse2_lag_14, "sse2", autoc_sse2, 14, 7, false);
autoc_export!(FLAC__lpc_compute_autocorrelation_intrin_fma_lag_8, "fma", autoc_fma, 8, 2, true);
autoc_export!(FLAC__lpc_compute_autocorrelation_intrin_fma_lag_12, "fma", autoc_fma, 12, 3, true);
autoc_export!(FLAC__lpc_compute_autocorrelation_intrin_fma_lag_16, "fma", autoc_fma, 16, 4, true);

macro_rules! lpc_export {
    ($name:ident, $isa:tt, $native:ident, $mode:expr, $lanes:literal) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(
            data: *const i32,
            n: u32,
            coeff: *const i32,
            order: u32,
            shift: i32,
            out: *mut i32,
        ) {
            let n = (n as i32).max(0) as usize;
            let order = match order {
                1..=32 => order as usize,
                _ => 0,
            };
            #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
            if std::arch::is_x86_feature_detected!($isa) {
                return x86::$native(data, n, coeff, order, shift, out);
            }
            let vector_end = if (1..=12).contains(&order) { n / $lanes * $lanes } else { 0 };
            lpc_scalar(data, 0, n, coeff, order, shift, out, $mode, vector_end);
        }
    };
}

lpc_export!(FLAC__lpc_compute_residual_from_qlp_coefficients_16_intrin_sse2, "sse2", lpc_16_sse2, Lpc::Packed16, 4);
lpc_export!(FLAC__lpc_compute_residual_from_qlp_coefficients_intrin_sse41, "sse4.1", lpc_sse41, Lpc::Narrow, 4);
lpc_export!(FLAC__lpc_compute_residual_from_qlp_coefficients_16_intrin_avx2, "avx2", lpc_16_avx2, Lpc::Packed16, 8);
lpc_export!(FLAC__lpc_compute_residual_from_qlp_coefficients_intrin_avx2, "avx2", lpc_avx2, Lpc::Narrow, 8);
lpc_export!(FLAC__lpc_compute_residual_from_qlp_coefficients_wide_intrin_avx2, "avx2", lpc_wide_avx2, Lpc::Wide, 4);

macro_rules! partition_export {
    ($name:ident, $isa:tt, $native:ident) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(
            residual: *const i32,
            out: *mut u64,
            samples: u32,
            predictor: u32,
            min_order: u32,
            max_order: u32,
            bps: u32,
        ) {
            #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
            if std::arch::is_x86_feature_detected!($isa) {
                return partition_sums(out, samples, predictor, min_order, max_order, bps, |start, end, narrow| {
                    x86::$native(residual, start, end, narrow)
                });
            }
            partition_sums(out, samples, predictor, min_order, max_order, bps, |start, end, narrow| {
                let mut sum = 0u64;
                for i in start..end {
                    sum = sum.wrapping_add(u64::from((*residual.add(i)).unsigned_abs()));
                }
                if narrow { u64::from(sum as u32) } else { sum }
            });
        }
    };
}

partition_export!(FLAC__precompute_partition_info_sums_intrin_sse2, "sse2", partition_sse2);
partition_export!(FLAC__precompute_partition_info_sums_intrin_ssse3, "ssse3", partition_ssse3);
partition_export!(FLAC__precompute_partition_info_sums_intrin_avx2, "avx2", partition_avx2);
