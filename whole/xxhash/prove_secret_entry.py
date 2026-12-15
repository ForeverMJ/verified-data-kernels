"""Connect the public generator to the checked fill, hash, mix and tail boundaries."""
import argparse
import hashlib
import json
from pathlib import Path

import angr
import claripy

from prove_reset3 import default_secret
from prove_short_digest3 import paths, sat
from prove_transition3 import equal
from prove_update import Copy
from prove_update_loop import DIGEST, release_hashes

RETURN=0x70001000


def bind(project,name):
    module=project.loader.main_object
    symbol=module.get_symbol(name)
    assert symbol.is_function and not symbol.is_import
    for rel in module.relocs:
        if rel.symbol and rel.symbol.name==name:
            project.loader.memory.pack_word(rel.rebased_addr,symbol.rebased_addr)
    return symbol.rebased_addr


def verify(image,rust,empty,repaired=False):
    project=angr.Project(str(image),auto_load_libs=False,use_sim_procedures=False)
    module=project.loader.main_object
    base=module.mapped_base
    own,contents=default_secret(project,rust)
    dst,n,ptr,k=[claripy.BVS(name,64) for name in ("destination","size","seed","seed_length")]
    q,r=[claripy.BVS(name,63).zero_extend(1) for name in ("quotient","remainder")]
    count=q+claripy.If(r==0,claripy.BVV(0,64),claripy.BVV(1,64))
    # Overapproximate Euclidean DIV outputs. Downstream control only uses q and r!=0.
    # The fill proof establishes these bounds for the true quotient and count.
    domain=claripy.And(n.UGE(136),n.ULE((1<<63)-1),dst!=0,dst.ULE(~n))
    if not empty:
        domain=claripy.And(domain,k!=0,k.ULE((1<<63)-1),ptr!=0,ptr.ULE(~k))
    key=own if empty else ptr
    length=claripy.BVV(192,64) if empty else k
    if rust and not repaired:
        domain=claripy.And(domain,count.UGE(1),count.ULE((1<<63)-1),r.ULT(length))
    words=[claripy.BVS(name,64) for name in ("hash_low","hash_high")]
    permitted=set()
    # Bind local public calls, including the C canonical converter.
    hname="XXH3_128bits_withSeed" if rust else "XXH128"
    hash_entry=bind(project,hname)
    if not rust:
        bind(project,"XXH128_canonicalFromHash")
    class Hash(Copy):
        def run(self,source,size,seed):
            equal(self.state,source==key,size==length,seed==0)
            self.state.globals["hashes"]=1+self.state.globals.get("hashes",0)
            self.clobber_volatile_registers()
            self.state.regs.rdx=words[1]
            return words[0]
    project.hook(hash_entry,Hash(),replace=True)
    permitted.add(hash_entry)
    if rust and not repaired:
        for off,reg,width in ((0x15b53,"r14",3),(0x15b5d,"r14d",3)):
            at=base+off
            ins,=project.arch.capstone.disasm(project.loader.memory.load(at,width),at)
            assert ins.mnemonic=="div" and ins.op_str==reg
            def divide(st,short=reg=="r14d"):
                equal(st,st.regs.rax==n,st.regs.rdx==0,st.regs.r14==length)
                if short:
                    equal(st,n[63:32]==0,length[63:32]==0)
                st.regs.rax,st.regs.rdx=q,r
                st.globals["divisions"]=1+st.globals.get("divisions",0)
            project.hook(at,divide,length=width)
            permitted.add(at)
    start=module.get_symbol("XXH3_generateSecret").rebased_addr
    s=project.factory.call_state(start,dst,n,ptr,0 if empty else k,
            prototype="int f(void *,unsigned long,void *,unsigned long)",ret_addr=RETURN)
    s.add_constraints(domain)
    top=s.solver.eval_one(s.regs.rsp)
    stack=top-(0x48 if repaired else 0x68 if rust else 0x78)
    canary=s.solver.eval_one(s.regs.fs)+0x28
    cookie=claripy.BVS("cookie",64)
    s.memory.store(canary,cookie,endness="Iend_LE")
    relocs={rel.rebased_addr for rel in module.relocs if rel.symbol and rel.symbol.name in (hname,"XXH128_canonicalFromHash")}
    def access(st,op):
        addr=getattr(st.inspect,"mem_"+op+"_address")
        at=addr if isinstance(addr,int) else st.solver.eval_one(addr)
        width=getattr(st.inspect,"mem_"+op+"_length")
        width=width if isinstance(width,int) else st.solver.eval_one(width)
        if stack-128<=at and at+width<=top+8:return
        assert op=="read" and width==8 and (at==canary or at in relocs),(hex(at),op)
    for op in ("read","write"):
        s.inspect.b("mem_"+op,when=angr.BP_BEFORE,action=lambda st,k=op:access(st,k))

    starts=(0x15bc0,0x15c12) if rust else (0x6fe0,)
    end=0x15c54 if rust else 0x7038
    if repaired:
        starts,end=(0x15b50,),0x15b86
    ends=tuple(base+p for p in (*starts,end))
    m=project.factory.simgr(s,save_unconstrained=True)
    seen=set()
    for _ in range(60):
        m.move(from_stash="active",to_stash="done",filter_func=lambda st:st.addr==base+end)
        assert not m.deadended and not m.errored and not m.unconstrained
        if not m.active:break
        for st in m.active:
            off=st.addr-base
            assert (module.contains_addr(st.addr) and not project.is_hooked(st.addr)) or st.addr in permitted
            if off not in starts:continue
            seen.add(off)
            regs=st.regs
            mem=lambda at:st.memory.load(stack+at,8,endness="Iend_LE")
            equal(st,regs.rsp==stack)
            if repaired:
                equal(st,regs.r14==dst,regs.r15==key,regs.rbx==n,regs.r12==length,regs.rbp==0)
                regs.rbp=n
                regs.r13=claripy.BVS("final_copy_size",64)
                regs.ip=base+0x15b75
            elif rust:
                equal(st,mem(0)==key,mem(16)==n,mem(24)==dst,mem(32)==count,regs.r14==length)
                if off==0x15bc0:
                    equal(st,count.UGE(2),regs.rbx==(count&~1),regs.rbp==0,regs.r12==key,regs.r15==n,
                          mem(8)==dst+length,mem(40)==2*length,mem(48)==-length)
                else:
                    equal(st,count==1,regs.r13==0)
                assert st.globals["divisions"]==1
                regs.rbx,regs.r12,regs.r15=key,n,dst
                regs.ip=base+0x15c43
            else:
                equal(st,regs.rbp==0,regs.r12==n,regs.r13==dst,regs.r14==key,regs.r15==length,
                      mem(56)==cookie)
                regs.rbp=n
                regs.ip=base+0x7005
            # Only the proven fill frame is available after the loop.
            for reg in ("rax","rcx","rdx","rsi","rdi","r8","r9","r10","r11"):
                setattr(regs,reg,claripy.BVS("after_fill_"+reg,64))
            st.globals["fills"]=1+st.globals.get("fills",0)
        m.step(extra_stop_points=set(ends))
    else:raise RuntimeError("unexplored public prefix")
    assert seen==set(starts)
    done=m.stashes["done"]
    assert not sat(claripy.Or(*(claripy.And(*st.solver.constraints) for st in done))!=domain)
    for st in done:
        regs=st.regs
        assert st.globals["fills"]==st.globals["hashes"]==1
        equal(st,regs.rsp==stack)
        if repaired:
            equal(st,regs.rax==words[0],regs.rdx==words[1],regs.rbx==n,regs.r14==dst,regs.r13==0)
        elif rust:
            equal(st,regs.rax==words[0],regs.rdx==words[1],regs.r12==n,regs.r15==dst,regs.r13==0,
                  st.memory.load(stack+16,8,endness="Iend_LE")==n)
        else:
            equal(st,regs.r14==stack+32,regs.r13==dst,regs.r12==n,regs.rbx==0,regs.rbp==dst,
                  st.memory.load(stack+24,8,endness="Iend_LE")==claripy.LShR(n,4),
                  st.memory.load(stack+32,16)==claripy.Concat(words[1],words[0]),
                  st.memory.load(stack+56,8,endness="Iend_LE")==cookie)
    # For an empty caller seed, independently execute the full hash of the actual default key.
    default_hash=None
    if empty:
        fresh=angr.Project(str(image),auto_load_libs=False,use_sim_procedures=False)
        bind(fresh,"XXH3_128bits_withSeed")
        results=paths(image,hname,[own,192,0],signature="unsigned long f(void *,unsigned long,unsigned long)",
                      width=128,project=fresh,stack_canary=True,max_steps=300,inputs=[])
        result,=results
        assert not sat(~result[0]) and result[1].concrete
        default_hash=hex(result[1].concrete_value)
    return dict(publicPaths=len(done),dispatch=[hex(pc) for pc in sorted(seen)],initialHash=hname,
                defaultKeySha256=hashlib.sha256(contents).hexdigest(),defaultHash=default_hash)


if __name__=="__main__":
    cli=argparse.ArgumentParser()
    for name in ("original","candidate","report"):
        cli.add_argument(name,type=Path)
    cli.add_argument("--fill",type=Path,help="repaired binary copy-loop certificate")
    args=cli.parse_args()
    hashes=release_hashes(args.original,args.candidate)
    repaired=hashes!=DIGEST
    cases={}
    for side,image in (("c",args.original),("rust",args.candidate)):
        cases[side]={mode:verify(image,side=="rust",mode=="empty",repaired and side=="rust") for mode in ("empty","nonempty")}
    for field in ("defaultKeySha256","defaultHash"):
        assert cases["c"]["empty"][field]==cases["rust"]["empty"][field]
    if repaired:
        fill=json.loads(args.fill.read_text())
        assert fill["sha256"]==hashes and fill["integerLemmas"]==3
        for side,kind,start,end in (("c","c",0x6fe0,0x7005),("rust","repaired",0x15b50,0x15b75)):
            assert fill["cases"][kind]==dict(entry=hex(start),exit=hex(end),copyCalls=1,paths=2)
            assert all(case["dispatch"]==[hex(start)] for case in cases[side].values())
        args.report.write_text(json.dumps(dict(sha256=hashes,cases=cases,
            fillSha256=hashlib.sha256(args.fill.read_bytes()).hexdigest(),
            result="Each successful public entry selects the same effective seed, starts the verified "
                   "copy loop at offset zero and calls the seed hash exactly once after the loop, "
                   "with the effective seed pointer, its length, and seed parameter zero. The actual "
                   "empty-seed hash of the embedded default key agrees. For a nonempty seed the hash "
                   "result is symbolic. Final mixing and output equivalence are separate obligations."),
            indent=2)+"\n")
        raise SystemExit(0)
    args.report.write_text(json.dumps(dict(sha256=DIGEST,cases=cases,
        prerequisites=["release-secret-fill.json","release-secret-mix.json","release-secret-tail.json",
                       "release-secret-seed.json","release-long-seed-hash.json"],
        result="For any valid output size 136..PTRDIFF_MAX the generators agree for an empty seed "
               "and all nonempty seeds through PTRDIFF_MAX at valid arbitrary nonwrapping addresses. The short and long proofs establish equal initial "
               "XXH128 seed hashes. Uses ordinary disjoint memcpy and local ELF binding."),indent=2)+"\n")
