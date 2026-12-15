"""Compare frame and dictionary header queries including their guarded reads."""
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
    stats = {}
    for name in ("ZSTD_isFrame", "ZSTD_isSkippableFrame", "ZSTD_getDictID_fromDict", "ZDICT_getDictID"):
        dictionary = name in ("ZSTD_getDictID_fromDict", "ZDICT_getDictID")
        enough = z.UGE(size, 8 if dictionary else 4)
        if dictionary:
            has_id = z.And(enough, magic == 0xec30a437)
            expected = z.If(has_id, z.ZeroExt(32, load(source + 4)), z.BitVecVal(0, 64))
            required = [(enough, source), (has_id, source + 4)]
        else:
            matches = (magic & 0xfffffff0) == 0x184d2a50
            if name == "ZSTD_isFrame":
                matches = z.Or(matches, magic == 0xfd2fb528)
            expected = z.If(z.And(enough, matches), z.BitVecVal(1, 64), z.BitVecVal(0, 64))
            required = [(enough, source)]
        stats[name] = {}
        for label, image in (("original", original), ("candidate", candidate)):
            paths = execute(image, name, {32: load})
            impossible(z.Not(z.PbEq([(guard, 1) for guard, _, _, _ in paths], 1)))
            for guard, result, reads, writes in paths:
                assert not writes
                impossible(z.And(guard, result != expected))
                assert len(reads) <= len(required)
                for i, (needed, address) in enumerate(required):
                    if i < len(reads):
                        observed, width = reads[i]
                        assert width == 32
                        impossible(z.And(guard, z.Or(z.Not(needed), observed != address)))
                    else:
                        impossible(z.And(guard, needed))
            stats[name][label] = len(paths)
    return dict(functions=stats, originalSha256=hashlib.sha256(original.read_bytes()).hexdigest(),
                candidateSha256=hashlib.sha256(candidate.read_bytes()).hexdigest(),
                scope="Linux AMD64. All size_t values and header words. Frame checks read the first four bytes "
                      "only for sizes >=4. Dictionary checks read the first four bytes only for sizes >=8, "
                      "and read the next four only for matching dictionary magic. All observed reads require "
                      "valid stable memory. No caller memory writes.")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require assertions")
    cli = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        cli.add_argument(key, type=Path)
    args = cli.parse_args()
    args.report.write_text(json.dumps(verify(args.original, args.candidate), indent=2) + "\n")
