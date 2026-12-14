"""Cover each possible secret-length residue at the minimum XXH3 block size."""
import argparse
from concurrent.futures import ProcessPoolExecutor
from functools import partial
import json
from pathlib import Path

from prove_crossing3 import check, DIGEST


def verify(case,images):
    bits, size, pos = case
    result = check(images,bits,250,pos,1,external_size=size)
    return dict(bits=bits,secretBytes=size,**result)


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    for arg in ("original","candidate","report"):
        parser.add_argument(arg,type=Path)
    parser.add_argument("--workers",type=int,default=2)
    args=parser.parse_args()
    sizes=[*range(136,144),144,192,201]
    cases=[(bits,size,pos) for bits in (64,128) for size in sizes for pos in range((size-64)//8)]
    with ProcessPoolExecutor(max_workers=args.workers) as pool:
        results=list(pool.map(partial(verify,images=(args.original,args.candidate)),cases))
    coverage=[]
    for bits in (64,128):
        for size in sizes:
            group=[r for r in results if r["bits"]==bits and r["secretBytes"]==size]
            per_block=(size-64)//8
            assert [r["initialStripePosition"] for r in group]==list(range(per_block))
            assert all(r["preScrambleLanesCompared"]==(8 if r["initialStripePosition"]+4>=per_block else 0)
                       for r in group)
            coverage.append(dict(bits=bits,secretBytes=size,positions=list(range(per_block)),
                                 terminalScrambleHighBitCheckPosition=per_block-4))
    args.report.write_text(json.dumps(dict(sha256=DIGEST,caseCount=len(results),coverage=coverage,
        finalSecretByte="When the fourth stripe ends the block, flipping bit 7 of the final external secret byte leaves the eight pre-scramble lanes unchanged and flips exactly bit 63 of final accumulator lane seven.",
        stateAddress="0x60002000",inputAddress="0x60004001",secretAddress="0x60008003",
        domain="250 previously buffered bytes plus seven appended bytes. Every stripe position at each recorded external secret length. Arbitrary secret bytes, input bytes and lanes. Valid disjoint buffers; standard memcpy.",
        compared="Return and complete updated state; all source and secret accesses confined to the declared read-only input regions or the other modeled ABI regions."),indent=2)+"\n")
