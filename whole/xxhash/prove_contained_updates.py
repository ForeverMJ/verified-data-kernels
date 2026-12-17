"""Resume equal-state checks for the finite layouts inside each classic state."""
import argparse
import hashlib
import json
import sys
from itertools import groupby
from pathlib import Path

from claripy.errors import ClaripySolverInterruptError
from proof_checkpoint import resumable
from prove_state_input import ADDRESS, compare_layout, load
from replay.check_state_input_matrix import layouts


def prove_length(task):
    projects, bits, used, length, offsets = task
    for offset in offsets:
        if compare_layout(projects, bits, used, offset, length) != "unsat":
            raise ValueError(f"state transition differs: width={bits} buffered={used} "
                             f"offset={offset} length={length}")
    return len(offsets)


def run(original, candidate, native_report, checkpoint):
    hashes = {key: hashlib.sha256(image.read_bytes()).hexdigest()
              for key, image in (("original", original), ("candidate", candidate))}
    native = json.loads(native_report.read_text())
    inventory = Path(__file__).resolve().parents[1] / "inventory/xxhash.json"
    if (hashes != native["stateInput"]["sha256"] or
            hashes["original"] != json.loads(inventory.read_text())["sha256"] or
            hashes["candidate"] != native["downstream"]["replacementSha256"]):
        raise ValueError("ELF images differ from the baseline or downstream replay")
    prove = resumable(prove_length, checkpoint, hashes)
    counts = {}
    unresolved = []
    for bits, size, buffer in ((32, 48, 24), (64, 88, 40)):
        # Release each pair of execution engines after one occupancy so their
        # translated-block caches cannot accumulate across the entire matrix.
        counts[bits] = []
        for used in range(bits // 2):
            projects = [(p, *load(p)) for p in (original, candidate)]
            total = 0
            for length, group in groupby(layouts(size, buffer, bits//2, used), key=lambda row: row[1]):
                offsets = [start for start, _ in group]
                try:
                    checked = prove((projects, bits, used, length, offsets))
                except ClaripySolverInterruptError:
                    unresolved.append((bits, used, length))
                    print(f"Solver timeout: width={bits} buffered={used} length={length}",
                          file=sys.stderr, flush=True)
                    continue
                if checked != len(offsets):
                    raise ValueError("incomplete checkpoint")
                total += checked
            counts[bits].append(total)
            print(f"XXH{bits}_update buffered={used}: {total} layouts", file=sys.stderr, flush=True)
    totals = {bits: sum(rows) for bits, rows in counts.items()}
    if unresolved:
        raise RuntimeError(f"Unproved groups after timeout: {unresolved}")
    if totals != {32: 7833, 64: 50535}:
        raise ValueError(f"unexpected layout coverage: {totals}")
    return dict(sha256=hashes, stateAddress=hex(ADDRESS), layoutsByOccupancy=counts,
                observation="Equal status and full final state for symbolic initial bytes "
                            "with specified occupancy and congruent low length bits.",
                domain="Nonempty input wholly inside the classic state at the fixed address. "
                       "Each C memcpy is disjoint and directly consumed input stripes avoid "
                       "the restrict-qualified accumulators. See layout enumeration.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for name in ("original", "candidate", "native_report", "checkpoint", "report"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    report = run(args.original, args.candidate, args.native_report, args.checkpoint)
    tmp = args.report.with_suffix(".tmp")
    tmp.write_text(json.dumps(report, indent=2)+"\n")
    tmp.replace(args.report)
