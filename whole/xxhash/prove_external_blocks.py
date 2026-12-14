"""Verify the variable-width block controllers of the two long caller-secret routines."""
import angr
import claripy
import z3

from prove_long_acc3 import INITIAL
from prove_seed_blocks import PRIME
from prove_short_digest3 import sat
from prove_transition3 import equal

MAX_STRIPES=((1<<64)-1)//64
MAX_KEY=64+8*MAX_STRIPES+7
PHASES=("init","full","scramble","partial")


def arithmetic():
    # Every integral quotient/remainder pair has these real inequalities.
    # Decompose the remainder into complete stripes and the final 0..63 bytes.
    depth,q,j,b,left,tail,extra=z3.Reals("depth q j b left tail extra")
    width=64*depth
    key_size=64+8*depth+extra
    rem=64*left+tail
    n=q*width+rem+1
    domain=z3.And(depth>=9,depth<=MAX_STRIPES,extra>=0,extra<=7,q>=0,
                  z3.Or(q==0,q>=1),left>=0,left<=depth-1,tail>=0,tail<=63,n>=241,n<2**63)
    checks=[
        (domain,z3.And(width>=576,width<2**64,rem>=0,rem<width,
                       (q==0)==(n-1<width),n-1==64*(q*depth+left)+tail)),
        (z3.And(domain,b>=0,b<=q-1,j>=0,j<=depth-1),
         z3.And(b*width+64*j+64<=n-1,8*j+64<=key_size,(b+1)*width==b*width+width)),
        (z3.And(domain,j>=0,j<=left-1),z3.And(q*width+64*j+64<=n-1,8*j+64<=key_size)),
    ]
    for pre,post in checks:
        solver=z3.SolverFor("QF_NRA")
        solver.add(pre,z3.Not(post))
        assert solver.check()==z3.unsat
    return len(checks)


def controller(p,bits,phase):
    m=p.loader.main_object
    base=m.mapped_base
    if bits==64:
        starts=(0x361e,0x36ea,0x3740,0x37c5)
        heads=(0x36ad,0x3702,0x378d,0x37dc)
        acc_reg,key_reg,size_reg,width_reg,block_ptr,key_end,key_cursor="rdi","rbx","r12","rbp","r11","r9","r8"
        src_out,n_out,size_out="r15","r12","rcx"
        partial_key,partial_data,partial_prefetch,partial_limit="rsi","rdx","r8","r9"
    else:
        starts=(0x3b32,0x3bfb,0x3c50,0x3cd6)
        heads=(0x3bbd,0x3c13,0x3c9c,0x3ced)
        acc_reg,key_reg,size_reg,width_reg,block_ptr,key_end,key_cursor="r9","r11","rbx","r12","rbp","r8","rdi"
        src_out,n_out,size_out="rdi","rbx","r15"
        partial_key,partial_data,partial_prefetch,partial_limit="rcx","rdx","rsi","r8"
    full,scramble,partial,last=heads
    s=p.factory.blank_state(addr=base+dict(zip(PHASES,starts))[phase])
    sp,src,n,key,size,q,rem,b,offset,j=[claripy.BVS(name,64) for name in
        ("stack","input","length","key","key_size","quotient","remainder","block_index","block_offset","stripe")]
    depth=claripy.LShR(size-64,3)
    width=depth*64
    left=claripy.LShR(rem,6)
    domain=claripy.And(n.UGE(241),n.ULE((1<<63)-1),size.UGE(136),size.ULE(MAX_KEY),
                       sp.ULE((1<<64)-129),(sp&15)==0,src!=0,src.ULE(~n),key!=0,key.ULE(~size),
                       rem.ULT(width),q.ULE((1<<63)-1),(q==0)==(n-1).ULT(width))
    mapped=0x61000000
    old=claripy.BVS("post_lanes",512)
    s.memory.store(mapped+32,old)
    r=s.regs
    r.rsp=sp
    setattr(r,key_reg,key)
    def setup_public():
        setattr(r,src_out,src)
        setattr(r,n_out,n)
        setattr(r,size_out,size)
        setattr(r,acc_reg,sp+32)
    if phase=="init":
        setup_public()
        r.xmm0=(INITIAL[1]<<64)+INITIAL[0]
        r.rax,r.rdx,r.r13=q,rem,depth
        setattr(r,width_reg,width)
        if bits==64:r.rsi,r.rdi=size-64,n-1
        else:r.rcx,r.rsi=size-64,n-1
        guards={full:q!=0,partial:q==0}
        # A true division with zero quotient leaves n-1 as the remainder.
        domain=claripy.And(domain,claripy.Or(q!=0,rem==n-1))
    elif phase in ("full","scramble"):
        domain=claripy.And(domain,b.ULT(q))
        for pos,v in ((8,depth),(16,src),(24,n)):
            s.memory.store(mapped+pos,v,endness="Iend_LE")
        r.rax,r.rdx,r.r10,r.r14,r.rsi,r.xmm2=q,rem,b,key+size-64,sp+96,PRIME
        setattr(r,acc_reg,sp+32)
        setattr(r,size_reg,size)
        setattr(r,width_reg,width)
        setattr(r,block_ptr,src+offset+384)
        setattr(r,key_end,key+8*depth)
        if phase=="full":
            domain=claripy.And(domain,j.ULT(depth))
            r.r15=src+offset+64*j+384
            setattr(r,key_cursor,key+8*j)
            guards={full:j+1!=depth,scramble:j+1==depth}
        else:
            r.r13=depth
            guards={full:(b+1).ULT(q),partial:claripy.And(b+1==q,left!=0),
                    last:claripy.And(b+1==q,left==0)}
    else:
        setup_public()
        domain=claripy.And(domain,j.ULT(left))
        setattr(r,partial_prefetch,src+q*width+64*j+384)
        setattr(r,partial_key,key+8*j)
        setattr(r,partial_limit,key+8*left)
        guards={partial:j+1!=left,last:j+1==left}
    s.add_constraints(domain)
    def memory(st,op):
        addr=getattr(st.inspect,"mem_"+op+"_address")
        nbytes=getattr(st.inspect,"mem_"+op+"_length")
        nbytes=nbytes if isinstance(nbytes,int) else st.solver.eval_one(nbytes)
        if addr.concrete:
            assert op=="read" and m.contains_addr(addr.concrete_value)
            return
        at=st.solver.eval_one(addr-sp)
        assert at+nbytes<=96
        if op=="write" and phase!="init":
            assert (at,nbytes)==(8,8)
        setattr(st.inspect,"mem_"+op+"_address",mapped+at)
    for op in ("read","write"):
        s.inspect.b("mem_"+op,when=angr.BP_BEFORE,action=lambda st,k=op:memory(st,k))
    stops={base+at for at in heads}
    sim=p.factory.simgr(s,save_unconstrained=True)
    for _ in range(40):
        sim.move(from_stash="active",to_stash="done",filter_func=lambda st:st.addr in stops)
        assert not sim.errored and not sim.unconstrained and not sim.deadended
        if not sim.active:break
        sim.step(extra_stop_points=stops)
    else:raise RuntimeError("unexplored controller")
    done=sim.stashes["done"]
    assert set(guards)=={st.addr-base for st in done}
    for at,guard in guards.items():
        states=[st for st in done if st.addr==base+at]
        assert not sat(claripy.Or(*(claripy.And(*st.solver.constraints) for st in states))!=claripy.And(domain,guard))
        for st in states:
            g=st.regs
            equal(st,g.rsp==sp,getattr(g,acc_reg)==sp+32,getattr(g,key_reg)==key)
            def mem(pos):
                return st.memory.load(mapped+pos,8,endness="Iend_LE",inspect=False)
            if phase=="init":
                equal(st,*(mem(32+8*i)==word for i,word in enumerate(INITIAL)))
            else:equal(st,st.memory.load(mapped+32,64,inspect=False)==old)
            if at in (full,scramble):
                block=0 if phase=="init" else b+1 if phase=="scramble" else b
                start=0 if phase=="init" else offset+width if phase=="scramble" else offset
                equal(st,g.rax==q,g.rdx==rem,g.r10==block,getattr(g,width_reg)==width,
                      getattr(g,block_ptr)==src+start+384,getattr(g,size_reg)==size,
                      g.r14==key+size-64,getattr(g,key_end)==key+8*depth,g.rsi==sp+96,
                      g.xmm2==PRIME,mem(8)==depth,mem(16)==src,mem(24)==n)
                if at==full:
                    stripe=j+1 if phase=="full" else 0
                    equal(st,g.rcx==0,g.r13==src+start+64*stripe,g.r15==g.r13+384,
                          getattr(g,key_cursor)==key+8*stripe)
                else:equal(st,g.rcx==sp+32,getattr(g,key_cursor)==key+size-64,g.r13==depth)
            else:
                equal(st,getattr(g,src_out)==src,getattr(g,n_out)==n,getattr(g,size_out)==size)
                if at==partial:
                    stripe=j+1 if phase=="partial" else 0
                    equal(st,g.rax==0,getattr(g,partial_key)==key+8*stripe,
                          getattr(g,partial_data)==src+q*width+64*stripe,
                          getattr(g,partial_prefetch)==getattr(g,partial_data)+384,
                          getattr(g,partial_limit)==key+8*left)
                else:
                    equal(st,g.rax==0,(g.rsi if bits==64 else g.rcx)==src+n,g.rdx==key+size)
    return {hex(at):sum(st.addr-base==at for st in done) for at in guards}
