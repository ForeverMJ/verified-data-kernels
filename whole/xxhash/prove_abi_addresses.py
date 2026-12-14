"""Prove address-independent xxHash conversions, classic resets and complete state copies."""
import argparse
import hashlib
import json
from pathlib import Path

import claripy

from prove_copy import check_tail_call
from prove_short_digest3 import paths, sat, normalize
from prove_update_loop import DIGEST
from prove_update import Copy, load

DST,SRC=0x60002000,0x60004000


def address(name,size,align):
    raw=claripy.BVS(name,64)
    return claripy.If(claripy.And(raw!=0,raw.ULE((1<<64)-1-size),(raw&(align-1))==0),raw,claripy.BVV(DST,64))


def require(results,expected):
    if not isinstance(expected, int):
        expected = normalize(claripy.simplify(expected))
    for guard,value in results:
        assert not sat(claripy.And(guard,normalize(claripy.simplify(value))!=expected))
    return len(results)


def check(images):
    results={}
    for bits in (32,64,128):
        size=bits//8
        ptr=address("canonical_ptr",size,1)
        word=claripy.BVS("hash",bits)
        old=claripy.BVS("old",bits)
        args=[word] if bits<128 else [word[63:0],word[127:64]]
        argtype={32:"unsigned int",64:"unsigned long",128:"unsigned long, unsigned long"}[bits]
        for write in (False,True):
            name=f"XXH{bits}_"+("canonicalFromHash" if write else "hashFromCanonical")
            cases=[]
            for image in images:
                if write:
                    out=paths(image,name,[ptr,*args],signature=f"void f(void *,{argtype})",buffer=(DST,old),
                              write=True,write_base=ptr,inputs=[ptr,word,old])
                else:
                    out=paths(image,name,[ptr],signature="unsigned long f(void *)",width=bits,
                              read_buffer=(SRC,word),read_base=ptr,inputs=[ptr,word])
                cases.append(require(out,word))
            results[name]=cases
    for family,size,align in (("32",48,4),("64",88,8),("3",576,64)):
        dst,src=address("destination",size,align),address("source",size,align)
        data,old=[claripy.BVS(name,size*8) for name in ("state","previous")]
        name=f"XXH{family}_copyState"
        cases=[]
        for i,image in enumerate(images):
            if i and family=="3":
                check_tail_call(image,name,size)
                cases.append("verified memmove tail call")
            else:
                out=paths(image,name,[dst,src],signature="void f(void *,void *)",write=True,write_base=dst,
                          buffer=(DST,old),read_buffer=(SRC,data),read_base=src,inputs=[dst,src,old,data],max_steps=180)
                cases.append(require(out,data))
        results[name]=cases
        if family=="3":continue
        name=f"XXH{family}_reset"
        bits=int(family)
        seed=claripy.BVS("seed",bits)
        args=[dst,seed]
        ctype="unsigned int" if bits==32 else "unsigned long"
        runs=[paths(img,name,args,signature=f"int f(void *,{ctype})",write=True,write_base=dst,
                    buffer=(DST,old),width=32,include_write_return=True,inputs=[dst,seed,old]) for img in images]
        for a,x in runs[0]:
            for b,y in runs[1]:
                assert not sat(claripy.And(a,b,normalize(claripy.simplify(x))!=normalize(claripy.simplify(y))))
        results[name]=[len(run) for run in runs]
    results["XXH_versionNumber"]=[require(paths(img,"XXH_versionNumber",[],signature="unsigned int f(void)"),805) for img in images]
    state = claripy.BVS("caller_state", 64)
    length = claripy.BVS("length", 64)
    for name in ("XXH32_update", "XXH64_update", "XXH3_64bits_update", "XXH3_128bits_update"):
        cases = []
        for image in images:
            project, _ = load(image, Copy)
            out = paths(image, name, [state, 0, length], project=project,
                        signature="int f(void *,void *,unsigned long)", stack_canary=True,
                        inputs=[state, length])
            cases.append(require(out, 0))
        results[name + "(state,NULL,length)"] = cases
    return results


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    for name in ("original","candidate","report"):
        parser.add_argument(name,type=Path)
    args=parser.parse_args()
    images=args.original,args.candidate
    for img,side in zip(images,("c","rust")):
        assert hashlib.sha256(img.read_bytes()).hexdigest()==DIGEST[side]
    args.report.write_text(json.dumps(dict(sha256=DIGEST,functions=check(images),
        domain="Arbitrary valid nonwrapping caller addresses, all canonical bytes, all seeds and "
               "initial state bytes. State alignment 4, 8 and 64 for XXH32, XXH64 and XXH3. "
               "Disjoint source, destination and private stack, standard libc memmove.",
        result="Exact version number, native hash and canonical bytes, classic reset return and "
               "complete state, all destination bytes of each copy, and success without state access for all four null-input update entries for every size_t value."),indent=2)+"\n")
