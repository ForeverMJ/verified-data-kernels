"""Compose the full-stripe lemma with XXH32/64_update entry and return code."""
import argparse
from concurrent.futures import ProcessPoolExecutor
import json
from pathlib import Path
import sys

import angr
import claripy

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from prove_scalars import RETURN, sat
from prove_update import Copy, load
from prove_update_loop import DIGEST, LOOPS, prove
import hashlib


STATE_BACKING = 0x60002000
INPUT_BACKING = 0x60004001


class TailCopy(Copy):
    def run(self, dst, src, length):
        # In the suffix the compiler may call memcpy even for zero bytes.
        # Verify its ABI arguments before applying the disjoint-copy contract.
        prefix, prefix_source, prefix_dst = self.state.globals["classic_prefix"]
        if prefix and not self.state.solver.satisfiable(extra_constraints=[src != prefix_source]):
            assert not self.state.solver.satisfiable(extra_constraints=[claripy.Or(length != prefix, dst != prefix_dst)])
            self.state.memory.store(dst, self.state.memory.load(src, prefix), size=prefix)
            self.clobber_volatile_registers()
            return dst
        address, source, count, contents = self.state.globals["tail_copy"]
        solver = self.state.solver
        assert not solver.satisfiable(extra_constraints=[
            claripy.Or(dst != address, src != source, length != count)])
        for i, byte in enumerate(contents):
            old = self.state.memory.load(address+i,1)
            self.state.memory.store(address+i,claripy.If(count.UGT(i),byte,old),size=1)
        self.clobber_volatile_registers()
        return dst


def reach(project,state,target,hook):
    manager=project.factory.simgr(state,save_unconstrained=True)
    for _ in range(35):
        manager.move(from_stash="active",to_stash="done",filter_func=lambda s:s.addr==target)
        assert not manager.errored and not manager.unconstrained and not manager.deadended
        if not manager.active:
            break
        assert all((project.loader.main_object.contains_addr(s.addr) and not project.is_hooked(s.addr))
                   or s.addr==hook for s in manager.active)
        manager.step(extra_stop_points={target})
    else:
        raise AssertionError("Unexplored path")
    result=manager.stashes["done"]
    assert result
    return result


def check(project,side,bits,hook,used,with_loop,state_mod8=0):
    width=bits//8
    stripe=4*width
    size,count_offset=(48,40) if bits==32 else (88,72)
    data=claripy.BVS("input_address",64)
    state_addr=claripy.BVS("state_address",64)
    length=claripy.BVS("length",64)
    # An actual readable array must also be disjoint from the live call stack.
    prefix_size=stripe-used if used else 0
    domain=claripy.And(data != 0, data.ULE(~length), state_addr != 0, (state_addr & 7) == state_mod8,
                       state_addr.ULE((1<<64)-1-size),
                       claripy.Or((data+length).ULE(state_addr), (state_addr+size).ULE(data)),
                       length.UGT(stripe),length.ULE((1<<63)-1),
                       length.UGE(prefix_size+stripe) if with_loop else length.ULT(prefix_size+stripe))
    assert sat(domain)
    tail=(length-prefix_size) & (stripe-1)
    whole=length-prefix_size-tail
    prefix=[claripy.BVS(f"prefix_{i}",8) for i in range(prefix_size)]
    buffer_offset=8+4*width
    contents=[claripy.BVS(f"tail_{i}",8) for i in range(stripe)]
    start=project.loader.main_object.get_symbol(f"XXH{bits}_update").rebased_addr
    h,e,regs=LOOPS[bits,side]
    st=project.factory.call_state(start,state_addr,data,length,prototype="int f(void *, void *, unsigned long)",ret_addr=RETURN)
    stack=st.solver.eval_one(st.regs.rsp)
    st.add_constraints(domain)
    st.globals["tail_copy"]=(state_addr+buffer_offset,data+prefix_size+whole,tail,contents)
    initial=[claripy.BVS(f"state_{i}",8) for i in range(size)]
    initial[0]=(initial[0] & (256-stripe)) | used
    initial[count_offset:count_offset+4]=[claripy.BVV(n,8) for n in used.to_bytes(4,"little")]
    st.memory.store(STATE_BACKING,claripy.Concat(*initial))
    st.globals["classic_prefix"]=(prefix_size,data,state_addr+buffer_offset+used)
    if prefix:
        st.memory.store(INPUT_BACKING,claripy.Concat(*prefix) if len(prefix)>1 else prefix[0])
    state_after_fill=list(initial)
    if used:
        state_after_fill[buffer_offset+used:buffer_offset+stripe]=prefix
    starting_lanes=[]
    for i in range(4):
        lane=claripy.Concat(*reversed(initial[8+i*width:8+(i+1)*width]))
        if used:
            offset=buffer_offset+i*width
            word=claripy.Concat(*reversed(state_after_fill[offset:offset+width]))
            factor,scale,rot=((0x85ebca77,0x9e3779b1,13) if bits==32 else
                              (0xc2b2ae3d27d4eb4f,0x9e3779b185ebca87,31))
            lane=claripy.RotateLeft(lane+word*factor,rot)*scale
        starting_lanes.append(lane)
    def memory(s,kind):
        addr=getattr(s.inspect,"mem_"+kind+"_address")
        n=getattr(s.inspect,"mem_"+kind+"_length")
        n=n if isinstance(n,int) else s.solver.eval_one(n)
        if s.solver.symbolic(addr):
            if not s.solver.satisfiable():
                setattr(s.inspect,"mem_"+kind+"_address",stack-64)
                return
            regions=[(state_addr, STATE_BACKING, size)]
            if kind=="read" and prefix_size:
                regions.append((data, INPUT_BACKING, prefix_size))
            for base,backing,extent in regions:
                offsets=s.solver.eval_upto(addr-base,2)
                if len(offsets)==1 and offsets[0]+n<=extent:
                    setattr(s.inspect,"mem_"+kind+"_address",backing+offsets[0])
                    return
            raise AssertionError(("access outside state and input prefix",hex(s.addr),kind,addr,n))
        a=s.solver.eval_one(addr)
        if STATE_BACKING<=a and a+n<=STATE_BACKING+size: return
        if kind=="read" and a == project.loader.main_object.imports["memcpy"].rebased_addr and n==8: return
        assert stack-512<=a and a+n<=stack+8
    for kind in ("read","write"):
        st.inspect.b("mem_"+kind,when=angr.BP_BEFORE,action=lambda s,k=kind:memory(s,k))
    headers=reach(project,st,start+h,hook) if with_loop else [st]
    assert not sat(claripy.Or(*(claripy.And(*s.solver.constraints) for s in headers)) != domain)
    final_lanes=[claripy.BVS(f"after_lane{i}",bits) for i in range(4)]
    for s in headers:
        if with_loop:
            checks=[(getattr(s.regs,r),starting_lanes[i])
                    for i,r in enumerate(regs)]
            if side=="c":
                checks += [(s.regs.rdi,data+prefix_size),(getattr(s.regs,"r11" if bits==32 else "r12"),data+length-stripe+1)]
            else:
                index="rdx" if bits==32 else "r9"
                checks += [(s.regs.rsi,data+prefix_size),(getattr(s.regs,index),0),(s.regs.r12,whole)]
            if bits==64:
                checks += [(getattr(s.regs,"rbp" if side=="c" else "r13"),0xc2b2ae3d27d4eb4f),
                           (getattr(s.regs,"r11" if side=="c" else "rbp"),0x9e3779b185ebca87)]
            assert not s.solver.satisfiable(extra_constraints=[claripy.Or(*(a!=b for a,b in checks))])
            # Apply the separately checked loop theorem. Keep only its preserved
            # registers, common final lanes, cursor and count; forget scratch values.
            for r in (("r10",) if side=="c" or bits==64 else ("r10","r11","rbp")):
                setattr(s.regs,r,claripy.BVS("scratch",64))
            for reg,value in zip(regs,final_lanes):
                setattr(s.regs,reg,value)
            if side=="c":
                s.regs.rdi=data+prefix_size+whole
            else:
                setattr(s.regs,index,whole)
            s.regs.cc_op=0
            s.regs.cc_dep1=claripy.BVS("loop_exit_flags",64)
            s.regs.rip=start+e
        else:
            final_lanes=starting_lanes
        returns=reach(project,s,RETURN,hook)
        coverage=claripy.Or(*(claripy.And(*v.solver.constraints) for v in returns))
        assert not sat(coverage != claripy.And(*s.solver.constraints))
        expected=list(state_after_fill)
        def put(offset,value):
            expected[offset:offset+value.size()//8]=value.reversed.chop(8)
        total=claripy.Concat(*reversed(initial[:width]))
        next_total=total+length[bits-1:0]
        assert not sat(claripy.And(domain,(next_total & (stripe-1)) != tail[bits-1:0]))
        put(0,next_total)
        if bits==32:
            put(4,claripy.Concat(*reversed(initial[4:8])) | 1)
        for i,value in enumerate(final_lanes):
            put(8+i*width,value)
        put(count_offset,tail[31:0])
        for i, byte in enumerate(contents):
            expected[buffer_offset+i]=claripy.If(tail.UGT(i),byte,state_after_fill[buffer_offset+i])
        for v in returns:
            actual=v.memory.load(STATE_BACKING,size)
            assert not v.solver.satisfiable(extra_constraints=[claripy.Or(v.regs.eax!=0,actual!=claripy.Concat(*expected))])
    return dict(stripeBytes=stripe,loopHeaderPaths=len(headers) if with_loop else 0,
                minimumLength=max(stripe+1,prefix_size+stripe) if with_loop else stripe+1,
                maximumLength=(1<<63)-1 if with_loop else prefix_size+stripe-1)


def verify_family(task):
    side, image, bits = task
    project, hook = load(image,TailCopy)
    prove(project,side,bits)
    stripe=bits//2
    cases=[]
    for state_mod8 in range(0,8,bits//8):
        for used in range(stripe):
            case=dict(initialCount=used,stateAddressMod8=state_mod8,
                      loop=check(project,side,bits,hook,used,True,state_mod8))
            if 0<used<stripe-1:
                case["withoutLoop"]=check(project,side,bits,hook,used,False,state_mod8)
            cases.append(case)
    return side,str(bits),cases


if __name__=="__main__":
    cli=argparse.ArgumentParser()
    for arg in ("original","candidate","report"):
        cli.add_argument(arg,type=Path)
    a=cli.parse_args()
    result={"c":{}, "rust":{}}
    tasks=[]
    for side,image in (("c",a.original),("rust",a.candidate)):
        assert hashlib.sha256(image.read_bytes()).hexdigest()==DIGEST[side]
        tasks.extend((side,image,bits) for bits in (32,64))
    with ProcessPoolExecutor(max_workers=len(tasks)) as pool:
        for side,bits,cases in pool.map(verify_family,tasks):
            result[side][bits]=cases
    a.report.write_text(json.dumps(dict(sha256=DIGEST,checks=result,
        domain="Any valid initial buffer count equal to total length modulo stripe size; arbitrary input length greater than one stripe through PTRDIFF_MAX, arbitrary valid aligned state and disjoint nonwrapping input addresses. Arbitrary other state bytes, all input bytes. Standard disjoint memcpy semantics.",
        result="Both complete update calls return success and leave identical full states for any number of stripes and every possible tail length, including its buffer contents and count."),indent=2)+"\n")
