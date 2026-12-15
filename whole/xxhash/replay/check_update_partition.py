"""Check that published XXH3 update case partitions exhaust valid call geometries."""
import argparse
import hashlib
import json
from pathlib import Path

import z3 as z


def verify(directory):
    hashes = {}

    def load(name):
        raw = (directory / ("release-" + name + ".json")).read_bytes()
        hashes[name] = hashlib.sha256(raw).hexdigest()
        return json.loads(raw)

    append = load("buffer3")
    bounded = load("transition3")
    direct = load("direct-update3")
    default = load("default-update3")
    if not bounded["sha256"] == direct["sha256"] == default["sha256"]:
        raise ValueError("release image mismatch")

    used, length, size, position = z.Ints("occupied inputLength keySize stripePosition")
    depth = (size - 64) / 8
    valid = z.And(used >= 0, used <= 256, length >= 0, length < 2**63,
                  size >= 136, size < 2**63, position >= 0, position < depth)
    checked = []
    if bounded["sha256"] != dict(c=append["originalSha256"], rust=append["candidateSha256"]):
        raise ValueError("append image mismatch")
    for width in (64, 128):
        for provider in ("original", "candidate"):
            if append["checks"][f"XXH3_{width}bits_update"][provider] != dict(nonnullPaths=1, nullPaths=1):
                raise ValueError("missing append path")

    def check(name, claim):
        solver = z.Solver()
        solver.set(timeout=2000)
        solver.add(valid, z.Not(claim))
        result = solver.check()
        if result != z.unsat:
            raise ValueError((name, str(result), solver.model() if result == z.sat else solver.reason_unknown()))
        checked.append(name)

    # A nonempty buffer first consumes its free space. An empty buffer sends
    # inputs longer than 256 directly to the stripe controller.
    fits = length <= 256 - used
    tail = length - (256 - used)
    bounded_call = z.And(used > 0, tail >= 1, tail <= 256)
    direct_call = z.If(used == 0, length > 256, tail > 256)
    check("exactly one of append, bounded consume, or direct consume", z.PbEq(
        [(fits, 1), (bounded_call, 1), (direct_call, 1)], 1))
    for width in (64, 128):
        for empty in (False, True):
            for is_direct in ((True,) if empty else (False, True)):
                table = direct["cases"] if is_direct else bounded["cases"] + bounded["variableExternalSecret"]
                cases = [c for c in table if c["bits"] == width and
                         (not is_direct or c["initialBuffer"] == ("empty" if empty else "1..256"))]
                label = f"{width} bits, {'empty' if empty else 'occupied'}, {'direct' if is_direct else 'bounded'}"
                internal = [position == c["stripePosition"] for c in cases if not c["external"]]
                check(label + ", inline key", z.Implies(size == 192, z.Or(*internal)))
                external = []
                for c in cases:
                    if not c["external"] or "scrambleOnStripe" not in c:
                        continue
                    distance = c["scrambleOnStripe"]
                    guard = position < depth - 4 if distance is None else position == depth - distance
                    residue = c["secretLengthMod8"]
                    external.append(guard if residue is None else z.And(guard, size % 8 == residue))
                check(label + ", variable caller key", z.Or(*external))
                records = [position == c["stripePosition"] for c in default["cases"] if
                           (c["bits"], c["empty"], c["direct"]) == (width, empty, is_direct)]
                check(label + ", provider-local key", z.Implies(size == 192, z.Or(*records)))
    return dict(reportSha256=hashes, images=bounded["sha256"], obligations=checked,
                scope="Integer case coverage only. Recorded wrapper proofs supply semantics within "
                      "each case and retain their individual address and memory assumptions.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("evidence", type=Path)
    parser.add_argument("report", type=Path)
    args = parser.parse_args()
    args.report.write_text(json.dumps(verify(args.evidence), indent=2) + "\n")
