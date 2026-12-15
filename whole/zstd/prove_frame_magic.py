"""Compare both frame-recognition exports including the short-input read guard."""
import argparse
import hashlib
import json
from pathlib import Path
import sys

import z3 as z

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "zlib"))
from prove_inflate_queries import execute, impossible


def verify(original, candidate):
    source, size = z.BitVecs("stream check", 64)
    load = z.Function("read32", z.BitVecSort(64), z.BitVecSort(32))
    magic = load(source)
    short = z.ULT(size, 4)
    stats = {}
    for name in ("ZSTD_isFrame", "ZSTD_isSkippableFrame"):
        matches = (magic & 0xfffffff0) == 0x184d2a50
        if name == "ZSTD_isFrame":
            matches = z.Or(matches, magic == 0xfd2fb528)
        expected = z.If(z.And(z.Not(short), matches), z.BitVecVal(1, 64), z.BitVecVal(0, 64))
        stats[name] = {}
        for label, image in (("original", original), ("candidate", candidate)):
            paths = execute(image, name, {32: load})
            impossible(z.Not(z.PbEq([(guard, 1) for guard, _, _, _ in paths], 1)))
            for guard, result, reads, writes in paths:
                assert not writes
                impossible(z.And(guard, result != expected))
                if reads:
                    (address, width), = reads
                    assert width == 32
                    impossible(z.And(guard, z.Or(short, address != source)))
                else:
                    impossible(z.And(guard, z.Not(short)))
            stats[name][label] = len(paths)
    return dict(functions=stats, originalSha256=hashlib.sha256(original.read_bytes()).hexdigest(),
                candidateSha256=hashlib.sha256(candidate.read_bytes()).hexdigest(),
                scope="Linux AMD64. All size_t values and 32-bit magic words. Below four bytes "
                      "both return zero without reading input. Otherwise exactly four readable "
                      "bytes at the input address are required. No caller memory writes.")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require assertions")
    cli = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        cli.add_argument(key, type=Path)
    args = cli.parse_args()
    args.report.write_text(json.dumps(verify(args.original, args.candidate), indent=2) + "\n")
