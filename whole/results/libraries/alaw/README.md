# dr_wav host replacement

The historical campaign key is `alaw`. This package implements the 94 exported functions of the pinned dr_wav host configuration. Build the shared library on Linux x86-64 with Rust 1.90.

```sh
rustc --edition=2021 -O --crate-type=cdylib src/lib.rs -o libdrwav.so
```

Compile clients with the included dr_wav.h in external-linkage mode and link libdrwav.so. The [qualification record](evidence/qualification.json) covers memory round trips, decoding and seeking in 15 WAV files, plus four whisper.cpp file/stdin preprocessing comparisons. WAV samples include integer PCM, floating point, A-law, mu-law and two ADPCM encodings. The [Boulder receipt](evidence/boulder.json) identifies the generation model and hashes. Universal file, metadata and callback behavior remains open.

A [frame-query counterexample](evidence/query-alias-counterexample.json) failed on an earlier candidate. With an initialized reader, passing the address of its frame-count or cursor field as the query output is valid. C clears the output before reading the field. The earlier Rust candidate returned the previous field value. The normal Boulder gate exercises both calls in the round-trip client. The release qualification also symbolically executes the compiled query instructions over arbitrary aligned addresses, nullable arguments and arbitrary initial memory. The [pre-repair binary proof](evidence/query-proof-before-repair.json) passes for C and finds a nonzero aliased field for each Rust function.

The [sample conversion replay](evidence/sample-codes.json) compares every 8-, 16- and 24-bit input code across 14 exported converters. It checks exact output bytes for ascending input codes in disjoint buffers, including the floating-point outputs. Arbitrary lengths, sample order and aliasing require separate checks.

The [binary proof](evidence/integer-proof.json) covers the six signed and unsigned 16-, 32- and 64-bit little-endian readers, for every input value at the listed addresses. The [instruction certificate](evidence/reader-code.json) extends those six results to every valid address and alignment. It checks the load width, return instruction and any jump through the original library’s procedure linkage table. The same certificate checks the float reader for every 32-bit representation, including NaN payloads and signed zero. It also follows every branch of the format-tag accessor, including the null result and the little-endian subformat load for extensible WAV. Both checks use the same Rust shared object as the downstream test.

The first build returned one for two separate FourCC objects containing `80 41 42 43`. The original C returns zero because it promotes the second operand from signed `char`. Boulder repaired the Rust function in one round. The regression suite checks all 65,536 byte pairs at each position with the other three bytes held equal. [Original counterexample](evidence/fourcc-counterexample.json) · [Initial generation receipt](evidence/initial-boulder.json)

The symbolic check covers every pair of FourCCs and every pair of GUIDs at the addresses described in the report. It checks the 32-bit return value and caller-visible writes on both compiled libraries. [Before repair](evidence/identifier-proof-before-repair.json) · [After repair](evidence/identifier-proof.json)

The [state accessor certificate](evidence/state-accessors.json) checks the complete instructions of three exports. The version outputs preserve C store order even when the three output pointers alias. The version string points to stable read-only bytes. Metadata ownership transfer returns the original pointer and clears exactly the pointer and count fields.

The [frame-query proof](evidence/query-proof.json) checks both return values and final caller memory at arbitrary valid aligned addresses, including an output pointing to the queried field. The [previous binary](evidence/query-proof-before-repair.json) failed in that case. The repair passed the 15-file upstream corpus and all four whisper.cpp workloads on the same rebuilt binary.

The [write-size corpus](evidence/write-sizes.json) compares return values for 40,410 metadata-free cases, including the RIFF saturation threshold and binary64 rounding boundaries. The [floating-point environment regression](evidence/write-size-fenv-counterexample.json) records the earlier candidate setting a spurious exception flag. The current candidate matches C on all [96 floating-point environment cases](evidence/write-size-env.txt), including caller rounding modes, preset exception flags and fractional byte counts. The native gate also checks 216 metadata sizes across RIFF, RF64 and W64.

The [W64 instruction proof](evidence/w64-size-proof.json) covers the complete return and floating-point status of `drwav_target_write_size_bytes` for every nonnegative frame count and intermediate product in the defined signed domain. It follows both ELF paths for a valid W64 format under all four rounding modes, with masked exceptions and arbitrary initial sticky flags. W64 ignores metadata. The other container branches require separate proofs. Replay with `python3 whole/drwav/prove_w64_size.py ORIGINAL_SO RUST_SO REPORT_JSON` using Capstone and pyelftools.

Run `bash whole/drwav/qualify_release.sh RUNTIME BOULDER_JOB OUTPUT_DIRECTORY` to build the merged source once and replay the native, upstream, downstream and symbolic checks on the same binary. The output directory must exist.
