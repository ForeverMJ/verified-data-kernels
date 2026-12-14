"""Verify the complete XXH3_update path when the appended bytes fit in the buffer."""
import argparse
import hashlib
import json
from pathlib import Path
import sys

import angr
import claripy

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from prove_scalars import RETURN, sat
from prove_update import Copy, load
from prove_aligned_update import reach

STATE = 0x60002000
BUFFER = STATE + 256


class Append(Copy):
    def run(self,dst,src,size):
        used,length,state_ptr,input_ptr,before,after = self.state.globals["append_contract"]
        solver = self.state.solver
        assert not solver.satisfiable(extra_constraints=[claripy.Or(
            dst != state_ptr+256+used.zero_extend(32),size != length,
            claripy.And(length != 0,src != input_ptr))])
        assert not solver.satisfiable(extra_constraints=[self.state.memory.load(BUFFER,256) != before])
        assert self.state.globals.get("copies",0)==0
        self.state.globals["copies"]=1
        # At this boundary both programs request the same disjoint byte copy
        # over the same old buffer. The suffix must work for every result of
        # that copy, including every possible input and untouched byte.
        self.state.memory.store(BUFFER,after,size=256)
        self.clobber_volatile_registers()
        return dst


def check(binary,name,null):
    project,hook=load(binary,Append)
    module=project.loader.main_object
    address=module.get_symbol(name).rebased_addr
    alias_slots={rel.rebased_addr for rel in module.relocs
                 if rel.symbol and rel.symbol.name=="XXH3_64bits_update"}
    for slot in alias_slots:
        assert project.loader.memory.unpack_word(slot)==module.get_symbol("XXH3_64bits_update").rebased_addr
    used=claripy.BVS("buffered_count",32)
    length=claripy.BVS("length",64)
    ptr=claripy.BVS("input_ptr",64)
    state_ptr=claripy.BVS("caller_state_address",64)
    domain=claripy.And(state_ptr!=0,(state_ptr&63)==0,state_ptr.ULE((1<<64)-1-576),used.ULE(256), length.ULE(256-used.zero_extend(32)),
                       ptr==0 if null else ptr!=0)
    state=project.factory.call_state(address,state_ptr,ptr,length,prototype="int f(void *,void *,unsigned long)",ret_addr=RETURN)
    state.add_constraints(domain)
    stack=state.solver.eval_one(state.regs.rsp)
    canary=state.solver.eval_one(state.regs.fs)+0x28
    state.memory.store(canary,claripy.BVS("stack_cookie",64))
    initial=claripy.BVS("initial_state",576*8)
    state.memory.store(STATE,initial)
    state.memory.store(STATE+512,used,endness="Iend_LE")
    original=state.memory.load(STATE,576)
    total=state.memory.load(STATE+528,8,endness="Iend_LE")
    before=state.memory.load(BUFFER,256)
    after=claripy.BVS("post_memcpy_buffer",256*8)
    state.globals["append_contract"]=(used,length,state_ptr,ptr,before,after)
    readable={(canary,8),(module.imports["memcpy"].rebased_addr,8)}
    readable.update((slot,8) for slot in alias_slots)
    def access(s,kind):
        expr=getattr(s.inspect,"mem_"+kind+"_address")
        size=getattr(s.inspect,"mem_"+kind+"_length")
        size=size if isinstance(size,int) else s.solver.eval_one(size)
        if s.solver.symbolic(expr):
            offset=s.solver.eval_one(expr-state_ptr)
            assert offset+size<=576
            setattr(s.inspect,"mem_"+kind+"_address",STATE+offset)
            return
        addr=s.solver.eval_one(expr)
        if stack-512<=addr and addr+size<=stack+8: return
        if kind=="read" and (addr,size) in readable: return
        assert STATE<=addr and addr+size<=STATE+576, (name,null,hex(addr),hex(s.addr),size,kind)
    for kind in ("read","write"):
        state.inspect.b("mem_"+kind,when=angr.BP_BEFORE,action=lambda s,k=kind:access(s,k))
    returns=reach(project,state,RETURN,hook)
    assert not sat(claripy.Or(*(claripy.And(*s.solver.constraints) for s in returns)) != domain)
    for s in returns:
        assert s.globals.get("copies",0)==int(not null)
        expected=original if null else claripy.Concat(
            original.get_bytes(0,256),after,(used+length[31:0]).reversed,
            original.get_bytes(516,12),(total+length).reversed,original.get_bytes(536,40))
        result=s.memory.load(STATE,576)
        assert not s.solver.satisfiable(extra_constraints=[claripy.Or(s.regs.eax!=0,result!=expected)])
        assert s.solver.satisfiable(extra_constraints=[result!=(expected^1)])
    return len(returns)


if __name__=="__main__":
    cli=argparse.ArgumentParser()
    for arg in ("original","candidate","report"):
        cli.add_argument(arg,type=Path)
    a=cli.parse_args()
    results={}
    for name in ("XXH3_64bits_update","XXH3_128bits_update"):
        results[name]={}
        for side,binary in (("original",a.original),("candidate",a.candidate)):
            results[name][side]=dict(nonnullPaths=check(binary,name,False),nullPaths=check(binary,name,True))
    a.report.write_text(json.dumps(dict(abi="Linux AMD64 System V",checks=results,
        stateAlignment=64,originalSha256=hashlib.sha256(a.original.read_bytes()).hexdigest(),
        candidateSha256=hashlib.sha256(a.candidate.read_bytes()).hexdigest(),
        domain="All valid nonwrapping aligned caller state addresses and all initial state bytes with bufferedSize 0..256; 0 <= length <= 256-bufferedSize; null input or any valid disjoint nonnull input.",
        result="Nonnull input: exactly one standard memcpy appends the input bytes, then bufferedSize and totalLen increase by length. Null input: no copy, unchanged state. Both return zero.",
        boundary="Updates exceeding the available buffer and the digest calls require separate proofs."),indent=2)+"\n")
