# xxHash host replacement

Boulder dispatched pure OpenCode to implement the pinned xxHash 0.8.5 scalar host API in Rust. The package includes the original public header. To build on Linux x86-64 with Rust 1.90:

```sh
rustc --edition=2021 -O --crate-type=cdylib src/lib.rs -o libxxhash.so
```

Link callers to the shared library and use the normal external-linking mode of xxhash.h. The upstream header's inline implementation mode embeds C in the caller.

The release candidate provides 49 exported functions. Its native checks cover the official sanity vectors, mixed-provider XXH3 state handling, four xxhsum modes and an LZ4 compression/decompression client. Eleven functions have binary-level symbolic equivalence results, including both canonical conversions of all 128-bit hash values at each of 16 address alignments. XXH32_reset and XXH64_reset preserve the C return code and the entire resulting state for any seed and initial state at the tested address. XXH32 and XXH64 cover all seeds and input bytes for lengths zero through three at the recorded addresses. General hash equivalence over arbitrary byte strings, streaming histories and other target ABIs remains open. See [qualification](evidence/qualification.json) and [symbolic results](evidence/canonical-proof.json).

From this package directory, `cargo build --release --locked` also builds a Rust rlib, a static archive and a Linux shared library. To substitute the shared library for an existing binary, copy `target/release/libxxhash.so` to a separate directory as `libxxhash.so.0` and launch the binary with that directory in `LD_LIBRARY_PATH`. The header is in `include/`. The [Cargo release proof](evidence/cargo-release-proof.json) records a separate check of the release binary and its digest.
