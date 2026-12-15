"""Compare all nine XXH3 one-shot exports for messages through 240 bytes."""
import argparse
from concurrent.futures import ProcessPoolExecutor
import hashlib
import json
import sys
from pathlib import Path
from tempfile import NamedTemporaryFile

import claripy
from prove_short_digest3 import SECRET, compare_products, projects
from prove_update_loop import DIGEST, release_hashes
from proof_checkpoint import resumable

def shot(projs,imgs,n,bits,mode,null=False):
    seed=claripy.BVS("seed",64,explicit_name=True)
    data=claripy.BVS("message",8*max(1,n),explicit_name=True)
    secret=claripy.BVS("key",136*8,explicit_name=True)
    raw=claripy.BVS("key_size",63,explicit_name=True).zero_extend(1)
    size=claripy.If(raw.ULT(136),claripy.BVV(136,64),raw)
    message_address=claripy.BVS("message_address",64,explicit_name=True)
    source=0 if null else claripy.If(claripy.Or(message_address==0,message_address.UGT((1<<64)-1-n)),
                                     claripy.BVV(0x60004001,64),message_address)
    raw_key=claripy.BVS("key_address",64,explicit_name=True)
    key=claripy.If(claripy.Or(raw_key==0,raw_key.UGT(~size)),claripy.BVV(SECRET,64),raw_key)
    windows=[(source,data,source,n)] if n else []
    args=[source,n]
    types=["void *","unsigned long"]
    name=f"XXH3_{bits}bits"+mode
    if mode=="alias":name="XXH128"
    if "Secret" in mode:
        args.extend([key,size])
        types.extend(["void *","unsigned long"])
        windows.append((key,secret,key,size))
    if "Seed" in mode or mode=="alias":
        types.append("unsigned long")
        args.append(seed)
    call=name,args,"unsigned long f("+", ".join(types)+")"
    count=compare_products(projs,imgs,bits,call,None,[],[data,seed,size,message_address,raw_key,secret],read_windows=windows)
    return dict(name=name,length=n,products=count,nullInput=null)


def prove_length(task):
    (projs, imgs), n = task
    cases = []
    for bits in (64, 128):
        modes = ["", "_withSeed", "_withSecret", "_withSecretandSeed"]
        if bits == 128:
            modes.append("alias")
        for mode in modes:
            cases.append(shot(projs, imgs, n, bits, mode))
            if n == 0:
                cases.append(shot(projs, imgs, n, bits, mode, True))
    return cases


def partition(task):
    imgs, lengths, checkpoint, hashes = task
    projs = projects(imgs)
    check = resumable(prove_length, checkpoint, hashes)
    cases = []
    for n in lengths:
        cases.extend(check(((projs, imgs), n)))
        print(f"Verified all short one-shot exports for length {n}", file=sys.stderr, flush=True)
    return cases


def check_coverage(cases):
    names = {"XXH128"} | {
        f"XXH3_{bits}bits{suffix}" for bits in (64, 128)
        for suffix in ("", "_withSeed", "_withSecret", "_withSecretandSeed")
    }
    expected = {(name, n, False) for name in names for n in range(241)}
    expected.update((name, 0, True) for name in names)
    observed = {(c["name"], c["length"], c["nullInput"]) for c in cases}
    if observed != expected or len(cases) != len(expected):
        raise ValueError("incomplete or duplicated XXH3 short one-shot coverage")


def verified_images(original, candidate, native_report):
    if native_report is None:
        return release_hashes(original, candidate)
    hashes = {k: hashlib.sha256(p.read_bytes()).hexdigest()
              for k, p in (("c", original), ("rust", candidate))}
    native = json.loads(native_report.read_text())
    if hashes["c"] != DIGEST["c"] or hashes["rust"] != native["downstream"]["replacementSha256"]:
        raise ValueError("short proof inputs differ from the pinned C or native-tested Rust image")
    return hashes


if __name__=="__main__":
    cli=argparse.ArgumentParser()
    for name in ("original","candidate","report"):
        cli.add_argument(name,type=Path)
    cli.add_argument("--jobs",type=int,default=1)
    cli.add_argument("--checkpoint-dir", type=Path, help="Trusted local cache of completed lengths")
    cli.add_argument("--native-report",type=Path,help="Bind a new repair to its completed downstream replay")
    args=cli.parse_args()
    if not __debug__:
        raise RuntimeError("proofs require Python assertions")
    if args.jobs<1:
        cli.error("jobs must be positive")
    imgs=args.original,args.candidate
    hashes=verified_images(*imgs,args.native_report)
    workers=min(args.jobs,241)
    if workers == 1:
        cases = partition((imgs, range(241), args.checkpoint_dir, hashes))
    else:
        tasks = [(imgs, range(i, 241, workers), args.checkpoint_dir, hashes) for i in range(workers)]
        with ProcessPoolExecutor(workers) as pool:
            cases = [case for batch in pool.map(partition, tasks) for case in batch]
    check_coverage(cases)
    cases.sort(key=lambda c:(c["name"],c["length"],c["nullInput"]))
    with NamedTemporaryFile(mode="w", dir=args.report.parent, delete=False) as tmp:
        tmp.write(json.dumps(dict(sha256=hashes,cases=cases,
        domain="Linux AMD64, lengths 0..240, all bytes at arbitrary nonnull nonwrapping input addresses, null pointer also checked at length zero. All seeds, caller secrets of every valid size at arbitrary valid disjoint nonwrapping addresses, arbitrary contents. ELF-local call binding.",
        observation="Complete 64-bit or 128-bit one-shot return, including XXH128 alias."),indent=2)+"\n")
    Path(tmp.name).replace(args.report)
