# zlib host replacement

Six Boulder-generated Rust modules implement the Linux x86-64 shared library at upstream revision `3a4e51569cbdf19726935cd308e69d395d051935`. The build links Rust archives, checks all 95 exported functions and both copyright objects against the pinned ABI, and emits `libz.so.1` with the upstream ELF symbol versions. The package includes the upstream C headers and version map.

Use Rust 1.90 and GNU binutils. From the repository root, after building the pinned references as described in whole/README.md:

```sh
python3 whole/zlib/build.py "$(command -v rustc)" "$RUN_ROOT/baselines/deflate" "$PWD/libz.so.1"
python3 whole/zlib/qualify.py "$RUN_ROOT/baselines/deflate" "$RUN_ROOT/baselines/png" "$PWD/libz.so.1"
```

The qualification script uses the same client executables with each provider. The [receipt](evidence/qualification.json) includes per-suite output hashes, the pinned zlib upstream example, input and output callbacks, bounded custom allocators, all 150 sampled encoder configurations, 27 encoded streams, native libpng output, and CPython compression/decompression with copied states and a preset dictionary.

The [Adler proof](evidence/adler-proof.json) covers all 64-bit initial states for empty and single-byte updates at the listed addresses. The [CRC proof](evidence/crc-proof.json) covers both 64-bit CRC operands for four fixed combination operators. General stream equivalence, arbitrary callback behavior, and other platforms remain open.

The [metadata proof](evidence/metadata-proof.json) covers the version string, the full compile-flags word and the strings returned by `zError` for all 32-bit inputs. It checks the machine code, both feature-helper targets and the error-string table relocations in the qualified shared objects. The default error message and status zero share the same pointer within each provider. The checker also follows the RIP-relative address returned by `get_crc_table` and verifies all 256 immutable table entries against the reflected CRC-32 polynomial. Reproduce with `python3 whole/zlib/prove_metadata.py ORIGINAL_SO CANDIDATE_SO REPORT_JSON` with pyelftools installed.

The [compression bound proof](evidence/compress-bound-proof.json) covers both `compressBound` and `compressBound_z` for every unsigned 64-bit length. It reduces each machine-code body to the same bound including saturation at `UINT64_MAX` and checks local binding of the upstream forwarding function. Run `python3 whole/zlib/prove_compress_bound.py ORIGINAL_SO CANDIDATE_SO REPORT_JSON` with Capstone and pyelftools installed.

The [stream-state replay](evidence/state-queries.json) exercises three wrappers, four compression levels and three output capacities. It compares compressed bytes, flush returns, input and output totals, and the results of `deflatePending` and `deflateUsed` through 36 tuned sessions. It also checks optional output pointers and error returns after `deflateEnd`. It runs as part of the zlib qualification command above.

The [CRC combination recurrence](evidence/crc-combine-proof.json) covers all CRC operands and every 32-bit operator, including zero. It also covers arbitrary high operator bits when the low word is nonzero. Each implementation advances the same 32-bit polynomial recurrence and XORs the same selected terms. A nonzero 64-bit operator with a zero low word exposes a termination difference: the C loop continues and Rust returns the low word of the second CRC. The public header specifies using operators from `crc32_combine_gen`. Run `python3 whole/zlib/prove_crc_recurrence.py ORIGINAL_SO CANDIDATE_SO REPORT_JSON` with pyelftools installed.

The [CRC empty-input proof](evidence/crc-empty-proof.json) checks the release instructions for both public CRC update functions. For every initial CRC, null input returns zero at every length representable by that entry point. Nonnull input of length zero returns the low 32 bits of the initial CRC, zero-extended to unsigned long. Both paths leave caller memory untouched. Reproduce with `python3 whole/zlib/prove_crc_empty.py ORIGINAL_SO CANDIDATE_SO REPORT_JSON` with pyelftools installed.

A [short CRC update client](evidence/crc-short-client.json) checks both public update functions against an independent bit-by-bit polynomial calculation. For five initial CRC values, including values with nonzero upper bits, it covers null and nonnull empty inputs and every possible one- and two-byte message. At lengths three and four it varies each byte independently with the others fixed. Each provider passed 337,930 cases. The client runs in native qualification.

The [CRC generator proof](evidence/crc-generator-proof.json) checks both public generator names on all signed 64-bit lengths. Each length bit selects the same immutable table factor and the same reflected polynomial multiplication in both images. Every result fits in 32 bits. Composing this result with the combination proof above establishes equal returns and termination for `crc32_combine_op(crc1, crc2, crc32_combine_gen(len))` on every length and both full CRC arguments. Run `python3 whole/zlib/prove_crc_generator.py ORIGINAL_SO CANDIDATE_SO REPORT_JSON` with pyelftools installed.

The same proof also checks direct calls to `crc32_combine` and `crc32_combine64` for all signed 64-bit lengths and both unsigned 64-bit CRC inputs. It resolves the C wrapper's two PLT targets and verifies that Rust's inlined loops use the same table and polynomial recurrence. Negative lengths return zero; length zero applies the identity operator before combining the two CRC words.

The [standalone CRC caller](../../../zlib/crc_combine_client.c) runs as a separate process for each provider in qualification. It compares both direct entry points with generator-plus-operator composition on 189 signed lengths and three pairs of CRC inputs. The [native replay receipt](evidence/crc-combine-client.json) records the two image hashes and the digest of the 567 identical output rows.

The [inflate query proof](evidence/inflate-query-proof.json) executes the release instructions for `inflateCodesUsed`, `inflateMark` and `inflateSyncPoint` symbolically. Each implementation also satisfies a shared field-level result specification, including the stored-block and empty-bit-buffer condition for a synchronization point. From matching stream/state memory at corresponding identical addresses, both libraries return the same 64-bit value and read the same address/width pairs, including error paths. The check assumes readable, stable caller memory and a valid return stack. Reproduce with `python3 whole/zlib/prove_inflate_queries.py ORIGINAL_SO CANDIDATE_SO REPORT_JSON` using Capstone, pyelftools and z3-solver.

The same verifier covers `inflateValidate` for every 32-bit check argument. On success, both providers write exactly the two four-byte fields `wrap` and `reqwrap`. For each field, a nonzero check enables bit 2 if the old field is nonzero. Otherwise the function clears bit 2. Invalid streams return the stream error without writes. Every read following a modeled write is checked for disjointness from that write.
