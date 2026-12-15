# Rust libFLAC for Linux x86-64

The ten generated Rust modules implement the native library at xiph/flac commit `59fa3402cb19b6b7c85b916f138cfb03c7b27504` in the campaign's pinned configuration. The [build script](../../../flac/build.py) verifies the source hashes in their Boulder receipts. Run the following command from the repository root with Rust 1.90, GNU cc and binutils.

```sh
python3 whole/flac/build.py /path/to/rustc libFLAC.so.14
```

The shared object exports 209 functions and 97 data symbols. The matching C headers are under `include/FLAC`. Native clients may use the resulting shared library through the libFLAC.so.14 SONAME.

The [qualification report](evidence/qualification.json) binds each check to the binary digest. It includes the upstream libFLAC test executable, nine libsndfile write/read/seek combinations and a byte-for-byte comparison of 36 compressed streams and their decoded PCM. The symbolic results cover three scalar format predicates over their complete 32-bit argument domains and three fixed-prediction routines for one output word at orders one through four. Equivalence over arbitrary streams, callback sequences, thread schedules and other builds remains open.

The [loaded data comparison](evidence/data-exports.json) checks the same Rust binary as native qualification. All 97 data exports have matching symbol sizes and initial values, including the strings reached through exported pointer tables. Eight decoder status-string tables declared const in the public header reside in writable pages in Rust and read-only pages in C. The receipt lists each affected symbol. Full mapping-permission parity remains open. Reproduce with `python3 whole/compare_data_exports.py whole/inventory/flac.json ORIGINAL_SO CANDIDATE_SO REPORT_JSON`.

The [public codec suite](evidence/shared-codecs.json) links one upstream decoder and encoder test executable to the libFLAC.so.14 SONAME. At runtime the checker verifies the loaded library path for each provider. The C and Rust runs both pass the 590 upstream checks and produce identical output. Reproduce with `python3 whole/flac/shared_codecs.py BASELINE_DIRECTORY CANDIDATE_SO REPORT_JSON`. Release qualification repeats this check on the newly built library.
