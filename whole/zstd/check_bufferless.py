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
        ("ZSTD_DCtx_setParameter", size, [ptr, ct.c_int, ct.c_int]),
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


def check_empty_blocks(libs, contexts):
    raw = b"abc"
    # Borrow the checksum of the same payload from a reference frame.
    encoder = libs[0].ZSTD_createCCtx()
    assert encoder
    try:
        assert libs[0].ZSTD_CCtx_setParameter(encoder, 201, 1) == 1
        buf = ct.create_string_buffer(256)
        size = libs[0].ZSTD_compress2(encoder, buf, len(buf), raw, len(raw))
        assert 4 <= size <= len(buf)
        checksum_bytes = buf.raw[size-4:size]
    finally:
        assert libs[0].ZSTD_freeCCtx(encoder) == 0

    cases = 0
    for prefix_empty in range(3):
        for suffix_empty in range(4):
            for checksum in (False, True):
                for known_size in (False, True):
                    descriptor = (32 if known_size else 0) | (4 if checksum else 0)
                    header = bytes.fromhex("28b52ffd") + bytes([descriptor, len(raw) if known_size else 0])
                    blocks = [b""] * prefix_empty + [raw] + [b""] * suffix_empty
                    encoded = bytearray(header)
                    expected_stages = [(5, 0, 0), (1, 0, 0)]
                    for i, block in enumerate(blocks):
                        last = i+1 == len(blocks)
                        encoded.extend(((len(block) << 3) | int(last)).to_bytes(3, "little"))
                        encoded.extend(block)
                        expected_stages.append((3, 1, 0))
                        if block:
                            expected_stages.append((len(block), 3 if last else 2, len(block)))
                    if checksum:
                        encoded.extend(checksum_bytes)
                        expected_stages.append((4, 4, 0))
                    expected_stages.append((0, 0, 0))
                    for lib, ctx in zip(libs, contexts):
                        assert trace(lib, ctx, bytes(encoded), raw) == expected_stages
                    cases += 1
    return cases


def check_checksum_bits(libs, contexts):
    # Reuse an upstream-produced one-byte frame with a checksum.
    frame, = [encoded for encoded, payload in corpus(libs[0])
              if payload == b"z" and encoded[4] & 4]
    count = 0
    for ignore in (0, 1):
        for bit in range(32):
            trailer = (int.from_bytes(frame[-4:], "little") ^ (1 << bit)).to_bytes(4, "little")
            for lib, ctx in zip(libs, contexts):
                assert lib.ZSTD_decompressBegin(ctx) == 0
                assert lib.ZSTD_DCtx_setParameter(ctx, 1002, ignore) == 0
                pos = written = 0
                output = ct.create_string_buffer(b"ABC", 3)
                while lib.ZSTD_nextInputType(ctx) != 4:
                    n = lib.ZSTD_nextSrcSizeToDecompress(ctx)
                    assert 0 < n <= len(frame) - 4 - pos
                    produced = lib.ZSTD_decompressContinue(ctx, ct.byref(output, 1+written),
                                                           1-written, frame[pos:pos+n], n)
                    assert produced <= 1-written
                    pos += n
                    written += produced
                assert pos == len(frame)-4 and written == 1
                assert lib.ZSTD_nextSrcSizeToDecompress(ctx) == 4
                rc = lib.ZSTD_decompressContinue(ctx, ct.byref(output, 2), 0, trailer, 4)
                if ignore:
                    assert rc == 0 and lib.ZSTD_nextSrcSizeToDecompress(ctx) == 0
                    assert lib.ZSTD_nextInputType(ctx) == 0
                else:
                    assert rc == ct.c_size_t(-22).value
                    assert lib.ZSTD_nextInputType(ctx) == 4
                    assert lib.ZSTD_nextSrcSizeToDecompress(ctx) == 4
                assert output.raw == b"AzC"
            count += 1
    return count


def check_rle_payloads(libs, contexts):
    cases = 0
    for last in (0, 1):
        for size in (0, 1, 2, 31, 255, 1024, 1025):
            header = bytes.fromhex("28b52ffd 00 00") + (
                (size << 3) | 2 | last).to_bytes(3, "little")
            for null_dst in (False, True):
                for capacity in sorted({max(0, size-1), size}):
                    for byte in (0, 0x80, 255):
                        for lib, ctx in zip(libs, contexts):
                            assert lib.ZSTD_decompressBegin(ctx) == 0
                            for chunk in (header[:5], header[5:6], header[6:]):
                                assert lib.ZSTD_decompressContinue(ctx, None, 0, chunk, len(chunk)) == 0
                            assert lib.ZSTD_nextSrcSizeToDecompress(ctx) == 1
                            old = bytearray([0x55] * (size + 3))
                            old[2] = byte
                            buf = ct.create_string_buffer(bytes(old), len(old))
                            dst = None if null_dst else ct.byref(buf, 1)
                            rc = lib.ZSTD_decompressContinue(ctx, dst, capacity, ct.byref(buf, 2), 1)
                            if capacity < size or (null_dst and size):
                                error = -70 if capacity < size else -74
                                assert rc == ct.c_size_t(error).value
                                assert lib.ZSTD_nextSrcSizeToDecompress(ctx) == 0
                            else:
                                old[1:1+size] = bytes([byte]) * size
                                if size > 1024:  # frame window from the descriptor above
                                    assert rc == ct.c_size_t(-20).value
                                    assert lib.ZSTD_nextSrcSizeToDecompress(ctx) == 0
                                else:
                                    assert rc == size
                                    assert lib.ZSTD_nextSrcSizeToDecompress(ctx) == (0 if last else 3)
                                    assert lib.ZSTD_nextInputType(ctx) == (0 if last else 1)
                            assert buf.raw == old
                        cases += 1
    return cases


def check_raw_overlap(libs, contexts):
    # One six-byte raw block. Vary prefix length, destination displacement
    # and capacity. The full backing buffer is compared after each call.
    cases = 0
    for last in (0, 1):
        header = bytes.fromhex("28b52ffd 20 06") + (48 + last).to_bytes(3, "little")
        for n in range(1, 7):
            for offset in range(-6, 7):
                for capacity in (n-1, n):
                    for lib, ctx in zip(libs, contexts):
                        assert lib.ZSTD_decompressBegin(ctx) == 0
                        for chunk in (header[:5], header[5:6], header[6:]):
                            assert lib.ZSTD_decompressContinue(ctx, None, 0, chunk, len(chunk)) == 0
                        original = bytes(range(32))
                        storage = ct.create_string_buffer(original, len(original))
                        dst = 12 + offset
                        rc = lib.ZSTD_decompressContinue(ctx, ct.byref(storage, dst), capacity,
                                                        ct.byref(storage, 12), n)
                        expected = bytearray(original)
                        wanted, stage = 6, 3 if last else 2
                        if capacity < n:
                            assert rc == ct.c_size_t(-70).value
                        else:
                            assert rc == n
                            expected[dst:dst+n] = original[12:12+n]
                            wanted -= n
                            if wanted == 0:
                                wanted, stage = (0, 0) if last else (3, 1)
                        assert storage.raw == expected
                        assert lib.ZSTD_nextSrcSizeToDecompress(ctx) == wanted
                        assert lib.ZSTD_nextInputType(ctx) == stage
                    cases += 1
    return cases


def check_raw_splits(libs, contexts):
    # This pin accepts partial raw block input in both regular and last-block
    # stages. Exercise every composition of each six-byte block's length.
    payload = b"abcdefghijkl"
    frame = bytes.fromhex("28b52ffd 20 0c 300000") + payload[:6] + bytes.fromhex("310000") + payload[6:]
    src = ct.create_string_buffer(frame)
    partitions = []
    for mask in range(32):
        cuts = [0] + [i for i in range(1, 6) if mask & (1 << (i-1))] + [6]
        partitions.append([end - start for start, end in zip(cuts, cuts[1:])])
    calls = 0
    for first in partitions:
        for last in partitions:
            for lib, ctx in zip(libs, contexts):
                assert lib.ZSTD_decompressBegin(ctx) == 0
                out = ct.create_string_buffer(14)
                consumed = produced = 0
                for stage, chunks in ((0, [5]), (0, [1]), (1, [3]), (2, first),
                                      (1, [3]), (3, last)):
                    remaining = sum(chunks)
                    for chunk in chunks:
                        assert lib.ZSTD_nextInputType(ctx) == stage
                        assert lib.ZSTD_nextSrcSizeToDecompress(ctx) == remaining
                        n = lib.ZSTD_decompressContinue(ctx, ct.byref(out, 1+produced), 12-produced,
                                                        ct.byref(src, consumed), chunk)
                        assert n == (chunk if stage in (2, 3) else 0)
                        remaining -= chunk
                        consumed += chunk
                        produced += n
                        calls += 1
                assert consumed == len(frame) and produced == len(payload)
                assert out.raw == b"\0" + payload + b"\0"
                assert lib.ZSTD_nextSrcSizeToDecompress(ctx) == 0
    return dict(partitionPairs=len(partitions)**2, callsPerProvider=calls//len(libs))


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
        raw_splits = check_raw_splits(libs, contexts)
        overlap_cases = check_raw_overlap(libs, contexts)
        rle_cases = check_rle_payloads(libs, contexts)
        empty_blocks = check_empty_blocks(libs, contexts)
        checksum_cases = check_checksum_bits(libs, contexts)
    finally:
        for lib, ctx in zip(libs, contexts):
            assert lib.ZSTD_freeDCtx(ctx) == 0
    return dict(rlePayloadCases=rle_cases, rawOverlapAndCapacityCases=overlap_cases, checksumBitAndModeCases=checksum_cases, frames=cases, continueCallsPerProvider=calls, activeInputTypes=sorted(stages), rawSplits=raw_splits, emptyBlockLayouts=empty_blocks,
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
