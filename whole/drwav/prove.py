"""Binary equivalence of the signed and unsigned little-endian integer readers."""
import hashlib
import json
from pathlib import Path
import sys

import claripy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from prove_scalars import paths, sat

original, candidate, report = map(Path, sys.argv[1:])
results = {}
for bits in (16, 32, 64):
    data = claripy.BVS("data", bits, explicit_name=True)
    for sign in ("s", "u"):
        name = f"drwav_bytes_to_{sign}{bits}"
        cases = []
        for offset in range(bits // 8):
            ptr = 0x60001000 + offset
            left, right = (paths(image, name, [ptr], signature="unsigned long f(void *)",
                                 width=bits, buffer=(ptr, data), inputs=[data])
                           for image in (original, candidate))
            def differs(mask):
                return claripy.Or(*(claripy.And(a, b, x != (y ^ mask))
                                    for a, x in left for b, y in right))
            assert not sat(differs(0)) and sat(differs(1)), (name, offset)
            cases.append(hex(ptr))
        results[name] = dict(inputBits=bits, addresses=cases, differentReturn="unsat",
                             invertedBitControl="sat")
report.write_text(json.dumps(dict(abi="Linux x86-64 System V", functions=results,
    originalSha256=hashlib.sha256(original.read_bytes()).hexdigest(),
    candidateSha256=hashlib.sha256(candidate.read_bytes()).hexdigest()), indent=2) + "\n")
