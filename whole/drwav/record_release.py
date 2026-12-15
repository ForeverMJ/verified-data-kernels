"""Bind the replayed dr_wav checks to the merged source and both ELF images."""
import hashlib
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from ledger import HERE, check_generation, load, write


def check_exports(image, inventory):
    expected = {name: "T" for name in (*inventory["declared_host_functions"], *inventory["extra_exported_functions"])}
    assert not inventory["data_exports"]
    listing = subprocess.check_output(["nm", "-D", "--defined-only", "--format=posix", image], text=True)
    observed = dict(line.split()[:2] for line in listing.splitlines())
    if observed != expected:
        missing = sorted(expected.items() - observed.items())
        unexpected = sorted(observed.items() - expected.items())
        raise ValueError(f"{image}: missing exports {missing}, unexpected exports {unexpected}")
    return len(observed)


def check_write_environment(path):
    # Round the exact bit product to binary64 under the caller's mode.
    # Division by eight is exact here; truncating a fractional byte sets
    # inexact independently of rounding the product.
    expected = {}
    for bits in (8, 12):
        for mode in (0, 1024, 2048, 3072):  # nearest, down, up, toward zero
            for frames in (0, 1, 2**53-1, 2**53, 2**53+1, 2**53+3):
                product = frames * bits
                unit = 1 << max(0, product.bit_length() - 53)
                quotient, remainder = divmod(product, unit)
                nearest_up = 2*remainder > unit or (2*remainder == unit and quotient % 2 == 1)
                increment = remainder != 0 and (mode == 2048 or (mode == 0 and nearest_up))
                size, fraction = divmod((quotient + increment) * unit, 8)
                for preset in (0, 1):
                    flags = (4 if preset else 0) | (32 if remainder or fraction else 0)
                    expected[mode, frames, preset, bits] = (104 + size + size % 8, flags, mode)

    for line in path.read_text().splitlines():
        name, *fields = line.split()
        assert name == "drwav_target_write_size_bytes"
        row = dict(field.split("=") for field in fields)
        key = tuple(int(row[k]) for k in ("mode", "frames", "preset", "bits"))
        observed = tuple(int(row[k]) for k in ("size", "flags", "after"))
        wanted = expected.pop(key)
        if observed != wanted:
            raise ValueError(f"write-size environment {key}: expected {wanted}, got {observed}")
    if expected:
        raise ValueError(f"missing write-size environment cases: {sorted(expected)}")


def record(job, original, out):
    def digest(path):
        return hashlib.sha256(path.read_bytes()).hexdigest()

    inventory = load(HERE / "inventory/alaw.json")
    images = dict(original=digest(original), candidate=digest(out / "libdrwav.so"))
    assert images["original"] == inventory["sha256"]
    export_count = check_exports(out / "libdrwav.so", inventory)
    source = digest(out / "candidate.rs")
    receipt, = [p for p in job.glob("round-*/receipt.json")
                if load(p)["gate"] == "merged" and load(p)["sourceSha256"] == source]
    check_generation(receipt, source)

    environment = out / "write-size-env.txt"
    check_write_environment(environment)
    records = {"write-size-env.txt": digest(environment)}
    for name in ("prove_w64_size", "check_write_sizes", "check_sample_codes", "prove_reader_code", "prove_state_accessors", "prove_queries", "prove_identifiers",
                 "prove", "upstream", "downstream"):
        path = out / (name + ".json")
        report = load(path)
        records[name] = digest(path)
        if name == "upstream":
            assert report["providerSha256"] == images["candidate"]
            assert report["wavFiles"] == 15 and report["decodingFailures"] == report["seekingFailures"] == 0
        if name == "downstream":
            assert report["providerSha256"] == {"pinned": images["original"], "replacement": images["candidate"]}
        if name in ("prove_queries", "prove_identifiers"):
            assert all(pair[side]["result"] == "equal"
                       for pair in report["functions"].values() for side in images)
        if name in ("prove_w64_size", "check_write_sizes", "check_sample_codes", "prove_queries", "prove_identifiers"):
            assert report["sha256"] == images
        elif name in ("prove_reader_code", "prove_state_accessors"):
            assert all(report[side]["sha256"] == value for side, value in images.items())
        elif name == "prove":
            assert all(report[side + "Sha256"] == value for side, value in images.items())
    write(out / "qualification.json", dict(
        pin=inventory["pin"], generatedSourceSha256=source, originalSha256=images["original"],
        binarySha256=images["candidate"], exportedFunctions=export_count, initialGate=load(receipt)["counts"],
        nativeReplacementAccepted=True, wholeLibraryAccepted=False, reportSha256=records,
        upstream=load(out / "upstream.json"), downstream=load(out / "downstream.json"),
        scope="Pinned Linux x86-64 external ABI. Native workloads cover selected I/O paths. "
              "The accompanying proofs cover the functions and input domains named in each report."))


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("release checks require assertions")
    record(*map(Path, sys.argv[1:]))
