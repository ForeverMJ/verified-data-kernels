"""Verify AMD64 normalization wrappers and allocator forwarding in the shipped ELF pair."""
import argparse
import hashlib
import json
import struct
from pathlib import Path

from elftools.elf.elffile import ELFFile

OPTIONS = {"NFC": 11, "NFD": 19, "NFKC": 15, "NFKD": 23, "NFKC_Casefold": 1071}
C_ENTRY = """
f3 0f 1e fa 48 83 ec 18 b9 OPTIONS 31 f6 64 48 8b 04 25 28 00 00 00
48 89 44 24 08 31 c0 48 89 e2 e8 MAP 48 8b 04 24 48 8b 54 24 08
64 48 2b 14 25 28 00 00 00 75 05 48 83 c4 18 c3 e8 FAIL
"""
RUST_ENTRY = """
50 48 89 e2 31 f6 b9 OPTIONS 45 31 c0 45 31 c9 ff 15 CUSTOM 48 8b 04 24 59 c3
"""
TARGETS = {"MAP": "utf8proc_map", "CUSTOM": "utf8proc_map_custom",
           "FAIL": "__stack_chk_fail", "FREE": "free"}


def inspect(path, rust):
    with path.open("rb") as stream:
        elf = ELFFile(stream)
        assert elf.elfclass == 64 and elf.little_endian and elf["e_machine"] == "EM_X86_64"
        segments = list(elf.iter_segments())

        def code(addr, n):
            seg, = [s for s in segments if s["p_type"] == "PT_LOAD" and s["p_flags"] == 5
                    and 0 <= addr-s["p_vaddr"] <= s["p_filesz"]-n]
            stream.seek(seg["p_offset"] + addr - seg["p_vaddr"])
            return stream.read(n)

        relocs = elf.get_section_by_name(".rela.dyn" if rust else ".rela.plt")
        slots = {r["r_offset"]:r for r in relocs.iter_relocations()}
        symbols = elf.get_section(relocs["sh_link"])
        entries = dict.fromkeys(OPTIONS, RUST_ENTRY if rust else C_ENTRY)
        entries["map"] = ("45 31 c0 45 31 c9 ff 25 CUSTOM" if rust else
                          "f3 0f 1e fa 45 31 c9 45 31 c0 e9 CUSTOM")
        entries["free"] = "ff 25 FREE" if rust else "f3 0f 1e fa e9 FREE"
        for name, template in entries.items():
            sym, = symbols.get_symbol_by_name("utf8proc_" + name)
            assert sym["st_info"]["type"] == "STT_FUNC"
            pc = sym["st_value"]
            for token in template.split():
                if token in TARGETS:
                    dest = pc + 4 + struct.unpack("<i", code(pc, 4))[0]
                    pc += 4
                    if not rust:
                        assert code(dest, 6) == bytes.fromhex("f3 0f 1e fa ff 25")
                        dest += 10 + struct.unpack("<i", code(dest+6, 4))[0]
                    rel = slots[dest]
                    target = symbols.get_symbol(rel["r_info_sym"])
                    assert rel["r_info_type"] == (6 if rust else 7) and rel["r_addend"] == 0
                    assert target.name == TARGETS[token]
                    assert (target["st_shndx"] == "SHN_UNDEF") == (token in ("FREE", "FAIL"))
                else:
                    value = struct.pack("<I", OPTIONS[name]) if token == "OPTIONS" else bytes.fromhex(token)
                    assert code(pc, len(value)) == value, (name, hex(pc))
                    pc += len(value)
            assert pc == sym["st_value"] + sym["st_size"]


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require assertions")
    cli = argparse.ArgumentParser()
    for arg in ("original", "candidate", "report"):
        cli.add_argument(arg, type=Path)
    args = cli.parse_args()
    inspect(args.original, False)
    inspect(args.candidate, True)
    hashes = {k:hashlib.sha256(getattr(args,k).read_bytes()).hexdigest() for k in ("original","candidate")}
    args.report.write_text(json.dumps(dict(sha256=hashes, options=OPTIONS,
        domain="SysV AMD64, local library binding, common libc allocator and intact stack. "
               "Both map wrappers forward all four arguments and append NULL callback and context. "
               "All five convenience entries pass the input pointer, zero length and listed options, "
               "and return the pointer written by map_custom. Their equivalence is conditional on "
               "equivalent map_custom effects including initialization of the output slot. "
               "Both free entries tail-call libc free with the unchanged pointer."),indent=2)+"\n")
