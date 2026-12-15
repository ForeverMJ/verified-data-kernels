"""Check the pinned decompose_char terminal write and Hangul instruction summaries."""
import argparse
import hashlib
import json
import struct
from pathlib import Path

from elftools.elf.elffile import ELFFile
import z3 as z


def lump_actions(candidate, cp, category, flags):
    # -1 means pass through without clearing LUMP, even if a substitution
    # would happen to produce the input character itself.
    def select(cases, otherwise=-1):
        result = z.IntVal(otherwise) if isinstance(otherwise, int) else otherwise
        for condition, value in reversed(cases):
            result = z.If(condition, value, result)
        return result

    def one_of(*points):
        return z.Or(*[cp == point for point in points])

    newline = (flags & 0x180) == 0x180
    c_result = select([
        (category == 23, 32), (one_of(0x2018, 0x2019, 0x2bc, 0x2c8), 39),
        (z.Or(category == 13, cp == 0x2212), 45), (one_of(0x2044, 0x2215), 47),
        (cp == 0x2236, 58), (one_of(0x2039, 0x2329, 0x3008), 60),
        (one_of(0x203a, 0x232a, 0x3009), 62), (cp == 0x2216, 92),
        (z.Or((cp & 0xfffffffd) == 0x2c4, one_of(0x2038, 0x2303)), 94),
        (z.Or(category == 12, cp == 0x2cd), 95), (cp == 0x2cb, 96),
        (cp == 0x2223, 124), (cp == 0x223c, 126),
        (z.And(newline, z.ULE(category-24, 1)), 10)])

    # Tail at 689b9. Several jump-table slots dispatch back to this
    # block, including the U+2223 slot whose eventual result is '|'.
    tail = select([(category == 12, 95), (cp == 0x2cb, 96), (cp == 0x2cd, 95),
                   (cp == 0x2223, 124), (cp == 0x223c, 126),
                   (z.And(z.Or(category == 24, category == 25), (~flags & 0x180) == 0), 10)])
    targets = {0x687c9: 45, 0x68924: 92, 0x6894d: 47, 0x68993: 62,
               0x6899d: 60, 0x689af: 94, 0x689d7: 58, 0x689b9: tail}
    choices = []
    with candidate.open("rb") as stream:
        section = ELFFile(stream).get_section_by_name(".rodata")
        for base, start, count in ((0x819c, 0x2038, 13), (0x81d0, 0x2212, 37)):
            pos = base - section["sh_addr"]
            if not 0 <= pos <= section["sh_size"] - 4*count:
                raise ValueError("jump table outside rodata")
            stream.seek(section["sh_offset"] + pos)
            offsets = struct.unpack(f"<{count}i", stream.read(4*count))
            choices.extend((cp == start+i, targets[base+off]) for i, off in enumerate(offsets))
    rust_result = select([
        (category == 23, 32),
        (z.Or(z.ULT(cp-0x2018, 2), one_of(0x2bc, 0x2c8)), 39),
        (category == 13, 45), *choices,
        (one_of(0x2329, 0x3008), 60), (one_of(0x232a, 0x3009), 62),
        (one_of(0x2303, 0x2c4, 0x2c6), 94)], tail)
    return c_result, rust_result


def verify(original, candidate):
    images = {side: hashlib.sha256(path.read_bytes()).hexdigest()
              for side, path in (("original", original), ("candidate", candidate))}
    if images != {"original": "5f2fb00ee04b32b73b259632d4718369786297bcb3e70848eec6b387f84642cc",
                  "candidate": "d956964d42eb47ad2ad76911319c0841b19bd447f05dd8aa7d945a6bc50f473f"}:
        raise ValueError("re-audit the instruction summaries for these images")
    claims = []

    def prove(label, assumptions, conclusion):
        solver = z.Solver()
        solver.set(timeout=2000)
        solver.add(*assumptions, z.Not(conclusion))
        if solver.check() != z.unsat:
            raise ValueError(label)
        claims.append(label)

    cp, flags = z.BitVecs("codepoint options", 32)
    c_hangul = z.And((flags & 24) != 0, z.ULE(cp - 0xac00, 0x2ba3))
    rust_skips = z.Or((flags & 24) == 0, z.ULT(cp - 0xd7a4, 0xffffd45c))
    prove("identical normalization dispatch to Hangul", [z.ULE(cp, 0x10ffff)],
          c_hangul == z.Not(rust_skips))

    # C 1ac3..1ae8 and 1ba0..1bc0 split on REJECTNA before
    # testing IGNORE and STRIPNA. Rust 68633..68664 uses a common tail.
    category, kind, decomp, fold = z.BitVecs("category kind decomp fold", 16)
    prop20 = z.BitVec("property_byte_20", 8)
    cl, ch = z.Extract(7, 0, flags), z.Extract(15, 8, flags)
    unassigned = category == 0
    ignored = z.And(cl & 0x20 != 0, prop20 & 4 != 0)
    # -4 and 0 are terminal returns; 1 denotes continuing to the LUMP test.
    c_filter = z.If(cl & 0x40 != 0,
                    z.If(unassigned, -4, z.If(ignored, 0, 1)),
                    z.If(ignored, 0, z.If(z.And(ch & 0x40 != 0, unassigned), 0, 1)))
    rust_filter = z.If(z.And(flags & 0x40 != 0, unassigned), -4,
                       z.If(ignored, 0, z.If(z.And(flags & 0x4000 != 0, unassigned), 0, 1)))
    prove("same reject, drop or continue before punctuation substitution", [], c_filter == rust_filter)
    prove("same entry guard for punctuation substitution", [],
          (ch & 0x10 != 0) == (flags & 0x1000 != 0))

    c_sub, rust_sub = lump_actions(candidate, cp, category, flags)
    prove("same punctuation replacement or pass-through including both ELF jump tables",
          [z.ULE(cp, 0x10ffff)], c_sub == rust_sub)
    prove("substitution clears only LUMP in the options",
          [], z.Concat(z.Extract(31,16,flags), ch & 0xef, cl) == (flags & 0xffffefff))

    # After the LUMP decision the effective options and property record
    # must correspond. Negative tags designate direct actions. A value
    # in 0..65534 identifies the exact recursive sequence argument.
    c_terminal = z.If(ch & 8 != 0, -2, -1)
    c_recursive = z.If(z.And(flags & 24 != 0, decomp != 0xffff,
                             z.Or(kind == 0, cl & 4 != 0)), z.BV2Int(decomp), c_terminal)
    c_action = z.If(z.And(ch & 0x20 != 0, z.ULE(category-6, 2)), -3,
                    z.If(z.And(ch & 4 != 0, fold != 0xffff), z.BV2Int(fold), c_recursive))
    # Rust 6866f..6868f sign-extends the category before subtracting
    # six; 68823..68869 tries fold first, then decomposition and CHARBOUND.
    r_terminal = z.If(flags & 0x800 == 0, -1, -2)
    r_recursive = z.If(z.Or(cl & 24 == 0, decomp == 0xffff), r_terminal,
                       z.If(z.Or(flags & 4 != 0, kind == 0), z.BV2Int(decomp), r_terminal))
    r_action = z.If(z.And(flags & 0x2000 != 0, z.ULT(z.SignExt(16, category)-6, 3)), -3,
                    z.If(z.Or(flags & 0x400 == 0, fold == 0xffff), r_recursive, z.BV2Int(fold)))
    prove("same drop, ordinary, boundary or exact recursive sequence after substitution",
          [], c_action == r_action)

    # C 1cff..1d86 and Rust 68694..68779 use different reciprocal
    # multipliers. Exhaust the input range before checking output capacity.
    for s in range(11172):
        c_l = (s * 0x6f74ae27) >> 40
        c_v = ((((s - c_l*588) >> 2) * 0x24924925) >> 32)
        c_q = (((s * (0x92492493 - 2**32)) >> 32) + s) >> 4
        c_t = s - c_q * 28
        r_l = (s * 0x6f75) >> 24
        r_v = ((s - r_l*588) * 0x925) >> 16
        r_t = s - ((((s >> 2) * 0x4925) >> 17) * 28)
        c_values = [0x1100+c_l, 0x1161+c_v] + ([0x11a7+c_t] if c_t else [])
        r_values = [0x1100 | r_l, 0x1161+r_v] + ([0x11a7+r_t] if r_t else [])
        if c_values != r_values:
            raise ValueError(f"Hangul U+{0xac00+s:04X}")

    cap, dest, offset = z.BitVecs("capacity destination byte_offset", 64)
    valid = [cap >= 0, z.Implies(dest == 0, cap == 0)]
    for words in (1, 2, 3):
        # C tests capacity before its successive 4-byte stores. Rust
        # guards its single store or copies 4*min(capacity, words) bytes.
        # Two words also covers the sentinel/codepoint boundary result.
        stores = z.Or(*[z.And(cap > i, z.UGE(offset, 4*i), z.ULT(offset, 4*i+4))
                        for i in range(words)])
        if words == 3:
            last = z.If(z.ULT(cap-1, 2), cap-1, z.BitVecVal(2, 64))
            size = 4*last + 4
        elif words == 2:
            size = z.If(cap == 1, z.BitVecVal(4, 64), z.BitVecVal(8, 64))
        else:
            size = z.BitVecVal(4, 64)
        copy = z.And(dest != 0, cap > 0, z.ULT(offset, size))
        prove(f"same destination byte footprint for {words} output words", valid, stores == copy)
        prove(f"zero capacity suppresses all {words}-word terminal writes", [cap == 0],
              z.Not(z.Or(stores, copy)))
    return dict(images=images, hangulSyllables=11172, obligations=claims,
                scope="Manual summaries of the two pinned Linux AMD64 releases. "
                      "Hangul dispatch and output values, and byte footprints of ordinary, "
                      "boundary and Hangul terminals for nonnegative capacities backed by valid storage. "
                      "Option and record fields are arbitrary in the reject/drop and post-substitution dispatch summaries. "
                      "The punctuation summary uses both compiled Rust jump tables. Recursive calls and boundary-state effects are separate.")


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        cli.add_argument(key, type=Path)
    args = cli.parse_args()
    args.report.write_text(json.dumps(verify(args.original, args.candidate), indent=2) + "\n")
