"""Lift the fixed-address encode_char proof by checking destination uses in each ELF."""
import argparse
import hashlib
import json
from pathlib import Path

from capstone import Cs, CS_ARCH_X86, CS_MODE_64, CS_AC_WRITE, CS_GRP_JUMP
from capstone.x86 import X86_OP_REG, X86_OP_IMM, X86_OP_MEM
from elftools.elf.elffile import ELFFile


def check(path):
    with path.open("rb") as stream:
        elf = ELFFile(stream)
        symbol, = elf.get_section_by_name(".dynsym").get_symbol_by_name("utf8proc_encode_char")
        section = elf.get_section(symbol["st_shndx"])
        start, size = symbol["st_value"], symbol["st_size"]
        stream.seek(section["sh_offset"] + start-section["sh_addr"])
        decoder = Cs(CS_ARCH_X86, CS_MODE_64)
        decoder.detail = True
        instructions = list(decoder.disasm(stream.read(size), start))
        starts = {i.address for i in instructions}
        if not instructions or sum(i.size for i in instructions) != size:
            raise ValueError("incomplete function decoding")
        aliases = {"rsi", "esi", "si", "sil"}
        # Only ordinary, unaligned stores may depend on the destination.
        allowed = {"add","and","cmp","endbr64","lea","mov","movd","movzx","nop","or",
                   "paddb","ret","sar","shl","shr","sub","test","xor"}
        stores = []
        for ins in instructions:
            operands = ins.operands
            if ins.group(CS_GRP_JUMP):
                if len(operands) != 1 or operands[0].type != X86_OP_IMM or operands[0].imm not in starts:
                    raise ValueError(f"nonlocal jump at {ins.address:x}")
            elif ins.mnemonic not in allowed:
                raise ValueError(f"unexpected instruction {ins.mnemonic}")
            if ins.mnemonic not in ("jmp","ret") and ins.address + ins.size not in starts:
                raise ValueError("fallthrough escapes function")
            reads, writes = ins.regs_access()
            if aliases.intersection(ins.reg_name(r) for r in writes):
                raise ValueError("destination register modified")
            destination_store = False
            for idx, op in enumerate(operands):
                if op.type == X86_OP_REG and ins.reg_name(op.reg) in aliases:
                    raise ValueError("destination consumed as data")
                if op.type != X86_OP_MEM: continue
                base, index = ins.reg_name(op.mem.base), ins.reg_name(op.mem.index)
                if index in aliases or op.mem.segment:
                    raise ValueError("unexpected indexed or segmented destination")
                if base == "rsi":
                    if (idx != 0 or ins.mnemonic not in ("mov","movd") or op.access != CS_AC_WRITE
                            or index not in (None,"rax") or op.mem.scale != 1 or op.size not in (1,4)):
                        raise ValueError("unexpected caller access")
                    stores.append(dict(pc=hex(ins.address), bytes=op.size, index=index, offset=op.mem.disp))
                    destination_store = True
                elif ins.mnemonic not in ("lea","nop"):
                    addr = ins.address + ins.size + op.mem.disp
                    if (base != "rip" or index or op.access & CS_AC_WRITE or not any(
                        s["p_type"] == "PT_LOAD" and s["p_flags"] == 4 and
                        0 <= addr-s["p_vaddr"] <= s["p_filesz"]-op.size for s in elf.iter_segments())):
                        raise ValueError("unexpected non-destination memory access")
            if bool(aliases.intersection(ins.reg_name(r) for r in reads)) != destination_store:
                raise ValueError("unaccounted destination use")
        if not stores: raise ValueError("missing destination writes")
        return stores


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    for arg in ("original","candidate","fixed_proof","report"):
        cli.add_argument(arg,type=Path)
    a = cli.parse_args()
    proof_bytes = a.fixed_proof.read_bytes()
    proof = json.loads(proof_bytes)
    result = proof["functions"]["utf8proc_encode_char"]
    if result["uncoveredInputs"] != "unsat" or result["differentResult"] != "unsat":
        raise ValueError("missing fixed-address equivalence result")
    stores = {}
    for side, path in (("original",a.original),("candidate",a.candidate)):
        if hashlib.sha256(path.read_bytes()).hexdigest() != proof[side+"Sha256"]:
            raise ValueError("ELF differs from fixed-address proof")
        stores[side] = check(path)
    a.report.write_text(json.dumps(dict(fixedProofSha256=hashlib.sha256(proof_bytes).hexdigest(),
        stores=stores, scope="Every valid writable four-byte destination, with a nonwrapping end, "
        "disjoint from the private return stack and immutable image storage. The address is preserved "
        "in RSI and used only as a base of ordinary unaligned stores. Their offsets, stored values, "
        "branch decisions and return value are independent of that base. The linked release proof "
        "compares the signed return and all four resulting bytes for arbitrary initial bytes and code points."),
        indent=2)+"\n")
