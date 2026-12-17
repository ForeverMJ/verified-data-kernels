"""Compare the full classic update state for the buffered and direct alias regressions."""
import argparse
import hashlib
import json
from pathlib import Path

import claripy
from claripy.errors import ClaripySolverInterruptError
from prove_update import load, normalize, paths, sat

ADDRESS = 0x60002000


def compare_layout(projects, bits, used, offset, length):
    size, buffer = (48, 24) if bits == 32 else (88, 40)
    stripe = bits // 2
    count_offset = buffer + stripe
    raw = claripy.BVS(f"state_{bits}_{used}", size*8)
    low = (raw.get_byte(0) & (256-stripe)) | used
    blob = claripy.Concat(low, raw.get_bytes(1, count_offset-1),
                          claripy.BVV(used, 32).reversed,
                          raw.get_bytes(count_offset+4, size-count_offset-4))
    outputs = []
    for image, project, hook in projects:
        outcomes = paths(image, f"XXH{bits}_update", [ADDRESS, ADDRESS+offset, length],
                         signature="int f(void *,void *,unsigned long)",
                         buffer=(ADDRESS, blob), inputs=[raw], write=True,
                         include_write_return=True, project=project, permitted_hook=hook)
        outputs.append([(guard, normalize(value)) for guard, value in outcomes])
    differs = claripy.Or(*(claripy.And(a, b, x != y)
                           for a, x in outputs[0] for b, y in outputs[1]))
    try:
        return "sat" if sat(differs) else "unsat"
    except ClaripySolverInterruptError:
        # A difference in the combined status and struct must occur in a byte.
        # Preserve each path guard and compare all bytes, including padding.
        for a, x in outputs[0]:
            for b, y in outputs[1]:
                for i in range(size + 4):
                    left = normalize(claripy.simplify(x.get_byte(i)))
                    right = normalize(claripy.simplify(y.get_byte(i)))
                    if sat(claripy.And(a, b, left != right)):
                        return "sat"
        return "unsat"


def check(original, candidate):
    projects = [(image, *load(image)) for image in (original, candidate)]
    cases = []
    for bits, count_offset in ((32, 40), (64, 72)):
        stripe = bits // 2
        for used, offset, length in ((stripe-1, count_offset-2, 3), (1, 10, 2*stripe-1)):
            result = compare_layout(projects, bits, used, offset, length)
            cases.append(dict(width=bits, buffered=used, offset=offset, length=length,
                              differentReturnOrState=result))
    return cases


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("proofs require assertions")
    parser = argparse.ArgumentParser()
    for name in ("original", "candidate", "report"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    cases = check(args.original, args.candidate)
    hashes = {key: hashlib.sha256(getattr(args, key).read_bytes()).hexdigest()
              for key in ("original", "candidate")}
    args.report.write_text(json.dumps(dict(sha256=hashes, cases=cases,
        domain="Fixed aligned state address and listed input layouts. Arbitrary common "
               "initial state bytes with specified buffered count and congruent low "
               "length bits. Standard disjoint memcpy and ELF-local code.",
        observation="32-bit status and every final state byte."), indent=2)+"\n")
    if any(row["differentReturnOrState"] != "unsat" for row in cases):
        raise SystemExit("classic update differs for symbolic state-backed input")
