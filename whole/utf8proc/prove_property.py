"""Certify utf8proc_get_property's address calculation and every referenced table byte."""
import argparse
import hashlib
import json
import struct
from pathlib import Path

from elftools.elf.elffile import ELFFile

# Each named token denotes a RIP-relative disp32. All instructions, branch
# displacements and immediates on reachable paths must match. The C fast
# path computes stage1[cp>>8] + (cp&255), indexes stage2, then scales by 24.
C_LOOKUP = """
f3 0f 1e fa 48 8d 05 properties 81 ff ff ff 10 00 77 2f
89 fa 48 8d 0d stage1 40 0f b6 ff c1 fa 08 48 63 d2 0f b7 14 51
48 8d 0d stage2 01 fa 48 63 d2 0f b7 14 51 48 8d 14 52 48 8d 04 d0 c3
"""
# Rust uses unsigned comparisons and GOT loads. The two panic edges are
# unreachable once the stage bounds below are checked. Out-of-range inputs
# jump to xor edi,edi and return the first record, as does the C ja to ret.
RUST_LOOKUP = """
50 81 ff 00 00 11 00 73 42 89 f8 c1 e8 08 48 8b 0d stage1
0f b7 04 41 40 0f b6 ff 48 01 c7 48 81 ff 00 b9 00 00 73 34
48 8b 05 stage2 0f b7 3c 78 48 81 ff 6b 21 00 00 72 10
48 8d 15 panic_location be 6b 21 00 00 eb 1e 31 ff 48 8d 04 7f
c1 e0 03 48 03 05 properties 59 c3
"""
SIZES = {"stage1": 0x1100 * 2, "stage2": 0xb900 * 2, "properties": 0x216b * 24}


def tables(path, rust):
    with path.open("rb") as stream:
        elf = ELFFile(stream)
        assert elf["e_machine"] == "EM_X86_64" and elf.little_endian and elf.elfclass == 64
        symbol, = elf.get_section_by_name(".dynsym").get_symbol_by_name("utf8proc_get_property")
        assert symbol["st_info"]["type"] == "STT_FUNC"
        segments = list(elf.iter_segments())

        def read(addr, size, executable=False):
            seg, = [s for s in segments if s["p_type"] == "PT_LOAD" and
                    0 <= addr-s["p_vaddr"] <= s["p_filesz"]-size]
            assert seg["p_flags"] & 4 and not seg["p_flags"] & 2
            assert not executable or seg["p_flags"] & 1
            stream.seek(seg["p_offset"] + addr - seg["p_vaddr"])
            return stream.read(size)

        pc = symbol["st_value"]
        destinations = {}
        for token in (RUST_LOOKUP if rust else C_LOOKUP).split():
            if len(token) == 2:
                assert read(pc, 1, True) == bytes.fromhex(token), hex(pc)
                pc += 1
            else:
                disp, = struct.unpack("<i", read(pc, 4, True))
                pc += 4
                destinations[token] = pc + disp
        assert pc <= symbol["st_value"] + symbol["st_size"]
        if rust:
            relocs = list(elf.get_section_by_name(".rela.dyn").iter_relocations())
            for name in SIZES:
                slot = destinations[name]
                assert any(s["p_type"] == "PT_GNU_RELRO" and
                           0 <= slot-s["p_vaddr"] <= s["p_memsz"]-8 for s in segments)
                r, = [r for r in relocs if r["r_offset"] == slot]
                assert r["r_info_type"] == 8 and r["r_info_sym"] == 0
                destinations[name] = r["r_addend"]
        assert destinations["properties"] % 4 == 0
        return {k: read(destinations[k], n) for k,n in SIZES.items()}


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require Python assertions")
    cli = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        cli.add_argument(key, type=Path)
    args = cli.parse_args()
    original, candidate = tables(args.original, False), tables(args.candidate, True)
    assert original == candidate
    first = struct.unpack("<4352H", original["stage1"])
    second = struct.unpack("<47360H", original["stage2"])
    assert max(first) + 255 < len(second)
    assert max(second) < len(original["properties"]) // 24
    args.report.write_text(json.dumps(dict(
        sha256={k:hashlib.sha256(getattr(args,k).read_bytes()).hexdigest() for k in ("original","candidate")},
        tables={k:dict(bytes=len(v), sha256=hashlib.sha256(v).hexdigest()) for k,v in original.items()},
        maxStage1=max(first), maxStage2=max(second), recordBytes=24, propertyRecords=8555,
        domain="All 2^32 argument bit patterns in EDI; unmodified pinned Linux AMD64 images and "
               "normal dynamic relocations. In-range code points select the same table index. "
               "All other values select record zero. Every byte of every record agrees, including "
               "padding; returned addresses preserve equality and relative offsets within each provider."
    ), indent=2)+"\n")
