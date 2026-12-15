"""Transfer self-contained AMD64 function bodies between the two pinned Rust builds."""
import argparse
import hashlib
import json
from pathlib import Path

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from capstone.x86 import X86_OP_IMM, X86_OP_MEM, X86_REG_RIP, X86_REG_EIP
from elftools.elf.elffile import ELFFile

BRANCHES = set("ja jae jb jbe je jne jmp".split())
LOCAL = set(("add and bswap cmovne cmp dec imul inc lea mov movabs movsx movups movzx "
             "neg nop not or pop push rol sbb seta sete shl shr sub test xor xorps").split())


def exported_code(path):
    functions = {}
    with path.open("rb") as stream:
        elf = ELFFile(stream)
        assert elf["e_machine"] == "EM_X86_64" and elf.little_endian and elf.elfclass == 64
        for tag in elf.get_section_by_name(".dynamic").iter_tags():
            assert tag.entry.d_tag != "DT_TEXTREL"
            if tag.entry.d_tag == "DT_FLAGS":
                assert not tag.entry.d_val & 4
        segments = [s for s in elf.iter_segments() if s["p_type"] == "PT_LOAD" and s["p_flags"] == 5]
        for sym in elf.get_section_by_name(".dynsym").iter_symbols():
            if not sym.name.startswith("XXH") or sym["st_info"]["type"] != "STT_FUNC":
                continue
            start, size = sym["st_value"], sym["st_size"]
            seg, = [s for s in segments if size and 0 <= start-s["p_vaddr"] <= s["p_filesz"]-size]
            stream.seek(seg["p_offset"] + start - seg["p_vaddr"])
            functions[sym.name] = start, stream.read(size)
    return functions


def self_contained(raw):
    decoder = Cs(CS_ARCH_X86, CS_MODE_64)
    decoder.detail = True
    code = {i.address: i for i in decoder.disasm(raw, 0)}
    if sum(i.size for i in code.values()) != len(raw):
        return False
    for pc, ins in code.items():
        if ins.mnemonic == "ret" and not ins.operands:
            continue
        if ins.mnemonic in BRANCHES:
            target, = ins.operands
            if target.type != X86_OP_IMM or target.imm not in code:
                return False
        elif ins.mnemonic not in LOCAL:
            return False
        # Multi-byte NOPs have an encoded addressing operand but perform no load.
        for operand in ins.operands:
            if ins.mnemonic != "nop" and operand.type == X86_OP_MEM and (operand.mem.base in (X86_REG_RIP, X86_REG_EIP)
                                               or not (operand.mem.base or operand.mem.index)
                                               or operand.mem.segment):
                return False
        if ins.mnemonic != "jmp" and pc + ins.size not in code:
            return False
    return True


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require assertions")
    cli = argparse.ArgumentParser()
    for arg in ("prior", "repaired", "report"):
        cli.add_argument(arg, type=Path)
    args = cli.parse_args()
    hashes = {side: hashlib.sha256(getattr(args, side).read_bytes()).hexdigest()
              for side in ("prior", "repaired")}
    assert hashes == dict(prior="f4e2135ad386f4f74637ecb62ba9f013cf951239ee8237a8bf4ec24fec191bf0",
                          repaired="c181daf053e61d940dde41712063336d959dfc058d11b3d5f3904f27e03231d9")
    old, new = exported_code(args.prior), exported_code(args.repaired)
    assert old.keys() == new.keys() and len(old) == 49
    results = {}
    for name, (start, raw) in sorted(old.items()):
        new_start, new_raw = new[name]
        if raw == new_raw and self_contained(raw):
            results[name] = dict(priorEntry=hex(start), repairedEntry=hex(new_start),
                                 size=len(raw), codeSha256=hashlib.sha256(raw).hexdigest())
    args.report.write_text(json.dumps(dict(sha256=hashes, functions=results,
        domain="Pinned Linux AMD64 System V binaries, ordinary valid calls with corresponding "
               "entry registers, caller memory and return frame; data separate from both images, "
               "unmodified executable mappings. Instruction and exception addresses, timing and "
               "asynchronous observation excluded.",
        result="Identical instruction bytes at corresponding offsets. All branches stay inside the "
               "function, no calls or image-relative data references. Instruction steps preserve the "
               "same registers, flags and memory at matching offsets through return. Prior C/Rust "
               "results transfer for the listed entries within each prior result's input domain."),
        indent=2) + "\n")
