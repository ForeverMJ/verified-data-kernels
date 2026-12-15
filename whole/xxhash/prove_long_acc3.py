"""Connect the Rust one-shot accumulator helper to the checked batch recurrence."""
import argparse
import hashlib
import json
from pathlib import Path

import angr
import claripy
from capstone.x86 import X86_OP_IMM

from prove_short_digest3 import normalize, paths, sat
from prove_transition3 import equal
from prove_update_loop import DIGEST, REPAIRED_SHA256

INITIAL = [0xc2b2ae3d, 0x9e3779b185ebca87, 0xc2b2ae3d27d4eb4f, 0x165667b19e3779f9,
           0x85ebca77c2b2ae63, 0x85ebca77, 0x27d4eb2f165667c5, 0x9e3779b1]
SAVED = ("rsp","rbp","rbx","r12","r13","r14","r15")


def accumulator_call(project, name):
    module = project.loader.main_object
    entry = module.get_symbol(name)
    helper, = [s for s in module.symbols if s.is_function and "8long_acc17" in s.name]
    code = project.loader.memory.load(entry.rebased_addr, entry.size)
    call, = [ins for ins in project.arch.capstone.disasm(code, entry.rebased_addr)
             if ins.mnemonic == "call" and ins.operands[0].type == X86_OP_IMM
             and ins.operands[0].imm == helper.rebased_addr]
    start = call.address - module.mapped_base
    return start, start + call.size


def size_at_least(name,minimum):
    raw = claripy.BVS(name,63).zero_extend(1)
    return claripy.If(raw.UGE(minimum),raw,claripy.BVV(minimum,64))


def check(image):
    project = angr.Project(str(image),auto_load_libs=False,use_sim_procedures=False)
    module = project.loader.main_object
    base = module.mapped_base
    helper, = [s for s in module.symbols if s.is_function and "8long_acc17" in s.name]
    assert helper.rebased_addr==base+0x155e0
    call = base+0x15662
    ins, = project.arch.capstone.disasm(project.loader.memory.load(call,5),call)
    assert ins.mnemonic=="call" and ins.operands[0].imm==base+0x152e0
    length, size = size_at_least("length",241),size_at_least("key_size",136)
    src, key = [claripy.BVS(name,64) for name in ("source","key")]
    src=claripy.If(claripy.Or(src==0,src.UGT(~length)),claripy.BVV(0x60004001,64),src)
    key=claripy.If(claripy.Or(key==0,key.UGT(~size)),claripy.BVV(0x60008003,64),key)
    batch, data, tail_key = [claripy.BVS(name,512) for name in ("batch_lanes","last_input","last_key")]
    raw_output = claripy.BVS("output",64)
    out_ptr = claripy.If(claripy.And(raw_output!=0,raw_output.ULE((1<<64)-65)),raw_output,claripy.BVV(0x60001000,64))
    events=[]
    frame={}

    def enter(st):
        frame.update((r,getattr(st.regs,r)) for r in SAVED)

    def consume(st):
        r=st.regs
        stack=st.solver.eval_one(r.rsp)
        acc=stack+16
        depth=claripy.LShR(size-64,3)
        equal(st,r.rdi==acc,r.rsi==stack+88,r.rdx==depth,r.rcx==src,
              r.r8==((length-1)&~63),r.r9==key,(acc&15)==0,
              st.memory.load(stack,8,endness="Iend_LE")==size,st.memory.load(stack+88,8)==0)
        for i,value in enumerate(INITIAL):
            equal(st,st.memory.load(acc+8*i,8,endness="Iend_LE")==value)
        events.append("batch")
        st.memory.store(acc,batch,size=64)
        st.memory.store(stack+88,claripy.BVS("post_position",64),size=8)
        for reg in ("rax","rdi","rsi","rdx","rcx","r8","r9","r10","r11",*(f"ymm{i}" for i in range(16))):
            setattr(r,reg,claripy.BVS("post_"+reg,getattr(r,reg).size()))
        r.cc_op=0
        r.cc_dep1=claripy.BVS("post_flags",64)

    def finish(st):
        equal(st,*(getattr(st.regs,r)==v for r,v in frame.items()))
        events.append("return")

    project.hook(call,consume,length=5)
    windows=[(src+length-64,data,src,length),(key+size-71,tail_key,key,size)]
    returns=paths(image,helper.name,[out_ptr,src,length,key,size],signature="void f(void *,void *,unsigned long,void *,unsigned long)",
                  buffer=(0x60001000,claripy.BVS("old_output",512)),write_base=out_ptr,write=True,inputs=[batch,data,tail_key,src,length,key,size,out_ptr],
                  project=project,permitted_hook=call,symbolic_read_windows=windows,
                  checkpoints={helper.rebased_addr:enter,base+0x157cc:finish})
    assert events==["batch","return"] and len(returns)==1 and not sat(claripy.Not(returns[0][0]))
    def lane(blob,i):
        return blob.get_bytes(8*i,8).reversed
    for i in range(8):
        x=lane(data,i)^lane(tail_key,i)
        expected=lane(batch,i)+lane(data,i^1)+x[31:0].zero_extend(32)*x[63:32].zero_extend(32)
        actual=lane(returns[0][1],i)
        assert not sat(normalize(claripy.simplify(actual))!=normalize(claripy.simplify(expected)))
    return dict(initialLanes=[hex(x) for x in INITIAL], preserved=list(SAVED), finalLanes=8)


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    for arg in ("candidate","report"):
        parser.add_argument(arg,type=Path)
    args=parser.parse_args()
    digest=hashlib.sha256(args.candidate.read_bytes()).hexdigest()
    assert digest in (DIGEST["rust"], REPAIRED_SHA256)
    result=check(args.candidate)
    args.report.write_text(json.dumps(dict(rustSha256=digest,result=result,
        prerequisite="repaired-batch3.json" if digest==REPAIRED_SHA256 else "release-direct-update3.json",
        domain="Rust long_acc for lengths 241..PTRDIFF_MAX and key sizes 136..PTRDIFF_MAX. "
               "Valid disjoint buffers with nonwrapping ends, including an arbitrary 64-byte output location.",
        observation="Correct initialization, zero starting position, complete-stripe batch arguments, "
                    "final unaligned input/key stripe, all eight output lanes and preserved caller registers."),
        indent=2)+"\n")
