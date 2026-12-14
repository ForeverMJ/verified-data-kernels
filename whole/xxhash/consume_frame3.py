"""Verify the Rust consume helper's entry and return around its batch controller."""
import claripy
import angr

from prove_crossing3 import sat


def verify(project):
    base=project.loader.main_object.mapped_base
    entry,controller,commit=0x152e0,0x1540d,0x15565
    sentinel=0x70001110
    state=project.factory.blank_state(addr=base+entry)
    sp,acc,slot,src,key,size,pos,count=[claripy.BVS(name,64) for name in
                                       ("sp","acc","slot","src","key","size","pos","count")]
    block=claripy.LShR(size-64,3)
    domain=claripy.And(size.UGE(136),size.ULE((1<<63)-1),pos.ULT(block),count.UGT(0),
                       count.ULE(((1<<63)-1)//64),(sp&15)==8,(acc&15)==0)
    state.add_constraints(domain)
    stack_map,acc_map,pos_map=0x60010000,0x60020000,0x60030000
    lanes=claripy.BVS("lanes",512)
    state.memory.store(stack_map,claripy.BVV(sentinel,64),endness="Iend_LE")
    state.memory.store(stack_map+8,size,endness="Iend_LE")
    state.memory.store(pos_map,pos,endness="Iend_LE")
    state.memory.store(acc_map,lanes)
    r=state.regs
    r.rsp,r.rdi,r.rsi,r.rdx,r.rcx,r.r8,r.r9=sp,acc,slot,block,src,count*64,key
    saved={reg:getattr(r,reg) for reg in ("rbx","rbp","r12","r13","r14","r15")}
    def access(s,kind):
        addr=getattr(s.inspect,"mem_"+kind+"_address")
        n=getattr(s.inspect,"mem_"+kind+"_length")
        n=n if isinstance(n,int) else s.solver.eval_one(n)
        for origin,mapped,width in ((sp-88,stack_map-88,104),(acc,acc_map,64),(slot,pos_map,8)):
            off=claripy.simplify(addr-origin)
            if off.concrete and off.concrete_value+n<=width:
                target=mapped+off.concrete_value
                if kind=="write":
                    assert stack_map-88<=target<stack_map and target+n<=stack_map or target==pos_map and n==8
                setattr(s.inspect,"mem_"+kind+"_address",target)
                return
        assert kind=="read" and addr.concrete and addr.concrete_value==base+0x5850 and n==16
    for kind in ("read","write"):
        state.inspect.b("mem_"+kind,when=angr.BP_BEFORE,action=lambda s,k=kind:access(s,k))
    def reach(st,target):
        m=project.factory.simgr(st,save_unconstrained=True)
        for _ in range(10):
            m.move(from_stash="active",to_stash="done",filter_func=lambda s:s.addr==target)
            assert not m.errored and not m.deadended and not m.unconstrained
            if not m.active:
                break
            m.step(extra_stop_points={target})
        else:
            raise ValueError("helper did not reach target")
        out,=m.stashes["done"]
        assert not sat(claripy.And(*out.solver.constraints)!=domain)
        return out
    state=reach(state,base+controller)
    r=state.regs
    conditions=[r.rsp==sp-88,r.rdi==acc,r.rsi==slot,r.rdx==block,r.rcx==src,r.r9==key,
                r.rax==size,r.r8==count*64,r.r12==pos,r.rbp==saved["rbp"],
                r.xmm4==0x9e3779b1000000009e3779b1]
    conditions.extend(getattr(r,f"xmm{i}")==lanes.get_bytes(16*i,16).reversed for i in range(4))
    assert not state.solver.satisfiable(extra_constraints=[claripy.Not(claripy.And(*conditions))])
    final_pos=claripy.BVS("final_position",64)
    r.r15=final_pos
    for name in ("rbx","r12","r13","r14"):
        setattr(r,name,claripy.BVS("after_batch_"+name,64))
    r.ip=base+commit
    out=reach(state,sentinel)
    conditions=[out.regs.rsp==sp+8,out.memory.load(pos_map,8,endness="Iend_LE",inspect=False)==final_pos]
    conditions.extend(getattr(out.regs,reg)==v for reg,v in saved.items())
    assert not out.solver.satisfiable(extra_constraints=[claripy.Not(claripy.And(*conditions))])
    return dict(entry=hex(entry),controller=hex(controller),commit=hex(commit),
                restored=list(saved),finalPositionStored=True)
