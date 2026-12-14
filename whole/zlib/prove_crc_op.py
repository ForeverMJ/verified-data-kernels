"""Check both complete CRC arguments for fixed combination operators in the pinned ELF pair."""
import hashlib
import json
from pathlib import Path
import sys

import claripy
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from prove_scalars import paths, sat

reference, candidate, report = map(Path, sys.argv[1:4])
a, b = (claripy.BVS(n,64,explicit_name=True) for n in ("left","right"))
operators = [int(arg,0) for arg in sys.argv[4:]] or [0, *(1<<i for i in range(32)), 0xffffffff]
cases = []
for op in operators:
    one, two = (paths(binary,"crc32_combine_op",[a,b,op],width=64,inputs=[a,b],
                      signature="unsigned long f(unsigned long,unsigned long,unsigned long)")
                for binary in (reference,candidate))
    def differs(mask):
        return claripy.Or(*(claripy.And(x,y,v!=(w^mask)) for x,v in one for y,w in two))
    assert not sat(differs(0)) and sat(differs(1)), hex(op)
    cases.append(hex(op))
report.write_text(json.dumps(dict(function="crc32_combine_op",inputs="every pair of unsigned long arguments (128 bits) for each listed op",
    abi="System V AMD64",operators=cases,differentReturn="unsat",invertedBitControl="sat",
    originalSha256=hashlib.sha256(reference.read_bytes()).hexdigest(),
    candidateSha256=hashlib.sha256(candidate.read_bytes()).hexdigest()),indent=2)+"\n")
