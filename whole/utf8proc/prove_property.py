"""Certify utf8proc_get_property's address calculation and every referenced table byte."""
import argparse
import hashlib
import json
import struct
from pathlib import Path

from elftools.elf.elffile import ELFFile

from decomposition_graph import graph_bounds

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
RUST_INDEX = """
50 81 ff 00 00 11 00 73 42 89 f8 c1 e8 08 48 8b 0d stage1
0f b7 04 41 40 0f b6 ff 48 01 c7 48 81 ff 00 b9 00 00 73 stage_error
48 8b 05 stage2 0f b7 3c 78 48 81 ff 6b 21 00 00 72 10
48 8d 15 panic_location be 6b 21 00 00 eb property_error 31 ff 48 8d 04 7f
"""
SIZES = {"stage1": 0x1100 * 2, "stage2": 0xb900 * 2, "properties": 0x216b * 24}


# Bounds checks are unreachable by the two table maxima. Their branch
# displacements still identify the exact pinned code shape.
RUST_RESULTS = {
    "category_string": ("60", "4a", "48 8b 0d properties 48 0f bf 04 c1 89 c7 "
                        "48 83 f8 1d 77 10 48 8d 0c 7f 48 8d 05 names 48 01 c8 59 c3"),
    "get_property": ("34", "1e", "c1 e0 03 48 03 05 properties 59 c3"),
    "category": ("35", "1f", "48 8b 0d properties 0f bf 04 c1 59 c3"),
    "charwidth": ("3b", "25", "48 8b 0d properties 8b 44 c1 14 c1 e8 04 83 e0 03 59 c3"),
    "charwidth_ambiguous": ("3b", "25", "48 8b 0d properties 0f b6 44 c1 14 24 40 c0 e8 06 59 c3"),
}
RUST_PREDICATE = """
50 31 c0 81 ff 00 00 11 00 73 49 89 f9 c1 e9 08 48 8b 15 stage1 0f b7 0c 4a
40 0f b6 ff 48 01 cf 48 81 ff 00 b9 00 00 73 ERR1 48 8b 0d stage2 0f b7 3c 79
48 81 ff 6b 21 00 00 73 ERR2 48 8d 0c 7f 48 8b 15 properties 66 83 7c ca FIELD ff
74 17 59 c3 31 ff 48 8d 0c 7f 48 8b 15 zero_record 66 83 7c ca FIELD ff 75 e9 48 8d 0c ca
"""
RUST_PREDICATE_END = {
    "islower": ("4e", "48", "0e", "31 c0 66 83 79 0c ff 0f 95 c0 59 c3"),
    "isupper": ("54", "4e", "0c", "66 83 79 0e ff 74 de 31 c0 66 83 39 03 0f 95 c0 59 c3"),
}
C_FIELDS = {
    "islower": "0f b7 50 0e 66 39 50 0c 0f 95 c1 31 c0 66 83 fa ff 0f 94 c0 48 83 c4 08 21 c8 c3",
    "isupper": "0f b7 50 0c 66 39 50 0e 74 06 66 83 fa ff 74 0b 31 c0 48 83 c4 08 c3 "
               "0f 1f 40 00 66 83 38 03 0f 95 c0 48 83 c4 08 0f b6 c0 c3",
    "category": "0f bf 00 48 83 c4 08 c3",
    "charwidth": "0f b6 40 14 48 83 c4 08 c0 e8 04 83 e0 03 c3",
    "charwidth_ambiguous": "0f b6 40 14 48 83 c4 08 c0 e8 06 83 e0 01 c3",
}


CASE_OFFSETS = {"tolower": 14, "toupper": 12, "totitle": 16}
SEQUENCE_WORDS = 0x33e9
C_CASE = """
f3 0f 1e fa 53 89 fb e8 callee 0f b7 40 FIELD 66 83 f8 ff 75 0a
89 d8 5b c3 66 0f 1f 44 00 00 0f b7 d0 48 8d 0d sequences
0f b7 1c 51 89 da 66 81 e2 00 f8 66 81 fa 00 d8 75 da
0f b7 44 41 02 c1 e3 0a 81 e3 00 fc 0f 00 25 ff 03 00 00
09 d8 8d 98 00 00 01 00 89 d8 5b c3
"""
RUST_CASE = """
50 81 ff 00 00 11 00 73 4b 89 f8 c1 e8 08 48 8b 0d stage1
0f b7 0c 41 40 0f b6 c7 48 01 c8 48 3d 00 b9 00 00 0f 83 a2 00 00 00
48 8b 0d stage2 0f b7 04 41 48 3d 6b 21 00 00 72 17
48 8d 15 panic_location be 6b 21 00 00 48 89 c7 ff 15 panic 31 c0
48 8d 04 40 48 c1 e0 03 48 03 05 properties 0f b7 04 06
48 3d ff ff 00 00 74 44 3d e8 33 00 00 77 41 48 8b 0d sequences
0f b7 3c 41 89 fa 81 e2 00 f8 00 00 81 fa 00 d8 00 00 75 22
3d e8 33 00 00 74 49 0f b7 44 41 02 c1 e7 0a 81 e7 00 fc 0f 00
25 ff 03 00 00 01 c7 81 c7 00 00 01 00 89 f8 59 c3
"""


# Both tails pass (left class, right class, left Indic class, right Indic
# class, state pointer) in EDI, ESI, EDX, ECX and R8 respectively.
C_GRAPHEME = """
f3 0f 1e fa 41 54 41 89 f4 55 53 48 89 d3 e8 callee
44 89 e7 48 89 c5 e8 second_callee 0f b6 7d 15 49 89 d8 5b
0f b6 70 15 5d 89 fa 41 5c 83 e7 3f 89 f1 c0 ea 06 83 e6 3f
c0 e9 06 0f b6 d2 0f b6 c9 e9 transition
"""
RUST_GRAPHEME = """
50 49 89 d0 81 ff 00 00 11 00 73 4b 89 f8 c1 e8 08 48 8b 0d stage1
0f b7 04 41 40 0f b6 ff 48 01 c7 48 81 ff 00 b9 00 00
0f 83 96 00 00 00 48 8b 05 stage2 0f b7 3c 78 48 81 ff 6b 21 00 00
0f 83 8c 00 00 00 48 89 f8 81 fe 00 00 11 00 72 0e 31 ff eb 3e
31 c0 81 fe 00 00 11 00 73 f2 89 f1 c1 e9 08 48 8b 15 right_stage1
0f b7 0c 4a 40 0f b6 fe 48 01 cf 48 81 ff 00 b9 00 00 73 45
48 8b 0d right_stage2 0f b7 3c 79 48 81 ff 6b 21 00 00 73 3f
48 8d 04 40 48 8b 0d properties 0f b6 54 c1 15 89 d0 83 e0 3f
48 8d 34 7f 0f b6 4c f1 15 89 ce 83 e6 3f c1 ea 06 c1 e9 06
89 c7 58 e9 transition
"""


# The Rust stateless decision uses AL=1 and the masked class bytes in ECX
# and EDX. Its only subsequent data load is a five-entry relative jump table.
RUST_STATELESS = """
50 81 ff 00 00 11 00 73 3d 89 f8 c1 e8 08 48 8b 0d stage1
0f b7 04 41 40 0f b6 ff 48 01 c7 48 81 ff 00 b9 00 00 0f 83 38 01 00 00
48 8b 05 stage2 0f b7 3c 78 48 81 ff 6b 21 00 00 72 07 e9 2d 01 00 00
31 ff 48 8d 04 7f 48 8b 15 properties 0f b6 4c c2 15 81 fe 00 00 11 00
73 45 89 f0 c1 e8 08 48 8b 3d right_stage1 0f b7 04 47 40 0f b6 fe
48 01 c7 48 81 ff 00 b9 00 00 0f 83 e1 00 00 00 48 8b 05 right_stage2
0f b7 3c 78 48 81 ff 6b 21 00 00 0f 83 d7 00 00 00 b0 01 83 e1 3f
75 0b 59 c3 31 ff b0 01 83 e1 3f 74 f5 48 8d 34 7f 0f b6 54 f2 15
83 e2 3f 80 f9 02 75 09 80 fa 03 75 04 31 c0 59 c3 80 f9 01 40 0f 95 c6
80 f9 05 40 0f 92 c7 40 84 fe 75 c8 8d 72 fe 40 80 fe 03 72 bf 89 c8
83 c0 fa 83 f8 04 77 32 48 8d 35 dispatch 48 63 04 86 48 01 f0 ff e0
8d 42 f9 3c 02 72 bf 80 f9 08 75 16 8d 42 fb 3c 0a 73 47 0f b6 c0
be 89 02 00 00 0f a3 c6 72 a6 eb 38 83 fa 0e 77 0a b8 20 50 00 00
0f a3 d0 72 95 80 f9 0d 74 90 80 f9 14 75 1f 80 fa 13 74 86 eb 18
8d 42 fb 3c 0a 73 11 0f b6 c0 be b7 02 00 00 0f a3 c6 0f 82 6c ff ff ff
80 f1 0b 80 f2 0b 08 ca 0f 95 c0 59 c3
"""


def tables(path, rust, name="get_property"):
    with path.open("rb") as stream:
        elf = ELFFile(stream)
        assert elf["e_machine"] == "EM_X86_64" and elf.little_endian and elf.elfclass == 64
        symbol, = elf.get_section_by_name(".dynsym").get_symbol_by_name("utf8proc_" + name)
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
        if name == "decompose_char":
            # Resolve the operands actually used in the release's inlined
            # lookup and recursive decoder, including both Rust pointer paths.
            sites = ({"stage1": [(0x685de, "4c8b0d")], "stage2": [(0x685fd, "4c8b25")],
                      "properties": [(0x68627, "4c8b3d")],
                      "sequences": [(0x683a1, "488b05"), (0x683e4, "488b05"),
                                    (0x6840a, "488b05"), (0x68494, "4c8b35")]} if rust else
                     {"stage1": [(0x1a71, "488d3d")], "stage2": [(0x1a55, "4c8d0d")],
                      "properties": [(0x1a64, "488d35")], "sequences": [(0x1f15, "488d05")]})
            helper_name = "decompose_sequence" if rust else "seqindex_write_char_decomposed"
            helper, = [s for s in elf.get_section_by_name(".symtab").iter_symbols()
                       if s["st_info"]["type"] == "STT_FUNC" and helper_name in s.name]
            def relative_target(addr, opcode):
                assert read(addr, len(opcode), True) == opcode
                end = addr + len(opcode) + 4
                return end + struct.unpack("<i", read(end-4, 4, True))[0]

            # The public entry selects the helper; the helper calls back
            # into the public entry. Check both Rust destination branches.
            edge = 0x6883a if rust else 0x1cfa
            assert relative_target(edge, bytes.fromhex("e8" if rust else "e9")) == helper["st_value"]
            if rust:
                slot = relative_target(0x68465, bytes.fromhex("ff15"))
                assert relative_target(0x68510, bytes.fromhex("ff15")) == slot
                relocations = elf.get_section_by_name(".rela.dyn")
            else:
                stub = relative_target(0x1fce, bytes.fromhex("e8"))
                slot = relative_target(stub, bytes.fromhex("f30f1efaff25"))
                relocations = elf.get_section_by_name(".rela.plt")
            reloc, = [r for r in relocations.iter_relocations() if r["r_offset"] == slot]
            target = elf.get_section(relocations["sh_link"]).get_symbol(reloc["r_info_sym"])
            assert reloc["r_info_type"] == (6 if rust else 7) and reloc["r_addend"] == 0
            assert target.name == symbol.name and target["st_value"] == symbol["st_value"]
            for key, loads in sites.items():
                owner = helper if key == "sequences" else symbol
                for addr, opcode in loads:
                    assert owner["st_value"] <= addr <= owner["st_value"] + owner["st_size"] - 7
                    assert read(addr, 3, True) == bytes.fromhex(opcode)
                    target = addr + 7 + struct.unpack("<i", read(addr+3, 4, True))[0]
                    assert destinations.setdefault(key, target) == target
            if rust:
                pc = 0x685d9
                template = """89 df c1 ef 08 4c 8b 0d stage1 45 0f b7 0c 79 0f b6 fb 4c 01 cf
                    48 81 ff ff b8 00 00 0f 87 80 04 00 00 4c 8b 25 stage2 41 0f b7 3c 7c
                    4c 8d 0d panic_location 41 ba 6b 21 00 00 48 81 ff 6a 21 00 00
                    0f 87 67 04 00 00 4c 8d 1c 7f 4c 8b 3d properties 43 0f b7 3c df"""
                # ASCII substitutions use stage2[cp] directly (stage1[0] == 0).
                assert read(0x687c9, 29, True) == bytes.fromhex(
                    "89ef 410fb73c7c 4881ff6b210000 0f83ad020000 4c8d0c7f 430fb73ccf")
            else:
                pc = 0x1a80
                template = """44 89 d8 45 0f b6 d3 41 89 cd c1 f8 08 48 98 0f b7 04 47
                    44 01 d0 48 98 41 0f b7 04 41 48 8d 04 40 4c 8d 14 c6 41 0f b7 02"""
        elif name == "decompose_custom":
            # Canonical-order loop preheader. Resolve its own three base
            # registers, independently of the public property lookup.
            if rust:
                pc = 0x68d54
                template = """48 8b 35 stage1 48 8d 05 panic_location 4c 8b 05 stage2
                    48 8d 15 second_location 4c 8b 0d properties 41 ba 01 00 00 00 eb 14"""
            else:
                pc = 0x21e7
                template = "48 8d 1d stage2 4c 8d 1d stage1 4c 8d 0d properties 49 83 ff 01 7f 65"
        elif name in CASE_OFFSETS:
            field = f"{CASE_OFFSETS[name]:02x}"
            if rust:
                # mov esi,field; call map_case; pop rcx; ret. EDI retains the input.
                assert read(pc, 7, True) == bytes.fromhex(f"50 be {field} 00 00 00 e8")
                assert read(pc+11, 2, True) == bytes.fromhex("59 c3")
                pc += 11 + struct.unpack("<i", read(pc+7, 4, True))[0]
                template = RUST_CASE
            else:
                template = C_CASE.replace("FIELD", field)
        elif name == "grapheme_break_stateful":
            template = RUST_GRAPHEME if rust else C_GRAPHEME
        elif name == "grapheme_break":
            template = RUST_STATELESS if rust else "f3 0f 1e fa 31 d2 e9 callee"
        elif rust and name in RUST_PREDICATE_END:
            err1, err2, field, end = RUST_PREDICATE_END[name]
            template = RUST_PREDICATE.replace("ERR1", err1).replace("ERR2", err2).replace("FIELD", field) + end
        elif rust:
            first, second, result = RUST_RESULTS[name]
            template = RUST_INDEX.replace("stage_error", first).replace("property_error", second) + result
        elif name == "get_property":
            template = C_LOOKUP
        elif name == "category_string":
            template = ("f3 0f 1e fa 48 83 ec 08 e8 callee 48 8d 15 names "
                        "48 83 c4 08 89 c0 48 8d 04 40 48 01 d0 c3")
        else:
            template = "f3 0f 1e fa 48 83 ec 08 e8 callee " + C_FIELDS[name]
        for token in template.split():
            if len(token) == 2:
                assert read(pc, 1, True) == bytes.fromhex(token), hex(pc)
                pc += 1
            else:
                disp, = struct.unpack("<i", read(pc, 4, True))
                pc += 4
                destinations[token] = pc + disp
        if rust and name in RUST_PREDICATE_END:
            assert destinations["zero_record"] == destinations["properties"]
        if not (rust and name in CASE_OFFSETS):
            assert pc <= symbol["st_value"] + symbol["st_size"]
        if name == "grapheme_break_stateful":
            symbols = elf.get_section_by_name(".symtab")
            helper, = [s for s in symbols.iter_symbols()
                       if s["st_info"]["type"] == "STT_FUNC" and "grapheme_break_extended" in s.name]
            assert helper["st_value"] == destinations["transition"]
            if rust:
                for stage in ("stage1", "stage2"):
                    assert destinations[stage] == destinations["right_" + stage]
            else:
                assert destinations["callee"] == destinations["second_callee"]
        if rust and name == "grapheme_break":
            for stage in ("stage1", "stage2"):
                assert destinations[stage] == destinations["right_" + stage]
            base = destinations["dispatch"]
            offsets = struct.unpack("<5i", read(base, 20))
            assert [base + x - symbol["st_value"] for x in offsets] == [
                0x140, 0xfe, 0x10a, 0xfe, 0x10a]
        if not rust and name not in ("get_property", "decompose_char", "decompose_custom"):
            # The C wrapper passes EDI unchanged. Its PLT stub must bind
            # to the property function certified above under local binding.
            stub = destinations["callee"]
            assert read(stub, 6, True) == bytes.fromhex("f3 0f 1e fa ff 25")
            slot = stub+10 + struct.unpack("<i", read(stub+6, 4, True))[0]
            plt = elf.get_section_by_name(".rela.plt")
            reloc, = [r for r in plt.iter_relocations() if r["r_offset"] == slot]
            target = elf.get_section(plt["sh_link"]).get_symbol(reloc["r_info_sym"])
            assert reloc["r_info_type"] == 7 and reloc["r_addend"] == 0
            if name == "category_string":
                assert target.name == "utf8proc_category"
                return {"names": read(destinations["names"], 30 * 3)}
            if name == "grapheme_break":
                assert target.name == "utf8proc_grapheme_break_stateful"
                return None
            assert target.name == "utf8proc_get_property"
            if name in CASE_OFFSETS:
                return {"sequences": read(destinations["sequences"], 2 * SEQUENCE_WORDS)}
            return None
        if rust:
            relocs = list(elf.get_section_by_name(".rela.dyn").iter_relocations())
            keys = list(SIZES)
            if name in CASE_OFFSETS or name == "decompose_char":
                keys.append("sequences")
            for key in keys:
                slot = destinations[key]
                assert any(s["p_type"] == "PT_GNU_RELRO" and
                           0 <= slot-s["p_vaddr"] <= s["p_memsz"]-8 for s in segments)
                r, = [r for r in relocs if r["r_offset"] == slot]
                assert r["r_info_type"] == 8 and r["r_info_sym"] == 0
                destinations[key] = r["r_addend"]
        assert destinations["properties"] % 4 == 0
        result = {k: read(destinations[k], n) for k,n in SIZES.items()}
        if name in CASE_OFFSETS or name == "decompose_char":
            result["sequences"] = read(destinations["sequences"], 2 * SEQUENCE_WORDS)
        if "names" in destinations:
            result["names"] = read(destinations["names"], 30 * 3)
        return result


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
    for field in C_FIELDS:
        tables(args.original, False, field)
        assert tables(args.candidate, True, field) == original
    names = tables(args.original, False, "category_string")["names"]
    candidate_strings = tables(args.candidate, True, "category_string")
    assert candidate_strings.pop("names") == names and candidate_strings == original
    categories = [record[0] for record in struct.iter_unpack("<h22x", original["properties"])]
    assert min(categories) >= 0 and max(categories) < 30
    assert names[2::3] == bytes(30) and 0 not in names[0::3] + names[1::3]
    # C first compares the two sequence indexes. Rust checks each
    # sentinel separately. Category 3 (titlecase) is excluded by isupper.
    predicates = dict(lowerTrueRecords=0, upperTrueRecords=0)
    for category, upper, lower in struct.iter_unpack("<h10xHH8x", original["properties"]):
        c_lower = int(lower == 0xffff) & int(upper != lower)
        c_upper = int(upper != lower and upper == 0xffff and category != 3)
        assert c_lower == int(lower == 0xffff and upper != 0xffff)
        assert c_upper == int(upper == 0xffff and lower != 0xffff and category != 3)
        predicates["lowerTrueRecords"] += c_lower
        predicates["upperTrueRecords"] += c_upper
    case_mapping = {}
    for function, offset in CASE_OFFSETS.items():
        sequence = tables(args.original, False, function)["sequences"]
        actual = tables(args.candidate, True, function)
        assert actual.pop("sequences") == sequence and actual == original
        words = struct.unpack(f"<{SEQUENCE_WORDS}H", sequence)
        indexes = {v[0] for v in struct.iter_unpack(
            f"<{offset}xH{22-offset}x", original["properties"])}
        indexes.discard(0xffff)  # Both providers return the original input.
        assert max(indexes) < len(words)
        paired = {i for i in indexes if words[i] & 0xf800 == 0xd800}
        assert all(i + 1 < len(words) for i in paired)
        case_mapping[function] = dict(fieldOffset=offset, distinctMappings=len(indexes),
                                      twoWordMappings=len(paired),
                                      sequenceSha256=hashlib.sha256(sequence).hexdigest())
    decomposition_tables = tables(args.original, False, "decompose_char")
    assert decomposition_tables == tables(args.candidate, True, "decompose_char")
    assert decomposition_tables == {**original, "sequences": sequence}
    assert first[0] == 0
    args.report.write_text(json.dumps(dict(
        sha256={k:hashlib.sha256(getattr(args,k).read_bytes()).hexdigest() for k in ("original","candidate")},
        tables={k:dict(bytes=len(v), sha256=hashlib.sha256(v).hexdigest()) for k,v in original.items()},
        fieldResults={"utf8proc_category":"sign-extended little-endian int16 at offset 0",
                      "utf8proc_charwidth":"bits 4 and 5 of byte 20",
                      "utf8proc_charwidth_ambiguous":"bit 6 of byte 20"},
        categoryStrings=[names[i:i+2].decode("ascii") for i in range(0,len(names),3)],
        categoryStringResult="For every code point both return their immutable name table base "
                             "plus three times the same category. All 30 terminated names match.",
        decompositionLookup="Both compiled property lookups use the verified two-stage tables. "
                            "ASCII substitutions address the same records directly in Rust. "
                            "Both recursive helpers read the verified sequence words and call the public decompose_char under local binding.",
        decompositionGraph=graph_bounds(first, second, original["properties"], words),
        caseMapping=case_mapping, casePredicates=predicates,
        caseResult="Both return the input for the sentinel, the first word for a single-word "
                   "mapping, or 0x10000 + ((first & 1023) << 10) + (second & 1023). "
                   "The two low-bit fields are disjoint, so the C OR and Rust addition agree.",
        maxStage1=max(first), maxStage2=max(second), recordBytes=24, propertyRecords=8555,
        domain="All 2^32 argument bit patterns in EDI; unmodified pinned Linux AMD64 images and "
               "normal dynamic relocations and locally bound library calls. In-range code points select the same table index. "
               "All other values select record zero. Every byte of every record agrees, including "
               "padding; returned addresses preserve equality and relative offsets within each provider."
    ), indent=2)+"\n")
