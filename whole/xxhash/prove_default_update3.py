"""Apply the pinned copy and stripe lemmas to the default-key update wrappers."""
import argparse
from concurrent.futures import ProcessPoolExecutor
import hashlib
import json
from pathlib import Path

from prove_transition3 import DIGEST, transition


def verify(task):
    images, bits, position, direct, empty = task
    case = transition(images, bits, position, False, direct=direct, empty=empty, local_default=True)
    return dict(bits=bits, stripePosition=position, direct=direct, empty=empty, initialFillScramble=case["scramble"] and not empty)


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    for name in ("original", "candidate", "report"):
        cli.add_argument(name, type=Path)
    cli.add_argument("--jobs", type=int, default=1)
    args = cli.parse_args()
    if args.jobs < 1:
        cli.error("jobs must be positive")
    images = args.original, args.candidate
    for image, side in zip(images, ("c", "rust")):
        assert hashlib.sha256(image.read_bytes()).hexdigest() == DIGEST[side]
    tasks = [(images, bits, pos, direct, empty) for bits in (64, 128)
             for pos in range(16) for direct, empty in ((False, False), (True, True), (True, False))]
    with ProcessPoolExecutor(min(args.jobs,len(tasks))) as pool:
        cases = list(pool.map(verify, tasks))
    args.report.write_text(json.dumps(dict(sha256=DIGEST, cases=cases,
        domain="Two pinned AMD64 ELFs with byte-identical readonly default secrets at their own addresses. "
               "Any valid nonwrapping 64-byte aligned state address. Every valid update that overflows the buffer, up to PTRDIFF_MAX.",
        prerequisites=["release-direct-update3.json", "release-buffer3.json"],
        observation="Both public updates preserve each ELF's exact secret pointer, agree on every other "
                    "state byte and return success. Each applied batch checks the local key address."), indent=2) + "\n")
