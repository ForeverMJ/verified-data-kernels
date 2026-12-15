"""Replay serial caller writes to an external XXH3 key between public calls."""
import argparse
import ctypes as ct
import hashlib
import json
from pathlib import Path

from check_shared_secret import Hash128, bind, digest_bytes


def replay(libs, bits, seed, key_size):
    prefix = f"XXH3_{bits}bits"
    ptr, size = ct.c_void_p, ct.c_size_t
    states = []
    arena = ct.create_string_buffer(8192)
    key = ct.addressof(arena) + 97
    expected = bytearray((i * 23 + 19) % 256 for i in range(len(arena)))
    arena.raw = bytes(expected)
    for lib in libs:
        # The frozen static-linking ABI uses a 576-byte, 64-byte-aligned state.
        backing = ct.create_string_buffer(576 + 63)
        state = (ct.addressof(backing) + 63) & ~63
        suffix = "_withSecret" if seed is None else "_withSecretandSeed"
        extra = [] if seed is None else [ct.c_uint64]
        reset = bind(lib, prefix + "_reset" + suffix, ct.c_int, ptr, ptr, size, *extra)
        if reset(state, key, key_size, *([] if seed is None else [seed])):
            raise RuntimeError("reset failed")
        states.append((backing, state, bind(lib, prefix + "_update", ct.c_int, ptr, ptr, size),
                       bind(lib, prefix + "_digest", ct.c_uint64 if bits == 64 else Hash128, ptr)))
    def snapshot():
        images = []
        hashes = []
        for backing, state, _, finish in states:
            before = ct.string_at(state, 576)
            hashes.append(digest_bytes(finish(state)))
            if ct.string_at(state, 576) != before or arena.raw != bytes(expected):
                raise ValueError("digest modified caller storage")
            images.append(before)
        if images[0] != images[1] or hashes[0] != hashes[1]:
            raise ValueError((bits, seed, key_size, "state or digest differs"))
        return hashes[0]

    observed = hashlib.sha256()
    observed.update(snapshot())
    changed = 0
    lengths = (0, 1, 239, 1, 15, 1, 575, 577, 1025, 4097)
    for step, length in enumerate(lengths):
        # The input begins inside the external key, so each update sees the
        # current snapshot even when previously buffered bytes came from it.
        for _, state, update, _ in states:
            if update(state, key + step, length) or arena.raw != bytes(expected):
                raise ValueError("update failed or modified shared input")
        before = snapshot()
        for i in range(97, 97 + key_size):
            expected[i] ^= (1 + 2*step)
        arena.raw = bytes(expected)
        after = snapshot()
        changed += before != after
        observed.update(before)
        observed.update(after)
    if not changed:
        raise ValueError("no digest observed a caller key change")
    return dict(bits=bits, seed=seed, keyBytes=key_size, updates=len(lengths),
                snapshots=1 + 2*len(lengths), digestChangesAfterEdit=changed,
                digestSha256=observed.hexdigest())


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    for name in ("original", "candidate", "report"):
        cli.add_argument(name, type=Path)
    args = cli.parse_args()
    images = (args.original.resolve(), args.candidate.resolve())
    libs = [ct.CDLL(str(path)) for path in images]
    cases = [replay(libs, bits, seed, key_size) for bits in (64, 128)
             for seed in (None, 0, 0x98374282dde80154) for key_size in (136, 137, 192, 255)]
    args.report.write_text(json.dumps(dict(sha256={k:hashlib.sha256(p.read_bytes()).hexdigest()
        for k,p in zip(("c","rust"),images)}, cases=cases,
        scope="Live external key at the same address for both providers, edited between calls. "
              "Initially zeroed caller-owned aligned states, input begins inside the external key. "
              "Compares all 576 state bytes and the complete digest at each snapshot."),
        indent=2)+"\n")
