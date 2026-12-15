"""Prove the post-copy seed byte relation for shared-storage XXH3_generateSecret."""
import argparse
import hashlib
import json
from pathlib import Path

import z3 as z


def verify(directory):
    deps = {}
    def load(key):
        raw = (directory / f"release-{key}.json").read_bytes()
        deps[key] = hashlib.sha256(raw).hexdigest()
        return json.loads(raw)

    entry = load("secret-entry")
    images = entry["sha256"]
    fill = load("secret-fill")
    if fill["sha256"] != images or fill["integerLemmas"] != 3:
        raise ValueError("incompatible fill evidence")
    for side, label, hash_name in (("c", "c", "XXH128"), ("rust", "odd", "XXH3_128bits_withSeed")):
        nonempty = entry["cases"][side]["nonempty"]
        step = fill["cases"][label]
        if step["entry"] not in nonempty["dispatch"] or step["copyCalls"] != 1 or nonempty["initialHash"] != hash_name:
            raise ValueError("single-copy entry or hash target differs")

    src, dst, n, k, i, p, j = z.Ints("src dst output_size seed_size copied address seed_offset")
    memory = z.Array("initial_memory", z.IntSort(), z.BitVecSort(8))
    domain = z.And(n >= 136, n < k, k < 2**63, src > 0, dst >= src+n, dst < src+k,
                   src+k < 2**64, dst+n < 2**64)
    claims = []
    def prove(label, clause):
        solver = z.Solver()
        solver.set(timeout=2000)
        solver.add(domain, z.Not(clause))
        if solver.check() != z.unsat:
            raise ValueError(label)
        claims.append(label)

    # In this layout the C minimum and the Rust quotient/remainder loop
    # select exactly one memcpy. Model its effect as an increasing prefix.
    def prefix(count, address):
        return z.If(z.And(dst <= address, address < dst+count),
                    memory[src+address-dst], memory[address])
    prove("single copy of output length", z.And(z.If(n < k, n, k) == n, n/k == 0, n%k == n))
    prove("zero copied bytes preserve memory", prefix(0,p) == memory[p])
    prove("every read byte remains in the untouched seed prefix", z.Implies(
        z.And(0 <= i, i < n), z.And(src+i < dst, prefix(i,src+i) == memory[src+i])))
    prove("one byte extends the copied prefix and leaves all other bytes intact", z.Implies(
        z.And(0 <= i, i < n),
        prefix(i+1,p) == z.If(p == dst+i, prefix(i,src+i), prefix(i,p))))
    overlap_start = dst-src
    # This independently expressed hash-input view is indexed in seed
    # coordinates, including when the destination extends past the seed end.
    seed_view = z.If(z.And(overlap_start <= j, j < overlap_start+n),
                     memory[src+j-overlap_start], memory[src+j])
    prove("hash sees the post-fill seed at every seed offset", z.Implies(
        z.And(j >= 0, j < k), prefix(n,src+j) == seed_view))
    prove("destination bytes equal the original seed prefix", z.Implies(
        z.And(j >= 0, j < n), prefix(n,dst+j) == memory[src+j]))
    return dict(images=images, reportSha256=deps, obligations=claims,
                scope="Memory lemma under standard disjoint memcpy. Output starts at least one "
                      "output length after seed start, but inside the longer seed. Ranges do not wrap. "
                      "The one copy produces the same full backing memory, including the seed bytes "
                      "read by the subsequent hash. Source-language Rust aliasing is separate.")


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    for key in ("evidence", "report"):
        cli.add_argument(key, type=Path)
    args = cli.parse_args()
    args.report.write_text(json.dumps(verify(args.evidence), indent=2) + "\n")
