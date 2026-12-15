"""Prove long XXH3 digests with an arbitrary valid external secret size."""
import argparse
from concurrent.futures import ProcessPoolExecutor
import hashlib
import json
from pathlib import Path

import claripy

from proof_checkpoint import resumable
from prove_update_loop import release_hashes

from prove_long_digest3 import STATE, caller_address, compare_long, setup


def verify_partition(task):
    images,layouts=task
    providers,hooks,total=setup(images)
    results=[]
    for count,distance,residue in layouts:
        # size = 64 + 8*per_block + remainder is a bijection between
        # legal (block count, remainder) pairs and sizes 136..PTRDIFF_MAX.
        per_block=claripy.BVS("block_count",60,explicit_name=True).zero_extend(4)
        largest=((1<<63)-1-64)//8
        valid=claripy.And(per_block.UGE(9),per_block.ULE(largest))
        remainder=(claripy.BVS("secret_size_mod8",3,explicit_name=True).zero_extend(61)
                   if residue is None else claripy.BVV(residue,64))
        size=(per_block<<3)+64+remainder
        key=claripy.BVS("key_address",64,explicit_name=True)
        valid=claripy.And(valid,key!=0,key.ULE(~size))
        state_ptr=caller_address("state_address",576,64,STATE)
        k=max(0,(count-1)//64)
        # Distance zero groups all positions with at least k+1 stripes
        # remaining. Positive distances cross the block on that stripe.
        pos=per_block-distance
        if distance==0:
            pos=claripy.BVS("stripe_pos",64,explicit_name=True)
            valid=claripy.And(valid,pos.ULT(per_block-k))
        used=claripy.BVV(count,32)
        if count>64:
            used=used+claripy.BVS("offset",6,explicit_name=True).zero_extend(26)
        fields=claripy.BVS("initial_state",576*8,explicit_name=True).chop(8)
        for offset,word in ((512,used),(520,pos),(528,total),(536,per_block),
                            (544,size-64),(568,key)):
            fields[offset:offset+word.size()//8]=word.reversed.chop(8)
        state=claripy.Concat(*fields)
        windows=[(key+size-80,claripy.BVS("key_tail",80*8,explicit_name=True),key,size),
                 (key+pos*8,claripy.BVS("active_key",80*8,explicit_name=True),key,size),
                 (key,claripy.BVS("key_head",136*8,explicit_name=True),key,size)]
        if count>64:
            windows.append((state_ptr+256+used.zero_extend(32)-64,claripy.BVS("last",512,explicit_name=True),state_ptr,576))
        for bits in (64,128):
            products=compare_long(providers,images,bits,state,[],hooks,windows,distance!=0,precondition=valid)
            results.append(dict(bufferedMin=count,bufferedMax=count+63 if count>64 else count,
                                secretLengthMod8=residue,scrambleOnStripe=distance or None,returnBits=bits,pairedProducts=products))
    return results


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    for key in ("original","candidate","report"):
        parser.add_argument(key,type=Path)
    parser.add_argument("--jobs",type=int,default=1)
    parser.add_argument("--checkpoint-dir",type=Path,help="trusted completed layout proofs")
    args=parser.parse_args()
    if args.jobs<1:
        parser.error("jobs must be positive")
    images=(args.original,args.candidate)
    hashes=release_hashes(*images)
    layouts=[]
    for count in (193,129,65):
        k=(count-1)//64
        for distance in range(k+1):
            # When the last of several stripes triggers mixing, the active
            # and end-of-secret read windows can coincide. Split their eight
            # relative byte alignments to reduce solver memory consumption.
            residues=range(8) if k>=2 and distance==k else (None,)
            layouts.extend((count,distance,residue) for residue in residues)
    layouts.extend((count,0,None) for count in range(65))
    workers=min(len(layouts),args.jobs)
    check=resumable(verify_partition,args.checkpoint_dir,hashes)
    with ProcessPoolExecutor(workers,max_tasks_per_child=1) as pool:
        cases=sorted((case for batch in pool.map(check,[(images,[layout]) for layout in layouts]) for case in batch),
                     key=lambda c:(c["bufferedMin"],c["scrambleOnStripe"] or 0,c["secretLengthMod8"] or 0,c["returnBits"]))
    args.report.write_text(json.dumps(dict(originalSha256=hashlib.sha256(images[0].read_bytes()).hexdigest(),
        candidateSha256=hashlib.sha256(images[1].read_bytes()).hexdigest(),
        domain="Any valid disjoint external secret of 136..PTRDIFF_MAX bytes at any nonwrapping caller address. Any valid aligned state address. All total lengths 241..UINT64_MAX, buffered counts 0..256, legal stripe positions, accumulator, buffer and secret contents.",
        observation="Both complete return widths and read-only caller state. Standard disjoint memcpy semantics; fortified destination capacity checked. Each symbolic window load requires a unique relative offset and proved allocation bounds.",
        cases=cases),indent=2)+"\n")
