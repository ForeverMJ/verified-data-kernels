"""Compare decoder size queries and the optional encoder bound on all size_t inputs."""
import argparse
import hashlib
import json
from pathlib import Path
import sys
import claripy

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from prove_scalars import paths, sat

cli=argparse.ArgumentParser()
for arg in ("original","candidate","report"):
    cli.add_argument(arg,type=Path)
cli.add_argument("--encoder",action="store_true")
args=cli.parse_args()
functions={"ZSTD_estimateDCtxSize":0,"ZSTD_decodingBufferSize_min":2,"ZSTD_estimateDStreamSize":1}
if args.encoder:
    functions["ZSTD_compressBound"]=1
results={}
for name,count in functions.items():
    words=[claripy.BVS(f"size_{n}",64,explicit_name=True) for n in range(count)]
    signature="unsigned long f("+(", ".join(["unsigned long"]*count) or "void")+")"
    ref,port=[paths(so,name,words,signature=signature,width=64,inputs=words) for so in (args.original,args.candidate)]
    def diff(mask):
        return claripy.Or(*(claripy.And(a,b,x!=(y^mask)) for a,x in ref for b,y in port))
    assert not sat(diff(0)) and sat(diff(1)),name
    results[name]=dict(symbolicArgumentBits=count*64,cPaths=len(ref),rustPaths=len(port),
                       uncoveredInputs="unsat",differentReturn="unsat",invertedBitControl="sat")
args.report.write_text(json.dumps(dict(abi="Linux AMD64 System V, internal calls bound to the tested ELF",
                        originalSha256=hashlib.sha256(args.original.read_bytes()).hexdigest(),
                        candidateSha256=hashlib.sha256(args.candidate.read_bytes()).hexdigest(),
                        functions=results),indent=2)+"\n")
