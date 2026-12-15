"""Check normalization paths which may return without accessing the caller's buffer."""
import argparse
import hashlib
import json
from pathlib import Path

import z3 as z
from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from capstone.x86 import X86_OP_IMM, X86_OP_REG
from elftools.elf.elffile import ELFFile


def feasible(*constraints):
    solver = z.Solver()
    solver.add(*constraints)
    result = solver.check()
    if result == z.unknown:
        raise ValueError(solver.reason_unknown())
    return result == z.sat


def verify(path):
    with path.open("rb") as stream:
        elf = ELFFile(stream)
        assert elf["e_machine"] == "EM_X86_64" and elf.elfclass == 64 and elf.little_endian
        sym, = elf.get_section_by_name(".dynsym").get_symbol_by_name("utf8proc_normalize_utf32")
        start, size = sym["st_value"], sym["st_size"]
        segment, = [s for s in elf.iter_segments() if s["p_type"] == "PT_LOAD" and s["p_flags"] == 5
                    and 0 <= start-s["p_vaddr"] <= s["p_filesz"]-size]
        stream.seek(segment["p_offset"]+start-segment["p_vaddr"])
        decoder = Cs(CS_ARCH_X86, CS_MODE_64)
        decoder.detail = True
        code = {ins.address:ins for ins in decoder.disasm(stream.read(size), start)}
    names = "rax rbx rcx rdx rsi rdi rbp r8 r12 r13 r14 r15".split()
    initial = {name:z.BitVec(name,64) for name in names}
    length, options = initial["rsi"], initial["rdx"]
    identity = (options & 0x388) == 0
    domain = z.Or(identity, length <= 0)
    expected = z.If(identity, length, 0)
    aliases = {name:(name,64) for name in names}
    aliases.update(edx=("rdx",32), dl=("rdx",8), eax=("rax",32), ecx=("rcx",32), r8d=("r8",32))
    work = [(start,initial.copy(),[],None,domain)]
    returns = []
    while work:
        pc, regs, stack, flags, condition = work.pop()
        ins = code[pc]
        op, args, after = ins.mnemonic, ins.operands, pc+ins.size
        def value(arg, width):
            if arg.type == X86_OP_IMM:
                return z.BitVecVal(arg.imm,width)
            assert arg.type == X86_OP_REG
            key,bits = aliases[ins.reg_name(arg.reg)]
            assert bits == width
            return z.Extract(width-1,0,regs[key])
        if op == "ret":
            assert not stack
            assert not feasible(condition,regs["rax"] != expected)
            for key in ("rbx","rbp","r12","r13","r14","r15"):
                assert not feasible(condition,regs[key] != initial[key])
            returns.append(condition)
            continue
        if op in ("je","jne","jle"):
            assert flags is not None
            test = {"je":flags == 0,"jne":flags != 0,"jle":flags <= 0}[op]
            for target,predicate in ((args[0].imm,test),(after,z.Not(test))):
                branch = z.And(condition,predicate)
                if feasible(branch):
                    work.append((target,regs.copy(),stack.copy(),flags,branch))
            continue
        if op == "jmp":
            assert args[0].type == X86_OP_IMM
            after = args[0].imm
        elif op == "push":
            stack.append(value(args[0],64))
        elif op == "add" and ins.op_str == "rsp, 8":
            stack.pop()
            flags = None
        elif op == "pop":
            regs[ins.reg_name(args[0].reg)] = stack.pop()
        elif op in ("test","and","xor","mov"):
            assert args[0].type == X86_OP_REG
            key,width = aliases[ins.reg_name(args[0].reg)]
            left,right = value(args[0],width),value(args[1],width)
            result = right if op=="mov" else left^right if op=="xor" else left&right
            if op!="mov": flags = result
            if op!="test":
                regs[key] = result if width==64 else z.ZeroExt(64-width,result)
        elif op != "endbr64":
            raise ValueError(f"unexpected instruction on return path: {ins.mnemonic} {ins.op_str}")
        work.append((after,regs,stack,flags,condition))
    assert not feasible(domain,z.Not(z.Or(*returns)))
    return len(returns)


if __name__ == "__main__":
    if not __debug__: raise RuntimeError("checks require assertions")
    parser = argparse.ArgumentParser()
    for name in ("original","candidate","report"): parser.add_argument(name,type=Path)
    args = parser.parse_args()
    images = {"original":args.original,"candidate":args.candidate}
    report = dict(sha256={k:hashlib.sha256(p.read_bytes()).hexdigest() for k,p in images.items()},
                  returnPaths={k:verify(p) for k,p in images.items()},
                  domain="All signed 64-bit lengths when (options & 0x388) == 0; "
                         "all 32-bit options when length <= 0. Standard private SysV stack.",
                  result="No input-buffer access. Returns the supplied length when all four "
                         "masked bits are clear; otherwise returns zero in the checked domain.")
    args.report.write_text(json.dumps(report,indent=2)+"\n")
