"""Cross-check long XXH3 one-shot proof compositions against their ELF receipts."""
import argparse
import hashlib
import json
from pathlib import Path


def check(original, candidate, evidence):
    hashes = {key: hashlib.sha256(path.read_bytes()).hexdigest()
              for key, path in (("c", original), ("rust", candidate))}

    repaired = hashes["rust"] == "c181daf053e61d940dde41712063336d959dfc058d11b3d5f3904f27e03231d9"
    prefix = "repaired-" if repaired else "release-"

    def read(name):
        record = json.loads((evidence / (prefix + name + ".json")).read_text())
        if "sha256" in record:
            assert record["sha256"] == hashes, name
        else:
            assert record["rustSha256"] == hashes["rust"], name
        return record

    public = read("long-external-hash")
    stripes = read("oneshot3-stripes")
    acc = read("long-acc3")
    batch_name = "batch3" if repaired else "direct-update3"
    batch = read(batch_name)
    assert set(public["prerequisites"]) == {prefix+n+".json" for n in ("oneshot3-stripes","long-acc3",batch_name)}
    steps = {case["entry"]: case for case in stripes["cases"]}
    functions = {case["name"] for case in public["cases"]}
    assert functions == {f"XXH3_{bits}bits_withSecret{suffix}" for bits in (64, 128)
                         for suffix in ("", "andSeed")}
    assert public["maxSecretBytes"] == 64 + 8 * (((1 << 64) - 1) // 64) + 7
    # Linux x86-64 ordinary user mappings lie in the low half of the
    # canonical range. A contiguous object is at most as large as that
    # entire half, even if every byte (including guard pages) were mapped.
    for implemented_bits in (48, 57):
        user_span = 1 << (implemented_bits - 1)
        assert user_span <= public["maxSecretBytes"]
        max_block_bytes = 64 * ((user_span - 64) // 8)
        assert 0 < max_block_bytes < 1 << 64
    def check_regions(edges, entries, exits, final_key_displacement):
        full, scramble, partial, last = entries
        assert {phase: set(targets) for phase, targets in edges.items()} == {
            "init": {full, partial}, "full": {full, scramble},
            "scramble": {full, partial, last}, "partial": {partial, last}}
        for start, end in zip(entries, exits):
            step = steps[start]
            assert step["exit"] == end and step["lanes"] == 8
            assert step["kind"] == ("scramble" if start == scramble else "stripe")
            displacement = step["dataDisplacement"], step["keyDisplacement"]
            assert displacement == ((64, final_key_displacement) if start == last else (0, 0))

    for bits, entries, exits in (
        ("64", (0x36ad, 0x3702, 0x378d, 0x37dc), (0x36ea, 0x3740, 0x37c5, 0x3817)),
        ("128", (0x3bbd, 0x3c13, 0x3c9c, 0x3ced), (0x3bfb, 0x3c50, 0x3cd6, 0x3d2a)),
    ):
        check_regions(public["controllers"][bits], tuple(map(hex, entries)), tuple(map(hex, exits)), 71)

    # In each fixed-key controller, the first three region exits resume the
    # full, scramble and partial controllers. The final exit resumes the merge.
    for name, entries, exits in (
        ("long-zero64", (0x31d4, 0x3223, 0x32ac, 0x32fc), (0x320c, 0x3260, 0x32e4, 0x333b)),
        ("long-nonzero64", (0x2fac, 0x2ff7, 0x307c, 0x30d0), (0x2fe4, 0x3034, 0x30b5, 0x310a)),
        ("long-plain64", (0x342d, 0x347c, 0x3505, 0x3557), (0x3465, 0x34b9, 0x353d, 0x3591)),
        ("long-seed-hash", (0x40f4, 0x4145, 0x41cc, 0x421e), (0x412e, 0x4182, 0x4206, 0x425d)),
        ("long-nonzero128", (0x3e9c, 0x3ee9, 0x3f6c, 0x3fc2), (0x3ed6, 0x3f26, 0x3fa7, 0x3ffe)),
        ("long-plain128", (0x390c, 0x395d, 0x39e4, 0x3a38), (0x3946, 0x399a, 0x3a1e, 0x3a74)),
    ):
        fixed = read(name)
        assert set(fixed["prerequisites"]) == set(public["prerequisites"]), name
        assert fixed["geometry"] == dict(stripesPerBlock=16, stripeBytes=64, blockBytes=1024, finalKeyOffset=121)
        check_regions(fixed["controller"], tuple(map(hex, entries)), tuple(map(hex, exits)), 0)
    if repaired:
        stripe = stripes["rustStripe"]
        assert stripe["lanes"] == 8 and (stripe["inputAdvance"], stripe["secretAdvance"]) == (64, 8)
        assert stripe["exit"] == stripes["rustBlock"]["entry"] and stripe["head"] in stripes["rustBlock"]["exits"]
        assert stripes["rustBlock"] in batch["cases"]
        assert batch["rustFrame"]["commit"] in stripes["rustBlock"]["exits"]
    else:
        assert stripes["rustStripe"] in batch["stripeLoops"]
        assert stripes["rustBlock"] in batch["batchController"]
    assert acc["result"]["finalLanes"] == len(acc["result"]["initialLanes"]) == 8
    print("Matched fixed-key and caller-secret controllers, 32 C loop regions and Rust stripe/batch receipts.")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("receipt checks require Python assertions")
    parser = argparse.ArgumentParser()
    for key in ("original", "candidate", "evidence"):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    check(args.original, args.candidate, args.evidence)
