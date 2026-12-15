"""Check concatenated normal and skippable frames through the public decoder."""
import argparse
import ctypes as ct
import hashlib
import itertools
import json
from pathlib import Path
import struct

from check_periodic_frames import provider


class Buffer(ct.Structure):
    _fields_ = [("data", ct.c_void_p), ("size", ct.c_size_t), ("pos", ct.c_size_t)]


def stream_trace(lib, encoded, expected, ends):
    ctx = lib.ZSTD_createDStream()
    if not ctx:
        raise MemoryError("ZSTD_createDStream")
    try:
        hint = lib.ZSTD_initDStream(ctx)
        trace = [(hint, 0, b"")]
        source = ct.create_string_buffer(encoded)
        pos = 0
        data = bytearray()
        frame = 0
        while frame < len(ends):
            step = len(trace) - 1
            available = min(len(encoded), pos + (1, 3, 13, 509)[step % 4])
            incoming = Buffer(ct.addressof(source), available, pos)
            capacity = (1, 7, 257, 61)[step % 4]
            out = ct.create_string_buffer(b"\xa5" * (capacity + 2), capacity + 2)
            outgoing = Buffer(ct.addressof(out) + 1, capacity, 0)
            hint = lib.ZSTD_decompressStream(ctx, ct.byref(outgoing), ct.byref(incoming))
            assert hint < (1 << 63) and pos <= incoming.pos <= available and outgoing.pos <= capacity
            assert out.raw[0] == 0xa5 and out.raw[-1] == 0xa5
            produced = out.raw[1:1+outgoing.pos]
            trace.append((hint, incoming.pos, produced))
            data.extend(produced)
            if hint == 0:
                assert ends[frame] == (incoming.pos, len(data))
                frame += 1
            assert incoming.pos != pos or produced or hint == 0
            pos = incoming.pos
        assert data == expected and pos == len(encoded)
        return trace
    finally:
        assert lib.ZSTD_freeDStream(ctx) == 0


def compare(original, candidate):
    libs = [provider(original), provider(candidate)]
    streams = []
    for lib in libs:
        for name in ("ZSTD_findDecompressedSize", "ZSTD_decompressBound"):
            fn = getattr(lib, name)
            fn.argtypes = [ct.c_void_p, ct.c_size_t]
            fn.restype = ct.c_ulonglong
        lib.ZSTD_createDStream.argtypes = []
        lib.ZSTD_createDStream.restype = ct.c_void_p
        for name in ("ZSTD_initDStream", "ZSTD_freeDStream"):
            getattr(lib, name).argtypes = [ct.c_void_p]
            getattr(lib, name).restype = ct.c_size_t
        lib.ZSTD_decompressStream.argtypes = [ct.c_void_p, ct.POINTER(Buffer), ct.POINTER(Buffer)]
        lib.ZSTD_decompressStream.restype = ct.c_size_t
        frames = []
        for payload in (b"", b"hello", bytes(range(251)) * 17):
            out = ct.create_string_buffer(len(payload) + 512)
            n = lib.ZSTD_compress(out, len(out), payload, len(payload), 3)
            assert n <= len(out)
            frames.append((out.raw[:n], payload))
        # One skip has zero size, the other contains bytes that look like a frame.
        for magic, content in ((0x184d2a50, b""), (0x184d2a5f, frames[1][0])):
            frames.append((struct.pack("<II", magic, len(content)) + content, b""))
        streams.append(frames)
    payloads = 0
    cases = 0
    stream_calls = 0
    for length in range(1, 5):
        for seq in itertools.product(range(len(streams[0])), repeat=length):
            # Alternate encoders so adjacent frames can originate in different releases.
            entries = [streams[i % 2][index] for i, index in enumerate(seq)]
            stream = b"".join(frame for frame, _ in entries)
            expected = b"".join(data for _, data in entries)
            bounds = []
            for lib in libs:
                assert lib.ZSTD_findDecompressedSize(stream, len(stream)) == len(expected), seq
                bounds.append(lib.ZSTD_decompressBound(stream, len(stream)))
                buf = ct.create_string_buffer(b"\xa5" * (len(expected) + 2), len(expected) + 2)
                n = lib.ZSTD_decompress(ct.byref(buf, 1), len(expected), stream, len(stream))
                assert n == len(expected) and buf.raw == b"\xa5" + expected + b"\xa5", seq
            assert bounds[0] == bounds[1] and len(expected) <= bounds[0] < (1 << 63), seq
            ends = list(zip(itertools.accumulate(len(f) for f, _ in entries),
                            itertools.accumulate(len(d) for _, d in entries)))
            traces = [stream_trace(lib, stream, expected, ends) for lib in libs]
            assert traces[0] == traces[1], seq
            stream_calls += len(traces[0]) - 1
            payloads += len(expected)
            cases += 1
    return dict(cases=cases, decodedBytesPerProvider=payloads, maxFrames=4, streamCallsPerProvider=stream_calls,
                originalSha256=hashlib.sha256(original.read_bytes()).hexdigest(),
                candidateSha256=hashlib.sha256(candidate.read_bytes()).hexdigest())


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("frame comparisons require assertions")
    cli = argparse.ArgumentParser()
    for name in ("original", "candidate", "report"):
        cli.add_argument(name, type=Path)
    args = cli.parse_args()
    args.report.write_text(json.dumps(compare(args.original, args.candidate), indent=2)+"\n")
