"""Compare the two LZ4 buffer-size functions for every signed 32-bit argument."""
import hashlib
import json
from pathlib import Path
import sys

import claripy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from prove_scalars import paths, sat

reference, candidate, report = map(Path, sys.argv[1:4])
supported = ("LZ4_compressBound", "LZ4_decoderRingBufferSize")
selected = sys.argv[4:] or supported
if not set(selected) <= set(supported):
    raise ValueError(selected)
cases = {}
for name in selected:
    value = claripy.BVS("input", 32, explicit_name=True)
    c, rust = (paths(binary, name, [value], signature="int f(int)") for binary in (reference, candidate))
    def differs(mask):
        return claripy.Or(*(claripy.And(pc, pr, a != (b ^ mask))
                            for pc, a in c for pr, b in rust))
    assert not sat(differs(0)) and sat(differs(1)), name
    cases[name] = dict(inputs="every 32-bit int", cPaths=len(c), rustPaths=len(rust),
                       differentReturn="unsat", invertedBitControl="sat")
report.write_text(json.dumps(dict(abi="System V AMD64",functions=cases,
    originalSha256=hashlib.sha256(reference.read_bytes()).hexdigest(),
    candidateSha256=hashlib.sha256(candidate.read_bytes()).hexdigest()),indent=2)+"\n")
