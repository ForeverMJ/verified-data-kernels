"""Compare one arbitrary XXH3_generateSecret mixing iteration in both binaries."""
import argparse
import json
from pathlib import Path

import angr
import claripy

from prove_short_digest3 import normalize, sat
from prove_transition3 import equal
from prove_update_loop import DIGEST, release_hashes

STACK, WINDOW = 0x61001000, 0x62001000
P1, P2, AVALANCHE = 0x9e3779b185ebca87, 0xc2b2ae3d27d4eb4f, 0x165667919e3779f9
K1, K2 = 0x59973f0033362349, 0xc202797692d63d58


def same(x,y):
    assert not sat(normalize(claripy.simplify(x)) != normalize(claripy.simplify(y)))


def limbs(x,constant):
    # Expand (lo + 2^32 * hi) * (c0 + 2^32 * c1) modulo 2^64.
    lo,hi=x[31:0].zero_extend(32),x[63:32].zero_extend(32)
    c0,c1=constant & 0xffffffff,constant >> 32
    return lo*c0 + ((hi*c0 + lo*c1)<<32)


def check(image,rust,repaired=False):
    project=angr.Project(str(image),auto_load_libs=False,use_sim_procedures=False)
    module=project.loader.main_object
    base=module.mapped_base
    head,exit_pc=(0x15cc0,0x15d5a) if rust else (0x7038,0x706e)
    if repaired:
        head,exit_pc=0x15bf0,0x15c95
    s=project.factory.blank_state(addr=base+(0x15b86 if repaired else 0x15c54 if rust else head))
    size,dst,i=[claripy.BVS(name,64) for name in ("capacity","dest","segment")]
    domain=claripy.And(size.UGE(136),size.ULE((1<<63)-1),i.ULT(claripy.LShR(size,4)),
                       dst!=0,dst.ULE(~size))
    s.add_constraints(domain)
    low,high=[claripy.BVS(name,64) for name in ("hash_low","hash_high")]
    old=claripy.BVS("segment_before",128)
    s.memory.store(WINDOW,old)
    r=s.regs
    r.rsp=STACK
    if repaired:
        r.rax,r.rdx,r.rbx,r.r13,r.r14=low,high,size,0,dst
    elif rust:
        r.rax,r.rdx,r.r12,r.r13,r.r15=low,high,size,0,dst
        s.memory.store(STACK+0x10,size,endness="Iend_LE")
    else:
        for name in ("XXH128","XXH3_128bits_withSeed"):
            sym=module.get_symbol(name)
            slot,=[rel.rebased_addr for rel in module.relocs if rel.symbol and rel.symbol.name==name]
            project.loader.memory.pack_word(slot,sym.rebased_addr)
        r.r14,r.r13,r.r12,r.rbx,r.rbp=STACK+32,dst,size,i,dst+16*i
        s.memory.store(STACK+32,claripy.Concat(high,low))
        s.memory.store(STACK+24,claripy.LShR(size,4),endness="Iend_LE")

    def access(st,op):
        addr=getattr(st.inspect,"mem_"+op+"_address")
        width=getattr(st.inspect,"mem_"+op+"_length")
        width=width if isinstance(width,int) else st.solver.eval_one(width)
        if isinstance(addr,int) or addr.concrete:
            at=addr if isinstance(addr,int) else addr.concrete_value
            frame_end = STACK + (16 if rust and not repaired else 24)
            if STACK-128<=at and at+width<=(STACK+64 if op=="read" else frame_end):
                return
            assert op=="read" and module.contains_addr(at)
            return
        offset=st.solver.eval_one(addr-(dst+16*i))
        assert offset+width<=16
        setattr(st.inspect,"mem_"+op+"_address",WINDOW+offset)
    for op in ("read","write"):
        s.inspect.b("mem_"+op,when=angr.BP_BEFORE,action=lambda st,k=op:access(st,k))

    # Each actual scalar multiply has the same checked operands. Cut after its
    # instruction with a fresh common result so the next stage covers all values.
    w1,w2=[claripy.BVS(name,128) for name in ("product1","product2")]
    h=low.reversed ^ (K2+i)
    h_word, upper, short_product=[claripy.BVS(name,64) for name in ("keyed_word","upper","low_product")]
    stages={}
    def wide(pc,end,reg,operand,prime,result):
        inst,=project.arch.capstone.disasm(project.loader.memory.load(base+pc,end-pc),base+pc)
        assert inst.mnemonic=="mul" and inst.op_str==reg
        def operands(st):
            same(st.regs.rax,operand)
            equal(st,getattr(st.regs,reg)==prime)
        def substitute(st):
            st.regs.rdx,st.regs.rax=result[127:64],result[63:0]
        stages[pc]=operands
        stages[end]=substitute
    wide(0x15c00 if repaired else 0x15cc6 if rust else 0x6520,0x15c03 if repaired else 0x15cc9 if rust else 0x6523,
         "rdx" if repaired else "r14" if rust else "rdi", high.reversed^low.reversed^(K1-i),P1,w1)
    word_reg="r10" if repaired else "rbx" if rust else "rdi"
    def keyed(st):
        same(getattr(st.regs,word_reg),h)
        setattr(st.regs,word_reg,h_word)
    stages[0x15c0c if repaired else 0x15cd2 if rust else 0x653d]=keyed
    prod_reg="r15" if repaired else "rsi" if rust else "rcx"
    def partial(st):
        same(getattr(st.regs,prod_reg),h_word[31:0].zero_extend(32)*0x85ebca76)
        setattr(st.regs,prod_reg,short_product)
    stages[0x15c13 if repaired else 0x15cd8 if rust else 0x6546]=partial
    def high_part(st):
        reg="r10" if repaired else "rbx" if rust else "rcx"
        same(getattr(st.regs,reg),w1[127:64]+h_word+short_product)
        setattr(st.regs,reg,upper)
    stages[0x15c19 if repaired else 0x15cde if rust else 0x655a]=high_part
    wide(0x15c22 if repaired else 0x15ce7 if rust else 0x6567,0x15c25 if repaired else 0x15cea if rust else 0x656a,
         "rcx" if rust else "rsi",(w1[63:0]+(15<<54))^upper.reversed,P2,w2)
    pre=[w2[63:0],w2[127:64]+upper*P2]
    av=[claripy.BVS("avalanche_product",64) for _ in range(2)]
    if rust:
        def before_av(st):
            for reg,v in zip(("rax",word_reg),pre):
                same(getattr(st.regs,reg),v)
                # The avalanche stages below are checked for independent words.
            st.regs.rax=abstract[0]
            setattr(st.regs,word_reg,abstract[1])
        def after_av(st):
            for j,x in enumerate(abstract):
                same(st.regs.xmm3[j*64+63:j*64],limbs(x^claripy.LShR(x,37),AVALANCHE))
            st.regs.xmm3=claripy.Concat(av[1],av[0])
        stages[0x15c2c if repaired else 0x15cf1]=before_av
        stages[0x15c69 if repaired else 0x15d2e]=after_av
    else:
        def pre_av(st):
            same(st.regs.rax,pre[0])
            same(st.regs.rcx,pre[1])
            st.regs.rax,st.regs.rcx=abstract
        stages[0x6577]=pre_av
        for j,(reg,end) in enumerate((("rdx",0x6585),("rcx",0x659d))):
            def after(st,j=j,reg=reg):
                x=abstract[j]
                same(getattr(st.regs,reg),(x^claripy.LShR(x,37))*AVALANCHE)
                setattr(st.regs,reg,av[j])
            stages[end]=after
    abstract=[claripy.BVS("avalanche_input",64) for _ in range(2)]
    stops={base+p for p in stages}|{base+head,base+exit_pc}
    m=project.factory.simgr(s,save_unconstrained=True)
    if rust:
        m.explore(find=base+head)
        entry,=m.found
        assert not m.active and not m.errored and not m.deadended and not m.unconstrained
        assert not sat(claripy.And(*entry.solver.constraints)!=domain)
        key_reg="rsi" if repaired else "r10"
        equal(entry,getattr(entry.regs,key_reg)==K2,entry.regs.r11==K1,entry.regs.r13==0,
              entry.regs.r8==(size & ~15),entry.regs.rdi==low.reversed,
              entry.regs.r9==(high.reversed^low.reversed))
        setattr(entry.regs,key_reg,K2+i)
        entry.regs.r11=K1-i
        entry.regs.r13=i*16
        m=project.factory.simgr(entry,save_unconstrained=True)
    seen=[]
    for step in range(80):
        if step:
            m.move(from_stash="active",to_stash="done",filter_func=lambda st:st.addr in (base+head,base+exit_pc))
        assert not m.errored and not m.deadended and not m.unconstrained
        if not m.active:
            break
        for st in m.active:
            pc=st.addr-base
            assert module.contains_addr(st.addr) and not project.is_hooked(st.addr)
            if pc in stages:
                stages[pc](st)
                seen.append(pc)
        m.step(extra_stop_points=stops)
    else:
        raise RuntimeError("unexplored iteration")
    assert len(seen)==len(set(seen)) and set(seen)==set(stages)
    done=m.stashes["done"]
    for addr in (head,exit_pc):
        st,=[st for st in done if st.addr==base+addr]
        again=(i+1).ULT(claripy.LShR(size,4))
        assert not sat(claripy.And(*st.solver.constraints)!=claripy.And(domain,again if addr==head else ~again))
        words=[v^claripy.LShR(v,32) for v in av]
        same(st.memory.load(WINDOW,16,inspect=False),old^claripy.Concat(words[1],words[0]).reversed)
        r=st.regs
        equal(st,r.rsp==STACK)
        if rust:
            equal(st,r.r13==16*(i+1),getattr(r,"r14" if repaired else "r15")==dst,getattr(r,key_reg)==K2+i+1,r.r11==K1-i-1,
                  r.r8==(size & ~15),r.rdi==low.reversed,r.r9==(high.reversed^low.reversed),
                  r.rbp==0x85ebca76,r.r12==(15<<54),r.rcx==P2,
                  st.memory.load(STACK+(16 if repaired else 0),8,endness="Iend_LE")==low,
                  st.memory.load(STACK+8,8,endness="Iend_LE")==high,
                  (r.rbx if repaired else st.memory.load(STACK+16,8,endness="Iend_LE"))==size)
            if not repaired:
                equal(st,r.r14==P1)
            for reg in ("xmm0","xmm1"):
                equal(st,getattr(r,reg)==getattr(entry.regs,reg))
        else:
            equal(st,r.rbx==i+1,r.rbp==dst+16*(i+1),r.r13==dst,r.r12==size,r.r14==STACK+32,
                  st.memory.load(STACK+32,16)==claripy.Concat(high,low),
                  st.memory.load(STACK+24,8,endness="Iend_LE")==claripy.LShR(size,4))
    return dict(head=hex(head),exit=hex(exit_pc),verifiedStages=len(seen),outcomes=len(done))


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    for name in ("original","candidate","report"):
        parser.add_argument(name,type=Path)
    args=parser.parse_args()
    hashes=release_hashes(args.original,args.candidate)
    cases={}
    for side,image in (("c",args.original),("rust",args.candidate)):
        cases[side]=check(image,side=="rust",side=="rust" and hashes!=DIGEST)
    args.report.write_text(json.dumps(dict(sha256=hashes,cases=cases,
        domain="Any 128-bit seed hash, valid disjoint destination, 136..PTRDIFF_MAX bytes, "
               "any complete segment index and any original segment bytes. ELF-local calls.",
        result="Identical segment masks, one 16-byte XOR per iteration, the next index "
               "and the exact final-iteration condition. The Rust key schedule starts at index zero."),indent=2)+"\n")
