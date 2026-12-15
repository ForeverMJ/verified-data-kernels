"""Audit the finite partitions used by the six XXH3 digest proof reports."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path


from elftools.elf.elffile import ELFFile
import z3


def variable_key_geometry():
    """Check the 64-bit arithmetic behind the variable-secret case labels."""
    size, position = z3.BitVecs("size position", 64)
    raw = z3.ZeroExt(4, z3.BitVec("block_count", 60))
    remainder = z3.ZeroExt(61, z3.BitVec("secret_size_mod8", 3))
    maximum = (1 << 63) - 1
    largest = (maximum - 64) // 8
    depth = z3.If(z3.Or(z3.ULT(raw, 9), z3.UGT(raw, largest)), 9, raw)
    encoded = 64 + (depth << 3) + remainder
    legal = z3.And(z3.UGE(size, 136), z3.ULE(size, maximum))
    decoded = z3.LShR(size - 64, 3)

    def prove(label, premise, claim):
        solver = z3.SolverFor("QF_BV")
        solver.add(premise, z3.Not(claim))
        if solver.check() != z3.unsat:
            raise ValueError(f"unproved variable-secret geometry: {label}")

    prove("valid encoded length and exact inverse", True, z3.And(
        z3.UGE(encoded, 136), z3.ULE(encoded, maximum),
        z3.LShR(encoded - 64, 3) == depth, (encoded & 7) == remainder))
    prove("every legal size has a representable witness", legal, z3.And(
        z3.UGE(decoded, 9), z3.ULE(decoded, largest),
        z3.ZeroExt(4, z3.Extract(59, 0, decoded)) == decoded,
        64 + (decoded << 3) + (size & 7) == size))
    for stripes in range(4):
        # The zero-distance case accepts raw position unchanged below this
        # threshold. Each remaining position has one fixed distance witness.
        choices = [z3.ULT(position, decoded - stripes)]
        choices.extend(position == decoded - d for d in range(1, stripes + 1))
        count = sum(z3.If(choice, z3.BitVecVal(1, 8), z3.BitVecVal(0, 8))
                    for choice in choices)
        prove(f"stripe-position coverage for {stripes}", legal,
              count == z3.If(z3.ULT(position, decoded), z3.BitVecVal(1, 8),
                             z3.BitVecVal(0, 8)))
    return dict(secretBytes=[136, maximum], quotientBits=60, remainderBits=3,
                consumedStripes=[0, 1, 2, 3], counterexampleQueriesUnsat=6)


def dispatch(image, rust):
    # Prefix of each pinned public entry, through its first conditional jump.
    prefix = bytes.fromhex(
        "41574156534883ec404889fa488b9f100200004881fbf00000007622" if rust else
        "f30f1efa4157415641554989fd415455534881eca8000000488b9f380200004c8ba710020000"
        "64488b042528000000488984249800000031c0488d47404885db480f44d84981fcf00000000f878f000000")
    entries = {}
    with image.open("rb") as file:
        elf = ELFFile(file)
        for width in (64, 128):
            name = f"XXH3_{width}bits_digest"
            symbol, = elf.get_section_by_name(".dynsym").get_symbol_by_name(name)
            start = symbol["st_value"]
            segment, = [s for s in elf.iter_segments() if s["p_type"] == "PT_LOAD" and s["p_flags"] == 5
                        and 0 <= start - s["p_vaddr"] <= s["p_filesz"] - len(prefix)]
            file.seek(segment["p_offset"] + start - segment["p_vaddr"])
            if file.read(len(prefix)) != prefix:
                raise ValueError(f"unexpected dispatch in {image}: {name}")
            fallthrough = start + len(prefix)
            short, long = (fallthrough + 0x22, fallthrough) if rust else (fallthrough, fallthrough + 0x8f)
            entries[name] = dict(shortEntry=hex(short), longEntry=hex(long))
    return entries


def verify(directory, binaries):
    reports = {}
    images = None

    def load(name):
        nonlocal images
        raw = (directory / f"release-{name}.json").read_bytes()
        report = json.loads(raw)
        pair = report.get("sha256") or dict(c=report["originalSha256"], rust=report["candidateSha256"])
        if images is None:
            images = pair
        if pair != images:
            raise ValueError(f"image mismatch for {name}")
        reports[name] = hashlib.sha256(raw).hexdigest()
        return report["cases"]

    def exact(label, actual, expected):
        actual, expected = Counter(actual), Counter(expected)
        if actual != expected:
            raise ValueError(f"{label}: missing {list((expected-actual).items())[:2]}, "
                             f"unexpected {list((actual-expected).items())[:2]}")

    widths = (64, 128)
    for name, modes in (("default-short3", ["default"]), ("seeded-digest3", ["inline seeded"]),
                        ("short-digest3", ["external secret", "seeded"])):
        exact(name, ((c["returnBits"], c["length"], c["mode"]) for c in load(name)),
              ((bits, n, mode) for bits in widths for n in range(241) for mode in modes))

    # Expand each reported occupancy interval. A complete stripe is consumed
    # only when at least one byte remains for the final stripe.
    def stripes(count):
        return max(0, (count - 1) // 64)

    for name in ("default-long3", "long-digest3"):
        observed = []
        for c in load(name):
            depth = 9 if c.get("externalSecret") else 16
            if name == "default-long3" and c["secretStorage"] != "ELF default":
                raise ValueError("default-key case uses the wrong storage")
            pos = c["stripePosition"]
            for n in range(c["bufferedMin"], c["bufferedMax"] + 1):
                for p in range(depth) if pos == "all" else [pos]:
                    observed.append((c["returnBits"], depth, n, p, c["scrambled"]))
        depths = (16,) if name == "default-long3" else (9, 16)
        exact(name, observed, ((bits, depth, n, p, p + stripes(n) >= depth)
                               for bits in widths for depth in depths
                               for n in range(257) for p in range(depth)))

    # For every legal key size, depth >= 9 and at most three stripes are
    # consumed. Distances 1..k cross a boundary. All distances above k
    # belong to the single no-scramble case, represented by None.
    observed = []
    for c in load("variable-digest3"):
        residue = c["secretLengthMod8"]
        for n in range(c["bufferedMin"], c["bufferedMax"] + 1):
            for r in range(8) if residue is None else [residue]:
                observed.append((c["returnBits"], n, c["scrambleOnStripe"], r))
    exact("variable key", observed, ((bits, n, distance, r) for bits in widths
          for n in range(257) for distance in [None, *range(1, stripes(n) + 1)] for r in range(8)))
    edges = {}
    for side, path in binaries.items():
        if hashlib.sha256(path.read_bytes()).hexdigest() != images[side]:
            raise ValueError(f"image hash differs from report: {path}")
        edges[side] = dispatch(path, side == "rust")
    return dict(dispatchEdges=edges, images=images, reportSha256=reports,
                variableKeyGeometry=variable_key_geometry(), shortLengths=[0, 240],
                longUnsignedLengths=[241, 2**64 - 1], independentLongOccupancies=[0, 256],
                scope="Coverage of recorded case partitions. Unsigned total length selects the path, "
                      "including after modular wrap. Each constituent proof retains its address, "
                      "memory, key-lifetime and machine-code assumptions.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for name in ("evidence", "original", "candidate", "report"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    args.report.write_text(json.dumps(verify(args.evidence, dict(c=args.original, rust=args.candidate)), indent=2) + "\n")
