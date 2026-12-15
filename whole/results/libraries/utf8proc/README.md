# utf8proc host replacement

Boulder generated the executable logic in src/lib.rs through pure OpenCode. The immutable tables in src/tables.rs were exported from the pinned database with the Linux x86-64 property ABI. The original header and license are included. Build on Linux x86-64 with Rust 1.90:

```sh
rustc --edition=2021 -Awarnings -O --crate-type=cdylib src/lib.rs -o libutf8proc.so
```

C callers use include/utf8proc.h and link the resulting shared library explicitly. The published proof compares utf8proc_iterate's return and output code point for all prefix and length bits at two fixed, disjoint addresses. Further tests cover normalization, grapheme boundaries, case mappings, custom mappings, properties and netCDF classic dataset output. Arbitrary strings, arbitrary user callbacks, pointer aliasing, allocator-failure behavior and other target ABIs are outside the claim of universal equivalence. See evidence/qualification.json for the tested scope and the separate proof receipt.

From this package directory, `cargo build --release --locked` also builds a Rust rlib, a static archive and a Linux shared library. To substitute the shared library for an existing binary, copy `target/release/libutf8proc.so` to a separate directory as `libutf8proc.so.3` and launch the binary with that directory in `LD_LIBRARY_PATH`. The header is in `include/`. The [Cargo release proof](evidence/cargo-release-proof.json) records a separate check of the release binary and its digest.

The [encoding proof](evidence/encode-proof.json) checks the Cargo release against the pinned C binary for every signed 32-bit code point. It compares the validity predicate and the encoder's signed return length and all four destination bytes, allowing arbitrary initial contents at a fixed valid address. With the symbolic checker dependencies installed, reproduce it with `python3 whole/utf8proc/prove_encode.py ORIGINAL_SO CARGO_RELEASE_SO REPORT_JSON` from the repository root.

The [metadata proof](evidence/metadata-proof.json) checks the two version functions, the error string selected for every 64-bit argument, and every byte of the exported UTF-8 class table on the Cargo release. Both providers return stable addresses for their own immutable strings. The checker decodes the branch, jump or offset table, and return paths in the actual AMD64 images. Reproduce with `python3 whole/utf8proc/prove_metadata.py ORIGINAL_SO CARGO_RELEASE_SO REPORT_JSON` with pyelftools installed.

The [property lookup proof](evidence/property-proof.json) covers every signed 32-bit input to `utf8proc_get_property`. The checker follows the compiled lookup and ELF relocations, verifies both index tables, checks the Rust bounds and compares all 8,555 immutable 24-byte records. Both providers select the same record, including record zero for inputs outside the Unicode range. Returned pointers preserve equality between calls and offsets within their respective tables. Reproduce with `python3 whole/utf8proc/prove_property.py ORIGINAL_SO CARGO_RELEASE_SO REPORT_JSON` with pyelftools installed.

The same property proof checks three public query results for every 32-bit code point. With local library binding, the C wrappers call the verified property function and Rust inlines the same lookup. Both read the signed category at byte offset zero, width from bits 4–5 of byte 20, and ambiguous width from bit 6 of byte 20. The Rust width function reads four bytes at offset 20 and masks the result; the complete read stays inside the verified 24-byte record.

The property proof also covers `utf8proc_category_string` for all signed 32-bit inputs. It checks that each of the 8,555 records has a category in the range 0 through 29, follows both compiled functions to their immutable name tables, and compares all 90 bytes including the terminators. The returned pointer in either library is its table base plus three times the same category, preserving pointer equality between calls.

The same checker covers `utf8proc_tolower`, `utf8proc_toupper` and `utf8proc_totitle` for every 32-bit input. Each C and Rust entry selects the same 16-bit property field. The checker follows both providers to the sequence table, compares every word and verifies bounds for every reachable one- or two-word mapping. With the sentinel field both entries return the original input. This result concerns single-code-point case conversion. String case folding uses a separate decomposition path.

For recursive normalization, the checker decodes every case-folding and decomposition sequence referenced by the 8,555 property records. It checks sequence reads and surrogate pairs and follows each decoded code point back to its property record. The resulting graph contains 5,265 distinct sequences and is acyclic even when either mapping may be chosen at each step. A path uses at most four mapping steps, and a fully expanded tree has at most 18 leaves. These bounds apply to the sequence tables. Hangul, punctuation lumping, grapheme markers, caller buffers and the compiled recursive control flow require separate checks.

The [single-code-point buffer replay](evidence/decomposition-buffers.json) exercises every input from U+0000 through U+10FFFF in five option combinations, including compatibility decomposition with case folding and grapheme markers. Starting with boundary state zero, it compares the sizing query and all capacities from zero through the required length plus one. It compares returned lengths, final state and the entire initialized destination region including guards. For a short buffer the public API permits unspecified contents; the replay records the observed byte agreement of these builds. Reproduce on glibc Linux from the repository root:

```sh
cc -O2 -std=gnu11 -Iwhole/results/libraries/utf8proc/include whole/utf8proc/decomposition_buffers.c -ldl -o /tmp/utf8proc-buffers
/tmp/utf8proc-buffers ORIGINAL_SO CARGO_RELEASE_SO
```

The [grapheme state replay](evidence/grapheme-states.json) selects one code point for each of the 19 observed combinations of grapheme boundary class and Indic conjunct class. Starting from state zero, the checker repeatedly calls the two release binaries with every representative pair at each newly reached state until the set closes. Both providers agree on all 9,025 transitions across 25 states, including the boundary decision and next state. Their stateless and null-state calls also agree on all 361 pairs. This covers arbitrary-length streams over the representative alphabet. Extending the result to other code points requires showing that both compiled entry points depend on exactly the selected property fields. Reproduce with `python3 whole/utf8proc/grapheme_states.py ORIGINAL_SO CARGO_RELEASE_SO REPORT_JSON` on glibc Linux with pyelftools.
