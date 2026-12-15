"""Symbolically compare the two read-only inflate queries in release machine code."""
import argparse
import hashlib
import json
from pathlib import Path

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from capstone.x86 import X86_OP_IMM, X86_OP_MEM, X86_OP_REG
from elftools.elf.elffile import ELFFile
import z3 as z


def execute(path, name, loads):
    with path.open("rb") as stream:
        elf = ELFFile(stream)
        assert elf["e_machine"] == "EM_X86_64" and elf.little_endian
        sym, = elf.get_section_by_name(".dynsym").get_symbol_by_name(name)
        start, size = sym["st_value"], sym["st_size"]
        seg, = [s for s in elf.iter_segments() if s["p_type"] == "PT_LOAD" and s["p_flags"] == 5
                and 0 <= start - s["p_vaddr"] <= s["p_filesz"] - size]
        stream.seek(seg["p_offset"] + start - seg["p_vaddr"])
        decoder = Cs(CS_ARCH_X86, CS_MODE_64)
        decoder.detail = True
        code = {i.address: i for i in decoder.disasm(stream.read(size), start)}
    regs = {"rdi": z.BitVec("stream", 64)}
    aliases = dict(eax="rax", edx="rdx", ecx="rcx", esi="rsi")
    work = [(start, regs, z.BoolVal(True), None, ())]
    returns = []
    while work:
        pc, regs, guard, flags, trace = work.pop()
        ins = code[pc]
        op, args, after = ins.mnemonic, ins.operands, pc + ins.size

        def address(arg):
            mem = arg.mem
            assert not mem.index and not mem.segment and mem.base
            return regs[ins.reg_name(mem.base)] + mem.disp

        def value(arg, width):
            nonlocal trace
            if arg.type == X86_OP_IMM:
                return z.BitVecVal(arg.imm, width)
            assert arg.size * 8 == width
            if arg.type == X86_OP_MEM:
                ptr = z.simplify(address(arg))
                trace += ((ptr, width),)
                return loads[width](ptr)
            assert arg.type == X86_OP_REG
            reg = ins.reg_name(arg.reg)
            return z.Extract(width - 1, 0, regs[aliases.get(reg, reg)])

        if op == "ret":
            returns.append((guard, regs["rax"], trace))
            continue
        if op in ("je", "jne", "ja", "jbe"):
            x, y = flags
            take = {"je": x == y, "jne": x != y, "ja": z.UGT(x, y), "jbe": z.ULE(x, y)}[op]
            work.append((args[0].imm, regs.copy(), z.And(guard, take), flags, trace))
            guard = z.And(guard, z.Not(take))
        elif op == "jmp":
            after = args[0].imm
        elif op in ("cmp", "test"):
            width = args[0].size * 8
            x, y = [value(a, width) for a in args]
            flags = (x, y) if op == "cmp" else (x & y, z.BitVecVal(0, width))
        elif op not in ("endbr64", "nop"):
            assert args[0].type == X86_OP_REG
            dest = ins.reg_name(args[0].reg)
            width = args[0].size * 8
            if op == "lea":
                result = z.Extract(width - 1, 0, address(args[1]))
            elif op == "movsxd":
                result = z.SignExt(32, value(args[1], 32))
            elif op == "mov":
                result = value(args[1], width)
            elif op == "xor" and args[1].type == X86_OP_REG and args[0].reg == args[1].reg:
                result = z.BitVecVal(0, width)
                flags = None
            else:
                left, right = (value(a, width) for a in args)
                result = {"add": lambda: left + right, "sub": lambda: left - right,
                          "shl": lambda: left << right, "sar": lambda: left >> right}[op]()
                flags = None
            regs[aliases.get(dest, dest)] = result if width == 64 else z.ZeroExt(64 - width, result)
        work.append((after, regs, guard, flags, trace))
    return returns


def impossible(expr):
    solver = z.Solver()
    solver.set(timeout=2000)
    solver.add(expr)
    if solver.check() != z.unsat:
        raise ValueError(f"unproved query condition: {expr}")


def verify(original, candidate):
    loads = {w: z.Function(f"read{w}", z.BitVecSort(64), z.BitVecSort(w)) for w in (32, 64)}
    checks = {}
    for name in ("inflateCodesUsed", "inflateMark"):
        c, rust = [execute(p, name, loads) for p in (original, candidate)]
        for paths in (c, rust):
            impossible(z.Not(z.Or(*(g for g, _, _ in paths))))
        for g, a, accesses in c:
            for h, b, other in rust:
                # Require the same set of readable bytes at operand granularity.
                # Read order may differ in ordinary initialized caller memory.
                def covered(trace, available):
                    return z.And(*(z.Or(*(p == q for q, v in available if w == v)) for p, w in trace))
                impossible(z.And(g, h, z.Not(z.And(a == b, covered(accesses, other), covered(other, accesses)))))
        checks[name] = dict(originalPaths=len(c), candidatePaths=len(rust))
    return dict(sha256={k: hashlib.sha256(p.read_bytes()).hexdigest() for k, p in
                        (("original", original), ("candidate", candidate))}, functions=checks,
                scope="Linux AMD64. All stream addresses and field values with readable ordinary memory "
                      "at the accessed addresses and corresponding stream/state layout. Equal full "
                      "64-bit return and set of read address/width pairs. No caller writes or calls. "
                      "Private return stack and immutability of input during each call assumed.")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require assertions")
    cli = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        cli.add_argument(key, type=Path)
    a = cli.parse_args()
    a.report.write_text(json.dumps(verify(a.original, a.candidate), indent=2) + "\n")
