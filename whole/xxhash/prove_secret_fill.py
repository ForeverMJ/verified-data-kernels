"""Check the machine-level repeat-copy steps used before seed mixing."""
import argparse
import json
from pathlib import Path

import angr
import claripy
import z3

from prove_short_digest3 import sat
from prove_transition3 import equal
from prove_update import Copy, load
from prove_update_loop import DIGEST, release_hashes

STACK=0x61001000


def schedule():
    # The initial quotient and remainder describe n = q*s + r. Each
    # scheduled step takes s bytes, except the last whose width is t.
    # Use a real relaxation with the integer case splits made explicit.
    q,s,r,j=z3.Reals("q s r j")
    n=q*s+r
    count=q+z3.If(r==0,0,1)
    tail=z3.If(r==0,s,r)
    base=z3.And(z3.Or(q==0,q>=1),s>=1,z3.Or(r==0,r>=1),r<=s-1,n>=136,n<2**63,s<2**63)
    checks=[
        (base,z3.And(count>=1,count<=n,(count-1)*s+tail==n,tail>=1,tail<=s)),
        (z3.And(base,j>=0,z3.Or(j+1==count,j+2<=count)),z3.And(j*s<n,(j+1)*s<2**64,
             z3.If(n-j*s<s,n-j*s,s)==z3.If(j+1==count,tail,s))),
        (z3.And(base,j>=0,z3.Or(j+2==count,j+3<=count)),z3.And(n-j*s>s, j*s+2*s<2**64,
             z3.If(n-(j+1)*s<s,n-(j+1)*s,s)==z3.If(j+2==count,tail,s))),
    ]
    for assumption,result in checks:
        solver=z3.SolverFor("QF_NRA")
        solver.set(timeout=20000)
        solver.add(assumption,z3.Not(result))
        assert solver.check()==z3.unsat,solver.reason_unknown()
    return len(checks)


def verify(image,kind):
    rust=kind!="c"
    dst,seed,n,k,off,left=[claripy.BVS(name,64) for name in ("dst","seed","size","key_length","offset","remaining_pairs_counter")]
    domain=claripy.And(n.UGE(136),n.ULE((1<<63)-1),k.UGE(1),k.ULE((1<<63)-1),
                       dst!=0,dst.ULE(~n),seed!=0,seed.ULE(~k),(claripy.BoolV(True) if kind=="even" else off.ULT(n)))
    remaining=n-off
    if kind=="pair":
        domain=claripy.And(domain,remaining.UGT(k),left.UGE(2),left.ULE((1<<63)-1),(left&1)==0)
    elif kind=="even":
        domain=claripy.And(domain,left.UGE(2),(left&1)==0)
    elif kind=="odd":
        domain=claripy.And(domain,remaining.ULE(k))
    def minimum(a,b):
        return claripy.If(a.ULT(b),a,b)
    requests=[(dst+off,seed,minimum(remaining,k))]
    if kind=="even":
        requests=[]
    if kind=="pair":
        requests.append((dst+off+k,seed,minimum(remaining-k,k)))
    class Record(Copy):
        def run(self,d,s,count):
            idx=self.state.globals.get("copies",0)
            assert idx<len(requests)
            a,b,c=requests[idx]
            equal(self.state,d==a,s==b,count==c,count!=0)
            self.state.globals["copies"]=idx+1
            self.clobber_volatile_registers()
            return d
    copy_name="memmove" if kind=="repaired" else "memcpy"
    p,hook=load(image,Record,import_name=copy_name)
    base=p.loader.main_object.mapped_base
    entry,end={"c":(0x6fe0,0x7005),"repaired":(0x15b50,0x15b75),"pair":(0x15bc0,0x15c12),"odd":(0x15c12,0x15c43),"even":(0x15c12,0x15c43)}[kind]
    st=p.factory.blank_state(addr=base+entry)
    st.add_constraints(domain)
    regs=st.regs
    regs.rsp=STACK
    if kind=="repaired":
        regs.r14,regs.r15,regs.rbx,regs.r12,regs.rbp=dst,seed,n,k,off
    elif rust:
        for offset,word in ((0,seed),(8,dst+k),(16,n),(24,dst),(32,1 if kind=="odd" else left),(40,k*2),(48,-k)):
            st.memory.store(STACK+offset,word,size=8,endness="Iend_LE")
        regs.r14=k
        if kind=="pair":
            regs.rbx,regs.rbp,regs.r12,regs.r15=left,off,seed,remaining
        else:
            regs.r13=off
    else:
        regs.r13,regs.r14,regs.r12,regs.r15,regs.rbp=dst,seed,n,k,off
    original=st.memory.load(STACK,56)
    module=p.loader.main_object
    slot=module.imports[copy_name].rebased_addr
    def access(s,op):
        addr=getattr(s.inspect,"mem_"+op+"_address")
        at=addr if isinstance(addr,int) else s.solver.eval_one(addr)
        width=getattr(s.inspect,"mem_"+op+"_length")
        width=width if isinstance(width,int) else s.solver.eval_one(width)
        assert STACK-8<=at and at+width<=STACK+56 or (op=="read" and at==slot and width==8)
    for op in ("read","write"):
        st.inspect.b("mem_"+op,when=angr.BP_BEFORE,action=lambda s,k=op:access(s,k))
    m=p.factory.simgr(st,save_unconstrained=True)
    targets={base+entry,base+end}
    for step in range(25):
        if step:
            m.move(from_stash="active",to_stash="done",filter_func=lambda s:s.addr in targets)
        assert not m.errored and not m.unconstrained and not m.deadended
        if not m.active:break
        assert all(module.contains_addr(s.addr) or s.addr==hook for s in m.active)
        m.step(extra_stop_points=targets)
    else:raise RuntimeError("unexplored copy controller")
    done=m.stashes["done"]
    repeat=remaining.UGT(k) if kind in ("c","repaired") else left!=2 if kind=="pair" else claripy.BoolV(False)
    for addr,guard in ((entry,repeat),(end,~repeat)):
        paths=[s for s in done if s.addr==base+addr]
        assert not sat(claripy.Or(*(claripy.And(*s.solver.constraints) for s in paths))!=claripy.And(domain,guard))
        for s in paths:
            assert s.globals.get("copies",0)==len(requests)
            r=s.regs
            equal(s,r.rsp==STACK,s.memory.load(STACK,56,inspect=False)==original)
            if kind=="c":
                equal(s,r.rbp==off+minimum(remaining,k),r.r13==dst,r.r14==seed,r.r12==n,r.r15==k)
            elif kind=="repaired":
                equal(s,r.rbp==off+minimum(remaining,k),r.r14==dst,r.r15==seed,r.rbx==n,r.r12==k)
            elif kind=="pair":
                equal(s,r.rbp==off+2*k,r.r13==off+2*k,r.rbx==left-2,r.r15==remaining-2*k,
                      r.r12==seed,r.r14==k)
            else:
                equal(s,r.r15==dst,r.r12==n,r.rbx==seed,r.r14==k)
    return dict(entry=hex(entry),exit=hex(end),copyCalls=len(requests),paths=len(done))


if __name__=="__main__":
    cli=argparse.ArgumentParser()
    for name in ("original","candidate","report"):
        cli.add_argument(name,type=Path)
    args=cli.parse_args()
    hashes=release_hashes(args.original,args.candidate)
    repaired=hashes["rust"]!=DIGEST["rust"]
    kinds=("c","repaired") if repaired else ("c","pair","odd","even")
    math=schedule()
    cases={kind:verify(args.original if kind=="c" else args.candidate,kind) for kind in kinds}
    args.report.write_text(json.dumps(dict(sha256=hashes,integerLemmas=math,cases=cases,
        domain="Output 136..PTRDIFF_MAX, effective seed 1..PTRDIFF_MAX, valid nonwrapping "
               "allocations separate from private stack. Each actual C memcpy has disjoint "
               "source and destination ranges. Full allocations may overlap.",
        result="The controllers request the same seed prefix at each scheduled offset and "
               "terminate after exactly the output length has been written. "
               "On the C-defined copy ranges, standard memcpy and memmove read the same "
               "current bytes and write the same destination bytes. "
               "Public entry, the subsequent hash and mixing are separate obligations."),
        indent=2)+"\n")
