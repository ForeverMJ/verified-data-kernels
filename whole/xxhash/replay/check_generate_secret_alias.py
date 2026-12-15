"""Compare seed generation when the output overwrites part of a longer seed."""
import argparse
import ctypes as ct
import hashlib
import json
from pathlib import Path


def generator(path):
    fn = ct.CDLL(str(path.resolve())).XXH3_generateSecret
    fn.argtypes = [ct.c_void_p, ct.c_size_t, ct.c_void_p, ct.c_size_t]
    fn.restype = ct.c_int
    return fn


def replay(images):
    reference, candidate = map(generator, images)
    traces = hashlib.sha256()
    cases = 0
    changed = 0
    for size in (136, 137, 191, 192, 239, 240, 241, 255, 256, 257, 1025):
        for gap in (0, 1, 7, 16):
            offset = size + gap
            for overlap in (1, size//2, size):
                seed_len = offset + overlap
                guard = 16
                total = guard + offset + size + guard
                body = bytes(((i*i//11) ^ (i*13) ^ (i>>3)) & 255 for i in range(total))
                begin = guard + offset
                # The only memcpy reads the first size bytes. The destination
                # starts at least size bytes later. The subsequent XXH128 call
                # reads the entire seed, including the newly written bytes.
                filled = bytearray(body)
                filled[begin:begin+size] = body[guard:guard+size]
                def disjoint(seed):
                    output = ct.create_string_buffer(size)
                    if reference(output, size, seed, seed_len):
                        raise ValueError("disjoint reference failed")
                    return output.raw
                expected = disjoint(bytes(filled[guard:guard+seed_len]))
                changed += expected != disjoint(body[guard:guard+seed_len])
                for fn in (reference, candidate):
                    arena = (ct.c_ubyte * total).from_buffer_copy(body)
                    if fn(ct.byref(arena, begin), size, ct.byref(arena, guard), seed_len):
                        raise ValueError("shared-allocation generation failed")
                    observed = bytes(arena)
                    if observed != body[:begin] + expected + body[begin+size:]:
                        raise ValueError((size, gap, overlap))
                traces.update(expected)
                cases += 1
    if changed == 0:
        raise ValueError("fixtures do not distinguish pre-fill and post-fill seed hashing")
    return dict(images={k:hashlib.sha256(p.read_bytes()).hexdigest() for k,p in zip(("c","rust"),images)},
                cases=cases, distinguishHashOrdering=changed, outputSha256=traces.hexdigest(),
                scope="Destination overlaps the tail of a longer seed. Each actual memcpy has disjoint "
                      "ranges. Full backing storage compared to a disjoint reference using the post-fill seed. "
                      "Concrete Linux AMD64 release behavior.")


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    for field in ("original", "candidate", "report"):
        cli.add_argument(field, type=Path)
    a = cli.parse_args()
    a.report.write_text(json.dumps(replay((a.original,a.candidate)), indent=2) + "\n")
