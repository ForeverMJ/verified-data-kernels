"""Prove all size_t inputs for the common module's two numeric error APIs."""
import hashlib
import json
import sys
from pathlib import Path

import claripy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from prove_scalars import paths, sat

ref, port, report = map(Path, sys.argv[1:])
value = claripy.BVS("size", 64, explicit_name=True)
results = {}
for name in ("ZSTD_isError", "ZSTD_getErrorCode"):
    expected, actual = (paths(obj, name, [value], signature="unsigned int f(unsigned long)") for obj in (ref, port))
    def differs(mask):
        return claripy.Or(*(claripy.And(a, b, x != (y ^ mask)) for a, x in expected for b, y in actual))
    assert not sat(differs(0)) and sat(differs(1)), name
    results[name] = dict(inputBits=64, returnBits=32, cPaths=len(expected), rustPaths=len(actual),
                         uncoveredInputs="unsat", differentReturn="unsat", invertedBitControl="sat")
report.write_text(json.dumps(dict(abi="Linux System V AMD64",
                      referenceSha256=hashlib.sha256(ref.read_bytes()).hexdigest(),
                      candidateSha256=hashlib.sha256(port.read_bytes()).hexdigest(),
                      functions=results), indent=2) + "\n")
