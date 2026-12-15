"""Check the CRC operator generators and their full length-bit induction."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
from elftools.elf.elffile import ELFFile

# Each target displacement is checked together with its enclosing instruction.
# Only the RIP-relative address of the immutable factor table varies.
C = """
f3 0f 1e fa 45 31 c0 48 85 ff 78 75 41 b8 00 00 00 80 74 6d
41 b9 03 00 00 00 4c 8d 15 table eb 0e 0f 1f 44 00 00
41 83 c1 01 48 d1 ff 74 50 40 f6 c7 01 74 f1
44 89 c8 4c 89 c2 b9 00 00 00 80 45 31 c0 83 e0 1f 41 8b 34 82 eb 19 66 90
48 89 d0 48 d1 ea 83 e0 01 48 d1 e9 48 f7 d8 25 20 83 b8 ed 48 31 c2
48 85 ce 74 e4 48 8d 41 ff 49 31 d0 48 85 f0 75 d8
41 83 c1 01 48 d1 ff 75 b0 4c 89 c0 c3
"""
RUST = """
48 85 ff 78 7a 74 7b b9 00 00 00 80 b8 03 00 00 00 48 8d 15 table eb 18
31 c9 0f 1f 40 00 48 89 fe 48 d1 ee 48 ff c0 48 83 ff 02 48 89 f7 72 4a
40 f6 c7 01 74 e8 89 c6 83 e6 1f 8b 34 b2 85 f6 74 d6 41 89 c8 31 c9
0f 1f 80 00 00 00 00 41 89 f1 41 c1 f9 1f 45 21 c1 44 31 c9 01 f6
45 89 c1 41 d1 e9 41 83 e0 01 41 f7 d8 41 81 e0 20 83 b8 ed 45 31 c8
85 f6 75 d6 eb a4 89 c8 c3 31 c0 c3 b8 00 00 00 80 c3
"""


# Rust inlines both calls in crc32_combine64. The outer loop holds
# the length in RDX, the factor index in RCX, and the product in R9D.
# Its inner loop uses R10D as the shifting table word. After generating
# the operator, EAX becomes the shifting operator and EDI the CRC value.
RUST_COMBINE = """
48 85 d2 0f 88 90 00 00 00 0f 84 8d 00 00 00 41 b9 00 00 00 80
b9 03 00 00 00 4c 8d 05 table eb 1f 66 66 66 66 2e 0f 1f 84 00 00 00 00 00
44 89 c8 48 83 fa 02 72 5c 48 ff c1 48 d1 ea 41 89 c1 f6 c2 01 74 e9
89 c8 83 e0 1f 45 8b 14 80 31 c0 45 85 d2 74 37 66 0f 1f 84 00 00 00 00 00
45 89 d3 41 c1 fb 1f 45 21 cb 44 31 d8 45 01 d2 45 89 cb 41 d1 eb
41 83 e1 01 41 f7 d9 41 81 e1 20 83 b8 ed 45 31 d9 45 85 d2 75 d4 eb a5
48 83 fa 02 73 a5 c3 85 c0 75 08 31 c0 c3 b8 00 00 00 80 31 c9
66 66 66 66 2e 0f 1f 84 00 00 00 00 00 89 c2 c1 fa 1f 21 fa 31 d1
01 c0 89 fa d1 ea 83 e7 01 f7 df 81 e7 20 83 b8 ed 31 d7 85 c0 75 e0
31 f1 48 89 c8 c3
"""


def inspect(path, rust):
    with path.open("rb") as stream:
        elf = ELFFile(stream)
        assert elf.elfclass == 64 and elf.little_endian and elf["e_machine"] == "EM_X86_64"
        segs = list(elf.iter_segments())

        def read(addr, size, execute=False):
            seg, = [s for s in segs if s["p_type"] == "PT_LOAD" and
                    0 <= addr-s["p_vaddr"] <= s["p_filesz"]-size]
            assert seg["p_flags"] & 4 and not seg["p_flags"] & 2
            assert not execute or seg["p_flags"] & 1
            stream.seek(seg["p_offset"] + addr-seg["p_vaddr"])
            return stream.read(size)

        dyn = elf.get_section_by_name(".dynsym")
        def function(name):
            sym, = dyn.get_symbol_by_name(name)
            assert sym["st_info"]["type"] == "STT_FUNC"
            return sym

        def match(sym, pattern):
            pc = sym["st_value"]
            refs = {}
            for token in pattern.split():
                if len(token) == 2:
                    assert read(pc,1,True) == bytes.fromhex(token), (sym.name, hex(pc))
                    pc += 1
                else:
                    disp, = struct.unpack("<i", read(pc,4,True))
                    pc += 4
                    refs[token] = pc + disp
            assert pc == sym["st_value"] + sym["st_size"]
            return refs

        def check_plt(stub, target):
            assert read(stub,6,True) == bytes.fromhex("f3 0f 1e fa ff 25")
            slot = stub+10 + struct.unpack("<i", read(stub+6,4,True))[0]
            plt = elf.get_section_by_name(".rela.plt")
            rel, = [r for r in plt.iter_relocations() if r["r_offset"] == slot]
            assert rel["r_info_type"] == 7 and rel["r_addend"] == 0
            assert elf.get_section(plt["sh_link"]).get_symbol(rel["r_info_sym"]).name == target

        gen = function("crc32_combine_gen64")
        combine = function("crc32_combine64")
        table = match(gen, RUST if rust else C)["table"]
        for alias, target in (("crc32_combine_gen", gen), ("crc32_combine", combine)):
            entry = function(alias)
            if rust:
                assert entry["st_value"] == target["st_value"]
            else:
                check_plt(match(entry, "f3 0f 1e fa e9 target")["target"], target.name)
        if rust:
            assert match(combine, RUST_COMBINE)["table"] == table
        else:
            # Save both CRC arguments across the generator call, pass the
            # length in RDI, then tail-call combine_op with its result in RDX.
            refs = match(combine, """
                f3 0f 1e fa 55 48 89 f5 53 48 89 fb 48 89 d7 48 83 ec 08 e8 gen
                48 83 c4 08 48 89 ee 48 89 df 48 89 c2 5b 5d e9 combine_op""")
            check_plt(refs["gen"], gen.name)
            check_plt(refs["combine_op"], "crc32_combine_op")
        return read(table,128)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require Python assertions")
    cli = argparse.ArgumentParser()
    for key in ("original","candidate","report"):
        cli.add_argument(key,type=Path)
    args = cli.parse_args()
    from prove_crc_recurrence import verify, C as C_OP, RUST as RUST_OP
    verify(args.original, C_OP)
    verify(args.candidate, RUST_OP)
    factors = inspect(args.original,False)
    assert factors == inspect(args.candidate,True)
    assert all(struct.unpack("<32I",factors))
    args.report.write_text(json.dumps(dict(
        sha256={k:hashlib.sha256(getattr(args,k).read_bytes()).hexdigest() for k in ("original","candidate")},
        tableSha256=hashlib.sha256(factors).hexdigest(), factorCount=32,
        functions=["crc32_combine_gen","crc32_combine_gen64","crc32_combine","crc32_combine64"],
        directCalls="For every length and both 64-bit CRC inputs, the C wrappers forward arguments "
                    "to the verified generator and combiner. The Rust inlined generator uses the same "
                    "factor table, initial word, length bits and polynomial recurrence. The final loop "
                    "applies the generated word to low32(crc1) and XORs low32(crc2). A zero generated "
                    "word returns zero. Both APIs terminate and agree, including negative and zero lengths.",
        domain="Every signed 64-bit length, pinned Linux AMD64 ELF mappings and local binding.",
        induction="Negative lengths return zero, zero returns 0x80000000. For a positive length "
                  "both start with accumulator 0x80000000 and factor index 3. At each low set bit "
                  "they multiply the accumulator by the same nonzero 32-bit table factor indexed "
                  "modulo 32. The C descending mask and the Rust left-shifted factor select the "
                  "same accumulator terms; both shift with polynomial 0xedb88320, and both finish "
                  "the multiply at the factor's last set bit. An unset length bit skips the multiply. "
                  "Both increment the index and halve the remaining length, terminating within 63 "
                  "length bits. All accumulator and return values are zero-extended 32-bit values."
    ),indent=2)+"\n")
