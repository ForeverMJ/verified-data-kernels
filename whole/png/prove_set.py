"""Check caller-visible state after PNG setters over all scalar values and object bytes."""
from pathlib import Path
import hashlib
import json
import sys
import claripy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from prove_scalars import paths, sat

ref, port, report = map(Path, sys.argv[1:])
address = 0x62000000
cases = {
    "png_set_user_limits": ("void f(void *, unsigned int, unsigned int)", [32, 32]),
    "png_set_chunk_cache_max": ("void f(void *, unsigned int)", [32]),
    "png_set_chunk_malloc_max": ("void f(void *, unsigned long)", [64]),
    "png_set_benign_errors": ("void f(void *, int)", [32]),
    "png_set_invalid": ("void f(void *, void *, int)", [32]),
}
results = {}
for name, (sig, widths) in cases.items():
    metadata = name == "png_set_invalid"
    size = 384 if metadata else 1248
    init = claripy.BVS("object", size * 8, explicit_name=True)
    values = [claripy.BVS("arg"+str(i), bits, explicit_name=True) for i,bits in enumerate(widths)]
    pointers = [[s, i] for s in (0,0x61000000) for i in (0,address)] if metadata else [[s] for s in (0,address)]
    if name == "png_set_benign_errors":
        pointers = [[address]]  # The upstream function dereferences png_ptr unconditionally.
    for ptrs in pointers:
        sets = [paths(lib, name, [*ptrs,*values], signature=sig, buffer=(address, init),
                      write=True, inputs=[init,*values]) for lib in (ref,port)]
        def mismatch(mask):
            return claripy.Or(*(claripy.And(a,b,x!=(y^mask)) for a,x in sets[0] for b,y in sets[1]))
        assert not sat(mismatch(0)) and sat(mismatch(1)), (name, ptrs)
    results[name] = dict(argumentBits=widths, objectBytes=size, pointerTuples=pointers,
                         differentFinalObject="unsat", invertedBitControl="sat")
report.write_text(json.dumps(dict(abi="Linux AMD64 System V", objectAddress=address,
                     referenceSha256=hashlib.sha256(ref.read_bytes()).hexdigest(),
                     candidateSha256=hashlib.sha256(port.read_bytes()).hexdigest(),
                     functions=results),indent=2)+"\n")
