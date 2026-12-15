"""Prove cursor separation and signed/unsigned address bounds for in-place UTF-8 output."""
import argparse
import hashlib
import json
from pathlib import Path

import z3
from capstone import Cs, CS_ARCH_X86, CS_MODE_64, CS_AC_WRITE
from capstone.x86 import X86_OP_MEM, X86_OP_IMM
from elftools.elf.elffile import ELFFile


def encoder_writes(path):
    """Explore both outcomes of every branch, tracking output offsets and return length."""
    with path.open("rb") as stream:
        elf = ELFFile(stream)
        assert elf["e_machine"] == "EM_X86_64" and elf.elfclass == 64 and elf.little_endian
        sym, = elf.get_section_by_name(".dynsym").get_symbol_by_name("utf8proc_encode_char")
        start, size = sym["st_value"], sym["st_size"]
        seg, = [s for s in elf.iter_segments() if s["p_type"] == "PT_LOAD" and s["p_flags"] == 5
                and 0 <= start-s["p_vaddr"] <= s["p_filesz"]-size]
        stream.seek(seg["p_offset"]+start-seg["p_vaddr"])
        decoder = Cs(CS_ARCH_X86, CS_MODE_64)
        decoder.detail = True
        code = {ins.address:ins for ins in decoder.disasm(stream.read(size), start)}
    pending = [(start, None, ())]
    lengths = []
    while pending:
        pc, length, writes = pending.pop()
        ins = code[pc]
        op, args = ins.mnemonic, ins.operands
        if op == "ret":
            assert length in range(5) and sorted(writes) == list(range(length))
            lengths.append(length)
            continue
        assert op in {"endbr64","test","js","cmp","jle","mov","xor","sar","and","shl",
                      "or","movzx","movd","paddb","add","sub"}
        registers = {ins.reg_name(r) for r in ins.regs_access()[1]}
        assert not registers.intersection({"rsi","esi","si","sil","rsp","esp"})
        if registers.intersection({"rax","eax","ax","al","ah"}):
            length = None
            if op == "xor" and ins.op_str == "eax, eax":
                length = 0
            if op == "mov" and ins.reg_name(args[0].reg) == "eax" and args[1].type == X86_OP_IMM:
                length = args[1].imm
        for arg in args:
            if arg.type != X86_OP_MEM:
                continue
            addr = arg.mem
            assert not addr.index and not addr.segment
            if arg.access & CS_AC_WRITE:
                assert ins.reg_name(addr.base) == "rsi"
                writes += tuple(range(addr.disp, addr.disp+arg.size))
            else:
                assert ins.reg_name(addr.base) == "rip"
        if op in ("js", "jle"):
            assert args[0].type == X86_OP_IMM and args[0].imm > pc
            pending.append((args[0].imm, length, writes))
        pending.append((pc+ins.size, length, writes))
    assert set(lengths) == set(range(5))
    return sorted(lengths)


def check():
    base, size, i, written, count, offset = z3.Ints("base size i written count offset")
    cases = {}
    # The caller provides four bytes per normalized word and one terminator
    # byte. Lengths are representable as ptrdiff_t and addresses as uintptr_t.
    domain = [base > 0, base % 4 == 0, size >= 0, 4*size+1 <= 2**63-1,
              base + 4*size < 2**64]
    invariant = [i >= 0, i <= size, written >= 0, written <= 4*i]
    step = domain + invariant + [i < size, count >= 0, count <= 4]

    def prove(name, assumptions, consequence):
        solver = z3.Solver()
        solver.add(*assumptions)
        if solver.check() != z3.sat:
            raise ValueError(f"vacuous obligation: {name}")
        solver.add(z3.Not(consequence))
        result = solver.check()
        if result != z3.unsat:
            raise ValueError(f"{name}: {result}")
        cases[name] = str(result)

    prove("initial", domain + [i == 0, written == 0], z3.And(*invariant))
    prove("wordRead", step, z3.And(base+4*i >= base, base+4*i+3 < base+4*size))
    prove("nextIteration", step, z3.And(i+1 <= size, written+count >= 0,
                                        written+count <= 4*(i+1), size-(i+1) < size-i))
    prove("writeBeforeUnreadSuffix", step + [offset >= 0, offset < count],
          z3.And(base+written+offset >= base, base+written+offset < base+4*(i+1)))
    prove("terminalByteAndReturn", domain + invariant + [i == size],
          z3.And(base+written >= base, base+written <= base+4*size,
                 base+written < 2**64, written <= 2**63-1))
    # A five-byte emission makes the invariant false even with a valid input.
    solver = z3.Solver()
    solver.add(*domain, *invariant, i < size, count == 5, written+count > 4*(i+1))
    assert solver.check() == z3.sat
    return dict(assumptions="After normalization, n words occupy an aligned, valid, nonwrapping "
                "4*n+1 byte allocation of representable size. Each iteration reads its word before "
                "emitting 0..4 bytes exclusively within its output slice and advancing by its length.",
                invariant="0 <= i <= n and 0 <= written <= 4*i", obligations=cases,
                fiveByteNegativeControl="sat", scope="Arithmetic composition lemma for arbitrary "
                "lengths. Binding every machine-code iteration to the read/write contract is separate.")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require assertions")
    parser = argparse.ArgumentParser()
    parser.add_argument("original", type=Path)
    parser.add_argument("report", type=Path)
    args = parser.parse_args()
    report = check()
    report["originalSha256"] = hashlib.sha256(args.original.read_bytes()).hexdigest()
    report["cEncoderReturnLengthsAcrossPaths"] = encoder_writes(args.original)
    args.report.write_text(json.dumps(report, indent=2)+"\n")
