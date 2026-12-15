"""Check the digest of all caller-owned XXH32/64 states with valid buffer counts."""
import argparse
import hashlib
import json
from pathlib import Path
import sys

import claripy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from prove_scalars import paths, sat
from bitvectors import normalize


def verify(original, candidate, bits, prefix=""):
    address = claripy.BVS("caller_state_address",64,explicit_name=True)
    stripe = bits // 2
    size, count_offset = (48, 40) if bits == 32 else (88, 72)
    name = f"{prefix}XXH{bits}_digest"
    cases = []
    for count in range(stripe):
        state = [claripy.BVS(f"s{i}", 8, explicit_name=True) for i in range(size)]
        for i in range(4):
            state[count_offset+i] = claripy.BVV((count >> (8*i)) & 255, 8)
        if bits == 64:
            # XXH64 uses the low length bits as its residue.
            state[0] = (state[0] & 0xe0) | count
        blob = claripy.Concat(*state)
        signature = ("unsigned int" if bits == 32 else "unsigned long") + " f(void *)"
        results = []
        for image in (original, candidate):
            outcomes = paths(image, name, [address], signature=signature, width=bits,
                             read_buffer=(0x60004000,blob), read_base=address, inputs=[blob,address])
            results.append([(cond, normalize(value)) for cond,value in outcomes])
        def different(mask):
            return claripy.Or(*(claripy.And(a,b,x != (y ^ mask))
                                for a,x in results[0] for b,y in results[1]))
        assert not sat(different(0)) and sat(different(1)), (name,count)
        cases.append(dict(bufferedBytes=count, referencePaths=len(results[0]), candidatePaths=len(results[1])))
    return dict(function=name, stateAddress="arbitrary valid aligned object, disjoint from private stack, no address wrap", stateBytes=size, cases=cases,
                domain="Arbitrary state bytes except the valid buffer count; for XXH64, total length modulo 32 equals the buffer count.",
                result="All stated inputs covered, different return unsatisfiable, flipped-bit control satisfiable.")

if __name__=="__main__":
    cli=argparse.ArgumentParser()
    for arg in ("original","candidate","report"):
        cli.add_argument(arg,type=Path)
    cli.add_argument("bits",type=int,choices=(32,64))
    cli.add_argument("--zstd", action="store_true", help="Use the Zstd-local XXH symbol")
    args=cli.parse_args()
    result=verify(args.original,args.candidate,args.bits,"ZSTD_" if args.zstd else "")
    result.update(abi="Linux AMD64 System V", originalSha256=hashlib.sha256(args.original.read_bytes()).hexdigest(),
                  candidateSha256=hashlib.sha256(args.candidate.read_bytes()).hexdigest())
    args.report.write_text(json.dumps(result,indent=2)+"\n")
