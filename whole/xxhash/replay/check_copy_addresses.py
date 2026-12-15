"""Check all three state copies at arbitrary valid disjoint state addresses."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from capstone.x86 import X86_OP_MEM, X86_OP_REG
import z3

from check_leaf_repair import exported_code


def linear_moves(body, size):
    decoder = Cs(CS_ARCH_X86, CS_MODE_64)
    decoder.detail = True
    instructions = list(decoder.disasm(body, 0))
    assert sum(i.size for i in instructions) == len(body)
    assert instructions[-1].bytes == b"\xc3"
    registers = {}
    destination = [None] * size
    for i in instructions[:-1]:
        if i.mnemonic == "endbr64":
            continue
        assert i.mnemonic in {"movups", "movdqu", "mov"}
        dst, src = i.operands
        load = src.type == X86_OP_MEM
        mem, reg = (src, dst) if load else (dst, src)
        assert reg.type == X86_OP_REG and mem.type == X86_OP_MEM
        assert i.reg_name(reg.reg) in {"rax", "xmm0", "xmm1", "xmm2", "xmm3", "xmm4"}
        assert i.reg_name(mem.mem.base) == ("rsi" if load else "rdi")
        assert i.addr_size == 8 and not mem.mem.index and not mem.mem.segment and mem.size == reg.size
        start, end = mem.mem.disp, mem.mem.disp + mem.size
        assert 0 <= start < end <= size
        if load:
            registers[reg.reg] = list(range(start, end))
        else:
            destination[start:end] = registers[reg.reg]
    assert destination == list(range(size))


def rep_copy(body):
    # The pinned C function copies the first and last qwords directly, then
    # aligns its destination cursor and performs REP MOVSQ with DF clear.
    assert body == bytes.fromhex(
        "f30f1efa 488b06 4889f9 488d7f08 488947f8 488b8638020000 "
        "48898730020000 4883e7f8 4829f9 4829ce 81c140020000 c1e903 f348a5 c3")
    dst, src, index = z3.BitVecs("dst src index", 64)
    cursor = (dst + 8) & -8
    delta = dst - cursor
    count = z3.ZeroExt(32, z3.LShR(z3.Extract(31, 0, delta) + 576, 3))
    bounds = [dst != 0, src != 0, z3.ULE(dst, 2**64-1-576), z3.ULE(src, 2**64-1-576),
              dst & 7 == 0, z3.Or(z3.ULE(dst+576, src), z3.ULE(src+576, dst))]
    solver = z3.Solver()
    solver.add(*bounds, z3.ULT(index, 568))
    assert solver.check() == z3.sat
    solver.add(z3.Or(cursor != dst + 8, count != 71,
                     cursor + index != dst + 8 + index,
                     src - delta + index != src + 8 + index))
    assert solver.check() == z3.unsat
    # 71 qwords cover offsets [8,576), including the repeated last qword.
    assert list(range(8)) + list(range(8, 8 + 71 * 8)) == list(range(576))


def tail_copy(image, entry, body):
    assert len(body) == 11 and body[:7] == bytes.fromhex("ba40020000 ff25")
    slot = entry + len(body) + int.from_bytes(body[7:], "little", signed=True)
    relocations = subprocess.check_output(["readelf", "-rW", image], text=True)
    matching = [row for line in relocations.splitlines() if (row := line.split())
                and row[0] == f"{slot:016x}"]
    row, = matching
    assert row[2:] == ["R_X86_64_GLOB_DAT", "0000000000000000", "memmove@GLIBC_2.2.5", "+", "0"]


def check(original, repaired):
    images = [exported_code(path) for path in (original, repaired)]
    sizes = {"XXH32_copyState": 48, "XXH64_copyState": 88, "XXH3_copyState": 576}
    for name, size in sizes.items():
        if size == 576:
            rep_copy(images[0][name][1])
            tail_copy(repaired, *images[1][name])
        else:
            for exports in images:
                linear_moves(exports[name][1], size)
    return dict(sha256={k: hashlib.sha256(p.read_bytes()).hexdigest()
                        for k, p in (("c", original), ("rust", repaired))}, stateBytes=sizes,
                domain="Linux AMD64 System V, DF clear, valid naturally aligned disjoint states at arbitrary "
                       "nonwrapping addresses distinct from private frames. All initial source and destination bytes.",
                result="Each copies the entire source object representation into the destination. Source bytes "
                       "are preserved and there are no other caller-data writes. Embedded pointers are copied verbatim.",
                assumption="Standard libc memmove semantics for the repaired XXH3 tail call.")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require assertions")
    parser = argparse.ArgumentParser()
    for name in ("original", "candidate", "report"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    args.report.write_text(json.dumps(check(args.original, args.candidate), indent=2) + "\n")
