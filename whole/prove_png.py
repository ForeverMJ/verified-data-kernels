"""Symbolic byte contents at four concrete, valid buffer alignments on Linux AMD64."""
import argparse
import hashlib
import json
from pathlib import Path
import claripy
from prove_scalars import paths,sat

NAMES = ("png_get_uint_16","png_get_uint_32","png_get_int_32",
         "png_save_uint_16","png_save_uint_32","png_save_int_32")

def check(c,r,name):
    bits=16 if name.endswith("_16") else 32
    writing="save" in name
    buf=claripy.BVS("initial",bits,explicit_name=True)
    val=claripy.BVS("value",32,explicit_name=True)
    ret="unsigned short" if bits==16 else "unsigned int"
    sig="void f(void *, unsigned int)" if writing else ret+" f(void *)"
    for offset in range(4):
        ptr=0x60001000+offset
        args=[ptr,val] if writing else [ptr]
        ref,actual=(paths(binary,name,args,signature=sig,buffer=(ptr,buf),width=bits,
                          write=writing,inputs=[buf,val]) for binary in (c,r))
        def differs(mask):
            return claripy.Or(*(claripy.And(a,b,x!=(y^mask)) for a,x in ref for b,y in actual))
        if sat(differs(0)) or not sat(differs(1)):raise ValueError(name)
    return dict(bufferAddresses=["0x60001000","0x60001001","0x60001002","0x60001003"],
                symbolicBufferBits=bits,symbolicValueBits=32 if writing else 0,
                compared="final buffer bytes" if writing else "returned integer bits",
                differentResult="unsat",invertedBitControl="sat")

if __name__=="__main__":
    p=argparse.ArgumentParser()
    for arg in ["original","candidate","report"]:p.add_argument(arg,type=Path)
    a=p.parse_args()
    report=dict(originalSha256=hashlib.sha256(a.original.read_bytes()).hexdigest(),
                candidateSha256=hashlib.sha256(a.candidate.read_bytes()).hexdigest(),
                abi="System V x86-64, default pinned libpng configuration",
                functions={n:check(a.original,a.candidate,n) for n in NAMES})
    a.report.write_text(json.dumps(report,indent=2)+"\n")
