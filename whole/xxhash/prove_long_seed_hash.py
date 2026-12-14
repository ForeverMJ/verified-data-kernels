"""Check the long XXH128 public path for zero or arbitrary nonzero seeds."""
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
from prove_seed_blocks import controller, geometry, STARTS


def public(images,providers,seeded=False):
    raw_seed=claripy.BVS("seed",64)
    seed=claripy.If(raw_seed==0,claripy.BVV(1,64),raw_seed) if seeded else claripy.BVV(0,64)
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
            start,end=(0x3e23,0x3ffe) if seeded else (0x406f,0x425d)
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
                actual_key=sp+0x68 if seeded else key
                equal(st,r.rdi==sp+0x128,r.rsi==src,r.rdx==n,r.rcx==actual_key,r.r8==192)
                out=sp+0x128
                clobbers=("rax","rcx","rdx","rdi","rsi","r8","r9","r10","r11")
            else:
                actual_key=sp+64 if seeded else key
                equal(st,r.rdi==src,r.r10==n,r.rbx==n-1,
                      r.r11==claripy.LShR(n-1,10),(sp&15)==0)
                if seeded:equal(st,r.r8==actual_key)
                else:equal(st,r.r12==0)
                out=sp
                r.r9=out
                # Only the lane address, length and stack pointer remain live here.
                clobbers=("rax","rbx","rcx","rdx","rdi","rsi","rbp","r8","r11","r12","r13","r14","r15")
            if seeded:
                for i in range(24):
                    word=int.from_bytes(c_key[8*i:8*i+8],"little")
                    expected=word-seed if i%2 else word+seed
                    equal(st,st.memory.load(actual_key+8*i,8,endness="Iend_LE")==expected)
            st.memory.store(out,lanes,size=64)
            for reg in (*clobbers,*(f"ymm{i}" for i in range(16))):
                setattr(r,reg,claripy.BVS("post_"+reg,getattr(r,reg).size()))
            r.cc_op=0
            r.cc_dep1=claripy.BVS("post_flags",64)
            events.append(rust)
        project.hook(base+start,accumulate,length=end-start)
        permitted[image]={base+start}
    paired=compare_products(providers,images,128,("XXH128",[src,n,seed],"unsigned long f(void *,unsigned long,unsigned long)"),
                            None,[],[src,n,seed,lanes],allowed_hooks=permitted)
    assert events==[False,True]
    return paired


if __name__=="__main__":
    cli=argparse.ArgumentParser()
    for name in ("original","candidate","report"):
        cli.add_argument(name,type=Path)
    cli.add_argument("--nonzero-seed",action="store_true")
    args=cli.parse_args()
    images=args.original,args.candidate
    for image,side in zip(images,("c","rust")):
        assert hashlib.sha256(image.read_bytes()).hexdigest()==DIGEST[side]
    providers=projects(images)
    controls={phase:controller(providers[0][0],phase,args.nonzero_seed) for phase in STARTS}
    count=public(images,providers,args.nonzero_seed)
    args.report.write_text(json.dumps(dict(sha256=DIGEST,geometry=geometry(),controller=controls,pairedProducts=count,
        prerequisites=["release-oneshot3-stripes.json","release-long-acc3.json","release-direct-update3.json"],
        domain=("XXH128 and locally bound XXH3_128bits_withSeed with " + ("any nonzero seed" if args.nonzero_seed else "seed zero") + ", any valid disjoint "
               "nonwrapping input of 241..PTRDIFF_MAX bytes, all input byte values."),
        result="Equal complete 128-bit return. Both use the same initial lanes, consume all complete "
               "16-stripe blocks with scrambling, process the remaining complete stripes, apply the "
               "same final overlapping stripe and merge the lanes using the same 192-byte key."),indent=2)+"\n")
