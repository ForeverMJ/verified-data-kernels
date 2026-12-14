"""Verify the long unseeded XXH3 controllers, including their byte-offset block counters."""
import claripy
from prove_seed_blocks import INITIAL, PRIME, STARTS, default_secret, equal, reach


def controller(project,phase,bits):
    module=project.loader.main_object
    key,_=default_secret(project,False)
    if bits==64:
        endpoints=(0x342d,0x347c,0x3505,0x3557)
        entries=(0x33af,0x3465,0x34b9,0x353d)
        acc_reg,n_reg,data,key_reg,prefetch,limit,acc_end="rdi","rdx","rsi","rcx","r8","r9","r10"
    else:
        endpoints=(0x390c,0x395d,0x39e4,0x3a38)
        entries=(0x388f,0x3946,0x399a,0x3a1e)
        acc_reg,n_reg,data,key_reg,prefetch,limit,acc_end="r9","r10","rcx","rdx","rsi","rdi","r8"
    full,scramble,partial,last=endpoints
    s=project.factory.blank_state(addr=module.mapped_base+dict(zip(STARTS,entries))[phase])
    n,src,acc,b,j=[claripy.BVS(name,64) for name in ("length","input","acc","block","stripe")]
    blocks=claripy.LShR(n-1,10)
    left=claripy.LShR((n-1)&1023,6)
    domain=claripy.And(n.UGE(241),n.ULE((1<<63)-1),src!=0,src.ULE(~n),(acc&15)==0,acc.ULE((1<<64)-65))
    r=s.regs
    r.rsp,r.r11=acc,src
    setattr(r,n_reg,n)
    setattr(r,acc_reg,acc)
    mapped=0x61000000
    lanes=claripy.BVS("post_kernel_lanes",512)
    s.memory.store(mapped,lanes)
    if phase=="init":
        r.rdi=src
        r.r12,r.rbp=n-1,n-1
        r.xmm0=(INITIAL[1]<<64)+INITIAL[0]
        guards={full:blocks!=0,partial:blocks==0}
    elif phase in ("full","scramble"):
        domain=claripy.And(domain,b.ULT(blocks))
        r.r12,r.rbp,r.rbx,r.r13=n-1,1024*blocks,1024*b,src+384
        r.xmm2=PRIME
        setattr(r,limit,key+128)
        setattr(r,acc_end,acc+64)
        if phase=="full":
            domain=claripy.And(domain,j.ULT(16))
            setattr(r,key_reg,key+8*j)
            setattr(r,prefetch,src+1024*b+64*j+384)
            guards={full:j!=15,scramble:j==15}
        else:
            guards={full:b+1!=blocks,partial:claripy.And(b+1==blocks,left!=0),
                    last:claripy.And(b+1==blocks,left==0)}
    else:
        domain=claripy.And(domain,j.ULT(left))
        setattr(r,key_reg,key+8*j)
        setattr(r,prefetch,src+1024*blocks+64*j+384)
        setattr(r,limit,key+8*left)
        guards={partial:j+1!=left,last:j+1==left}
    s.add_constraints(domain)
    groups=reach(project,s,domain,guards,endpoints,acc,mapped,phase=="init")
    for at,states in groups.items():
        for st in states:
            g=st.regs
            equal(st,g.rsp==acc,g.r11==src,getattr(g,n_reg)==n,getattr(g,acc_reg)==acc)
            if phase=="init":
                for i,word in enumerate(INITIAL):
                    equal(st,st.memory.load(mapped+8*i,8,endness="Iend_LE",inspect=False)==word)
            else:
                equal(st,st.memory.load(mapped,64,inspect=False)==lanes)
            if at in (full,scramble):
                block=0 if phase=="init" else b+1 if phase=="scramble" else b
                equal(st,g.r12==n-1,g.rbp==1024*blocks,g.rbx==1024*block,g.r13==src+384,
                      getattr(g,acc_end)==acc+64,getattr(g,limit)==key+128,g.xmm2==PRIME)
            if at in (full,partial):
                block=blocks if at==partial else block
                stripe=j+1 if phase in ("full","partial") else 0
                cursor=src+1024*block+64*stripe
                equal(st,g.rax==0,getattr(g,key_reg)==key+8*stripe,getattr(g,data)==cursor,
                      getattr(g,prefetch)==cursor+384)
                if at==partial:equal(st,getattr(g,limit)==key+8*left)
            elif at==scramble:
                equal(st,g.rax==acc,getattr(g,key_reg)==key+128)
            else:
                equal(st,g.rax==0,getattr(g,key_reg)==key+121,getattr(g,data)==src+n)
    return {hex(at):len(states) for at,states in groups.items()}
