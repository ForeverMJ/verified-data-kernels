# xxHash whole-library equivalence audit

Pinned scalar Linux AMD64 external ABI. Candidate ELF SHA-256 `c181daf053e61d940dde41712063336d959dfc058d11b3d5f3904f27e03231d9`. All 49 function names come from the [inventory](../../../inventory/xxhash.json). This index identifies relevant evidence and its limits. Whole-library acceptance is open.

A [subsequent Boulder candidate](state-input-repair/candidate.rs) fixes the two recorded counterexamples. Its [native replay](state-input-repair/native.json) covers all 58,368 enumerated state-backed layouts, the upstream suite and five LZ4 workloads. Its [symbolic update proof](state-input-repair/state-input-proof.json) compares the full status and state across four layouts with symbolic initial bytes. The table below remains bound to the earlier ELF. Rebuild the new candidate by substituting its source for `src/lib.rs` in a separate copy of this Cargo package and running `cargo build --release --locked` with Rust 1.90.

| Export | Current scope or gap | Evidence |
|---|---|---|
| `XXH128` | Short and long paths; apply each report’s input and key address/size bounds. | [repaired-oneshot3-short](evidence/repaired-oneshot3-short.json), [repaired-long-seed-hash](evidence/repaired-long-seed-hash.json), [repaired-long-nonzero128](evidence/repaired-long-nonzero128.json) |
| `XXH128_canonicalFromHash` | ABI address and state preconditions in linked proof. | [repaired-abi-addresses](evidence/repaired-abi-addresses.json) |
| `XXH128_cmp` | Comparison under operand preconditions; check prior proof and leaf transfer. | [release-compare128](evidence/release-compare128.json), [repaired-leaves](evidence/repaired-leaves.json) |
| `XXH128_hashFromCanonical` | ABI address and state preconditions in linked proof. | [repaired-abi-addresses](evidence/repaired-abi-addresses.json) |
| `XXH128_isEqual` | Comparison under operand preconditions; check prior proof and leaf transfer. | [cargo-release-proof](evidence/cargo-release-proof.json), [repaired-leaves](evidence/repaired-leaves.json) |
| `XXH32` | Valid input domain; earlier proof transferred via identical leaf code. | [release-stripe32](evidence/release-stripe32.json), [repaired-leaves](evidence/repaired-leaves.json) |
| `XXH32_canonicalFromHash` | ABI address and state preconditions in linked proof. | [repaired-abi-addresses](evidence/repaired-abi-addresses.json) |
| `XXH32_copyState` | Aligned disjoint states. Track embedded key pointers across later calls. | [repaired-copy-addresses](evidence/repaired-copy-addresses.json) |
| `XXH32_createState` | Under the allocator contract, including failure or null release where applicable. | [repaired-allocator](evidence/repaired-allocator.json) |
| `XXH32_digest` | Valid state under the recorded count, key and buffer invariants; requires preservation by every legal update. | [repaired-digest32](evidence/repaired-digest32.json) |
| `XXH32_freeState` | Under the allocator contract, including failure or null release where applicable. | [repaired-allocator](evidence/repaired-allocator.json) |
| `XXH32_hashFromCanonical` | ABI address and state preconditions in linked proof. | [repaired-abi-addresses](evidence/repaired-abi-addresses.json) |
| `XXH32_reset` | ABI address and state preconditions in linked proof. | [repaired-abi-addresses](evidence/repaired-abi-addresses.json) |
| `XXH32_update` | Contradicted for state-backed input; disjoint input has a separate proof. | [state-input-counterexample](evidence/state-input-counterexample.json), [repaired-aligned-update](evidence/repaired-aligned-update.json) |
| `XXH3_128bits` | Short and long paths; apply each report’s input and key address/size bounds. | [repaired-oneshot3-short](evidence/repaired-oneshot3-short.json), [repaired-long-plain128](evidence/repaired-long-plain128.json) |
| `XXH3_128bits_digest` | Valid state under the recorded count, key and buffer invariants; requires preservation by every legal update. | [repaired-digest-partition](evidence/repaired-digest-partition.json) |
| `XXH3_128bits_reset` | Reset and key generation under the recorded alignment, key and initial-state assumptions. | [repaired-reset3](evidence/repaired-reset3.json) |
| `XXH3_128bits_reset_withSecret` | Reset and key generation under the recorded alignment, key and initial-state assumptions. | [repaired-reset3](evidence/repaired-reset3.json) |
| `XXH3_128bits_reset_withSecretandSeed` | Reset and key generation under the recorded alignment, key and initial-state assumptions. | [repaired-reset3](evidence/repaired-reset3.json) |
| `XXH3_128bits_reset_withSeed` | Reset and key generation under the recorded alignment, key and initial-state assumptions. | [repaired-reset3](evidence/repaired-reset3.json) |
| `XXH3_128bits_update` | Buffered and stripe paths under the recorded state and disjoint-range assumptions. Audit legal aliases. | [repaired-update-partition](evidence/repaired-update-partition.json) |
| `XXH3_128bits_withSecret` | Short and long paths; apply each report’s input and key address/size bounds. | [repaired-oneshot3-short](evidence/repaired-oneshot3-short.json), [repaired-long-external-hash](evidence/repaired-long-external-hash.json) |
| `XXH3_128bits_withSecretandSeed` | Short and long paths; apply each report’s input and key address/size bounds. | [repaired-oneshot3-short](evidence/repaired-oneshot3-short.json), [repaired-long-external-hash](evidence/repaired-long-external-hash.json) |
| `XXH3_128bits_withSeed` | Short and long paths; apply each report’s input and key address/size bounds. | [repaired-oneshot3-short](evidence/repaired-oneshot3-short.json), [repaired-long-seed-hash](evidence/repaired-long-seed-hash.json), [repaired-long-nonzero128](evidence/repaired-long-nonzero128.json) |
| `XXH3_64bits` | Short and long paths; apply each report’s input and key address/size bounds. | [repaired-oneshot3-short](evidence/repaired-oneshot3-short.json), [repaired-long-plain64](evidence/repaired-long-plain64.json) |
| `XXH3_64bits_digest` | Valid state under the recorded count, key and buffer invariants; requires preservation by every legal update. | [repaired-digest-partition](evidence/repaired-digest-partition.json) |
| `XXH3_64bits_reset` | Reset and key generation under the recorded alignment, key and initial-state assumptions. | [repaired-reset3](evidence/repaired-reset3.json) |
| `XXH3_64bits_reset_withSecret` | Reset and key generation under the recorded alignment, key and initial-state assumptions. | [repaired-reset3](evidence/repaired-reset3.json) |
| `XXH3_64bits_reset_withSecretandSeed` | Reset and key generation under the recorded alignment, key and initial-state assumptions. | [repaired-reset3](evidence/repaired-reset3.json) |
| `XXH3_64bits_reset_withSeed` | Reset and key generation under the recorded alignment, key and initial-state assumptions. | [repaired-reset3](evidence/repaired-reset3.json) |
| `XXH3_64bits_update` | Buffered and stripe paths under the recorded state and disjoint-range assumptions. Audit legal aliases. | [repaired-update-partition](evidence/repaired-update-partition.json) |
| `XXH3_64bits_withSecret` | Short and long paths; apply each report’s input and key address/size bounds. | [repaired-oneshot3-short](evidence/repaired-oneshot3-short.json), [repaired-long-external-hash](evidence/repaired-long-external-hash.json) |
| `XXH3_64bits_withSecretandSeed` | Short and long paths; apply each report’s input and key address/size bounds. | [repaired-oneshot3-short](evidence/repaired-oneshot3-short.json), [repaired-long-external-hash](evidence/repaired-long-external-hash.json) |
| `XXH3_64bits_withSeed` | Short and long paths; apply each report’s input and key address/size bounds. | [repaired-oneshot3-short](evidence/repaired-oneshot3-short.json), [repaired-long-zero64](evidence/repaired-long-zero64.json), [repaired-long-nonzero64](evidence/repaired-long-nonzero64.json) |
| `XXH3_copyState` | Aligned disjoint states. Track embedded key pointers across later calls. | [repaired-copy-addresses](evidence/repaired-copy-addresses.json) |
| `XXH3_createState` | Under the allocator contract, including failure or null release where applicable. | [repaired-allocator](evidence/repaired-allocator.json) |
| `XXH3_freeState` | Under the allocator contract, including failure or null release where applicable. | [repaired-allocator](evidence/repaired-allocator.json) |
| `XXH3_generateSecret` | C-defined copy layouts under the recorded byte-copy and ELF assumptions. | [repaired-generator-proof](evidence/repaired-generator-proof.json) |
| `XXH3_generateSecret_fromSeed` | Reset and key generation under the recorded alignment, key and initial-state assumptions. | [repaired-reset3](evidence/repaired-reset3.json) |
| `XXH64` | Valid input domain; earlier proof transferred via identical leaf code. | [release-oneshot64](evidence/release-oneshot64.json), [repaired-leaves](evidence/repaired-leaves.json) |
| `XXH64_canonicalFromHash` | ABI address and state preconditions in linked proof. | [repaired-abi-addresses](evidence/repaired-abi-addresses.json) |
| `XXH64_copyState` | Aligned disjoint states. Track embedded key pointers across later calls. | [repaired-copy-addresses](evidence/repaired-copy-addresses.json) |
| `XXH64_createState` | Under the allocator contract, including failure or null release where applicable. | [repaired-allocator](evidence/repaired-allocator.json) |
| `XXH64_digest` | Valid state under the recorded count, key and buffer invariants; requires preservation by every legal update. | [repaired-digest64](evidence/repaired-digest64.json) |
| `XXH64_freeState` | Under the allocator contract, including failure or null release where applicable. | [repaired-allocator](evidence/repaired-allocator.json) |
| `XXH64_hashFromCanonical` | ABI address and state preconditions in linked proof. | [repaired-abi-addresses](evidence/repaired-abi-addresses.json) |
| `XXH64_reset` | ABI address and state preconditions in linked proof. | [repaired-abi-addresses](evidence/repaired-abi-addresses.json) |
| `XXH64_update` | Contradicted for state-backed input; disjoint input has a separate proof. | [state-input-counterexample](evidence/state-input-counterexample.json), [repaired-aligned-update](evidence/repaired-aligned-update.json) |
| `XXH_versionNumber` | ABI address and state preconditions in linked proof. | [repaired-abi-addresses](evidence/repaired-abi-addresses.json) |

The next candidate must first close the two classic update counterexamples. Recheck source aliasing and prove the C-defined state/input overlap cases, including the order in which a tail copy observes state writes. Then compose reset, copy, update and digest across legal call sequences, including external key lifetimes and provider-local pointers. Bind every proof or checked transfer, upstream suite and downstream replacement to the final candidate.
