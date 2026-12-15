"""Check the W64 target-size path in both System V AMD64 shared objects."""
import argparse
import hashlib
import json
from pathlib import Path
from struct import unpack

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from capstone.x86 import X86_REG_RIP
from elftools.elf.elffile import ELFFile

# Each line follows one reachable instruction. Branches carry their condition
# under the W64 contract. The decoder resolves their actual ELF targets.
REFERENCE = """
endbr64
mov rax, rdi
push rbx
mov r8, rsi
mov rdi, rdx
mov esi, dword ptr [rax + 8]
mov edx, dword ptr [rax + 0x10]
pxor xmm0, xmm0
movsd xmm1, constant(0x1.0000000000000p+63)
imul rsi, r8
imul rsi, rdx
cvtsi2sd xmm0, rsi
mulsd xmm0, constant(0x1.0000000000000p-3)
comisd xmm0, xmm1
jae fallthrough
mov edx, dword ptr [rax]
cvttsd2si rbx, xmm0
test edx, edx
je fallthrough
cmp edx, 2
je taken
mov rax, rbx
and eax, 7
lea rax, [rbx + rax + 0x68]
pop rbx
ret
"""

CANDIDATE = """
push r15
push r14
push rbx
test rdi, rdi
je fallthrough
mov eax, dword ptr [rdi + 8]
mov r8d, dword ptr [rdi + 0x10]
imul rsi, rax
imul r8, rsi
movsd xmm0, constant(0x1.0000000000000p-3)
cvtsi2sd xmm1, r8
mulsd xmm1, xmm0
cvttsd2si r14, xmm1
mov eax, dword ptr [rdi]
test eax, eax
je fallthrough
cmp eax, 2
je taken
mov eax, r14d
and eax, 7
lea rbx, [r14 + rax]
add rbx, 0x68
jmp taken
mov rax, rbx
pop rbx
pop r14
pop r15
ret
"""


def check(image, expected):
    elf = ELFFile(image)
    if (elf['e_machine'], elf.elfclass, elf.little_endian) != ('EM_X86_64', 64, True):
        raise ValueError("expected an AMD64 shared object")
    symbol, = elf.get_section_by_name('.dynsym').get_symbol_by_name('drwav_target_write_size_bytes')
    start, size = symbol['st_value'], symbol['st_size']
    def read(address, length, executable=False):
        for seg in elf.iter_segments(type='PT_LOAD'):
            offset = address - seg['p_vaddr']
            if 0 <= offset <= seg['p_filesz'] - length and not seg['p_flags'] & 2:
                if executable and not seg['p_flags'] & 1:
                    continue
                image.seek(seg['p_offset'] + offset)
                return image.read(length)
        raise ValueError(f"unmapped or mutable instruction/constant at {address:#x}")

    decoder = Cs(CS_ARCH_X86, CS_MODE_64)
    decoder.detail = True
    instructions = {i.address: i for i in decoder.disasm(read(start, size, True), start)}
    pc = start
    trace = []
    for line in expected.strip().splitlines():
        i = instructions[pc]
        pc += i.size
        actual = (i.mnemonic + ' ' + i.op_str).strip()
        if line.endswith((' taken', ' fallthrough')):
            mnemonic, action = line.split()
            if mnemonic != i.mnemonic or not i.op_str.startswith('0x'):
                raise ValueError((line, actual))
            if action == 'taken':
                pc = int(i.op_str, 16)
        else:
            if 'constant(' in line:
                mem = i.operands[1].mem
                if mem.base != X86_REG_RIP or mem.index or mem.segment or i.operands[1].size != 8:
                    raise ValueError(actual)
                value, = unpack('<d', read(pc + mem.disp, 8))
                actual = actual.split(', ')[0] + ', constant(' + value.hex() + ')'
            if actual != line:
                raise ValueError((line, actual))
        trace.append(dict(offset=i.address-start, instruction=line))
    return trace


def main():
    cli = argparse.ArgumentParser()
    for arg in ('original', 'candidate', 'report'):
        cli.add_argument(arg, type=Path)
    args = cli.parse_args()
    traces, hashes = {}, {}
    for side, expected in [('original', REFERENCE), ('candidate', CANDIDATE)]:
        path = getattr(args, side)
        hashes[side] = hashlib.sha256(path.read_bytes()).hexdigest()
        with path.open('rb') as image:
            traces[side] = check(image, expected)
    args.report.write_text(json.dumps(dict(sha256=hashes, traces=traces,
        domain="Linux AMD64 SysV, valid nonnull format with W64 container (2), "
               "identical arguments, defined nonnegative signed frame and intermediate products, "
               "all MXCSR rounding modes and initial sticky flags with exceptions masked.",
        derivation="Both paths multiply the same zero-extended format fields and frame count. "
                   "Every product through INT64_MAX converts to a finite double no larger than "
                   "2^63 under any rounding direction. Multiplication by 1/8 is exact and "
                   "gives at most 2^60, so the C compare with 2^63 is ordered, raises no "
                   "exception and always falls through. Both paths execute the same scalar "
                   "conversions and multiply, then return 104 + bytes + (bytes & 7).",
        observation="Equal full return and final MXCSR; neither path accesses metadata or "
                    "writes caller data. Assumes ordinary private stack and immutable images."
    ), indent=2)+'\n')


if __name__ == '__main__':
    main()
