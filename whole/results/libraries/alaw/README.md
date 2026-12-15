# dr_wav host replacement

The historical campaign key is `alaw`. This package implements the 94 exported functions of the pinned dr_wav host configuration. Build the shared library on Linux x86-64 with Rust 1.90.

```sh
rustc --edition=2021 -O --crate-type=cdylib src/lib.rs -o libdrwav.so
```

Compile clients with the included dr_wav.h in external-linkage mode and link libdrwav.so. The [qualification record](evidence/qualification.json) covers memory round trips, decoding and seeking in 15 WAV files, plus four whisper.cpp file/stdin preprocessing comparisons. WAV samples include integer PCM, floating point, A-law, mu-law and two ADPCM encodings. The [Boulder receipt](evidence/boulder.json) identifies the generation model and hashes. Universal file, metadata and callback behavior remains open.

The [binary proof](evidence/integer-proof.json) covers the six signed and unsigned 16-, 32- and 64-bit little-endian readers, for every input value at the listed addresses. The proof uses the same Rust shared object as the downstream test.

The [FourCC counterexample](evidence/fourcc-counterexample.json) records a mismatch in the published candidate. For two separate four-byte objects containing `80 41 42 43`, the original returns zero and this candidate returns one. On the pinned host, C promotes the second operand from signed `char` and the first from unsigned bytes. The updated Boulder gate checks all 65,536 byte pairs at each of the four positions while keeping the other three bytes equal. The earlier native qualification predates this regression check.

The [identifier proof](evidence/identifier-proof-before-repair.json) compares the two ELF predicates with the C integer-promotion rules using symbolic pointers and bytes. Both GUID implementations return the same result over all pairs of 16-byte GUIDs. For FourCC, the solver independently finds a high-bit mismatch. Run `python3 whole/drwav/prove_identifiers.py ORIGINAL_SO CANDIDATE_SO REPORT_JSON`; a difference writes the report and returns exit code 1.
