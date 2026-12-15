"""Verify the final overlapping update of XXH3_generateSecret in both release images."""
import argparse
import json
from pathlib import Path

import angr
import claripy

from prove_short_digest3 import sat
from prove_update_loop import DIGEST, release_hashes

STACK = 0x61001000
WINDOW = 0x62001000
RETURN = 0x70001000


def check(image, rust, repaired=False):
    project = angr.Project(str(image), auto_load_libs=False, use_sim_procedures=False)
    module = project.loader.main_object
    base = module.mapped_base
    entry = base + (0x15c95 if repaired else 0x15d5a if rust else 0x706e)
    state = project.factory.blank_state(addr=entry)
    dst, size = [claripy.BVS(name,64) for name in ("dst","size")]
    domain = claripy.And(size.UGE(136),size.ULE((1<<63)-1),dst!=0,dst.ULE(~size))
    state.add_constraints(domain)
    hash_value = claripy.BVS("initial_hash",128)
    old = claripy.BVS("post_loop_tail",128)
    state.regs.rsp = STACK
    state.memory.store(WINDOW,old)
    if repaired:
        state.regs.r14,state.regs.rbx=dst,size
        state.memory.store(STACK+16,hash_value[63:0],endness="Iend_LE")
        state.memory.store(STACK+8,hash_value[127:64],endness="Iend_LE")
        ret_slot=STACK+0x48
    elif rust:
        state.regs.r15 = dst
        state.memory.store(STACK,hash_value.reversed)
        state.memory.store(STACK+16,size,endness="Iend_LE")
        ret_slot = STACK+0x68
    else:
        state.regs.r13 = dst
        state.regs.r12 = size
        state.regs.r14 = STACK+0x20
        state.memory.store(STACK+0x20,hash_value)
        canary = state.solver.eval_one(state.regs.fs)+0x28
        cookie = claripy.BVS("cookie",64)
        state.memory.store(canary,cookie)
        state.memory.store(STACK+0x38,cookie)
        symbol = module.get_symbol("XXH128_hashFromCanonical")
        assert symbol.is_function and not symbol.is_import
        slot, = [r.rebased_addr for r in module.relocs if r.symbol and r.symbol.name == symbol.name]
        project.loader.memory.pack_word(slot,symbol.rebased_addr)
        state.memory.store(slot,symbol.rebased_addr,size=8,endness="Iend_LE")
        ret_slot = STACK+0x78
    state.memory.store(ret_slot,RETURN,size=8,endness="Iend_LE")
    def access(st,op):
        addr = getattr(st.inspect,"mem_"+op+"_address")
        width = getattr(st.inspect,"mem_"+op+"_length")
        width = width if isinstance(width,int) else st.solver.eval_one(width)
        if addr.concrete:
            at = addr.concrete_value
            if STACK-16<=at and at+width<=ret_slot+8:
                return
            assert not rust and op=="read" and (at==canary or at==slot) and width==8
            return
        offset = st.solver.eval_one(addr-(dst+size-16))
        assert offset+width<=16
        setattr(st.inspect,"mem_"+op+"_address",WINDOW+offset)
    for op in ("read","write"):
        state.inspect.b("mem_"+op,when=angr.BP_BEFORE,action=lambda st,k=op:access(st,k))
    manager = project.factory.simgr(state,save_unconstrained=True)
    for _ in range(20):
        manager.move(from_stash="active",to_stash="done",filter_func=lambda st:st.addr==RETURN)
        assert not manager.errored and not manager.deadended and not manager.unconstrained
        if not manager.active:
            break
        assert all(module.contains_addr(st.addr) and not project.is_hooked(st.addr) for st in manager.active)
        manager.step(extra_stop_points={RETURN})
    else:
        raise RuntimeError("unexplored tail blocks")
    done, = manager.stashes["done"]
    assert not sat(claripy.And(*done.solver.constraints)!=domain)
    observed = done.memory.load(WINDOW,16,inspect=False)
    mismatch = claripy.Or(done.regs.eax!=0,observed!=(old^hash_value.reversed),done.regs.rsp!=ret_slot+8)
    assert not done.solver.satisfiable(extra_constraints=[mismatch])
    return dict(entry=hex(entry-base),returnedPaths=1)


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    for name in ("original","candidate","report"):
        parser.add_argument(name,type=Path)
    args=parser.parse_args()
    hashes=release_hashes(args.original,args.candidate)
    cases={}
    for side,image in (("c",args.original),("rust",args.candidate)):
        cases[side]=check(image,side=="rust",side=="rust" and hashes!=DIGEST)
    args.report.write_text(json.dumps(dict(sha256=hashes,cases=cases,
        domain="From the post-loop state, arbitrary canonical 128-bit seed hash, every valid "
               "disjoint output range of 136..PTRDIFF_MAX bytes and arbitrary existing tail bytes.",
        result="Exactly the last 16 caller bytes are XORed with the little-endian seed hash. "
               "The check includes all output-size residues and the actual return of XXH_OK."),indent=2)+"\n")
