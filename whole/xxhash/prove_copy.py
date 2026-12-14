"""Prove the entire destination equals the input state on the pinned x86-64 ABI."""
import hashlib
import json
from pathlib import Path
import sys

import angr
from capstone.x86 import X86_OP_IMM, X86_OP_MEM, X86_OP_REG, X86_REG_EDX, X86_REG_RIP
import claripy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from prove_scalars import paths, sat


def check_tail_call(binary, name, size):
    # The Rust compiler emits exactly a length argument and a tail jump. Require
    # the ELF relocation on that exact operand to name the memmove import.
    project = angr.Project(str(binary), auto_load_libs=False)
    module = project.loader.main_object
    symbol = module.get_symbol(name)
    instructions = project.factory.block(symbol.rebased_addr, size=symbol.size).capstone.insns
    load, jump = instructions
    assert load.mnemonic == "mov" and jump.mnemonic == "jmp"
    dest, value = load.operands
    assert dest.type == X86_OP_REG and dest.reg == X86_REG_EDX
    assert value.type == X86_OP_IMM and value.imm == size
    target, = jump.operands
    assert target.type == X86_OP_MEM and target.mem.base == X86_REG_RIP
    assert not target.mem.index and not target.mem.segment
    assert jump.address + jump.size + target.mem.disp == module.imports["memmove"].rebased_addr


def prove(binary, name, size):
    source = claripy.BVS("initial_source", size * 8, explicit_name=True)
    initial = claripy.BVS("initial_destination", size * 8, explicit_name=True)
    dst, src = 0x60002000, 0x60004000
    outcomes = paths(binary, name, [dst, src], signature="void f(void *, void *)",
                     buffer=(dst, initial), read_buffer=(src, source), write=True,
                     inputs=[initial, source], max_steps=180)
    assert not sat(claripy.Or(*(condition & (value != source) for condition, value in outcomes)))
    assert sat(claripy.Or(*(condition & (value != (source ^ 1)) for condition, value in outcomes)))
    return len(outcomes)


if __name__ == "__main__":
    original, candidate, report = map(Path, sys.argv[1:])
    results = {}
    for family, size in (("32", 48), ("64", 88), ("3", 576)):
        name = f"XXH{family}_copyState"
        evidence = dict(stateBytes=size, originalPaths=prove(original, name, size))
        if family == "3":
            check_tail_call(candidate, name, size)
            evidence["candidate"] = "Tail call to imported memmove with unchanged pointers and exact state size; assumes libc memmove semantics."
        else:
            evidence["candidatePaths"] = prove(candidate, name, size)
        results[name] = evidence

    report.write_text(json.dumps(dict(
        abi="Linux AMD64 System V", originalSha256=hashlib.sha256(original.read_bytes()).hexdigest(),
        candidateSha256=hashlib.sha256(candidate.read_bytes()).hexdigest(),
        inputs="All initial bytes at two fixed, aligned, disjoint source and destination addresses (0x60004000 and 0x60002000).",
        theorem="Every final destination byte equals the corresponding source byte; the source is read-only.",
        functions=results), indent=2) + "\n")
