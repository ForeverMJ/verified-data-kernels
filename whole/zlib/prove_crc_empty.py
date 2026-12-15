"""Certify null-input and zero-length paths in the two release CRC entry points."""
import argparse
import hashlib
import json
from pathlib import Path

from elftools.elf.elffile import ELFFile


def inspect(path, rust):
    with path.open("rb") as stream:
        elf = ELFFile(stream)
        assert elf.elfclass == 64 and elf.little_endian and elf["e_machine"] == "EM_X86_64"
        dyn = elf.get_section_by_name(".dynsym")
        segments = [s for s in elf.iter_segments() if s["p_type"] == "PT_LOAD" and s["p_flags"] == 5]

        def read(pc, n):
            seg, = [s for s in segments if 0 <= pc-s["p_vaddr"] <= s["p_filesz"]-n]
            stream.seek(seg["p_offset"]+pc-seg["p_vaddr"])
            return stream.read(n)

        def entry(name):
            sym, = dyn.get_symbol_by_name(name)
            assert sym["st_info"]["type"] == "STT_FUNC"
            return sym["st_value"]

        def match(pc, pattern):
            code = bytes.fromhex(pattern)
            assert read(pc, len(code)) == code, hex(pc)
            return pc+len(code)

        def branch(pc, opcode, size=1):
            pc = match(pc, opcode)
            disp = int.from_bytes(read(pc,size), byteorder="little", signed=True)
            return pc+size, pc+size+disp

        if rust:
            for name in ("crc32_z", "crc32"):
                pc = match(entry(name), "48 85 f6")  # test rsi,rsi
                pc, null = branch(pc,"74")
                match(null, "31 ff 89 f8 c3")  # Zero extends EDI into RAX.
                if name == "crc32_z":
                    # Save registers, copy and invert EDI in EBX. EDI still holds the seed.
                    pc = match(pc, "41 57 41 56 41 54 53 50 89 fb f7 d3 48 83 fa 05")
                    _, short = branch(pc, "72")
                    pc = match(short,"48 85 d2")
                    _, empty = branch(pc,"74")
                    match(empty,"48 83 c4 08 5b 41 5c 41 5e 41 5f 89 f8 c3")
                else:
                    # The public length is unsigned int. The zero test uses EBX = EDX.
                    pc = match(pc, "55 41 57 41 56 41 54 53 89 d3 89 d2 89 fd f7 d5 83 fb 05")
                    _, short = branch(pc,"72")
                    pc = match(short,"85 db")
                    _, empty = branch(pc,"74")
                    match(empty,"5b 41 5c 41 5e 41 5f 5d 89 f8 c3")
        else:
            # crc32 clears the unspecified upper length bits before tail-calling crc32_z.
            pc = match(entry("crc32"), "f3 0f 1e fa 89 d2")
            _, stub = branch(pc,"e9",4)
            _, slot = branch(stub,"f3 0f 1e fa ff 25",4)
            plt = elf.get_section_by_name(".rela.plt")
            rel, = [r for r in plt.iter_relocations() if r["r_offset"] == slot]
            assert rel["r_info_type"] == 7 and rel["r_addend"] == 0
            target = elf.get_section(plt["sh_link"]).get_symbol(rel["r_info_sym"])
            assert target.name == "crc32_z" and target["st_value"] == entry("crc32_z")
            pc = match(entry("crc32_z"), "f3 0f 1e fa 48 83 fa 04")
            pc, large = branch(pc,"0f 87",4)  # Unsigned length > 4.
            pc = match(pc, "31 c0 48 85 f6")
            pc, null = branch(pc,"74")
            match(null,"c3")
            pc = match(pc,"89 f8 f7 d0 48 85 d2")
            _, empty = branch(pc,"74")
            # EAX = ~low32(seed); zero-extended XOR 0xffffffff restores low32(seed).
            match(empty,"ba ff ff ff ff 48 31 d0 c3")
            pc = match(large,"48 85 f6")
            _, fallback = branch(pc,"74")
            _, soft = branch(fallback,"e9",4)
            pc = match(soft,"48 85 f6")
            _, null = branch(pc,"0f 84",4)
            match(null,"31 c0 c3")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require assertions")
    parser = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        parser.add_argument(key,type=Path)
    args = parser.parse_args()
    images = dict(original=args.original, candidate=args.candidate)
    for side,image in images.items():
        inspect(image, side=="candidate")
    args.report.write_text(json.dumps(dict(sha256={k:hashlib.sha256(p.read_bytes()).hexdigest()
        for k,p in images.items()}, functions=["crc32","crc32_z"],
        scope="Pinned Linux AMD64 SysV code with local binding. Every unsigned long initial CRC. "
              "Null input returns zero for every representable length in the respective ABI. "
              "Nonnull input with zero length returns the zero-extended low 32 bits of the seed. "
              "Neither case touches the caller buffer. Ordinary stack and return address."), indent=2)+"\n")
