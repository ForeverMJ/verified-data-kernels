"""Replay a legal update that reads part of the caller's own classic hash state."""
import argparse
import ctypes as ct
import hashlib
import json
from pathlib import Path


def observe(image, bits):
    lib = ct.CDLL(str(image.resolve()))
    def bind(name, result, *args):
        func = getattr(lib, f"XXH{bits}_{name}")
        func.argtypes, func.restype = args, result
        return func

    word = ct.c_uint32 if bits == 32 else ct.c_uint64
    ptr = ct.c_void_p
    create = bind("createState", ptr)
    reset = bind("reset", ct.c_int, ptr, word)
    update = bind("update", ct.c_int, ptr, ptr, ct.c_size_t)
    digest = bind("digest", word, ptr)
    free = bind("freeState", ct.c_int, ptr)
    stripe = bits // 2
    buffer = 24 if bits == 32 else 40
    state = create()
    if not state:
        raise MemoryError("createState")
    try:
        assert reset(state, 7) == 0
        assert update(state, b"Q" * (stripe-1), stripe-1) == 0
        # One byte fills the buffer from its penultimate byte. The two remaining
        # input bytes are the last buffer byte and the low byte of bufferedSize.
        # Both copy operations have disjoint source and destination ranges.
        assert update(state, state + buffer + stripe - 2, 3) == 0
        return dict(tail=ct.string_at(state + buffer, 2).hex(), digest=digest(state))
    finally:
        free(state)


def compare(original, candidate):
    cases = []
    for bits in (32, 64):
        a,b = (observe(p,bits) for p in (original,candidate))
        assert a["tail"] == "5100"
        cases.append(dict(function=f"XXH{bits}_update", original=a, candidate=b))
    return dict(originalSha256=hashlib.sha256(original.read_bytes()).hexdigest(),
                candidateSha256=hashlib.sha256(candidate.read_bytes()).hexdigest(), cases=cases)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require assertions")
    parser = argparse.ArgumentParser()
    parser.add_argument("original", type=Path)
    parser.add_argument("candidate", type=Path)
    args = parser.parse_args()
    result = compare(args.original,args.candidate)
    if any(c["original"] != c["candidate"] for c in result["cases"]):
        raise SystemExit("XXH32_update/XXH64_update state-input regression. After consuming a filled stripe, "
                         "C clears bufferedSize before copying its tail. The input can legally point into "
                         "the state itself. Preserve C read/write order and valid Rust aliasing. " + json.dumps(result))
