"""Compare all nine XXH3 one-shot exports for messages through 240 bytes."""
import argparse
from concurrent.futures import ProcessPoolExecutor
import hashlib
import json
from pathlib import Path

import claripy
from prove_short_digest3 import SECRET, compare_products, projects
from prove_update_loop import DIGEST

def shot(projs,imgs,n,bits,mode,null=False):
    seed=claripy.BVS("seed",64,explicit_name=True)
    data=claripy.BVS("message",8*max(1,n),explicit_name=True)
    secret=claripy.BVS("key",136*8,explicit_name=True)
    raw=claripy.BVS("key_size",63,explicit_name=True).zero_extend(1)
    size=claripy.If(raw.ULT(136),claripy.BVV(136,64),raw)
    source=0 if null else 0x60004001
    args=[source,n]
    types=["void *","unsigned long"]
    name=f"XXH3_{bits}bits"+mode
    if mode=="alias":name="XXH128"
    regions=[]
    if "Secret" in mode:
        args.extend([SECRET,size])
        types.extend(["void *","unsigned long"])
        regions=[(SECRET,secret)]
    if "Seed" in mode or mode=="alias":
        types.append("unsigned long")
        args.append(seed)
    call=name,args,"unsigned long f("+", ".join(types)+")"
    count=compare_products(projs,imgs,bits,call,(source,data) if n else None,regions,[data,seed,size])
    return dict(name=name,length=n,products=count,nullInput=null)


def partition(task):
    imgs,lengths=task
    projs=projects(imgs)
    cases=[]
    for n in lengths:
        for bits in (64,128):
            modes=["","_withSeed","_withSecret","_withSecretandSeed"]
            if bits==128:
                modes.append("alias")
            for mode in modes:
                cases.append(shot(projs,imgs,n,bits,mode))
                if n==0:
                    cases.append(shot(projs,imgs,n,bits,mode,True))
    return cases


if __name__=="__main__":
    cli=argparse.ArgumentParser()
    for name in ("original","candidate","report"):
        cli.add_argument(name,type=Path)
    cli.add_argument("--jobs",type=int,default=1)
    args=cli.parse_args()
    if args.jobs<1:
        cli.error("jobs must be positive")
    imgs=args.original,args.candidate
    for img,side in zip(imgs,("c","rust")):
        assert hashlib.sha256(img.read_bytes()).hexdigest()==DIGEST[side]
    workers=min(args.jobs,241)
    with ProcessPoolExecutor(workers) as pool:
        cases=[c for batch in pool.map(partition,[(imgs,range(i,241,workers)) for i in range(workers)]) for c in batch]
    cases.sort(key=lambda c:(c["name"],c["length"],c["nullInput"]))
    args.report.write_text(json.dumps(dict(sha256=DIGEST,cases=cases,
        domain="Linux AMD64, lengths 0..240, every input byte at 0x60004001, null pointer also checked at length zero. All seeds, caller secrets of every valid size at 0x60008003 with arbitrary contents. ELF-local call binding.",
        observation="Complete 64-bit or 128-bit one-shot return, including XXH128 alias."),indent=2)+"\n")
