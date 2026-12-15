"""Check inductive summaries of the pinned x86-64 newline conversion loops."""
import argparse
import hashlib
import json
import struct
from pathlib import Path

import z3 as z
from elftools.elf.elffile import ELFFile


def prove(original, candidate):
    hashes = [hashlib.sha256(p.read_bytes()).hexdigest() for p in (original, candidate)]
    # The hand-transcribed basic blocks below apply to exactly these release images.
    if hashes != ["5f2fb00ee04b32b73b259632d4718369786297bcb3e70848eec6b387f84642cc",
                  "d956964d42eb47ad2ad76911319c0841b19bd447f05dd8aa7d945a6bc50f473f"]:
        raise ValueError("Re-audit both compiled loops before changing the image pins")
    with candidate.open("rb") as stream:
        elf = ELFFile(stream)
        ro = elf.get_section_by_name(".rodata")
        table = struct.unpack_from("<4I", ro.data(), 0x5cd80 - ro["sh_addr"])

    opt, word, look = z.BitVecs("options current following", 32)
    read, write, length, index = z.Ints("read write length index")
    memory = z.Array("memory", z.IntSort(), z.BitVecSort(32))
    entry = z.And(length > 0, length < 2**63, opt & 0x180 != 0, opt & 0x200 == 0)
    invariant = z.And(0 <= write, write <= read, read < length)
    assumptions = [entry, invariant, word == memory[read]]
    claims = []

    def check(name, claim):
        solver = z.Solver()
        solver.set(timeout=2000)
        solver.add(*assumptions, z.Not(claim))
        if solver.check() != z.unsat:
            raise ValueError(name + ": " + str(solver))
        claims.append(name)

    # C 2330..235b, 24d8..251c: signed length-1 comparison and sbb mask.
    c_peek = z.And(word == 13, length - 1 > read)
    c_next = read + z.If(z.And(c_peek, look == 10), 2, 1)
    mask = z.If(opt & 0x100 == 0, z.BitVecVal(-1, 32), z.BitVecVal(0, 32))
    replacement = z.If(opt & 0x80 != 0, (mask & 0x201e) + 10, (mask & 0xffffdff7) + 0x2029)
    c_out = z.If(z.Or(word == 13, word == 10, word == 0x85), replacement, word)

    # Rust 68f00..68f1e, 68fc0..69025: next-index comparison and rodata table.
    r_peek = z.And(word == 13, read + 1 < length)
    r_next = z.If(z.And(r_peek, look == 10), read + 2, read + 1)
    offset = z.LShR(opt, 5) & 12
    values = [z.BitVecVal(value, 32) for value in table]
    lookup = z.If(offset == 0, values[0], z.If(offset == 4, values[1],
                  z.If(offset == 8, values[2], values[3])))
    r_out = z.If(z.Or(r_peek, word == 10, word == 13, word == 0x85), lookup, word)
    check("zero cursors satisfy loop entry", z.substitute(invariant, (read, z.IntVal(0)), (write, z.IntVal(0))))
    check("identical lookahead guards", c_peek == r_peek)
    check("lookahead in bounds", z.Implies(c_peek, read + 1 < length))
    check("same word and next read index", z.And(c_out == r_out, c_next == r_next))
    check("advance, terminate and preserve cursor order", z.And(
        read < c_next, c_next <= length, write + 1 <= c_next, write < length))
    updated = z.Store(memory, write, c_out)
    check("all other words including unread suffix preserved",
          z.Implies(index != write, updated[index] == memory[index]))
    check("identical updated buffer", updated == z.Store(memory, write, r_out))
    return dict(sha256=dict(zip(("original", "candidate"), hashes)), table=table, obligations=claims,
                scope="Manually transcribed newline-pass summaries for positive signed lengths, "
                      "valid aligned nonwrapping buffers, either newline option set, STRIPCC clear. "
                      "Both append one word, stop when the next read index reaches length, and "
                      "pass the write count to the compose-bit check (C 2399, Rust 690d0). "
                      "Composition and stripping require separate evidence.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for name in ("original", "candidate", "report"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    args.report.write_text(json.dumps(prove(args.original, args.candidate), indent=2) + "\n")
