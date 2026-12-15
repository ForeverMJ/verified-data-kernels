"""Normalize both pinned AMD64 compressBound implementations over unsigned size_t."""
import argparse
import hashlib
import json
from pathlib import Path
from struct import unpack

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from capstone.x86 import X86_OP_IMM, X86_OP_MEM, X86_OP_REG
from elftools.elf.elffile import ELFFile

MASK = (1 << 64) - 1
# Coefficients of 1, n, n>>12, n>>14 and n>>25, in Z/(2^64).
ONE = (1, 0, 0, 0, 0)
N = (0, 1, 0, 0, 0)
MAX = (MASK, 0, 0, 0, 0)
SUM = (13, 1, 1, 1, 1)


def plus(a, b):
    return tuple((x + y) & MASK for x, y in zip(a, b))


def times(v, scale):
    return tuple(x * scale & MASK for x in v)


def check_body(code):
    decoder = Cs(CS_ARCH_X86, CS_MODE_64)
    decoder.detail = True
    regs = {"rdi": N}
    flags = None
    size = 0
    for ins in decoder.disasm(code, 0):
        size += ins.size
        op = ins.mnemonic
        if op == "ret":
            assert size == len(code) and not ins.operands
            assert regs["rax"] == ("unsigned-less", SUM, N, MAX, SUM)
            return
        if op == "endbr64":
            continue
        dst, src = ins.operands
        assert dst.type == X86_OP_REG and dst.size == 8
        reg = ins.reg_name(dst.reg)
        if src.type == X86_OP_REG:
            assert src.size == 8
            val = regs[ins.reg_name(src.reg)]
        elif src.type == X86_OP_IMM:
            val = times(ONE, src.imm)
        else:
            assert src.type == X86_OP_MEM and op == "lea" and not src.mem.segment
            assert ins.addr_size == 8 and src.mem.base and src.mem.index
            val = plus(times(ONE, src.mem.disp), plus(regs[ins.reg_name(src.mem.base)],
                       times(regs[ins.reg_name(src.mem.index)], src.mem.scale)))
        if op in ("mov", "lea"):
            regs[reg] = val
        elif op == "shr":
            assert regs[reg] == N and src.type == X86_OP_IMM and src.imm in (12, 14, 25)
            regs[reg] = (0, 0, int(src.imm == 12), int(src.imm == 14), int(src.imm == 25))
            flags = None
        elif op == "add":
            regs[reg] = plus(regs[reg], val)
            flags = None
        elif op == "cmp":
            flags = (regs[reg], val)
        elif op in ("cmovb", "cmovae"):
            assert flags is not None
            less, other = (val, regs[reg]) if op == "cmovb" else (regs[reg], val)
            regs[reg] = ("unsigned-less", *flags, less, other)
        else:
            raise ValueError(ins.mnemonic)
    raise ValueError("missing return")


def inspect(path):
    with path.open("rb") as stream:
        elf = ELFFile(stream)
        assert elf["e_machine"] == "EM_X86_64" and elf.elfclass == 64 and elf.little_endian
        segments = list(elf.iter_segments())

        def read(pc, n):
            seg, = [s for s in segments if s["p_type"] == "PT_LOAD" and s["p_flags"] == 5
                    and 0 <= pc-s["p_vaddr"] <= s["p_filesz"]-n]
            stream.seek(seg["p_offset"] + pc-seg["p_vaddr"])
            return stream.read(n)

        dyn = elf.get_section_by_name(".dynsym")
        verified = {}
        for name in ("compressBound_z", "compressBound"):
            sym, = dyn.get_symbol_by_name(name)
            assert sym["st_info"]["type"] == "STT_FUNC"
            pc = sym["st_value"]
            code = read(pc, sym["st_size"])
            if code.startswith(bytes.fromhex("f3 0f 1e fa e9")):
                assert name == "compressBound" and len(code) == 9
                stub = pc + 9 + unpack("<i", code[5:])[0]
                assert read(stub, 6) == bytes.fromhex("f3 0f 1e fa ff 25")
                slot = stub + 10 + unpack("<i", read(stub+6, 4))[0]
                plt = elf.get_section_by_name(".rela.plt")
                rel, = [r for r in plt.iter_relocations() if r["r_offset"] == slot]
                assert rel["r_info_type"] == 7 and rel["r_addend"] == 0
                target = elf.get_section(plt["sh_link"]).get_symbol(rel["r_info_sym"])
                assert target.name == "compressBound_z" and target.name in verified
                verified[name] = "locally bound tail call"
            else:
                check_body(code)
                verified[name] = "normalized unsigned expression"
        return verified


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require Python assertions")
    cli = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        cli.add_argument(key, type=Path)
    args = cli.parse_args()
    results = {k:inspect(getattr(args,k)) for k in ("original","candidate")}
    # The nonnegative increment is always smaller than 2^64. Thus a
    # wrapped sum is below n exactly when the mathematical sum overflows.
    assert 13 + sum(MASK >> shift for shift in (12,14,25)) <= MASK
    args.report.write_text(json.dumps(dict(
        sha256={k:hashlib.sha256(getattr(args,k).read_bytes()).hexdigest() for k in results},
        functions=results, domain="Every unsigned 64-bit length on the pinned Linux AMD64 images, "
        "local ELF binding, standard call frame.", result="min(UINT64_MAX, n + (n >> 12) + "
        "(n >> 14) + (n >> 25) + 13) using mathematical addition; no caller data accesses."
    ),indent=2)+"\n")
