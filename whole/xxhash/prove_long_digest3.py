"""Compare complete long XXH3 streaming digests for each buffered byte count."""
import argparse
from concurrent.futures import ProcessPoolExecutor
import hashlib
import json
from pathlib import Path

import claripy

from prove_crossing3 import BufferCopy
from prove_short_digest3 import SECRET, STATE, caller_address, compare_digest, projects, sat, normalize
from prove_update_loop import DIGEST


class DigestCopy(BufferCopy):
    def run(self,dst,src,size):
        if not self.state.solver.symbolic(src):
            return super().run(dst,src,size)
        n=self.state.solver.eval_one(size)
        assert 0 <= n <= self.max_bytes
        # The caller state is disjoint from the callee's private stack.
        if n:
            offset=self.state.solver.eval_one(src-caller_address("state_address",576,64,STATE))
            assert offset+n<=576
            sp=self.state.solver.eval_one(self.state.regs.rsp)
            target=self.state.solver.eval_one(dst)
            assert sp<=target and target+n<=sp+1024
            data=self.state.memory.load(src,n,endness="Iend_BE")
            self.state.memory.store(dst,data,size=n,endness="Iend_BE")
        self.clobber_volatile_registers()
        return dst


class CheckedCopy(DigestCopy):
    def run(self,dst,src,size,capacity):
        assert not self.state.solver.satisfiable(extra_constraints=[size.UGT(capacity)])
        return super().run(dst,src,size)


class Scramble:
    """Compare live lanes at both ends of the block-end mixing loop."""
    def __init__(self,providers,images,bits):
        self.stops={}
        self.captured=[[[],[]],[[],[]]]
        self.lanes=[[claripy.BVS(f"scramble_{stage}_{lane}",64,explicit_name=True)
                     for lane in range(8)] for stage in range(2)]
        for side,(image,(project,_)) in enumerate(zip(images,providers)):
            base=project.loader.main_object.mapped_base
            # C keeps the lanes in its stack frame. The Rust vector loop
            # receives them in XMM0..3 and spills each result before exit.
            offsets = (0x15330,0x153fb)
            if side==0:
                offsets=(0x7884,0x78c8) if bits==64 else (0x7d16,0x7d59)
            self.stops[image]={base+offset:lambda s,t=stage,i=side:self.capture(s,i,t,bits)
                               for stage,offset in enumerate(offsets)}

    def capture(self,s,side,stage,bits):
        old=self.captured[side][stage]
        assert not old
        addr=s.solver.eval_one(s.regs.r9 if side==0 and bits==128 else s.regs.rdi)
        for i,value in enumerate(self.lanes[stage]):
            if side==0 or stage==1:
                word=s.memory.load(addr+8*i,8,endness="Iend_LE")
                old.append(word)
                s.memory.store(addr+8*i,value,size=8,endness="Iend_LE")
            if side==1:
                reg=f"xmm{i//2}"
                pair=getattr(s.regs,reg)
                half=pair[63:0] if i%2==0 else pair[127:64]
                if stage==0:
                    old.append(half)
                else:
                    assert not sat(half!=word)
                setattr(s.regs,reg,claripy.Concat(pair[127:64],value) if i%2==0 else claripy.Concat(value,pair[63:0]))

    def verify(self):
        for left,right in zip(*self.captured):
            assert len(left)==len(right)==8
            for a,b in zip(left,right):
                assert not sat(normalize(claripy.simplify(a))!=normalize(claripy.simplify(b)))


def setup(images):
    for image,side in zip(images,("c","rust")):
        assert hashlib.sha256(image.read_bytes()).hexdigest()==DIGEST[side]
    providers=projects(images,("merge3","long64","long128"))
    hooks={}
    for image,(project,_) in zip(images,providers):
        module=project.loader.main_object
        hooks[image]=set()
        for name,procedure in (("memcpy",DigestCopy),("__memcpy_chk",CheckedCopy)):
            if name in module.imports:
                reloc=module.imports[name]
                addr=reloc.resolvedby.rebased_addr
                assert project.loader.memory.unpack_word(reloc.rebased_addr)==addr
                project.hook(addr,procedure(),replace=True)
                hooks[image].add(addr)
    total=claripy.BVS("total",64,explicit_name=True)
    total=claripy.If(total.UGT(240),total,claripy.BVV(241,64))
    return providers,hooks,total


def compare_long(providers,images,bits,state,regions,hooks,windows,crossing,local_default=False):
    scramble=Scramble(providers,images,bits) if crossing else None
    inputs=[window[1] for window in windows]
    if scramble:
        inputs.extend(lane for stage in scramble.lanes for lane in stage)
    products=compare_digest(providers,images,bits,state,regions,hooks,
                            extra_stops=scramble.stops if scramble else None,
                            extra_inputs=inputs,read_windows=windows,local_default=local_default,
                            state_address=caller_address("state_address",576,64,STATE))
    if scramble:
        scramble.verify()
    return products


def verify_partition(task):
    images,counts,*mode=task
    default=bool(mode and mode[0])
    providers,hooks,total=setup(images)
    results=[]
    for count in counts:
        for external in ((False,) if default else (False,True)):
            size=136 if external else 192
            key=caller_address("key_address",size,1,SECRET) if external else claripy.BVV(0,64)
            state_ptr=caller_address("state_address",576,64,STATE)
            per_block=(size-64)//8
            # Above 64 bytes the two release binaries consume k full stripes
            # then read the final stripe at buffer + count - 64.
            if count>64:
                used=claripy.BVS("offset_in_group",6,explicit_name=True).zero_extend(26)+count
                window=(state_ptr+256+used.zero_extend(32)-64,
                        claripy.BVS("last_stripe",512,explicit_name=True))
                positions=range(per_block)
            else:
                used=claripy.BVV(count,32)
                window=None
                positions=[None]
            for position in positions:
                fields=claripy.BVS("initial_state",576*8,explicit_name=True).chop(8)
                for offset,width,value in ((536,8,(size-64)//8),
                                           (544,8,size-64)):
                    fields[offset:offset+width]=claripy.BVV(value,width*8).reversed.chop(8)
                fields[568:576]=key.reversed.chop(8)
                fields[512:516]=used.reversed.chop(8)
                pos=claripy.BVS("stripe_position",64,explicit_name=True)
                pos=claripy.If(pos.ULT(per_block),pos,claripy.BVV(0,64)) if position is None else claripy.BVV(position,64)
                fields[520:528]=pos.reversed.chop(8)
                fields[528:536]=total.reversed.chop(8)
                state=claripy.Concat(*fields)
                key_windows=[(key,claripy.BVS("caller_secret",size*8,explicit_name=True),key,size)] if external else []
                for bits in (64,128):
                    crossing=position is not None and position+(count-1)//64>=per_block
                    windows=[(*window,state_ptr,576),*key_windows] if window else key_windows
                    products=compare_long(providers,images,bits,state,[],hooks,windows,crossing,local_default=default)
                    results.append(dict(bufferedMin=count,bufferedMax=count+63 if window else count,
                                        stripePosition="all" if position is None else position,
                                        scrambled=crossing,returnBits=bits,
                                        externalSecret=external,pairedProducts=products))
    if default:
        for case in results:
            del case["externalSecret"]
            case["secretStorage"] = "ELF default"
    return results


if __name__=="__main__":
    cli=argparse.ArgumentParser()
    for key in ("original","candidate","report"):
        cli.add_argument(key,type=Path)
    cli.add_argument("--jobs",type=int,default=1)
    cli.add_argument("--default-secret",action="store_true")
    args=cli.parse_args()
    if args.jobs<1:
        cli.error("jobs must be positive")
    images=(args.original,args.candidate)
    counts=[*range(65),65,129,193]
    workers=min(args.jobs,len(counts))
    tasks=[(images,counts[i::workers],args.default_secret) for i in range(workers)]
    with ProcessPoolExecutor(workers) as pool:
        cases=sorted((case for batch in pool.map(verify_partition,tasks) for case in batch),
                     key=lambda c:(c["bufferedMin"],c.get("externalSecret",False),c["returnBits"]))
    args.report.write_text(json.dumps(dict(
        originalSha256=hashlib.sha256(images[0].read_bytes()).hexdigest(),
        candidateSha256=hashlib.sha256(images[1].read_bytes()).hexdigest(),
        domain=("Linux AMD64, state at any valid nonwrapping 64-byte aligned address with each pinned ELF’s immutable 192-byte default key. Every total length 241..UINT64_MAX, buffer occupancy 0..256 and legal stripe position. Arbitrary state bytes outside the specified fields." if args.default_secret else "Linux AMD64, any valid nonwrapping 64-byte aligned state address, totalLen anywhere in 241..UINT64_MAX. Each buffer occupancy 0..256, stripe positions listed per case, all buffer and accumulator bytes. Arbitrary 192-byte inline secret or 136-byte external secret at any valid disjoint nonwrapping address."),
        observation="Read-only state and equal full digest return. Standard disjoint memcpy contract; each fortified copy must fit its destination capacity.",
        cases=cases),indent=2)+"\n")
