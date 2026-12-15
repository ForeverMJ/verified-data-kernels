"""Compare audited AMD64 summaries of ZSTD_readSkippableFrame and its call targets."""
import argparse
import hashlib
import json
from pathlib import Path
import struct

from elftools.elf.elffile import ELFFile
import z3 as z

from prove_frame_magic import impossible, verify as verify_classifiers


def check_calls(path, rust):
    # The summaries below are for this exact pair of ELF images.
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    expected = ("f28ab14aa604bfa8837fdc6b66810b71c03f0d41bb3dec4f427485575ac1a5f0" if rust else
                "5b40170a9b09d931c28c18f16c838a2d1bd5e550aac70b6f57e384802f9b06d4")
    if digest != expected:
        raise ValueError("re-audit reader instructions before using another image")
    with path.open("rb") as f:
        elf = ELFFile(f)
        def read(at, n):
            offset, = elf.address_offsets(at, n)
            f.seek(offset)
            return f.read(n)
        symbol, = elf.get_section_by_name(".dynsym").get_symbol_by_name("ZSTD_readSkippableFrame")
        calls = [(0xbc8ec, "memmove")] if rust else [
            (0xa29a9, "ZSTD_isSkippableFrame"), (0xa29eb, "ZSTD_isSkippableFrame"), (0xa2a1a, "memcpy")]
        for pc, name in calls:
            assert symbol["st_value"] <= pc < symbol["st_value"] + symbol["st_size"]
            if rust:
                ins = read(pc, 6)
                assert ins[:2] == bytes.fromhex("ff15")
                slot = pc + 6 + struct.unpack_from("<i", ins, 2)[0]
            else:
                ins = read(pc, 5)
                assert ins[0] == 0xe8
                plt = pc + 5 + struct.unpack_from("<i", ins, 1)[0]
                stub = read(plt, 10)
                assert stub[:6] == bytes.fromhex("f30f1efa ff25")
                slot = plt + 10 + struct.unpack_from("<i", stub, 6)[0]
            section = elf.get_section_by_name(".rela.dyn" if rust else ".rela.plt")
            reloc, = (r for r in section.iter_relocations() if r["r_offset"] == slot)
            assert reloc["r_info_type"] == (6 if rust else 7) and reloc["r_addend"] == 0
            callee = elf.get_section(section["sh_link"]).get_symbol(reloc["r_info_sym"])
            assert callee.name == name
            assert (callee["st_shndx"] == "SHN_UNDEF") == (name in ("memcpy", "memmove"))
    return digest


def verify(original, candidate):
    hashes = [check_calls(path, rust) for path, rust in ((original, False), (candidate, True))]
    verify_classifiers(original, candidate)
    n, cap, dst, variant_out = z.BitVecs("length capacity destination variant_output", 64)
    magic, declared = z.BitVecs("magic declared", 32)
    width = z.ZeroExt(32, declared)
    valid = magic & 0xfffffff0 == 0x184d2a50
    short, bad_magic, small = [z.BitVecVal(i, 64) for i in (-72, -14, -70)]

    # C orders the length check before two alternative calls to the classifier.
    truncated = z.ULT(n, width + 8)
    c_result = z.If(z.ULE(n, 7), short, z.If(truncated, z.If(valid, short, bad_magic),
                    z.If(z.Not(valid), bad_magic, z.If(z.ULT(cap, width), small, width))))
    c_ok = z.And(z.UGT(n, 7), z.Not(truncated), valid, z.UGE(cap, width))
    # Rust selects either total size or the error in RBX and tests its unsigned range.
    selected = z.If(z.ULE(width + 8, n), width + 8, short)
    error = z.UGT(selected, z.BitVecVal(-120, 64))
    payload = selected - 8
    rust_result = z.If(z.ULT(n, 8), short, z.If(z.Not(valid), bad_magic,
                       z.If(error, selected, z.If(z.UGT(payload, cap), small, payload))))
    rust_ok = z.And(z.UGE(n, 8), valid, z.Not(error), z.ULE(payload, cap))
    impossible(c_result != rust_result)
    impossible(c_ok != rust_ok)
    c_copy = z.And(c_ok, width != 0, dst != 0)
    rust_copy = z.And(rust_ok, dst != 0, payload != 0)
    impossible(c_copy != rust_copy)
    impossible(z.And(c_copy, width != payload))
    c_store, rust_store = (z.And(ok, variant_out != 0) for ok in (c_ok, rust_ok))
    impossible(c_store != rust_store)
    impossible(z.And(c_store, magic - 0x184d2a50 != magic + 0xe7b2d5b0))
    return dict(originalSha256=hashes[0], candidateSha256=hashes[1],
                scope="Hand-transcribed pinned AMD64 instruction summaries, local binding, valid stable inputs, "
                      "standard libc. Equal return for every size, capacity and header word. On success both "
                      "copy the same payload from src+8 to dst when nonempty and requested, then optionally "
                      "store the variant from the original magic. Copy ranges must be disjoint for C memcpy. "
                      "The variant output may alias the destination. No caller writes on error. "
                      "Header read order and count may differ; assumes readable ordinary nonvolatile storage.")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require assertions")
    parser = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    args.report.write_text(json.dumps(verify(args.original, args.candidate), indent=2)+"\n")
