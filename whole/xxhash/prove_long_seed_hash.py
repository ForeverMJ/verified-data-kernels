"""Prove the long zero-seeded XXH128 call used for generator seeding."""
import argparse
import hashlib
import json
from pathlib import Path

import claripy
from capstone.x86 import X86_OP_MEM, X86_REG_RIP
from prove_secret_entry import bind
from prove_short_digest3 import compare_products, projects
from prove_transition3 import equal
from prove_long_acc3 import size_at_least
from prove_reset3 import default_secret
from prove_update_loop import DIGEST
from prove_zero_seed_blocks import controller, geometry, STARTS


def public(images,providers):
    n=size_at_least("length",241)
    raw=claripy.BVS("input",64)
    src=claripy.If(claripy.And(raw!=0,raw.ULE(~n)),raw,claripy.BVV(0x60004001,64))
    lanes=claripy.BVS("post_final_stripe",512)
    permitted={}
    events=[]
    for side,(image,(project,_)) in enumerate(zip(images,providers)):
        module=project.loader.main_object
        base=module.mapped_base
        bind(project,"XXH3_128bits_withSeed")
        key,contents=default_secret(project,bool(side))
        if side==0:
            c_key=contents
            start,end=0x406f,0x425d
        else:
            assert contents==c_key
            start,end=0x18138,0x1813d
            ins,=project.arch.capstone.disasm(project.loader.memory.load(base+start,5),base+start)
            assert ins.mnemonic=="call" and ins.operands[0].imm==base+0x155e0
            alias=module.get_symbol("XXH128")
            thunk,=project.arch.capstone.disasm(project.loader.memory.load(alias.rebased_addr,alias.size),alias.rebased_addr)
            operand,=thunk.operands
            assert operand.type==X86_OP_MEM and operand.mem.base==X86_REG_RIP and operand.mem.index==0
            assert thunk.mnemonic=="jmp" and project.loader.memory.unpack_word(thunk.address+thunk.size+thunk.operands[0].mem.disp)==module.get_symbol("XXH3_128bits_withSeed").rebased_addr
        def accumulate(st,rust=bool(side),key=key):
            r=st.regs
            sp=st.solver.eval_one(r.rsp)
            if rust:
                equal(st,r.rdi==sp+0x128,r.rsi==src,r.rdx==n,r.rcx==key,r.r8==192)
                out=sp+0x128
                clobbers=("rax","rcx","rdx","rdi","rsi","r8","r9","r10","r11")
            else:
                equal(st,r.rdi==src,r.r10==n,r.r12==0,r.rbx==n-1,
                      r.r11==claripy.LShR(n-1,10),(sp&15)==0)
                out=sp
                r.r9=out
                # Only the lane address, length and stack pointer remain live here.
                clobbers=("rax","rbx","rcx","rdx","rdi","rsi","rbp","r8","r11","r12","r13","r14","r15")
            st.memory.store(out,lanes,size=64)
            for reg in (*clobbers,*(f"ymm{i}" for i in range(16))):
                setattr(r,reg,claripy.BVS("post_"+reg,getattr(r,reg).size()))
            r.cc_op=0
            r.cc_dep1=claripy.BVS("post_flags",64)
            events.append(rust)
        project.hook(base+start,accumulate,length=end-start)
        permitted[image]={base+start}
    paired=compare_products(providers,images,128,("XXH128",[src,n,0],"unsigned long f(void *,unsigned long,unsigned long)"),
                            None,[],[src,n,lanes],allowed_hooks=permitted)
    assert events==[False,True]
    return paired


if __name__=="__main__":
    cli=argparse.ArgumentParser()
    for name in ("original","candidate","report"):
        cli.add_argument(name,type=Path)
    args=cli.parse_args()
    images=args.original,args.candidate
    for image,side in zip(images,("c","rust")):
        assert hashlib.sha256(image.read_bytes()).hexdigest()==DIGEST[side]
    providers=projects(images)
    controls={phase:controller(providers[0][0],phase) for phase in STARTS}
    count=public(images,providers)
    args.report.write_text(json.dumps(dict(sha256=DIGEST,geometry=geometry(),controller=controls,pairedProducts=count,
        prerequisites=["release-oneshot3-stripes.json","release-long-acc3.json","release-direct-update3.json"],
        domain="XXH128 and locally bound XXH3_128bits_withSeed with seed zero, any valid disjoint "
               "nonwrapping input of 241..PTRDIFF_MAX bytes, all input byte values.",
        result="Equal complete 128-bit return. Both use the same initial lanes, consume all complete "
               "16-stripe blocks with scrambling, process the remaining complete stripes, apply the "
               "same final overlapping stripe and merge the lanes using the same default key."),indent=2)+"\n")
