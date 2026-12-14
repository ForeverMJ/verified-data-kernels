"""Prove full one-shot XXH64 equivalence for both pinned release images."""
import angr
import argparse
from concurrent.futures import ProcessPoolExecutor
import hashlib
import json
from pathlib import Path

import claripy
from prove_crossing3 import DIGEST, paths, sat, normalize
P1=0x9e3779b185ebca87
P2=0xc2b2ae3d27d4eb4f

def stripe(image,rust):
    p=angr.Project(str(image),auto_load_libs=False,use_sim_procedures=False)
    base=p.loader.main_object.mapped_base
    start,end=(0x175a0,0x17602) if rust else (0x47f0,0x4844)
    s=p.factory.blank_state(addr=base+start)
    cursor,left,tail=[claripy.BVS(name,64) for name in ("cursor","remaining","residue")]
    domain=claripy.And(cursor!=0,left.UGE(1),left.ULE(((1<<63)-1)//32),tail.ULE(31),
                       (left*32+tail).ULE(~cursor))
    s.add_constraints(domain)
    data=claripy.BVS("stripe_data",256)
    s.memory.store(0x60004001,data)
    names=("r11","r10","rdx","r13") if rust else ("rax","rcx","rdi","r9")
    lanes=[claripy.BVS("acc"+str(i),64) for i in range(4)]
    for name,lane in zip(names,lanes):
        setattr(s.regs,name,lane)
    if rust:
        s.regs.rbp,s.regs.r12=cursor,-left*32
        s.regs.rax,s.regs.rcx=P2,P1
        frame=("rsp","rsi","r8","r9","rax","rcx")
    else:
        s.regs.r11,s.regs.rbp=cursor,cursor+left*32+tail-31
        s.regs.r10,s.regs.rdx=P2,P1
        frame=("rsp","rsi","r8","rbp","r10","rdx")
    preserved={name:getattr(s.regs,name) for name in frame}
    def memory(state,kind):
        assert kind=="read"
        at=state.solver.eval_one(state.inspect.mem_read_address-cursor)
        assert at in (0,8,16,24) and state.inspect.mem_read_length==8
        state.inspect.mem_read_address=0x60004001+at
    for kind in ("read","write"):
        s.inspect.b("mem_"+kind,when=angr.BP_BEFORE,action=lambda st,k=kind:memory(st,k))
    manager=p.factory.simgr(s,save_unconstrained=True)
    manager.step(extra_stop_points={base+start,base+end})
    assert not manager.errored and not manager.unconstrained and not manager.deadended
    assert {st.addr for st in manager.active}=={base+start,base+end}
    for out in manager.active:
        pred=left==1 if out.addr==base+end else left!=1
        assert not sat(claripy.And(*out.solver.constraints)!=claripy.And(domain,pred))
        expected=[claripy.RotateLeft(lane+data.get_bytes(8*i,8).reversed*P2,31)*P1
                  for i,lane in enumerate(lanes)]
        checks=[getattr(out.regs,k)==v for k,v in preserved.items()]
        checks.extend(getattr(out.regs,k)==v for k,v in zip(names,expected))
        if rust:
            checks.extend(getattr(out.regs,k)==v for k,v in zip(("r15","r14","rbx","rdi"),expected))
            checks.extend([out.regs.rbp==cursor+32,out.regs.r12==-(left-1)*32])
        else:
            checks.append(out.regs.r11==cursor+32)
        assert not out.solver.satisfiable(extra_constraints=[claripy.Not(claripy.And(*checks))])
    return dict(head=hex(start),exit=hex(end),continuation="remaining > 1",lanes=4)

def case(images,t,long):
    seed=claripy.BVS("seed",64,explicit_name=True)
    n=claripy.BVS("n",58,explicit_name=True).zero_extend(6)
    n=claripy.If(n==0,claripy.BVV(1,64),n) if long else claripy.BVV(0,64)
    length=n*32+t
    raw=claripy.BVS("ptr",64,explicit_name=True)
    source=claripy.If(claripy.Or(claripy.And(raw==0,length!=0),raw.UGT(~length)),claripy.BVV(1,64),raw)
    lanes=[claripy.BVS("lane"+str(i),64,explicit_name=True) for i in range(4)]
    data=claripy.BVS("bytes",256,explicit_name=True)
    returns=[]
    for rust,image in enumerate(images):
        p=angr.Project(str(image),auto_load_libs=False,use_sim_procedures=False)
        base=p.loader.main_object.mapped_base
        start,end=(0x175a0,0x17602) if rust else (0x47f0,0x4844)
        visited=[]
        def cut(s):
            r=s.regs
            names=("r11","r10","rdx","r13") if rust else ("rax","rcx","rdi","r9")
            tests=[getattr(r,name)==expected for name,expected in zip(names,(seed+P1+P2,seed+P2,seed,seed-P1))]
            if rust:
                tests.extend([r.rbp==source,r.r9==source,r.rsi==length,r.r12==-n*32,r.rax==P2,r.rcx==P1])
            else:
                tests.extend([r.r11==source,r.r8==source,r.rsi==length,r.rbp==source+length-31,r.rdx==P1,r.r10==P2])
            assert not s.solver.satisfiable(extra_constraints=[claripy.Not(claripy.And(*tests))])
            assert long and not visited
            visited.append(True)
            for name,value in zip(names,lanes): setattr(r,name,value)
            if rust:
                for name,value in zip(("r15","r14","rbx","rdi"),lanes): setattr(r,name,value)
                r.rbp=source+32*n
                r.r12=0
            else:
                r.r11=source+32*n
                r.rbx=claripy.BVS("dead_rbx",64)
            r.cc_op=0
            r.cc_dep1=claripy.BVS("dead_flags",64)
        p.hook(base+start,cut,length=end-start)
        windows=[(source+32*n,data,source,length)] if t else []
        out=paths(image,"XXH64",[source,length,seed],signature="unsigned long f(void *,unsigned long,unsigned long)",
                  width=64,project=p,permitted_hook=base+start,symbolic_read_windows=windows,
                  inputs=[source,length,seed,*lanes,data],max_steps=300)
        assert len(visited)==int(long)
        returns.append([(c,normalize(claripy.simplify(v))) for c,v in out])
    def diff(mask):
        return claripy.Or(*(claripy.And(c,d,x!=(y^mask)) for c,x in returns[0] for d,y in returns[1]))
    assert not sat(diff(0)) and sat(diff(1))
    return dict(tailBytes=t,longInput=long,paths=[len(out) for out in returns])

def run(task):
    return case(*task)


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    for key in ("original","candidate","report"):
        parser.add_argument(key,type=Path)
    parser.add_argument("--jobs",type=int,default=1)
    args=parser.parse_args()
    if args.jobs<1:
        parser.error("jobs must be positive")
    imgs=(args.original,args.candidate)
    for img,side in zip(imgs,("c","rust")):
        assert hashlib.sha256(img.read_bytes()).hexdigest()==DIGEST[side]
    loops=[stripe(img,i==1) for i,img in enumerate(imgs)]
    with ProcessPoolExecutor(args.jobs) as pool:
        cases=list(pool.map(run,[(imgs,t,long) for t in range(32) for long in (False,True)]))
    args.report.write_text(json.dumps(dict(sha256=DIGEST,loops=loops,cases=cases,
        domain="Linux AMD64 XXH64 one-shot, every 64-bit seed and length 0..PTRDIFF_MAX, valid readable input disjoint from the private stack with nonwrapping end; null allowed at zero length.",
        observation="Same complete 64-bit return. Checked lane initialization from the exported entry, stripe induction and the actual lane merge, all remainder lengths and avalanche instructions through return."),indent=2)+"\n")
