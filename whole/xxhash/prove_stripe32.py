"""Prove equality of complete one-shot XXH32 return values in two pinned release ELFs."""
import hashlib
import json
from pathlib import Path
import sys

import angr
import claripy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from prove_scalars import sat
from finish32 import check_suffix

original, candidate, report = map(Path, sys.argv[1:])
cursor = claripy.BVS("cursor", 64)
remaining = claripy.BVS("remaining_stripes", 64)
tail = claripy.BVS("tail_bytes", 64)
lanes = [claripy.BVS(f"lane_{i}", 32) for i in range(4)]
words = [claripy.BVS(f"word_{i}", 32) for i in range(4)]
# Require a valid nonwrapping range, including the end pointer.
available = claripy.BVV((1 << 64) - 1, 64) - cursor
domain = claripy.And(cursor != 0, tail.ULE(15), tail.ULE(available),
                     remaining != 0, remaining.ULE((available-tail).LShR(4)))
expected = [claripy.RotateLeft(lane + w * 0x85ebca77, 13) * 0x9e3779b1
            for lane, w in zip(lanes, words)]


def entry(project, start, header, regs, pointer, reference):
    length = claripy.BVS("original_length", 64)
    seed = claripy.BVS("seed", 32)
    padding = claripy.BVS("unused_seed_register_bits", 32)
    admissible = claripy.And(length.ULE(available), claripy.Or(cursor != 0, length == 0))
    state = project.factory.call_state(start, cursor, length, claripy.Concat(padding, seed),
                                       prototype="unsigned int f(void *, unsigned long, unsigned long)")
    state.add_constraints(admissible)
    stack = state.solver.eval_one(state.regs.rsp)
    def check_memory(s, kind):
        addr = getattr(s.inspect, "mem_" + kind + "_address")
        size = getattr(s.inspect, "mem_" + kind + "_length")
        # Only the Rust prologue saves four callee-saved registers.
        assert not reference and kind == "write" and size == 8
        assert s.solver.eval_one(addr) in [stack - 8*i for i in range(1, 5)]
    for kind in ("read", "write"):
        state.inspect.b("mem_" + kind, when=angr.BP_BEFORE,
                        action=lambda s, k=kind: check_memory(s, k))
    short = start + (0xd0 if reference else 0xd2)
    stops = {header, short}
    active = [state]
    reached = {pc: [] for pc in stops}
    for _ in range(12):
        following = []
        for s in active:
            if s.addr in stops:
                reached[s.addr].append(s)
                continue
            assert start <= s.addr < short and not project.is_hooked(s.addr)
            successors = project.factory.successors(s, extra_stop_points=stops)
            assert not successors.unconstrained_successors and successors.flat_successors
            following.extend(successors.flat_successors)
        active = following
        if not active:
            break
    assert not active
    for pc, states in reached.items():
        assert states
        coverage = claripy.Or(*(claripy.And(*s.solver.constraints) for s in states))
        correct = length.UGE(16) if pc == header else length.ULT(16)
        assert not sat(coverage != claripy.And(admissible, correct))
    stripes = length.LShR(4)
    tail_bytes = length & 15
    for s in reached[header]:
        wanted_lanes = [seed + 0x24234428, seed + 0x85ebca77, seed, seed + 0x61c8864f]
        checks = [(getattr(s.regs, r), v) for r, v in zip(regs, wanted_lanes)]
        counter = cursor + (stripes-1)*16 + tail_bytes+1 if reference else -stripes*16
        checks += [(getattr(s.regs, pointer), cursor), (s.regs.r11, counter),
                   (s.regs.rsp, stack if reference else stack-32)]
        live = {"r9":cursor, "r10":length} if reference else {
            "rax":cursor, "rsi":length, "rdi":stripes*16, "rcx":tail_bytes}
        checks.extend((getattr(s.regs, r), v) for r, v in live.items())
        assert not s.solver.satisfiable(extra_constraints=[claripy.Or(*(x != y for x,y in checks))])
        assert not s.solver.satisfiable(extra_constraints=[
            claripy.Not(claripy.And(stripes != 0, tail_bytes.ULE(available),
                                    stripes.ULE((available-tail_bytes).LShR(4))))])
    return dict(shortPaths=len(reached[short]), loopPaths=len(reached[header]),
                partition="0..15 bypass the loop; every longer valid input establishes the stripe invariant")


def merge(project, start, exit_pc, regs, reference):
    # Cut immediately before either backend first consumes the residual bytes.
    # The C compiler jumps to a local helper; the Rust compiler inlines it.
    c_helper = project.loader.main_object.get_symbol("XXH32_finalize")
    stops = {c_helper.rebased_addr} if reference else {start+0xea, start+0x195}
    state = project.factory.blank_state(addr=exit_pc)
    size = remaining*16 + tail
    state.add_constraints(domain)
    for reg, value in zip(regs, lanes):
        setattr(state.regs, reg, value)
    live = ({"r9":cursor, "r10":size, "r11":cursor+size-15} if reference else
            {"rax":cursor, "rsi":size, "rdi":remaining*16, "rcx":tail})
    for reg, value in live.items():
        setattr(state.regs, reg, value)
    def reject_memory(s):
        raise AssertionError("Unexpected memory access in lane merge")
    for kind in ("mem_read", "mem_write"):
        state.inspect.b(kind, when=angr.BP_BEFORE, action=reject_memory)
    active = [state]
    reached = []
    for _ in range(8):
        following = []
        for s in active:
            if s.addr in stops:
                reached.append(s)
            else:
                assert start <= s.addr < start + 0x200
                branch = project.factory.successors(s, extra_stop_points=stops)
                assert not branch.unconstrained_successors and branch.flat_successors
                following.extend(branch.flat_successors)
        active = following
        if not active:
            break
    assert not active and reached
    coverage = claripy.Or(*(claripy.And(*s.solver.constraints) for s in reached))
    assert not sat(coverage != domain)
    mixed = size[31:0] + sum(claripy.RotateLeft(v,n) for v,n in zip(lanes,(1,7,12,18)))
    for s in reached:
        acc, ptr, count = ((s.regs.edi,s.regs.rsi,s.regs.rdx) if reference else
                           (s.regs.esi,s.regs.rax,s.regs.rcx))
        assert not s.solver.satisfiable(extra_constraints=[
            claripy.Or(acc != mixed, ptr != cursor+remaining*16, count != tail, s.regs.rsp != state.regs.rsp)])
        if not reference:
            assert not s.solver.satisfiable(extra_constraints=[
                tail.ULT(4) if s.addr == start+0xea else tail.UGE(4)])
    return dict(paths=len(reached), observation="same length-adjusted accumulator, tail address and count after arbitrary complete stripes")


def verify(binary, digest, offset, exit_offset, regs, pointer, reference):
    # These cut points and register assignments belong to the exact linked ELF.
    assert hashlib.sha256(binary.read_bytes()).hexdigest() == digest
    project = angr.Project(str(binary), auto_load_libs=False, use_sim_procedures=False)
    start = project.loader.main_object.get_symbol("XXH32").rebased_addr
    header = start + offset
    entry_result = entry(project, start, header, regs, pointer, reference)
    state = project.factory.blank_state(addr=header)
    preserved = ("r9","r10") if reference else ("rax","rsi","rdi","rcx")
    for reg in preserved:
        setattr(state.regs, reg, claripy.BVS("preserved_" + reg, 64))
    state.add_constraints(domain)
    for reg, lane in zip(regs, lanes):
        setattr(state.regs, reg, lane)
    setattr(state.regs, pointer, cursor)
    state.regs.r11 = (cursor + (remaining-1)*16 + tail+1) if reference else -remaining*16
    reads = []
    def read(s):
        address = s.inspect.mem_read_address
        size = s.inspect.mem_read_length
        assert size == 4
        displacement = s.solver.eval_one(address - cursor)
        assert displacement in (0, 4, 8, 12)
        reads.append(displacement)
        # Translate the unique abstract word address into backing memory. This
        # avoids concretizing the arbitrary cursor or selecting one alignment.
        s.inspect.mem_read_address = 0x60004000 + displacement
    for i, word in enumerate(words):
        state.memory.store(0x60004000 + 4*i, word, endness="Iend_LE")
    state.inspect.b("mem_read", when=angr.BP_BEFORE, action=read)
    def reject_write(s):
        raise AssertionError("unexpected store inside stripe loop")
    state.inspect.b("mem_write", when=angr.BP_BEFORE, action=reject_write)
    successors = project.factory.successors(state)
    assert sorted(reads) == [0, 4, 8, 12]
    assert not successors.unconstrained_successors
    branches = {s.addr: s for s in successors.flat_successors}
    assert len(successors.flat_successors) == 2 and set(branches) == {header, start+exit_offset}
    for pc, s in branches.items():
        guard = remaining.UGT(1) if pc == header else remaining == 1
        condition = claripy.And(*s.solver.constraints)
        assert not sat(condition != claripy.And(domain, guard))
        assert not s.solver.satisfiable(extra_constraints=[getattr(s.regs, pointer) != cursor+16])
        counter = state.regs.r11 if reference else -(remaining-1)*16
        assert not s.solver.satisfiable(extra_constraints=[s.regs.r11 != counter])
        assert not s.solver.satisfiable(extra_constraints=[s.regs.rsp != state.regs.rsp])
        for reg in preserved:
            assert not s.solver.satisfiable(extra_constraints=[getattr(s.regs, reg) != getattr(state.regs, reg)])
        for reg, wanted in zip(regs, expected):
            value = getattr(s.regs, reg)
            assert not s.solver.satisfiable(extra_constraints=[value != wanted])
            assert s.solver.satisfiable(extra_constraints=[value != (wanted ^ 1)])
    return dict(sha256=digest, loopOffset=offset, exitOffset=exit_offset,
                readOffsets=reads, successorCount=len(branches), entry=entry_result,
                merge=merge(project,start,start+exit_offset,regs,reference),
                shortReturnPaths=[check_suffix(project,reference,n,True) for n in range(16)],
                longSuffixReturnPaths=[check_suffix(project,reference,n,False) for n in range(16)])

proof = dict(
    c=verify(original, "f3a4a07695af39277c913f310f79ef5ce1ee51eef07e3cbf52415da6b2161ea9",
             0x40, 0x98, ("eax","ecx","edi","edx"), "rsi", True),
    rust=verify(candidate, "f4e2135ad386f4f74637ecb62ba9f013cf951239ee8237a8bf4ec24fec191bf0",
                0x50, 0xab, ("r10d","r9d","edx","r8d"), "rbx", False),
    abi="Linux AMD64 System V",
    domain="Any 32-bit seed and valid readable byte string with nonwrapping 64-bit end pointer, disjoint from the function's private stack. A null input is permitted for length zero.",
    theorem="The pinned C and Cargo release ELF functions return the same XXH32 value. For lengths >=16 entry establishes matching lanes, the induction step consumes one arbitrary stripe and decreases remaining stripes, exit merges the lanes, and every residual length returns the specified final hash.",
    boundary="One-shot XXH32 return value on this ABI. Streaming interfaces, other hash functions, other builds and other targets require separate proofs.",
)
report.write_text(json.dumps(proof, indent=2) + "\n")
