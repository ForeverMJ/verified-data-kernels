"""Prove that lazy starter-property lookup is consistent over a full composition pass."""
import argparse
import hashlib
import json
from pathlib import Path

import z3 as z

from prove_compose_entry import verify as verify_entry


def cache_obligations():
    words = z.Array("buffer", z.IntSort(), z.IntSort())
    record = z.Function("immutable_property_index", z.IntSort(), z.IntSort())
    starter, written, read, n, cls, maximum, joined = z.Ints("starter written read n cls maximum joined")
    cached = z.Int("cached_property")
    has_cache = z.Bool("has_cache")
    success = z.Bool("pair_matches")
    word = words[read]
    valid = lambda cp: z.And(cp >= 0, cp < 0x110000)
    live = starter >= 0

    def invariant(buf, s, w, r, maximum_class, has, index):
        return z.And(0 <= w, w <= r, r <= n, maximum_class >= -1, maximum_class <= 255,
                     z.Or(s == -1, z.And(s >= 0, s < w, valid(buf[s]))),
                     z.Implies(has, z.And(s >= 0, index == record(buf[s]))))

    claims = []
    def check(name, assumptions, result):
        solver = z.Solver()
        solver.add(*assumptions)
        assert solver.check() == z.sat, name
        solver.add(z.Not(result))
        assert solver.check() == z.unsat, name
        claims.append(name)

    inv = invariant(words, starter, written, read, maximum, has_cache, cached)
    check("empty starter and empty cache at entry", [n > 0],
          invariant(words,-1,0,0,-1,False,cached))
    domain = [inv, read < n, cls >= 0, cls <= 255, valid(joined)]
    eligible = z.And(valid(word), live, cls > maximum)
    looked_up = z.Bool("used_table_instead_of_hangul")
    domain.append(z.Implies(looked_up, eligible))
    lookup = z.If(has_cache,cached,record(words[starter]))
    check("lazy lookup equals fresh Rust lookup", domain+[looked_up],
          lookup == record(words[starter]))
    hit = z.And(eligible,success)
    actions = {"compose":hit, "barrier":z.Not(valid(word)),
               "newStarter":z.And(valid(word),z.Not(hit),cls==0),
               "appendMark":z.And(valid(word),z.Not(hit),cls!=0)}
    check("exactly one output action",domain,z.PbEq([(g,1) for g in actions.values()],1))
    for action,guard in actions.items():
        combine = action=="compose"
        target = starter if combine else written
        output = z.Store(words,target,joined if combine else word)
        w = written if combine else written+1
        s = {"barrier":-1, "newStarter":written}.get(action, starter)
        m = {"barrier":-1, "newStarter":-1, "appendMark":z.If(cls>maximum,cls,maximum)}.get(action,maximum)
        # Appending a nonstarter can retain a previously cached record or
        # retain one fetched on this iteration. All other actions clear it.
        has = z.Or(has_cache,looked_up) if action=="appendMark" else False
        index = z.If(looked_up,lookup,cached)
        check(action+" preserves cache and starter relation",domain+[guard],
              invariant(output,s,w,read+1,m,has,index))
    # If a successful composition kept the old cache, a new starter word
    # could require a different property row even though its slot is unchanged.
    stale = z.Solver()
    stale.add(*domain, hit, has_cache, record(joined) != cached)
    stale.add(z.Not(invariant(z.Store(words,starter,joined),starter,written,read+1,
                              maximum,True,cached)))
    assert stale.check() == z.sat
    return claims


def prove(original, candidate):
    # Checks the lookup, invalidation and append blocks in both releases,
    # along with the immutable property tables and resolved table pointers.
    from prove_composition_tables import composition_arrays
    assert composition_arrays(original, False) == composition_arrays(candidate, True)
    verify_entry(original, False)
    verify_entry(candidate, True)
    claims = cache_obligations()
    return dict(staleCacheNegativeControl="sat", sha256={side:hashlib.sha256(path.read_bytes()).hexdigest()
                        for side,path in (("original",original),("candidate",candidate))},
                obligations=claims,
                scope="Pinned AMD64 composition step. Given the matched output action and a valid "
                      "combined scalar on a hit, the C starter-property cache always yields the same "
                      "record as a fresh Rust lookup, for arbitrary step histories and input words. "
                      "An immutable property table and valid nonwrapping caller buffer are assumed.")


if __name__ == "__main__":
    if not __debug__: raise RuntimeError("checks require assertions")
    p=argparse.ArgumentParser()
    for name in ("original","candidate","report"): p.add_argument(name,type=Path)
    a=p.parse_args()
    a.report.write_text(json.dumps(prove(a.original,a.candidate),indent=2)+"\n")
