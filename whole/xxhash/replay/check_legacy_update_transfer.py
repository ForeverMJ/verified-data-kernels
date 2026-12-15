"""Transfer the prior returning legacy update paths across a Rust binary relink."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from capstone.x86 import X86_OP_IMM, X86_OP_MEM, X86_REG_RIP, X86_REG_EIP
from check_leaf_repair import BRANCHES, LOCAL, exported_code


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def memcpy_slot(image):
    lines = subprocess.check_output(["readelf", "-rW", image], text=True).splitlines()
    slot, = [int(fields[0], 16) for line in lines if len(fields := line.split()) == 7
             and fields[2] == "R_X86_64_GLOB_DAT" and fields[4:] == ["memcpy@GLIBC_2.14", "+", "0"]]
    return slot


def returning_code(entry, body, slot):
    decoder = Cs(CS_ARCH_X86, CS_MODE_64)
    decoder.detail = True
    code = list(decoder.disasm(body, 0))
    assert sum(i.size for i in code) == len(body)
    ret, = [i.address for i in code if i.mnemonic == "ret" and not i.operands]
    offsets = {i.address for i in code}
    signature = []
    calls = []
    for i in code:
        if i.mnemonic in BRANCHES:
            assert i.operands[0].type == X86_OP_IMM and i.operands[0].imm in offsets
        if i.address > ret:
            # On the old verified paths only memcpy may be called. The cold
            # suffix has no return or jump back into the returning region.
            assert i.mnemonic in {"lea", "mov", "call", "ud2", "jmp"}
            if i.mnemonic == "jmp":
                assert i.operands[0].imm > ret
            if i.mnemonic == "call":
                assert i.bytes[:2] == b"\xff\x15" and i.size == 6
                assert entry + i.address + i.size + i.disp != slot
            continue
        if i.mnemonic == "call":
            assert i.bytes[:2] == b"\xff\x15" and i.size == 6
            assert entry + i.address + i.size + i.disp == slot
            signature.append((i.address, "memcpy@GLIBC_2.14"))
            calls.append(hex(i.address))
            continue
        assert i.mnemonic in LOCAL | BRANCHES | {"ret", "cmove", "setae", "xchg"}
        for op in i.operands:
            if op.type == X86_OP_MEM and i.mnemonic != "nop":
                assert op.mem.base not in (X86_REG_RIP, X86_REG_EIP)
                assert (op.mem.base or op.mem.index) and not op.mem.segment
        signature.append((i.address, i.bytes.hex()))
    assert len(calls) == 3
    return signature, calls


def check(original, prior, repaired, evidence):
    hashes = {key: digest(path) for key, path in (
        ("c", original), ("prior", prior), ("repaired", repaired))}
    leaves = json.loads((evidence / "repaired-leaves.json").read_text())
    assert leaves["sha256"] == {key: hashes[key] for key in ("prior", "repaired")}
    proof = evidence / "release-aligned-update.json"
    old = json.loads(proof.read_text())
    assert old["sha256"] == {"c": hashes["c"], "rust": hashes["prior"]}
    images = [(exported_code(path), memcpy_slot(path)) for path in (prior, repaired)]
    functions = {}
    for bits in ("32", "64"):
        name = "XXH" + bits + "_update"
        stripe = int(bits) // 2
        expected = {(n, alignment) for n in range(stripe)
                    for alignment in range(0, 8, int(bits) // 8)}
        for side in ("c", "rust"):
            assert {(r["initialCount"], r["stateAddressMod8"])
                    for r in old["checks"][side][bits]} == expected
        short = evidence / f"release-update{bits}.json"
        bounded = json.loads(short.read_text())
        assert bounded["function"] == name
        assert (bounded["originalSha256"], bounded["candidateSha256"]) == (hashes["c"], hashes["prior"])
        assert {(r["initialBufferedBytes"], r["stateAddressMod8"]) for r in bounded["cases"]} == expected
        for row in bounded["cases"]:
            assert {t["inputBytes"] for t in row["transitions"]} == set(range(stripe + 1))
        first, second = [returning_code(*exports[name], slot) for exports, slot in images]
        assert first == second
        functions[name] = dict(instructions=len(first[0]), memcpyOffsets=first[1],
                               boundedProof=short.name, boundedProofSha256=digest(short))
    return dict(sha256=hashes, prerequisite=proof.name, prerequisiteSha256=digest(proof),
                functions=functions, domain="Every length from 0 to PTRDIFF_MAX, arbitrary input bytes, valid aligned state "
                "with buffered count equal to total length modulo stripe, and valid disjoint nonwrapping "
                "state and input ranges. Both providers return success and produce identical full states.",
                assumptions="Pinned AMD64 images, local unmodified bindings and standard disjoint memcpy. "
                            "The prior proof returns on all covered paths and admits no external call except memcpy. "
                            "Its returning instructions match up to code location and the verified memcpy slot. "
                            "Private call frames and image addresses are outside caller data.")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require assertions")
    parser = argparse.ArgumentParser()
    for arg in ("original", "prior", "repaired", "evidence", "report"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    args.report.write_text(json.dumps(check(args.original, args.prior, args.repaired, args.evidence),
                                      indent=2) + "\n")
