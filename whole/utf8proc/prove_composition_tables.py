"""Validate the normalization tables and replay every stored composition in both releases."""
import argparse
import ctypes as c
import hashlib
import json
import os
from pathlib import Path
import struct

from elftools.elf.elffile import ELFFile
from prove_property import tables


def composition_arrays(path, rust):
    with path.open("rb") as stream:
        elf = ELFFile(stream)
        segments = list(elf.iter_segments())
        def read(addr, size, flags):
            seg, = [s for s in segments if s["p_type"] == "PT_LOAD" and s["p_flags"] == flags
                    and 0 <= addr - s["p_vaddr"] <= s["p_filesz"] - size]
            stream.seek(seg["p_offset"] + addr - seg["p_vaddr"])
            return stream.read(size)
        sym, = elf.get_section_by_name(".dynsym").get_symbol_by_name("utf8proc_normalize_utf32")
        start = sym["st_value"]
        # After appending a valid code point, C branches on zero and otherwise
        # uses cmovl; Rust uses cmovg and ORs in the carry mask from cmp class,1.
        blocks = ([(0x40b, "66 41 39 ef 41 0f 4f ef 66 41 83 ff 01 ba 00 00 00 00 "
                            "19 d2 09 ea 66 45 85 ff 4c 0f 44 e9 89 d5")] if rust else
                  [(0x19e, "66 85 f6 0f 84 a1 00 00 00 66 41 39 f0 44 0f 4c c6"),
                   (0x248, "49 89 d9 41 b8 ff ff ff ff 45 31 d2 e9 56 ff ff ff")])
        # Both loops copy an out-of-range word to the write cursor, reset the
        # starter and signed maximum class, then advance or return at the end.
        # The later signed comparison permits a lookup only for a live starter
        # and a current class strictly larger than the saved maximum.
        if rust:
            blocks.extend([
                (0x230, "44 89 0c 87 48 ff c0 66 bd ff ff 45 31 ed 49 ff c4 "
                        "4d 39 c4 0f 84 fb 01 00 00 46 8b 0c a7 49 81 f9 00 00 11 00 73 d9"),
                (0x297, "44 0f b7 7c ca 02 4d 85 ed 0f 84 5a 01 00 00 "
                        "66 41 39 ef 0f 8e 50 01 00 00"),
            ])
        else:
            blocks.extend([
                (0x1bc, "8b 11 81 fa ff ff 10 00 0f 86 36 ff ff ff 48 83 c1 04 "
                        "89 14 87 41 b8 ff ff ff ff 45 31 d2 48 83 c0 01 45 31 c9 "
                        "4c 39 d9 75 d6"),
                (0x123, "0f b7 73 02 4d 85 c9 74 6c 66 44 39 c6 7e 66"),
            ])
        for offset, instructions in blocks:
            expected = bytes.fromhex(instructions)
            assert read(start+offset,len(expected),5) == expected
        sites = ([(0x3e2, "4c 8b 15", "second"), (0x430, "48 8b 0d", "combined")] if rust else
                 [(0x335, "4c 8d 25", "second"), (0x36e, "48 8d 1d", "second"),
                  (0x3d4, "48 8d 15", "combined")])
        arrays = {}
        for offset, prefix, key in sites:
            pc = start + offset
            assert read(pc, 3, 5) == bytes.fromhex(prefix)
            addr = pc + 7 + struct.unpack("<i",read(pc+3,4,5))[0]
            if rust:
                assert any(s["p_type"]=="PT_GNU_RELRO" and
                           0 <= addr-s["p_vaddr"] <= s["p_memsz"]-8 for s in segments)
                rel, = [r for r in elf.get_section_by_name(".rela.dyn").iter_relocations() if r["r_offset"]==addr]
                assert rel["r_info_type"]==8 and rel["r_info_sym"]==0
                addr = rel["r_addend"]
            target, = [s for s in elf.get_section_by_name(".symtab").iter_symbols()
                       if "utf8proc_combinations_"+key in s.name and s["st_value"]==addr]
            assert target["st_size"]==961*4 and target["st_info"]["type"]=="STT_OBJECT"
            words = struct.unpack("<961i", read(addr,961*4,4))
            assert arrays.setdefault(key,words) == words
        return arrays


def run(original, candidate):
    arrays = composition_arrays(original,False)
    assert arrays == composition_arrays(candidate,True)
    props = tables(original,False)
    assert props == tables(candidate,True)
    first = struct.unpack("<4352H",props["stage1"])
    second = struct.unpack("<47360H",props["stage2"])
    rows = [r[0] for r in struct.iter_unpack("<18xH4x",props["properties"])]
    classes = [r[0] for r in struct.iter_unpack("<2xh20x",props["properties"])]
    def row(cp):
        return rows[second[first[cp >> 8] + (cp & 255)]]

    class_values = set(classes)
    assert min(class_values) == 0 and max(class_values) <= 255
    for previous in class_values | {-1}:
        for current in class_values:
            c_next = -1 if current == 0 else current if previous < current else previous
            rust_selected = current if current > previous else previous
            rust_next = rust_selected | (-1 if (current & 0xffff) < 1 else 0)
            assert c_next == rust_next and c_next in class_values | {-1}

    covered = set()
    for value in rows:
        start, length = value & 1023, (value >> 10) & 31
        if start == 1023: continue
        assert length and start + length <= 961
        keys = arrays["second"][start:start+length]
        assert all(a < b for a,b in zip(keys,keys[1:]))
        covered.update(range(start,start+length))
    assert covered == set(range(961))
    assert all(0 <= cp < 0x110000 and not 0xd800 <= cp <= 0xdfff
               for values in arrays.values() for cp in values)
    assert all(row(cp) & 0x8000 for cp in arrays["second"])

    providers = [c.CDLL(str(p.resolve()),mode=os.RTLD_LOCAL|os.RTLD_DEEPBIND) for p in (original,candidate)]
    for lib in providers:
        lib.utf8proc_normalize_utf32.argtypes = [c.POINTER(c.c_int32),c.c_ssize_t,c.c_uint]
        lib.utf8proc_normalize_utf32.restype = c.c_ssize_t
    def check_pair(left,right,want):
        for lib in providers:
            data = (c.c_int32*4)(-77,left,right,-88)
            result = lib.utf8proc_normalize_utf32(c.cast(c.byref(data,4),c.POINTER(c.c_int32)),2,8)
            assert result==1 and list(data)==[-77,want,right,-88], (left,right,want,list(data))
    mappings = {}
    representatives = {}
    def combining_class(cp):
        return classes[second[first[cp >> 8] + (cp & 255)]]
    pairs = 0
    for cp in range(0x110000):
        representatives.setdefault(combining_class(cp), cp)
        value = row(cp)
        start = value & 1023
        if start == 1023: continue
        for index in range(start,start+((value>>10)&31)):
            check_pair(cp,arrays["second"][index],arrays["combined"][index])
            mappings[cp, arrays["second"][index]] = arrays["combined"][index]
            pairs += 1
    hangul = 0
    for l in range(19):
        for v in range(21):
            base = 0xac00 + (l*21+v)*28
            check_pair(0x1100+l,0x1161+v,base)
            hangul += 1
            for t in range(1,28):
                check_pair(base,0x11a7+t,base+t)
                hangul += 1
    # A stable representative per class, including class zero to replace the
    # starter. When a representative itself composes, the third word must
    # see the new starter and the previous blocking class stays unchanged.
    barrier_cases = 0
    for (left, right), joined in mappings.items():
        for barrier in (-0x80000000,-2,-1,0x110000,0x7fffffff):
            # First isolate the two halves of a known pair. Then check the
            # same reset with unequal read/write cursors after compaction.
            for words, want, length in (
                    ([left,barrier,right,barrier,left,right], [left,barrier,right,barrier,joined,right], 5),
                    ([left,right,barrier,left,right], [joined,barrier,joined,left,right], 3)):
                for lib in providers:
                    data = (c.c_int32*(len(words)+2))(-77,*words,-88)
                    result = lib.utf8proc_normalize_utf32(
                        c.cast(c.byref(data,4),c.POINTER(c.c_int32)),len(words),8)
                    assert result == length and list(data) == [-77,*want,-88], (
                        words,result,list(data))
                barrier_cases += 1
    outcomes = {}
    for (left, right), joined in mappings.items():
        for cls, middle in representatives.items():
            first_result = mappings.get((left, middle))
            if first_result is not None:
                final = mappings.get((first_result, right))
                if final is None:
                    expected, length, branch = [first_result,right,right], 2, "firstOnly"
                else:
                    expected, length, branch = [final,middle,right], 1, "chained"
            elif cls == 0:
                final = mappings.get((middle, right))
                if final is None:
                    expected, length, branch = [left,middle,right], 3, "newStarter"
                else:
                    expected, length, branch = [left,final,right], 2, "newStarterComposes"
            elif cls < combining_class(right):
                expected, length, branch = [joined,middle,right], 2, "acrossMark"
            else:
                expected, length, branch = [left,middle,right], 3, "blocked"
            for lib in providers:
                data = (c.c_int32*5)(-77,left,middle,right,-88)
                result = lib.utf8proc_normalize_utf32(c.cast(c.byref(data,4),c.POINTER(c.c_int32)),3,8)
                assert result == length and list(data) == [-77,*expected,-88], (
                    left,middle,right,branch,result,list(data))
            outcomes[branch] = outcomes.get(branch,0) + 1
    assert sum(outcomes.values()) == pairs * len(representatives)
    assert all(outcomes.get(branch) for branch in ("chained","blocked","acrossMark","newStarter"))
    return dict(sha256={k:hashlib.sha256(p.read_bytes()).hexdigest() for k,p in
                        (("original",original),("candidate",candidate))},
                records=len(rows), tableEntries=len(covered), storedPairsReplayed=pairs,
                hangulPairsReplayed=hangul, combiningClasses=len(representatives),
                appendClassStateCases=(len(class_values)+1)*len(class_values),
                barrierCases=barrier_cases,
                barrierStep="For all words outside 0..0x10ffff both checked blocks store the "
                            "unchanged word, increment both cursors and reset the starter and "
                            "maximum class (-1). C also clears its cached starter property.",
                tripleOutcomes=outcomes, options=8,
                scope="Every nonsentinel property row is nonempty, strictly sorted and in bounds. "
                      "Both load identical second/combined arrays. Native pair calls cover every "
                      "stored mapping and algorithmic Hangul pair in isolation with composition enabled. For each stored pair a three-word replay inserts one "
                      "representative of every observed combining class, checking the entire buffer.")


if __name__ == "__main__":
    if not __debug__: raise RuntimeError("checks require assertions")
    cli=argparse.ArgumentParser()
    for key in ("original","candidate","report"): cli.add_argument(key,type=Path)
    a=cli.parse_args()
    a.report.write_text(json.dumps(run(a.original,a.candidate),indent=2)+"\n")
