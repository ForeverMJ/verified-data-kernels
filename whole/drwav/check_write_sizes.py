"""Compare metadata-free target sizes at container and binary64 rounding boundaries."""
import argparse
import ctypes as ct
import hashlib
import json
from pathlib import Path

MAX_SIGNED = (1 << 63) - 1
MAX_RIFF = (1 << 32) - 1


class Format(ct.Structure):
    _fields_ = [("container", ct.c_int), ("format", ct.c_uint32), ("channels", ct.c_uint32),
                ("sampleRate", ct.c_uint32), ("bitsPerSample", ct.c_uint32)]


def data_size(product):
    # The C implementation converts the signed integer product to double
    # before dividing by eight. Model nearest-even directly with integers.
    spacing = 1 << max(0, product.bit_length() - 53)
    significand, remainder = divmod(product, spacing)
    if 2 * remainder > spacing or (2 * remainder == spacing and significand & 1):
        significand += 1
    return significand * spacing // 8


def frame_counts(frame_bits):
    limit = MAX_SIGNED // frame_bits
    counts = set(range(33))
    for product in [MAX_SIGNED, *((1 << b) for b in range(52, 64)),
                    *((MAX_RIFF - header) * 8 for header in (36, 72))]:
        center = min(product // frame_bits, limit)
        # Exercise both even and odd tie directions around a binary64 boundary.
        radius = 4 + (1 << max(0, product.bit_length()-53)) * 2 // frame_bits
        counts.update(range(max(0, center-radius), min(limit, center+radius)+1))
    return sorted(counts)


def run(images):
    libraries = [ct.CDLL(str(p.resolve())) for p in images.values()]
    for lib in libraries:
        fn = lib.drwav_target_write_size_bytes
        fn.argtypes = [ct.POINTER(Format), ct.c_uint64, ct.c_void_p, ct.c_uint32]
        fn.restype = ct.c_uint64
    count = rounded = capped = 0
    largest = 0
    for channels in (1, 2, 6, 8):
        for bits in (8, 16, 24, 32):
            for frames in frame_counts(channels*bits):
                product = frames * channels * bits
                n = data_size(product)
                for container in range(5):
                    fmt = Format(container, 1, channels, 48000, bits)
                    if container in (0, 3):
                        chunk = (36 if container == 0 else 72) + n + n % 2
                        expected = 8 + min(MAX_RIFF, chunk)
                        capped += chunk > MAX_RIFF
                    elif container == 2:
                        expected = 104 + n + n % 8
                    else:
                        expected = 0
                    before = bytes(fmt)
                    for side, lib in zip(images, libraries):
                        actual = lib.drwav_target_write_size_bytes(ct.byref(fmt), frames, None, 0)
                        if actual != expected or bytes(fmt) != before:
                            raise ValueError((side, container, channels, bits, frames, expected, actual))
                    count += 1
                    rounded += n != product // 8
                    largest = max(largest, frames)
    assert rounded and capped
    return dict(sha256={k: hashlib.sha256(p.read_bytes()).hexdigest() for k, p in images.items()},
                cases=count, roundedDataSizeCases=rounded, riffSaturationCases=capped,
                maximumFrameCountTested=largest, metadataCount=0,
                scope="Pinned Linux AMD64 ABI, default floating-point environment, PCM, "
                      "finite container/width/channel/length corpus, defined signed products.")


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    for name in ("original", "candidate", "report"):
        cli.add_argument(name, type=Path)
    args = cli.parse_args()
    args.report.write_text(json.dumps(run(dict(original=args.original, candidate=args.candidate)), indent=2)+"\n")
