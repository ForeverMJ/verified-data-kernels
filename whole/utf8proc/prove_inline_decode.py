"""Compare the inline decompose_custom decoder summary to the pinned C UTF-8 rules."""
import argparse
import hashlib
import json
from pathlib import Path

import z3 as z


def verify(original, candidate):
    hashes = [hashlib.sha256(p.read_bytes()).hexdigest() for p in (original, candidate)]
    if hashes != ["5f2fb00ee04b32b73b259632d4718369786297bcb3e70848eec6b387f84642cc",
                  "d956964d42eb47ad2ad76911319c0841b19bd447f05dd8aa7d945a6bc50f473f"]:
        raise ValueError("inline loop changed; re-audit the machine-code summary")
    b = z.BitVecs("lead byte1 byte2 byte3", 8)
    lead = b[0]
    avail = z.BitVec("available", 64)
    domain = z.Or(avail == -1, avail > 0)
    checks = []
    def prove(label, condition):
        solver = z.Solver()
        solver.set(timeout=1500)
        solver.add(domain, z.Not(condition))
        if solver.check() != z.unsat:
            raise ValueError(label)
        checks.append(label)

    # C iterate checks lead ranges, continuation tags, overlong encodings
    # and the surrogate interval. -1 means NUL-terminated mode.
    def between(byte, lo, hi):
        return z.And(z.UGE(byte, lo), z.ULE(byte, hi))
    c_leads = [z.ULT(lead, 128), between(lead, 194, 223), between(lead, 224, 239),
               between(lead, 240, 244)]
    # Rust at 68b44..68bb4 uses wrapping 8-bit additions and unsigned compares.
    r_leads = [lead >= 0, z.ULT(lead + 62, 30), (lead & 240) == 224, z.ULE(lead + 16, 4)]
    for length, (cl, rl) in enumerate(zip(c_leads, r_leads), 1):
        prove(f"lead class {length}", cl == rl)
        bits = [z.Extract((7,5,4,3)[length-1]-1, 0, lead)]
        bits.extend(z.Extract(5, 0, t) for t in b[1:length])
        payload = z.Concat(*bits) if len(bits) > 1 else bits[0]
        scalar = z.ZeroExt(32-payload.size(), payload)
        c_valid = z.And(cl, z.Or(avail == -1, avail >= length),
                        *[between(t, 128, 191) for t in b[1:length]])
        if length == 3:
            c_valid = z.And(c_valid, z.Not(z.And(lead == 237, z.UGT(b[1],159))), z.UGE(scalar,2048))
        if length == 4:
            c_valid = z.And(c_valid, z.UGE(scalar,65536), z.ULE(scalar,0x10ffff))
        # Inline register state at 68c45. The bound on r8d drops the
        # final six payload bits. ecx retains the pre-final accumulator.
        reg = z.ZeroExt(24, lead & (127,31,15,7)[length-1])
        before = reg
        for t in b[1:length]:
            before = reg
            reg = (reg << 6) | z.ZeroExt(24, t & 63)
        r_valid = z.And(rl, z.UGE(avail,length), *[t < z.BitVecVal(192,8) for t in b[1:length]])
        if length > 1:
            r_valid = z.And(r_valid, reg >= (0,128,2048,65536)[length-1],
                            z.ULE(before << 6,0x10ffff), (before & 0x7fe0) != 0x360)
        prove(f"accept and decoded scalar {length}", z.And(c_valid == r_valid,
                                                          z.Implies(c_valid, scalar == reg)))
    # Original 1509..15e5 checks the last address of a complete
    # sequence before reading any continuation. Rust 68bbb..68c32
    # compares lengths, then tests preceding continuations in order.
    base = z.BitVec("input_address", 64)
    extent = z.If(avail < 0, z.BitVecVal(4, 64), avail)
    nonwrapping = z.And(z.ULE(base, ~extent), z.ULE(base, 2**64-4))
    for index in range(1, 4):
        c_reads = z.Or(*[z.And(c_leads[width-1],
                               z.ULT(base+width-1, base+extent),
                               *[(prev & 0xc0) == 0x80 for prev in b[1:index]])
                         for width in range(index+1, 5)])
        rust_reads = z.Or(*[z.And(r_leads[width-1], z.UGE(avail, width),
                                  *[prev < z.BitVecVal(192,8) for prev in b[1:index]])
                            for width in range(index+1, 5)])
        prove(f"same load guard at input byte {index}", z.Implies(nonwrapping, c_reads == rust_reads))
        prove(f"counted read {index} within input extent", z.Implies(
            z.And(avail > 0, rust_reads), z.ULT(z.BitVecVal(index,64), avail)))
        prove(f"NUL in any earlier byte prevents reading byte {index}", z.Implies(
            z.And(avail == -1, z.Or(*[prev == 0 for prev in b[:index]])), z.Not(rust_reads)))
    return dict(images=dict(zip(("original","candidate"),hashes)), obligations=checks,
                scope="All four-byte bit patterns. At a decoding step, remaining length is positive "
                      "or -1 in NUL-terminated mode. Compares the original utf8proc_iterate source rules "
                      "and a manual summary of inline Rust instructions 68b44..68c6b for valid, truncated "
                      "and malformed input. Continuation-load guards agree at addresses where the C end "
                      "and base+3 comparisons do not wrap (the sentinel end is base+4). Counted reads stay "
                      "inside the length, and sentinel reads never pass a NUL. "
                      "Callback and output handling are outside this step.")


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        cli.add_argument(key, type=Path)
    a = cli.parse_args()
    a.report.write_text(json.dumps(verify(a.original, a.candidate), indent=2) + "\n")
