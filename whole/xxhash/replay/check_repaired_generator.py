"""Compose repaired XXH3_generateSecret evidence on every C-defined copy layout."""
import argparse
import hashlib
import json
from pathlib import Path

import z3 as z


def copy_induction():
    # One arbitrary iteration. The C memcpy sees the original source value
    # at each byte even during an ascending copy, since the actual spans
    # are disjoint. Rust memmove uses a snapshot taken at this iteration.
    dst, src, n, k, off, p, j = z.Ints("dst src n k off p j")
    remaining = n-off
    width = z.If(remaining < k, remaining, k)
    d = dst+off
    legal = z.And(n >= 136, n < 2**63, k > 0, k < 2**63, off >= 0, off < n,
                  z.Or(d+width <= src, src+width <= d))
    mem = z.Array("current", z.IntSort(), z.BitVecSort(8))
    def copied(count, addr):
        return z.If(z.And(addr >= d, addr < d+count), mem[src+addr-d], mem[addr])
    proved = 0
    def prove(guard, claim):
        nonlocal proved
        solver = z.Solver()
        solver.add(legal, guard, z.Not(claim))
        assert solver.check() == z.unsat
        proved += 1

    prove(True, z.And(width > 0, off+width <= n, n-(off+width) < n-off))
    prove(True, copied(0, p) == mem[p])
    step = z.And(j >= 0, j < width)
    prove(step, copied(j, src+j) == mem[src+j])
    prove(step, z.If(p == d+j, copied(j, src+j), copied(j, p)) == copied(j+1, p))
    prove(z.Or(p < dst, p >= dst+n), copied(width, p) == mem[p])
    return proved


def check(directory):
    receipts = {}
    def load(name):
        raw = (directory / f"repaired-{name}.json").read_bytes()
        receipts[name] = hashlib.sha256(raw).hexdigest()
        return json.loads(raw)

    entry = load("secret-entry")
    pair = entry["sha256"]
    assert pair == dict(c="f3a4a07695af39277c913f310f79ef5ce1ee51eef07e3cbf52415da6b2161ea9",
                        rust="c181daf053e61d940dde41712063336d959dfc058d11b3d5f3904f27e03231d9")
    def paired(name):
        report = load(name)
        assert report["sha256"] == pair
        return report

    fill, mix, tail = (paired("secret-"+stage)["cases"] for stage in ("fill", "mix", "tail"))
    assert entry["fillSha256"] == receipts["secret-fill"]
    for side, label, function in (("c", "c", "XXH128"), ("rust", "repaired", "XXH3_128bits_withSeed")):
        for mode in ("empty", "nonempty"):
            case = entry["cases"][side][mode]
            assert case["dispatch"] == [fill[label]["entry"]] and case["initialHash"] == function
        assert fill[label]["copyCalls"] == 1 and mix[side]["exit"] == tail[side]["entry"]
        assert tail[side]["returnedPaths"] == 1
    assert entry["cases"]["c"]["empty"]["defaultHash"] == entry["cases"]["rust"]["empty"]["defaultHash"]
    errors = paired("secret-errors")["cases"]
    assert set(errors) == {"c", "rust"}
    assert all(set(cases) == {"nullDestination", "shortDestination", "missingNonemptySeed"}
               for cases in errors.values())
    short = paired("secret-seed")
    assert [row["length"] for row in short["cases"]] == list(range(1, 241))
    long = paired("long-seed-hash")
    assert set(long["prerequisites"]) == {"repaired-"+n+".json" for n in ("batch3","oneshot3-stripes","long-acc3")}
    assert long["geometry"] == dict(stripesPerBlock=16, stripeBytes=64, blockBytes=1024, finalKeyOffset=121)
    stripes = paired("oneshot3-stripes")
    batch = paired("batch3")
    acc = load("long-acc3")
    assert acc["rustSha256"] == pair["rust"] and acc["result"]["finalLanes"] == 8
    assert stripes["rustBlock"] in batch["cases"] and stripes["rustStripe"]["lanes"] == 8
    assert batch["rustFrame"]["controller"] in {row["entry"] for row in batch["cases"] if row["provider"]=="rust"}
    by_entry = {row["entry"]: row for row in stripes["cases"]}
    full, scramble, partial, last = "0x40f4", "0x4145", "0x41cc", "0x421e"
    assert {phase: set(edges) for phase, edges in long["controller"].items()} == {
        "init": {full, partial}, "full": {full, scramble}, "scramble": {full, partial, last},
        "partial": {partial, last}}
    for pc, end in zip((full, scramble, partial, last), ("0x412e", "0x4182", "0x4206", "0x425d")):
        row = by_entry[pc]
        assert row["lanes"] == 8 and row["exit"] == end
        assert row["kind"] == ("scramble" if pc == scramble else "stripe")
        assert (row["dataDisplacement"], row["keyDisplacement"]) == ((64, 0) if pc == last else (0, 0))
    stripe = stripes["rustStripe"]
    assert stripe["head"] == "0x15450" and stripe["exit"] == stripes["rustBlock"]["entry"]
    assert (stripe["inputAdvance"], stripe["secretAdvance"]) == (64, 8)

    return dict(sha256=pair, reportSha256=receipts, copyInductionQueriesUnsat=copy_induction(),
                domain="Pinned Linux AMD64 binaries with local ELF binding, ordinary valid nonwrapping "
                       "caller storage disjoint from private stacks and images. Each actual C memcpy "
                       "has disjoint spans; the complete input and output allocations may overlap. "
                       "Successful output and nonempty seed sizes through PTRDIFF_MAX.",
                result="Identical status and caller bytes. Each copy step has the same byte effect on "
                       "the current shared allocation and decreases remaining output. The hash reads "
                       "the resulting seed, complete 16-byte segments receive the same masks, and "
                       "the last 16-byte XOR sees the same post-mix bytes. Invalid calls in the three "
                       "recorded rejection families return 1 without accessing caller storage.")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("proof checks require assertions")
    cli = argparse.ArgumentParser()
    cli.add_argument("evidence", type=Path)
    cli.add_argument("report", type=Path)
    args = cli.parse_args()
    args.report.write_text(json.dumps(check(args.evidence), indent=2)+"\n")
