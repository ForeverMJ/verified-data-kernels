"""Check XXH32 short calls and post-merge suffixes through the compiled return."""
import angr
import claripy

from prove_scalars import RETURN, sat


def check_suffix(project, reference, length, short):
    start = project.loader.main_object.get_symbol("XXH32").rebased_addr
    ptr = claripy.BVS("input_address", 64)
    seed = claripy.BVS("seed_or_merged_hash", 32)
    padding = claripy.BVS("seed_padding", 32)
    data = [claripy.BVS(f"tail_byte_{i}", 8) for i in range(length)]
    if short:
        s = project.factory.call_state(start, ptr, length, claripy.Concat(padding,seed),
                                       prototype="unsigned int f(void *, unsigned long, unsigned long)",
                                       ret_addr=RETURN)
        expected = seed + 0x165667b1 + length
    else:
        pc = (project.loader.main_object.get_symbol("XXH32_finalize").rebased_addr if reference
              else start + (0xea if length >= 4 else 0x195))
        s = project.factory.blank_state(addr=pc)
        if reference:
            s.regs.edi, s.regs.rsi, s.regs.rdx = seed, ptr, length
        else:
            s.regs.esi, s.regs.rax, s.regs.rcx = seed, ptr, length
        expected = seed
    stack = s.solver.eval_one(s.regs.rsp)
    # The Rust suffix pops the four registers saved at the entry.
    ret_slot = stack + (32 if not short and not reference else 0)
    s.memory.store(ret_slot, RETURN, size=8, endness="Iend_LE")
    domain = ptr.ULE((1<<64)-1-length)
    if length:
        domain = claripy.And(domain, ptr != 0)
    s.add_constraints(domain)
    backing = 0x60004000
    for i, byte in enumerate(data):
        s.memory.store(backing+i, byte)
    def memory(state, kind):
        address = getattr(state.inspect,"mem_"+kind+"_address")
        size = getattr(state.inspect,"mem_"+kind+"_length")
        if not state.solver.symbolic(address):
            at = state.solver.eval_one(address)
            if stack-32 <= at and at+size <= ret_slot+8:
                assert size == 8
                if kind=="write":
                    assert short and not reference and at+size <= stack
                return
        assert kind=="read"
        offset = state.solver.eval_one(address-ptr)
        assert 0 <= offset and offset+size <= length
        state.inspect.mem_read_address = backing+offset
    for kind in ("read","write"):
        s.inspect.b("mem_"+kind,when=angr.BP_BEFORE,action=lambda st,k=kind: memory(st,k))
    for i in range(0,length-length%4,4):
        word = claripy.Concat(*reversed(data[i:i+4]))
        expected = claripy.RotateLeft(expected + word*0xc2b2ae3d,17)*0x27d4eb2f
    for byte in data[length-length%4:]:
        expected = claripy.RotateLeft(expected + byte.zero_extend(24)*0x165667b1,11)*0x9e3779b1
    expected = (expected ^ expected.LShR(15))*0x85ebca77
    expected = (expected ^ expected.LShR(13))*0xc2b2ae3d
    expected = expected ^ expected.LShR(16)
    manager = project.factory.simgr(s, save_unconstrained=True)
    for _ in range(40):
        manager.move(from_stash="active",to_stash="returned",filter_func=lambda st: st.addr==RETURN)
        assert not manager.deadended and not manager.errored and not manager.unconstrained
        if not manager.active:
            break
        assert all(project.loader.main_object.contains_addr(st.addr) and not project.is_hooked(st.addr)
                   for st in manager.active)
        manager.step()
    else:
        raise AssertionError("suffix did not return")
    returns = manager.stashes["returned"]
    assert returns
    assert not sat(claripy.Or(*(claripy.And(*st.solver.constraints) for st in returns)) != domain)
    for st in returns:
        assert not st.solver.satisfiable(extra_constraints=[st.regs.eax != expected])
        assert st.solver.satisfiable(extra_constraints=[st.regs.eax != (expected ^ 1)])
    return len(returns)
