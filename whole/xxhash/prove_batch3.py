"""Check direct-input stripe-batch selection and block-end transitions."""
import argparse
import hashlib
import json
from pathlib import Path

import angr
import claripy

import consume_frame3
from prove_crossing3 import DIGEST, STATE, normalize, sat

STACK = 0x60010000
ACC = STACK + 16
POS = STATE + 520
KEY_WINDOW = 0x60018003
PRIME = 0x9E3779B1

# C keeps full and partial batches in distinct loops. Rust uses one loop.
C_FULL, C_PART, C_DONE = 0x2998, 0x2c50, 0x2cb9
R_BATCH, R_DONE = 0x15450, 0x15565


def check(image, rust, finishing, partial=False):
    project = angr.Project(str(image), auto_load_libs=False, use_sim_procedures=False)
    base = project.loader.main_object.mapped_base
    block, residue, pos, count, source, key = [
        claripy.BVS(name, 64) for name in ("block", "residue", "position", "count", "source", "key")
    ]
    size = 64 + block*8 + residue
    tail = claripy.BVS("tail_minus_one", 6).zero_extend(58) + 1
    end = source + 64*count + tail
    stack=claripy.BVS("stack",64)
    acc_addr=claripy.BVS("acc_address",64) if rust else stack+16
    caller_state=claripy.BVS("caller_state",64)
    pos_addr=claripy.BVS("pos_address",64) if rust else caller_state+520
    # The last PTRDIFF_MAX-sized update can have 63 tail bytes after its
    # complete stripes. Express the byte limit without rounding down.
    domain = claripy.And(block.UGE(9), block.ULE(((1<<63)-65)//8), residue.ULT(8),
                         pos.ULT(block), count.UGE(1), (acc_addr & 15)==0,
                         count.ULE(((1<<63)-1)//64),
                         (count*64+tail).ULE((1<<63)-1))
    if not rust:
        domain=claripy.And(domain,(caller_state&63)==0,caller_state!=0,caller_state.ULE((1<<64)-1-576))
    if not rust and not finishing:
        domain = claripy.And(domain, (count*64+tail).UGT(256))
    remaining_in_block = block-pos
    batch = claripy.If(count.ULT(remaining_in_block), count, remaining_in_block)
    left = count-batch
    crossing = count.UGE(remaining_in_block)
    # The inner stripe lemma needs enough key bytes for every stripe in
    # this batch. Positive progress and closure justify induction over all
    # remaining batches, including a partial first block.
    next_pos=claripy.If(crossing,claripy.BVV(0,64),pos+batch)
    obligations=claripy.And(batch.UGE(1),batch.ULE(count),left.ULT(count),
                            next_pos.ULT(block),(pos*8+64+(batch-1)*8).ULE(size),
                            claripy.Or(left==0,next_pos==0))
    assert not sat(claripy.And(domain,claripy.Not(obligations)))
    old = claripy.BVS("accumulator", 512)
    secret = claripy.BVS("last_64_secret_bytes", 512)
    entry = (0x15539 if finishing else 0x1540d) if rust else (0x29f0 if finishing else 0x291e)
    if partial:
        assert finishing and not rust
        entry=0x2ca8
    if finishing and not rust:
        domain = claripy.And(domain, claripy.Not(crossing) if partial else crossing)
    state = project.factory.blank_state(addr=base+entry)
    state.add_constraints(domain)
    regs = state.regs
    regs.rsp = stack
    state.memory.store(ACC, old)
    state.memory.store(KEY_WINDOW, secret)
    def word(addr, value):
        state.memory.store(addr, value, size=8, endness="Iend_LE")
    old_slot=claripy.BVS("deferred_initial_position",64) if finishing and not rust and not partial else pos
    word(POS, old_slot)
    word(STATE+536, block)
    word(STATE+544, size-64)
    if rust:
        caller_rbp=regs.rbp
        regs.rdi,regs.rsi,regs.rdx,regs.rcx = acc_addr,pos_addr,block,source
        regs.r8,regs.r9,regs.rax = (left if finishing else count)*64,key,size
        regs.r12 = pos
        prime_vec=project.loader.memory.unpack_word(base+0x5850,size=16)
        assert prime_vec == PRIME + (PRIME<<64)
        regs.xmm4=prime_vec
        for j in range(4):
            setattr(regs,f"xmm{j}",old.get_bytes(j*16,16).reversed)
        if finishing:
            regs.r15,regs.r14 = batch,batch*64
    else:
        regs.rbx,regs.rbp,regs.r11,regs.r15 = caller_state,key,source,end
        regs.r8=caller_state+256
        if partial:
            regs.rdi,regs.rax=batch,caller_state+448
            regs.r8=caller_state+256
        elif finishing:
            regs.r8=caller_state+256
            word(STACK, key)
            word(STACK+8, end)
            regs.rdi,regs.r10,regs.r12 = count,batch,block
            regs.rdx,regs.rsi,regs.r13,regs.r9 = acc_addr,acc_addr+64,key+size-64,caller_state+448
            regs.xmm1 = claripy.BVV(PRIME,32).concat(*[claripy.BVV(PRIME,32)]*3)
    # Only the scramble reads the final secret bytes. Verify its relative
    # address before redirecting each load to the concrete symbolic window.
    def access(s, kind):
        addr=getattr(s.inspect,"mem_"+kind+"_address")
        width=getattr(s.inspect,"mem_"+kind+"_length")
        width=width if isinstance(width,int) else s.solver.eval_one(width)
        regions=[(acc_addr,ACC,64),(pos_addr,POS,8)]
        if not rust:
            regions.append((stack,STACK,16))
            if kind=="read":
                regions.extend([(caller_state+536,STATE+536,8),(caller_state+544,STATE+544,8)])
        for origin,mapped,length in regions:
            delta=claripy.simplify(addr-origin)
            if delta.concrete and delta.concrete_value+width<=length:
                setattr(s.inspect,"mem_"+kind+"_address",mapped+delta.concrete_value)
                return
        if addr.concrete:
            at=addr.concrete_value
            assert not rust and kind=="read" and (
                at==base+0x80c0 and width==16)
            return
        assert kind=="read" and finishing
        at=s.solver.eval_one(addr-(key+size-64))
        assert at+width<=64
        s.inspect.mem_read_address=KEY_WINDOW+at
    for kind in ("read","write"):
        state.inspect.b("mem_"+kind,when=angr.BP_BEFORE,action=lambda s,k=kind:access(s,k))
    stops = (R_BATCH,R_DONE) if rust else (C_FULL,C_PART,C_DONE)
    targets = {base+offset for offset in stops}
    manager = project.factory.simgr(state,save_unconstrained=True)
    for _ in range(40):
        manager.move(from_stash="active",to_stash="done",filter_func=lambda s:s.addr in targets)
        assert not manager.errored and not manager.unconstrained and not manager.deadended
        if not manager.active:
            break
        manager.step(extra_stop_points=targets)
    else:
        raise AssertionError("unexplored batch transition")
    after_pos = claripy.If(crossing, claripy.BVV(0,64), pos+batch) if finishing else pos
    available = left if finishing else count
    next_batch = claripy.If(available.ULT(block-after_pos),available,block-after_pos)
    next_input = source+batch*64 if finishing else source
    conditions = ({R_BATCH:available!=0,R_DONE:available==0} if rust else
                  {C_FULL:available.UGE(block-after_pos),C_PART:claripy.And(available!=0,available.ULT(block-after_pos)),C_DONE:available==0})
    states=manager.stashes["done"]
    for offset,pred in conditions.items():
        guards=[claripy.And(*s.solver.constraints) for s in states if s.addr==base+offset]
        assert not sat(claripy.Or(*guards)!=claripy.And(domain,pred)),hex(offset)
    for s in states:
        off=s.addr-base
        r=s.regs
        mem=lambda addr,n:s.memory.load(addr,n,endness="Iend_LE",inspect=False)
        expected=[r.rsp==stack]
        for j in range(8):
            lane=old.get_bytes(j*8,8).reversed
            x=lane^claripy.LShR(lane,47)^secret.get_bytes(j*8,8).reversed
            # Multiplication modulo 2^64, split into exactly two 32-bit terms.
            mixed=x[31:0].zero_extend(32)*PRIME + ((x[63:32].zero_extend(32)*PRIME)<<32)
            exp=claripy.If(crossing,mixed,lane) if finishing else lane
            expected.append(normalize(claripy.simplify(mem(ACC+8*j,8)))==normalize(claripy.simplify(exp)))
        if rust:
            expected.extend([r.rbp==caller_rbp,r.xmm4==prime_vec,r.rcx==next_input,r.rdi==acc_addr,r.rsi==pos_addr,r.rdx==block,r.rax==size,r.r9==key])
            for j in range(4):
                expected.append(getattr(r,f"xmm{j}")==mem(ACC+16*j,16))
            if off==R_BATCH:
                expected.extend([r.r13==0,r.r14==next_batch*64,r.r15==next_batch,
                                 r.r12==after_pos,r.rbx==after_pos*8,r.r11==size-after_pos*8,
                                 r.r8==(available-next_batch)*64])
            else:
                expected.extend([r.r15==after_pos,r.r8==0])
        else:
            expected.extend([r.r11==next_input,r.rbx==caller_state,r.r8==caller_state+256,
                             mem(POS,8)==(old_slot if off==C_FULL else after_pos)])
            if off==C_FULL:
                expected.extend([r.r14-384==next_input,r.r15==0,r.r10==next_batch,
                                 r.rcx==key+after_pos*8,r.rdi==available,r.rdx==acc_addr,
                                 r.r12==block,r.r13==key+size-64,mem(STACK,8)==key,
                                 mem(STACK+8,8)==end,r.xmm1==claripy.BVV(PRIME,32).concat(*[claripy.BVV(PRIME,32)]*3),r.r9==caller_state+448,r.rsi==acc_addr+64])
            elif off==C_PART:
                expected.extend([r.r10-384==next_input,r.rbp==0,r.rdi==next_batch,
                                 r.rcx==key+after_pos*8,r.rdx==acc_addr,r.rax==caller_state+448,r.r15==end])
            else:
                expected.extend([r.rax==caller_state+448,r.r15==end])
        assert not s.solver.satisfiable(extra_constraints=[claripy.Not(claripy.And(*expected))]),(rust,finishing,hex(off))
    return dict(provider="rust" if rust else "c",entry=hex(entry),paths=len(states),positiveProgress=True,
                exits=sorted({hex(s.addr-base) for s in states}))


if __name__=="__main__":
    cli=argparse.ArgumentParser()
    for name in ("original","candidate","report"):
        cli.add_argument(name,type=Path)
    args=cli.parse_args()
    images=(args.original,args.candidate)
    for img,side in zip(images,("c","rust")):
        assert hashlib.sha256(img.read_bytes()).hexdigest()==DIGEST[side]
    cases=[check(img,rust,finish) for rust,img in enumerate(images) for finish in (False,True)]
    cases.append(check(images[0],False,True,partial=True))
    frame=consume_frame3.verify(angr.Project(str(images[1]),auto_load_libs=False,use_sim_procedures=False))
    args.report.write_text(json.dumps(dict(sha256=DIGEST,cases=cases,rustFrame=frame,
        domain="Linux AMD64, arbitrary legal stripe position, key size 136..PTRDIFF_MAX, complete stripes plus a 1..64 byte tail within PTRDIFF_MAX. Valid disjoint live windows; symbolic aligned private accumulator addresses, any valid 64-byte aligned C state address.",
        observation="Batch selection, next input/key positions, all eight block-end scramble lanes, branch coverage and exact next batch registers."),indent=2)+"\n")
