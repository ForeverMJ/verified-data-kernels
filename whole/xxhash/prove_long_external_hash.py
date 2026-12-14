"""Compose long caller-secret XXH3 one-shot calls through both public returns."""
import argparse
import hashlib
import json
from pathlib import Path

import claripy

from prove_external_blocks import controller, arithmetic, MAX_KEY, PHASES
from prove_long_acc3 import INITIAL,size_at_least
from prove_short_digest3 import compare_products,projects
from prove_transition3 import equal
from prove_update_loop import DIGEST


def valid_ptr(name,size,fallback):
    raw=claripy.BVS(name,64)
    return claripy.If(claripy.And(raw!=0,raw.ULE(~size)),raw,claripy.BVV(fallback,64))


def public(images,bits,combined):
    providers=projects(images,("long128","merge3"))
    n=size_at_least("length",241)
    raw=claripy.BVS("key_length",64)
    size=claripy.If(claripy.And(raw.UGE(136),raw.ULE(MAX_KEY)),raw,claripy.BVV(136,64))
    src=valid_ptr("source",n,0x60004001)
    key=valid_ptr("key",size,0x60008003)
    lanes=claripy.BVS("final_lanes",512)
    seed=claripy.BVS("seed",64)
    depth=claripy.LShR(size-64,3)
    allowed={}
    seen=[]
    for rust,(image,(p,_)) in enumerate(zip(images,providers)):
        base=p.loader.main_object.mapped_base
        if rust:
            start=((0x17dc8 if combined else 0x17d13) if bits==64 else (0x183ab if combined else 0x18323))
            end=start+5
            op,=p.arch.capstone.disasm(p.loader.memory.load(base+start,5),base+start)
            assert op.mnemonic=="call" and op.operands[0].imm==base+0x155e0
        else:
            start,end=(0x361b,0x3817) if bits==64 else (0x3b2f,0x3d2a)
            op,=p.arch.capstone.disasm(p.loader.memory.load(base+start,3),base+start)
            assert op.mnemonic=="div" and op.op_str==("rbp" if bits==64 else "r12")
        def accumulate(st,rust=bool(rust)):
            r=st.regs
            sp=st.solver.eval_one(r.rsp)
            if rust:
                out=sp
                equal(st,r.rdi==out,r.rsi==src,r.rdx==n,r.rcx==key,r.r8==size)
                preserved=("rbp","rbx","r12","r13","r14","r15")
            else:
                out=sp+32
                equal(st,r.rax==n-1,r.rdx==0,r.r13==depth,r.xmm0==(INITIAL[1]<<64)+INITIAL[0],(out&15)==0)
                if bits==64:
                    equal(st,r.rdi==n-1,r.rsi==size-64,r.r15==src,r.r12==n,r.rbx==key,r.rcx==size,r.rbp==depth*64)
                    r.rdi=out
                    preserved=("rdi","rbx","r12")
                else:
                    equal(st,r.rsi==n-1,r.rcx==size-64,r.rdi==src,r.rbx==n,r.r11==key,r.r15==size,r.r12==depth*64,r.r9==out)
                    preserved=("r9","r11","r15","rbx")
            st.memory.store(out,lanes,size=64)
            for reg in ("rax","rbx","rcx","rdx","rdi","rsi","rbp","r8","r9","r10","r11","r12","r13","r14","r15",*(f"ymm{i}" for i in range(16))):
                if reg not in preserved:
                    setattr(r,reg,claripy.BVS("post_"+reg,getattr(r,reg).size()))
            r.cc_op=0
            r.cc_dep1=claripy.BVS("post_flags",64)
            seen.append(rust)
        p.hook(base+start,accumulate,length=end-start)
        allowed[image]={base+start}
    args=[src,n,key,size]
    types=["void *","unsigned long","void *","unsigned long"]
    name=f"XXH3_{bits}bits_withSecret"
    if combined:
        args.append(seed)
        types.append("unsigned long")
        name+="andSeed"
    windows=[(key+11,claripy.BVS("low_key_bytes",512),key,size)]
    if bits==128:
        windows.append((key+size-75,claripy.BVS("high_key_bytes",512),key,size))
    count=compare_products(providers,images,bits,(name,args,"unsigned long f("+", ".join(types)+")"),
                           None,[],[src,n,key,size,seed,lanes,*(w[1] for w in windows)],
                           allowed_hooks=allowed,read_windows=windows)
    assert seen==[False,True]
    return dict(name=name,pairedProducts=count)


if __name__=="__main__":
    cli=argparse.ArgumentParser()
    for name in ("original","candidate","report"):
        cli.add_argument(name,type=Path)
    args=cli.parse_args()
    images=args.original,args.candidate
    for image,side in zip(images,("c","rust")):
        assert hashlib.sha256(image.read_bytes()).hexdigest()==DIGEST[side]
    baseline=projects(images)[0][0]
    rules=arithmetic()
    controls={bits:{phase:controller(baseline,bits,phase) for phase in PHASES} for bits in (64,128)}
    cases=[public(images,bits,combined) for bits in (64,128) for combined in (False,True)]
    args.report.write_text(json.dumps(dict(sha256=DIGEST,integerLemmas=rules,controllers=controls,cases=cases,
        prerequisites=["release-oneshot3-stripes.json","release-long-acc3.json","release-direct-update3.json"],
        maxSecretBytes=MAX_KEY,
        domain="Valid nonwrapping disjoint input and key ranges, disjoint from the private stack. Input "
               "length 241..PTRDIFF_MAX, key length at least 136, and 64 times floor((key length - 64)/8) "
               "representable as an unsigned 64-bit count. Arbitrary byte contents and seeds.",
        result="Both full returns agree for both secret modes. The controllers use the same quotient, "
               "remainder, stripe order, key positions and final overlapping stripe."),indent=2)+"\n")
