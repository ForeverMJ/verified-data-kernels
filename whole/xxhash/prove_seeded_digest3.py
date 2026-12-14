"""Check short streaming digests with the state's inline 192-byte key."""
import argparse
from concurrent.futures import ProcessPoolExecutor
import hashlib
import json
from pathlib import Path

from prove_short_digest3 import check, projects
from prove_update_loop import DIGEST


def partition(task):
    images, lengths = task
    providers = projects(images)
    return [check(providers, images, bits, length, seeded=True, inline_secret=True)
            for length in lengths for bits in (64, 128)]


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for name in ("original", "candidate", "report"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--jobs", type=int, default=1)
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("jobs must be positive")
    images = args.original, args.candidate
    for side, path in zip(("c", "rust"), images):
        assert hashlib.sha256(path.read_bytes()).hexdigest() == DIGEST[side]
    workers = min(args.jobs, 241)
    with ProcessPoolExecutor(workers) as pool:
        cases = [case for batch in pool.map(partition,
                 [(images, range(i, 241, workers)) for i in range(workers)]) for case in batch]
    cases.sort(key=lambda case: (case["length"], case["returnBits"]))
    args.report.write_text(json.dumps(dict(sha256=DIGEST, cases=cases,
        domain="Seeded state at 0x60002000 with null extSecret and 192-byte inline key. "
               "Every length 0..240, arbitrary seed, message bytes and inline key bytes.",
        observation="Complete 64-bit and 128-bit returns, with local ELF binding."), indent=2) + "\n")
