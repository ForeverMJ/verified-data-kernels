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

def paths(binary,name,args,*,signature=None,buffer=None,width=32,write=False,inputs=None,output_word=None,stack_canary=False,max_steps=100,include_write_return=False,read_buffer=None,read_base=None,project=None,permitted_hook=None,checkpoints=None,extra_read_buffers=(),resolve_unique_addresses=False,permitted_hooks=(),symbolic_read_windows=(),write_base=None,relative_window_bounds=False,precondition=claripy.BoolV(True)):
    p=project if project is not None else angr.Project(str(binary),auto_load_libs=False,use_sim_procedures=False)
    module=p.loader.main_object
    assert p.arch.name=="AMD64"
    symbol=module.get_symbol(name)
    assert symbol and symbol.is_function
    signature=signature or "int f("+", ".join(["unsigned int"]*len(args))+")"
    state=p.factory.call_state(symbol.rebased_addr,*args,prototype=signature,ret_addr=RETURN)
    state.add_constraints(precondition)
    stack=state.solver.eval_one(state.regs.rsp)
    canary = state.solver.eval_one(state.regs.fs) + 0x28 if stack_canary else None
    if canary is not None:
        state.memory.store(canary,claripy.BVS("tls_stack_canary",64,explicit_name=True))
    if buffer is not None:
        address,initial=buffer
        state.memory.store(address,initial)
    read_regions = ([read_buffer] if read_buffer is not None else []) + list(extra_read_buffers)
    for region in read_regions:
        state.memory.store(*region)
    if output_word is not None:
        state.memory.store(output_word,claripy.BVV(0x12345678,32))
    def memory(s,kind):
        addr=getattr(s.inspect,"mem_"+kind+"_address")
        length=getattr(s.inspect,"mem_"+kind+"_length")
        size=length if isinstance(length,int) else s.solver.eval_one(length)
        if symbolic_read_windows and kind=="read" and s.solver.symbolic(addr):
            # Select each byte in the same order for scalar and vector loads.
            # Known overlaps between symbolic windows must share their bytes.
            pieces=[None]*size
            mask=(1<<addr.size())-1
            for window,contents,start,length in symbolic_read_windows:
                offsets=s.solver.eval_upto(addr-window,2)
                if len(offsets)!=1:
                    continue
                supplied=False
                for i in range(size):
                    offset=(offsets[0]+i)&mask
                    if pieces[i] is None and offset<contents.size()//8:
                        pieces[i]=contents.get_byte(offset)
                        supplied=True
                if supplied:
                    if relative_window_bounds and isinstance(start,claripy.ast.BV) and start.symbolic:
                        # Keep the common symbolic base out of the access-size proof.
                        # A nonwrapping allocation and an in-bounds relative offset
                        # imply both absolute endpoint inequalities.
                        extent=claripy.BVV(length,addr.size()) if isinstance(length,int) else length
                        assert not s.solver.satisfiable(extra_constraints=[start.UGT(~extent)])
                        # eval_upto above proved addr-window equals this unique offset.
                        relative=claripy.simplify(window-start)+offsets[0]
                        assert not s.solver.satisfiable(extra_constraints=[claripy.Or(
                            extent.ULT(size),relative.UGT(extent-size))])
                    else:
                        assert not s.solver.satisfiable(extra_constraints=[claripy.Or(
                            addr.ULT(start),addr.UGT(start+length-size))])
                if all(piece is not None for piece in pieces):
                    value=claripy.Concat(*pieces) if size>1 else pieces[0]
                    endness=s.inspect.mem_read_endness
                    assert endness in ("Iend_LE","Iend_BE")
                    s.inspect.mem_read_expr=value.reversed if endness=="Iend_LE" else value
                    return
        if (write_base is not None or read_base is not None) and s.solver.symbolic(addr) and not s.solver.satisfiable():
            # Give the infeasible REP fall-through a concrete scratch address.
            setattr(s.inspect,"mem_"+kind+"_address",stack-64)
            return
        if write_base is not None and kind=="write" and s.solver.symbolic(addr):
            assert buffer and write
            offset=s.solver.eval_one(addr-write_base)
            assert offset+size<=buffer[1].size()//8
            s.inspect.mem_write_address=buffer[0]+offset
            return
        if read_base is not None and s.solver.symbolic(addr):
            assert kind == "read" and read_buffer is not None
            offset = s.solver.eval_one(addr - read_base)
            assert offset + size <= read_buffer[1].size()//8
            s.inspect.mem_read_address = read_buffer[0] + offset
            return
        if s.solver.symbolic(addr):
            assert resolve_unique_addresses, "symbolic pointer outside scalar contract"
            if not s.solver.satisfiable():
                return
            # eval_one rejects multiple possible targets under the current path.
            address=s.solver.eval_one(addr)
            setattr(s.inspect,"mem_"+kind+"_address",address)
        else:
            address=s.solver.eval_one(addr)
        if stack-65536 <= address and address+size <= stack+32: return
        if output_word is not None and output_word<=address and address+size<=output_word+4: return
        if buffer and buffer[0]<=address and address+size<=buffer[0]+buffer[1].size()//8:
            if kind=="read" or write: return
        if kind=="read" and any(start<=address and address+size<=start+data.size()//8 for start,data in read_regions): return
        if canary is not None and kind=="read" and address==canary and size==8: return
        if kind=="read" and module.contains_addr(address): return
        # VEX can issue memory events on the infeasible fall-through after
        # the final REP STOS iteration, before the manager prunes that state.
        if s.solver.satisfiable():
            raise ValueError(f"unexpected {kind} at {address:x}")
    for kind in ["read","write"]:
        state.inspect.b("mem_"+kind,when=angr.BP_BEFORE,action=lambda s,k=kind:memory(s,k))
    manager=p.factory.simgr(state,save_unconstrained=True)
    returns=[]
    allowed=set().union(*(a.variables for a in (inputs if inputs is not None else args)))
    if stack_canary: allowed.add("tls_stack_canary")
    for _ in range(max_steps):
        manager.move(from_stash="active",to_stash="returned",filter_func=lambda s:s.addr==RETURN)
        for s in manager.stashes.pop("returned",[]):
            condition=claripy.And(*s.solver.constraints)
            if width == 0:
                assert output_word is not None and not write
                result = s.memory.load(output_word, 4)
            else:
                if write:
                    result=s.memory.load(buffer[0],buffer[1].size()//8)
                elif width == 128:
                    # System V returns two consecutive integer fields in RAX and RDX.
                    result=claripy.Concat(s.regs.rdx,s.regs.rax)
                else:
                    result=s.regs.rax[width-1:0]
                if include_write_return:
                    assert write and width > 0
                    result=claripy.Concat(s.regs.rax[width-1:0],result)
                if output_word is not None:
                    result=claripy.Concat(result,s.memory.load(output_word,4))
            if (condition.variables|result.variables)-allowed: raise ValueError(("unmodeled input",(condition.variables|result.variables)-allowed))
            returns.append((condition,result))
        if manager.errored:
            raise manager.errored[0].error
        assert not manager.unconstrained and not manager.deadended
        if not manager.active: break
        for s in manager.active:
            assert (module.contains_addr(s.addr) and not p.is_hooked(s.addr)) or s.addr == permitted_hook or s.addr in permitted_hooks, "external or modeled call"
            if checkpoints and s.addr in checkpoints:
                checkpoints[s.addr](s)
        manager.step(extra_stop_points=set(checkpoints or ()))
    else: raise RuntimeError("unexplored blocks remain")
    assert returns and not sat(claripy.And(precondition,claripy.Not(claripy.Or(*(condition for condition,_ in returns)))))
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
