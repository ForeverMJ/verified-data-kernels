"""Decode complete AMD64 function bodies for context-independent Zstandard queries."""
import argparse
import hashlib
import json
from pathlib import Path

from elftools.elf.elffile import ELFFile


QUERIES = ("ZSTD_versionNumber", "ZSTD_versionString", "ZSTD_isDeterministicBuild",
           "ZSTD_minCLevel", "ZSTD_defaultCLevel", "ZSTD_maxCLevel", "ZSTD_CStreamInSize",
           "ZSTD_DStreamInSize", "ZSTD_DStreamOutSize")


def inspect(path):
    values = {}
    with path.open("rb") as stream:
        elf = ELFFile(stream)
        assert elf["e_machine"] == "EM_X86_64" and elf.little_endian and elf.elfclass == 64
        segments = [s for s in elf.iter_segments() if s["p_type"] == "PT_LOAD"]
        def segment(address, size):
            match, = (s for s in segments if s["p_vaddr"] <= address and
                      address + size <= s["p_vaddr"] + s["p_filesz"])
            stream.seek(match["p_offset"] + address - match["p_vaddr"])
            return match
        for name in QUERIES:
            symbol, = elf.get_section_by_name(".dynsym").get_symbol_by_name(name)
            assert symbol["st_info"]["type"] == "STT_FUNC"
            pc, size = symbol["st_value"], symbol["st_size"]
            assert segment(pc, size)["p_flags"] == 5
            code = stream.read(size).removeprefix(bytes.fromhex("f30f1efa"))
            if name == "ZSTD_versionString":
                assert len(code) == 8 and code[:3] == bytes.fromhex("488d05") and code[-1] == 0xc3
                target = pc + size - 1 + int.from_bytes(code[3:7], "little", signed=True)
                region = segment(target, 1)
                assert region["p_flags"] == 4
                bound = region["p_vaddr"] + region["p_filesz"] - target
                string, terminator, _ = stream.read(min(bound, 256)).partition(b"\0")
                assert terminator
                values[name] = string.decode("ascii")
            else:
                assert len(code) == 6 and code[0] == 0xb8 and code[-1] == 0xc3
                values[name] = int.from_bytes(code[1:5], "little", signed=name.endswith("CLevel"))
    return values


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    if not __debug__:
        raise RuntimeError("instruction checks require assertions")
    ref = inspect(args.original)
    assert ref == inspect(args.candidate)
    args.report.write_text(json.dumps(dict(functions=ref,
        originalSha256=hashlib.sha256(args.original.read_bytes()).hexdigest(),
        candidateSha256=hashlib.sha256(args.candidate.read_bytes()).hexdigest(),
        scope="Valid Linux AMD64 calls, fixed ELF mappings, local symbol binding. Numeric returns "
              "and stable read-only version string contents. Each body returns directly without writes."),
        indent=2) + "\n")
