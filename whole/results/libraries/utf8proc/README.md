# utf8proc host replacement

Boulder generated the executable logic in src/lib.rs through pure OpenCode. The immutable tables in src/tables.rs were exported from the pinned database with the Linux x86-64 property ABI. The original header and license are included. Build on Linux x86-64 with Rust 1.90:

```sh
rustc --edition=2021 -Awarnings -O --crate-type=cdylib src/lib.rs -o libutf8proc.so
```

C callers use include/utf8proc.h and link the resulting shared library explicitly. The published proof compares utf8proc_iterate's return and output code point for all prefix and length bits at two fixed, disjoint addresses. Further tests cover normalization, grapheme boundaries, case mappings, custom mappings, properties and netCDF classic dataset output. Arbitrary strings, arbitrary user callbacks, pointer aliasing, allocator-failure behavior and other target ABIs are outside the claim of universal equivalence. See evidence/qualification.json for the tested scope and the separate proof receipt.
