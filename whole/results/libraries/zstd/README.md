# Rust replacement for facebook/zstd

Build the Linux x86-64 shared library for upstream commit `2a704a1c0f13a427081651d3e0e1380adbab3999` with Rust 1.90 and the system linker. Run the following from the repository root.

```sh
python3 whole/zstd/build.py /path/to/rustc libzstd.so.1
```

The matching headers are in `include/`. The [qualification report](evidence/qualification.json) binds the standalone binary to 35 Boulder-generated modules and the original ELF. Tests compare streamed frames and dictionaries and run the upstream CLI and libarchive clients. Symbolic proofs cover error APIs, decoder and dictionary sizing, the encoder bound and namespaced hash operations in their recorded input domains. Equivalence over arbitrary client inputs and call sequences remains open.
