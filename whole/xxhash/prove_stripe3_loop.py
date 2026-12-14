"""Verify the accumulator and loop-control step of three direct-input stripe loops."""
import argparse
import hashlib
import json

import claripy
from prove_crossing3 import DIGEST
import angr
from pathlib import Path
from prove_scalars import sat
from bitvectors import normalize
def check(image,kind):
    p=angr.Project(str(image),auto_load_libs=False,use_sim_procedures=False)
    base=p.loader.main_object.mapped_base
    st,en={"block":(0x2998,0x29f0),"remainder":(0x2c50,0x2ca8),"rust":(0x15450,0x15539)}[kind]
    head,end=base+st,base+en
    s=p.factory.blank_state(addr=head)
    acc,inp,key,i,n,size,offset=[claripy.BVS(name,64) for name in ("acc","input","key","index","count","secret_size","key_offset")]
    domain=claripy.And(i.ULT(n),n.ULE(((1<<63)-1)//64),size.ULE((1<<63)-1),offset.ULE(size),
                       (size-offset).UGE(64+(n-i-1)*8),(acc&15)==0)
    s.add_constraints(domain)
    V=[claripy.BVS(name,512) for name in ("lanes","stripe","key_bytes")]
    mapped=[0x60002000,0x60004001,0x60008003]
    for ptr,blob in zip(mapped,V): s.memory.store(ptr,blob)
    def lane(blob,index):
        return blob.get_bytes(index*8,8).reversed
    expected=[]
    for j in range(8):
        x=lane(V[1],j)^lane(V[2],j)
        expected.append(lane(V[0],j)+lane(V[1],j^1)+x[31:0].zero_extend(32)*x[63:32].zero_extend(32))
    if kind=="rust":
        s.regs.rcx=inp-i*64
        s.regs.r13=i*64
        s.regs.r14=n*64
        s.regs.r9=key-offset
        s.regs.rbx=offset
        s.regs.rax=size
        s.regs.r11=size-offset
        s.regs.rdi=acc
        for j in range(4):setattr(s.regs,f"xmm{j}",claripy.Concat(lane(V[0],2*j+1),lane(V[0],2*j)))
    else:
        s.regs.rdx=acc
        s.regs.rcx=key
        if kind=="block":
            s.regs.r14=inp+384
            s.regs.r15=i
            s.regs.r10=n
        else:
            s.regs.r10=inp+384
            s.regs.rbp=i
            s.regs.rdi=n
    # Preserve the enclosing batch controller's live registers. Memory
    # monitoring below already confines writes to the eight lanes.
    preserved={
        "block":("rbx","rsp","rsi","rdi","r8","r9","r11","r12","r13","xmm1"),
        "remainder":("rax","rbx","rsp","r8","r11","r15"),
        "rust":("rdx","rsi","rbp","rsp","r8","r10","r12","r15","xmm4"),
    }[kind]
    frame={name:getattr(s.regs,name) for name in preserved}
    def memory(st,op):
        addr=getattr(st.inspect,"mem_"+op+"_address")
        width=getattr(st.inspect,"mem_"+op+"_length")
        width=width if isinstance(width,int) else st.solver.eval_one(width)
        for idx,ptr in enumerate((acc,inp,key) if op=="read" else (acc,)):
            diff=claripy.simplify(addr-ptr)
            if diff.concrete and diff.concrete_value+width<=64:
                setattr(st.inspect,"mem_"+op+"_address",mapped[idx]+diff.concrete_value)
                return
        raise ValueError((op,addr))
    for op in ("read","write"):
        s.inspect.b("mem_"+op,when=angr.BP_BEFORE,action=lambda st,o=op:memory(st,o))
    m=p.factory.simgr(s,save_unconstrained=True)
    for k in range(24):
        if k: m.move(from_stash="active",to_stash="done",filter_func=lambda st:st.addr in (head,end))
        assert not m.errored and not m.unconstrained and not m.deadended
        if not m.active: break
        m.step(extra_stop_points={head,end})
    else: raise ValueError("did not finish")
    outcomes=m.stashes["done"]
    for target in (head,end):
        states=[st for st in outcomes if st.addr==target]
        assert states
        actual=claripy.Or(*(claripy.And(*st.solver.constraints) for st in states))
        assert not sat(actual!=claripy.And(domain,i+1!=n if target==head else i+1==n))
    for state in outcomes:
        vals=[state.memory.load(mapped[0]+j*8,8,endness="Iend_LE",inspect=False) for j in range(8)]
        for j,(v,w) in enumerate(zip(vals,expected)):
            assert not sat(normalize(claripy.simplify(v))!=normalize(claripy.simplify(w))),j
        regs=state.regs
        if kind=="rust":
            conditions=[regs.rcx+regs.r13==inp+64,regs.r9+regs.rbx==key+8,regs.r13==(i+1)*64,
                        regs.r11==size-offset-8,regs.rax==size,regs.rbx==offset+8,regs.rdi==acc,regs.r14==n*64]
            for j in range(4): conditions.append(getattr(regs,f"xmm{j}")==claripy.Concat(vals[2*j+1],vals[2*j]))
        else:
            data,index,count=(regs.r14,regs.r15,regs.r10) if kind=="block" else (regs.r10,regs.rbp,regs.rdi)
            conditions=[data-384==inp+64,index==i+1,count==n,regs.rcx==key+8,regs.rdx==acc]
        conditions.extend(getattr(regs,name)==value for name,value in frame.items())
        assert not state.solver.satisfiable(extra_constraints=[claripy.Not(claripy.And(*conditions))])
    assert sat(vals[0]!=(expected[0]^1))
    return dict(loop=kind,head=hex(head-base),exit=hex(end-base),returningPaths=len(outcomes),
                preserved=list(preserved),lanes=8,inputAdvance=64,secretAdvance=8)


if __name__=="__main__":
    cli=argparse.ArgumentParser()
    for name in ("original","candidate","report"):
        cli.add_argument(name,type=Path)
    args=cli.parse_args()
    for path,side in ((args.original,"c"),(args.candidate,"rust")):
        assert hashlib.sha256(path.read_bytes()).hexdigest()==DIGEST[side]
    loops=[check(args.candidate if kind=="rust" else args.original,kind)
           for kind in ("block","remainder","rust")]
    args.report.write_text(json.dumps(dict(sha256=DIGEST,loops=loops,
        domain="Arbitrary eight input lanes, 64 data bytes, 64 secret bytes; valid disjoint accumulator, input and secret windows, accumulator aligned to 16. For a batch of N stripes, 0 <= i < N <= PTRDIFF_MAX/64, and the remaining secret covers 64 + 8*(N-i-1) bytes.",
        observation="Each loop writes the same eight updated lanes and advances counters and data/key positions. It takes the back edge exactly if another stripe remains. The surrounding batch initialization, block-end scramble and update return are separate obligations."),indent=2)+"\n")
