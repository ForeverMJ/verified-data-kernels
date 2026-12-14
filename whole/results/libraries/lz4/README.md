# LZ4 host replacement

Boulder dispatched pure OpenCode to implement the four modules in Rust. The pinned Linux x86-64 build exports 149 functions, including the bundled xxHash 0.6.5 functions. Build from the repository root with Bash and Rust 1.90.

```sh
python3 whole/lz4/assemble.py "$(command -v rustc)" \
  whole/results/modules/lz4-{block,hc,frame,hash}/lib.rs "$PWD/liblz4.so.1"
ln -sf liblz4.so.1 liblz4.so
```

Use the included headers for new C clients. Existing Linux clients requesting liblz4.so.1 can load the replacement through LD_LIBRARY_PATH. Other ABIs and configurations require separate qualification.

The [qualification receipt](evidence/qualification.json) identifies the original and candidate binaries. Four differential suites compared compressed bytes, state observations and decoded output. All 230 pinned upstream tests passed with seeds 1 and 1027. A zstd CLI loaded each library, produced identical frames and cross-decoded five cases. Both buffer-size functions agreed for every 32-bit argument. The [symbolic check](evidence/ring-proof.json) also covers the decoder ring-buffer size. Equivalence for arbitrary compressed data and streaming histories remains open.

To reproduce the zstd substitution, build zstd revision 2a704a1c0f13a427081651d3e0e1380adbab3999. Set BASE to the LZ4 baseline produced by whole/baseline.py, ZSTD to the zstd checkout and BUILD to a private build directory, all as absolute paths.

```sh
mkdir -p "$BUILD/reference"
cp "$BASE/original.so" "$BUILD/reference/liblz4.so"
make -C "$ZSTD/programs" -j4 zstd-release HAVE_LZ4=1 HAVE_ZLIB=0 HAVE_LZMA=0 \
  CPPFLAGS="-I$BASE/original/lib -DZSTD_LZ4COMPRESS -DZSTD_LZ4DECOMPRESS" \
  LZ4LD="-L$BUILD/reference -llz4"
python3 whole/lz4/qualify.py "$BASE" "$PWD/liblz4.so.1" "$ZSTD/programs/zstd"
```
