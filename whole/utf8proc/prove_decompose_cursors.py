"""Check the decompose_custom cursor and capacity arithmetic in both pinned ELFs."""
import argparse
import hashlib
import json
import struct
from pathlib import Path

from elftools.elf.elffile import ELFFile
import z3 as z

from decomposition_graph import graph_bounds
from prove_property import tables


def check_control_blocks(path, rust):
    # The C epilogue reads the private stack and the TLS canary. With
    # the canary intact, both epilogues restore registers and return.
    blocks = ({
        0x68c8c: "40f6c501 7408 85ff 0f8487000000",
        0x68c9a: "4d85c9 740a 488b742460 41ffd1 89c7",
        0x68ce1: "4885c0 0f88a0010000",         # negative child return
        0x68e8a: "4989c4 e953fcffff",           # preserve child's value
        0x68e92: "49c7c4fdffffff e947fcffff",   # invalid lead
        0x68bb4: "49c7c4fdffffff",              # inline decode errors
        0x68ae5: "4c89e0 4883c428 5b 415c 415d 415e 415f 5d c3",
    } if rust else {
        0x2180: "85ff 0f855effffff",
        0x20e6: "4d85ed 740e 488b742420 41ffd5 89442430 89c7",
        0x20de: "85ff 0f88f2000000",            # bounded decode error
        0x2167: "85ff 786d",                    # NUL-mode decode error
        0x211f: "4885c0 787c",                  # negative child return
        0x21d8: "48c7c0fdffffff ebbf",
        0x21a0: "488b542438 64482b142528000000 0f8504010000 "
                "4883c448 5b 5d 415c 415d 415e 415f c3",
    })
    with path.open("rb") as stream:
        elf = ELFFile(stream)
        symbol, = elf.get_section_by_name(".dynsym").get_symbol_by_name("utf8proc_decompose_custom")
        section = elf.get_section(symbol["st_shndx"])
        for pc, pattern in blocks.items():
            code = bytes.fromhex(pattern)
            if not symbol["st_value"] <= pc <= symbol["st_value"] + symbol["st_size"] - len(code):
                raise ValueError(f"error exit outside function at {pc:x}")
            stream.seek(section["sh_offset"] + pc - section["sh_addr"])
            if stream.read(len(code)) != code:
                raise ValueError(f"error exit differs at {pc:x}")
    return [hex(pc) for pc in blocks]


def recursive_calls(path, rust):
    # SysV argument four is ECX (options), five is R8 (last boundary state).
    # Check the saves and the loads at every summarized recursive call.
    with path.open("rb") as stream:
        elf = ELFFile(stream)

        def code(pc, size):
            offset, = elf.address_offsets(pc, size)
            stream.seek(offset)
            return stream.read(size)

        blocks = ({
            0x6836e: "4c89442418 894c240c",
            0x6845c: "8b4c240c 4c8b442418",
            0x68507: "8b4c240c 4c8b442418",
        } if rust else {
            0x1f3e: "894c2404", 0x1f4a: "4c89442408",
            0x1fb4: "4c8b442408 8b4c2404",
        })
        for pc, pattern in blocks.items():
            expected = bytes.fromhex(pattern)
            assert code(pc, len(expected)) == expected
        result = []
        for pc in ((0x68465, 0x68510) if rust else (0x1fce,)):
            indirect = pc
            if not rust:
                call = code(pc, 5)
                assert call[0] == 0xe8
                plt = pc + 5 + struct.unpack("<i", call[1:])[0]
                assert code(plt, 4) == bytes.fromhex("f30f1efa")
                indirect = plt + 4
            ins = code(indirect, 6)
            assert ins[:2] == bytes.fromhex("ff15" if rust else "ff25")
            slot = indirect + 6 + struct.unpack("<i", ins[2:])[0]
            section = elf.get_section_by_name(".rela.dyn" if rust else ".rela.plt")
            reloc, = (r for r in section.iter_relocations() if r["r_offset"] == slot)
            assert reloc["r_info_type"] == (6 if rust else 7) and reloc["r_addend"] == 0
            symbol = elf.get_section(section["sh_link"]).get_symbol(reloc["r_info_sym"])
            assert symbol.name == "utf8proc_decompose_char" and symbol["st_info"]["type"] == "STT_FUNC"
            assert symbol["st_shndx"] != "SHN_UNDEF"
            result.append(dict(call=hex(pc), slot=hex(slot), localDefinition=hex(symbol["st_value"])))
        return result


def verify(original, candidate):
    images = {side: hashlib.sha256(path.read_bytes()).hexdigest()
              for side, path in (("original", original), ("candidate", candidate))}
    if images != {"original": "5f2fb00ee04b32b73b259632d4718369786297bcb3e70848eec6b387f84642cc",
                  "candidate": "d956964d42eb47ad2ad76911319c0841b19bd447f05dd8aa7d945a6bc50f473f"}:
        raise ValueError("re-audit the cursor instruction summaries for these images")

    read, length, width, written, capacity, base, count = z.BitVecs(
        "read length width written capacity base count", 64)
    max_input = 2**63 - 1
    max_output = max_input // 8
    claims = []

    def prove(label, assumptions, conclusion):
        solver = z.Solver()
        solver.set(timeout=2000)
        solver.add(*assumptions, z.Not(conclusion))
        if solver.check() != z.unsat:
            raise ValueError(label)
        claims.append(label)

    options, scalar = z.BitVecs("options scalar", 32)
    callback = z.BitVec("callback", 64)
    normalize = options & 24
    c_invalid = z.Or(normalize == 24, options & 0x2018 == 0x2000)
    strip_without_norm = z.And(options & 0x2000 != 0, normalize == 0)
    prove("entry rejects exactly incompatible normalization and strip-mark flags", [],
          c_invalid == z.Or(normalize == 24, strip_without_norm))
    # At the successful decoded-scalar join, the counted loop accepts an
    # embedded NUL, whereas the NUL-terminated loop exits before the callback.
    nul = options & 1 != 0
    c_call = z.If(nul, z.And(scalar != 0, callback != 0), callback != 0)
    rust_call = z.And(z.Not(z.And(nul, scalar == 0)), callback != 0)
    prove("same callback guard after successful decoding", [], c_call == rust_call)
    # sub+jle tests signed subtraction flags (including signed overflow).
    # At the initial cursor the empty and negative counted lengths exit.
    prove("empty counted input exits before decoding", [read == 0, length <= 0],
          z.And(read >= length, length-read <= 0))
    # C 20b5..20e0 and 2167..2185, Rust 68b35..68b3e and 68c6c..68c9a.
    cursors = [read >= 0, width >= 1, width <= 4]
    prove("NUL-mode overflow guards agree", cursors,
          (max_input - read < width) == (width > (read ^ max_input)))
    prove("bounded successful decode advances without signed overflow",
          [*cursors, length > read, width <= length - read],
          z.And(width <= (read ^ max_input), read + width > read, read + width <= length))

    # C 20f9..211a and Rust 68ca9..68cdb. Positive capacity requires
    # caller storage. Once full, C can still pass an advanced pointer.
    valid = [written >= 0, written <= max_output, capacity >= 0,
             z.Implies(base == 0, capacity == 0)]
    # Only a pass of at least two words can make a comparison or store.
    c_sort = z.And(normalize != 0, written <= capacity, written > 1)
    rust_sort = z.And(base != 0, normalize != 0, capacity >= written, written-1 > 0)
    prove("same dispatch to nontrivial canonical ordering", valid, c_sort == rust_sort)
    c_room = z.If(written >= capacity, 0, capacity - written)
    c_pointer = z.If(base == 0, 0, base + 4*written)
    rust_stores = z.And(base != 0, capacity > written)
    rust_room = z.If(rust_stores, capacity - written, 0)
    rust_pointer = z.If(rust_stores, base + 4*written, 0)
    prove("same remaining word capacity", valid, c_room == rust_room)
    prove("same output pointer whenever a word can be written", valid,
          z.Implies(c_room > 0, c_pointer == rust_pointer))
    # After decompose_char, both propagate any negative count. Compare
    # the opposite operand orders of the signed jumps at 2134 and 68cff.
    c_over = max_output - written < count
    rust_over = count > max_output - written
    prove("identical error, overflow and next output cursor", valid,
          z.If(count < 0, count, z.If(c_over, -2, written + count)) ==
          z.If(count < 0, count, z.If(rust_over, -2, count + written)))
    prove("successful output advance preserves the loop bound",
          [*valid, count >= 0, z.Not(rust_over)],
          z.And(written + count >= written, written + count <= max_output))
    # Re-evaluate the recursion bound on the tables actually addressed by
    # these two decompose_char bodies. It bounds even a callback-substituted
    # scalar, conditional on its decomposition succeeding.
    records = tables(original, False, "decompose_char")
    assert records == tables(candidate, True, "decompose_char")
    def u16(name):
        return [x for x, in struct.iter_unpack("<H", records[name])]
    graph = graph_bounds(u16("stage1"), u16("stage2"), records["properties"], u16("sequences"))
    bound = graph["maxOutputWordsPerScalar"]
    bounded_count = [*valid, count >= 0, count <= bound]
    prove("a bounded child count cannot wrap before the outer overflow test", bounded_count,
          z.And(written + count >= written, c_over == (written + count > max_output)))
    steps, total, delta = z.Ints("successful_scalars total_words next_words")
    prove("whole-string output stays within the per-scalar expansion envelope",
          [steps >= 0, total >= 0, total <= steps*bound, delta >= 0, delta <= bound],
          z.And(total+delta >= 0, total+delta <= (steps+1)*bound))
    prove("no output-count overflow below the derived scalar-count threshold",
          [steps >= 0, steps < max_output//bound, total <= steps*bound, delta <= bound],
          total+delta <= max_output)

    # C 1f70..1f7d counts down a 32-bit counter, initially the last
    # child index. Both Rust loops (683d0 and 684a0) maintain the current
    # index in r13 and add carry to rbp when another child is available.
    index, last = z.BitVecs("child_index last_child", 64)
    sequence = [z.ULE(index, last), z.ULE(last, 65535)]
    countdown = z.Extract(31, 0, last-index)
    next_index = z.If(z.ULT(index, last), index + 1, index)
    c_more = countdown != 0
    rust_more = z.And(z.ULT(index, last), z.ULE(next_index, last))
    prove("recursive child loops finish on the same iteration", sequence,
          c_more == rust_more)
    prove("recursive child index and countdown stay paired",
          [*sequence, c_more], z.And(next_index == index+1,
          countdown-1 == z.Extract(31, 0, last-next_index)))

    # The caller pointers can already differ at zero capacity. Rust
    # specializes the loop on its base at 683b3 and passes (NULL,0) on
    # the null branch. Re-establish the relation before each child call.
    rust_base = z.BitVec("recursive_rust_base", 64)
    recursive = [*valid, z.Implies(capacity > 0, rust_base == base)]
    has_room = z.And(rust_base != 0, capacity > written)
    child_room = z.If(has_room, capacity-written, 0)
    child_pointer = z.If(has_room, rust_base+4*written, 0)
    prove("child calls preserve capacity and positive-room address relation",
          recursive, z.And(child_room == c_room,
          z.Implies(c_room > 0, child_pointer == c_pointer)))
    prove("zero room stays zero throughout recursive descent",
          [*recursive, capacity == 0], z.And(c_room == 0, child_room == 0))

    # C 1f7d..1fad combines two disjoint fields with OR, Rust 683eb..
    # 68443 and 684b4..68503 use addition. Both advance one extra word
    # on the same tag. Table-index bounds are checked by the graph replay.
    first, second = z.BitVecs("sequence_first sequence_second", 16)
    high = (z.ZeroExt(16, first) << 10) & 0xffc00
    low = z.ZeroExt(16, second) & 0x3ff
    pair = (first & 0xf800) == 0xd800
    c_scalar = z.If(pair, (high | low) + 65536, z.ZeroExt(16, first))
    rust_scalar = z.If((z.ZeroExt(16,first) & 0xf800) == 0xd800,
                       high + low + 65536, z.ZeroExt(16, first))
    prove("both recursive loops decode the same child scalar", [], c_scalar == rust_scalar)
    # Concatenating the next successful child's output is an append to
    # the logical stream, even when its physical destination is full.
    emitted, child, room, pos = z.Ints("emitted child_words capacity_words position")
    nonnegative = [emitted >= 0, child >= 0, room >= 0]
    available = z.If(room > emitted, room-emitted, 0)
    prior_end = z.If(emitted < room, emitted, room)
    stored_words = z.If(child < available, child, available)
    new_end = z.If(emitted+child < room, emitted+child, room)
    prove("successive truncated child prefixes have the concatenated length", nonnegative,
          prior_end + stored_words == new_end)
    actual_child = z.And(pos >= emitted, pos < emitted+stored_words)
    prove("child writes exactly the new prefix suffix without touching earlier words", nonnegative,
          actual_child == z.And(pos >= prior_end, pos < new_end))
    return dict(images=images, obligations=claims, maxWordsPerScalar=bound,
                safeSuccessfulScalarCount=max_output//bound,
                recursiveCalls=dict(original=recursive_calls(original, False), candidate=recursive_calls(candidate, True)),
                checkedControlBlocks=dict(original=check_control_blocks(original, False),
                                          candidate=check_control_blocks(candidate, True)),
                scope="Manual x86-64 cursor summaries assuming equal successful decode widths and "
                      "equal decompose_char counts. Nonnegative capacities with storage for any "
                      "positive capacity. No output-pointer equality is required at zero room. "
                      "The sequence-loop summaries compare child iteration, scalar decoding and output arguments. "
                      "Callback effects, callee writes and canonical ordering are separate.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    args.report.write_text(json.dumps(verify(args.original, args.candidate), indent=2) + "\n")
