"""Connect the newline write cursor or the original length to each composition head."""
import argparse
import json
from pathlib import Path

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from capstone.x86 import X86_OP_IMM, X86_OP_MEM, X86_OP_REG
from elftools.elf.elffile import ELFFile
import z3 as z

from prove_newlines import prove as newline_proof


def verify(image, rust):
    with image.open("rb") as f:
        elf = ELFFile(f)
        sym, = elf.get_section_by_name(".dynsym").get_symbol_by_name("utf8proc_normalize_utf32")
        sec = elf.get_section(sym["st_shndx"])
        start = sym["st_value"]
        off = start - sec["sh_addr"]
        decoder = Cs(CS_ARCH_X86, CS_MODE_64)
        decoder.detail = True
        code = {i.address:i for i in decoder.disasm(sec.data()[off:off+sym["st_size"]], start)}

    base, n, options = z.BitVecs("base count options",64)
    for after_pass in (False, True):
        for empty in (False, True):
            regs = {r:z.BitVec("initial_"+r,64) for r in
                    "rax rbp rbx rcx rdx rsi rdi r8 r9 r10 r11 r12 r13 r14 r15 rsp".split()}
            regs.update(rdi=base, rdx=options, rsi=n)
            cond = [base != 0, base & 3 == 0, z.ULE(n,(2**63-1)//4),
                    z.UGE(base+4*n,base), (options & 8) != 0, (n == 0) == empty]
            if after_pass:
                cond.append(options & 0x380 != 0)
                regs["r8"] = n
                pc = 0x690d0 if rust else 0x2399
            else:
                cond.append(options & 0x380 == 0)
                pc = start
            solver = z.Solver()
            solver.add(*cond)
            assert solver.check() == z.sat
            def require(expr):
                solver.push()
                solver.add(z.Not(expr))
                assert solver.check() == z.unsat
                solver.pop()

            # Stop before the first caller read, or at the verified stack-only epilogue.
            head, done = (0x6912a,0x69325) if rust else (0x249c,0x24c6)
            flags = None
            aliases = dict(eax=("rax",32), edx=("rdx",32), dl=("rdx",8), bp=("rbp",16),
                           r8d=("r8",32), r9d=("r9",32), r10d=("r10",32),
                           r12d=("r12",32), r13d=("r13",32))
            for _ in range(55):
                if pc in (head,done): break
                i = code[pc]
                op, args = i.mnemonic, i.operands
                pc += i.size
                def alias(operand):
                    name = i.reg_name(operand.reg)
                    return aliases.get(name,(name,64))
                def val(operand,width):
                    if operand.type == X86_OP_IMM:
                        return z.BitVecVal(operand.imm,width)
                    assert operand.type == X86_OP_REG
                    r,w = alias(operand)
                    assert width == w
                    return z.Extract(w-1,0,regs[r])
                if op in ("endbr64","push"):
                    # Private frame setup. The epilogues are bound by the newline checker.
                    continue
                if op == "jmp":
                    pc = args[0].imm
                elif op in ("je","jne","jle"):
                    pred = {"je":flags==0,"jne":flags!=0,"jle":flags<=0}[op]
                    solver.push(); solver.add(pred); taken = solver.check(); solver.pop()
                    assert taken in (z.sat,z.unsat)
                    require(pred if taken == z.sat else z.Not(pred))
                    if taken == z.sat: pc = args[0].imm
                elif op == "mov" and args[0].type == X86_OP_MEM:
                    assert rust and i.op_str == "qword ptr [rsp], rcx"
                else:
                    r,w = alias(args[0])
                    a = val(args[0],w)
                    if op == "lea":
                        m = args[1].mem
                        if i.reg_name(m.base) == "rip":
                            result = z.BitVecVal(pc+m.disp,64)
                        else:
                            assert i.op_str == "r11, [rdi + rax*4]"
                            result = regs["rdi"]+4*regs["rax"]
                    elif op == "mov" and args[1].type == X86_OP_MEM:
                        assert rust and i.address in (0x690ec,0x690fe) and i.reg_name(args[1].mem.base)=="rip"
                        result=z.BitVec("table_at_"+str(pc+args[1].mem.disp),64)
                    else:
                        b = val(args[1],w)
                        assert op in ("mov","xor","and","test")
                        result = b if op=="mov" else (a^b if op=="xor" else a&b)
                        if op != "mov": flags = result
                    if op != "test":
                        regs[r] = result if w==64 else (z.ZeroExt(32,result) if w==32 else
                                                        z.Concat(z.Extract(63,w,regs[r]),result))
            assert pc == (done if empty else head)
            require(regs["rax"] == 0)
            require(regs["rdi"] == base)
            if not empty:
                if rust:
                    require(z.And(regs["r8"]==n,regs["r12"]==0,regs["r13"]==0,
                                  z.Extract(15,0,regs["rbp"])==65535))
                else:
                    require(z.And(regs["rcx"]==base,regs["r11"]==base+4*n,
                                  regs["r9"]==0,regs["r10"]==0,z.Extract(31,0,regs["r8"])==0xffffffff))


if __name__ == "__main__":
    if not __debug__: raise RuntimeError("checks require assertions")
    p = argparse.ArgumentParser()
    for name in ("original","candidate","report"): p.add_argument(name,type=Path)
    a=p.parse_args()
    prior=newline_proof(a.original,a.candidate)
    for image,rust in ((a.original,False),(a.candidate,True)): verify(image,rust)
    a.report.write_text(json.dumps(dict(sha256=prior["sha256"], pathsPerImage=4,
        scope="COMPOSE set, at direct entry for nonnegative lengths or after newline/control conversion. "
              "A zero count returns zero without touching caller data. A positive count starts both loops "
              "at input and output index zero, with the same buffer extent, no starter and maximum class -1. "
              "Assumes valid aligned storage and private stack. Composition steps are separate."),indent=2)+"\n")
