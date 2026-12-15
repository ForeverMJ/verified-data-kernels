"""Compare the canonical-order loop summaries in the two pinned release images."""
import argparse
import hashlib
import json
import struct
from pathlib import Path

import z3 as z

from prove_property import tables


def verify(original, candidate):
    images = {k: hashlib.sha256(p.read_bytes()).hexdigest()
              for k, p in (("original", original), ("candidate", candidate))}
    if images != {"original": "5f2fb00ee04b32b73b259632d4718369786297bcb3e70848eec6b387f84642cc",
                  "candidate": "d956964d42eb47ad2ad76911319c0841b19bd447f05dd8aa7d945a6bc50f473f"}:
        raise ValueError("canonical-order summaries require the audited ELF images")
    data = tables(original, False, "decompose_custom")
    if data != tables(candidate, True, "decompose_custom"):
        raise ValueError("canonical-order lookup tables differ")
    stage1 = struct.unpack("<4352H", data["stage1"])
    stage2 = struct.unpack("<47360H", data["stage2"])
    records = len(data["properties"]) // 24
    if max(stage1) + 255 >= len(stage2) or max(stage2) >= records:
        raise ValueError("reachable property lookup outside storage")
    classes = {struct.unpack_from("<h", data["properties"], 24 * i + 2)[0]
               for i in set(stage2)}
    p, n, index = z.Ints("pos length index")
    a = z.Array("buffer", z.IntSort(), z.BitVecSort(32))
    left, right = a[p], a[p+1]
    cls = z.Function("class", z.BitVecSort(32), z.BitVecSort(16))
    x, y = cls(left), cls(right)
    # Negative markers bypass property lookup. Nonnegative words are valid
    # table indices at this stage, as required by C's unsafe_get_property.
    domain = z.And(0 <= p, p+1 < n, n <= (2**63-1)//8,
                   left < 0x110000, right < 0x110000)
    checks = []

    def prove(label, assertion):
        solver = z.Solver()
        solver.set(timeout=2000)
        solver.add(domain, z.Not(assertion))
        if solver.check() != z.unsat:
            raise ValueError(label)
        checks.append(label)

    # C 2208..22aa: compare left against right, then check right positive.
    c_swap = z.And(left >= 0, right >= 0, x > y, y > 0)
    c_pos = z.If(left < 0, p+1, z.If(right < 0, p+2,
                 z.If(c_swap, z.If(p <= 0, p+1, p-1), p+1)))
    # C packs the two swapped dwords into one little-endian qword store.
    packed = z.Concat(left, right)
    c_buf = z.If(c_swap, z.Store(z.Store(a, p, z.Extract(31, 0, packed)),
                                 p+1, z.Extract(63, 32, packed)), a)
    # Rust 68d80..68e7d: test the right class first, use two dword stores
    # and replace the unsigned subtraction result with 1 on borrow.
    r_swap = z.And(left >= 0, right >= 0, y > 0, z.Not(x <= y))
    r_pos = z.If(r_swap, z.If(p == 0, 1, p-1),
                 z.If(z.And(left >= 0, right < 0), p+2, p+1))
    r_buf = z.If(r_swap, z.Store(z.Store(a, p, right), p+1, left), a)
    prove("same cursor and full word array", z.And(c_pos == r_pos, c_buf == r_buf))
    prove("next cursor in range", z.And(c_pos >= 0, c_pos <= n))
    prove("only the compared pair may change", z.Implies(z.And(index != p, index != p+1),
                                                        c_buf[index] == a[index]))
    prove("without a swap the cursor advances", z.Implies(z.Not(c_swap), c_pos > p))
    # Rank by the total number of strictly inverted pairs of classes, then
    # by n-pos. An adjacent swap removes its own inversion. For every third
    # element the sum of its two contributions is unchanged, on either side.
    third = cls(a[index])
    post_third, post_left, post_right = cls(c_buf[index]), cls(c_buf[p]), cls(c_buf[p+1])
    def inv(l, r):
        return z.If(l > r, 1, 0)
    prove("swap removes one inversion", z.Implies(c_swap, inv(x, y) - inv(post_left, post_right) == 1))
    prove("other inversions conserved",
          z.Implies(c_swap, z.And(
              z.Implies(index < p, inv(third,x)+inv(third,y) == inv(post_third,post_left)+inv(post_third,post_right)),
              z.Implies(index > p+1, inv(x,third)+inv(y,third) == inv(post_left,post_third)+inv(post_right,post_third)))))
    return dict(sha256=images, obligations=checks,
                lookup=dict(codePoints=len(stage1)*256, propertyRecords=records,
                            combiningClasses=sorted(classes),
                            tableSha256={k: hashlib.sha256(v).hexdigest() for k, v in data.items()}),
                scope="Hand-transcribed canonical-order loop after decomposition, for a shared valid "
                      "aligned nonwrapping buffer of Unicode-range words or negative markers and identical "
                      "combining-class tables. Both begin at zero, exit at pos >= length-1, and preserve "
                      "length. The finite inversion count and length minus cursor decrease lexicographically. "
                      "Callback, decoding, expansion and entry conditions are separate.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    args.report.write_text(json.dumps(verify(args.original, args.candidate), indent=2) + "\n")
