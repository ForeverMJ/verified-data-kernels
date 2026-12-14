"""Check the actual initial generator hash for short seeds at arbitrary addresses."""
import argparse
from concurrent.futures import ProcessPoolExecutor
import hashlib
import json
from pathlib import Path

import claripy
from capstone.x86 import X86_OP_MEM, X86_REG_RIP
from prove_short_digest3 import compare_products, projects
from prove_update_loop import DIGEST


def batch(task):
    images,lengths=task
    providers=projects(images)
    rust,_=providers[1]
    module=rust.loader.main_object
    alias=module.get_symbol("XXH128")
    seeded=module.get_symbol("XXH3_128bits_withSeed")
    # Rust's alias transfers directly to the exact function used by its generator.
    ins,=rust.arch.capstone.disasm(rust.loader.memory.load(alias.rebased_addr,alias.size),alias.rebased_addr)
    operand,=ins.operands
    assert ins.mnemonic=="jmp" and operand.type==X86_OP_MEM and operand.mem.base==X86_REG_RIP and operand.mem.index==0
    assert rust.loader.memory.unpack_word(ins.address+ins.size+operand.mem.disp)==seeded.rebased_addr
    cases=[]
    for length in lengths:
        raw=claripy.BVS("seed_address",64)
        src=claripy.If(claripy.And(raw!=0,raw.ULE((1<<64)-1-length)), raw, claripy.BVV(0x60004001,64))
        data=claripy.BVS("seed_bytes",8*length)
        count=compare_products(providers,images,128,("XXH128",[src,length,0],"unsigned long f(void *,unsigned long,unsigned long)"),
                               None,[],[src,data],read_windows=[(src,data,src,length)])
        cases.append(dict(length=length,pairedProducts=count))
    return cases


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    for name in ("original","candidate","report"):
        parser.add_argument(name,type=Path)
    parser.add_argument("--jobs",type=int,default=1)
    args=parser.parse_args()
    if args.jobs<1:
        parser.error("--jobs must be positive")
    images=args.original,args.candidate
    for side,image in zip(("c","rust"),images):
        assert hashlib.sha256(image.read_bytes()).hexdigest()==DIGEST[side]
    workers=min(args.jobs,240)
    with ProcessPoolExecutor(workers) as pool:
        cases=sorted((c for group in pool.map(batch,[(images,range(i+1,241,workers)) for i in range(workers)])
                      for c in group),key=lambda c:c["length"])
    assert [c["length"] for c in cases]==list(range(1,241))
    args.report.write_text(json.dumps(dict(sha256=DIGEST,cases=cases,
        result="All 128 bits of the C XXH128 and Rust XXH3_128bits_withSeed seed hash agree "
               "with seed argument zero for any readable 1..240 byte input at any nonnull "
               "address with nonwrapping end, disjoint from the private stack."),indent=2)+"\n")
