"""Symbolic UTF-8 iteration on disjoint buffers, all four-byte prefixes and signed lengths."""
import hashlib
import json
from pathlib import Path
import sys
import claripy

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from prove_scalars import paths,sat

original,candidate,report=map(Path,sys.argv[1:])
prefix=claripy.BVS("prefix",32,explicit_name=True)
length=claripy.BVS("length",64,explicit_name=True)
src,dst=0x60001000,0x60002000
# ABI returns ssize_t; use the whole 64-bit register.
ref,actual=(paths(binary,"utf8proc_iterate",[src,length,dst],signature="long f(void *, long, void *)",
                  buffer=(src,prefix),width=64,inputs=[prefix,length],output_word=dst)
            for binary in (original,candidate))
def differs(mask):
    return claripy.Or(*(claripy.And(a,b,x!=(y^mask)) for a,x in ref for b,y in actual))
assert not sat(differs(0))
assert sat(differs(1))
report.write_text(json.dumps(dict(function="utf8proc_iterate",abi="Linux x86-64 System V",
    sourceSha256=hashlib.sha256(original.read_bytes()).hexdigest(),
    candidateSha256=hashlib.sha256(candidate.read_bytes()).hexdigest(),
    inputs="all 32 prefix bits, all 64 length bits, disjoint valid source and destination at fixed concrete addresses",
    compared="signed return length and complete output codepoint",
    cPaths=len(ref),rustPaths=len(actual),uncoveredInputs="unsat",differentResult="unsat",invertedBitControl="sat"),indent=2)+"\n")
