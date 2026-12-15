"""Execute the pinned scalar encoder with a symbolic input word and destination bytes."""
import struct

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from capstone.x86 import X86_OP_IMM, X86_OP_MEM, X86_OP_REG
from elftools.elf.elffile import ELFFile
import z3 as z


def verify(image):
    with image.open("rb") as f:
        elf = ELFFile(f)
        def read(addr, size, flags):
            segment, = [s for s in elf.iter_segments() if s["p_type"]=="PT_LOAD" and s["p_flags"]==flags
                        and 0<=addr-s["p_vaddr"]<=s["p_filesz"]-size]
            f.seek(segment["p_offset"]+addr-segment["p_vaddr"])
            return f.read(size)
        sym, = elf.get_section_by_name(".dynsym").get_symbol_by_name("utf8proc_encode_char")
        start = sym["st_value"]
        decoder = Cs(CS_ARCH_X86, CS_MODE_64)
        decoder.detail = True
        code = {i.address:i for i in decoder.disasm(read(start,sym["st_size"],5),start)}
        cp = z.BitVec("codepoint",32)
        prior = [z.BitVec(f"destination_{n}",8) for n in range(4)]
        width = z.If(z.ULT(cp,128),1,z.If(z.ULT(cp,2048),2,z.If(z.ULT(cp,65536),3,
                     z.If(z.ULT(cp,0x110000),4,0))))
        pending = [(start,{"edi":cp},prior,[],None)]
        guards = []
        while pending:
            pc, regs, out, conditions, flags = pending.pop()
            i = code[pc]
            op, args = i.mnemonic, i.operands
            next_pc = pc+i.size
            def value(a):
                if a.type == X86_OP_IMM: return z.BitVecVal(a.imm,32)
                assert a.type == X86_OP_REG
                name = i.reg_name(a.reg)
                if name in ("dil","al","dl"):
                    return z.Extract(7,0,regs[{"dil":"edi","al":"eax","dl":"edx"}[name]])
                return regs[name]
            if op == "ret":
                expected = list(prior)
                for n in range(1,5):
                    for k in range(n):
                        part=z.Extract(7,0,z.LShR(cp,6*(n-1-k)))
                        byte=part|(0,0,192,224,240)[n] if k==0 else (part&63)|128
                        expected[k]=z.If(width==n,byte,expected[k])
                solver=z.Solver()
                solver.add(*conditions)
                assert solver.check()==z.sat
                solver.add(z.Or(z.BV2Int(regs["eax"])!=width,*[a!=b for a,b in zip(expected,out)]))
                assert solver.check()==z.unsat
                guards.append(z.And(*conditions))
                continue
            if op in ("js","jle"):
                left,right=flags
                edge=left<0 if op=="js" else left<=right
                for target,guard in ((args[0].imm,edge),(next_pc,z.Not(edge))):
                    pending.append((target,regs.copy(),list(out),conditions+[guard],None))
                continue
            if op in ("test","cmp"):
                flags=value(args[0]),value(args[1])
                if op=="test": assert args[0].reg==args[1].reg
            elif op in ("mov","movd") and args[0].type==X86_OP_MEM:
                dest=args[0].mem
                assert i.reg_name(dest.base)=="rsi" and not dest.segment and not dest.index and i.addr_size==8
                data=value(args[1]); n=args[0].size
                assert data.size()==8*n and 0<=dest.disp<=4-n
                for k in range(n): out[dest.disp+k]=z.Extract(8*k+7,8*k,data)
            elif op!="endbr64":
                dst=i.reg_name(args[0].reg)
                if op=="movd" and args[1].type==X86_OP_MEM:
                    m=args[1].mem
                    assert i.reg_name(m.base)=="rip" and not m.index and not m.segment
                    result=z.BitVecVal(struct.unpack("<I",read(next_pc+m.disp,4,4))[0],32)
                elif op in ("mov","movd"): result=value(args[1])
                elif op=="movzx": result=z.ZeroExt(24,value(args[1]))
                elif op=="xor" and args[0].reg==args[1].reg: result=z.BitVecVal(0,32)
                else:
                    a,b=regs[dst],value(args[1])
                    if op=="paddb":
                        result=z.Concat(*[z.Extract(k+7,k,a)+z.Extract(k+7,k,b) for k in (24,16,8,0)])
                    else:
                        result={"sar":lambda:a>>b,"shl":lambda:a<<b,"and":lambda:a&b,
                                "or":lambda:a|b,"add":lambda:a+b,"sub":lambda:a-b}[op]()
                regs[dst]=result
            pending.append((next_pc,regs,out,conditions,flags))
        solver=z.Solver()
        solver.add(z.Not(z.PbEq([(g,1) for g in guards],1)))
        assert solver.check()==z.unsat
        return len(guards)
