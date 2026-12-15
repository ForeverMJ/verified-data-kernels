"""Check the decompose_custom cursor and capacity arithmetic in both pinned ELFs."""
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
        raise ValueError("re-audit the cursor instruction summaries for these images")

    read, length, width, written, capacity, base, count = z.BitVecs(
        "read length width written capacity base count", 64)
    max_input = 2**63 - 1
    max_output = max_input // 8
    claims = []

    def prove(label, assumptions, conclusion):
        solver = z.Solver()
        solver.set(timeout=2000)
        solver.add(*assumptions, z.Not(conclusion))
        if solver.check() != z.unsat:
            raise ValueError(label)
        claims.append(label)

    # C 20b5..20e0 and 2167..2185, Rust 68b35..68b3e and 68c6c..68c9a.
    cursors = [read >= 0, width >= 1, width <= 4]
    prove("NUL-mode overflow guards agree", cursors,
          (max_input - read < width) == (width > (read ^ max_input)))
    prove("bounded successful decode advances without signed overflow",
          [*cursors, length > read, width <= length - read],
          z.And(width <= (read ^ max_input), read + width > read, read + width <= length))

    # C 20f9..211a and Rust 68ca9..68cdb. Positive capacity requires
    # caller storage. Once full, C can still pass an advanced pointer.
    valid = [written >= 0, written <= max_output, capacity >= 0,
             z.Implies(base == 0, capacity == 0)]
    c_room = z.If(written >= capacity, 0, capacity - written)
    c_pointer = z.If(base == 0, 0, base + 4*written)
    rust_stores = z.And(base != 0, capacity > written)
    rust_room = z.If(rust_stores, capacity - written, 0)
    rust_pointer = z.If(rust_stores, base + 4*written, 0)
    prove("same remaining word capacity", valid, c_room == rust_room)
    prove("same output pointer whenever a word can be written", valid,
          z.Implies(c_room > 0, c_pointer == rust_pointer))
    # After decompose_char, both propagate any negative count. Compare
    # the opposite operand orders of the signed jumps at 2134 and 68cff.
    c_over = max_output - written < count
    rust_over = count > max_output - written
    prove("identical error, overflow and next output cursor", valid,
          z.If(count < 0, count, z.If(c_over, -2, written + count)) ==
          z.If(count < 0, count, z.If(rust_over, -2, count + written)))
    prove("successful output advance preserves the loop bound",
          [*valid, count >= 0, z.Not(rust_over)],
          z.And(written + count >= written, written + count <= max_output))
    return dict(images=images, obligations=claims,
                scope="Manual x86-64 cursor summaries assuming equal successful decode widths and "
                      "equal decompose_char counts. Nonnegative capacities with storage for any "
                      "positive capacity. No output-pointer equality is required at zero room. "
                      "Callback effects, callee writes and canonical ordering are separate.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    args.report.write_text(json.dumps(verify(args.original, args.candidate), indent=2) + "\n")
