"""Check inductive summaries of the pinned x86-64 newline conversion loops."""
import argparse
import hashlib
import json
import struct
from pathlib import Path

import z3 as z
from elftools.elf.elffile import ELFFile


def check_noncompose_exit(image, start, test_and_transfer, end, epilogue):
    # The final rel32 in each matched sequence branches to the epilogue.
    # With COMPOSE clear C takes JE, Rust falls through JNE to MOV and JMP.
    with image.open("rb") as stream:
        elf = ELFFile(stream)
        symbol, = elf.get_section_by_name(".dynsym").get_symbol_by_name("utf8proc_normalize_utf32")
        section = elf.get_section(symbol["st_shndx"])
        assert section["sh_flags"] & 4
        for pc, raw in ((start, test_and_transfer), (end, epilogue)):
            assert symbol["st_value"] <= pc and pc+len(raw) <= symbol["st_value"]+symbol["st_size"]
            stream.seek(section["sh_offset"] + pc - section["sh_addr"])
            if stream.read(len(raw)) != raw:
                raise ValueError(f"unexpected normalize return block at {pc:x}")
        assert start + len(test_and_transfer) + int.from_bytes(
            test_and_transfer[-4:], "little", signed=True) == end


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
    entry = z.And(length > 0, length < 2**63, opt & 0x380 != 0)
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
    # C 235d..238c, 25d0..25fb and 26a0..26ac also handle STRIPCC.
    strip = opt & 0x200 != 0
    charbound = opt & 0x800 != 0
    c_line = z.Or(word == 13, word == 10, word == 0x85,
                  z.And(strip, z.ULE(word - 11, 1)))
    c_control = z.And(strip, z.Not(c_line), z.Or(z.ULE(word - 127, 32), z.ULE(word, 31)))
    c_drop = z.And(c_control, word != 9)
    c_check_previous = z.And(c_drop, charbound, write > 0)
    c_pop = z.And(c_check_previous, memory[write - 1] == 0xffffffff)
    c_write = z.If(c_drop, write - z.If(c_pop, 1, 0), write + 1)
    c_out = z.If(c_line, replacement, z.If(c_control, 32, word))

    # Rust 68f00..68f1e, 68fc0..69025: next-index comparison and rodata table.
    r_peek = z.And(word == 13, read + 1 < length)
    r_next = z.If(z.And(r_peek, look == 10), read + 2, read + 1)
    offset = z.LShR(opt, 5) & 12
    values = [z.BitVecVal(value, 32) for value in table]
    lookup = z.If(offset == 0, values[0], z.If(offset == 4, values[1],
                  z.If(offset == 8, values[2], values[3])))
    # Rust selects separate loops on STRIPCC and CHARBOUND. The two
    # stripping loops (68f30 and 69030) use <2 and <=1 for VT/FF.
    r_extra = z.If(charbound, z.ULE(word - 11, 1), z.ULT(word - 11, 2))
    r_line = z.Or(r_peek, word == 10, word == 13, word == 0x85, z.And(strip, r_extra))
    r_plain = z.And(z.UGE(word, 32), z.UGE(word - 127, 33))
    r_append = z.Or(r_line, z.Not(strip), r_plain, word == 9)
    r_out = z.If(r_line, lookup, z.If(z.Or(z.Not(strip), r_plain), word, 32))
    r_check_previous = z.And(charbound, z.Not(r_append), write > 0)
    r_write = z.If(r_append, write + 1,
                   z.If(z.And(r_check_previous, memory[write - 1] == 0xffffffff), write - 1, write))
    check("zero cursors satisfy loop entry", z.substitute(invariant, (read, z.IntVal(0)), (write, z.IntVal(0))))
    check("identical lookahead guards", c_peek == r_peek)
    check("lookahead in bounds", z.Implies(c_peek, read + 1 < length))
    check("both inspect previous output under the same in-bounds guard", z.And(
        c_check_previous == r_check_previous, z.Implies(r_check_previous, z.And(write - 1 >= 0, write - 1 < length))))
    check("same stores and next cursors", z.And(z.Not(c_drop) == r_append,
          z.Implies(r_append, c_out == r_out), c_next == r_next, c_write == r_write))
    check("advance, terminate and preserve cursor order", z.And(
        read < c_next, c_next <= length, 0 <= c_write, c_write <= c_next, write < length))
    updated = z.If(c_drop, memory, z.Store(memory, write, c_out))
    check("all other words including unread suffix preserved",
          z.Implies(index != write, updated[index] == memory[index]))
    check("identical updated buffer", updated == z.If(r_append, z.Store(memory, write, r_out), memory))
    check_noncompose_exit(original, 0x2399, bytes.fromhex("4c89c0 83e208 0f8421010000"),
                          0x24c6, bytes.fromhex("5b5d415c415d415e415fc3"))
    check_noncompose_exit(candidate, 0x690d0, bytes.fromhex("f6c208 7508 4c89c0 e948020000"),
                          0x69325, bytes.fromhex("4883c408 5b415c415d415e415f5dc3"))
    return dict(sha256=dict(zip(("original", "candidate"), hashes)), table=list(table), obligations=claims,
                noncomposeExit="With COMPOSE clear both move the write count from r8 to rax and "
                               "return via their private stack frames with no additional caller writes.",
                scope="Manually transcribed newline-pass summaries for positive signed lengths, "
                      "valid aligned nonwrapping buffers, any of mask 0x380 set. "
                      "Both handle CRLF, replacement, tab, dropped controls and CHARBOUND rewind, stop when the next read index reaches length, and "
                      "pass the write count to the compose-bit check (C 2399, Rust 690d0). "
                      "Subsequent composition requires separate evidence.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for name in ("original", "candidate", "report"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    args.report.write_text(json.dumps(prove(args.original, args.candidate), indent=2) + "\n")
