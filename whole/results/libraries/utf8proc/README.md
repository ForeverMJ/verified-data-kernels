# utf8proc host replacement

Boulder generated the executable logic in src/lib.rs through pure OpenCode. The immutable tables in src/tables.rs were exported from the pinned database with the Linux x86-64 property ABI. The original header and license are included. Build on Linux x86-64 with Rust 1.90:

```sh
rustc --edition=2021 -Awarnings -O --crate-type=cdylib src/lib.rs -o libutf8proc.so
```

C callers use include/utf8proc.h and link the resulting shared library explicitly. The published proof compares utf8proc_iterate's return and output code point for all prefix and length bits at two fixed, disjoint addresses. Further tests cover normalization, grapheme boundaries, case mappings, custom mappings, properties and netCDF classic dataset output. Arbitrary strings, arbitrary user callbacks, pointer aliasing, allocator-failure behavior and other target ABIs are outside the claim of universal equivalence. See evidence/qualification.json for the tested scope and the separate proof receipt.

From this package directory, `cargo build --release --locked` also builds a Rust rlib, a static archive and a Linux shared library. To substitute the shared library for an existing binary, copy `target/release/libutf8proc.so` to a separate directory as `libutf8proc.so.3` and launch the binary with that directory in `LD_LIBRARY_PATH`. The header is in `include/`. The [Cargo release proof](evidence/cargo-release-proof.json) records a separate check of the release binary and its digest.
