"""Check XXH3_generateSecret argument rejection without mapping a caller buffer."""
import argparse
import hashlib
import json
from pathlib import Path

import claripy

from prove_short_digest3 import paths, sat
from prove_update_loop import DIGEST


def rejected(image):
    dst, size, seed, length = [claripy.BVS(name,64) for name in ("destination","capacity","seed","length")]
    short = claripy.If(size.ULT(136),size,claripy.BVV(135,64))
    nonzero = claripy.If(length==0,claripy.BVV(1,64),length)
    families = {"nullDestination":[0,size,seed,length], "shortDestination":[dst,short,seed,length],
                "missingNonemptySeed":[dst,size,0,nonzero]}
    counts = {}
    for name, args in families.items():
        returns = paths(image,"XXH3_generateSecret",args,
                        signature="int f(void *,unsigned long,void *,unsigned long)",
                        inputs=[dst,size,seed,length],stack_canary=True)
        assert not sat(claripy.Not(claripy.Or(*(g for g,_ in returns))))
        assert all(not sat(claripy.And(g,v!=1)) for g,v in returns)
        counts[name] = len(returns)
    return counts


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for name in ("original","candidate","report"):
        parser.add_argument(name,type=Path)
    args = parser.parse_args()
    cases = {}
    for side, image in (("c",args.original),("rust",args.candidate)):
        assert hashlib.sha256(image.read_bytes()).hexdigest() == DIGEST[side]
        cases[side] = rejected(image)
    args.report.write_text(json.dumps(dict(sha256=DIGEST,cases=cases,
        domain="Any null destination, any output size below 136, or a null seed with nonzero seed size. "
               "Other argument words unrestricted.",
        result="Both binaries return XXH_ERROR (1) without accessing caller storage."),
        indent=2) + "\n")
