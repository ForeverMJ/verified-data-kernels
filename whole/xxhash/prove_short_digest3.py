"""Check short XXH3 digests in both ELFs for every byte value at each length."""
import argparse
import hashlib
import json
from pathlib import Path
import sys

import claripy
from capstone.x86 import X86_OP_REG

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from prove_scalars import paths,sat
from prove_reset3 import provider,STATE
from bitvectors import normalize

SECRET=0x60008003


def check(providers,images,bits,n,seeded):
    fields=claripy.BVS("initial_state",576*8,explicit_name=True).chop(8)
    secret=claripy.BVS("external_secret",136*8,explicit_name=True)
    for offset,width,value in ((512,4,n),(516,4,int(seeded)),(528,8,n),(536,8,9),
                               (544,8,72),(568,8,SECRET)):
        fields[offset:offset+width]=[claripy.BVV(b,8) for b in value.to_bytes(width,"little")]
    if not seeded:
        fields[552:560]=[claripy.BVV(0,8)]*8
    state=claripy.Concat(*fields)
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
                index=len(trace)
                if traces:
                    # Independent multiplies may be scheduled in either order.
                    for i,(w,c,d) in enumerate(traces[0]):
                        if i in matched or w!=width:
                            continue
                        different=claripy.And(claripy.Or(a!=c,b!=d),claripy.Or(a!=d,b!=c))
                        if not sat(different):
                            index=i
                            matched.add(i)
                            break
                    else:
                        raise ValueError(("unmatched multiply",bits,n,seeded,pc))
                trace.append((width,a,b))
                s.globals["digest_product"]=(end,dst,index,width)
        for pc in sites.keys() | {end for end,_,_,_ in sites.values()}:
            checkpoints[pc]=lambda s,pc=pc:checkpoint(s,pc)
        replacements=[claripy.BVS(f"product_{i}_{w}",w,explicit_name=True)
                      for i in range(12) for w in (64,128)]
        out=paths(image,f"XXH3_{bits}bits_digest",[STATE],signature="unsigned long f(void *)",
                  read_buffer=(STATE,state),extra_read_buffers=[(SECRET,secret)],inputs=[state,secret,*replacements],
                  width=bits,project=project,stack_canary=True,max_steps=400,checkpoints=checkpoints)
        assert len(out)==1 and not sat(claripy.Not(out[0][0]))
        returns.append(out[0][1])
        traces.append(trace)
    assert len(traces[0])==len(traces[1])
    a,b=[normalize(claripy.simplify(x)) for x in returns]
    assert not sat(a!=b) and sat(a!=(b^1))
    return dict(length=n,mode="seeded" if seeded else "external secret",returnBits=bits,pairedProducts=len(traces[0]))


def projects(images):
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
                 and ("XXH3" in s.name or "short64" in s.name or "short128" in s.name)}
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


if __name__=="__main__":
    cli=argparse.ArgumentParser()
    for name in ("original","candidate","report"):
        cli.add_argument(name,type=Path)
    args=cli.parse_args()
    images=(args.original,args.candidate)
    projs=projects(images)
    cases=[check(projs,images,bits,n,seeded) for bits in (64,128) for n in range(17) for seeded in (False,True)]
    args.report.write_text(json.dumps(dict(originalSha256=hashlib.sha256(images[0].read_bytes()).hexdigest(),
        candidateSha256=hashlib.sha256(images[1].read_bytes()).hexdigest(),cases=cases,
        domain="Fixed aligned state address, unaligned 136-byte caller secret. All message bytes and secret bytes; every 64-bit seed in useSeed mode. State is read-only. Internal calls resolve locally.",
        observation="Complete 64-bit return or both words of the 128-bit return."),indent=2)+"\n")
