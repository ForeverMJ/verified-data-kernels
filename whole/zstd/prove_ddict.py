"""Check DDict allocation-size equivalence for every size_t and both public load modes."""
from pathlib import Path
import hashlib
import json
import sys
import claripy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from prove_scalars import paths, sat

ref, port, report = map(Path, sys.argv[1:])
size = claripy.BVS("dict_size", 64, explicit_name=True)
modes = {}
for mode in (0, 1):
    states = [paths(binary, "ZSTD_estimateDDictSize", [size, mode],
                    signature="unsigned long f(unsigned long, unsigned int)", width=64, inputs=[size])
              for binary in (ref, port)]
    def difference(mask):
        return claripy.Or(*(claripy.And(a, b, x != (y ^ mask)) for a,x in states[0] for b,y in states[1]))
    assert not sat(difference(0)) and sat(difference(1))
    modes[mode] = dict(cPaths=len(states[0]), rustPaths=len(states[1]),
                       differentReturn="unsat", uncoveredInputs="unsat", invertedBitControl="sat")
report.write_text(json.dumps(dict(abi="Linux System V AMD64", function="ZSTD_estimateDDictSize",
                      referenceSha256=hashlib.sha256(ref.read_bytes()).hexdigest(),
                      candidateSha256=hashlib.sha256(port.read_bytes()).hexdigest(),
                      sizeBits=64, loadModes=modes),indent=2)+"\n")
