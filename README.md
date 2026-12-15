# Verified data kernels

Safe Rust primitives for image, speech, text, compressed-data and tensor pipelines. The crate has zero external runtime dependencies. It ships ten operations from ten pinned C upstreams. A separate verifier compares each shipping Rust function with the upstream oracle for **every input in its declared finite domain**.

Eight of the ten pinned libraries currently pass native replacement on Linux x86-64. The FLAC candidate passes the upstream and downstream workloads, but its [eight exported decoder status tables](whole/results/libraries/flac/evidence/decoder-permissions-counterexample.json) have different loaded permissions. Boulder repaired the dr_wav FourCC mismatch, and the repaired binary passed the original integration suite and the [symbolic identifier checks](whole/results/libraries/alaw/evidence/identifier-proof.json). Two frame queries on that dr_wav binary fail when the output points to the queried field. [Native counterexample](whole/results/libraries/alaw/evidence/query-alias-counterexample.json) and [symbolic check](whole/results/libraries/alaw/evidence/query-proof-before-repair.json). FP16 has whole-library equivalence over its declared domain. The [ledger](whole/results/status.json) records the proof boundary for each library.

## Use

```sh
cargo install --git https://github.com/ForeverMJ/verified-data-kernels --tag v0.1.0 --locked
printf '\377\000\000' | data-kernels rgb-luma | od -An -tu1
# 76
data-kernels alaw-pcm16 < samples.alaw > samples.s16le
data-kernels fp16-fp32 < tensor.f16le > tensor.f32le
data-kernels --help
```

```toml
[dependencies]
verified-data-kernels = { git = "https://github.com/ForeverMJ/verified-data-kernels", tag = "v0.1.0" }
```

```rust
use verified_data_kernels::{audio, image};
assert_eq!(audio::alaw_to_pcm16(0), -5504);
assert_eq!(image::rgb8_luma(255, 0, 0), 76);
```

Raw filters read stdin and write stdout. Multi-byte samples use little-endian order. Truncated records produce an error exit and may leave earlier complete records on stdout. The Rust library also exposes typed functions directly. This release covers the operations listed below. Complete codecs, FFIs and container parsers are outside the verification scope.

## Coverage

| Upstream / pinned source | Rust API | Inputs compared | Reported tokens¹ | Verification s² |
|---|---|---:|---:|---:|
| [lz4/lz4](https://github.com/lz4/lz4/blob/da5269951e8ca02cafc0b3ed4eea79a8292d9c03/lib/lz4.c#L810) | `codec::lz4_compress_bound` | 4,294,967,296 | 1,149 | 7.249 |
| [Cyan4973/xxHash](https://github.com/Cyan4973/xxHash/blob/2ec67caeb18ec15ae60c0853174331089acddfc0/xxhash.h#L1891) | `codec::xxh32_avalanche` | 4,294,967,296 | 1,186 | 8.140 |
| [madler/zlib](https://github.com/madler/zlib/blob/3a4e51569cbdf19726935cd308e69d395d051935/trees.c#L150) | `codec::reverse_deflate_code` | 16,777,216 | 1,202 | 0.423 |
| [JuliaStrings/utf8proc](https://github.com/JuliaStrings/utf8proc/blob/f72a4023617e2d879f2ca93086fd02bc7e3149fe/utf8proc.c#L177) | `text::encode_codepoint` | 4,294,967,296 | 1,815 | 11.723 |
| [mackron/dr_libs](https://github.com/mackron/dr_libs/blob/dfbebc36e7a17a0f9511798c1bd77d96f0e74413/dr_wav.h#L6824) | `audio::alaw_to_pcm16` | 256 | 11,605 | 1.293 |
| [xiph/flac](https://github.com/xiph/flac/blob/59fa3402cb19b6b7c85b916f138cfb03c7b27504/src/libFLAC/crc.c#L366) | `audio::flac_crc8_update` | 65,536 | 2,591 | 0.255 |
| [nothings/stb](https://github.com/nothings/stb/blob/21866938dc8288aec83f31bb02e655a0d3847cd7/stb_image.h#L1810) | `image::rgb8_luma` | 16,777,216 | 1,103 | 1.831 |
| [pnggroup/libpng](https://github.com/pnggroup/libpng/blob/0fdef309cc33a24081943c2ae4096950426e0216/png.h#L2706) | `image::composite_channel` | 16,777,216 | 1,383 | 0.280 |
| [Maratyszcza/FP16](https://github.com/Maratyszcza/FP16/blob/782eea126dc5c755827be751a099eb01826175cf/include/fp16/fp16.h#L33) | `tensor::fp16_to_fp32_bits` | 65,536 | 2,531 | 0.214 |
| [facebook/zstd](https://github.com/facebook/zstd/blob/2a704a1c0f13a427081651d3e0e1380adbab3999/lib/decompress/zstd_decompress.c#L416) | `codec::zstd_skippable_magic` | 4,294,967,296 | 1,259 | 5.550 |

¹ Includes service-recovery and all reserve proposals. A subscription does not expose a reliable dollar price per call. Ten attempts had no token telemetry. ² Includes C and Rust build, a negative control and the exhaustive comparison on the test host. Work ran concurrently; per-target times are not batch elapsed time. [Per-target time, attempts, tokens and source hashes](evidence/summary.json) · [Microbenchmark results](evidence/throughput.txt)

## Verification and downstream fixtures

On little-endian x86-64 Linux with Git, tar, GCC, Python 3 and Rust/Cargo installed, run from the checkout:

```sh
python3 tools/verify.py
```

The runner fetches missing pinned revisions into `~/.cache/verified-data-kernels`, archives the exact Git objects, compiles the C oracle and actual Rust crate independently, and enumerates the complete set of packed arguments. A 64-bit loop counter includes the final input of each 32-bit domain. Each release target rejected an intentionally perturbed result at input 13. Values, lengths and error sentinels are compared as specified in the [target contracts and adapters](trial/targets.json). All ten passed, totaling **17,230,332,160 input comparisons**. This is exhaustive finite-domain equivalence for these deterministic compiled routines under the stated toolchain and ABI. The test driver, ABI adapters, compiler and host are trusted. [Release verification](evidence/verification.json)

Three boundary details matter. For FP16 the upstream integer implementation invokes a leading-zero intrinsic on zero. The two signed-zero outputs use an explicit IEEE rule; 65,534 other encodings are directly compared against the pinned implementation. DEFLATE lengths outside 1–15 return None, and the verifier checks that Rust extension separately from the upstream precondition. utf8proc permits encoding surrogate code points; its interface returns bytes with a length, not a Rust string. libFLAC's unit is its CRC8 state transition. Applying that transition with initial state zero to each byte gives the header checksum.

```sh
cargo test --locked
cargo build --locked --release
# Uses Python 3.12 (audioop) for a second independent audio decoder.
python3.12 tools/downstream.py ~/.cache/verified-data-kernels target/release/data-kernels
cargo run --release --locked --example throughput
```

The CLI checks cover all ten operations: an upstream PNG image decoded to grayscale and composited onto white; an LZ4 compression round-trip with the Rust-computed allocation size; a full XXH32 digest of that file with the Rust finalizer; a DEFLATE stream independently decompressed by zlib; UTF-8 filename bytes; a real FLAC frame header and its transmitted CRC; A-law payload converted from a PCM fixture; binary16 image features; and normal/skippable Zstandard headers. These integration checks are separate from the exhaustive scalar comparison. [Downstream results](evidence/downstream.json)

The throughput example uses four million calls per kernel on an Intel Core i7-14700KF. It measures single-thread warm-cache throughput including input generation and a checksum. The reference run used rustc 1.90.0, GCC 13.3.0, Linux x86-64. Results do not measure full-codec throughput.

## Migration trial

The [public preregistration](https://github.com/ForeverMJ/verified-data-kernels/commit/bedc69278e3068a2b4701844837023683841f60b) fixed the targets, prompts, C oracles, Rust adapters and accept/reject rule. Each slot used a separate pure OpenCode 1.18.33 session with openai/gpt-6.2-sol, no tools, no feedback and at most one service retry in the frozen round.

| Cohort | Outcome |
|---|---|
| Frozen round, 10 scheduled | 7 delivered and passed; service errors/timeouts left 3 slots empty |
| Same-prompt service recovery | All 3 delivered; zlib and Zstandard passed, dr_wav A-law failed |
| First delivered source per upstream | **9/10 accepted** |
| Independent A-law reserves | Three proposals, all accepted. Slots 1 and 2 were byte-identical. Slot 1 ships under the declared selection rule. |
| Release | **10/10 functions passed**, zero verifier rule changes |

At input 0 the first A-law proposal produced **+5504**; upstream produces **−5504**. The unsigned 16-bit transport encoding for −5504 is 60032. The candidate also failed the independent PCM integration. No model was given this counterexample. Seven initial wins, nine accepted first deliveries and ten accepted release functions measure different outcomes. The test deliberately selected small bounded operations; it does not estimate how many full libraries or arbitrary functions an agent can migrate.

[Initial generation](evidence/first-generation.json) · [Service recovery](evidence/recovery-generation.json) · [First delivered verdicts](evidence/first-delivered.json) · [Reserve attempts](evidence/reserve-generation.json) · [Audio selection](evidence/audio-selection.json) · [Rejected source](trial/rejected/alaw.rs)

To repeat generation with an authenticated native OpenCode installation, Bun and a Boulder checkout, first populate the upstream cache with the verifier. Set OPENCODE_BIN to the absolute path to the native executable. Generated code is compiled locally; the provided workers disable model tool calls. Use an isolated build environment for new candidates.

```sh
python3 tools/generate.py ~/.cache/verified-data-kernels /path/to/boulder-swarm new-run
python3 tools/score_batch.py new-run/drafts ~/.cache/verified-data-kernels
```

## Project organization

One repository holds the shared verifier and provenance records. One dependency-free crate offers five public modules. An independently adopted API, different dependency requirements or an independent release cadence can justify a separate crate later. [Ten-library research and repository decision](RESEARCH.md) · [Upstream licensing](NOTICE.md)
