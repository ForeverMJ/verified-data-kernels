"""Check the pinned decompose_char terminal write and Hangul instruction summaries."""
import argparse
import hashlib
import json
from pathlib import Path

import z3 as z


def verify(original, candidate):
    images = {side: hashlib.sha256(path.read_bytes()).hexdigest()
              for side, path in (("original", original), ("candidate", candidate))}
    if images != {"original": "5f2fb00ee04b32b73b259632d4718369786297bcb3e70848eec6b387f84642cc",
                  "candidate": "d956964d42eb47ad2ad76911319c0841b19bd447f05dd8aa7d945a6bc50f473f"}:
        raise ValueError("re-audit the instruction summaries for these images")
    claims = []

    def prove(label, assumptions, conclusion):
        solver = z.Solver()
        solver.set(timeout=2000)
        solver.add(*assumptions, z.Not(conclusion))
        if solver.check() != z.unsat:
            raise ValueError(label)
        claims.append(label)

    cp, flags = z.BitVecs("codepoint options", 32)
    c_hangul = z.And((flags & 24) != 0, z.ULE(cp - 0xac00, 0x2ba3))
    rust_skips = z.Or((flags & 24) == 0, z.ULT(cp - 0xd7a4, 0xffffd45c))
    prove("identical normalization dispatch to Hangul", [z.ULE(cp, 0x10ffff)],
          c_hangul == z.Not(rust_skips))

    # C 1cff..1d86 and Rust 68694..68779 use different reciprocal
    # multipliers. Exhaust the input range before checking output capacity.
    for s in range(11172):
        c_l = (s * 0x6f74ae27) >> 40
        c_v = ((((s - c_l*588) >> 2) * 0x24924925) >> 32)
        c_q = (((s * (0x92492493 - 2**32)) >> 32) + s) >> 4
        c_t = s - c_q * 28
        r_l = (s * 0x6f75) >> 24
        r_v = ((s - r_l*588) * 0x925) >> 16
        r_t = s - ((((s >> 2) * 0x4925) >> 17) * 28)
        c_values = [0x1100+c_l, 0x1161+c_v] + ([0x11a7+c_t] if c_t else [])
        r_values = [0x1100 | r_l, 0x1161+r_v] + ([0x11a7+r_t] if r_t else [])
        if c_values != r_values:
            raise ValueError(f"Hangul U+{0xac00+s:04X}")

    cap, dest, offset = z.BitVecs("capacity destination byte_offset", 64)
    valid = [cap >= 0, z.Implies(dest == 0, cap == 0)]
    for words in (1, 2, 3):
        # C tests capacity before its successive 4-byte stores. Rust
        # guards its single store or copies 4*min(capacity, words) bytes.
        # Two words also covers the sentinel/codepoint boundary result.
        stores = z.Or(*[z.And(cap > i, z.UGE(offset, 4*i), z.ULT(offset, 4*i+4))
                        for i in range(words)])
        if words == 3:
            last = z.If(z.ULT(cap-1, 2), cap-1, z.BitVecVal(2, 64))
            size = 4*last + 4
        elif words == 2:
            size = z.If(cap == 1, z.BitVecVal(4, 64), z.BitVecVal(8, 64))
        else:
            size = z.BitVecVal(4, 64)
        copy = z.And(dest != 0, cap > 0, z.ULT(offset, size))
        prove(f"same destination byte footprint for {words} output words", valid, stores == copy)
        prove(f"zero capacity suppresses all {words}-word terminal writes", [cap == 0],
              z.Not(z.Or(stores, copy)))
    return dict(images=images, hangulSyllables=11172, obligations=claims,
                scope="Manual summaries of the two pinned Linux AMD64 releases. "
                      "Hangul dispatch and output values, and byte footprints of ordinary, "
                      "boundary and Hangul terminals for nonnegative capacities backed by valid storage. "
                      "Boundary selection, recursive calls and writes to caller boundary state are separate.")


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        cli.add_argument(key, type=Path)
    args = cli.parse_args()
    args.report.write_text(json.dumps(verify(args.original, args.candidate), indent=2) + "\n")
