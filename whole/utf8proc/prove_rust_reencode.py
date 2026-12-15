"""Symbolically execute one iteration of each pinned Rust AMD64 reencoding loop."""
import argparse
import hashlib
import json
import struct
from pathlib import Path

import z3 as z
from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from capstone.x86 import X86_OP_IMM, X86_OP_MEM, X86_OP_REG
from elftools.elf.elffile import ELFFile

def bv(x, width=64):
    return z.BitVecVal(x, width)

def low(x, width):
    return z.Extract(width-1, 0, x)

def possible(conditions):
    s = z.Solver()
    s.add(*conditions)
    result = s.check()
    if result == z.unknown:
        raise RuntimeError(s.reason_unknown())
    return result == z.sat

ALIASES = {}
for full, dword, byte in (("rax","eax","al"), ("rbx","ebx","bl"), ("rcx","ecx","cl"),
                          ("rdx","edx","dl"), ("rsi","esi","sil"), ("rdi","edi","dil"),
                          ("rbp","ebp","bpl"), *((f"r{i}",f"r{i}d",f"r{i}b") for i in range(8,12))):
    for name, width in ((full,64),(dword,32),(byte,8)):
        ALIASES[name] = full, width


def verify(code, head, exit_pc, marker):
    base, i, written, n = z.BitVecs("base i written n", 64)
    cp = z.BitVec("cp",32)
    sentinel = z.And(marker, cp == -1)
    length = z.If(sentinel,1,z.If(z.ULT(cp,128),1,z.If(z.ULT(cp,2048),2,
                 z.If(z.ULT(cp,65536),3,z.If(z.ULT(cp,0x110000),4,0)))))
    initial = {full:z.BitVec("initial_"+full,64) for full,_ in ALIASES.values()}
    initial.update(rbx=base, rdx=i, rcx=written, rax=n)
    pending = [(head, initial, [z.ULT(i,n), n >= 0], None, [], 0)]
    paths = 0
    while pending:
        pc, regs, cond, flags, stores, reads = pending.pop()
        if reads and pc in (head,exit_pc):
            width = len(stores)
            assert width <= 4 and reads == 1
            match = [length == width, regs["rdx"] == i+1, regs["rcx"] == written+width,
                     regs["rax"] == n, regs["rbx"] == base, (i+1 == n) == (pc == exit_pc)]
            for j in range(width):
                if j == 0:
                    prefix = (0,0,0xc0,0xe0,0xf0)[width]
                    byte = z.If(sentinel,bv(255,8),low(z.LShR(cp,6*(width-1)),8) | prefix)
                else:
                    byte = (low(z.LShR(cp,6*(width-1-j)),8) & 63) | 128
                match.append(z.Or(*[z.And(addr == base+written+j, value == byte)
                                    for addr,value in stores]))
            assert not possible(cond+[z.Not(z.And(*match))]), (hex(pc),width,marker)
            paths += 1
            continue
        ins = code[pc]
        op, args = ins.mnemonic, ins.operands
        next_pc = pc + ins.size
        def reg(r):
            key, width = ALIASES[ins.reg_name(r)]
            return low(regs[key],width)
        def address(arg):
            m = arg.mem
            assert not m.segment and ins.addr_size == 8
            addr = bv(m.disp)
            if m.base: addr += reg(m.base)
            if m.index: addr += reg(m.index)*m.scale
            return addr
        def value(arg):
            if arg.type == X86_OP_REG: return reg(arg.reg)
            assert arg.type == X86_OP_IMM
            return bv(arg.imm,arg.size*8)
        if op == "jmp":
            next_pc = args[0].imm
        elif op in ("je","jne","ja","jae","jb"):
            left,right = flags
            test = {"je":left==right,"jne":left!=right,"ja":z.UGT(left,right),
                    "jae":z.UGE(left,right),"jb":z.ULT(left,right)}[op]
            for target,edge in ((args[0].imm,test),(next_pc,z.Not(test))):
                if possible(cond+[edge]):
                    pending.append((target,regs.copy(),cond+[edge],flags,list(stores),reads))
            continue
        elif op == "cmp":
            flags = value(args[0]),value(args[1])
        elif op == "mov" and args[0].type == X86_OP_MEM:
            assert args[0].size == 1 and reads == 1
            stores.append((address(args[0]),value(args[1])))
        else:
            dst = args[0]
            assert dst.type == X86_OP_REG
            key,width = ALIASES[ins.reg_name(dst.reg)]
            if op == "lea":
                result = low(address(args[1]),width)
            elif op == "mov" and args[1].type == X86_OP_MEM:
                assert reads == 0 and args[1].size == 4
                assert not possible(cond+[address(args[1]) != base+i*4])
                result = cp
                reads += 1
            elif op == "mov":
                result = value(args[1])
            elif op == "inc":
                result = reg(dst.reg)+1
                flags = None
            else:
                a,b = reg(dst.reg),value(args[1])
                if op == "shr":
                    result = z.LShR(a,b.as_long())
                elif op == "or": result = a | b
                elif op == "and": result = a & b
                elif op == "xor": result = a ^ b
                elif op == "add": result = a + b
                else: raise ValueError((hex(pc),op))
                flags = None
            if width == 8: result = z.Concat(z.Extract(63,8,regs[key]),result)
            if width == 32: result = z.ZeroExt(32,result)
            regs[key] = z.simplify(result)
        pending.append((next_pc,regs,cond,flags,stores,reads))
    assert paths >= 10
    return paths


if __name__ == "__main__":
    if not __debug__: raise RuntimeError("checks require assertions")
    cli = argparse.ArgumentParser()
    cli.add_argument("candidate",type=Path)
    cli.add_argument("report",type=Path)
    args = cli.parse_args()
    with args.candidate.open("rb") as stream:
        elf = ELFFile(stream)
        assert elf["e_machine"] == "EM_X86_64" and elf.elfclass == 64 and elf.little_endian
        sym, = elf.get_section_by_name(".dynsym").get_symbol_by_name("utf8proc_reencode")
        start,size = sym["st_value"],sym["st_size"]
        seg, = [s for s in elf.iter_segments() if s["p_type"]=="PT_LOAD" and s["p_flags"]==5
                and 0 <= start-s["p_vaddr"] <= s["p_filesz"]-size]
        stream.seek(seg["p_offset"]+start-seg["p_vaddr"])
        body = stream.read(size)
        # One ABI-preserving normalization call with the unmodified arguments.
        assert body[:10] == bytes.fromhex("55 53 50 89 d5 48 89 fb ff 15")
        slot = start + 14 + struct.unpack_from("<i", body, 10)[0]
        relocs = elf.get_section_by_name(".rela.dyn")
        rel, = [r for r in relocs.iter_relocations() if r["r_offset"] == slot]
        target = elf.get_section(relocs["sh_link"]).get_symbol(rel["r_info_sym"])
        assert rel["r_info_type"] == 6 and rel["r_addend"] == 0
        assert target.name == "utf8proc_normalize_utf32" and isinstance(target["st_shndx"],int)
        # Negative return exits directly. Zero writes the terminator at base.
        # Positive lengths initialize both counters and select by option bit 11.
        assert body[14:0x30] == bytes.fromhex(
            "48 85 c0 0f 88 0a 02 00 00 0f 84 09 02 00 00 31 c9 31 d2 "
            "f7 c5 00 08 00 00 0f 85 15 01 00 00 0f 1f 00")
        assert body[0x221:] == bytes.fromhex(
            "48 89 c1 eb 06 31 c9 c6 04 0b 00 48 89 c8 48 83 c4 08 5b 5d c3")
    decoder = Cs(CS_ARCH_X86,CS_MODE_64)
    decoder.detail = True
    code = {ins.address:ins for ins in decoder.disasm(body,start)}
    paths = {mode:verify(code,start+off,start+0x228,marker) for mode,off,marker in
             (("plain",0x30,False),("marker",0x142,True))}
    args.report.write_text(json.dumps(dict(candidateSha256=hashlib.sha256(args.candidate.read_bytes()).hexdigest(),
        paths=paths, scope="One iteration from each Rust loop head, with arbitrary signed 32-bit word, "
        "cursor offsets and base. Compares every output address and byte, cursor increments and exit "
        "decision with UTF-8 including the optional -1 marker. The checked entry initializes the counters after normalization and the exit appends the terminator or propagates a negative normalization return."),
        indent=2)+"\n")
