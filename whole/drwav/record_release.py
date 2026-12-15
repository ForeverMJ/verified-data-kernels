"""Bind the replayed dr_wav checks to the merged source and both ELF images."""
import hashlib
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from ledger import HERE, check_generation, load, write


def record(job, original, out):
    def digest(path):
        return hashlib.sha256(path.read_bytes()).hexdigest()

    inventory = load(HERE / "inventory/alaw.json")
    images = dict(original=digest(original), candidate=digest(out / "libdrwav.so"))
    assert images["original"] == inventory["sha256"]
    source = digest(out / "candidate.rs")
    receipt, = [p for p in job.glob("round-*/receipt.json")
                if load(p)["gate"] == "merged" and load(p)["sourceSha256"] == source]
    check_generation(receipt, source)

    environment = out / "write-size-env.txt"
    rows = [dict(field.split("=") for field in line.split()[1:])
            for line in environment.read_text().splitlines()]
    # glibc x86-64 fenv constants on the pinned target.
    expected = {(mode, frames, preset) for mode in (0, 1024, 2048, 3072)
                for frames in (0, 1, 2**53-1, 2**53, 2**53+1, 2**53+3)
                for preset in (0, 1)}
    assert len(rows) == len(expected)
    assert {(int(r["mode"]), int(r["frames"]), int(r["preset"])) for r in rows} == expected
    assert all(r["mode"] == r["after"] for r in rows)
    records = {"write-size-env.txt": digest(environment)}
    for name in ("check_write_sizes", "check_sample_codes", "prove_reader_code", "prove_state_accessors", "prove_queries", "prove_identifiers",
                 "prove", "upstream", "downstream"):
        path = out / (name + ".json")
        report = load(path)
        records[name] = digest(path)
        if name in ("prove_queries", "prove_identifiers"):
            assert all(pair[side]["result"] == "equal"
                       for pair in report["functions"].values() for side in images)
        if name in ("check_write_sizes", "check_sample_codes", "prove_queries", "prove_identifiers"):
            assert report["sha256"] == images
        elif name in ("prove_reader_code", "prove_state_accessors"):
            assert all(report[side]["sha256"] == value for side, value in images.items())
        elif name == "prove":
            assert all(report[side + "Sha256"] == value for side, value in images.items())
    write(out / "qualification.json", dict(
        pin=inventory["pin"], generatedSourceSha256=source, originalSha256=images["original"],
        binarySha256=images["candidate"], initialGate=load(receipt)["counts"],
        nativeReplacementAccepted=True, wholeLibraryAccepted=False, reportSha256=records,
        upstream=load(out / "upstream.json"), downstream=load(out / "downstream.json"),
        scope="Pinned Linux x86-64 external ABI. Native workloads cover selected I/O paths. "
              "The accompanying proofs cover the functions and input domains named in each report."))


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("release checks require assertions")
    record(*map(Path, sys.argv[1:]))
