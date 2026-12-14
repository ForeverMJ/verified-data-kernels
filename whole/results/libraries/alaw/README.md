# dr_wav host replacement

The historical campaign key is `alaw`. This package implements the 94 exported functions of the pinned dr_wav host configuration. Build the shared library on Linux x86-64 with Rust 1.90.

```sh
rustc --edition=2021 -O --crate-type=cdylib src/lib.rs -o libdrwav.so
```

Compile clients with the included dr_wav.h in external-linkage mode and link libdrwav.so. The [qualification record](evidence/qualification.json) covers memory round trips, decoding and seeking in 15 WAV files, plus four whisper.cpp file/stdin preprocessing comparisons. WAV samples include integer PCM, floating point, A-law, mu-law and two ADPCM encodings. The [Boulder receipt](evidence/boulder.json) identifies the generation model and hashes. Universal file, metadata and callback behavior remains open.

The [binary proof](evidence/integer-proof.json) covers the six signed and unsigned 16-, 32- and 64-bit little-endian readers, for every input value at the listed addresses. The proof uses the same Rust shared object as the downstream test.
