"""Compare the closure of both public grapheme APIs on one code point per class pair."""
import argparse
import ctypes as c
import hashlib
import json
import os
from collections import deque
from pathlib import Path
import struct

from prove_property import tables


def provider(path):
    lib = c.CDLL(str(path.resolve()), mode=os.RTLD_LOCAL | os.RTLD_DEEPBIND)
    lib.utf8proc_grapheme_break.argtypes = (c.c_int32, c.c_int32)
    lib.utf8proc_grapheme_break.restype = c.c_bool
    lib.utf8proc_grapheme_break_stateful.argtypes = (c.c_int32, c.c_int32, c.POINTER(c.c_int32))
    lib.utf8proc_grapheme_break_stateful.restype = c.c_bool
    return lib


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
