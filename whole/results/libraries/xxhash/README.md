# xxHash host replacement

Boulder dispatched pure OpenCode to implement the pinned xxHash 0.8.5 scalar host API in Rust. The package includes the original public header. To build on Linux x86-64 with Rust 1.90:

```sh
rustc --edition=2021 -O --crate-type=cdylib src/lib.rs -o libxxhash.so
```

Link callers to the shared library and use the normal external-linking mode of xxhash.h. The upstream header's inline implementation mode embeds C in the caller.

The release candidate provides 49 exported functions. Its native checks cover the official sanity vectors, mixed-provider XXH3 state handling, four xxhsum modes and an LZ4 compression/decompression client. Five functions additionally have binary-level symbolic equivalence results. General hash equivalence over arbitrary byte strings, streaming histories and other target ABIs remains open. See [qualification](evidence/qualification.json) and [symbolic results](evidence/canonical-proof.json).
