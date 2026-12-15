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
# The direct calls in C and indirect calls in Rust use the same ABI.
# Exact branch displacements also bind each predicate to its cleanup path.
C_MAP_CUSTOM = """
f3 0f 1e fa 41 57 41 56 49 89 d6 41 55 4d 89 cd 41 54 4d 89 c4 55 53
89 cb 48 83 ec 20 48 c7 02 00 00 00 00 31 d2 41 51 4d 89 c1 41 89 c8
31 c9 48 89 74 24 18 48 89 7c 24 10 e8 DECOMP 59 5e 48 89 c5 48 85 c0
78 6f 48 8d 3c 85 01 00 00 00 e8 MALLOC 49 89 c7 48 85 c0 0f 84 a1 00 00 00
48 83 ec 08 48 89 c2 4d 89 e1 41 89 d8 41 55 48 8b 74 24 18 48 89 e9
48 8b 7c 24 10 e8 DECOMP 48 89 c6 58 5a 48 85 f6 78 43 48 39 f5 7c 60
89 da 4c 89 ff e8 ENCODE 48 89 c5 48 85 c0 78 44 48 8d 70 01 4c 89 ff
e8 REALLOC 48 85 c0 74 54 49 89 06 48 83 c4 18 48 89 e8 5b 5d 41 5c
41 5d 41 5e 41 5f c3 66 0f 1f 44 00 00 4c 89 ff 48 89 34 24 e8 FREE
48 8b 2c 24 eb d6 66 0f 1f 44 00 00 4c 89 ff e8 FREE eb c6 4c 89 ff
48 c7 c5 fe ff ff ff e8 FREE eb b5 48 83 cd ff eb af 4c 89 f8 eb a7
"""
RUST_MAP_CUSTOM = """
55 41 57 41 56 41 55 41 54 53 48 83 ec 18 4d 89 cc 4d 89 c7 41 89 c8
49 89 f5 48 89 fd 48 89 54 24 10 48 c7 02 00 00 00 00 4c 89 0c 24
31 d2 31 c9 44 89 44 24 0c 4d 89 f9 ff 15 DECOMP 48 89 c3 48 85 c0
0f 88 a3 00 00 00 48 8d 3c 9d 01 00 00 00 ff 15 MALLOC 48 85 c0 74 3f
49 89 c6 4c 89 24 24 48 89 ef 4c 89 ee 48 89 c2 48 89 d9 8b 6c 24 0c
41 89 e8 4d 89 f9 ff 15 DECOMP 48 85 c0 78 5c 48 39 d8 76 1b 4c 89 f7
ff 15 FREE 48 c7 c0 fe ff ff ff eb 54 48 c7 c0 ff ff ff ff eb 4b 4c 89 f7
48 89 c6 89 ea ff 15 ENCODE 48 85 c0 78 29 48 89 c6 48 ff c6 4c 89 f7
48 89 c3 ff 15 REALLOC 48 89 c1 48 89 d8 48 85 c9 4c 0f 45 f1
48 8b 4c 24 10 4c 89 31 eb 0f 4c 89 f7 48 89 c3 ff 15 FREE 48 89 d8
48 83 c4 18 5b 41 5c 41 5d 41 5e 41 5f 5d c3
"""
TARGETS = {"DECOMP": "utf8proc_decompose_custom", "ENCODE": "utf8proc_reencode",
           "MALLOC": "malloc", "REALLOC": "realloc","MAP": "utf8proc_map", "CUSTOM": "utf8proc_map_custom",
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
        def call_target(displacement, name):
            dest = displacement + 4 + struct.unpack("<i", code(displacement, 4))[0]
            if not rust:
                assert code(dest, 6) == bytes.fromhex("f3 0f 1e fa ff 25")
                dest += 10 + struct.unpack("<i", code(dest+6, 4))[0]
            rel = slots[dest]
            target = symbols.get_symbol(rel["r_info_sym"])
            assert rel["r_info_type"] == (6 if rust else 7) and rel["r_addend"] == 0
            assert target.name == name
            assert (target["st_shndx"] == "SHN_UNDEF") == (not name.startswith("utf8proc_"))

        # Tie the outer loop to the specific public functions used as
        # prerequisites. Rust inlines iterate; C calls it in both modes.
        outer, = symbols.get_symbol_by_name("utf8proc_decompose_custom")
        edges = ([(0x68cdb, "ff15", "utf8proc_decompose_char")] if rust else
                 [(0x20d2, "e8", "utf8proc_iterate"), (0x215e, "e8", "utf8proc_iterate"),
                  (0x211a, "e8", "utf8proc_decompose_char")])
        for address, hex_opcode, target in edges:
            opcode = bytes.fromhex(hex_opcode)
            assert outer["st_value"] <= address <= outer["st_value"] + outer["st_size"] - len(opcode) - 4
            assert code(address, len(opcode)) == opcode
            call_target(address + len(opcode), target)

        entries = dict.fromkeys(OPTIONS, RUST_ENTRY if rust else C_ENTRY)
        entries["map_custom"] = RUST_MAP_CUSTOM if rust else C_MAP_CUSTOM
        entries["map"] = ("45 31 c0 45 31 c9 ff 25 CUSTOM" if rust else
                          "f3 0f 1e fa 45 31 c9 45 31 c0 e9 CUSTOM")
        entries["decompose"] = ("50 48 c7 04 24 00 00 00 00 45 31 c9 ff 15 DECOMP 59 c3" if rust else
                                "f3 0f 1e fa 48 83 ec 10 45 31 c9 6a 00 e8 DECOMP 48 83 c4 18 c3")
        entries["free"] = "ff 25 FREE" if rust else "f3 0f 1e fa e9 FREE"
        for name, template in entries.items():
            sym, = symbols.get_symbol_by_name("utf8proc_" + name)
            assert sym["st_info"]["type"] == "STT_FUNC"
            pc = sym["st_value"]
            for token in template.split():
                if token in TARGETS:
                    call_target(pc, TARGETS[token])
                    pc += 4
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
        decompose="Both decompose wrappers preserve all five caller arguments, pass NULL for "
                  "callback and context, call the local decompose_custom and return its full result. "
                  "The two C iterate calls and both providers' decompose_char calls resolve locally.",
        mapCustom="Conditional on equivalent decompose_custom and reencode effects, ABI-preserving "
                  "calls and corresponding allocator outcomes, both controllers clear the output "
                  "before sizing, issue identical calls and forward all seven decomposition arguments. "
                  "For a nonnegative sizing result s the first allocation requests 4*s+1 modulo "
                  "2^64. Both reject a negative second return before comparing it with s, making "
                  "the following signed and unsigned order tests equivalent. Excess length frees "
                  "and returns -2. Allocation failure returns -1. Negative callee results propagate "
                  "and an existing allocation is freed. On success both request encoded length+1 "
                  "and publish the resized pointer or the original on shrink failure.",
        domain="SysV AMD64, local library binding, common libc allocator and intact stack. "
               "Both map wrappers forward all four arguments and append NULL callback and context. "
               "All five convenience entries pass the input pointer, zero length and listed options, "
               "and return the pointer written by map_custom. Their equivalence is conditional on "
               "equivalent map_custom effects including initialization of the output slot. "
               "Both free entries tail-call libc free with the unchanged pointer."),indent=2)+"\n")
