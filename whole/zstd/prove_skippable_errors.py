"""Execute the writeSkippableFrame validation and error exits with symbolic ABI arguments."""
import argparse
import hashlib
import json
import struct
from pathlib import Path

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from elftools.elf.elffile import ELFFile
import z3 as z

from prove_frame_magic import impossible


def check_copy_path(path, pc, rust):
    # Audited from header construction through RET, including the Rust empty
    # copy exit. Only RBX (the result length) must survive the memcpy call.
    pattern = ("""4181c8502a4d18 448907 894f04 4885c9 7415 4883c708 4889d6 4889ca
                  ff15509c0f00 4889d8 5b c3 b808000000 5b c3""" if rust else
               """4181c0502a4d18 894f04 4889d6 4883c708 448947f8 4889ca
                  e8a6b2feff 4889d8 5b c3""")
    body = bytes.fromhex(pattern)
    with path.open("rb") as f:
        elf = ELFFile(f)
        def read(address, size):
            offset, = elf.address_offsets(address, size)
            f.seek(offset)
            return f.read(size)
        assert read(pc, len(body)) == body
        if rust:
            end = body.index(bytes.fromhex("ff15509c0f00")) + 6
            slot = pc + end + struct.unpack_from("<i", body, end - 4)[0]
        else:
            end = body.index(bytes.fromhex("e8a6b2feff")) + 5
            plt = pc + end + struct.unpack_from("<i", body, end - 4)[0]
            stub = read(plt, 10)
            assert stub[:6] == bytes.fromhex("f30f1efa ff25")
            slot = plt + 10 + struct.unpack_from("<i", stub, 6)[0]
        relocations = elf.get_section_by_name(".rela.dyn" if rust else ".rela.plt")
        reloc, = (r for r in relocations.iter_relocations() if r["r_offset"] == slot)
        symbol = elf.get_section(relocations["sh_link"]).get_symbol(reloc["r_info_sym"])
        assert reloc["r_info_type"] == (6 if rust else 7) and reloc["r_addend"] == 0
        assert symbol.name == "memcpy" and symbol["st_shndx"] == "SHN_UNDEF"


def verify(path, rust):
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
            assert depth == 1 and (op == "or") == rust
            check_copy_path(path, pc, rust)
            impossible(z.And(guard, z.Or(expected != 0, regs["rbx"] != n + 8,
                                         variant + 0x184d2a50 != (variant | 0x184d2a50))))
            # Both stores precede memcpy. Their disjoint four-byte ranges
            # commute even if the later source lies inside the eight-byte header.
            offset = z.BitVec("header_offset", 64)
            impossible(z.And(z.ULT(offset, 4), z.ULT(offset - 4, 4)))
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
    result = {name:verify(path, name == "candidate") for name,path in (("original",args.original), ("candidate",args.candidate))}
    args.report.write_text(json.dumps(dict(paths=result,
        originalSha256=hashlib.sha256(args.original.read_bytes()).hexdigest(),
        candidateSha256=hashlib.sha256(args.candidate.read_bytes()).hexdigest(),
        scope="Linux AMD64, all source sizes, destination capacities and unsigned variants. "
              "Exact return on each rejected call, including size_t addition wrap. Only private stack "
              "traffic on rejection. Success uses hand-audited instruction summaries: equal little-endian "
              "magic and size stores before copying source bytes to destination+8, and equal total returned. "
              "Assumes valid nonwrapping storage, standard memcpy on disjoint payload copy ranges, no "
              "interposition, and an unobservable zero-byte copy. Input may alias the frame header."),
        indent=2)+"\n")
