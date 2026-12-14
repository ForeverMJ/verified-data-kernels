"""Check the C long-hash controller for the seeded XXH3 paths."""
import angr
import claripy

from prove_long_acc3 import INITIAL
from prove_reset3 import default_secret
from prove_short_digest3 import sat
from prove_transition3 import equal

FULL, SCRAMBLE, PART, LAST = 0x40f4, 0x4145, 0x41cc, 0x421e
STARTS = {"init":0x406f, "full":0x412e, "scramble":0x4182, "partial":0x4206}
PRIME = int.from_bytes(bytes.fromhex("b179379e")*4,"little")


def geometry():
    n,b,j=[claripy.BVS(name,64) for name in ("length","block","stripe")]
    valid=claripy.And(n.UGE(241),n.ULE((1<<63)-1))
    blocks=claripy.LShR(n-1,10)
    remaining=claripy.LShR((n-1)&1023,6)
    assert not sat(claripy.And(valid,blocks*16+remaining!=claripy.LShR(n-1,6)))
    for assumptions,offset in (([b.ULT(blocks),j.ULT(16)],1024*b+64*j),
                               ([j.ULT(remaining)],1024*blocks+64*j)):
        assert not sat(claripy.And(valid,*assumptions,
            claripy.Or(offset.UGT(n-65),(8*j+64).UGT(192))))
    assert not sat(claripy.And(valid,b.ULT(blocks),(b+1).ULE(b)))
    return dict(stripesPerBlock=16,stripeBytes=64,blockBytes=1024,finalKeyOffset=121)


def controller(project,phase,seeded=False,bits=128):
    full,scramble,part,last=(0x3e9c,0x3ee9,0x3f6c,0x3fc2) if seeded else (FULL,SCRAMBLE,PART,LAST)
    starts={"init":0x3e23,"full":0x3ed6,"scramble":0x3f26,"partial":0x3fa7} if seeded else STARTS
    if bits==64:
        full,scramble,part,last=(0x2fac,0x2ff7,0x307c,0x30d0) if seeded else (0x31d4,0x3223,0x32ac,0x32fc)
        starts=dict(zip(STARTS,(0x2f3b,0x2fe4,0x3034,0x30b5) if seeded else (0x314e,0x320c,0x3260,0x32e4)))
    acc_reg,src_reg,n_reg,limit_reg=("rdi","r8","r9","r10") if bits==64 else ("r9","rdi","r10","r8")
    module=project.loader.main_object
    base=module.mapped_base
    default,_=default_secret(project,False)
    n,src,acc,b,j=[claripy.BVS(name,64) for name in ("length","input","acc","block","stripe")]
    key=acc+64 if seeded else default
    blocks=claripy.LShR(n-1,10)
    left=claripy.LShR((n-1)&1023,6)
    domain=claripy.And(n.UGE(241),n.ULE((1<<63)-1),src!=0,src.ULE(~n),
                       (acc&15)==0,acc.ULE((1<<64)-1-256))
    s=project.factory.blank_state(addr=base+starts[phase])
    r=s.regs
    r.rsp=acc
    setattr(r,src_reg,src)
    setattr(r,n_reg,n)
    if not seeded:r.r12=0
    lanes=claripy.BVS("post_kernel_lanes",512)
    mapped=0x61000000
    s.memory.store(mapped,lanes)
    guards={}
    block_reg,base_reg=("r12","r13") if seeded else ("r14","r15")
    if phase=="init":
        r.rbx,r.r11=n-1,blocks
        if bits==64 and not seeded:r.rdi=src
        if seeded:setattr(r,limit_reg,key)
        guards={full:blocks!=0,part:blocks==0}
    elif phase in ("full","scramble"):
        domain=claripy.And(domain,b.ULT(blocks))
        setattr(r,acc_reg,acc)
        setattr(r,limit_reg,acc+64)
        r.rbp=key+128
        if not seeded:r.r13=key
        r.rbx,r.r11=n-1,blocks
        setattr(r,block_reg,b)
        setattr(r,base_reg,src+1024*b+384)
        r.xmm2=PRIME
        if phase=="full":
            domain=claripy.And(domain,j.ULT(16))
            r.rdx,r.rsi=key+8*j,getattr(r,base_reg)+64*j
            guards={full:j!=15,scramble:j==15}
        else:
            guards={full:b+1!=blocks,part:claripy.And(b+1==blocks,left!=0),
                    last:claripy.And(b+1==blocks,left==0)}
    else:
        domain=claripy.And(domain,j.ULT(left))
        setattr(r,acc_reg,acc)
        cursor=src+1024*blocks+64*j+384
        if seeded:
            r.rsi,r.rcx=key+8*left,cursor
            setattr(r,limit_reg,key+8*j)
        else:
            r.rdx,r.rsi=key+8*j,cursor
            setattr(r,limit_reg,key+8*left)
        guards={part:j+1!=left,last:j+1==left}
    s.add_constraints(domain)

    groups=reach(project,s,domain,guards,(full,scramble,part,last),acc,mapped,phase=="init")
    for at,states in groups.items():
        for st in states:
            g=st.regs
            equal(st,g.rsp==acc,getattr(g,acc_reg)==acc,getattr(g,src_reg)==src,getattr(g,n_reg)==n)
            if not seeded:equal(st,g.r12==0)
            if phase=="init":
                for k,word in enumerate(INITIAL):
                    equal(st,st.memory.load(mapped+8*k,8,endness="Iend_LE",inspect=False)==word)
            else:
                equal(st,st.memory.load(mapped,64,inspect=False)==lanes)
            if at in (full,scramble):
                block=0 if phase=="init" else b+1 if phase=="scramble" else b
                equal(st,getattr(g,block_reg)==block,getattr(g,base_reg)==src+1024*block+384,
                      g.rbx==n-1,g.r11==blocks,getattr(g,limit_reg)==acc+64,g.rbp==key+128,g.xmm2==PRIME)
                if not seeded:equal(st,g.r13==key)
                if at==full:
                    stripe=j+1 if phase=="full" else 0
                    equal(st,g.rax==0,g.rdx==key+8*stripe,g.rcx==src+1024*block+64*stripe,
                          g.rsi==g.rcx+384)
                else:
                    equal(st,g.rax==acc,g.rdx==key+128)
            elif at==part:
                stripe=j+1 if phase=="partial" else 0
                data=src+1024*blocks+64*stripe
                equal(st,g.rax==0)
                if seeded:
                    equal(st,getattr(g,limit_reg)==key+8*stripe,g.rdx==data,g.rcx==data+384,g.rsi==key+8*left)
                else:
                    equal(st,g.rdx==key+8*stripe,g.rcx==data,g.rsi==data+384,getattr(g,limit_reg)==key+8*left)
            else:
                equal(st,g.rdx==src+n)
                if seeded:equal(st,g.rax==0,g.rcx==key+121)
                else:equal(st,g.rax==key+121)
    return {hex(at):len(states) for at,states in groups.items()}


def reach(project,s,domain,guards,destinations,acc,mapped,initial):
    module=project.loader.main_object
    base=module.mapped_base
    def memory(st,op):
        addr=getattr(st.inspect,"mem_"+op+"_address")
        size=getattr(st.inspect,"mem_"+op+"_length")
        size=size if isinstance(size,int) else st.solver.eval_one(size)
        if addr.concrete:
            assert op=="read" and module.contains_addr(addr.concrete_value)
            return
        offset=st.solver.eval_one(addr-acc)
        assert initial and offset+size<=64
        setattr(st.inspect,"mem_"+op+"_address",mapped+offset)
    for op in ("read","write"):
        s.inspect.b("mem_"+op,when=angr.BP_BEFORE,action=lambda st,k=op:memory(st,k))
    stops={base+at for at in destinations}
    m=project.factory.simgr(s,save_unconstrained=True)
    for _ in range(24):
        m.move(from_stash="active",to_stash="done",filter_func=lambda st:st.addr in stops)
        assert not m.errored and not m.deadended and not m.unconstrained
        if not m.active:break
        m.step(extra_stop_points=stops)
    else:raise RuntimeError("unexplored controller")
    done=m.stashes["done"]
    assert {st.addr-base for st in done}==set(guards)
    for at,guard in guards.items():
        states=[st for st in done if st.addr==base+at]
        actual=claripy.Or(*(claripy.And(*st.solver.constraints) for st in states))
        assert not sat(actual!=claripy.And(domain,guard))
    return {at:[st for st in done if st.addr==base+at] for at in guards}
