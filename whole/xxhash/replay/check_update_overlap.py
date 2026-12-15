"""Specialize the XXH3 update byte-copy and read-only stripe contracts to shared storage."""
import argparse
import hashlib
import json
from pathlib import Path

import z3 as z


def verify(directory):
    partition = json.loads((directory / "release-update-partition.json").read_bytes())
    dependencies = {}
    for name in ("buffer3", "transition3", "direct-update3"):
        raw = (directory / f"release-{name}.json").read_bytes()
        digest = hashlib.sha256(raw).hexdigest()
        if partition["reportSha256"][name] != digest:
            raise ValueError(f"update partition and {name} refer to different evidence")
        dependencies[name] = digest

    # Mathematical byte addresses after the wrapper's nonwrapping-range checks.
    s, p, n, q, k, i, j, address = z.Ints("state input length key size i j address")
    mem = z.Array("caller memory", z.IntSort(), z.BitVecSort(8))
    domain = [s > 0, s % 64 == 0, n >= 0, k >= 136, p > 0, q > 0,
              s+576 < 2**64, p+n < 2**64, q+k < 2**64,
              z.Or(s+576 <= p, p+n <= s), z.Or(s+576 <= q, q+k <= s)]
    checks = []

    def prove(label, preconditions, claim):
        solver = z.Solver()
        solver.add(*domain, *preconditions)
        if solver.check() != z.sat:
            raise ValueError(f"empty domain: {label}")
        solver.add(z.Not(claim))
        if solver.check() != z.unsat:
            raise ValueError(label)
        checks.append(label)

    in_ranges = [i >= 0, i < n, j >= 0, j < k]
    data, key = mem[p+i], mem[q+j]
    prove("coincident input and key reads share a byte", in_ranges + [p+i == q+j], data == key)
    # An arbitrary byte write is the induction step for any number of writes
    # to the private 576-byte state, including the buffer and accumulators.
    write_offset = z.Int("state write offset")
    changed = z.Store(mem, s+write_offset, z.BitVec("written byte", 8))
    in_state = [write_offset >= 0, write_offset < 576]
    prove("state writes preserve the input", in_state + [i >= 0, i < n], changed[p+i] == data)
    prove("state writes preserve the key even for empty input", in_state + [j >= 0, j < k],
          changed[q+j] == key)
    dst, src, count = z.Ints("destinationOffset sourceOffset copyCount")
    copy_domain = [dst >= 0, src >= 0, count >= 0, dst+count <= 256, src+count <= n]
    target = s+256+dst
    in_copy = z.And(address >= target, address < target+count)
    post = z.If(in_copy, mem[p+src+(address-target)], mem[address])
    prove("every copied byte comes from an in-range input address", copy_domain + [in_copy],
          z.And(p+src+(address-target) >= p, p+src+(address-target) < p+n))
    prove("buffer copy retains the value at an overlapping key byte", copy_domain +
          [in_copy, j >= 0, j < k, p+src+(address-target) == q+j], post == key)
    prove("each copy preserves the shared key and input", copy_domain +
          [z.Or(z.And(p <= address, address < p+n), z.And(q <= address, address < q+k))],
          post == mem[address])
    return dict(images=partition["images"], reportSha256=dependencies, obligations=checks,
                scope="Shared external message and key; both are readable, stable during the call, "
                      "and disjoint from the caller state and private stack. Byte-level specialization "
                      "of the published update summaries. Their machine-code and libc assumptions apply.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("evidence", type=Path)
    parser.add_argument("report", type=Path)
    args = parser.parse_args()
    args.report.write_text(json.dumps(verify(args.evidence), indent=2) + "\n")
