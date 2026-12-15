"""Cross-check the two long caller-secret proof compositions against their ELF receipts."""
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
    for bits, entries, exits in (
        ("64", ("0x36ad", "0x3702", "0x378d", "0x37dc"), ("0x36ea", "0x3740", "0x37c5", "0x3817")),
        ("128", ("0x3bbd", "0x3c13", "0x3c9c", "0x3ced"), ("0x3bfb", "0x3c50", "0x3cd6", "0x3d2a")),
    ):
        full, scramble, partial, last = entries
        edges = public["controllers"][bits]
        assert {phase: set(targets) for phase, targets in edges.items()} == {
            "init": {full, partial}, "full": {full, scramble},
            "scramble": {full, partial, last}, "partial": {partial, last}}
        for start, end in zip(entries, exits):
            step = steps[start]
            assert step["exit"] == end and step["lanes"] == 8
            assert step["kind"] == ("scramble" if start == scramble else "stripe")
            displacement = step["dataDisplacement"], step["keyDisplacement"]
            assert displacement == ((64, 71) if start == last else (0, 0))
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
    print("Matched four public returns, eight C loop regions and Rust stripe/batch receipts.")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("receipt checks require Python assertions")
    parser = argparse.ArgumentParser()
    for key in ("original", "candidate", "evidence"):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    check(args.original, args.candidate, args.evidence)
