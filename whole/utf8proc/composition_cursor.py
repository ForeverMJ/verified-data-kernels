"""Inductive cursor and frame obligations for the two composition controllers."""
import z3 as z


def obligations():
    base, n, read, written, starter, probe = z.Ints("base n read written starter probe")
    c_cursor, c_end = z.Ints("c_cursor c_end")
    memory = z.Array("words", z.IntSort(), z.BitVecSort(32))
    joined = z.BitVec("composed", 32)
    cp = memory[read]
    # The C read cursor is a pointer; Rust uses a word index. A valid object
    # has representable size and an addressable one-past cursor in this model.
    domain = [base > 0, base % 4 == 0, n >= 0, 4*n <= 2**63-1, base+4*n < 2**64]
    def invariant(r, w, s):
        return z.And(0 <= w, w <= r, r <= n, z.Or(s == -1, z.And(0 <= s, s < w)))
    cases = {}
    def check(name, assumptions, result):
        solver = z.Solver()
        solver.add(*domain, *assumptions)
        assert solver.check() == z.sat, name
        solver.add(z.Not(result))
        assert solver.check() == z.unsat, name
        cases[name] = "unsat"

    check("entry", [], invariant(0,0,-1))
    step = [invariant(read,written,starter), read < n,
            c_cursor == base+4*read, c_end == base+4*n]
    # These are the four possible output actions of the checked loop body.
    for action in ("barrier", "newStarter", "appendMark", "compose"):
        combine = action == "compose"
        assumptions = step + ([starter >= 0] if combine else [])
        target = starter if combine else written
        value = joined if combine else cp
        out = z.Store(memory,target,value)
        next_written = written if combine else written+1
        next_starter = {"barrier":-1,"newStarter":written,
                        "appendMark":starter,"compose":starter}[action]
        check(action, assumptions, z.And(
            invariant(read+1,next_written,next_starter),
            c_cursor+4 == base+4*(read+1),
            (c_cursor+4 == c_end) == (read+1 == n),
            n-(read+1) < n-read,
            base <= base+4*target, base+4*target+3 < base+4*n,
            out[target] == value,
            z.Implies(probe != target,out[probe] == memory[probe]),
            z.Implies(z.And(probe > read, probe < n),out[probe] == memory[probe])))
    check("exit", [invariant(read,written,starter),read==n],
          z.And(written>=0,written<=n,base+4*written<=base+4*n))
    return cases
