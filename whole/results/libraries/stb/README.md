# stb_image host replacement

The Rust cdylib exports all 47 functions of the pinned Linux AMD64 stb_image library. Compile with Rust 1.90:

```sh
rustc --edition=2021 -O --crate-type=cdylib src/lib.rs -o libstb.so
```

C clients include the supplied stb_image.h and link the shared library. The [Boulder receipt](evidence/boulder.json) identifies the generated source. The [qualification](evidence/qualification.json) binds that source to the shared library tested against 106 upstream image fixtures, callback trailing bytes, pixel formats, and a two-frame GIF. LLaVA exercised the file and memory entry points. Its bundled stb revision produces different HDR pixels from the pinned C version; the Rust replacement matches the pinned version in both paths.

The [binary proof](evidence/hdr-proof.json) compares the HDR recognizer on arbitrary input bytes of each length from 0 through 12 at the recorded address. Longer inputs, arbitrary addresses, and whole-library equivalence remain open. Reproduce the qualification using `whole/stb/qualify.py BASELINE RUSTC LLAMA_CHECKOUT OUTPUT_DIR`, the pinned LLaVA revision in the evidence, and the campaign's angr toolchain.
