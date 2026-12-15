"""Compare a full-buffer consume followed by a bounded nonempty tail."""
from proof_checkpoint import resumable
import argparse
from concurrent.futures import ProcessPoolExecutor
import hashlib
import json
from pathlib import Path

import claripy
import inline_copy3
from inline_copy3 import check_lengths
from direct_input3 import DirectInput
from prove_reset3 import default_secret
from prove_crossing3 import BufferCopy, STATE, SOURCE, DIGEST, paths, sat, load, normalize

BUF=STATE+256


def equal(s,*conditions):
    assert not s.solver.satisfiable(extra_constraints=[claripy.Not(claripy.And(*conditions))])


def transition(images,bits,position,external,distance=None,residue=None,direct=False,empty=False,local_default=False):
    used=claripy.BVS("used_minus_one",8,explicit_name=True).zero_extend(56)+1
    tail=claripy.BVS("tail_minus_one",8,explicit_name=True).zero_extend(56)+1
    space=256-used
    if empty:
        assert direct
        used=space=claripy.BVV(0,64)
    if direct:
        raw=claripy.BVS("remaining_length",63,explicit_name=True).zero_extend(1)
        remaining=claripy.If(claripy.And(raw.UGT(256),raw.ULE(((1<<63)-1)-space)),raw,claripy.BVV(257,64))
        tail=remaining-((remaining-1)&~63)
        length=space+remaining
    else:
        length=space+tail
    raw_input=claripy.BVS("input_address",64,explicit_name=True)
    source_ptr=claripy.If(claripy.Or(raw_input==0,raw_input.UGT(~length)),claripy.BVV(SOURCE,64),raw_input)
    raw_state=claripy.BVS("caller_state",64,explicit_name=True)
    state_ptr=claripy.If(claripy.And(raw_state!=0,(raw_state&63)==0,raw_state.ULE((1<<64)-1-576)),raw_state,claripy.BVV(STATE,64))
    buf_ptr=state_ptr+256
    secret_size=136 if external else 192
    per_block=(secret_size-64)//8
    windows=[]
    if distance is None:
        crossing=position+4>=per_block
        pos=claripy.BVV(position,64)
        block=claripy.BVV(per_block,64)
        size=claripy.BVV(secret_size,64)
    else:
        raw=claripy.BVS("block_count",60,explicit_name=True).zero_extend(4)
        block=claripy.If(claripy.Or(raw.ULT(9),raw.UGT(((1<<63)-65)//8)),claripy.BVV(9,64),raw)
        rem=(claripy.BVS("key_remainder",3,explicit_name=True).zero_extend(61)
             if residue is None else claripy.BVV(residue,64))
        size=(block<<3)+64+rem
        crossing=distance!=0
        raw_pos=claripy.BVS("stripe_pos",64,explicit_name=True)
        pos=block-distance if crossing else claripy.If(raw_pos.ULT(block-4),raw_pos,claripy.BVV(0,64))
    key=claripy.BVV(0,64)
    if external:
        raw_key=claripy.BVS("caller_secret",64,explicit_name=True)
        key=claripy.If(claripy.And(raw_key!=0,raw_key.ULE(~size)),raw_key,claripy.BVV(0x60008003,64))
    if distance is not None:
        windows=[(key+size-88,claripy.BVS("key_end",88*8,explicit_name=True),key,size),
                 (key+pos*8,claripy.BVS("key_stripes",88*8,explicit_name=True),key,size)]
    fields=claripy.BVS("initial",576*8,explicit_name=True).chop(8)
    for offset,v in ((512,used[31:0]),(520,pos),(536,block),(544,size-64),(568,key)):
        fields[offset:offset+v.size()//8]=v.reversed.chop(8)
    state=claripy.Concat(*fields)
    full,final=(claripy.BVS(name,2048,explicit_name=True) for name in ("filled","final"))
    old=state.get_bytes(256,256)
    copies=[] if empty else [(buf_ptr+used,source_ptr,space,old,full)]
    before_tail=old if empty else full
    tail_src=source_ptr+space
    next_pos=pos if empty else pos+4-block if crossing else pos+4
    direct_inputs=[]
    if direct:
        segment=DirectInput(tail_src,remaining,size,key if external else state_ptr+64,next_pos,state_ptr)
        tail_src=segment.cursor
        next_pos=segment.result_pos
        before_tail=claripy.Concat(before_tail.get_bytes(0,192),segment.buffer_tail)
        windows.append((tail_src-64,segment.buffer_tail,source_ptr,length))
        direct_inputs=[segment.result,segment.result_pos]
    copies.append((buf_ptr,tail_src,tail,before_tail,final))
    if external:
        windows.append((key,claripy.BVS("key_head",secret_size*8,explicit_name=True),key,size))
    def apply_copy(s,dst,src,size):
        index=s.globals.get("copy_index",0)
        assert index<2
        dest,source,count,old,new=copies[index]
        equal(s,dst==dest,src==source,size==count,s.memory.load(BUF,256)==old)
        s.globals["copy_index"]=index+1
        s.memory.store(BUF,new,size=256)

    class BoundCopy(BufferCopy):
        def run(self,dst,src,size):
            apply_copy(self.state,dst,src,size)
            self.clobber_volatile_registers()
            return dst

    def inline(s,first):
        equal(s,s.regs.d==1,s.regs.r8==buf_ptr,s.regs.rbx==state_ptr)
        if first:
            equal(s,s.regs.rdx==used,s.regs.rax==space,s.regs.r9==space,s.regs.r11==s.regs.rsi)
            apply_copy(s,s.regs.r8+s.regs.rdx,s.regs.rsi,s.regs.rax)
            s.regs.r12=buf_ptr
            s.regs.rdx=claripy.BVS("inline_rdx",64)
        else:
            apply_copy(s,s.regs.r8,s.regs.r11,s.regs.rdx)
        for reg in inline_copy3.CLOBBERS:
            setattr(s.regs,reg,claripy.BVS("inline_"+reg,64))
        s.regs.cc_op=0
        s.regs.cc_dep1=claripy.BVS("inline_flags",64)

    results=[]
    key_bytes=[]
    before_scramble=[]
    lanes=[claripy.BVS(f"pre_mix_{i}",64,explicit_name=True) for i in range(8)]
    for side,image in enumerate(images):
        project,hook=load(image,BoundCopy)
        if local_default:
            assert not external and distance is None
            address, contents = default_secret(project, bool(side))
            key_bytes.append(contents)
            state = claripy.Concat(*fields[:568], claripy.BVV(address,64).reversed)
        base=project.loader.main_object.mapped_base
        allowed=[]
        if side==0:
            for first,(start,end) in ((True,inline_copy3.PREFIX),(False,inline_copy3.SUFFIX)):
                project.hook(base+start,lambda s,first=first:inline(s,first),length=end-start)
                allowed.append(base+start)
        if direct:
            allowed.append(segment.install(project,side==1,address if local_default else None))
        incoming=[]
        def capture(s):
            if incoming:
                return
            if side==0:
                address=s.solver.eval_one(s.regs.rax)
                equal(s,s.regs.rdx==address,s.regs.rsi==address+64)
                for i,lane in enumerate(lanes):
                    incoming.append(s.memory.load(address+i*8,8,endness="Iend_LE"))
                    s.memory.store(address+i*8,lane,size=8,endness="Iend_LE")
            else:
                for i in range(4):
                    pair=getattr(s.regs,f"xmm{i}")
                    incoming.extend((pair[63:0],pair[127:64]))
                    setattr(s.regs,f"xmm{i}",claripy.Concat(lanes[2*i+1],lanes[2*i]))
        stops={base+off:capture for off in ((0x2dfa,) if side==0 else (0x15330,))} if crossing and not empty else {}
        out=paths(image,f"XXH3_{bits}bits_update",[state_ptr,source_ptr,length],signature="int f(void *,void *,unsigned long)",
                  buffer=(STATE,state),read_buffer=(STATE,state),read_base=state_ptr,write_base=state_ptr,write=True,include_write_return=True,width=32,project=project,permitted_hook=hook,
                  permitted_hooks=allowed,inputs=[*direct_inputs,state_ptr,key,state,source_ptr,length,full,final,*lanes,*(w[1] for w in windows)],
                  max_steps=600,stack_canary=True,checkpoints=stops,symbolic_read_windows=windows,
                  resolve_unique_addresses=bool(windows),relative_window_bounds=True)
        assert len(out)==1 and not sat(claripy.Not(out[0][0]))
        assert len(incoming)==(8 if crossing and not empty else 0)
        before_scramble.append(incoming)
        result=out[0][1]
        assert not sat(claripy.Or(result.get_bytes(0,4)!=0,result.get_bytes(260,256)!=final,
                                  result.get_bytes(516,4).reversed!=tail[31:0],
                                  result.get_bytes(68,192)!=state.get_bytes(64,192),
                                  result.get_bytes(520,4)!=state.get_bytes(516,4),
                                  result.get_bytes(540,40)!=state.get_bytes(536,40),
                                  result.get_bytes(524,8).reversed!=next_pos,
                                  result.get_bytes(532,8).reversed!=state.get_bytes(528,8).reversed+length))
        if local_default:
            # The final field was checked against this ELF's exact initial pointer above.
            result = claripy.Concat(result.get_bytes(0,572), claripy.BVV(0,64))
        results.append(result)
    if local_default:
        assert key_bytes[0] == key_bytes[1]
    if direct:
        segment.compare_incoming()
    for a,b in zip(*before_scramble):
        assert not sat(normalize(claripy.simplify(a))!=normalize(claripy.simplify(b)))
    for off in range(0,580,8):
        a,b=[normalize(claripy.simplify(v.get_bytes(off,min(8,580-off)))) for v in results]
        assert not sat(a!=b),off
    assert sat(results[0]!=(results[1]^1))
    if distance is not None:
        return dict(bits=bits,external=True,scrambleOnStripe=distance or None,secretLengthMod8=residue)
    return dict(bits=bits,external=external,stripePosition=position,scramble=crossing)


def run_case(task):
    return transition(*task)


if __name__=="__main__":
    cli=argparse.ArgumentParser()
    for key in ("original","candidate","report"):
        cli.add_argument(key,type=Path)
    cli.add_argument("--jobs",type=int,default=1)
    cli.add_argument("--checkpoint-dir", type=Path, help="trusted local cache for completed proof cases")
    args=cli.parse_args()
    if args.jobs<1:
        cli.error("jobs must be positive")
    images=(args.original,args.candidate)
    for image,side in zip(images,("c","rust")):
        assert hashlib.sha256(image.read_bytes()).hexdigest()==DIGEST[side]
    workers=min(257,args.jobs)
    tasks=[(images,b,p,e) for e in (False,True) for p in range(9 if e else 16) for b in (64,128)]
    variable_tasks=[(images,b,None,True,d,r) for d in range(5)
                    for r in (range(8) if d>1 else (None,)) for b in (64,128)]
    with ProcessPoolExecutor(workers) as pool:
        dispatch=resumable(run_case,args.checkpoint_dir,DIGEST)
        cases=list(pool.map(dispatch,tasks))
        variable=list(pool.map(dispatch,variable_tasks))
        lengths=sorted(n for batch in pool.map(check_lengths,[(images[0],range(i,257,workers)) for i in range(workers)]) for n in batch)
        assert lengths==list(range(257))
    args.report.write_text(json.dumps(dict(sha256=DIGEST,inlineCopyLengths=lengths,cases=cases,variableExternalSecret=variable,
        domain="Any valid 64-byte aligned caller state, any disjoint nonnull readable input with a nonwrapping end address. Any occupied byte count u in 1..256 and update length 256-u+t for any t in 1..256. Every stripe position, arbitrary state and bytes. 192-byte inline secret or external secret of any valid size 136..PTRDIFF_MAX at any valid disjoint nonwrapping address.",
        observation="Equal success code and all 576 state bytes. C inline copies independently verified; Rust memcpy assumes standard disjoint semantics."),indent=2)+"\n")
