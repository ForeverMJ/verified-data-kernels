"""Replay XXH3 with the message and the external key in the same allocation."""
import argparse
import ctypes as ct
import hashlib
import json
from pathlib import Path


class Hash128(ct.Structure):
    _fields_ = [("low", ct.c_uint64), ("high", ct.c_uint64)]


def bind(lib, name, result, *args):
    fn = getattr(lib, name)
    fn.argtypes, fn.restype = args, result
    return fn


def digest_bytes(value):
    if isinstance(value, Hash128):
        return value.low.to_bytes(8, "little") + value.high.to_bytes(8, "little")
    return value.to_bytes(8, "little")


def compare(libs, bits, seeded):
    ptr, size = ct.c_void_p, ct.c_size_t
    result_type = ct.c_uint64 if bits == 64 else Hash128
    prefix = f"XXH3_{bits}bits"
    suffix = "_withSecretandSeed" if seeded else "_withSecret"
    extra = [ct.c_uint64] if seeded else []
    providers = []
    owners = []
    digest = hashlib.sha256()
    checked = 0
    try:
        for lib in libs:
            create = bind(lib, "XXH3_createState", ptr)
            free = bind(lib, "XXH3_freeState", ct.c_int, ptr)
            state = create()
            if not state:
                raise MemoryError("XXH3_createState")
            owners.append((state, free))
            providers.append((state, bind(lib, prefix+suffix, result_type, ptr, size, ptr, size, *extra),
                              bind(lib, prefix+"_reset"+suffix, ct.c_int, ptr, ptr, size, *extra),
                              bind(lib, prefix+"_update", ct.c_int, ptr, ptr, size),
                              bind(lib, prefix+"_digest", result_type, ptr)))
        raw = bytes((i*73 + i//17) % 256 for i in range(16384))
        data = ct.create_string_buffer(raw)
        key_offset = 2048
        key = ct.addressof(data) + key_offset
        lengths = [*range(242), 255, 256, 257, 575, 576, 577, 1023, 1024, 1025, 4097]
        for length in lengths:
            for key_size in (136, 137, 191, 192, 193, 255):
                separate_key = ct.create_string_buffer(raw[key_offset:key_offset + key_size])
                for delta in sorted({-length, 1-length, -1, 0, 1, key_size-1, key_size}):
                    start = key_offset + delta
                    if start < 0:
                        continue
                    msg = ct.addressof(data) + start
                    separate_msg = ct.create_string_buffer(raw[start:start + length])
                    for seed in ((0, 0x98374282dde80154) if seeded else (None,)):
                        args = [] if seed is None else [seed]
                        c_oneshot = providers[0][1]
                        outputs = [digest_bytes(c_oneshot(separate_msg, length, separate_key, key_size, *args))]
                        for state, oneshot, reset, update, finish in providers:
                            outputs.append(digest_bytes(oneshot(msg, length, key, key_size, *args)))
                            if reset(state, key, key_size, *args):
                                raise RuntimeError("reset failed")
                            first = min(length, 241)
                            if update(state, msg, first) or update(state, msg+first, length-first):
                                raise RuntimeError("update failed")
                            outputs.append(digest_bytes(finish(state)))
                        if len(set(outputs)) != 1:
                            raise ValueError((bits, seeded, length, key_size, delta, seed, outputs))
                        digest.update(outputs[0])
                        checked += 1
        if data.raw[:-1] != raw:
            raise ValueError("shared input changed")
        return dict(cases=checked, digestSha256=digest.hexdigest())
    finally:
        for state, free in owners:
            free(state)


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    for name in ("original", "candidate", "report"):
        cli.add_argument(name, type=Path)
    args = cli.parse_args()
    images = (args.original.resolve(), args.candidate.resolve())
    libs = [ct.CDLL(str(path)) for path in images]
    rows = {f"{bits}-bit-{mode}": compare(libs, bits, mode == "secret-and-seed")
            for bits in (64,128) for mode in ("secret", "secret-and-seed")}
    args.report.write_text(json.dumps(dict(sha256={k: hashlib.sha256(p.read_bytes()).hexdigest()
        for k,p in zip(("c","rust"),images)}, results=rows,
        domain="Same backing allocation for key and input, including identical starts, containment, "
               "partial overlap and adjacent disjoint ranges. Pinned default Linux x86-64 configuration. "
               "Compares full one-shot and two-update streaming digests from both providers "
               "against C one-shot on separate copies. Includes every length through 241."),
        indent=2)+"\n")
