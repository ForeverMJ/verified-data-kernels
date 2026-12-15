"""Certify all six reader entry points by reducing their AMD64 code to one load."""
import argparse
import hashlib
import json
from pathlib import Path
from struct import unpack

from elftools.elf.elffile import ELFFile

ENDBR64 = bytes.fromhex("f3 0f 1e fa")
LOAD_RET = {16: bytes.fromhex("0f b7 07 c3"),
            32: bytes.fromhex("8b 07 c3"),
            64: bytes.fromhex("48 8b 07 c3")}


def check(image):
    elf = ELFFile(image)
    assert elf["e_machine"] == "EM_X86_64" and elf.elfclass == 64 and elf.little_endian
    symbols = elf.get_section_by_name(".dynsym")
    plt = elf.get_section_by_name(".rela.plt")
    slots = {}
    if plt is not None:
        assert elf.get_section(plt["sh_link"]).name == ".dynsym"
        for relocation in plt.iter_relocations():
            if relocation["r_info_type"] == 7 and relocation["r_addend"] == 0:
                slots[relocation["r_offset"]] = symbols.get_symbol(relocation["r_info_sym"]).name
    executable = [s for s in elf.iter_segments() if s["p_type"] == "PT_LOAD" and s["p_flags"] & 1]

    def code(address, size):
        for segment in executable:
            offset = address - segment["p_vaddr"]
            if 0 <= offset <= segment["p_filesz"] - size:
                image.seek(segment["p_offset"] + offset)
                return image.read(size)
        raise ValueError(f"code outside executable mapping at {address:#x}")

    def entry(name):
        symbol, = symbols.get_symbol_by_name(name)
        assert symbol["st_info"]["type"] == "STT_FUNC" and isinstance(symbol["st_shndx"], int)
        address = symbol["st_value"]
        return address + (4 if code(address, 4) == ENDBR64 else 0)

    rows = {}
    for bits, body in LOAD_RET.items():
        target = f"drwav_bytes_to_u{bits}"
        for sign in ("u", "s"):
            name = f"drwav_bytes_to_{sign}{bits}"
            start = entry(name)
            via = None
            if code(start, 1) == b"\xe9":
                stub = start + 5 + unpack("<i", code(start+1, 4))[0]
                assert code(stub, 6) == ENDBR64 + b"\xff\x25"
                slot = stub + 10 + unpack("<i", code(stub+6, 4))[0]
                assert slots[slot] == target
                via = target
                start = entry(target)
            assert code(start, len(body)) == body, name
            rows[name] = dict(loadBits=bits, loadAndRetHex=body.hex(), throughPLT=via)
    return rows


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("certificate checks require Python assertions")
    cli = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        cli.add_argument(key, type=Path)
    args = cli.parse_args()
    result = {}
    for side in ("original", "candidate"):
        path = getattr(args, side)
        with path.open("rb") as image:
            result[side] = dict(sha256=hashlib.file_digest(image, "sha256").hexdigest(),
                                functions=check(image))
    result["domain"] = ("Unmodified Linux AMD64 SysV executable mappings, with PLT slots resolved "
                        "to the named functions in the same image. Any readable 2-, 4- or 8-byte "
                        "object at any valid address and alignment, valid call frame. Both bodies "
                        "load the same little-endian bits from RDI into the return register and "
                        "return without writing memory.")
    args.report.write_text(json.dumps(result, indent=2) + "\n")
