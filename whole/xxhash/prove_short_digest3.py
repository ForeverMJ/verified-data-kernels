"""Check short XXH3 digests in both ELFs for every byte value at each length."""
import argparse
from concurrent.futures import ProcessPoolExecutor
import hashlib
import json
from pathlib import Path
import sys

import claripy
from capstone.x86 import X86_OP_REG

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from prove_scalars import paths,sat
from prove_reset3 import default_secret, provider, STATE
from bitvectors import normalize

SECRET=0x60008003


def caller_address(name, size, alignment, fallback):
    raw=claripy.BVS(name,64,explicit_name=True)
    extent=claripy.BVV(size,64) if isinstance(size,int) else size
    valid=claripy.And(raw!=0,(raw&(alignment-1))==0,raw.ULE(~extent))
    return claripy.If(valid,raw,claripy.BVV(fallback,64))


def check(providers,images,bits,n,seeded,inline_secret=False,local_default=False):
    fields=claripy.BVS("initial_state",576*8,explicit_name=True).chop(8)
    secret=claripy.BVS("external_secret",136*8,explicit_name=True)
    # The total length can wrap after many updates. Leave bufferedSize symbolic.
    for offset,width,value in ((516,4,int(seeded)),(528,8,n),(568,8,SECRET)):
        fields[offset:offset+width]=[claripy.BVV(b,8) for b in value.to_bytes(width,"little")]
    if inline_secret:
        assert seeded
        fields[568:576]=[claripy.BVV(0,8)]*8
    # A valid caller-owned Rust slice is at most PTRDIFF_MAX bytes.
    raw=claripy.BVS("secret_size",63,explicit_name=True).zero_extend(1)
    size=claripy.If(raw.ULT(136),claripy.BVV(136,64),raw)
    limit=claripy.BVV(128,64) if inline_secret or local_default else size-64
    fields[536:544]=claripy.LShR(limit,3).reversed.chop(8)
    fields[544:552]=limit.reversed.chop(8)
    if not seeded:
        fields[552:560]=[claripy.BVV(0,8)]*8
    state_ptr=caller_address("state_address",576,64,STATE)
    windows=[]
    if not inline_secret and not local_default:
        key=caller_address("key_address",size,1,SECRET)
        fields[568:576]=key.reversed.chop(8)
        windows=[(key,secret,key,size)]
    state=claripy.Concat(*fields)
    products=compare_digest(providers,images,bits,state,[],local_default=local_default,
                            extra_inputs=[secret],read_windows=windows,state_address=state_ptr)
    return dict(length=n,mode="default" if local_default else "inline seeded" if inline_secret else "seeded" if seeded else "external secret",returnBits=bits,pairedProducts=products)


def compare_digest(providers,images,bits,state,regions,allowed_hooks=None,extra_stops=None,extra_inputs=(),read_windows=(),local_default=False,state_address=None,precondition=claripy.BoolV(True)):
    call=(f"XXH3_{bits}bits_digest",[STATE if state_address is None else state_address],"unsigned long f(void *)")
    local_buffers = {}
    if local_default:
        keys = [default_secret(project, bool(side)) for side, (project, _) in enumerate(providers)]
        assert keys[0][1] == keys[1][1]
        for image, (address, _) in zip(images, keys):
            local_state = claripy.Concat(state.get_bytes(0,568), claripy.BVV(address,64).reversed)
            local_buffers[image] = STATE, local_state
    inputs=[state,*extra_inputs] if state_address is None else [state,state_address,*extra_inputs]
    return compare_products(providers,images,bits,call,(STATE,state),regions,inputs,
                            allowed_hooks,extra_stops,read_windows,local_buffers,read_base=state_address,precondition=precondition)


def compare_products(providers,images,bits,call,buffer,regions,inputs,allowed_hooks=None,extra_stops=None,read_windows=(),local_buffers=None,read_base=None,precondition=claripy.BoolV(True)):
    """Match traced multiply operands, then compare the complete return."""
    name,args,signature=call
    returns=[]
    traces=[]
    for image,(project,sites) in zip(images,providers):
        trace=[]
        checkpoints={}
        matched=set()
        # Replace only the result of the instruction just executed. A jump
        # directly to its successor must preserve the original registers.
        def checkpoint(s,pc):
            pending=s.globals.pop("digest_product",None)
            if pending and pending[0]==pc:
                _,dst,index,width=pending
                value=claripy.BVS(f"product_{index}_{width}",width,explicit_name=True)
                if width==128:
                    s.regs.rdx=value[127:64]
                    s.regs.rax=value[63:0]
                else:
                    setattr(s.regs,dst,value)
            if pc in sites:
                end,dst,src,width=sites[pc]
                a,b=getattr(s.regs,dst),getattr(s.regs,src)
                if a.concrete and b.concrete:
                    return
                a,b=(normalize(claripy.simplify(x)) for x in (a,b))
                index=len(trace)
                if traces:
                    # Independent multiplies may be scheduled in either order.
                    candidates=[(i,c,d) for i,(w,c,d) in enumerate(traces[0])
                                if i not in matched and w==width]
                    candidates.sort(key=lambda t: not ((a is t[1] and b is t[2]) or
                                                       (a is t[2] and b is t[1])))
                    for i,c,d in candidates:
                        different=claripy.And(claripy.Or(a!=c,b!=d),claripy.Or(a!=d,b!=c))
                        if not sat(claripy.And(precondition,different)):
                            index=i
                            matched.add(i)
                            break
                    else:
                        raise ValueError(("unmatched multiply",bits,hex(pc)))
                trace.append((width,a,b))
                s.globals["digest_product"]=(end,dst,index,width)
        for pc in sites.keys() | {end for end,_,_,_ in sites.values()}:
            checkpoints[pc]=lambda s,pc=pc:checkpoint(s,pc)
        if extra_stops:
            assert checkpoints.keys().isdisjoint(extra_stops[image])
            checkpoints.update(extra_stops[image])
        replacements=[claripy.BVS(f"product_{i}_{w}",w,explicit_name=True)
                      for i in range(32) for w in (64,128)]
        out=paths(image,name,args,signature=signature,
                  read_buffer=local_buffers[image] if local_buffers else buffer,extra_read_buffers=regions,inputs=[*inputs,*(v for _,v in regions),*replacements],
                  width=bits,project=project,precondition=precondition,stack_canary=True,max_steps=400,checkpoints=checkpoints,
                  resolve_unique_addresses=True,symbolic_read_windows=read_windows,read_base=read_base,relative_window_bounds=read_base is not None,permitted_hooks=allowed_hooks[image] if allowed_hooks else ())
        assert len(out)==1 and not sat(claripy.And(precondition,claripy.Not(out[0][0])))
        returns.append(out[0][1])
        traces.append(trace)
    assert len(traces[0])==len(traces[1])
    a,b=[normalize(claripy.simplify(x)) for x in returns]
    assert not sat(claripy.And(precondition,a!=b)) and sat(claripy.And(precondition,a!=(b^1)))
    return len(traces[0])


def projects(images,extra_symbols=()):
    result=[]
    for i,image in enumerate(images):
        project,_,_=provider(image,i==1)
        module=project.loader.main_object
        for name,reloc in module.imports.items():
            if name.startswith("XXH3_") and ("withSecret" in name or "withSeed" in name):
                sym=module.get_symbol(name)
                assert sym.is_function and not sym.is_import
                project.loader.memory.pack_word(reloc.rebased_addr,sym.rebased_addr)
        sites={}
        # Disassemble only named hash-related function bodies to avoid decoding
        # embedded data as instructions. An unused checkpoint has no effect.
        symbols={(s.rebased_addr,s.size) for s in module.symbols if s.is_function and s.size
                 and ("XXH3" in s.name or "short64" in s.name or "short128" in s.name or "mix16" in s.name or "mix32" in s.name or any(x in s.name for x in extra_symbols))}
        for start,size in sorted(symbols):
            for ins in project.arch.capstone.disasm(project.loader.memory.load(start,size),start):
                if ins.mnemonic=="mul" and len(ins.operands)==1:
                    src=ins.operands[0]
                    if src.type==X86_OP_REG and src.size==8:
                        sites[ins.address]=(ins.address+ins.size,"rax",ins.reg_name(src.reg),128)
                if ins.mnemonic!="imul" or len(ins.operands)!=2:
                    continue
                dest,src=ins.operands
                if dest.type==src.type==X86_OP_REG and dest.size==src.size==8:
                    sites[ins.address]=(ins.address+ins.size,ins.reg_name(dest.reg),ins.reg_name(src.reg),64)
        result.append((project,sites))
    return result


def verify_lengths(task):
    images,lengths=task
    projs=projects(images)
    return [check(projs,images,bits,n,seeded) for n in lengths
            for bits in (64,128) for seeded in (False,True)]


if __name__=="__main__":
    cli=argparse.ArgumentParser()
    for name in ("original","candidate","report"):
        cli.add_argument(name,type=Path)
    cli.add_argument("--jobs",type=int,default=1)
    cli.add_argument("--max-length",type=int,default=240)
    args=cli.parse_args()
    if args.jobs<1 or not 0<=args.max_length<=240:
        cli.error("jobs must be positive and max-length must be between 0 and 240")
    images=(args.original,args.candidate)
    workers=min(args.jobs,args.max_length+1)
    tasks=[(images,range(i,args.max_length+1,workers)) for i in range(workers)]
    if workers==1:
        cases=verify_lengths(tasks[0])
    else:
        with ProcessPoolExecutor(workers) as pool:
            cases=sorted((case for batch in pool.map(verify_lengths,tasks) for case in batch),
                         key=lambda case:(case["length"],case["returnBits"],case["mode"]))
    args.report.write_text(json.dumps(dict(originalSha256=hashlib.sha256(images[0].read_bytes()).hexdigest(),
        candidateSha256=hashlib.sha256(images[1].read_bytes()).hexdigest(),cases=cases,
        domain="Any valid 64-byte aligned state address and arbitrary valid disjoint nonwrapping caller secret address. Caller secrets of any size from 136 through PTRDIFF_MAX. Only the first 136 caller-secret bytes are mapped as external input. All bufferedSize values independently of totalLen, all message bytes and secret bytes; every 64-bit seed in useSeed mode. State is read-only. Internal calls resolve locally.",
        observation="Complete 64-bit return or both words of the 128-bit return."),indent=2)+"\n")
