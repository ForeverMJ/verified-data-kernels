# Whole-library migration campaign

The original ten revisions are frozen in `trial/targets.json`. FP16 has a separately published whole-library result. To verify the [FP16 receipt](results/proofs/fp16-host.json), run `python3 whole/audit_fp16.py FP16_PORT_CHECKOUT REPORT_JSON` with the published main and Boulder candidate branches available. The audit checks Git provenance, the generated source digest, the rejected mutation and the recorded upstream, downstream and exhaustive test results. The ledger records separately which rows passed native whole-library substitution and which passed whole-domain equivalence. See [status](results/status.json), [per-attempt receipts](results/receipts) and [candidate source](results/candidates).

The Linux x86-64 inventories match exported functions to GCC declarations from the selected headers. They also record additional function and data exports for review. Public macros, extended build modes and ABI layout obligations need separate checks. A family's sampled differential pass does not establish equivalence over arbitrary inputs or a complete library.

## Native replacement results

Eight of the ten pinned libraries currently pass native replacement on Linux x86-64. The FLAC candidate passes the upstream and downstream workloads, but its [eight exported decoder status tables](results/libraries/flac/evidence/decoder-permissions-counterexample.json) have different loaded permissions. Boulder repaired the dr_wav FourCC mismatch, and the repaired binary passed the original integration suite and the [symbolic identifier checks](results/libraries/alaw/evidence/identifier-proof.json). Two frame queries on that dr_wav binary fail when the output points to the queried field. [Native counterexample](results/libraries/alaw/evidence/query-alias-counterexample.json) and [symbolic check](results/libraries/alaw/evidence/query-proof-before-repair.json). FP16 has whole-library equivalence over its declared domain. The [ledger](results/status.json) records the proof boundary for each library.

The [Zstandard replacement](results/libraries/zstd) links 35 receipt-verified Boulder modules and replaces 31 upstream objects. The standalone shared library with 186 function exports reproduced the binary tested by the upstream CLI and libarchive. Its [qualification report](results/libraries/zstd/evidence/qualification.json) includes 11 upstream CLI tests, three byte-identical libarchive outputs, both parameter-bound queries over every 32-bit ID, and all 1,842,204 frames for inputs of zero through two bytes at compression levels −5 through 22. General equivalence for arbitrary streams and API call sequences remains open.

## Reproduce

Use a durable working directory outside the source repository, with Rust 1.90, CMake 3.31, GCC, GNU binutils, Bun, bubblewrap, and Python 3. Supply a pinned Git cache containing each original repository under its upstream name. The baseline builder uses Git archives at the recorded commit. Supply a checkout of ForeverMJ/boulder-swarm at 518397f17cb5ec217bee6542298226d52d8700e0 with its Bun dependencies installed. OpenCode requires an authenticated OpenAI subscription.

```sh
python3 whole/baseline.py "$GIT_CACHE" "$RUN_ROOT/baselines"
python3 whole/inventory.py "$RUN_ROOT/baselines" "$RUN_ROOT/inventory"
export RUST_TOOLCHAIN=/absolute/path/to/rust-toolchain
export OPENCODE_BIN=/absolute/path/to/native/opencode
bun whole/run.ts "$BOULDER" "$RUN_ROOT/baselines" "$RUN_ROOT/jobs"
python3 whole/ledger.py "$RUN_ROOT/jobs" whole/results
```

To limit a recovery run, append `families` followed by the desired target keys. Use a fresh jobs directory. The ledger preserves earlier receipts. Workers generate source as text with tools denied. Boulder dispatches each family, supervises up to three ten-minute rounds and gates the Git merge on an independent comparison with the pinned C shared object. Generated code executes inside a disposable, network-isolated mount namespace. The first LZ4 differential corpus uses valid compressed blocks. Keep input and platform scope with the result.

## utf8proc full-library track

Run `bun whole/run.ts "$BOULDER" "$RUN_ROOT/baselines" "$RUN_ROOT/unicode-jobs" utf8proc-full` to request all 31 functions and the data symbol. The seed supplies only immutable Unicode tables extracted using the pinned host ABI. The intermediate gate checks symbols and runs seven unchanged upstream executables.

The additional `utf8proc/qualify.sh` gate adds the three upstream programs that consume the official Unicode 18 test data, a differential sweep over every code point index for specified scalar APIs, and an unchanged netCDF-C dataset writer. It expects the runtime layout in that script. Build netCDF-C at 3a6b1debf1557f07b606ce3653e44f0d711203be as a classic static build with HDF5, DAP, NCZarr, remote functionality, plugins, utilities and tests disabled. The downstream harness removes netCDF's bundled utf8proc object and redirects its two private symbol references to the selected provider. It compares the entire resulting classic dataset to the original build. Variable-length strings and arbitrary callback sequences still require a separate equivalence argument.

## Binary equivalence for three FLAC functions

The [symbolic proof](results/proofs/flac-scalars.json) covers every unsigned argument to the three format predicates in the recorded ELF pair. The checker follows both binaries to their returns, rejects unexplored paths and external calls, then asks the SMT solver whether any input can produce different return bits. It also asks whether a deliberately inverted return bit can differ. This claim concerns the System V x86-64 scalar returns with the original internal function binding.

Use Python with angr 9.2.175, bitstring 4.3.1, pycparser 2.22 and setuptools below 81. Build the recorded candidate with Rust 1.90, then run the proof.

```sh
rustc -O --edition 2021 --crate-type=cdylib whole/results/candidates/flac/lib.rs -o /tmp/libflac-candidate.so
python3 whole/prove_scalars.py "$RUN_ROOT/baselines/flac/original.so" /tmp/libflac-candidate.so /tmp/flac-proof.json
```

The [utf8proc Rust replacement](results/libraries/utf8proc) has passed the complete native substitution gate on Linux x86-64. Its separate symbolic proof covers one UTF-8 decode step, including both the returned byte count and output code point. The universal behavior of variable-length transformations and arbitrary callbacks is still open. The [six PNG function proofs](results/proofs/png-bytes.json) cover every symbolic input value at four specified concrete buffer addresses.

## xxHash full-library track

Pass `xxhash-full` after the normal runner arguments to request all 49 exported symbols. The task supplies the scalar-preprocessed source from the pinned C revision and requires compatibility with caller-owned state. The gate removes the single definition that normally embeds C in the upstream sanity program, links the program externally and runs its 49,948 checks. It also compares the original and replacement versions of the xxhsum command in four modes. A passing suite is one checkpoint in the whole-library campaign.

The [xxHash native replacement](results/libraries/xxhash) also passed 5,984 cross-provider XXH3 state sequences and a distinct downstream. LZ4 built against the replacement produced byte-identical checksummed frames in five cases and decoded the bundled provider's frames and vice versa. Four canonical encoders/decoders and the 128-bit equality function have symbolic checks on the same ELF artifact. XXH32 and XXH64 also agree for all seeds and all byte strings of length zero through three at the recorded addresses.

## dr_wav

Pass `drwav-full` to request the full pinned 94-function host ABI. The worker receives the pinned preprocessed C through stdin when its prompt exceeds the Linux single-argument limit. The initial gate checks every export and compares memory-backed RIFF, Wave64 and RF64 write, seek and conversion results. The separate whisper.cpp harness compiles its real read_wav function with the bundled, pinned and replacement providers, and checks the returned float sequences on file and stdin inputs. Native substitution is only recorded after qualifying a generated library.

## LZ4 block codec

Pass `lz4-block` to generate the 50 exports from lib/lz4.c. The gate compares output from standalone compression, decompression and streaming calls against the pinned upstream shared library. The host replacement also includes the high-compression, frame/file and bundled xxHash modules.

The [dr_wav candidate](results/libraries/alaw) passed the native gate including the pinned whisper.cpp preprocessing client and the upstream decoder and seeking suite on 15 inputs. Six integer readers have a separate binary proof. The [LZ4 block module](results/modules/lz4-block) passed 15,963,340 bytes of differential output. Use `lz4-hc` for the separate 34-function high-compression module.

The block candidate's first byte corpus missed a difference in incomplete decoding. In a mixed build with only the block module substituted, upstream seed 1 passed 229 of 230 tests. Re-generation now also requires the upstream block tests. The [high-compression module](results/modules/lz4-hc) passed the 12-level output comparison and all 230 upstream tests when substituted alone. The remaining LZ4 jobs are `lz4-frame` (46 frame and file exports) and `lz4-hash` (19 bundled xxHash 0.6.5 exports). The four component contracts together cover all 149 exports. `lz4/assemble.py` accepts rustc, the four Rust sources in block/HC/frame/hash order, and an output path. The [assembled replacement](results/libraries/lz4) passed full native qualification. Its two buffer-size functions agreed on all 32-bit inputs.

## stb_image

Use `stb-full` to request the pinned 47-function host interface. The initial gate compares image information and raw 8-bit, 16-bit and float outputs at four requested channel counts. It includes BMP, TGA, JPEG, HDR, PNG and PNM inputs. Wider format coverage, upstream tests and external client substitution are additional acceptance steps.

The stb_image upstream harness checks 106 PNG and PNM fixtures and the callback position. A pinned llama.cpp client compares RGB dimensions and pixels using file and memory inputs. Its bundled stb_image and the pinned C reference differ for the HDR fixture.

Use `zlib-inflate` to request 21 public inflate functions. The gate compares output and public incremental stream state for 27 raw, zlib and gzip streams.

The zlib modules cover the pinned host's 95 functions in six groups: Adler (4), CRC (8), inflate (21), deflate (17), wrappers and utilities (13), and gzip files (32). The shared-object link check also compares symbol versions and data export sizes. The [scalar CRC candidate](results/modules/zlib-crc) passed 1,900 API comparisons and matched all 256 table entries. Its [binary proof](results/modules/zlib-crc/proof.json) covers both complete 64-bit CRC arguments for the four recorded combination operators. Integration with the pinned zutil configuration additionally needs the hardware CRC path and its build flag. The initial scalar candidate is a component checkpoint.

The [local-binding recheck](results/receipts-local-binding.json) repeated all nine first-family suites with GNU deep binding to prevent a system library already loaded by Python from handling calls inside the pinned reference.

The [four-module zlib build](results/modules/zlib-four-module-check.json) links Rust implementations of the encoder, gzip file API, CRC with hardware support, and wrappers/utilities. The inflater and Adler checksum in this build come from the pinned C baseline. Its 95 function exports, symbol versions and two data objects matched the reference. The pinned zlib example produced identical output, and the same externally linked libpng pngtest client regenerated three PNG files byte-for-byte. The initial wrappers gate omitted two hidden checksum-module dependencies. Supplying those C companion modules allowed the original generated source to pass the [corrected gate](results/modules/zlib-wrappers/recheck.json).

Use `flac-format` to request libFLAC's format.c implementation. The gate checks 15 module functions (10 public), 80 data objects and 175 checks from the upstream format test.

For a large candidate already generated by Boulder, set `MIGRATION_REPAIR_ROUND` to its earlier round directory when starting a fresh run of the same profile. The runner verifies the pin, API list, and previous source digest against its receipt, then asks OpenCode for exact text replacements. It checks each match, records both input and output digests, and applies the normal compilation and behavior gate to the complete revised source.

The [five-module check](results/modules/zlib-five-module-check.json) uses the generated SIMD Adler module with the other four Rust modules. This leaves 21 public inflate functions in the C portion. Rebuild with `python3 whole/zlib/build.py /path/to/rustc "$RUN_ROOT/baselines/deflate" /tmp/libz.so.1 --reference-inflate`. Run `python3 whole/zlib/qualify.py "$RUN_ROOT/baselines/deflate" "$RUN_ROOT/baselines/png" /tmp/libz.so.1` to compare this artifact. A [symbolic Adler check](results/modules/zlib-adler-host/integrated-proof.json) applies to this same shared object.

The [complete zlib host replacement](results/libraries/deflate) passed native qualification using all six generated Rust modules. Exact ELF versions, 95 functions and two data objects were checked. The same binary passed the upstream example, libpng PNG round trips, CPython streaming state-copy and dictionary checks, and bounded Adler and CRC proofs.

## libFLAC format, libpng getters and zstd common modules

Use the final argument `flac-format`, `png-get` or `zstd-common` with the Boulder runner and a separate, fresh output directory for each job. Each profile replaces an upstream translation unit or a related group. Their acceptance counts are module-level.

The [FLAC format module](results/modules/flac-format) includes the generated Rust, its Boulder receipt, a proof for three scalar predicates, and a codec integration result. The integration checker links the Rust module with the 28 remaining pinned C objects. The upstream CLI encodes and decodes 131072 bytes of stereo PCM at levels 0, 5 and 8. Reproduce it with the campaign FLAC baseline and a CLI built from that same pin using CMake options `BUILD_PROGRAMS=ON`, `BUILD_SHARED_LIBS=ON`, `WITH_OGG=OFF` and `INSTALL_MANPAGES=OFF`, target `flacapp`.

```sh
python3 whole/flac/qualify_format.py "$RUN_ROOT/baselines/flac" whole/results/modules/flac-format/lib.rs "$RUST_TOOLCHAIN/bin/rustc" "$CLI_BUILD/src/flac/flac" /tmp/format-integration.json
```

The libpng getter gate links the submitted module into the remaining pinned C code and compares three upstream pngtest round trips. The zstd common gate checks the seven public version and error APIs and the internal error-string function against the pinned C library.

The [libpng getter receipt](results/modules/png-get/boulder.json) records the 82-symbol Rust candidate. Its [versioned integration replay](results/modules/png-get/integration.json) also compares all 271 exported function names and versions in the combined library. The [zstd common receipt](results/modules/zstd-common/boulder.json) records 1051 differential return values. A [binary proof](results/modules/zstd-common/proof.json) checks every 64-bit input to both numeric error queries on the recorded x86-64 shared objects. Reproduce that proof with `whole/zstd/prove_common.py ORIGINAL_SO CANDIDATE_SO REPORT` after building the standalone candidate cdylib with Rust 1.90 and optimization enabled.

The [zstd dictionary module](results/modules/zstd-ddict) replaces all 12 functions in `zstd_ddict.c`. Run `whole/zstd/integrate.py BASELINE RUSTC REPORT` to link both accepted Rust modules with the remaining 28 C objects. The checker compares the 186 exported functions with the original and exercises empty, raw and trained dictionaries through allocated and static handles. The [size proof](results/modules/zstd-ddict/proof.json) covers all 64-bit lengths for each public load mode, including size overflow.

The [libpng getter proof](results/modules/png-get/proof.json) compares 28 getter returns on all 3072 bits of the pinned host's png_info representation at a fixed address, with four combinations of null and non-null png_struct and png_info pointers. The checker rejects reads through png_struct and writes to caller memory. Use `whole/png/prove_get.py ORIGINAL_SO GETTER_SO REPORT` with the same angr toolchain and a Rust getter cdylib. The `png-set` Boulder profile tests the next module together with these Rust getters.

The [FLAC metadata object port](results/modules/flac-metadata) passes the upstream object's 177 checks. Its integration replay links both accepted FLAC modules and invokes the pinned flac and metaflac programs. Supply the metadata Rust source and the built metaflac executable as the last two arguments to `whole/flac/qualify_format.py`. The `flac-iterators` and `flac-bitio` profiles cover the separate file-metadata and native bitstream implementations.

The [PNG setter module](results/modules/png-set) supplies 49 linked functions. Its integration test combines these with the Rust getters, checks the seven pnggetset cases, and compares the three pngtest round trips with the pinned libpng binary. The [five-setter proof](results/modules/png-set/proof.json) compares every final byte of the affected struct over all initial byte values and scalar arguments for the recorded pointer tuples. The benign-errors API requires a valid png_struct. Reproduce with `whole/png/prove_set.py ORIGINAL_SO SETTER_SO REPORT` and the Rust 1.90 optimized setter cdylib.

The [stb_image replacement](results/libraries/stb) passed the native whole-library gate, upstream and downstream checks. The [integrated FLAC result](results/modules/flac-four-module-check.json) links four Rust modules replacing five C objects: format, metadata objects, metadata iterators, bit reader and bit writer. The pinned decoder is the next independent Boulder profile, `flac-decoder`.

The [combined FLAC test](results/modules/flac-integrated.json) names each retained C object and each Rust source digest. The test links the original upstream test_libFLAC main and all its test sources to each implementation. A separately built libsndfile 1.2.2 at 72f6af15e8f85157bd622ed45b979025828b7001 exercises FLAC writing, reading, metadata and random seeks for nine combinations of bit depth and channel count. Build it with external codecs enabled against the pinned FLAC headers and library; the client verifies libFLAC.so.14 in its process mappings.

```sh
python3 whole/flac/integrate.py "$RUN_ROOT/baselines/flac" "$RUST_TOOLCHAIN/bin/rustc" "$SNDFILE_SOURCE" "$SNDFILE_BUILD/libsndfile.so" /tmp/flac-integration.json format metadata iterators bitio
```

The `flac-encoder` and `flac-decoder` profiles cover the two stream APIs. Four additional groups in [remaining.json](flac/remaining.json) cover support routines, framing and fixed prediction, linear prediction and windows, and target-specific SIMD routines. With the previously migrated modules this inventory accounts for every C object in the configured FLAC library. Each additional group must reproduce four encoded streams at levels 0, 3, 5, and 8, including verification of the decoded audio through the encoder's verify mode.

The [libpng object inventory](png/remaining.json) and [Zstandard object inventory](zstd/remaining.json) list the configured units outside the previously accepted getter/setter and common/dictionary modules. Start an individual job by passing the library and group name joined with a hyphen as the final Boulder runner argument. Each libpng group must preserve the 271 versioned public function exports and pass eight upstream invocations, including standard, progressive and transform validation. Each Zstandard group must reproduce six streamed frames over six compression levels and 15 dictionary round trips. The [PNG integration replay](results/modules/png-integrated.json) names the Rust sources and the retained C objects in the same tested shared library. Both inventories are for the pinned Linux x86-64 configuration.

The FLAC [fixed prediction proof](results/modules/flac-framing/proof.json) compares the final 32-bit residual of three machine-code routines for a one-sample output and predictor orders 1 through 4. The preceding samples and current sample are symbolic at the recorded addresses. The [combined codec report](results/modules/flac-integrated.json) records the Rust encoder and decoder tested together through the upstream suite and libsndfile.

The [FLAC native replacement](results/libraries/flac) links all ten Boulder-generated Rust modules with zero upstream library objects. It passes test_libFLAC, the libsndfile replay and the [pinned CLI comparison](results/modules/flac-streams.json) at all nine presets across four PCM and threading configurations. The [SIMD-only counterexamples](results/modules/flac-simd/streams-before-repair.json) and [LPC-only counterexample](results/modules/flac-lpc/streams-before-repair.json) record earlier failures. Boulder repaired both modules using the pinned compiler's floating-point reduction order. The final linked binary passes the [scalar API proofs](results/modules/flac-integrated-scalar-proof.json) and [one-output residual proofs](results/modules/flac-integrated-residual-proof.json) for their recorded domains. Use `flac/integrate.py --artifact PATH` for an intermediate build and `python3 whole/flac/streams.py FLAC_CLI ORIGINAL_SO CANDIDATE_SO REPORT` for the byte comparison. Set `MIGRATION_FLAC_CLI` when running Boulder SIMD or LPC repairs.

The [FreeType replay](results/modules/png-freetype.json) uses FreeType 2.13.3 built with the pinned libpng headers and library. It compares glyph metrics and BGRA pixels for 1,453 color glyphs in Noto Color Emoji. Run `python3 whole/png/downstream.py FREETYPE_SOURCE LIBFREETYPE_SO FONT ORIGINAL_SO CANDIDATE_SO REPORT` on the shared object from the libpng integration test.

The [Zstandard replay](results/modules/zstd-integrated.json) includes entropy coding and Huffman decoding. Set `LIBARCHIVE_INCLUDE` and `ZSTD_LIBARCHIVE` to the actual libarchive headers and shared library, then run `python3 whole/zstd/integrate.py BASELINE RUSTC REPORT common ddict entropy hufread thread decodeblock`. It checks the loaded provider, encoded tar.zst bytes and restored archive entries at compression levels 1, 5 and 16.

Build a standalone candidate using `python3 whole/flac/build.py RUSTC libFLAC.so.14`. Rust 1.90 and the system linker suffice. `whole/flac/qualify.py BASELINE RUSTC SNDFILE_SOURCE LIBSNDFILE FLAC_CLI REPORT` checks the same standalone binary against upstream and downstream clients, 36 encoded streams, and six restricted-domain binary proofs with the angr proof environment.

The seven-module PNG binary passed the [28 getter proofs](results/modules/png-seven-get-proof.json) and [five setter proofs](results/modules/png-seven-set-proof.json). The [extended upstream run](results/modules/png-seven-upstream.json) passed 27 of 38 configured format and color tests, and the C control passed 38. Isolating the Rust reader reproduced the simplified API conversion failure with gray-16-1.8.png. Set `MIGRATION_PNG_COLORCHECK=1` to include the additional upstream color-conversion inputs in the module repair. Replay the broader suite with `python3 whole/png/upstream.py CTEST TEST_BUILD ORIGINAL_SO CANDIDATE_SO REPORT` after building the pinned upstream with PNG_TESTS enabled.

The newer PNG reader passes the two isolated upstream color-conversion checks. The six-module Zstandard binary passed eleven upstream CLI tests covering compression, dictionaries and determinism. Set `ZSTD_TEST_CLI` and `ZSTD_DATAGEN` to the pinned dynamically linked CLI and upstream generator when running the Zstandard integration replay.

After the Boulder reader repair, the eight-module PNG binary passed [all 38 upstream tests in the extended suite](results/modules/png-eight-upstream.json). Its digest also matches the [FreeType color glyph report](results/modules/png-freetype.json). The read transform and read utility C objects remain in this tested build.

`python3 whole/replay_queue.py LIBRARY QUEUE_PREFIX BASELINES RUSTC EVIDENCE` imports newly accepted Boulder products, retains previously repaired sources, builds the combined binary and checks its actual downstream provider. Use `png` with FREETYPE_SOURCE, FREETYPE_LIBRARY, PNG_FONT, CTEST and PNG_TEST_BUILD, or `zstd` with ZSTD_TEST_CLI, ZSTD_DATAGEN, ZSTD_LIBARCHIVE and LIBARCHIVE_INCLUDE. A successful replay creates a directory containing the test evidence and source hashes. Repeated calls reuse a result when the recorded source, tools and inputs match. Failures retain the partial reports and can be replayed with `--retry`.

The eight-module Zstandard integration includes the streaming decoder and namespaced xxHash routines. Its actual binary also passes the [error API proofs](results/modules/zstd-eight-common-proof.json) and the [dictionary allocation size proof](results/modules/zstd-eight-ddict-proof.json). Both use all 64 bits of the size argument.

The [namespaced xxHash conversion proof](results/modules/zstd-eight-canonical-proof.json) compares all possible 32- and 64-bit hash values and canonical buffers at the recorded alignment offsets on that Zstandard binary. Reproduce with `python3 whole/xxhash/prove.py ORIGINAL_SO CANDIDATE_SO REPORT --zstd --canonical-only`.

Use `--qualify` with the queue replay and the angr proof environment to run the final native gate once every configured object is supplied by Rust. The PNG and Zstandard qualification programs reject partial builds, rebuild a standalone shared object from the generated modules, compare its digest with the tested binary and replay the listed symbolic checks. The [whole-library PNG suite](results/modules/png-integrated-upstream.json) exercises the build with all upstream library objects replaced.

The [extended xxHash proof](results/modules/zstd-eight-hash-proof.json) also covers all seeds and every byte sequence of length 0 through 3 for the 32- and 64-bit hash entry points at the recorded addresses. The prover canonicalizes operand order for commutative bit-vector operations before submitting the difference to the SMT solver. Run the same command with `--zstd` alone to include these short-input cases.

FreeType also loaded the [standalone Rust libpng and Rust zlib together](results/modules/png-freetype-rust-zlib.json), rendering the same 1,453 nonempty color glyphs as the pinned C pair. Use the optional `--zlib ORIGINAL_ZLIB_SO RUST_ZLIB_SO` argument with the PNG downstream checker. The [PNG integer conversion proof](results/modules/png-ten-bytes-proof.json) covers six byte-oriented functions on the standalone binary.

The [Zstandard dictionary-training comparison](results/modules/zstd-dicttrain/six-methods.json) checks six published training entry points on 512 samples. It compares all dictionary bytes, returned lengths and selected COVER parameters. The final native gate requires this comparison. After `replay_queue.py --qualify` succeeds, run `python3 whole/package_native.py LIBRARY BASELINE REPLAY_DIRECTORY` to assemble the headers, license, build instructions and qualification evidence for the ledger.

The [decoder size proof](results/modules/zstd-eight-decoder-sizes.json) covers three size queries on the compiled streaming decoder. For `ZSTD_decodingBufferSize_min` the window size and content size vary independently across all 64-bit values. The checker compares return bits and checks path coverage and a deliberately inverted output bit.

The pinned Zstandard main encoder has 8,425 C source lines. The [encoder slice inventory](zstd/encoder-slices.json) assigns every configured function definition to one of 18 groups. The [C control](results/modules/zstd-encoder-c-control.json) compares the recombined C slices against the original unsplit object before Rust generation. The group verifier substitutes one Rust archive and compares it with the unsplit C encoder, and the combined verifier uses all accepted Rust slices together. Intermediate reports list each retained C slice. The final native gate requires an empty list.

Install tree-sitter 0.25.2 and tree-sitter-c 0.24.1 in the environment used to prepare the baseline. Run `python3 whole/zstd/split_encoder.py BASELINES/zstd BASELINES/zstd/encoder-slices`, then `bash whole/zstd/run_encoder.sh BOULDER BASELINES QUEUE_PREFIX LANES`. The parser operates on GCC's configured preprocessor output. The captured host layouts and unresolved companion references accompany each worker's function bodies. Runtime or release builds only need the Rust compiler and linker.

Run `python3 whole/zstd/repair_queue.py BOULDER BASELINES QUEUE_PREFIX REPAIR_PREFIX --watch` to submit exhausted slice jobs with a recorded source to Boulder for focused edits. Repair attempts rerun the original gate before OpenCode receives its diagnostics and retain independent merge receipts.

For the public compression and decompression parameter-bound APIs, the [exhaustive comparison](results/modules/zstd-parameter-bounds.json) checks the error, lower bound and upper bound fields for **every one of the 4,294,967,296 numeric IDs per function**. The tested encoder and decoder implementations were both supplied by Rust. Repeat with `python3 whole/zstd/check_bounds.py BASELINE CANDIDATE_SO REPORT`.

The [short-frame comparison](results/modules/zstd-short-frames.json) enumerated every message of length 0, 1 and 2 at each compression level from −5 through 22. Across 1,842,204 cases the encoded bytes and both cross-decoded payloads matched. The [combined size proof](results/modules/zstd-encoder-decoder-sizes.json) includes every 64-bit input to the Rust encoder's `ZSTD_compressBound`.

The external-sequence client supplies explicit block delimiters and tests both whole-input and extracted-literal APIs at levels 1, 6 and 15. It checks the exact frames against the C control and decodes every frame back to its three input blocks. These six comparisons run in the combined Zstandard gate.
