"""Compose the full-stripe lemma with XXH32/64_update entry and return code."""
import argparse
import json
from pathlib import Path
import sys

import angr
import claripy

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from prove_scalars import RETURN, sat
from prove_update import load
from prove_update_loop import DIGEST, LOOPS, prove
import hashlib


def reach(project,state,target,hook):
    manager=project.factory.simgr(state,save_unconstrained=True)
    for _ in range(35):
        manager.move(from_stash="active",to_stash="done",filter_func=lambda s:s.addr==target)
        assert not manager.errored and not manager.unconstrained and not manager.deadended
        if not manager.active:
            break
        assert all((project.loader.main_object.contains_addr(s.addr) and not project.is_hooked(s.addr))
                   or s.addr==hook for s in manager.active)
        manager.step(extra_stop_points={target})
    else:
        raise AssertionError("Unexplored path")
    result=manager.stashes["done"]
    assert result
    return result


def check(project,side,bits,hook):
    width=bits//8
    stripe=4*width
    size,count_offset=(48,40) if bits==32 else (88,72)
    data,state_addr=0x60004001,0x60002000
    length=claripy.BVS("length",64)
    # An actual readable array must also be disjoint from the live call stack.
    domain=claripy.And(length.UGE(stripe),length.ULE((1<<63)-1), (length & (stripe-1))==0)
    start=project.loader.main_object.get_symbol(f"XXH{bits}_update").rebased_addr
    h,e,regs=LOOPS[bits,side]
    st=project.factory.call_state(start,state_addr,data,length,prototype="int f(void *, void *, unsigned long)",ret_addr=RETURN)
    stack=st.solver.eval_one(st.regs.rsp)
    st.add_constraints(domain)
    initial=[claripy.BVS(f"state_{i}",8) for i in range(size)]
    initial[0]=initial[0] & (256-stripe)
    initial[count_offset:count_offset+4]=[claripy.BVV(0,8)]*4
    st.memory.store(state_addr,claripy.Concat(*initial))
    def memory(s,kind):
        addr=getattr(s.inspect,"mem_"+kind+"_address")
        n=getattr(s.inspect,"mem_"+kind+"_length")
        n=n if isinstance(n,int) else s.solver.eval_one(n)
        a=s.solver.eval_one(addr)
        if kind=="read" and a == project.loader.main_object.imports["memcpy"].rebased_addr and n==8: return
        assert state_addr<=a and a+n<=state_addr+size or stack-512<=a and a+n<=stack+8
    for kind in ("read","write"):
        st.inspect.b("mem_"+kind,when=angr.BP_BEFORE,action=lambda s,k=kind:memory(s,k))
    headers=reach(project,st,start+h,hook)
    assert not sat(claripy.Or(*(claripy.And(*s.solver.constraints) for s in headers)) != domain)
    final_lanes=[claripy.BVS(f"after_lane{i}",bits) for i in range(4)]
    for s in headers:
        checks=[(getattr(s.regs,r),claripy.Concat(*reversed(initial[8+i*width:8+(i+1)*width])))
                for i,r in enumerate(regs)]
        if side=="c":
            checks += [(s.regs.rdi,data),(getattr(s.regs,"r11" if bits==32 else "r12"),data+length-stripe+1)]
        else:
            index="rdx" if bits==32 else "r9"
            checks += [(s.regs.rsi,data),(getattr(s.regs,index),0),(s.regs.r12,length)]
        if bits==64:
            checks += [(getattr(s.regs,"rbp" if side=="c" else "r13"),0xc2b2ae3d27d4eb4f),
                       (getattr(s.regs,"r11" if side=="c" else "rbp"),0x9e3779b185ebca87)]
        assert not s.solver.satisfiable(extra_constraints=[claripy.Or(*(a!=b for a,b in checks))])
        # Apply the separately checked loop theorem. Keep only its preserved
        # registers, common final lanes, cursor and count; forget scratch values.
        for r in (("r10",) if side=="c" or bits==64 else ("r10","r11","rbp")):
            setattr(s.regs,r,claripy.BVS("scratch",64))
        for reg,value in zip(regs,final_lanes):
            setattr(s.regs,reg,value)
        if side=="c":
            s.regs.rdi=data+length
        else:
            setattr(s.regs,index,length)
        s.regs.cc_op=0
        s.regs.cc_dep1=claripy.BVS("loop_exit_flags",64)
        s.regs.rip=start+e
        returns=reach(project,s,RETURN,hook)
        coverage=claripy.Or(*(claripy.And(*v.solver.constraints) for v in returns))
        assert not sat(coverage != claripy.And(*s.solver.constraints))
        expected=list(initial)
        def put(offset,value):
            expected[offset:offset+value.size()//8]=value.reversed.chop(8)
        total=claripy.Concat(*reversed(initial[:width]))
        put(0,total+length[bits-1:0])
        if bits==32:
            put(4,claripy.Concat(*reversed(initial[4:8])) | 1)
        for i,value in enumerate(final_lanes):
            put(8+i*width,value)
        for v in returns:
            actual=v.memory.load(state_addr,size)
            assert not v.solver.satisfiable(extra_constraints=[claripy.Or(v.regs.eax!=0,actual!=claripy.Concat(*expected))])
    return dict(headerPaths=len(headers),stripeBytes=stripe)


if __name__=="__main__":
    cli=argparse.ArgumentParser()
    for arg in ("original","candidate","report"):
        cli.add_argument(arg,type=Path)
    a=cli.parse_args()
    result={}
    for side,image in (("c",a.original),("rust",a.candidate)):
        assert hashlib.sha256(image.read_bytes()).hexdigest()==DIGEST[side]
        p,hook=load(image)
        result[side]={}
        for bits in (32,64):
            prove(p,side,bits)
            result[side][str(bits)]=check(p,side,bits,hook)
    a.report.write_text(json.dumps(dict(sha256=DIGEST,checks=result,
        domain="Initially empty buffered count and total length divisible by stripe size; input length a positive multiple of stripe size up to PTRDIFF_MAX, valid memory, state at 0x60002000 and input at 0x60004001. Arbitrary other state bytes, all input bytes. Standard disjoint memcpy semantics.",
        result="Both complete update calls return success and leave identical full states with empty buffers for any number of stripes."),indent=2)+"\n")
