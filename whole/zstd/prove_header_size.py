"""Check hand-transcribed header-size instruction summaries against both release ELFs."""
import argparse
import json
from pathlib import Path
import struct

from elftools.elf.elffile import ELFFile
import z3 as z

from prove_frame_magic import verify as verify_classifiers


def inspect(path, rust):
    with path.open("rb") as f:
        elf = ELFFile(f)
        def read(address, size, flags):
            seg, = (s for s in elf.iter_segments() if s["p_type"] == "PT_LOAD" and
                    s["p_flags"] == flags and 0 <= address - s["p_vaddr"] <= s["p_filesz"] - size)
            f.seek(seg["p_offset"] + address - seg["p_vaddr"])
            return f.read(size)
        sym, = elf.get_section_by_name(".dynsym").get_symbol_by_name("ZSTD_frameHeaderSize")
        start = sym["st_value"]
        body = read(start, sym["st_size"], 5)
        # Bind the complete straight-line arithmetic, branch targets, table references
        # and size guard to the audited release instructions.
        expected = ("""48c7c0b8ffffff 4883fe05 7257 8b0f 83e1f0 b808000000
            81f9502a4d18 7445 0fb64704 83f840 0f92c1 89c2 80e220 89d6
            40c0ee05 4020ce 89c1 83e103 488d3d55250d00 488b0ccf c1e806
            488d3d67250d00 400fb6f6 80fa01 48130cc7 488d0431 4883c005 c3"""
            if rust else """f30f1efa 48c7c0b8ffffff 4883fe04 765f 53 4889fb
            e8a634f6ff 89c2 b808000000 85d2 7548 0fb64304 488d0de04c0200
            89c2 89c6 83e003 c0ea06 40c0ee05 0fb6fa 4889fa 488b0cf9
            488d3da14c0200 48030cc7 89f0 f7d0 83e001 85d2 0f94c2
            488d440105 0fb6d2 4821f2 4801d0 5b c3 90 c3""")
        assert body == bytes.fromhex(expected)
        def relative(end):
            return start + end + struct.unpack_from("<i", body, end - 4)[0]
        if not rust:
            plt = relative(0x1a)
            stub = read(plt, 10, 5)
            assert stub[:6] == bytes.fromhex("f30f1efa ff25")
            slot = plt + 10 + struct.unpack_from("<i", stub, 6)[0]
            section = elf.get_section_by_name(".rela.plt")
            reloc, = (r for r in section.iter_relocations() if r["r_offset"] == slot)
            assert reloc["r_info_type"] == 7 and reloc["r_addend"] == 0
            target = elf.get_section(section["sh_link"]).get_symbol(reloc["r_info_sym"])
            assert target.name == "ZSTD_isSkippableFrame" and target["st_shndx"] != "SHN_UNDEF"
        did, fcs = (0x43, 0x51) if rust else (0x4f, 0x30)
        return [struct.unpack("<4Q", read(relative(end), 32, 4)) for end in (did, fcs)]


def verify(original, candidate):
    prerequisites = verify_classifiers(original, candidate)
    c, r = inspect(original, False), inspect(candidate, True)
    assert c == r == [(0, 1, 2, 4), (0, 2, 4, 8)]
    for d in range(256):
        high, shifted = d >> 6, d >> 5
        base = 5 + c[0][d & 3] + c[1][high]
        # C: NOT and mask, followed by SETE and AND. Rust: carry from
        # CMP DL,1 enters ADC, and SETB CL selects the extra FCS byte.
        c_size = base + ((~shifted) & 1) + (int(high == 0) & shifted)
        r_size = base + int((d & 32) < 1) + (((d & 32) >> 5) & int(d < 64))
        assert c_size == r_size
    n = z.BitVec("length", 64)
    solver = z.Solver()
    solver.add(z.ULE(n, 4) != z.ULT(n, 5))
    assert solver.check() == z.unsat
    return dict(originalSha256=prerequisites["originalSha256"], candidateSha256=prerequisites["candidateSha256"],
                descriptors=256, scope="Pinned Linux AMD64, valid calls with local PLT binding, "
                "hand-transcribed machine instruction summaries. All size_t lengths: below five, "
                "return (size_t)-72 without input reads. Otherwise read the magic, return eight for "
                "skippable frames, or read byte four and return equal sizes using the two ELF tables.")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require assertions")
    parser = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    args.report.write_text(json.dumps(verify(args.original, args.candidate), indent=2) + "\n")
