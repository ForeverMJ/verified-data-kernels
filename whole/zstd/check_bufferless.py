"""Compare bufferless decoder transitions on raw, RLE, compressed and skippable frames."""
import argparse
import ctypes as ct
import hashlib
import json
from pathlib import Path
import struct

from check_periodic_frames import provider


def configure(lib):
    ptr, size = ct.c_void_p, ct.c_size_t
    for name, result, args in (
        ("ZSTD_createCCtx", ptr, []), ("ZSTD_createDCtx", ptr, []),
        ("ZSTD_freeCCtx", size, [ptr]), ("ZSTD_freeDCtx", size, [ptr]),
        ("ZSTD_CCtx_setParameter", size, [ptr, ct.c_int, ct.c_int]),
        ("ZSTD_compress2", size, [ptr, ptr, size, ptr, size]),
        ("ZSTD_decompressBegin", size, [ptr]), ("ZSTD_nextSrcSizeToDecompress", size, [ptr]),
        ("ZSTD_nextInputType", ct.c_uint, [ptr]),
        ("ZSTD_decompressContinue", size, [ptr, ptr, size, ptr, size]),
    ):
        fn = getattr(lib, name)
        fn.argtypes, fn.restype = args, result


def corpus(lib):
    yield struct.pack("<II", 0x184d2a57, 7) + b"ignored", b""
    # Single-segment frame with one raw block followed by one RLE block.
    yield bytes.fromhex("28b52ffd 20 08 180000") + b"abc" + bytes.fromhex("2b0000") + b"x", b"abcxxxxx"
    ctx = lib.ZSTD_createCCtx()
    assert ctx
    try:
        for checksum in (0, 1):
            assert lib.ZSTD_CCtx_setParameter(ctx, 201, checksum) == checksum
            for data in (b"", b"z", bytes(range(251)) * 1300):
                buf = ct.create_string_buffer(len(data) + 2048)
                n = lib.ZSTD_compress2(ctx, buf, len(buf), data, len(data))
                assert n <= len(buf)
                yield buf.raw[:n], data
    finally:
        assert lib.ZSTD_freeCCtx(ctx) == 0


def trace(lib, ctx, frame, data):
    assert lib.ZSTD_decompressBegin(ctx) == 0
    src = ct.create_string_buffer(frame)
    dst = ct.create_string_buffer(b"\xa5" * (len(data)+2), len(data)+2)
    consumed = produced = 0
    steps = []
    while True:
        wanted = lib.ZSTD_nextSrcSizeToDecompress(ctx)
        stage = lib.ZSTD_nextInputType(ctx)
        if wanted == 0:
            assert consumed == len(frame) and produced == len(data)
            steps.append((0, stage, 0))
            break
        assert wanted <= len(frame) - consumed
        n = lib.ZSTD_decompressContinue(ctx, ct.byref(dst, 1+produced), len(data)-produced,
                                        ct.byref(src, consumed), wanted)
        assert n <= len(data)-produced
        assert dst.raw[1+produced:1+produced+n] == data[produced:produced+n]
        steps.append((wanted, stage, n))
        consumed += wanted
        produced += n
    assert dst.raw == b"\xa5" + data + b"\xa5"
    return steps


def compare(original, candidate):
    libs = [provider(p) for p in (original, candidate)]
    for lib in libs:
        configure(lib)
    contexts = [lib.ZSTD_createDCtx() for lib in libs]
    cases = calls = 0
    stages = set()
    try:
        assert all(contexts)
        for encoder in libs:
            for frame, data in corpus(encoder):
                left, right = [trace(lib, ctx, frame, data) for lib, ctx in zip(libs, contexts)]
                assert left == right
                stages.update(stage for wanted, stage, _ in left if wanted)
                calls += len(left)-1
                cases += 1
        assert stages == set(range(6))
    finally:
        for lib, ctx in zip(libs, contexts):
            assert lib.ZSTD_freeDCtx(ctx) == 0
    return dict(frames=cases, continueCallsPerProvider=calls, activeInputTypes=sorted(stages),
                originalSha256=hashlib.sha256(original.read_bytes()).hexdigest(),
                candidateSha256=hashlib.sha256(candidate.read_bytes()).hexdigest())


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("validation requires assertions")
    cli = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        cli.add_argument(key, type=Path)
    args = cli.parse_args()
    args.report.write_text(json.dumps(compare(args.original, args.candidate), indent=2)+"\n")
