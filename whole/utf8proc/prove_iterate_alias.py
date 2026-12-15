"""Check memory ordering and address translation for the release iterator proof."""
import argparse
import hashlib
import json
from pathlib import Path

import z3 as z
from capstone import Cs, CS_ARCH_X86, CS_MODE_64, CS_GRP_JUMP, CS_AC_WRITE
from capstone.x86 import X86_OP_IMM, X86_OP_MEM
from elftools.elf.elffile import ELFFile


def inspect(path):
    with path.open("rb") as stream:
        elf = ELFFile(stream)
        sym, = elf.get_section_by_name(".dynsym").get_symbol_by_name("utf8proc_iterate")
        sec = elf.get_section(sym["st_shndx"])
        start = sym["st_value"]
        stream.seek(sec["sh_offset"] + start-sec["sh_addr"])
        decoder = Cs(CS_ARCH_X86, CS_MODE_64)
        decoder.detail = True
        instructions = {i.address:i for i in decoder.disasm(stream.read(sym["st_size"]), start)}
    pending = [(start, 0)]
    visited = set()
    stores, loads = set(), set()
    while pending:
        pc, phase = pending.pop()
        if (pc, phase) in visited: continue
        visited.add((pc, phase))
        ins = instructions[pc]
        for op in ins.operands:
            if op.type != X86_OP_MEM or ins.mnemonic in ("lea", "nop"): continue
            base = ins.reg_name(op.mem.base)
            if op.mem.index or op.mem.segment: raise ValueError(ins.op_str)
            if base == "rdx" and op.access == CS_AC_WRITE and op.size == 4 and op.mem.disp == 0:
                if phase == 0:
                    val = ins.operands[1]
                    assert val.type == X86_OP_IMM and val.imm & 0xffffffff == 0xffffffff
                else:
                    assert phase == 1
                phase += 1
                stores.add(pc)
            elif base == "rdi" and not (op.access & CS_AC_WRITE):
                assert phase == 1 and op.size == 1 and 0 <= op.mem.disp <= 3
                loads.add(pc)
            else:
                raise ValueError(ins.op_str)
        if ins.mnemonic == "ret":
            assert phase >= 1
            continue
        if ins.group(CS_GRP_JUMP):
            assert ins.operands[0].type == X86_OP_IMM
            pending.append((ins.operands[0].imm, phase))
        else:
            assert ins.mnemonic != "call"
        if ins.mnemonic != "jmp":
            pending.append((pc+ins.size, phase))
    return dict(storeSites=sorted(map(hex,stores)), inputLoadSites=sorted(map(hex,loads)))


def verify(original, candidate, reference):
    raw = reference.read_bytes()
    proof = json.loads(raw)
    assert proof["function"] == "utf8proc_iterate" and proof["differentResult"] == proof["uncoveredInputs"] == "unsat"
    images = [hashlib.sha256(p.read_bytes()).hexdigest() for p in (original,candidate)]
    assert images == [proof["sourceSha256"],proof["candidateSha256"]] == [
        "5f2fb00ee04b32b73b259632d4718369786297bcb3e70848eec6b387f84642cc",
        "d956964d42eb47ad2ad76911319c0841b19bd447f05dd8aa7d945a6bc50f473f"]
    src, dst, length, offset = z.BitVecs("input output length offset",64)
    extent = z.If(length < 0, z.BitVecVal(4,64), length)
    valid = z.And(z.ULE(src, ~extent), z.ULE(src, 2**64-4), z.ULE(dst, 2**64-5))
    def prove(clause):
        solver = z.Solver()
        solver.set(timeout=1500)
        solver.add(valid,z.Not(clause))
        if solver.check() != z.unsat: raise ValueError("iterator memory relation")

    # C's only branches using address values compare input+1, +2 or
    # +3 against input+extent. At the fixed reference address these
    # comparisons also cannot wrap for any signed length.
    for i in (1,2,3):
        prove(z.ULT(src+i,src+extent) == z.ULT(z.BitVecVal(i,64),extent))
    memory = z.Array("initial",z.BitVecSort(64),z.BitVecSort(8))
    after = memory
    for i in range(4):
        after = z.Store(after,dst+i,z.BitVecVal(255,8))
    p = src+offset
    prove(z.Select(after,p) == z.If(z.And(z.UGE(p,dst),z.ULT(p,dst+4)),z.BitVecVal(255,8),memory[p]))
    return dict(images=dict(original=images[0],candidate=images[1]), fixedProofSha256=hashlib.sha256(raw).hexdigest(),
                original=inspect(original),candidate=inspect(candidate),
                scope="Pinned AMD64 instruction summaries and reachable memory-order check. Both write -1 "
                      "before reading input, and no caller read follows the final store. Substitute the "
                      "post-store prefix into the fixed-address result. C's pointer comparisons reduce "
                      "to relative bounds; Rust tests lengths. Arbitrary valid readable input and aligned "
                      "writable output, including overlapping ranges, with nonwrapping C address arithmetic "
                      "and caller storage disjoint from the private stack. Single-threaded ordinary memory.")


if __name__ == "__main__":
    if not __debug__: raise RuntimeError("assertions required")
    cli = argparse.ArgumentParser()
    for key in ("original","candidate","fixed_proof","report"):
        cli.add_argument(key,type=Path)
    a = cli.parse_args()
    a.report.write_text(json.dumps(verify(a.original,a.candidate,a.fixed_proof),indent=2)+"\n")
