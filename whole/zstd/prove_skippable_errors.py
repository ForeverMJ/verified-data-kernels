"""Execute the writeSkippableFrame validation and error exits with symbolic ABI arguments."""
import argparse
import hashlib
import json
from pathlib import Path

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from elftools.elf.elffile import ELFFile
import z3 as z

from prove_frame_magic import impossible


def verify(path):
    with path.open("rb") as f:
        elf = ELFFile(f)
        assert elf["e_machine"] == "EM_X86_64" and elf.little_endian
        sym, = elf.get_section_by_name(".dynsym").get_symbol_by_name("ZSTD_writeSkippableFrame")
        start, size = sym["st_value"], sym["st_size"]
        seg, = (s for s in elf.iter_segments() if s["p_type"] == "PT_LOAD" and s["p_flags"] == 5 and
                0 <= start - s["p_vaddr"] <= s["p_filesz"] - size)
        f.seek(seg["p_offset"] + start - seg["p_vaddr"])
        decoder = Cs(CS_ARCH_X86, CS_MODE_64)
        decoder.detail = True
        code = {i.address:i for i in decoder.disasm(f.read(size), start)}

    n, cap = z.BitVecs("source_size capacity", 64)
    variant = z.BitVec("variant", 32)
    expected = z.If(z.ULT(cap, n+8), -70, z.If(z.UGT(n, 0xffffffff), -72,
                    z.If(z.UGT(variant, 15), -42, 0)))
    work = [(start, {"rcx":n, "rsi":cap, "r8d":variant}, None, z.BoolVal(True), 0)]
    terminals = []
    while work:
        pc, regs, condition, guard, depth = work.pop()
        ins = code[pc]
        after = pc + ins.size
        op, args = ins.mnemonic, ins.op_str
        if op in ("add", "or") and args == "r8d, 0x184d2a50":
            impossible(z.And(guard, expected != 0))
            terminals.append(guard)
            continue
        if op == "ret":
            assert depth == 0
            impossible(z.And(guard, z.Or(expected == 0, regs["rax"] != z.Int2BV(expected, 64))))
            terminals.append(guard)
            continue
        if op == "push" and args == "rbx":
            assert depth == 0
            depth = 1
        elif op == "pop" and args == "rbx":
            assert depth == 1
            depth = 0
            regs.pop("rbx", None)
        elif op == "lea" and args == "rbx, [rcx + 8]":
            regs["rbx"] = regs["rcx"] + 8
        elif op == "mov":
            dst, src = args.split(", ")
            assert dst in ("rax", "rbx")
            regs[dst] = regs[src] if src in regs else z.BitVecVal(int(src, 0), 64)
        elif op == "shr" and args == "rax, 0x20":
            regs["rax"] = z.LShR(regs["rax"], 32)
            condition = ("jne", regs["rax"] != 0)
        elif op == "cmp" and args == "rsi, rbx":
            condition = ("jb", z.ULT(regs["rsi"], regs["rbx"]))
        elif op == "cmp" and args == "r8d, 0xf":
            condition = ("ja", z.UGT(regs["r8d"], 15))
        elif op in ("jne", "jb", "ja"):
            branch, take = condition
            assert branch == op
            work.append((ins.operands[0].imm, regs.copy(), None, z.And(guard, take), depth))
            guard = z.And(guard, z.Not(take))
            condition = None
        elif op != "endbr64":
            raise ValueError((hex(pc), op, args))
        work.append((after, regs, condition, guard, depth))
    impossible(z.Not(z.PbEq([(g, 1) for g in terminals], 1)))
    return len(terminals)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require assertions")
    cli = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        cli.add_argument(key, type=Path)
    args = cli.parse_args()
    result = {name:verify(path) for name,path in (("original",args.original), ("candidate",args.candidate))}
    args.report.write_text(json.dumps(dict(paths=result,
        originalSha256=hashlib.sha256(args.original.read_bytes()).hexdigest(),
        candidateSha256=hashlib.sha256(args.candidate.read_bytes()).hexdigest(),
        scope="Linux AMD64, all source sizes, destination capacities and unsigned variants. "
              "Exact return on each rejected call, including size_t addition wrap. Only private stack "
              "traffic on rejection. Successful calls reach header construction; payload effects excluded."),
        indent=2)+"\n")
