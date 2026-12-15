"""Compare complete Zstandard frames and cross-decode periodic inputs."""
import argparse
import ctypes as ct
import hashlib
import json
import os
from pathlib import Path
import random


def provider(path):
    lib = ct.CDLL(str(path.resolve()), mode=os.RTLD_LOCAL | os.RTLD_DEEPBIND)
    buffer_args = [ct.c_void_p, ct.c_size_t, ct.c_void_p, ct.c_size_t]
    lib.ZSTD_compress.argtypes = [*buffer_args, ct.c_int]
    lib.ZSTD_decompress.argtypes = buffer_args
    lib.ZSTD_compress.restype = lib.ZSTD_decompress.restype = ct.c_size_t
    return lib


def compare(original, candidate):
    rng = random.Random(42)
    libs = [provider(original), provider(candidate)]
    assert libs[0]._handle != libs[1]._handle
    digest = hashlib.sha256()
    for i in range(1200):
        size = rng.choice([5, 23, 63, 119, 512, 1801, 4096, 18000, 65536])
        alphabet = rng.choice([2, 5, 32, 256])
        period = rng.randrange(1, min(900, size))
        block = bytes(rng.randrange(alphabet) for _ in range(period))
        data = (block * (1 + size // period))[:size]
        level = rng.choice([-10, 1, 2, 5, 8, 13, 15, 18])
        frames = []
        for lib in libs:
            buf = ct.create_string_buffer(size + 512)
            count = lib.ZSTD_compress(buf, len(buf), data, size, level)
            if count > len(buf):
                raise ValueError(("compression failed", i, count))
            frames.append(buf.raw[:count])
        if frames[0] != frames[1]:
            raise ValueError(("encoded frames differ", i, size, level))
        for lib, frame in zip(reversed(libs), frames):
            out = ct.create_string_buffer(size)
            result = lib.ZSTD_decompress(out, size, frame, len(frame))
            if result != size or out.raw != data:
                raise ValueError(("cross-decoding failed", i, size, level))
        digest.update(len(frames[0]).to_bytes(4, "little"))
        digest.update(frames[0])
    return dict(cases=1200, seed=42, framesSha256=digest.hexdigest(),
                originalSha256=hashlib.sha256(original.read_bytes()).hexdigest(),
                candidateSha256=hashlib.sha256(candidate.read_bytes()).hexdigest())


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    args.report.write_text(json.dumps(compare(args.original, args.candidate), indent=2) + "\n")
