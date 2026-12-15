"""Prove cursor separation and signed/unsigned address bounds for in-place UTF-8 output."""
import argparse
import hashlib
import json
import struct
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


def c_reencode(path):
    """Match both pinned loops, their branch targets, constants and two PLT calls."""
    pattern = """
    f3 0f 1e fa 41 55 41 54 41 89 d4 55 48 89 fd 53 48 83 ec 08 e8 normalize
    48 89 c3 48 85 c0 0f 88 11 01 00 00 41 81 e4 00 08 00 00 0f 84 ce 00 00 00
    48 85 c0 0f 84 85 01 00 00 48 89 ea 48 8d 7c 85 00 31 db 48 89 e9
    e9 8c 00 00 00 0f 1f 00
    83 f8 7f 0f 8e ef 00 00 00 3d ff 07 00 00 0f 8e fc 00 00 00
    3d ff ff 00 00 0f 8e 19 01 00 00 3d ff ff 10 00 7f 5a
    41 89 c1 89 c6 41 89 c0 83 e0 3f 41 c1 f9 06 c1 e0 08 48 83 c3 04
    66 0f 6e 05 prefixes 41 c1 f8 0c 41 83 e1 3f c1 fe 12 44 09 c8
    41 83 e0 3f 40 0f b6 f6 c1 e0 08 44 09 c0 c1 e0 08 09 f0 66 0f 6e c8
    66 0f fc c8 66 0f 7e 09 48 8d 4c 1d 00 48 89 ce 0f 1f 80 00 00 00 00
    48 83 c2 04 48 39 d7 74 5a 8b 02 48 89 ce 85 c0 0f 89 6a ff ff ff
    83 f8 ff 75 e5 48 83 c3 01 c6 01 ff 48 8d 4c 1d 00 48 89 ce eb d4
    0f 1f 40 00
    45 31 ed 45 31 e4 48 85 c0 0f 84 b1 00 00 00 90
    42 8b 7c a5 00 4a 8d 74 2d 00 49 83 c4 01 e8 encode 49 01 c5
    4c 39 e3 75 e5 4a 8d 74 2d 00 4c 89 eb c6 06 00 48 83 c4 08
    48 89 d8 5b 5d 41 5c 41 5d c3 0f 1f 40 00
    48 83 c3 01 88 01 48 8d 4c 1d 00 48 89 ce e9 75 ff ff ff 0f 1f 44 00 00
    89 c6 83 e0 3f 48 83 c3 02 c1 fe 06 83 c0 80 83 ee 40 88 41 01
    40 88 31 48 8d 4c 1d 00 48 89 ce e9 4b ff ff ff 0f 1f 00
    89 c6 48 83 c3 03 c1 fe 0c 83 ee 20 40 88 31 89 c6 83 e0 3f c1 fe 06
    83 c0 80 83 e6 3f 88 41 02 83 c6 80 40 88 71 01 48 8d 4c 1d 00
    48 89 ce e9 14 ff ff ff 0f 1f 40 00 48 89 ee e9 6b ff ff ff
    """
    with path.open("rb") as stream:
        elf = ELFFile(stream)
        segments = list(elf.iter_segments())
        def read(addr, size, flags):
            seg, = [s for s in segments if s["p_type"] == "PT_LOAD" and s["p_flags"] == flags
                    and 0 <= addr-s["p_vaddr"] <= s["p_filesz"]-size]
            stream.seek(seg["p_offset"]+addr-seg["p_vaddr"])
            return stream.read(size)
        symbols = elf.get_section_by_name(".dynsym")
        sym, = symbols.get_symbol_by_name("utf8proc_reencode")
        pc = sym["st_value"]
        targets = {}
        for token in pattern.split():
            if len(token) == 2:
                assert read(pc, 1, 5) == bytes.fromhex(token), hex(pc)
                pc += 1
            else:
                targets[token] = pc + 4 + struct.unpack("<i", read(pc, 4, 5))[0]
                pc += 4
        assert pc == sym["st_value"] + sym["st_size"]
        assert read(targets["prefixes"], 4, 4) == bytes.fromhex("f0 80 80 80")
        relocs = elf.get_section_by_name(".rela.plt")
        for label, name in (("normalize","utf8proc_normalize_utf32"), ("encode","utf8proc_encode_char")):
            stub = targets[label]
            assert read(stub, 6, 5) == bytes.fromhex("f3 0f 1e fa ff 25")
            slot = stub + 10 + struct.unpack("<i", read(stub+6, 4, 5))[0]
            rel, = [r for r in relocs.iter_relocations() if r["r_offset"] == slot]
            assert rel["r_info_type"] == 7 and rel["r_addend"] == 0
            target = symbols.get_symbol(rel["r_info_sym"])
            assert target.name == name and isinstance(target["st_shndx"], int)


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
    c_reencode(args.original)
    report["cController"] = ("After normalize_utf32, a negative return propagates. Otherwise both "
        "loops read one four-byte word before writing. Plain mode advances the output by the "
        "scalar encoder return. Marker mode writes one byte for -1, skips other negative or "
        "above-range inputs, and writes 1/2/3/4 bytes for the signed nonnegative ranges ending "
        "at 0x7f/0x7ff/0xffff/0x10ffff. Every path advances by its write width. Both loops "
        "terminate at n words, append zero at the output cursor and return the byte length.")
    args.report.write_text(json.dumps(report, indent=2)+"\n")
