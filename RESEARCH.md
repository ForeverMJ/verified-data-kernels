# Why these ten upstreams

The intended users are Rust data loaders, model-file tools and agent services that handle datasets. Hugging Face Datasets uses Arrow, and Arrow has optional native dependencies for compression and Unicode. Torchvision documents the use of libpng for native PNG support. Those are ecosystem connections; the migrated functions only cover the specific operations below. [Datasets and Arrow](https://huggingface.co/docs/datasets/about_arrow) · [Arrow dependency configuration](https://github.com/apache/arrow/blob/main/cpp/cmake_modules/ThirdpartyToolchain.cmake) · [Torchvision native image dependencies](https://github.com/pytorch/vision/blob/main/CONTRIBUTING.md)

Each selected library has C or C-compatible source, a bounded and observable output, and a useful operation a Rust caller can perform without linking that library. Pinning the C implementation matters for rounding, encoding conventions and binary compatibility. The test harness compiles the actual upstream implementation. Ten pins give ten independent compatibility targets. The selection favors tractable finite domains, so success on this batch cannot estimate the success rate for an arbitrary C repository.

| Upstream | First callable migration | Use and limit |
|---|---|---|
| LZ4 | Compressed buffer capacity | Size a block destination before encoding. Compression itself still needs a codec. |
| xxHash | XXH32 avalanche | Finish an existing 32-bit accumulator for cache or dataset fingerprints. Upstream XXH32 is independently used to check an entire real file's digest. |
| zlib | DEFLATE code reversal | Emit fixed/dynamic Huffman wire codes; invalid code lengths get a typed error. |
| utf8proc | Encode one code point | Reproduce utf8proc's byte-level convention, including surrogate inputs, for text and metadata pipelines. This has a different domain from Rust char. |
| dr_wav (dr_libs) | A-law to signed PCM16 | Convert telephony audio samples for speech processing. Input is payload bytes after container demultiplexing. |
| libFLAC | Header CRC8 next state | Fold over a FLAC frame header and validate the transmitted checksum. Audio frame decoding is outside this operation. |
| stb_image | RGB8 to grayscale | Match the upstream integer luminance convention in vision preprocessing. |
| libpng | Alpha composite one channel | Match upstream compositing and rounding on gamma-1.0 channel values. |
| FP16 | Widen binary16 into binary32 bits | Convert tensor payloads while retaining signed zeros and NaN payload bits. |
| Zstandard | Skippable-frame prefix | Route a dataset frame using its first four bytes before handing it to a decompressor. |

The [roster](trial/targets.json) provides exact source paths, revisions, domains and adapters. Existing Rust codecs and processing libraries are compatible with the project's purpose: they may be evaluated as alternative candidates against the same oracle.

## Repository boundary

This project keeps the common verification runner, manifests, fixtures and first-draft history together. The current dependency-free crate exposes image, audio, codec, text and tensor modules. A single upstream primitive does not yet warrant independent releases, packaging or a promise of full library compatibility. Split off a crate when a consumer needs a separately versioned API or different build dependencies. Split out a repository when that product gains its own release cadence and maintainers. The already published quant-rows decoder has a distinct model-file API and stays independently versioned. [quant-rows](https://github.com/ForeverMJ/quant-rows)
