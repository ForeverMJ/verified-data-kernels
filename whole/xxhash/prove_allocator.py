"""Check provider-owned state lifetimes under modeled Linux allocator outcomes."""
import argparse
import hashlib
import json
from pathlib import Path

import angr
import claripy

from prove_crossing3 import DIGEST, sat

HEAP=0x60010000
RETURN=0x70001000


def check(image,rust,family,residue):
    p=angr.Project(str(image),auto_load_libs=False,use_sim_procedures=False)
    module=p.loader.main_object
    sizes={"XXH32":48,"XXH64":88,"XXH3":576}
    size=sizes[family]
    manual=family=="XXH3" and not rust
    aligned=family=="XXH3" and rust
    allocation=size+64 if manual else size
    offset=64-residue if manual else 0
    raw=claripy.Concat(claripy.BVS("allocation_page",58),claripy.BVV(residue,6))
    admissible=claripy.And(raw!=0,raw.ULE((1<<64)-1-allocation))
    contents=claripy.BVS("initial_storage",allocation*8)
    outcome=claripy.BoolS("allocation_success")
    allowed=set()

    class Malloc(angr.SimProcedure):
        def run(self,n):
            assert not aligned and self.state.solver.is_true(n==allocation)
            self.state.globals["alloc_calls"]=1+self.state.globals.get("alloc_calls",0)
            return claripy.If(outcome,raw,claripy.BVV(0,64))

    class Aligned(angr.SimProcedure):
        def run(self,out_ptr,align,n):
            assert aligned and self.state.solver.is_true(align==64) and self.state.solver.is_true(n==size)
            self.state.globals["alloc_calls"]=1+self.state.globals.get("alloc_calls",0)
            old=self.state.memory.load(out_ptr,8,endness="Iend_LE")
            self.state.memory.store(out_ptr,claripy.If(outcome,raw,old),size=8,endness="Iend_LE")
            return claripy.If(outcome,claripy.BVV(0,64),claripy.BVV(12,64))

    class Free(angr.SimProcedure):
        def run(self,ptr):
            assert not self.state.solver.satisfiable(extra_constraints=[ptr!=self.state.globals["expected_free"]])
            self.state.globals["free_calls"]=1+self.state.globals.get("free_calls",0)

    for name,proc in (("malloc",Malloc),("posix_memalign",Aligned),("free",Free)):
        if name in module.imports:
            reloc=module.imports[name]
            addr=reloc.resolvedby.rebased_addr
            assert p.loader.memory.unpack_word(reloc.rebased_addr)==addr
            p.hook(addr,proc(),replace=True)
            allowed.add(addr)

    def execute(suffix,args,blob,domain,expected_free):
        name=family+suffix
        prototype="void *f(void)" if not args else "int f(void *)"
        s=p.factory.call_state(module.get_symbol(name).rebased_addr,*args,prototype=prototype,ret_addr=RETURN)
        s.add_constraints(domain)
        s.globals["expected_free"]=expected_free
        s.memory.store(HEAP,blob)
        stack=s.solver.eval_one(s.regs.rsp)
        def memory(st,kind):
            addr=getattr(st.inspect,"mem_"+kind+"_address")
            length=getattr(st.inspect,"mem_"+kind+"_length")
            length=length if isinstance(length,int) else st.solver.eval_one(length)
            if addr.concrete:
                at=addr.concrete_value
                if stack-512<=at and at+length<=stack+8:
                    return
                assert kind=="read" and module.contains_addr(at)
                return
            at=st.solver.eval_one(addr-raw)
            assert at+length<=allocation
            setattr(st.inspect,"mem_"+kind+"_address",HEAP+at)
        for kind in ("read","write"):
            s.inspect.b("mem_"+kind,when=angr.BP_BEFORE,action=lambda st,k=kind:memory(st,k))
        m=p.factory.simgr(s,save_unconstrained=True)
        for _ in range(40):
            m.move(from_stash="active",to_stash="done",filter_func=lambda st:st.addr==RETURN)
            assert not m.errored and not m.unconstrained and not m.deadended
            if not m.active:
                break
            assert all((module.contains_addr(st.addr) and not p.is_hooked(st.addr)) or st.addr in allowed for st in m.active)
            m.step(extra_stop_points={RETURN})
        else:
            raise ValueError("unexplored allocator path")
        states=m.stashes["done"]
        guards=claripy.Or(*(claripy.And(*st.solver.constraints) for st in states))
        assert not sat(guards!=domain)
        return states

    initialized=contents.chop(8)
    if family=="XXH3":
        if manual:
            initialized[offset-1]=claripy.BVV(offset,8)
        for field in (552,568):
            initialized[offset+field:offset+field+8]=[claripy.BVV(0,8)]*8
    expected=claripy.Concat(*initialized)
    states=execute("_createState",[],contents,admissible,0)
    for st in states:
        ptr=claripy.If(outcome,raw+offset,claripy.BVV(0,64))
        blob=st.memory.load(HEAP,allocation,inspect=False)
        assert st.globals["alloc_calls"]==1 and st.globals.get("free_calls",0)==0
        assert not st.solver.satisfiable(extra_constraints=[claripy.Or(st.regs.rax!=ptr,
                blob!=claripy.If(outcome,expected,contents))])
        if family=="XXH3":
            assert not st.solver.satisfiable(extra_constraints=[(st.regs.rax&63)!=0])
    for null in (False,True):
        freed=execute("_freeState",[0 if null else raw+offset],expected,admissible,0 if null else raw)
        for st in freed:
            calls=st.globals.get("free_calls",0)
            assert calls in ((0,1) if null else (1,)) and not st.globals.get("alloc_calls",0)
            assert not st.solver.satisfiable(extra_constraints=[st.regs.eax!=0])
    return dict(family=family,provider="rust" if rust else "c",baseMod64=residue,
                allocator="posix_memalign" if aligned else "malloc",allocationBytes=allocation,
                stateBytes=size,offsetFromAllocation=offset,creationPaths=len(states))


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    for name in ("original","candidate","report"):
        parser.add_argument(name,type=Path)
    args=parser.parse_args()
    cases=[]
    for rust,image in enumerate((args.original,args.candidate)):
        assert hashlib.sha256(image.read_bytes()).hexdigest()==DIGEST["rust" if rust else "c"]
        for family in ("XXH32","XXH64","XXH3"):
            residues=[0] if rust and family=="XXH3" else range(0,64,16)
            cases.extend(check(image,rust,family,residue) for residue in residues)
    args.report.write_text(json.dumps(dict(sha256=DIGEST,cases=cases,
        domain="Valid disjoint LP64 allocations with arbitrary prior bytes and ordinary Linux malloc alignment of at least 16. Allocation success or failure is an external outcome. An owned handle is released by its allocating provider.",
        result="Failure returns null; success provides the appropriately sized and aligned state. Checked all initialized bytes, exact underlying deallocation address, zero error code, and null-handle release. XXH3 uses different allocator calls in the two providers."),indent=2)+"\n")
