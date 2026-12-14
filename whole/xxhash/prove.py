"""Symbolic validation of canonical conversions, value equality and version in the exact ELF pair."""
import hashlib
import json
from pathlib import Path
import sys
import claripy
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from prove_scalars import paths,sat

import argparse
cli=argparse.ArgumentParser()
for arg in ("original","candidate","report"):
    cli.add_argument(arg,type=Path)
cli.add_argument("--zstd",action="store_true",help="Check the namespaced legacy hash APIs in libzstd")
cli.add_argument("--canonical-only",action="store_true",help="Prove just the canonical conversions")
options=cli.parse_args()
original,candidate,report=options.original,options.candidate,options.report
prefix="ZSTD_" if options.zstd else ""
results={}
def normalize(word):
    # AMD64 and Rust often reverse the operands of integer xor or addition.
    # Canonicalize only commutative fixed-width bit-vector operations.
    cache={}
    commutative={"__xor__","__add__","__mul__","__or__","__and__"}
    def visit(node):
        if not isinstance(node,claripy.ast.Base):
            return node
        key=node.hash()
        if key in cache:
            return cache[key]
        if not node.depth or node.depth==1:
            return node
        args=[visit(arg) for arg in node.args]
        if isinstance(node,claripy.ast.BV) and node.op in commutative:
            args.sort(key=lambda arg:arg.hash())
        result=node.make_like(node.op,tuple(args))
        cache[key]=result
        return result
    return visit(word)

def check(name,args,**kwargs):
    reference,port=(paths(img,name,args,**kwargs) for img in [original,candidate])
    reference=[(c,normalize(v)) for c,v in reference]
    port=[(c,normalize(v)) for c,v in port]
    def differs(mask):
        return claripy.Or(*(claripy.And(a,b,x!=(y^mask)) for a,x in reference for b,y in port))
    assert not sat(differs(0)) and sat(differs(1)),name
    return len(reference),len(port)
for bits,ct in [(32,"unsigned int"),(64,"unsigned long long")]:
    word=claripy.BVS("word",bits,explicit_name=True)
    storage=claripy.BVS("buffer",bits,explicit_name=True)
    for write in [False,True]:
        name=prefix+f'XXH{bits}_'+("canonicalFromHash" if write else "hashFromCanonical")
        pcs=[]
        for offset in range(bits//8):
            ptr=0x60002000+offset
            pcs.append(check(name,[ptr,word] if write else [ptr],signature=f"void f(void *, {ct})" if write else ct+" f(void *)",
                             buffer=(ptr,storage),width=bits,write=write,inputs=[word,storage]))
        results[name]=dict(allValueBits=bits,bufferAddresses=[hex(0x60002000+i) for i in range(bits//8)],
                           paths=pcs,difference="unsat",bitFlipControl="sat")
# System V AMD64 passes each 16-byte hash pair in two integer registers.
if not options.zstd:
    low,high=[claripy.BVS(name,64,explicit_name=True) for name in ("hash_low","hash_high")]
    storage=claripy.BVS("canonical_bytes",128,explicit_name=True)
    for write in (False,True):
        name="XXH128_"+("canonicalFromHash" if write else "hashFromCanonical")
        cases=[]
        for offset in range(16):
            ptr=0x60002000+offset
            cases.append(check(name,[ptr,low,high] if write else [ptr],
                               signature="void f(void *, unsigned long, unsigned long)" if write else "unsigned long f(void *)",
                               buffer=(ptr,storage),width=128,write=write,inputs=[low,high,storage]))
        results[name]=dict(allValueBits=128,bufferAddresses=[hex(0x60002000+i) for i in range(16)],
                           paths=cases,difference="unsat",bitFlipControl="sat")
if not options.zstd and not options.canonical_only:
    # Exact pinned sizes of the caller-owned host structs; check the entire
    # footprint, including unused bytes, for arbitrary prior contents.
    for bits,size in [(32,48),(64,88)]:
        name=f"XXH{bits}_reset"
        seed=claripy.BVS("reset_seed",bits,explicit_name=True)
        state=claripy.BVS("initial_state",size*8,explicit_name=True)
        address=0x60002000
        pcs=check(name,[address,seed],signature="int f(void *, "+("unsigned int" if bits==32 else "unsigned long")+")",
                  buffer=(address,state),width=32,write=True,include_write_return=True,inputs=[seed,state])
        results[name]=dict(seedBits=bits,stateBytes=size,initialState="arbitrary",stateAddress=hex(address),
                           compared="return code and every final state byte",paths=pcs,difference="unsat",bitFlipControl="sat")
    args=[claripy.BVS("hash"+str(i),64,explicit_name=True) for i in range(4)]
    results["XXH128_isEqual"]=dict(paths=check("XXH128_isEqual",args,signature="int f(unsigned long,unsigned long,unsigned long,unsigned long)",inputs=args),
        allValueBits=256,difference="unsat",bitFlipControl="sat")
if not options.canonical_only:
    for bits,ct in [(32,"unsigned int"),(64,"unsigned long long")]:
        seed=claripy.BVS("seed",bits,explicit_name=True)
        cases=[]
        for length in range(4):
            data=claripy.BVS("bytes",8*length,explicit_name=True) if length else None
            address=0x60001101 if length else 0
            count=check(prefix+"XXH"+str(bits),[address,length,seed],
                        signature=f"{ct} f(void *,unsigned long,{ct})",width=bits,
                        inputs=[seed,data] if length else [seed],
                        buffer=(address,data) if length else None)
            cases.append(dict(length=length,bufferAddress=hex(address),allInputBits=bits+8*length,
                              cPaths=count[0],rustPaths=count[1]))
        results[prefix+"XXH"+str(bits)]=dict(cases=cases,difference="unsat",bitFlipControl="sat")
report.write_text(json.dumps(dict(abi="Linux x86-64 System V",originalSha256=hashlib.sha256(original.read_bytes()).hexdigest(),
                                 candidateSha256=hashlib.sha256(candidate.read_bytes()).hexdigest(),functions=results),indent=2)+"\n")
