"""Verify the public bufferless decoder queries on matching context fields."""
import argparse
import hashlib
import json
from pathlib import Path
import struct

from elftools.elf.elffile import ELFFile
import z3 as z

from prove_frame_magic import impossible


def inspect(path, rust):
    with path.open("rb") as f:
        elf = ELFFile(f)
        assert elf["e_machine"] == "EM_X86_64" and elf.little_endian

        def read(at, size, flags):
            seg, = (s for s in elf.iter_segments() if s["p_type"] == "PT_LOAD" and
                    s["p_flags"] == flags and 0 <= at - s["p_vaddr"] <= s["p_filesz"] - size)
            f.seek(seg["p_offset"] + at - seg["p_vaddr"])
            return f.read(size)

        def function(name):
            s, = elf.get_section_by_name(".dynsym").get_symbol_by_name(name)
            start, size = s["st_value"], s["st_size"]
            code = read(start, size, 5)
            body = code.removeprefix(bytes.fromhex("f30f1efa"))
            return start + size - len(body), body

        _, size_query = function("ZSTD_nextSrcSizeToDecompress")
        # mov rax,[rdi+0x74e0]; ret
        assert size_query == bytes.fromhex("488b87e0740000 c3")
        start, stage_query = function("ZSTD_nextInputType")
        # Both use a six-entry u32 table; the unsigned JA skips the load for
        # other stages. Decode the PC-relative displacement from the ELF.
        before, after = (("8b8f2c750000 83c1fe 31c0 83f905 770c 89c8 488d0d", "8b0481 c3")
                         if rust else ("8b872c750000 31d2 83e802 83f805 770a 488d15", "8b1482 89d0 c3"))
        prefix = bytes.fromhex(before)
        assert stage_query.startswith(prefix) and stage_query[len(prefix)+4:] == bytes.fromhex(after)
        displacement, = struct.unpack_from("<i", stage_query, len(prefix))
        table = start + len(prefix) + 4 + displacement
        return struct.unpack("<6I", read(table, 24, 4))


def verify(original, candidate):
    c, rust = inspect(original, False), inspect(candidate, True)
    assert c == rust
    stage = z.BitVec("stage", 32)
    c_index = stage - 2
    rust_index = stage + 0xfffffffe
    impossible(c_index != rust_index)
    impossible(z.ULE(c_index, 5) != z.And(z.UGE(stage, 2), z.ULE(stage, 7)))
    return dict(originalSha256=hashlib.sha256(original.read_bytes()).hexdigest(),
                candidateSha256=hashlib.sha256(candidate.read_bytes()).hexdigest(),
                stageResults2Through7=c, otherwise=0, expectedSizeFieldOffset=0x74e0,
                stageFieldOffset=0x752c, scope="Pinned Linux AMD64. Valid readable matching context fields, "
                "all 64-bit expected sizes and all 32-bit stage bit patterns at the binary level. "
                "Each query reads one field, returns directly, and has no caller-memory writes. "
                "Establishing matching fields across decoder transitions is separate.")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require assertions")
    cli = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        cli.add_argument(key, type=Path)
    args = cli.parse_args()
    args.report.write_text(json.dumps(verify(args.original, args.candidate), indent=2)+"\n")
