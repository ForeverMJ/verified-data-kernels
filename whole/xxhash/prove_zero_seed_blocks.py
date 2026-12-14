"""Check the C long-hash controller for XXH128 with seed zero."""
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


def controller(project,phase):
    module=project.loader.main_object
    base=module.mapped_base
    key,_=default_secret(project,False)
    n,src,acc,b,j=[claripy.BVS(name,64) for name in ("length","input","acc","block","stripe")]
    blocks=claripy.LShR(n-1,10)
    left=claripy.LShR((n-1)&1023,6)
    domain=claripy.And(n.UGE(241),n.ULE((1<<63)-1),src!=0,src.ULE(~n),
                       (acc&15)==0,acc.ULE((1<<64)-1-64))
    s=project.factory.blank_state(addr=base+STARTS[phase])
    r=s.regs
    r.rsp,r.rdi,r.r10,r.r12=acc,src,n,0
    lanes=claripy.BVS("post_kernel_lanes",512)
    mapped=0x61000000
    s.memory.store(mapped,lanes)
    guards={}
    if phase=="init":
        r.rbx,r.r11=n-1,blocks
        guards={FULL:blocks!=0,PART:blocks==0}
    elif phase in ("full","scramble"):
        domain=claripy.And(domain,b.ULT(blocks))
        r.r9,r.r8,r.r13,r.rbp=acc,acc+64,key,key+128
        r.rbx,r.r11,r.r14,r.r15=n-1,blocks,b,src+1024*b+384
        r.xmm2=PRIME
        if phase=="full":
            domain=claripy.And(domain,j.ULT(16))
            r.rdx,r.rsi=key+8*j,r.r15+64*j
            guards={FULL:j!=15,SCRAMBLE:j==15}
        else:
            guards={FULL:b+1!=blocks,PART:claripy.And(b+1==blocks,left!=0),
                    LAST:claripy.And(b+1==blocks,left==0)}
    else:
        domain=claripy.And(domain,j.ULT(left))
        r.r9,r.r8=acc,key+8*left
        r.rdx,r.rsi=key+8*j,src+1024*blocks+64*j+384
        guards={PART:j+1!=left,LAST:j+1==left}
    s.add_constraints(domain)

    def memory(st,op):
        addr=getattr(st.inspect,"mem_"+op+"_address")
        size=getattr(st.inspect,"mem_"+op+"_length")
        size=size if isinstance(size,int) else st.solver.eval_one(size)
        if addr.concrete:
            assert op=="read" and module.contains_addr(addr.concrete_value)
            return
        offset=st.solver.eval_one(addr-acc)
        assert phase=="init" and offset+size<=64
        setattr(st.inspect,"mem_"+op+"_address",mapped+offset)
    for op in ("read","write"):
        s.inspect.b("mem_"+op,when=angr.BP_BEFORE,action=lambda st,k=op:memory(st,k))
    stops={base+at for at in (FULL,SCRAMBLE,PART,LAST)}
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
        for st in states:
            g=st.regs
            equal(st,g.rsp==acc,g.r9==acc,g.r12==0,g.rdi==src,g.r10==n)
            if phase=="init":
                for k,word in enumerate(INITIAL):
                    equal(st,st.memory.load(mapped+8*k,8,endness="Iend_LE",inspect=False)==word)
            else:
                equal(st,st.memory.load(mapped,64,inspect=False)==lanes)
            if at in (FULL,SCRAMBLE):
                block=0 if phase=="init" else b+1 if phase=="scramble" else b
                equal(st,g.r14==block,g.r15==src+1024*block+384,g.rbx==n-1,g.r11==blocks,
                      g.r8==acc+64,g.rbp==key+128,g.r13==key,g.xmm2==PRIME)
                if at==FULL:
                    stripe=j+1 if phase=="full" else 0
                    equal(st,g.rax==0,g.rdx==key+8*stripe,g.rcx==src+1024*block+64*stripe,
                          g.rsi==g.rcx+384)
                else:
                    equal(st,g.rax==acc,g.rdx==key+128)
            elif at==PART:
                stripe=j+1 if phase=="partial" else 0
                equal(st,g.rax==0,g.rdx==key+8*stripe,g.rcx==src+1024*blocks+64*stripe,
                      g.rsi==g.rcx+384,g.r8==key+8*left)
            else:
                equal(st,g.rax==key+121,g.rdx==src+n)
    return {hex(at):sum(st.addr==base+at for st in done) for at in guards}
