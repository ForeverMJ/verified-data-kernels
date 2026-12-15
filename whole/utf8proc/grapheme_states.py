"""Compare the closure of both public grapheme APIs on one code point per class pair."""
import argparse
import ctypes as c
import hashlib
import json
import os
from collections import deque
from pathlib import Path
import struct

from elftools.elf.elffile import ELFFile

from prove_property import tables


def provider(path):
    lib = c.CDLL(str(path.resolve()), mode=os.RTLD_LOCAL | os.RTLD_DEEPBIND)
    lib.utf8proc_grapheme_break.argtypes = (c.c_int32, c.c_int32)
    lib.utf8proc_grapheme_break.restype = c.c_bool
    lib.utf8proc_grapheme_break_stateful.argtypes = (c.c_int32, c.c_int32, c.POINTER(c.c_int32))
    lib.utf8proc_grapheme_break_stateful.restype = c.c_bool
    lib.utf8proc_decompose_char.argtypes = (c.c_int32, c.POINTER(c.c_int32), c.c_ssize_t,
                                           c.c_uint, c.POINTER(c.c_int32))
    lib.utf8proc_decompose_char.restype = c.c_ssize_t
    return lib


def check_decompose_dispatch(path, offset, expected):
    with path.open("rb") as stream:
        elf = ELFFile(stream)
        symbol, = elf.get_section_by_name(".dynsym").get_symbol_by_name("utf8proc_decompose_char")
        section = elf.get_section(symbol["st_shndx"])
        code = bytes.fromhex(expected)
        assert offset + len(code) <= symbol["st_size"] and section["sh_flags"] & 4
        stream.seek(section["sh_offset"] + symbol["st_value"] - section["sh_addr"] + offset)
        assert stream.read(len(code)) == code


def decompose_boundaries(libs, representatives):
    # C 1e50..1e6b and Rust 6886b..68891 pass left=(0,0), not
    # the property of the preceding code point. Close this API separately.
    pending = deque([0, None])
    reached = {0}
    transitions = 0
    guard = 0x12345678
    while pending:
        state = pending.popleft()
        for cp in representatives.values():
            outcomes = []
            for lib in libs:
                by_capacity = []
                for capacity in (0, 1, 2):
                    value = c.c_int32(state or 0)
                    words = (c.c_int32 * 3)(guard, guard, guard)
                    count = lib.utf8proc_decompose_char(cp, words, capacity, 1 << 11,
                                                       None if state is None else c.byref(value))
                    assert count in (1, 2)
                    emitted = [cp] if count == 1 else [-1, cp]
                    prefix = emitted[:capacity]
                    assert list(words) == prefix + [guard] * (3-len(prefix))
                    by_capacity.append((count, value.value))
                assert len(set(by_capacity)) == 1
                outcomes.append(by_capacity[0])
            assert outcomes[0] == outcomes[1], (cp, state, outcomes)
            if state is not None:
                transitions += 1
                following = outcomes[0][1]
                if following not in reached:
                    reached.add(following)
                    pending.append(following)
    return dict(reachableStates=sorted(reached), statefulTransitions=transitions,
                nullStateTransitions=len(representatives), capacities=[0, 1, 2],
                scope="CHARBOUND terminal with the same selected property byte in the two "
                      "pinned binaries, for null state or a disjoint state initially zero. "
                      "Earlier options can bypass this terminal.")


def run(original, candidate):
    data = tables(original, False)
    assert data == tables(candidate, True)
    first = struct.unpack("<4352H", data["stage1"])
    second = struct.unpack("<47360H", data["stage2"])
    assert max(first) + 255 < len(second) and max(second) < len(data["properties"]) // 24
    tables(original, False, "grapheme_break_stateful")
    assert tables(candidate, True, "grapheme_break_stateful") == data
    tables(original, False, "grapheme_break")
    assert tables(candidate, True, "grapheme_break") == data
    representatives = {}
    for cp in range(0x110000):
        record = second[first[cp >> 8] + (cp & 255)]
        classes = data["properties"][24 * record + 21]
        representatives.setdefault(classes, cp)

    assert data["properties"][21] in representatives  # record zero for out-of-range inputs

    check_decompose_dispatch(original, 0x410,
        "410fb6721531d231ff89f183e63fc0e9060fb6c9e827f5ffff84c00f8414feffff")
    check_decompose_dispatch(candidate, 0x2db,
        "410fb64e1589c883e03fc1e90631ff4989f689c64989d731d2e8c7f5ffff4c89fa4c89f684c07411")
    libs = [provider(p) for p in (original, candidate)]
    pairs = [(a, b) for a in representatives.values() for b in representatives.values()]
    for a, b in pairs:
        result = [lib.utf8proc_grapheme_break(a, b) for lib in libs]
        null_state = [lib.utf8proc_grapheme_break_stateful(a, b, None) for lib in libs]
        assert len(set(result + null_state)) == 1, (a, b, result, null_state)

    pending = deque([0])
    reached = {0}
    transitions = 0
    while pending:
        state = pending.popleft()
        for a, b in pairs:
            outcomes = []
            for lib in libs:
                value = c.c_int32(state)
                boundary = lib.utf8proc_grapheme_break_stateful(a, b, c.byref(value))
                outcomes.append((boundary, value.value))
            assert outcomes[0] == outcomes[1], (a, b, state, outcomes)
            next_state = outcomes[0][1]
            if next_state not in reached:
                reached.add(next_state)
                pending.append(next_state)
            transitions += 1

    return dict(sha256={k:hashlib.sha256(p.read_bytes()).hexdigest()
                        for k,p in (("original",original),("candidate",candidate))},
                decompositionBoundary=decompose_boundaries(libs, representatives),
                representatives=representatives, reachableStates=sorted(reached),
                statelessPairs=len(pairs), statefulTransitions=transitions,
                statefulDomain="Both AMD64 wrappers reduce every signed 32-bit code point to the "
                               "same boundary and Indic classes before entering the transition helper. "
                               "Under local binding and the SysV ABI, the closure covers every input "
                               "pair sequence with NULL or a valid disjoint state initially zero.",
                statelessDomain="All signed 32-bit pairs. C forwards NULL state to the verified stateful entry. Rust reduces both inputs to the low six bits of property byte 21 and dispatches on those classes.")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require Python assertions")
    cli = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        cli.add_argument(key, type=Path)
    args = cli.parse_args()
    args.report.write_text(json.dumps(run(args.original, args.candidate), indent=2)+"\n")
