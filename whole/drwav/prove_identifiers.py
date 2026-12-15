"""Check both compiled identifier predicates against the pinned Linux C ABI."""
import argparse
import hashlib
import json
from pathlib import Path
import sys

import claripy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from prove_scalars import paths, sat


def predicate(image, name, size):
    words = []
    pointers = []
    windows = []
    for operand in ("left", "right"):
        word = claripy.BVS(operand, size * 8)
        address = claripy.BVS(operand + "_address", 64)
        valid = claripy.And(address != 0, address.ULE((1 << 64) - 1 - size))
        ptr = claripy.If(valid, address, claripy.BVV(0x60002000, 64))
        words.append(word)
        pointers.append(ptr)
        windows.append((ptr, word, ptr, size))

    left, right = words
    equal = left == right
    if name == "drwav_fourcc_equal":
        # C promotes each right-hand plain char to a signed int on this host.
        equal = claripy.And(equal, (right & 0x80808080) == 0)
    expected = claripy.If(equal, claripy.BVV(1, 32), claripy.BVV(0, 32))
    cases = paths(image, name, pointers, signature="unsigned int f(void *,void *)",
                  inputs=words + pointers, symbolic_read_windows=windows,
                  relative_window_bounds=True)
    for guard, actual in cases:
        solver = claripy.Solver()
        solver.add(claripy.And(guard, actual != expected))
        if solver.satisfiable():
            a, b, want, got = solver.batch_eval([left, right, expected, actual], 1)[0]
            return dict(result="different", leftHex=a.to_bytes(size, "big").hex(),
                        rightHex=b.to_bytes(size, "big").hex(), expected=want, actual=got)
    assert all(any(sat(claripy.And(guard, value == n)) for guard, value in cases)
               for n in (0, 1))
    return dict(result="equal", paths=len(cases))


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("proof checks require Python assertions")
    parser = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    images = {"original": args.original, "candidate": args.candidate}
    digests = {k: hashlib.sha256(v.read_bytes()).hexdigest() for k, v in images.items()}
    inventory = Path(__file__).resolve().parents[1] / "inventory/alaw.json"
    assert digests["original"] == json.loads(inventory.read_text())["sha256"]
    results = {name: {k: predicate(image, name, size) for k, image in images.items()}
               for name, size in (("drwav_guid_equal", 16), ("drwav_fourcc_equal", 4))}
    args.report.write_text(json.dumps(dict(sha256=digests, functions=results,
        domain="Two valid readable objects of the required size at arbitrary nonwrapping "
               "addresses disjoint from the private stack; all byte values. System V AMD64 "
               "with signed plain char. Complete 32-bit return and no caller writes."),
        indent=2) + "\n")
    if any(result["result"] != "equal" for pair in results.values() for result in pair.values()):
        sys.exit(1)
