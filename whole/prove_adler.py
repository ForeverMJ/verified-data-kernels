"""Compare the actual C and Rust Adler entry points for empty and one-byte updates."""
import argparse
import hashlib
import json
from pathlib import Path
import claripy
from prove_scalars import paths,sat

def verify(original,candidate):
    seed=claripy.BVS("seed",64,explicit_name=True)
    byte=claripy.BVS("byte",8,explicit_name=True)
    addr=0x60003000
    verdicts=[]
    for name,ctype in [("adler32","unsigned int"),("adler32_z","unsigned long")]:
        for length,pointer in [(0,0),(0,addr),(1,addr)]:
            result=[paths(binary,name,[seed,pointer,length],signature=f"unsigned long f(unsigned long, void *, {ctype})",
                          buffer=(addr,byte) if pointer else None,width=64,inputs=[seed,byte])
                    for binary in (original,candidate)]
            def differs(mask):
                return claripy.Or(*(claripy.And(a,b,x!=(y^mask)) for a,x in result[0] for b,y in result[1]))
            assert not sat(differs(0)) and sat(differs(1))
            verdicts.append(dict(api=name,length=length,bufferAddress=hex(pointer),
                                 cPaths=len(result[0]),rustPaths=len(result[1]),difference="unsat",invertedResultBit="sat"))
    return verdicts

if __name__=="__main__":
    cli=argparse.ArgumentParser()
    for name in ["original","candidate","report"]:cli.add_argument(name,type=Path)
    args=cli.parse_args()
    digest=lambda f:hashlib.sha256(f.read_bytes()).hexdigest()
    data=dict(abi="System V AMD64",seedDomain="all 64 bits",byteDomain="all eight bits when length=1",
              originalSha256=digest(args.original),candidateSha256=digest(args.candidate),
              cases=verify(args.original,args.candidate))
    args.report.write_text(json.dumps(data,indent=2)+"\n")
