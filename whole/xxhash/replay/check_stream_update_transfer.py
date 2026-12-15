"""Replay the Rust-to-Rust instruction correspondence for the XXH3 update partition."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from capstone.x86 import X86_OP_IMM, X86_OP_MEM, X86_REG_EIP, X86_REG_RIP
from elftools.elf.elffile import ELFFile

from check_leaf_repair import BRANCHES, LOCAL
from check_update_partition import verify as verify_partition

U64 = "XXH3_64bits_update"
U128 = "XXH3_128bits_update"
CONSUME = "_ZN6xxhash7consume17h09346529d7c07819E"
KEY = "_ZN6xxhash14DEFAULT_SECRET17h00529bd110f660cbE"
EXTRA = set("cmovae cmove movaps movdqa movdqu paddq pmuludq pshufd psllq psrlq xor".split()) | {"pxor", "ret", "mul"}


def sha(data):
    return hashlib.sha256(data).hexdigest()


def signature(path, functions=(U64, U128, CONSUME)):
    decoder = Cs(CS_ARCH_X86, CS_MODE_64)
    decoder.detail = True
    relocations = {}
    for line in subprocess.check_output(["readelf", "-rW", path], text=True).splitlines():
        parts = line.split()
        if len(parts) == 7 and parts[2] == "R_X86_64_GLOB_DAT" and parts[-2:] == ["+", "0"]:
            relocations[int(parts[0], 16)] = parts[4]
    with path.open("rb") as stream:
        elf = ELFFile(stream)
        symbols = {s.name: s for s in elf.get_section_by_name(".symtab").iter_symbols()}
        def read(addr, size, flags):
            seg, = [s for s in elf.iter_segments() if s["p_type"] == "PT_LOAD" and s["p_flags"] == flags
                    and 0 <= addr - s["p_vaddr"] <= s["p_filesz"] - size]
            stream.seek(seg["p_offset"] + addr - seg["p_vaddr"])
            return stream.read(size)

        key = symbols[KEY]
        assert key["st_size"] == 192
        result = {"defaultKey": (key["st_value"], sha(read(key["st_value"], 192, 4)))}
        entries = {symbols[name]["st_value"]: name for name in functions}
        for name in functions:
            sym = symbols[name]
            start = sym["st_value"]
            body = read(start, sym["st_size"], 5)
            code = list(decoder.disasm(body, 0))
            assert sum(i.size for i in code) == len(body)
            offsets = {i.address for i in code}
            normalized = []
            for i in code:
                pc = i.address
                if i.mnemonic in BRANCHES:
                    assert i.operands[0].type == X86_OP_IMM
                    if i.operands[0].imm not in offsets:
                        assert i.mnemonic == "jmp"
                        normalized.append((pc, i.size, "jump " + entries[start + i.operands[0].imm]))
                        continue
                if i.mnemonic == "call":
                    if i.bytes[0] == 0xe8:
                        op = "call " + entries[start + i.operands[0].imm]
                    else:
                        assert i.size == 6 and i.bytes[:2] == b"\xff\x15"
                        slot = start + pc + i.size + i.disp
                        bound = relocations.get(slot)
                        if bound in ("memcpy@GLIBC_2.14", U64):
                            op = "call " + bound
                        else:
                            # The C/Rust input-domain proofs only permit memcpy and the locally
                            # bound update wrapper. Bounds/panic calls cannot occur on their paths.
                            assert bound is None
                            op = "outside returning proof domain"
                elif any(o.type == X86_OP_MEM and o.mem.base == X86_REG_RIP for o in i.operands):
                    if i.mnemonic == "movdqa":
                        assert name == CONSUME and i.bytes[:4] == bytes.fromhex("660f6f25") and i.size == 8
                        addr = start + pc + i.size + i.disp
                        assert addr % 16 == 0
                        op = "load xmm4 " + read(addr, 16, 4).hex()
                    elif i.mnemonic == "lea" and start + pc + i.size + i.disp == key["st_value"]:
                        assert i.size == 7 and i.bytes[:3] == bytes.fromhex("488d15")
                        op = "default key into rdx"
                    else:
                        # The address is passed exclusively to an unmodeled panic call.
                        # From here to that call there is no branch, exit or allowed call.
                        assert i.mnemonic == "lea"
                        for later in code[code.index(i)+1:]:
                            if later.mnemonic == "call":
                                slot = start + later.address + later.size + later.disp
                                assert later.bytes[:2] == b"\xff\x15" and slot not in relocations
                                break
                            assert later.mnemonic in {"lea", "mov", "pxor", "movdqu"}
                        else:
                            raise AssertionError("missing panic call")
                        op = "panic argument"
                else:
                    assert i.mnemonic in LOCAL | EXTRA | BRANCHES | {"ud2"}
                    for o in i.operands:
                        if o.type == X86_OP_MEM and i.mnemonic != "nop":
                            assert o.mem.base != X86_REG_EIP and (o.mem.base or o.mem.index) and not o.mem.segment
                    op = i.bytes.hex()
                normalized.append((pc, i.size, op))
            result[name] = normalized
    return result


def check(original, prior, repaired, evidence):
    images = dict(c=sha(original.read_bytes()), rust=sha(prior.read_bytes()))
    partition = evidence / "release-update-partition.json"
    record = json.loads(partition.read_text())
    assert verify_partition(evidence) == record
    assert record["images"] == images
    current = sha(repaired.read_bytes())
    assert json.loads((evidence / "repaired-leaves.json").read_text())["sha256"] == dict(prior=images["rust"], repaired=current)
    old, new = signature(prior), signature(repaired)
    assert old == new
    return dict(originalSha256=images["c"], priorSha256=images["rust"], repairedSha256=current,
                priorPartition=partition.name, partitionSha256=sha(partition.read_bytes()),
                functions={n:len(new[n]) for n in (U64,U128,CONSUME)}, defaultSecretSha256=new["defaultKey"][1],
                domain="The returning paths of the pinned update partition under its original input, alignment, "
                       "aliasing, memcpy and local-binding assumptions. The caller state and data are disjoint from private frames.",
                result="Both public XXH3 updates retain the prior C/Rust state and status relation across append, bounded "
                       "and direct processing. Instructions correspond at equal function offsets, with matching "
                       "copy and internal calls, immutable vector constant and provider-local default key.")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require assertions")
    p = argparse.ArgumentParser()
    for n in ("original","prior","repaired","evidence","report"):
        p.add_argument(n,type=Path)
    a = p.parse_args()
    a.report.write_text(json.dumps(check(a.original,a.prior,a.repaired,a.evidence),indent=2)+"\n")
