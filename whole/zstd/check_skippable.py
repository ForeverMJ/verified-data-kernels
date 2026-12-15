"""Replay skippable frame writers and readers against the byte layout and the C provider."""
import argparse
import ctypes as ct
import hashlib
import json
import os
from pathlib import Path
import struct


def compare(original, candidate):
    libs = [ct.CDLL(str(path.resolve()), mode=os.RTLD_LOCAL | os.RTLD_DEEPBIND)
            for path in (original, candidate)]
    assert libs[0]._handle != libs[1]._handle
    ptr, size, uint = ct.c_void_p, ct.c_size_t, ct.c_uint
    for lib in libs:
        lib.ZSTD_writeSkippableFrame.argtypes = [ptr, size, ptr, size, uint]
        lib.ZSTD_readSkippableFrame.argtypes = [ptr, size, ct.POINTER(uint), ptr, size]
        lib.ZSTD_readSkippableFrame.restype = lib.ZSTD_writeSkippableFrame.restype = size
    writes = reads = 0
    for n in (0, 1, 2, 7, 8, 9, 31, 64, 255, 1024):
        data = bytes((i * 71 + 13) % 256 for i in range(n))
        for variant in range(17):
            frame = struct.pack("<II", 0x184d2a50 + variant, n) + data
            padded = frame + b"trailing"
            for capacity in (0, len(frame)-1, len(frame), len(frame)+1):
                before = b"\xa5" * (len(frame)+3)
                ok = capacity >= len(frame) and variant < 16
                results = []
                for lib in libs:
                    buf = ct.create_string_buffer(before, len(before))
                    result = lib.ZSTD_writeSkippableFrame(ct.byref(buf, 1), capacity, data, n, variant)
                    assert buf.raw == (before[:1]+frame+before[1+len(frame):] if ok else before)
                    results.append(result)
                assert results[0] == results[1]
                assert results[0] == len(frame) if ok else results[0] > size(-128).value
                writes += 1
            for available in sorted({0, 7, 8, len(frame)-1, len(frame), len(padded)}):
                for capacity in sorted({0, max(0, n-1), n, n+1}):
                    for want_variant in (False, True):
                        ok = variant < 16 and available >= len(frame) and capacity >= n
                        results = []
                        for lib in libs:
                            before = b"\xa5" * (n+3)
                            buf = ct.create_string_buffer(before, len(before))
                            out = uint(0xffffffff)
                            result = lib.ZSTD_readSkippableFrame(ct.byref(buf, 1), capacity,
                                ct.byref(out) if want_variant else None, padded, available)
                            assert buf.raw == (before[:1]+data+before[1+n:] if ok else before)
                            assert out.value == (variant if ok and want_variant else 0xffffffff)
                            results.append(result)
                        assert results[0] == results[1]
                        assert results[0] == n if ok else results[0] > size(-128).value
                        reads += 1
    # Keep the physical input to eight bytes while varying the encoded 32-bit
    # length. Each case must reject before copying or publishing the variant.
    rejected_headers = 0
    for declared in (1, 0x7fffffff, 0x80000000, 0xfffffff7, 0xfffffff8, 0xffffffff):
        for magic in (0x184d2a4f, 0x184d2a50, 0x184d2a5f, 0x184d2a60):
            frame = struct.pack("<II", magic, declared)
            for available in (7, 8):
                for capacity in (0, 1):
                    wanted = -72 if available < 8 or 0x184d2a50 <= magic <= 0x184d2a5f else -14
                    for lib in libs:
                        out = uint(0xdeadbeef)
                        dst = ct.c_ubyte(0xa5)
                        result = lib.ZSTD_readSkippableFrame(ct.byref(dst), capacity,
                            ct.byref(out), frame, available)
                        assert (result, dst.value, out.value) == (size(wanted).value, 0xa5, 0xdeadbeef)
                    rejected_headers += 1

    # The public C interface copies payload first and then writes magicVariant.
    # An aligned output word within the payload destination observes that order.
    aliased_read_outputs = 0
    for variant in range(16):
        payload = bytes(range(32))
        frame = struct.pack("<II", 0x184d2a50 + variant, len(payload)) + payload
        for index in range(8):
            expected = bytearray(payload)
            struct.pack_into("<I", expected, index * 4, variant)
            for lib in libs:
                words = (uint * 8)()
                out = ct.cast(ct.byref(words, index * 4), ct.POINTER(uint))
                result = lib.ZSTD_readSkippableFrame(words, len(payload), out, frame, len(frame))
                assert result == len(payload) and bytes(words) == expected
            aliased_read_outputs += 1

    header_aliases = 0
    for variant in range(16):
        for offset in range(8):
            for n in range(1, 9-offset):
                header = struct.pack("<II", 0x184d2a50 + variant, n)
                wanted = header + header[offset:offset+n]
                for lib in libs:
                    storage = ct.create_string_buffer(b"\xa5" * (9+n), 9+n)
                    result = lib.ZSTD_writeSkippableFrame(storage, 8+n, ct.byref(storage, offset), n, variant)
                    assert result == len(wanted) and storage.raw == wanted + b"\xa5"
                header_aliases += 1
    return dict(writeCases=writes, readCases=reads, headerAliasWrites=header_aliases,
                truncatedHeaderReads=rejected_headers, aliasedReadOutputs=aliased_read_outputs,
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
