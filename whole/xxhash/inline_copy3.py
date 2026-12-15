"""Check both pinned C inline copy regions for every buffer fill length."""
from prove_crossing3 import STATE,SOURCE
from prove_scalars import sat
import angr
import claripy
BUF=STATE+256
PREFIX=(0x2b30,0x2b66)
SUFFIX=(0x2a6c,0x2aae)
CLOBBERS=("rax","rcx","rdi","rsi")


def check(p,length,first):
    module=p.loader.main_object
    start,end=PREFIX if first else SUFFIX
    end+=module.mapped_base
    s=p.factory.blank_state(addr=module.mapped_base+start)
    old=claripy.BVS("buffer",2048)
    data=claripy.BVS("source",2048)
    src=claripy.BVS("source_address",64)
    offset=256-length if first else 0
    s.regs.d=1
    state_address=claripy.Concat(claripy.BVS("aligned_state_address",58),claripy.BVV(0,6))
    buffer_address=state_address+256
    s.regs.r8=buffer_address
    s.regs.rbx=state_address
    s.regs.r11=src
    if first:
        s.regs.rdx=offset
        s.regs.rax=length
        s.regs.r9=length
        s.regs.rsi=src
    else:
        s.regs.rdx=length
    preserved=["rbx","rbp","rsp","r8","r9","r10","r11","r13","r14","r15","d","ac","id"]
    preserved+=["r12"] if first is False else []
    preserved+=["rdx"] if not first else []
    preserved.extend(f"ymm{i}" for i in range(16))
    before={reg:getattr(s.regs,reg) for reg in preserved}
    s.memory.store(BUF,old)
    s.memory.store(SOURCE,data)
    def memory(st,kind):
        addr=getattr(st.inspect,"mem_"+kind+"_address")
        n=getattr(st.inspect,"mem_"+kind+"_length")
        n=n if isinstance(n,int) else st.solver.eval_one(n)
        if not st.solver.satisfiable():
            setattr(st.inspect,"mem_"+kind+"_address",SOURCE if kind=="read" else BUF)
            return
        if kind=="read":
            at=st.solver.eval_one(addr-src)
            assert at+n<=length
            st.inspect.mem_read_address=SOURCE+at
        else:
            at=st.solver.eval_one(addr-buffer_address)
            assert offset<=at and at+n<=offset+length
            st.inspect.mem_write_address=BUF+at
    for kind in ("read","write"):
        s.inspect.b("mem_"+kind,when=angr.BP_BEFORE,action=lambda st,k=kind:memory(st,k))
    m=p.factory.simgr(s,save_unconstrained=True)
    for i in range(80):
        m.move(from_stash="active",to_stash="done",filter_func=lambda st:st.addr==end)
        if m.errored: raise m.errored[0].error
        assert not m.errored and not m.unconstrained and not m.deadended
        if not m.active: break
        assert all(module.contains_addr(st.addr) and not p.is_hooked(st.addr) for st in m.active)
        m.step(extra_stop_points={end})
    else: raise ValueError(length)
    out,=m.stashes["done"]
    assert not sat(claripy.Not(claripy.And(*out.solver.constraints)))
    blob=out.memory.load(BUF,256,inspect=False)
    parts=[]
    if offset: parts.append(old.get_bytes(0,offset))
    if length: parts.append(data.get_bytes(0,length))
    if offset+length<256: parts.append(old.get_bytes(offset+length,256-length-offset))
    expected=claripy.Concat(*parts)
    assert not sat(blob!=expected) and sat(blob!=(expected^1))
    if first: assert not sat(out.regs.r12!=buffer_address)
    for reg,value in before.items():
        assert not sat(getattr(out.regs,reg)!=value),(reg,length,first)


def check_lengths(task):
    image,lengths=task
    project=angr.Project(str(image),auto_load_libs=False,use_sim_procedures=False)
    for length in lengths:
        for first in (False,True):
            check(project,length,first)
    return list(lengths)


if __name__ == "__main__":
    import argparse
    from concurrent.futures import ProcessPoolExecutor
    import hashlib
    import json
    from pathlib import Path
    from prove_update_loop import DIGEST

    parser = argparse.ArgumentParser()
    parser.add_argument("original", type=Path)
    parser.add_argument("report", type=Path)
    parser.add_argument("--jobs", type=int, default=1)
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("jobs must be positive")
    digest = hashlib.sha256(args.original.read_bytes()).hexdigest()
    assert digest == DIGEST["c"]
    workers = min(257, args.jobs)
    tasks = [(args.original, range(i,257,workers)) for i in range(workers)]
    with ProcessPoolExecutor(workers) as pool:
        lengths = sorted(n for part in pool.map(check_lengths,tasks) for n in part)
    assert lengths == list(range(257))
    args.report.write_text(json.dumps(dict(originalSha256=digest, lengths=lengths,
        regions={"prefix":PREFIX,"suffix":SUFFIX}, checkedCases=2*len(lengths),
        domain="Any valid 64-byte aligned state and valid disjoint readable source. "
               "Each copy length from zero to 256, arbitrary source and initial buffer bytes.",
        observation="Exact final buffer bytes, confined reads and writes, "
                    "and preservation of the registers required by the public update proof."),
        indent=2)+"\n")
