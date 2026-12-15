"""Verify the full-stripe loop transition inside each compiled XXH32/64_update."""
import argparse
import hashlib
import json
from pathlib import Path
import sys

import angr
import claripy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from prove_scalars import sat

# Offsets are relative to the named exported function. The digests bind the
# offsets, live register assignments and machine code to these two builds.
DIGEST = {
    "c": "f3a4a07695af39277c913f310f79ef5ce1ee51eef07e3cbf52415da6b2161ea9",
    "rust": "f4e2135ad386f4f74637ecb62ba9f013cf951239ee8237a8bf4ec24fec191bf0",
}

REPAIRED_SHA256 = "c181daf053e61d940dde41712063336d959dfc058d11b3d5f3904f27e03231d9"

def release_hashes(original, candidate):
    pair = {side: hashlib.sha256(path.read_bytes()).hexdigest()
            for side, path in (("c", original), ("rust", candidate))}
    if pair["c"] != DIGEST["c"] or pair["rust"] not in (
            DIGEST["rust"], REPAIRED_SHA256):
        raise ValueError("unexpected xxHash release images")
    return pair


LOOPS = {
    (32,"c"): (0x88,0xe0,("eax","ecx","edx","esi")),
    (32,"rust"): (0x130,0x190,("edi","r9d","r8d","ecx")),
    (64,"c"): (0x88,0xdc,("rsi","rcx","rdx","rax")),
    (64,"rust"): (0x140,0x1a4,("rdi","rdx","r8","rcx")),
}


def prove(project, side, bits):
    stripe = bits//2
    word_bytes = bits//8
    start, end, lane_regs = LOOPS[bits,side]
    symbol = project.loader.main_object.get_symbol(f"XXH{bits}_update").rebased_addr
    cursor, index, remaining, tail = [claripy.BVS(name,64) for name in ("cursor","index","remaining","tail")]
    lanes = [claripy.BVS(f"lane{i}",bits) for i in range(4)]
    words = [claripy.BVS(f"word{i}",bits) for i in range(4)]
    room = ~cursor
    domain = claripy.And(cursor != 0,index.ULT(cursor),remaining != 0,tail.ULT(stripe),
                         tail.ULE(room),remaining.ULE((room-tail).LShR(stripe.bit_length()-1)))
    state = project.factory.blank_state(addr=symbol+start)
    state.add_constraints(domain)
    for reg,value in zip(lane_regs,lanes):
        setattr(state.regs,reg,value)
    factor, scale, rotation = ((0x85ebca77,0x9e3779b1,13) if bits==32 else
                               (0xc2b2ae3d27d4eb4f,0x9e3779b185ebca87,31))
    if side=="c":
        state.regs.rdi = cursor
        bound_reg = "r11" if bits==32 else "r12"
        setattr(state.regs,bound_reg,cursor+(remaining-1)*stripe+tail+1)
        stable = [bound_reg,"rsp","rbx","r8","r9"]
        if bits==64:
            state.regs.rbp, state.regs.r11 = factor,scale
            stable.extend(("rbp","r11","r13"))
        else:
            stable.append("rbp")
    else:
        index_reg = "rdx" if bits==32 else "r9"
        state.regs.rsi = cursor-index
        setattr(state.regs,index_reg,index)
        state.regs.r12 = index+remaining*stripe
        stable = ["rax","rsi","r12","rsp","rbx","r14","r15"]
        if bits==64:
            state.regs.r13, state.regs.rbp = factor,scale
            stable.extend(("r13","rbp"))
    # Materialize each otherwise-uninitialized live register in the initial
    # state so both successor paths inherit exactly the same symbolic value.
    preserved = {reg:getattr(state.regs,reg) for reg in stable}
    backing = 0x60004000
    for i,word in enumerate(words):
        state.memory.store(backing+i*word_bytes,word,endness="Iend_LE")
    reads = []
    def read(s):
        size=s.inspect.mem_read_length
        offset=s.solver.eval_one(s.inspect.mem_read_address-cursor)
        assert size==word_bytes and offset in range(0,stripe,word_bytes)
        reads.append(offset)
        s.inspect.mem_read_address=backing+offset
    def reject(s):
        raise AssertionError("unexpected write in full-stripe loop")
    state.inspect.b("mem_read",when=angr.BP_BEFORE,action=read)
    state.inspect.b("mem_write",when=angr.BP_BEFORE,action=reject)
    successors=project.factory.successors(state)
    assert sorted(reads)==list(range(0,stripe,word_bytes))
    branches=successors.flat_successors
    assert len(branches)==2 and not successors.unconstrained_successors
    assert {s.addr-symbol for s in branches}=={start,end}
    for s in branches:
        again=s.addr==symbol+start
        condition=claripy.And(*s.solver.constraints)
        guard=remaining.UGT(1) if again else remaining==1
        assert not sat(condition != claripy.And(domain,guard))
        for reg,value in preserved.items():
            assert not s.solver.satisfiable(extra_constraints=[getattr(s.regs,reg)!=value])
        advanced=s.regs.rdi if side=="c" else s.regs.rsi+getattr(s.regs,index_reg)
        assert not s.solver.satisfiable(extra_constraints=[advanced!=cursor+stripe])
        for reg,lane,word in zip(lane_regs,lanes,words):
            expected=claripy.RotateLeft(lane+word*factor,rotation)*scale
            actual=getattr(s.regs,reg)
            assert not s.solver.satisfiable(extra_constraints=[actual!=expected])
            assert s.solver.satisfiable(extra_constraints=[actual!=(expected^1)])
    return dict(loopOffset=start,exitOffset=end,readOffsets=reads,branches=len(branches))


if __name__=="__main__":
    cli=argparse.ArgumentParser()
    for arg in ("original","candidate","report"):
        cli.add_argument(arg,type=Path)
    args=cli.parse_args()
    proofs={}
    for side,binary in (("c",args.original),("rust",args.candidate)):
        assert hashlib.sha256(binary.read_bytes()).hexdigest()==DIGEST[side]
        project=angr.Project(str(binary),auto_load_libs=False,use_sim_procedures=False)
        proofs[side]={f"XXH{bits}_update":prove(project,side,bits) for bits in (32,64)}
    args.report.write_text(json.dumps(dict(abi="Linux AMD64 System V",sha256=DIGEST,proofs=proofs,
        domain="At a recorded loop header: arbitrary lanes and input contents, at least one remaining stripe, valid nonwrapping nonnull input, arbitrary tail shorter than a stripe.",
        result="Each iteration loads exactly four words, performs the same four lane updates, advances one stripe and repeats exactly when at least two stripes remained.",
        boundary="Caller entry, initial partial stripe, final state stores and tail handling must connect to these loop invariants for arbitrary-length update calls."),indent=2)+"\n")
