"""Check short streaming digests with the state's inline 192-byte key."""
import argparse
from concurrent.futures import ProcessPoolExecutor
import hashlib
import json
from pathlib import Path

from prove_short_digest3 import check, projects
from prove_update_loop import DIGEST


def partition(task):
    images, lengths, default = task
    providers = projects(images)
    return [check(providers, images, bits, length, seeded=not default, inline_secret=not default, local_default=default)
            for length in lengths for bits in (64, 128)]


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for name in ("original", "candidate", "report"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--jobs", type=int, default=1)
    parser.add_argument("--default-secret", action="store_true")
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("jobs must be positive")
    images = args.original, args.candidate
    for side, path in zip(("c", "rust"), images):
        assert hashlib.sha256(path.read_bytes()).hexdigest() == DIGEST[side]
    workers = min(args.jobs, 241)
    with ProcessPoolExecutor(workers) as pool:
        cases = [case for batch in pool.map(partition,
                 [(images, range(i, 241, workers), args.default_secret) for i in range(workers)]) for case in batch]
    cases.sort(key=lambda case: (case["length"], case["returnBits"]))
    args.report.write_text(json.dumps(dict(sha256=DIGEST, cases=cases,
        domain=("Default state with each ELF’s own 192-byte key and a zero seed. Every length 0..240, "
                "all message bytes at any valid nonwrapping 64-byte aligned state address." if args.default_secret else
                "Any valid nonwrapping 64-byte aligned seeded state address with null extSecret and 192-byte inline key. "
               "Every length 0..240, arbitrary seed, message bytes and inline key bytes."),
        observation="Complete 64-bit and 128-bit returns for arbitrary bufferedSize independently of totalLen, with local ELF binding."), indent=2) + "\n")
