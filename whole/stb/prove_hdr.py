"""Compare the memory HDR recognizer on arbitrary short, valid input buffers."""
from pathlib import Path
import hashlib
import json
import sys
import claripy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from prove_scalars import paths, sat

ref, port, report = map(Path, sys.argv[1:])
address = 0x61001000
cases = {}
for length in range(13):
    value = claripy.BVS("header", 8*length, explicit_name=True) if length else None
    sets = [paths(binary, "stbi_is_hdr_from_memory", [address,length], signature="int f(void *, int)",
                  buffer=(address,value) if length else None, inputs=[value] if length else [],
                  stack_canary=True,max_steps=500) for binary in (ref,port)]
    def differs(mask):
        return claripy.Or(*(claripy.And(a,b,x!=(y^mask)) for a,x in sets[0] for b,y in sets[1]))
    assert not sat(differs(0)) and sat(differs(1)), length
    cases[length] = dict(inputBits=length*8, cPaths=len(sets[0]), rustPaths=len(sets[1]),
                         differentReturn="unsat", uncoveredInputs="unsat", invertedBitControl="sat")
report.write_text(json.dumps(dict(abi="Linux x86-64 System V",function="stbi_is_hdr_from_memory",
                      address=address,stackCanary="arbitrary shared 64-bit value",
                      referenceSha256=hashlib.sha256(ref.read_bytes()).hexdigest(),
                      candidateSha256=hashlib.sha256(port.read_bytes()).hexdigest(),lengths=cases), indent=2)+"\n")
