"""Check public XXH3 update wrappers with a direct-input batch of arbitrary length."""
from proof_checkpoint import resumable
import argparse
import hashlib
import json
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import angr
import consume_frame3
import prove_batch3
import prove_stripe3_loop
from prove_transition3 import DIGEST, transition, check_lengths


def verify(task):
    images,bits,position,external,distance,residue,empty=task
    result=transition(images,bits,position,external,distance,residue,direct=True,empty=empty)
    result["initialBuffer"]="empty" if empty else "1..256"
    return result


if __name__=="__main__":
    cli=argparse.ArgumentParser()
    for name in ("original","candidate","report"):
        cli.add_argument(name,type=Path)
    cli.add_argument("--jobs",type=int,default=1)
    cli.add_argument("--checkpoint-dir", type=Path, help="trusted local cache for completed proof cases")
    args=cli.parse_args()
    if args.jobs<1:
        cli.error("jobs must be positive")
    images=args.original,args.candidate
    for image,side in zip(images,("c","rust")):
        assert hashlib.sha256(image.read_bytes()).hexdigest()==DIGEST[side]
    tasks=[]
    for empty in (True,False):
        for bits in (64,128):
            tasks.extend((images,bits,pos,False,None,None,empty) for pos in range(16))
            for distance in range(5):
                residues=range(8) if distance>1 and not empty else (None,)
                tasks.extend((images,bits,None,True,distance,r,empty) for r in residues)
    workers=min(args.jobs,257)
    stripe_loops=[prove_stripe3_loop.check(images[1] if kind=="rust" else images[0],kind)
                  for kind in ("block","remainder","rust")]
    batches=[prove_batch3.check(img,rust,finish) for rust,img in enumerate(images)
             for finish in (False,True)]
    batches.append(prove_batch3.check(images[0],False,True,partial=True))
    frame=consume_frame3.verify(angr.Project(str(images[1]),auto_load_libs=False,use_sim_procedures=False))
    with ProcessPoolExecutor(workers) as pool:
        cases=list(pool.map(resumable(verify,args.checkpoint_dir,DIGEST),tasks))
        lengths=sorted(n for group in pool.map(check_lengths,[(images[0],range(i,257,workers))
                          for i in range(workers)]) for n in group)
        assert lengths==list(range(257))
    args.report.write_text(json.dumps(dict(sha256=DIGEST,cases=cases,stripeLoops=stripe_loops,
        batchController=batches,rustFrame=frame,inlineCopyLengths=lengths,
        domain="All valid nonoverlapping input ranges through PTRDIFF_MAX that leave over 256 bytes for direct processing. Any valid 64-byte aligned caller state address. Arbitrary inline 192-byte key or caller secret of any valid length at any valid disjoint nonwrapping address. Matching initial states with valid geometry.",
        observation="Compared direct-batch input and key addresses, number of stripes, all incoming accumulator lanes and initial position. After applying the stripe and batch relations, checked preceding-stripe retention, tail copy, complete 576-byte state and return. Uses the C inline byte-copy lemmas and standard disjoint memcpy semantics."),indent=2)+"\n")
