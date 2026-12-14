"""Verify the exact signed comparator result for two caller-owned hash values."""
import argparse
import hashlib
import json
from pathlib import Path

import claripy
from prove_update_loop import DIGEST
from prove_short_digest3 import paths, sat


def check(image):
    pointers = []
    values = []
    windows = []
    for name in ("left", "right"):
        raw = claripy.BVS(name + "_address", 64)
        ptr = claripy.If(claripy.And(raw != 0, raw.ULE((1 << 64) - 17)), raw, claripy.BVV(0x60004000,64))
        value = claripy.BVS(name + "_hash", 128)
        pointers.append(ptr)
        values.append(value)
        windows.append((ptr, value.reversed, ptr, 16))
    left, right = values
    expected = claripy.If(left.ULT(right), claripy.BVV(-1,32),
                          claripy.If(left == right, claripy.BVV(0,32), claripy.BVV(1,32)))
    results = paths(image, "XXH128_cmp", pointers, signature="int f(void *,void *)",
                    inputs=[*values,*pointers], symbolic_read_windows=windows)
    assert not sat(claripy.Not(claripy.Or(*(guard for guard, _ in results))))
    for guard, value in results:
        assert not sat(claripy.And(guard, value != expected))
    for wanted in (-1, 0, 1):
        assert any(sat(claripy.And(guard, value == wanted)) for guard, value in results)
    return len(results)


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    for name in ("original", "candidate", "report"):
        cli.add_argument(name, type=Path)
    args = cli.parse_args()
    paths_per_image = {}
    for side, image in (("c", args.original), ("rust", args.candidate)):
        assert hashlib.sha256(image.read_bytes()).hexdigest() == DIGEST[side]
        paths_per_image[side] = check(image)
    args.report.write_text(json.dumps(dict(sha256=DIGEST, paths=paths_per_image,
        domain="Two readable 16-byte Linux AMD64 hash objects at arbitrary nonnull addresses "
               "with nonwrapping ends, disjoint from the private stack. Operand bytes are unconstrained, "
               "which includes all consistent contents of overlapping or identical objects.",
        result="Exact signed return -1, 0 or 1 from unsigned 128-bit order. No caller memory writes."),
        indent=2) + "\n")
