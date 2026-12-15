"""Compare the pinned internal 24-bit block-header parsers and their output records."""
import argparse
import hashlib
import json
from pathlib import Path

from elftools.elf.elffile import ELFFile
import z3 as z

from prove_frame_magic import impossible


def check_body(path, rust):
    pattern = ("""48c7c0b8ffffff 4883fe03 7232 0fb737 0fb64f02 c1e110 09f1
               89f0 d1e8 83e003 c1e903 83e601 8902 897204 894a08 83f801
               740c 83f803 7508 48c7c0ecffffff c3 89c8 c3""" if rust else
               """f30f1efa 48c7c1b8ffffff 4883fe02 763b 0fb64702 0fb70f c1e010
               01c8 89c6 89c1 d1e8 83e101 c1ee03 83e003 894a04 b901000000
               8902 897208 83f801 740e 83f803 48c7c1ecffffff 480f45ce 4889c8 c3""")
    with path.open("rb") as f:
        elf = ELFFile(f)
        assert elf.little_endian and elf["e_machine"] == "EM_X86_64"
        symbol, = elf.get_section_by_name(".symtab").get_symbol_by_name("ZSTD_getcBlockSize")
        assert symbol["st_info"]["type"] == "STT_FUNC"
        pc, size = symbol["st_value"], symbol["st_size"]
        seg, = (s for s in elf.iter_segments() if s["p_type"] == "PT_LOAD" and
                s["p_flags"] == 5 and 0 <= pc-s["p_vaddr"] <= s["p_filesz"]-size)
        f.seek(seg["p_offset"] + pc - seg["p_vaddr"])
        assert f.read(size) == bytes.fromhex(pattern)
    return hex(pc)


def verify(original, candidate):
    entries = [check_body(path, rust) for path, rust in ((original, False), (candidate, True))]
    length = z.BitVec("length", 64)
    low = z.ZeroExt(16, z.BitVec("first_two_bytes", 16))
    high = z.ZeroExt(24, z.BitVec("third_byte", 8)) << 16
    c = low + high
    rust = low | high
    # All three input bytes are loaded before either implementation stores any
    # field. The three disjoint u32 writes may be reordered.
    c_fields = (z.LShR(c, 1) & 3, c & 1, z.LShR(c, 3))
    r_fields = (z.LShR(low, 1) & 3, low & 1, z.LShR(rust, 3))
    c_short, r_short = z.ULE(length, 2), z.ULT(length, 3)
    impossible(c_short != r_short)
    impossible(z.Or(*(a != b for a, b in zip(c_fields, r_fields))))
    c_type, _, c_size = c_fields
    r_type, _, r_size = r_fields
    error, short = (z.BitVecVal(k, 64) for k in (-20, -72))
    c_ret = z.If(c_short, short, z.If(c_type == 1, 1, z.If(c_type != 3, z.ZeroExt(32,c_size), error)))
    r_ret = z.If(r_short, short, z.If(r_type == 1, z.ZeroExt(32,r_type),
                                     z.If(r_type == 3, error, z.ZeroExt(32,r_size))))
    impossible(c_ret != r_ret)
    return dict(entries=entries, originalSha256=hashlib.sha256(original.read_bytes()).hexdigest(),
                candidateSha256=hashlib.sha256(candidate.read_bytes()).hexdigest(),
                scope="Manual AMD64 instruction summaries bound to complete local function bodies. All "
                      "24-bit headers and 64-bit input sizes. Below three bytes neither reads nor writes "
                      "caller memory. Otherwise they read three bytes, set blockType, lastBlock and "
                      "origSize at offsets 0, 4 and 8, and return the same size or error. Requires valid "
                      "ordinary storage; the order of disjoint record stores and input loads may differ.")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require assertions")
    cli = argparse.ArgumentParser()
    for name in ("original", "candidate", "report"):
        cli.add_argument(name, type=Path)
    args = cli.parse_args()
    args.report.write_text(json.dumps(verify(args.original, args.candidate), indent=2)+"\n")
