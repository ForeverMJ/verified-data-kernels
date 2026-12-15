"""Check the pinned x86-64 frame queries, including output aliases, against C store order."""
import argparse
import hashlib
import json
from pathlib import Path

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from capstone.x86 import X86_OP_IMM, X86_OP_MEM, X86_OP_REG
from elftools.elf.elffile import ELFFile
import z3 as z


def decode(path, name):
    with path.open("rb") as stream:
        elf = ELFFile(stream)
        assert elf.elfclass == 64 and elf.little_endian and elf["e_machine"] == "EM_X86_64"
        sym, = elf.get_section_by_name(".dynsym").get_symbol_by_name(name)
        start, size = sym["st_value"], sym["st_size"]
        segment, = [s for s in elf.iter_segments() if s["p_type"] == "PT_LOAD" and
                    s["p_flags"] == 5 and 0 <= start-s["p_vaddr"] <= s["p_filesz"]-size]
        stream.seek(segment["p_offset"] + start - segment["p_vaddr"])
        decoder = Cs(CS_ARCH_X86, CS_MODE_64)
        decoder.detail = True
        return start, {ins.address: ins for ins in decoder.disasm(stream.read(size), start)}


def verify(path, name, offset):
    entry, code = decode(path, name)
    state, out, index = z.BitVecs("state out observed_word_address", 64)
    memory = z.Array("words", z.BitVecSort(64), z.BitVecSort(64))
    # All accesses are aligned qwords. Distinct addresses therefore cannot
    # overlap partially, and equality of the word array implies byte equality.
    field = state + offset
    domain = z.And(state & 7 == 0, out & 7 == 0,
                   z.ULE(state, 2**64-1-offset-7), z.ULE(out, 2**64-8))
    cleared = z.Store(memory, out, 0)
    expected_mem = z.If(out == 0, memory, z.If(state == 0, cleared,
                        z.Store(cleared, out, cleared[field])))
    expected_rc = z.If(z.Or(state == 0, out == 0), z.BitVecVal(-2, 32), z.BitVecVal(0, 32))
    registers = {key: z.BitVec("initial_"+key, 64) for key in ("rax", "rcx", "rdx")}
    registers.update(rdi=state, rsi=out)
    work = [(entry, registers, memory, None, domain)]
    returns = []
    steps = 0
    while work:
        pc, regs, mem, zero, guard = work.pop()
        steps += 1
        if steps > 128:
            raise ValueError("unhandled loop or path growth")
        ins = code[pc]
        op, args, after = ins.mnemonic, ins.operands, pc + ins.size
        if op == "ret":
            solver = z.Solver()
            solver.add(guard, z.Or(mem[index] != expected_mem[index],
                                   z.Extract(31, 0, regs["rax"]) != expected_rc))
            result = solver.check()
            if result == z.sat:
                model = solver.model()
                return dict(result="different", outputAliasesQueriedField=z.is_true(model.eval(out == field)),
                            originalFieldValue=model.eval(memory[field], model_completion=True).as_long())
            assert result == z.unsat
            returns.append(guard)
            continue
        if op in ("je", "jne"):
            assert zero is not None and args[0].type == X86_OP_IMM
            taken = zero if op == "je" else z.Not(zero)
            work.append((args[0].imm, regs.copy(), mem, zero, z.And(guard, taken)))
            guard = z.And(guard, z.Not(taken))
        elif op == "jmp":
            assert args[0].type == X86_OP_IMM
            after = args[0].imm
        elif op in ("test", "xor"):
            assert args[0].type == args[1].type == X86_OP_REG and args[0].reg == args[1].reg
            reg = ins.reg_name(args[0].reg)
            if op == "test":
                assert reg in ("rdi", "rsi")
                zero = regs[reg] == 0
            else:
                assert reg in ("eax", "ecx", "edx")
                regs["r"+reg[1:]] = z.BitVecVal(0, 64)
                zero = z.BoolVal(True)
        elif op == "mov":
            dst, src = args
            if src.type == X86_OP_MEM or dst.type == X86_OP_MEM:
                load = src.type == X86_OP_MEM
                arg = src if load else dst
                base = ins.reg_name(arg.mem.base)
                assert arg.size == 8 and not arg.mem.index and not arg.mem.segment
                assert (base, arg.mem.disp) == (("rdi", offset) if load else ("rsi", 0))
                solver = z.Solver()
                solver.add(guard, regs[base] == 0)
                assert solver.check() == z.unsat, "dereferenced null on reachable path"
            if src.type == X86_OP_IMM:
                val = z.BitVecVal(src.imm % (1 << (8*dst.size)), 64)
            elif src.type == X86_OP_REG:
                assert src.size == 8
                val = regs[ins.reg_name(src.reg)]
            else:
                assert src.type == X86_OP_MEM
                val = mem[field]
            if dst.type == X86_OP_MEM:
                mem = z.Store(mem, out, val)
            else:
                assert dst.type == X86_OP_REG
                reg = ins.reg_name(dst.reg)
                assert reg in ("eax", "rax", "rcx", "rdx")
                regs["rax" if reg == "eax" else reg] = val
        elif op not in ("endbr64", "nop"):
            raise ValueError(f"unhandled {ins.mnemonic} {ins.op_str}")
        work.append((after, regs, mem, zero, guard))
    solver = z.Solver()
    solver.add(domain, z.Not(z.Or(*returns)))
    assert solver.check() == z.unsat
    return dict(result="equal", returnPaths=len(returns))


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require assertions")
    parser = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    images = dict(original=args.original, candidate=args.candidate)
    hashes = {k: hashlib.sha256(v.read_bytes()).hexdigest() for k, v in images.items()}
    inventory = Path(__file__).resolve().parents[1] / "inventory/alaw.json"
    assert hashes["original"] == json.loads(inventory.read_text())["sha256"]
    results = {name: {side: verify(path, name, offset) for side, path in images.items()}
               for name, offset in (("drwav_get_length_in_pcm_frames", 128),
                                    ("drwav_get_cursor_in_pcm_frames", 160))}
    args.report.write_text(json.dumps(dict(sha256=hashes, functions=results,
        domain="Linux x86-64 ABI. Null or valid aligned state and output, including aliases. "
               "All initial field values, entire final caller memory and the full int return. "
               "Ordinary memory disjoint from private stack, valid call and return."), indent=2)+"\n")
    if any(r["result"] != "equal" for pair in results.values() for r in pair.values()):
        raise SystemExit(1)
