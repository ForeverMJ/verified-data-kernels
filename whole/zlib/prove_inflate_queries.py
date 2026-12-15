"""Symbolically compare inflate state queries and checksum validation in release machine code."""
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
    regs = {"rdi": z.BitVec("stream", 64), "rsi": z.BitVec("check", 64)}
    aliases = dict(eax="rax", edx="rdx", ecx="rcx", esi="rsi", al="rax", cl="rcx")
    work = [(start, regs, z.BoolVal(True), None, (), ())]
    returns = []
    while work:
        pc, regs, guard, flags, trace, writes = work.pop()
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
                for old, data in writes:
                    # The modeled reads use initial memory. Confirm every byte
                    # read after a store lies outside its written word.
                    base = ptr - old
                    impossible(z.And(guard, z.Or(*(base == j for j in
                               range(1 - width // 8, data.size() // 8)))))
                trace += ((ptr, width),)
                return loads[width](ptr)
            assert arg.type == X86_OP_REG
            reg = ins.reg_name(arg.reg)
            return z.Extract(width - 1, 0, regs[aliases.get(reg, reg)])

        if op == "ret":
            returns.append((guard, regs["rax"], trace, writes))
            continue
        if op in ("je", "jne", "ja", "jbe", "jb"):
            x, y = flags
            take = {"je": x == y, "jne": x != y, "ja": z.UGT(x, y), "jb": z.ULT(x, y), "jbe": z.ULE(x, y)}[op]
            work.append((args[0].imm, regs.copy(), z.And(guard, take), flags, trace, writes))
            guard = z.And(guard, z.Not(take))
        elif op == "mov" and args[0].type == X86_OP_MEM:
            assert args[0].size == 4
            writes += ((z.simplify(address(args[0])), value(args[1], 32)),)
        elif op == "sete":
            assert ins.op_str in ("al", "cl") and flags is not None
            parent = aliases[ins.op_str]
            prior = regs.get(parent, z.BitVec("initial_" + parent, 64))
            x, y = flags
            regs[parent] = z.Concat(z.Extract(63, 8, prior),
                                   z.If(x == y, z.BitVecVal(1, 8), z.BitVecVal(0, 8)))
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
            elif op == "movzx":
                bits = args[1].size * 8
                result = z.ZeroExt(width - bits, value(args[1], bits))
            elif op == "movsxd":
                result = z.SignExt(32, value(args[1], 32))
            elif op in ("cmove", "cmovne"):
                x, y = flags
                take = x == y if op == "cmove" else x != y
                result = z.If(take, value(args[1], width), value(args[0], width))
            elif op == "mov":
                result = value(args[1], width)
            elif op == "xor" and args[1].type == X86_OP_REG and args[0].reg == args[1].reg:
                result = z.BitVecVal(0, width)
                flags = None
            else:
                left, right = (value(a, width) for a in args)
                result = {"add": lambda: left + right, "sub": lambda: left - right,
                          "and": lambda: left & right, "or": lambda: left | right,
                          "shl": lambda: left << right, "sar": lambda: left >> right}[op]()
                flags = None
            parent = aliases.get(dest, dest)
            if width == 8:
                regs[parent] = z.Concat(z.Extract(63, 8, regs[parent]), result)
            else:
                assert width in (32, 64)
                regs[parent] = result if width == 64 else z.ZeroExt(32, result)
        work.append((after, regs, guard, flags, trace, writes))
    return returns


def impossible(expr):
    solver = z.Solver()
    solver.set(timeout=2000)
    solver.add(expr)
    if solver.check() != z.unsat:
        raise ValueError(f"unproved query condition: {expr}")


def query_result(name, loads):
    # z_stream and inflate_state in this LP64 build. Only the low 32
    # bits constitute the int return of inflateSyncPoint.
    stream = z.BitVec("stream", 64)
    state = loads[64](stream + 56)
    mode = loads[32](state + 8)
    valid = z.And(stream != 0, loads[64](stream + 64) != 0, loads[64](stream + 72) != 0,
                  state != 0, loads[64](state) == stream, z.UGE(mode, 16180), z.ULE(mode, 16211))
    if name == "inflateValidate":
        return z.If(valid, z.BitVecVal(0, 32), z.BitVecVal(-2, 32))
    if name == "inflateSyncPoint":
        return z.If(valid, z.If(z.And(mode == 16193, loads[32](state + 104) == 0),
                                 z.BitVecVal(1, 32), z.BitVecVal(0, 32)), z.BitVecVal(-2, 32))
    if name == "inflateCodesUsed":
        return z.If(valid, (loads[64](state + 160) - (state + 1384)) >> 2, z.BitVecVal(-1, 64))
    assert name == "inflateMark"
    back = z.SignExt(32, loads[32](state + 8316))
    length = loads[32](state + 108)
    count = z.If(mode == 16195, length, z.If(mode == 16204, loads[32](state + 8320) - length, 0))
    return z.If(valid, (back << 16) + z.ZeroExt(32, count), z.BitVecVal(-65536, 64))


def verify(original, candidate):
    loads = {w: z.Function(f"read{w}", z.BitVecSort(64), z.BitVecSort(w)) for w in (32, 64)}
    checks = {}
    for name in ("inflateCodesUsed", "inflateMark", "inflateSyncPoint", "inflateValidate"):
        c, rust = [execute(p, name, loads) for p in (original, candidate)]
        spec = query_result(name, loads)
        for paths in (c, rust):
            impossible(z.Not(z.Or(*(g for g, _, _, _ in paths))))
            for guard, value, _, writes in paths:
                impossible(z.And(guard, z.Extract(spec.size()-1, 0, value) != spec))
                if name != "inflateValidate":
                    assert not writes
                elif writes:
                    assert len(writes) == 2
                    impossible(z.And(guard, spec != 0))
                    state = loads[64](z.BitVec("stream", 64) + 56)
                    enabled = z.Extract(31, 0, z.BitVec("check", 64)) != 0
                    for (ptr, data), offset in zip(writes, (16, 20)):
                        old = loads[32](state + offset)
                        wanted = z.If(z.And(enabled, old != 0), old | 4, old & ~4)
                        impossible(z.And(guard, z.Or(ptr != state + offset, data != wanted)))
                else:
                    impossible(z.And(guard, spec == 0))
        for g, a, accesses, _ in c:
            for h, b, other, _ in rust:
                # Require the same set of readable bytes at operand granularity.
                # Read order may differ in ordinary initialized caller memory.
                def covered(trace, available):
                    return z.And(*(z.Or(*(p == q for q, v in available if w == v)) for p, w in trace))
                impossible(z.And(g, h, z.Not(z.And(a == b, covered(accesses, other), covered(other, accesses)))))
        checks[name] = dict(originalPaths=len(c), candidatePaths=len(rust), specifiedReturnBits=spec.size())
    return dict(sha256={k: hashlib.sha256(p.read_bytes()).hexdigest() for k, p in
                        (("original", original), ("candidate", candidate))}, functions=checks,
                scope="Linux AMD64. All stream addresses and field values with readable ordinary memory and writable validation fields on success "
                      "at the accessed addresses and corresponding stream/state layout. Equal full "
                      "64-bit return and set of read address/width pairs. Queries are read-only; inflateValidate writes precisely wrap and reqwrap on success. No calls. "
                      "Private return stack and immutability of input during each call assumed.")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require assertions")
    cli = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        cli.add_argument(key, type=Path)
    a = cli.parse_args()
    a.report.write_text(json.dumps(verify(a.original, a.candidate), indent=2) + "\n")
