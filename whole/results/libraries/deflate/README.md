# zlib host replacement

Six Boulder-generated Rust modules implement the Linux x86-64 shared library at upstream revision `3a4e51569cbdf19726935cd308e69d395d051935`. The build links Rust archives, checks all 95 exported functions and both copyright objects against the pinned ABI, and emits `libz.so.1` with the upstream ELF symbol versions. The package includes the upstream C headers and version map.

Use Rust 1.90 and GNU binutils. From the repository root, after building the pinned references as described in whole/README.md:

```sh
python3 whole/zlib/build.py "$(command -v rustc)" "$RUN_ROOT/baselines/deflate" "$PWD/libz.so.1"
python3 whole/zlib/qualify.py "$RUN_ROOT/baselines/deflate" "$RUN_ROOT/baselines/png" "$PWD/libz.so.1"
```

The qualification script uses the same client executables with each provider. The [receipt](evidence/qualification.json) includes per-suite output hashes, the pinned zlib upstream example, input and output callbacks, bounded custom allocators, all 150 sampled encoder configurations, 27 encoded streams, native libpng output, and CPython compression/decompression with copied states and a preset dictionary.

The [Adler proof](evidence/adler-proof.json) covers all 64-bit initial states for empty and single-byte updates at the listed addresses. The [CRC proof](evidence/crc-proof.json) covers both 64-bit CRC operands for four fixed combination operators. General stream equivalence, arbitrary callback behavior, and other platforms remain open.
