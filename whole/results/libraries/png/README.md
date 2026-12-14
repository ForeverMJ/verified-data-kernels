# Rust replacement for pnggroup/libpng

Build the Linux x86-64 shared library for upstream commit `0fdef309cc33a24081943c2ae4096950426e0216` with Rust 1.90 and the system linker. Run the following from the repository root.

```sh
python3 whole/png/build.py /path/to/rustc libpng18.so.18
```

The matching headers are in `include/`. The [qualification report](evidence/qualification.json) binds the standalone binary to 10 Boulder-generated modules and the original ELF. Tests exercise upstream image, gamma, color conversion and streaming cases and FreeType color glyph rendering. Symbolic proofs cover 28 getters, five setters and six integer conversion routines in their recorded input domains. Equivalence over arbitrary client inputs and call sequences remains open.
