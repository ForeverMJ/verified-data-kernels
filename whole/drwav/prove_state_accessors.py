"""Instruction certificates for version queries and ownership transfer in dr_wav."""
import argparse
import hashlib
import json
from pathlib import Path

from elftools.elf.elffile import ELFFile
from prove_queries import decode


def body(image, name):
    _, instructions = decode(image, name)
    code = list(instructions.values())
    if code[0].mnemonic == "endbr64":
        code = code[1:]
    assert code[-1].mnemonic == "ret" and not code[-1].op_str
    return code


def version(image):
    code = body(image, "drwav_version")
    assert len(code) == 10
    for i, (register, value) in enumerate(zip(("rdi", "rsi", "rdx"), (0, 14, 7))):
        test, jump, store = code[3*i:3*i+3]
        assert (test.mnemonic, test.op_str) == ("test", f"{register}, {register}")
        assert jump.mnemonic == "je" and jump.operands[0].imm == code[3*i+3].address
        assert (store.mnemonic, store.op_str) == ("mov", f"dword ptr [{register}], {value:#x}") or (
            store.mnemonic, store.op_str) == ("mov", f"dword ptr [{register}], {value}")
    return dict(orderedNonNullStores=[0, 14, 7], storeBits=32)


def version_string(image):
    lea, _ = body(image, "drwav_version_string")
    assert lea.mnemonic == "lea" and lea.op_str.startswith("rax, [rip ")
    address = lea.address + lea.size + lea.operands[1].mem.disp
    expected = b"0.14.7\x00"
    with image.open("rb") as stream:
        elf = ELFFile(stream)
        segment, = [s for s in elf.iter_segments() if s["p_type"] == "PT_LOAD"
                    and s["p_flags"] == 4 and 0 <= address-s["p_vaddr"] <= s["p_filesz"]-len(expected)]
        stream.seek(segment["p_offset"] + address-segment["p_vaddr"])
        assert stream.read(len(expected)) == expected
    return dict(readOnlyString="0.14.7", imageRelativeAddress=hex(address))


def ownership(image):
    code = body(image, "drwav_take_ownership_of_metadata")
    if code[0].mnemonic == "test":
        # The public C function requires a valid state, so the null branch
        # is unreachable. Fall-through must end in RET before the null arm.
        assert code[0].op_str == "rdi, rdi" and code[1].mnemonic == "je"
        assert code[1].operands[0].imm == code[6].address
        code = code[2:6]
    assert len(code) == 4 and (code[-1].mnemonic, code[-1].op_str) == ("ret", "")
    assert all(i.mnemonic == "mov" for i in code[:3])
    read = "rax, qword ptr [rdi + 0xb8]"
    clear_ptr = "qword ptr [rdi + 0xb8], 0"
    clear_count = "dword ptr [rdi + 0xc0], 0"
    ops = [i.op_str for i in code[:3]]
    # The count store cannot affect the disjoint eight-byte pointer read.
    assert sorted(ops) == sorted([read, clear_ptr, clear_count]) and ops.index(read) < ops.index(clear_ptr)
    return dict(returnInitialPointerOffset=184, clearedByteRange=[184, 196], endExclusive=True)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require assertions")
    parser = argparse.ArgumentParser()
    for name in ("original", "candidate", "report"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    results = {}
    for side in ("original", "candidate"):
        image = getattr(args, side)
        results[side] = dict(sha256=hashlib.sha256(image.read_bytes()).hexdigest(),
                             drwav_version=version(image), drwav_version_string=version_string(image),
                             drwav_take_ownership_of_metadata=ownership(image))
    results["domain"] = ("Unmodified AMD64 SysV text and read-only mappings, ordinary caller memory separate "
                         "from the call frame. Version accepts all nullable valid uint32 output addresses "
                         "including aliases. String observation is its stable address within each image and "
                         "NUL-terminated contents. Ownership requires a valid writable state and covers every "
                         "initial metadata pointer and count. All other caller bytes retain their initial values.")
    args.report.write_text(json.dumps(results, indent=2) + "\n")
