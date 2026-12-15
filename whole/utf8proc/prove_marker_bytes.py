"""Check bytes emitted by the pinned C marker loop against the Rust step specification."""
import argparse
import hashlib
import json
from pathlib import Path

import z3 as z

from prove_reencode_bounds import c_reencode
from prove_newlines import prove as prove_newlines


def check(original, candidate, evidence):
    # Binds the signed branches and every byte-pack instruction below, including
    # the little-endian 0x808080f0 constant read by the SSE paddb.
    c_reencode(original)
    digest = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
    hashes = {"original": digest(original), "candidate": digest(candidate)}
    records = {}
    for name in ("rust-reencode-step", "reencode-bounds", "normalize-entry"):
        p = evidence / (name + ".json")
        report = json.loads(p.read_bytes())
        records[name] = digest(p)
        if name == "rust-reencode-step":
            assert report["candidateSha256"] == hashes["candidate"] and report["paths"]["marker"] == 12
        elif name == "reencode-bounds":
            assert report["originalSha256"] == hashes["original"]
            assert set(report["obligations"].values()) == {"unsat"}
        else:
            assert report["sha256"] == hashes

    newline_report = evidence / "newlines.json"
    assert prove_newlines(original, candidate) == json.loads(newline_report.read_bytes())
    records["newlines"] = digest(newline_report)

    cp = z.BitVec("word", 32)
    low = lambda x: z.Extract(7, 0, x)
    four = ((((cp & 63) << 8 | ((cp >> 6) & 63)) << 8 | ((cp >> 12) & 63)) << 8
            | z.ZeroExt(24, low(cp >> 18)))
    packed = [z.Extract(j+7, j, four) + prefix for j,prefix in zip((0,8,16,24),(240,128,128,128))]
    cases = [
        (cp == -1, [z.BitVecVal(255,8)]),
        (cp < -1, []),
        (z.And(cp >= 0, cp <= 127), [low(cp)]),
        (z.And(cp > 127, cp <= 2047), [low((cp >> 6)-64), low((cp & 63)+128)]),
        (z.And(cp > 2047, cp <= 65535), [low((cp >> 12)-32), low(((cp >> 6)&63)-128), low((cp&63)+128)]),
        (z.And(cp > 65535, cp <= 0x10ffff), packed),
        (cp > 0x10ffff, []),
    ]
    width = z.If(cp == -1, 1, z.If(z.ULT(cp,128), 1, z.If(z.ULT(cp,2048), 2,
                 z.If(z.ULT(cp,65536), 3, z.If(z.ULT(cp,0x110000), 4, 0)))))
    solver = z.Solver()
    solver.add(z.Not(z.PbEq([(guard,1) for guard,_ in cases],1)))
    assert solver.check() == z.unsat
    for guard, stores in cases:
        solver = z.Solver()
        solver.add(guard)
        assert solver.check() == z.sat
        n = len(stores)
        expected = []
        for i in range(n):
            shift = 6*(n-i-1)
            if i == 0:
                byte = low(z.LShR(cp,shift)) | (0,0,192,224,240)[n]
                expected.append(z.If(cp == -1,z.BitVecVal(255,8),byte))
            else:
                expected.append((low(z.LShR(cp,shift)) & 63) | 128)
        solver.add(z.Or(width != n, *[x != y for x,y in zip(stores,expected)]))
        assert solver.check() == z.unsat
    return dict(sha256=hashes, reportSha256=records, signedWordPartitions=len(cases),
                scope="Linux AMD64, local binding. For arbitrary valid normalized buffers satisfying the "
                      "cursor proof's 4*n+1 storage assumptions, marker reencoding agrees byte-for-byte, "
                      "including skipped words, the terminator and the byte count. When marker mode is set "
                      "and COMPOSE (0x8) is clear, the identity or verified newline/control pass yields equal buffers and lengths before encoding. This covers the public call for any "
                      "nonnegative representable buffer length in that domain.")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require assertions")
    parser = argparse.ArgumentParser()
    for name in ("original", "candidate", "evidence", "report"):
        parser.add_argument(name,type=Path)
    args = parser.parse_args()
    args.report.write_text(json.dumps(check(args.original,args.candidate,args.evidence),indent=2)+"\n")
