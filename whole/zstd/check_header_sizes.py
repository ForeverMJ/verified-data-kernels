"""Compare frame-header sizes with the pinned format rules for each descriptor byte."""
import argparse
import ctypes as ct
import hashlib
import json
import os
from pathlib import Path


def compare(original, candidate):
    libs = [ct.CDLL(str(p.resolve()), mode=os.RTLD_LOCAL | os.RTLD_DEEPBIND)
            for p in (original, candidate)]
    assert libs[0]._handle != libs[1]._handle
    for lib in libs:
        lib.ZSTD_frameHeaderSize.argtypes = [ct.c_void_p, ct.c_size_t]
        lib.ZSTD_frameHeaderSize.restype = ct.c_size_t
    short_error = ct.c_size_t(-72).value
    cases = 0
    for length in range(5):
        if any(lib.ZSTD_frameHeaderSize(None, length) != short_error for lib in libs):
            raise ValueError(("short input", length))
        cases += 1
    skippable = range(0x184d2a50, 0x184d2a60)
    for magic in (0xfd2fb528, *skippable, 0x184d2a4f, 0x184d2a60, 0):
        for descriptor in range(256):
            single = (descriptor >> 5) & 1
            fcs = descriptor >> 6
            expected = (8 if magic in skippable else
                        5 + (1 - single) + (0, 1, 2, 4)[descriptor & 3] +
                        (0, 2, 4, 8)[fcs] + (single and fcs == 0))
            header = magic.to_bytes(4, "little") + bytes([descriptor]) + bytes(14)
            for length in (4, 5, 8, 18, len(header)):
                actual = [lib.ZSTD_frameHeaderSize(header, length) for lib in libs]
                wanted = short_error if length < 5 else expected
                if actual != [wanted, wanted]:
                    raise ValueError((magic, descriptor, length, actual, wanted))
                cases += 1
    return dict(cases=cases, descriptorValues=256, magicValues=20,
                originalSha256=hashlib.sha256(original.read_bytes()).hexdigest(),
                candidateSha256=hashlib.sha256(candidate.read_bytes()).hexdigest(),
                scope="ZSTD_frameHeaderSize on the pinned Linux AMD64 binaries. All descriptor bytes, "
                      "16 skippable magic values, regular magic and three non-frame values. "
                      "Null input at lengths 0..4. Checks the returned size or exact error code.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for name in ("original", "candidate", "report"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    args.report.write_text(json.dumps(compare(args.original, args.candidate), indent=2) + "\n")
