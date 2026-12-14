"""Verify inner accumulation and scramble loops in the six long one-shot C routines."""
import argparse
import hashlib
import json
from pathlib import Path

import angr
import claripy
from capstone import CS_GRP_JUMP

from prove_crossing3 import DIGEST, normalize, sat
from prove_stripe3_loop import check as rust_stripe
from prove_batch3 import check as rust_batch


# The index starts at zero. Each address register denotes the beginning of its
# window plus the displacement in the last two columns.
# (entry RVAs, index, accumulator, data, key, data displacement, key displacement)
STRIPES = [
    ((0x2fac,0x31d4,0x32ac), "rax","rdi","rcx","rdx",0,0),
    ((0x307c,), "rax","rdi","rdx","r10",0,0),
    ((0x30d0,), "rax","rdi","rdx","rcx",64,0),
    ((0x32fc,), "r12","rdi","rdx","rax",64,0),
    ((0x342d,0x3505), "rax","rdi","rsi","rcx",0,0),
    ((0x3557,), "rax","rdi","rsi","rcx",64,0),
    ((0x36ad,), "rcx","rdi","r13","r8",0,0),
    ((0x378d,), "rax","rdi","rdx","rsi",0,0),
    ((0x37dc,), "rax","rdi","rsi","rdx",64,71),
    ((0x390c,0x39e4,0x3e9c,0x40f4,0x41cc), "rax","r9","rcx","rdx",0,0),
    ((0x3a38,), "rax","r9","rcx","rdx",64,0),
    ((0x3bbd,), "rcx","r9","r13","rdi",0,0),
    ((0x3c9c,), "rax","r9","rdx","rcx",0,0),
    ((0x3ced,), "rax","r9","rcx","rdx",64,71),
    ((0x3f6c,), "rax","r9","rdx","r8",0,0),
    ((0x3fc2,), "rax","r9","rdx","rcx",64,0),
    ((0x421e,), "r12","r9","rdx","rax",64,0),
]
# (entry RVAs, accumulator cursor, key cursor, accumulator end)
SCRAMBLES = [
    ((0x2ff7,0x3223), "rax","rdx","r10"),
    ((0x347c,), "rax","rcx","r10"),
    ((0x3702,), "rcx","r8","rsi"),
    ((0x3c13,), "rcx","rdi","rsi"),
    ((0x395d,0x3ee9,0x4145), "rax","rdx","r8"),
]
GPRS = "rax rbx rcx rdx rsi rdi rsp rbp r8 r9 r10 r11 r12 r13 r14 r15".split()
PRIME = 0x9e3779b1


def verify(project, head, acc_reg, key_reg, index=None, data_reg=None, data_disp=0, key_disp=0, end_reg=None):
    module = project.loader.main_object
    entry = module.mapped_base + head
    code = project.arch.capstone.disasm(project.loader.memory.load(entry,96),entry)
    clobbered_vectors = set()
    for ins in code:
        clobbered_vectors.update(ins.reg_name(reg) for reg in ins.regs_access()[1] if ins.reg_name(reg).startswith("xmm"))
        if ins.group(CS_GRP_JUMP):
            assert ins.mnemonic == "jne" and ins.operands[0].imm == entry
            exit_pc = ins.address + ins.size
            break
    else:
        raise ValueError("expected back edge")
    st = project.factory.blank_state(addr=entry)
    acc, data, key = [claripy.BVS(name,64) for name in ("acc","data","key")]
    st.add_constraints(acc & 15 == 0)
    regs = st.regs
    setattr(regs,acc_reg,acc)
    setattr(regs,key_reg,key + key_disp)
    if index:
        setattr(regs,index,0)
        setattr(regs,data_reg,data + data_disp)
        final = {index:64}
    else:
        setattr(regs,end_reg,acc + 64)
        prime_vector = project.loader.memory.unpack_word(module.mapped_base+0x80c0,size=16)
        assert prime_vector.to_bytes(16,"little") == PRIME.to_bytes(4,"little")*4
        regs.xmm2 = prime_vector
        final = {acc_reg:acc+64, key_reg:key+64}
    frame = {reg:getattr(regs,reg) for reg in GPRS + [f"xmm{i}" for i in range(16)]
             if reg not in final and reg not in clobbered_vectors}
    pointers = [acc,key,data] if index else [acc,key]
    windows = [0x60002000,0x60004003,0x60008001]
    values = [claripy.BVS("window",512) for _ in pointers]
    for address,value in zip(windows,values):
        st.memory.store(address,value)

    def access(state,op):
        addr = getattr(state.inspect,"mem_"+op+"_address")
        width = getattr(state.inspect,"mem_"+op+"_length")
        width = width if isinstance(width,int) else state.solver.eval_one(width)
        for i,ptr in enumerate(pointers if op=="read" else [acc]):
            delta = claripy.simplify(addr-ptr)
            if delta.concrete and delta.concrete_value + width <= 64:
                setattr(state.inspect,"mem_"+op+"_address",windows[i]+delta.concrete_value)
                return
        raise ValueError((hex(head),op,addr))
    for op in ("read","write"):
        st.inspect.b("mem_"+op, when=angr.BP_BEFORE, action=lambda state,op=op:access(state,op))
    manager = project.factory.simgr(st,save_unconstrained=True)
    for step in range(4):
        assert len(manager.active)==1 and manager.one_active.addr==entry
        manager.step(extra_stop_points={entry,exit_pc})
        assert not manager.errored and not manager.unconstrained and not manager.deadended
    assert len(manager.active)==1 and manager.one_active.addr==exit_pc
    out = manager.one_active
    assert not sat(claripy.And(*st.solver.constraints)!=claripy.And(*out.solver.constraints))
    final.update(frame)
    for reg,expected in final.items():
        assert not out.solver.satisfiable(extra_constraints=[getattr(out.regs,reg)!=expected]),reg

    def lane(blob,i):
        return blob.get_bytes(8*i,8).reversed
    for i in range(8):
        a, k = lane(values[0],i), lane(values[1],i)
        if index:
            x = lane(values[2],i) ^ k
            expected = a + lane(values[2],i^1) + x[31:0].zero_extend(32)*x[63:32].zero_extend(32)
        else:
            x = a ^ claripy.LShR(a,47) ^ k
            # Multiply modulo 2^64 in the same low/high halves as the Rust lemma.
            expected = x[31:0].zero_extend(32)*PRIME + ((x[63:32].zero_extend(32)*PRIME) << 32)
        observed = out.memory.load(windows[0]+8*i,8,endness="Iend_LE",inspect=False)
        assert not sat(normalize(claripy.simplify(expected))!=normalize(claripy.simplify(observed)))
    return dict(entry=hex(head), exit=hex(exit_pc-module.mapped_base), lanes=8,
                accumulator=acc_reg, key=key_reg, data=data_reg, index=index,
                dataDisplacement=data_disp, keyDisplacement=key_disp,
                changedVectors=sorted(clobbered_vectors), kind="stripe" if index else "scramble")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for name in ("original","candidate","report"):
        parser.add_argument(name,type=Path)
    args=parser.parse_args()
    for path,side in ((args.original,"c"),(args.candidate,"rust")):
        assert hashlib.sha256(path.read_bytes()).hexdigest()==DIGEST[side]
    project=angr.Project(str(args.original),auto_load_libs=False,use_sim_procedures=False)
    cases=[verify(project,pc,acc,key,index,data,dd,kd)
           for heads,index,acc,data,key,dd,kd in STRIPES for pc in heads]
    cases.extend(verify(project,pc,acc,key,end_reg=end)
                 for heads,acc,key,end in SCRAMBLES for pc in heads)
    assert len({c["entry"] for c in cases})==len(cases)==32
    args.report.write_text(json.dumps(dict(sha256=DIGEST,cases=cases,
        rustStripe=rust_stripe(args.candidate,"rust"),rustBlock=rust_batch(args.candidate,True,True),
        domain="Eight arbitrary input lanes and all bytes of valid 64-byte operand windows. "
               "Accumulators aligned to 16. The scramble takes a vector filled with PRIME32_1.",
        observation="At the listed entry registers each loop implements the specified eight-lane "
                    "recurrence and exits after four SIMD steps. The outer controllers and public "
                    "one-shot entry/return require separate checks."),indent=2)+"\n")
