"""Binary comparison of an XXH3 streaming update across the 256-byte buffer boundary."""
import argparse
import hashlib
import json
from pathlib import Path
import sys

import claripy

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from prove_scalars import paths, sat
from prove_update import Copy, load
from prove_update_loop import DIGEST
from bitvectors import normalize

STATE=0x60002000
SOURCE=0x60004001


class BufferCopy(Copy):
    max_bytes = 256


def check(images, bits, used, position, tail, external_size=None):
    secret_size = 192 if external_size is None else external_size
    assert secret_size >= 136
    per_block = (secret_size-64)//8
    assert 0 <= position < per_block
    secret_addr = 0 if external_size is None else 0x60008003
    secret_regions = []
    if external_size is not None:
        secret_regions.append((secret_addr,claripy.BVS("caller_secret",secret_size*8,explicit_name=True)))
    raw=claripy.BVS("initial_state",576*8,explicit_name=True)
    fields=raw.chop(8)
    for offset,width,value in ((512,4,used),(520,8,position),(536,8,per_block),(544,8,secret_size-64),(568,8,secret_addr)):
        fields[offset:offset+width]=[claripy.BVV(b,8) for b in value.to_bytes(width,"little")]
    state=claripy.Concat(*fields)
    length=256-used+tail
    data=claripy.BVS("append",8*length,explicit_name=True)
    outcomes=[]
    mix_inputs=[]
    replacements=[claripy.BVS(f"before_scramble_{i}",64,explicit_name=True) for i in range(8)]
    crossing=position+4>=per_block
    for side,image in enumerate(images):
        project,hook=load(image,BufferCopy)
        assert hashlib.sha256(image.read_bytes()).hexdigest()==DIGEST[("c","rust")[side]]
        module=project.loader.main_object
        captured=[]
        def capture(s):
            if s.globals.get("scramble_started",False):
                return
            s.globals["scramble_started"]=True
            if side==0:
                addr=s.solver.eval_one(s.regs.rax)
                assert addr==s.solver.eval_one(s.regs.rdx) and addr+64==s.solver.eval_one(s.regs.rsi)
                for i,lane in enumerate(replacements):
                    captured.append(s.memory.load(addr+8*i,8,endness="Iend_LE"))
                    s.memory.store(addr+8*i,lane,size=8,endness="Iend_LE")
            else:
                for i in range(4):
                    reg=f"xmm{i}"
                    pair=getattr(s.regs,reg)
                    captured.extend((pair[63:0],pair[127:64]))
                    setattr(s.regs,reg,claripy.Concat(replacements[2*i+1],replacements[2*i]))
        offsets=(0x29fa,0x2dfa) if side==0 else (0x15330,)
        checkpoints={module.mapped_base+o:capture for o in offsets} if crossing else {}
        results=paths(image,f"XXH3_{bits}bits_update",[STATE,SOURCE,length],
                      signature="int f(void *,void *,unsigned long)",buffer=(STATE,state),
                      read_buffer=(SOURCE,data),extra_read_buffers=secret_regions,
                      inputs=[state,data,*replacements,*(v for _,v in secret_regions)],write=True,include_write_return=True,
                      width=32,project=project,permitted_hook=hook,stack_canary=True,max_steps=500,checkpoints=checkpoints)
        assert len(results)==1
        guard,output=results[0]
        assert not sat(claripy.Not(guard))
        assert not sat(output.get_bytes(0,4)!=0)
        assert not sat(output.get_bytes(4+512,4).reversed!=tail)
        assert not sat(output.get_bytes(4+520,8).reversed!=(position+4)%per_block)
        assert not sat(output.get_bytes(4+256,tail)!=data.get_bytes(length-tail,tail))
        assert len(captured)==(8 if crossing else 0)
        mix_inputs.append(captured)
        if external_size is not None and position+4==per_block:
            # Toggle the top bit of the last key byte, which feeds the high
            # bit of lane seven during the terminal scramble. It is outside
            # the stripe-key reads that produced the incoming lanes.
            secret=secret_regions[0][1]
            def flip(word):
                return claripy.replace(word,secret,secret ^ 0x80)
            for lane in captured:
                assert not sat(flip(lane)!=lane)
            last_lane=output.get_bytes(4+56,8).reversed
            assert not sat(flip(last_lane)!=(last_lane ^ (1<<63)))
        outcomes.append(output)
    for a,b in zip(*mix_inputs):
        assert not sat(normalize(claripy.simplify(a))!=normalize(claripy.simplify(b)))
    left,right=outcomes
    for offset in range(4,580,8):
        a,b=[normalize(claripy.simplify(word.get_bytes(offset,8))) for word in (left,right)]
        assert not sat(a!=b),(bits,position,used,offset)
    assert sat(left.get_byte(4+256)!=(right.get_byte(4+256)^1))
    return dict(initialBufferedBytes=used,inputBytes=length,initialStripePosition=position,
                finalStripePosition=(position+4)%per_block,finalBufferedBytes=tail,
                preScrambleLanesCompared=len(mix_inputs[0]))


if __name__=="__main__":
    cli=argparse.ArgumentParser()
    for arg in ("original","candidate","report"):
        cli.add_argument(arg,type=Path)
    a=cli.parse_args()
    images=(a.original,a.candidate)
    cases={str(bits):[check(images,bits,250,position,1) for position in range(16)]
           + [check(images,bits,used,pos,tail) for pos in (11,15) for used,tail in ((1,256),(256,1),(128,64))]
           for bits in (64,128)}
    a.report.write_text(json.dumps(dict(originalSha256=hashlib.sha256(a.original.read_bytes()).hexdigest(),
        candidateSha256=hashlib.sha256(a.candidate.read_bytes()).hexdigest(),cases=cases,
        domain="Fixed disjoint addresses; arbitrary input, buffered bytes, lanes and internal 192-byte secret. State count, internal-secret selection, secret length and stripe position as recorded.",
        boundary="Four stripes consumed with or without a block-end scramble for the recorded layouts. Other chunk sizes require further checks.",
        compared="Success code and all 576 final state bytes. Standard disjoint memcpy semantics."),indent=2)+"\n")
