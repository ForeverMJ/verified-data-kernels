"""Compare state-backed classic updates with individually disjoint C copy operations."""
import argparse
import ctypes as ct
import hashlib
import json
from pathlib import Path


def layouts(size, buffer, stripe, used):
    for n in range(1, size+1):
        space = stripe-used
        prefix = space if used and n >= space else 0
        direct, tail = divmod(n-prefix, stripe)
        consumed = direct * stripe
        for start in range(size-n+1):
            if prefix and abs(start-(buffer+used)) < prefix:
                continue
            # consumeLong has restrict-qualified accumulator and input pointers.
            # Only bytes actually read as stripes must be disjoint from acc.
            stripe_start = start + prefix
            if consumed and stripe_start < buffer and stripe_start + consumed > buffer - stripe:
                continue
            target = buffer if prefix or consumed else buffer+used
            if tail and abs(stripe_start+consumed-target) < tail:
                continue
            yield start, n


def check_width(images, bits):
    ptr = ct.c_void_p
    word = ct.c_uint32 if bits == 32 else ct.c_uint64
    size, buffer, stripe = (48,24,16) if bits == 32 else (88,40,32)
    operations = []
    # Word arrays give the frozen ABI's required alignment and storage size.
    for lib in images:
        def bind(name, returns, *args):
            fn = getattr(lib, f"XXH{bits}_{name}")
            fn.argtypes, fn.restype = args, returns
            return fn
        operations.append((bind("reset",ct.c_int,ptr,word), bind("update",ct.c_int,ptr,ptr,ct.c_size_t),
                           bind("digest",word,ptr), (word*(size//ct.sizeof(word)))()))
    total = different = 0
    first = None
    warm = bytes((83+19*i) % 256 for i in range(stripe))
    for used in range(stripe):
        seeds = []
        for reset, update, _, state in operations:
            assert reset(state, 7) == 0 and update(state, warm, used) == 0
            seeds.append(bytes(state))
        assert seeds[0] == seeds[1]
        for start, n in layouts(size,buffer,stripe,used):
            observations = []
            for (_, update, digest, state), seed in zip(operations,seeds):
                ct.memmove(state,seed,size)
                status = update(state,ct.addressof(state)+start,n)
                # Reject a corrupt buffered count before passing it to digest.
                if status != 0 or int.from_bytes(bytes(state)[buffer+stripe:buffer+stripe+4],"little") >= stripe:
                    raise ValueError((bits,used,start,n,"invalid status or buffered count"))
                observations.append((bytes(state),digest(state)))
            total += 1
            if observations[0] != observations[1]:
                different += 1
                if first is None:
                    first = dict(used=used,inputOffset=start,length=n,
                                 originalDigest=observations[0][1],candidateDigest=observations[1][1])
    return dict(width=bits,cases=total,mismatches=different,first=first)


def check(original,candidate):
    images = [ct.CDLL(str(p.resolve())) for p in (original,candidate)]
    return dict(sha256={s:hashlib.sha256(p.read_bytes()).hexdigest()
                        for s,p in (("original",original),("candidate",candidate))},
                cases=[check_width(images,bits) for bits in (32,64)])


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require assertions")
    parser = argparse.ArgumentParser()
    for arg in ("original","candidate"):
        parser.add_argument(arg,type=Path)
    args = parser.parse_args()
    report = check(args.original,args.candidate)
    print(json.dumps(report))
    if any(row["mismatches"] for row in report["cases"]):
        raise SystemExit("Classic xxHash update disagrees for state-backed input with disjoint C copies")
