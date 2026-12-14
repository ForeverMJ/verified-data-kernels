"""Prove scalar return-value equivalence on two Linux x86-64 shared objects."""
import argparse
import hashlib
import json
from pathlib import Path

import angr
import claripy

APIS = {"FLAC__format_sample_rate_is_valid":1, "FLAC__format_sample_rate_is_subset":1,
        "FLAC__format_blocksize_is_subset":2}
RETURN = 0x700000001000

def sat(condition):
    solver=claripy.Solver()
    solver.add(condition)
    return solver.satisfiable()

def paths(binary,name,args):
    p=angr.Project(str(binary),auto_load_libs=False,use_sim_procedures=False)
    module=p.loader.main_object
    assert p.arch.name=="AMD64"
    symbol=module.get_symbol(name)
    assert symbol and symbol.is_function
    signature="int f("+", ".join(["unsigned int"]*len(args))+")"
    state=p.factory.call_state(symbol.rebased_addr,*args,prototype=signature,ret_addr=RETURN)
    stack=state.solver.eval_one(state.regs.rsp)
    def memory(s,kind):
        addr=getattr(s.inspect,"mem_"+kind+"_address")
        assert not s.solver.symbolic(addr), "symbolic pointer outside scalar contract"
        address=s.solver.eval_one(addr)
        if stack-65536 <= address <= stack+32: return
        if kind=="read" and module.contains_addr(address): return
        raise ValueError(f"unexpected {kind} at {address:x}")
    for kind in ["read","write"]:
        state.inspect.b("mem_"+kind,when=angr.BP_BEFORE,action=lambda s,k=kind:memory(s,k))
    manager=p.factory.simgr(state,save_unconstrained=True)
    returns=[]
    allowed=set().union(*(a.variables for a in args))
    for _ in range(100):
        manager.move(from_stash="active",to_stash="returned",filter_func=lambda s:s.addr==RETURN)
        for s in manager.stashes.pop("returned",[]):
            condition=claripy.And(*s.solver.constraints)
            result=s.regs.eax
            if (condition.variables|result.variables)-allowed: raise ValueError("unmodeled input")
            returns.append((condition,result))
        assert not manager.errored and not manager.unconstrained and not manager.deadended
        if not manager.active: break
        for s in manager.active:
            assert module.contains_addr(s.addr) and not p.is_hooked(s.addr), "external or modeled call"
        manager.step()
    else: raise RuntimeError("unexplored blocks remain")
    assert returns and not sat(claripy.Not(claripy.Or(*(condition for condition,_ in returns))))
    return returns

def verify(c,r):
    out={}
    for name,n in APIS.items():
        args=[claripy.BVS("arg"+str(i),32,explicit_name=True) for i in range(n)]
        ref,actual=(paths(binary,name,args) for binary in (c,r))
        def differs(mask):
            return claripy.Or(*(claripy.And(pc,pr,v!=(w^mask)) for pc,v in ref for pr,w in actual))
        if sat(differs(0)): raise ValueError(name+" has a counterexample")
        if not sat(differs(1)): raise ValueError(name+" failed inversion control")
        out[name]=dict(argumentBits=32*n,cPaths=len(ref),rustPaths=len(actual),
                       uncoveredInputs="unsat",differentReturn="unsat",invertedBitControl="sat")
    return out

if __name__=="__main__":
    cli=argparse.ArgumentParser()
    for arg in ("original","candidate","report"):cli.add_argument(arg,type=Path)
    a=cli.parse_args()
    obj=dict(angr=angr.__version__,abi="Linux x86-64 System V",domain="all unsigned 32-bit arguments",
             originalSha256=hashlib.sha256(a.original.read_bytes()).hexdigest(),
             candidateSha256=hashlib.sha256(a.candidate.read_bytes()).hexdigest(),
             functions=verify(a.original,a.candidate))
    a.report.write_text(json.dumps(obj,indent=2)+"\n")
