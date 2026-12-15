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
    def row(cp):
        return rows[second[first[cp >> 8] + (cp & 255)]]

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
    pairs = 0
    for cp in range(0x110000):
        value = row(cp)
        start = value & 1023
        if start == 1023: continue
        for index in range(start,start+((value>>10)&31)):
            check_pair(cp,arrays["second"][index],arrays["combined"][index])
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
    return dict(sha256={k:hashlib.sha256(p.read_bytes()).hexdigest() for k,p in
                        (("original",original),("candidate",candidate))},
                records=len(rows), tableEntries=len(covered), storedPairsReplayed=pairs,
                hangulPairsReplayed=hangul, options=8,
                scope="Every nonsentinel property row is nonempty, strictly sorted and in bounds. "
                      "Both load identical second/combined arrays. Native pair calls cover every "
                      "stored mapping and algorithmic Hangul pair in isolation with composition enabled.")


if __name__ == "__main__":
    if not __debug__: raise RuntimeError("checks require assertions")
    cli=argparse.ArgumentParser()
    for key in ("original","candidate","report"): cli.add_argument(key,type=Path)
    a=cli.parse_args()
    a.report.write_text(json.dumps(run(a.original,a.candidate),indent=2)+"\n")
