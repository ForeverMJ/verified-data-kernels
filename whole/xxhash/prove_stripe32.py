"""Inductive transition for the XXH32 stripe loops in two pinned release ELFs."""
import hashlib
import json
from pathlib import Path
import sys

import angr
import claripy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from prove_scalars import sat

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


def verify(binary, digest, offset, exit_offset, regs, pointer, reference):
    # These cut points and register assignments belong to the exact linked ELF.
    assert hashlib.sha256(binary.read_bytes()).hexdigest() == digest
    project = angr.Project(str(binary), auto_load_libs=False, use_sim_procedures=False)
    start = project.loader.main_object.get_symbol("XXH32").rebased_addr
    header = start + offset
    state = project.factory.blank_state(addr=header)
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
    assert set(branches) == {header, start+exit_offset}
    for pc, s in branches.items():
        guard = remaining.UGT(1) if pc == header else remaining == 1
        condition = claripy.And(*s.solver.constraints)
        assert not sat(condition != claripy.And(domain, guard))
        assert not s.solver.satisfiable(extra_constraints=[getattr(s.regs, pointer) != cursor+16])
        counter = state.regs.r11 if reference else -(remaining-1)*16
        assert not s.solver.satisfiable(extra_constraints=[s.regs.r11 != counter])
        for reg, wanted in zip(regs, expected):
            value = getattr(s.regs, reg)
            assert not s.solver.satisfiable(extra_constraints=[value != wanted])
            assert s.solver.satisfiable(extra_constraints=[value != (wanted ^ 1)])
    return dict(sha256=digest, loopOffset=offset, exitOffset=exit_offset,
                readOffsets=reads, successorCount=len(branches))

proof = dict(
    c=verify(original, "f3a4a07695af39277c913f310f79ef5ce1ee51eef07e3cbf52415da6b2161ea9",
             0x40, 0x98, ("eax","ecx","edi","edx"), "rsi", True),
    rust=verify(candidate, "f4e2135ad386f4f74637ecb62ba9f013cf951239ee8237a8bf4ec24fec191bf0",
                0x50, 0xab, ("r10d","r9d","edx","r8d"), "rbx", False),
    abi="Linux AMD64 System V",
    domain="Arbitrary four accumulator words, arbitrary stripe bytes, nonzero cursor, at least one remaining 16-byte stripe, 0..15 tail bytes, no address wrap.",
    theorem="Both loop bodies implement the same four lane updates, advance the cursor by 16, and repeat exactly when more than one stripe remains. The remaining stripe count decreases by one.",
    boundary="Starts at the loop headers with related registers. Initialization, tail processing and final hash are separate obligations.",
)
report.write_text(json.dumps(proof, indent=2) + "\n")
