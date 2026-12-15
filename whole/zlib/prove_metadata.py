"""Certify the pinned AMD64 version, compile flags, error strings and public CRC table."""
import argparse
import hashlib
import json
from pathlib import Path
from struct import unpack

from elftools.elf.elffile import ELFFile


def inspect(path, rust):
    with path.open("rb") as stream:
        elf = ELFFile(stream)
        assert elf.elfclass == 64 and elf.little_endian and elf["e_machine"] == "EM_X86_64"
        segments = list(elf.iter_segments())
        reloc = {r["r_offset"]:r for r in elf.get_section_by_name(".rela.dyn").iter_relocations()}

        def read(addr, n, code=False):
            seg, = [s for s in segments if s["p_type"] == "PT_LOAD"
                    and 0 <= addr - s["p_vaddr"] <= s["p_filesz"] - n]
            assert seg["p_flags"] & 4 and not seg["p_flags"] & 2
            assert not code or seg["p_flags"] & 1
            stream.seek(seg["p_offset"] + addr - seg["p_vaddr"])
            return stream.read(n)

        def pointer(slot):
            assert any(s["p_type"] == "PT_GNU_RELRO" and
                       0 <= slot-s["p_vaddr"] <= s["p_memsz"]-8 for s in segments)
            r = reloc[slot]
            assert r["r_info_type"] == 8 and r["r_info_sym"] == 0
            return r["r_addend"]

        def entry(name):
            sym, = elf.get_section_by_name(".dynsym").get_symbol_by_name(name)
            assert sym["st_info"]["type"] == "STT_FUNC"
            return sym["st_value"]

        def match(pc, pattern):
            if read(pc, 4, True) == bytes.fromhex("f3 0f 1e fa"):
                pc += 4
            targets = {}
            for token in pattern.split():
                if len(token) == 2:
                    assert read(pc, 1, True) == bytes.fromhex(token), (hex(pc), token)
                    pc += 1
                else:
                    disp, = unpack("<i", read(pc, 4, True))
                    pc += 4
                    targets[token] = pc + disp
            return targets

        def string(addr):
            result = bytearray()
            while (ch := read(addr + len(result), 1)) != b"\x00":
                result.extend(ch)
            return result.decode("ascii")

        crc_addr = match(entry("get_crc_table"), "48 8d 05 address c3")["address"]
        assert crc_addr % 4 == 0
        crc_words = read(crc_addr, 256*4)
        # The two pinned images use static, relocation-free read-only tables.
        assert not any(crc_addr-7 <= slot < crc_addr+len(crc_words) for slot in reloc)
        entries = unpack("<256I", crc_words)
        for index, value in enumerate(entries):
            remainder = index
            for _ in range(8):
                remainder = (remainder >> 1) ^ (0xedb88320 if remainder & 1 else 0)
            assert value == remainder, f"wrong CRC table entry {index}"
        version = string(match(entry("zlibVersion"), "48 8d 05 literal c3")["literal"])
        if rust:
            # Two GOT-indirect calls, each result sign-extended then shifted.
            calls = match(entry("zlibCompileFlags"), """
                53 ff 15 adler 48 63 d8 48 c1 e3 0e ff 15 crc 48 98 48 c1 e0 0f
                48 01 d8 48 05 a9 00 00 00 5b c3""")
            helpers = [pointer(slot) for slot in calls.values()]
            # i = (unsigned)(err+6) < 9 ? 2-err : 9. The ja panic path
            # cannot be reached since the selected i is in [0,9].
            selected = match(entry("zError"), """
                b8 02 00 00 00 29 f8 83 c7 06 83 ff 09 b9 09 00 00 00
                0f 42 c8 48 63 f9 83 ff 09 77 0c 48 8d 05 table 48 8b 04 f8 c3""")
            default = pointer(selected["table"] + 9*8)
        else:
            calls = match(entry("zlibCompileFlags"), """
                53 e8 adler 48 63 d8 e8 crc 48 c1 e3 0e 48 98 48 c1 e0 0f
                48 8d 84 03 a9 00 00 00 5b c3""")
            helpers = list(calls.values())
            # Unsigned err+6 > 8 selects the default literal, otherwise
            # the index is 2-err. This partitions every EDI bit pattern.
            selected = match(entry("zError"), """
                8d 57 06 48 8d 05 fallback 83 fa 08 77 14 b8 02 00 00 00
                48 8d 15 table 29 f8 48 98 48 8b 04 c2 c3""")
            default = selected["fallback"]
        for pc in helpers:
            match(pc, "b8 01 00 00 00 c3")
        targets = {str(code): pointer(selected["table"] + 8*(2-code)) for code in range(-6,3)}
        targets["default"] = default
        assert targets["default"] == targets["0"] and len(set(targets.values())) == 9
        return dict(defaultSharesZeroPointer=True, version=version, compileFlags=0xa9 + (1<<14) + (1<<15),
                    crcTable=dict(entries=len(entries), elementBits=32,
                                  sha256=hashlib.sha256(crc_words).hexdigest()),
                    messages={key:string(addr) for key,addr in targets.items()})


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require Python assertions")
    cli = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        cli.add_argument(key, type=Path)
    args = cli.parse_args()
    expected = inspect(args.original, False)
    assert inspect(args.candidate, True) == expected
    args.report.write_text(json.dumps(dict(
        sha256={k:hashlib.sha256(getattr(args,k).read_bytes()).hexdigest() for k in ("original","candidate")},
        **expected, domain="Unmodified pinned AMD64 shared objects, local ELF binding and normal "
        "relative relocations. Exact compile flags, version string and error-string bytes through "
        "the terminator for every int32 argument. get_crc_table returns a stable provider-local pointer "
        "to all 256 verified read-only CRC-32 words. Provider-local addresses may differ."
    ),indent=2)+"\n")
