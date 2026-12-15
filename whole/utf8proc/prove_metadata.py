"""Check compiled version/error string selection and the exported UTF-8 class table."""
import argparse
import hashlib
import json
from pathlib import Path
from struct import unpack

from elftools.elf.elffile import ELFFile


def inspect(path, rust):
    with path.open("rb") as stream:
        elf = ELFFile(stream)
        assert elf["e_machine"] == "EM_X86_64" and elf.little_endian and elf.elfclass == 64
        segments = [s for s in elf.iter_segments() if s["p_type"] == "PT_LOAD"]
        symbols = elf.get_section_by_name(".dynsym")

        def read(addr, size, executable=False):
            for seg in segments:
                off = addr - seg["p_vaddr"]
                if 0 <= off <= seg["p_filesz"] - size:
                    assert seg["p_flags"] & 4 and not seg["p_flags"] & 2
                    assert not executable or seg["p_flags"] & 1
                    stream.seek(seg["p_offset"] + off)
                    return stream.read(size)
            raise ValueError(f"invalid image address {addr:#x}")

        def symbol(name, kind):
            sym, = symbols.get_symbol_by_name("utf8proc_" + name)
            assert sym["st_info"]["type"] == kind and isinstance(sym["st_shndx"], int)
            return sym

        def entry(name):
            addr = symbol(name, "STT_FUNC")["st_value"]
            return addr + (4 if read(addr, 4, True) == bytes.fromhex("f3 0f 1e fa") else 0)

        def rel32(addr, code=True):
            return unpack("<i", read(addr, 4, code))[0]

        def lea(addr, prefix):
            assert read(addr, 3, True) == bytes.fromhex(prefix)
            return addr + 7 + rel32(addr+3)

        def leaf(addr):
            ptr = lea(addr, "48 8d 05")
            assert read(addr+7, 1, True) == b"\xc3"
            return ptr

        def string(addr):
            value = bytearray()
            while (ch := read(addr+len(value), 1)) != b"\x00":
                value.extend(ch)
            return value.decode("ascii")

        pointers = {name: leaf(entry(name)) for name in ("version", "unicode_version")}
        pc = entry("errmsg")
        if not rust:
            assert read(pc, 4, True) == bytes.fromhex("48 8d 47 05")  # rax = rdi + 5
            pc += 4
        # Unsigned jb sends every 64-bit argument except -5..-1 to the default.
        assert read(pc, 5, True) == bytes.fromhex("48 83 ff fb 72")
        default_pc = pc+6 + int.from_bytes(read(pc+5, 1, True), "little", signed=True)
        pointers["default"] = leaf(default_pc)
        table = lea(pc+6, "48 8d 0d" if rust else "48 8d 15")
        # Both index the five signed relative offsets with 4*(errcode+5).
        # C jumps to a string-return leaf. Rust returns the string address directly.
        dispatch = bytes.fromhex("48 63 44 b9 14 48 01 c8 c3" if rust else
                                 "48 63 04 82 48 01 d0 3e ff e0")
        assert read(pc+13, len(dispatch), True) == dispatch
        for i in range(5):
            addr = table + rel32(table+i*4, False)
            pointers[str(i-5)] = addr if rust else leaf(addr)
        prop = symbol("utf8class", "STT_OBJECT")
        assert prop["st_size"] == 256
        classes = read(prop["st_value"], 256)
        assert len(set(pointers.values())) == len(pointers)
        return dict(strings={k:string(v) for k,v in pointers.items()},
                    classTableSha256=hashlib.sha256(classes).hexdigest()), classes


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require Python assertions")
    cli = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        cli.add_argument(key, type=Path)
    args = cli.parse_args()
    left = inspect(args.original, False)
    right = inspect(args.candidate, True)
    assert left == right
    args.report.write_text(json.dumps(dict(
        sha256={k:hashlib.sha256(getattr(args,k).read_bytes()).hexdigest() for k in ("original","candidate")},
        **left[0], domain="Unmodified pinned AMD64 images with ordinary ELF mappings. Every 64-bit "
        "error argument, both version queries and every index of the read-only 256-byte exported "
        "class table. Returned strings include their terminators and retain distinct stable "
        "provider-local addresses for distinct messages and versions."), indent=2)+"\n")
