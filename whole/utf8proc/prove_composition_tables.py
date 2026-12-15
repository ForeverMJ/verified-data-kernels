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
from composition_cursor import obligations
from composition_decisions import prove_decisions
from prove_newlines import prove as prove_newlines
from prove_normalize_entry import verify as verify_identity
from prove_compose_entry import verify as verify_compose_entry
from prove_starter_cache import cache_obligations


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
        # Hangul range checks, both strength-reduced modulo-28 tests,
        # successful writes to the existing starter, and the fallback edges.
        if rust:
            blocks.append((0x2bb, """
                41 8b 4d 00 44 0f b7 72 12 41 8d 91 9f ee ff ff 83 fa 14 77 2e
                44 8d 91 00 ef ff ff 41 83 fa 13 73 21 43 8d 0c 92 41 8d 0c 8a
                01 d1 8d 14 c9 8d 14 52 01 d1 81 c1 00 ac 00 00 41 89 4d 00
                e9 40 ff ff ff 8d 91 00 54 ff ff 81 fa a4 2b 00 00 73 52
                45 8d 91 58 ee ff ff 41 83 fa 1a 77 4d 44 0f b7 d2 41 c1 ea 02
                45 69 d2 25 49 00 00 41 c1 ea 11 4c 89 db 47 8d 1c d2
                47 8d 1c 5b 45 01 d3 44 29 da 49 89 db 48 8b 1d c1 e1 03 00
                66 85 d2 75 1a 44 01 c9 81 c1 59 ee ff ff 41 89 4d 00 e9 e0 fe ff ff
            """))
        else:
            blocks.extend([
                (0x132, "41 8b 29 44 8d a5 00 ef ff ff 44 89 64 24 f4 41 83 fc 12 "
                        "0f 87 15 01 00 00 44 8d a2 9f ee ff ff 41 83 fc 14 0f 86 44 02 00 00"),
                (0x260, "44 8d a5 00 54 ff ff 41 81 fc a3 2b 00 00 0f 87 e8 fe ff ff "
                        "45 69 e4 b7 6d db b6 41 81 c4 90 24 49 12 41 c1 cc 02 "
                        "41 81 fc 48 92 24 09 0f 87 c9 fe ff ff 44 8d a2 58 ee ff ff "
                        "41 83 fc 1a 0f 87 b8 fe ff ff 8d 94 15 59 ee ff ff 41 89 11 "
                        "45 31 d2 e9 fd fe ff ff"),
                (0x3a0, "8b 5c 24 f4 8d 14 9b 8d 14 93 44 01 e2 6b d2 1c "
                        "81 c2 00 ac 00 00 e9 f0 fe ff ff"),
            ])
        # Row extraction, signed comparisons, increasing index and matched
        # result write. The table references between blocks are resolved below.
        if rust:
            blocks.extend([
                (0x3a2, "0f b7 74 ca 12 89 f1 81 e1 ff 03 00 00 48 81 f9 ff 03 00 00 "
                        "74 48 66 45 85 f6 79 42 c1 ee 0a 83 e6 1f 0f b7 d1 48 01 f2 "
                        "48 89 ce 0f 1f 00 48 39 d6 73 2b 48 81 fe c0 03 00 00 0f 87 80 00 00 00"),
                (0x3e9, "45 8b 14 b2 45 39 d1 74 3e 48 ff c6 45 39 d1 7d d6 66 0f 1f 44 00 00"),
                (0x437, "8b 0c b1 41 89 4d 00 e9 fb fd ff ff"),
            ])
        else:
            blocks.extend([
                (0x15c, "4d 85 d2 0f 84 5b 01 00 00 41 0f b7 6a 12 41 89 ec "
                        "81 e5 ff 03 00 00 66 41 81 e4 ff 03 66 44 89 64 24 f4 "
                        "81 fd ff 03 00 00 74 11 80 7b 13 00 0f 88 9f 01 00 00 "
                        "0f 1f 80 00 00 00 00"),
                (0x330, "41 0f b6 5a 13"),
                (0x33c, "c0 eb 02 83 e3 1f 89 5c 24 f8 01 eb 89 5c 24 fc 83 eb 01 "
                        "48 63 db 41 3b 14 9c 0f 8f 3c fe ff ff 8b 5c 24 f8 85 db "
                        "0f 84 30 fe ff ff 44 0f b7 64 24 f4"),
                (0x375, "4a 8d 1c a3 44 8b 64 24 fc 3b 13 0f 8c 12 fe ff ff 74 49 "
                        "83 c5 01 48 83 c3 04 41 39 ec 75 ea e9 ff fd ff ff"),
                (0x3d1, "48 63 ed"),
                (0x3db, "8b 14 aa e9 c8 fe ff ff"),
            ])
        # Entry registers, lookup of the current record and lazy lookup of
        # the starter record. The RIP-relative table operands are bound below.
        if rust:
            blocks.extend([
                (0x1fd,"31 c0 4d 85 c0 0f 8e 3d 02 00 00 66 bd ff ff"),
                (0x225,"45 31 ed 45 31 e4 eb 1d"),
                (0x257,"44 89 c9 c1 e9 08 41 0f b7 14 4b 41 0f b6 c9 48 01 d1 "
                       "be 00 b9 00 00 48 81 f9 00 b9 00 00 0f 83 02 02 00 00 "
                       "0f b7 0c 4b 48 81 f9 6b 21 00 00 0f 83 c8 01 00 00 48 8d 0c 49"),
                (0x2b7,"48 8d 14 ca"),
                (0x35e,"81 f9 00 00 11 00 73 2f 89 ca c1 ea 08 41 0f b7 14 53 "
                       "0f b6 c9 48 01 d1 48 81 f9 00 b9 00 00 0f 83 fa 00 00 00 "
                       "0f b7 0c 4b 48 81 f9 6b 21 00 00 72 07 e9 bf 00 00 00 "
                       "31 c9 48 8d 0c 49"),
                (0x400,"48 8d 0c 87 44 89 0c 87 48 ff c0"),
                (0x42b,"e9 0e fe ff ff"),
            ])
        else:
            blocks.extend([
                (0xce,"4c 8d 1c 87 48 89 f9 31 c0 41 b8 ff ff ff ff 45 31 d2 45 31 c9"),
                (0xf8,"e9 bf 00 00 00"),
                (0x100,"89 d6 0f b6 da c1 fe 08 48 63 f6 41 0f b7 34 76 01 de "
                       "48 63 f6 41 0f b7 74 75 00 48 8d 34 76 49 8d 1c f7"),
                (0x198,"48 8d 1c 87 89 13"),
                (0x1af,"48 83 c0 01 48 83 c1 04 4c 39 d9 74 2a"),
                (0x2c0,"41 89 ea 40 0f b6 ed 41 c1 fa 08 4d 63 d2 47 0f b7 14 56 "
                       "41 01 ea 4d 63 d2 47 0f b7 54 55 00 4f 8d 14 52 4f 8d 14 d7 "
                       "e9 79 fe ff ff"),
            ])
        # Start/end of composition for a positive pass length. C counts output
        # words in RAX and compares its byte cursor against the one-past end;
        # Rust counts both words and compares the incremented index with R8.
        if rust:
            blocks.extend([(0x1ed,"49 89 f0 f6 c2 08 75 08 4c 89 c0 e9 48 02 00 00"),
                           (0x443,"31 c0 48 83 c4 08 5b 41 5c 41 5d 41 5e 41 5f 5d c3")])
        else:
            blocks.extend([(0xbc,"83 e2 08 0f 84 21 01 00 00 48 85 c0 0f 8e 52 02 00 00"),
                           (0x1e6,"5b 5d 41 5c 41 5d 41 5e 41 5f c3"),
                           (0x320,"31 c0 e9 bf fe ff ff")])
        for offset, instructions in blocks:
            expected = bytes.fromhex(instructions)
            assert read(start+offset,len(expected),5) == expected
        sites = ([(0x3e2, "4c 8b 15", "second"), (0x430, "48 8b 0d", "combined")] if rust else
                 [(0x335, "4c 8d 25", "second"), (0x36e, "48 8d 1d", "second"),
                  (0x3d4, "48 8d 15", "combined")])
        property_tables = tables(path,rust)
        sites.extend([(0x20c,"4c 8b 1d","stage1"), (0x21e,"48 8b 1d","stage2"),
                      (0x340,"48 8b 1d","stage2"), (0x290,"48 8b 15","properties"),
                      (0x2b0,"48 8b 15","properties"), (0x39b,"48 8b 15","properties")] if rust else
                     [(0xe3,"4c 8d 2d","stage2"),(0xea,"4c 8d 35","stage1"),
                      (0xf1,"4c 8d 3d","properties")])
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
            if key in property_tables:
                data = property_tables[key]
                assert read(addr,len(data),4) == data
                continue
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
    assert max(first)+255 < len(second) and max(second) < len(props["properties"])//24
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
    row_domains = set()
    intervals = 0
    for value in rows:
        start, length = value & 1023, (value >> 10) & 31
        if start == 1023: continue
        assert length and start + length <= 961
        keys = arrays["second"][start:start+length]
        assert all(a < b for a,b in zip(keys,keys[1:]))
        covered.update(range(start,start+length))
        if (start,length) in row_domains: continue
        row_domains.add((start,length))
        # Signed comparisons to immutable row keys partition the entire
        # Unicode range into single keys and gaps. Each test has a constant
        # comparison outcome throughout each interval.
        boundaries = sorted({0,0x110000,*keys,*(v+1 for v in keys)})
        for word,stop in zip(boundaries,boundaries[1:]):
            assert word < stop
            c_index = None
            if word <= keys[-1]:
                for offset,key in enumerate(keys):
                    if word < key: break
                    if word == key:
                        c_index = start + offset
                        break
            rust_index = None
            for idx in range(start,start+length):
                key = arrays["second"][idx]
                if word == key:
                    rust_index = idx
                    break
                if word < key: break
            want = start+keys.index(word) if word in keys else None
            assert c_index == rust_index == want
            intervals += 1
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
    # Both preceding unsigned range tests limit the offset to [0,11172).
    # Exhaust this domain before comparing the C rotate-and-compare and
    # Rust reciprocal quotient/remainder with mathematical divisibility.
    divisible = 0
    for offset in range(11172):
        product = (offset * 0xb6db6db7 + 0x12492490) & 0xffffffff
        rotate = (product >> 2) | ((product & 3) << 30)
        quotient = (((offset & 0xffff) >> 2) * 0x4925) >> 17
        remainder = (offset - 28*quotient) & 0xffff
        assert (rotate <= 0x9249248) == (remainder == 0) == (offset % 28 == 0)
        if remainder == 0:
            assert offset <= 11144  # leaves room for all 27 final consonants
        divisible += int(remainder == 0)
    assert divisible == 399
    rejected = 0
    for offset in range(11172):
        if offset % 28 == 0:
            continue
        syllable = 0xac00 + offset
        for trailing in range(0x11a8,0x11c3):
            for lib in providers:
                data = (c.c_int32*4)(-77,syllable,trailing,-88)
                count = lib.utf8proc_normalize_utf32(
                    c.cast(c.byref(data,4),c.POINTER(c.c_int32)),2,8)
                assert count == 2 and list(data) == [-77,syllable,trailing,-88]
            rejected += 1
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
    for p,rust in ((original,False),(candidate,True)):
        verify_compose_entry(p,rust)
    newlines = prove_newlines(original,candidate)
    identity_paths = [verify_identity(p) for p in (original,candidate)]
    return dict(normalization=dict(identityPaths=identity_paths, newlineObligations=newlines["obligations"],
                starterCacheObligations=cache_obligations(),
                scope="Pinned Linux AMD64, local binding and private stack. For a valid aligned nonwrapping "
                      "buffer of arbitrary initial words with representable 4*n byte size and one-past address, "
                      "all options yield the same final buffer and signed length. Nonpositive lengths follow "
                      "the separately checked entry paths. Uses the hand-transcribed newline and composition "
                      "instruction summaries, immutable Unicode tables and induction on consumed words."),
                sha256={k:hashlib.sha256(p.read_bytes()).hexdigest() for k,p in
                        (("original",original),("candidate",candidate))},
                records=len(rows), tableEntries=len(covered), storedPairsReplayed=pairs,
                hangulSyllableOffsetsChecked=11172, hangulEligibleForFinalConsonant=divisible,
                hangulPairsReplayed=hangul, alreadyFinalPairsReplayed=rejected, combiningClasses=len(representatives),
                appendClassStateCases=(len(class_values)+1)*len(class_values),
                distinctLookupRows=len(row_domains), lookupIntervals=intervals,
                starterCache="C initializes its cached property pointer to NULL, looks up the "
                             "current starter on a cache miss, and invalidates on a new starter, "
                             "out-of-range word or successful composition. Appending a nonstarter "
                             "preserves the starter and its cached record. Rust recomputes the "
                             "record using the same two-stage tables and 24-byte stride.",
                cursorInduction=obligations(), decisionEquivalence=prove_decisions(),
                cursorScope="Given corresponding words and per-step decisions at the composition "
                            "pass entry, each append or starter replacement preserves the unread "
                            "suffix and a valid starter index; both loops advance one input word "
                            "and return the same output length. Valid aligned nonwrapping buffer "
                            "with representable one-past address. Earlier control conversion is separate.",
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
