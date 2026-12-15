"""Compare the pinned internal 24-bit block-header parsers and their output records."""
import argparse
import hashlib
import json
import struct
from pathlib import Path

from elftools.elf.elffile import ELFFile
import z3 as z

from prove_frame_magic import impossible


def check_body(path, rust):
    pattern = ("""48c7c0b8ffffff 4883fe03 7232 0fb737 0fb64f02 c1e110 09f1
               89f0 d1e8 83e003 c1e903 83e601 8902 897204 894a08 83f801
               740c 83f803 7508 48c7c0ecffffff c3 89c8 c3""" if rust else
               """f30f1efa 48c7c1b8ffffff 4883fe02 763b 0fb64702 0fb70f c1e010
               01c8 89c6 89c1 d1e8 83e101 c1ee03 83e003 894a04 b901000000
               8902 897208 83f801 740e 83f803 48c7c1ecffffff 480f45ce 4889c8 c3""")
    with path.open("rb") as f:
        elf = ELFFile(f)
        assert elf.little_endian and elf["e_machine"] == "EM_X86_64"
        symbol, = elf.get_section_by_name(".symtab").get_symbol_by_name("ZSTD_getcBlockSize")
        assert symbol["st_info"]["type"] == "STT_FUNC"
        pc, size = symbol["st_value"], symbol["st_size"]
        seg, = (s for s in elf.iter_segments() if s["p_type"] == "PT_LOAD" and
                s["p_flags"] == 5 and 0 <= pc-s["p_vaddr"] <= s["p_filesz"]-size)
        f.seek(seg["p_offset"] + pc - seg["p_vaddr"])
        assert f.read(size) == bytes.fromhex(pattern)
    return hex(pc)


def check_consumer(path, rust, parser_entry):
    # The register and stack-field summaries refer to these exact releases.
    pinned = ("f28ab14aa604bfa8837fdc6b66810b71c03f0d41bb3dec4f427485575ac1a5f0" if rust else
              "5b40170a9b09d931c28c18f16c838a2d1bd5e550aac70b6f57e384802f9b06d4")
    assert hashlib.sha256(path.read_bytes()).hexdigest() == pinned
    with path.open("rb") as f:
        elf = ELFFile(f)
        public, = elf.get_section_by_name(".dynsym").get_symbol_by_name("ZSTD_decompressContinue")
        pc = 0xbf857 if rust else 0xa30bd
        assert public["st_value"] <= pc < public["st_value"] + public["st_size"]
        offset, = elf.address_offsets(pc-13, 19)
        f.seek(offset)
        prep = f.read(13)
        # RDX points to a private 12-byte record, ESI=3, RDI is the input.
        assert prep == bytes.fromhex("488d542408 be03000000 4c89e7" if rust else
                                     "488d542414 be03000000 4c89f7")
        assert call_target(elf, f, pc, rust) == int(parser_entry, 16)
        history, = elf.get_section_by_name(".symtab").get_symbol_by_name("ZSTD_checkContinuity")
        history_pc = 0xbf78b if rust else 0xa2e43
        assert public["st_value"] <= history_pc < public["st_value"] + public["st_size"]
        address, = elf.address_offsets(history_pc, 6)
        f.seek(address)
        assert call_target(elf, f, history_pc, rust) == history["st_value"]
        # Through the stage range check: consumed += supplied, mod 2^64.
        # C reloads the stage after the call. Rust retains its entry value.
        # The continuity helper's writes do not touch stage at DCtx+0x752c.
        counter = bytes.fromhex("488bab18750000 4c01f5 4889ab18750000 4183fd07" if rust else
                                "488bb318750000 8b932c750000 4801ee 4889b318750000 83fa07")
        f.seek(address + (6 if rust else 5))
        assert f.read(len(counter)) == counter
        check_skip_dispatch(elf, f, rust)
        check_payload_calls(elf, f, rust)
        check_trace_target(elf, f, rust)
        update, = elf.get_section_by_name(".symtab").get_symbol_by_name("ZSTD_XXH64_update")
        update_pc = 0xbfc3c if rust else 0xa33f3
        offset, = elf.address_offsets(update_pc, 6)
        f.seek(offset)
        assert call_target(elf, f, update_pc, rust) == update["st_value"]
    return hex(pc), hex(history_pc)


def check_trace_target(elf, f, rust):
    pc = 0xbf9cd if rust else 0xa2fe0
    offset, = elf.address_offsets(pc, 6)
    f.seek(offset)
    target = call_target(elf, f, pc, rust)
    offset, = elf.address_offsets(target, 10)
    f.seek(offset)
    if rust:
        # Local assembly accessor loads the weak end hook into RAX.
        assert f.read(3) == bytes.fromhex("488b05")
        slot = target + 7 + struct.unpack("<i", f.read(4))[0]
        assert f.read(1) == bytes.fromhex("c3")
    else:
        assert f.read(6) == bytes.fromhex("f30f1efa ff25")
        slot = target + 10 + struct.unpack("<i", f.read(4))[0]
        assert slot == 0xd3f98  # Also tested at a2f70.
    relocs = elf.get_section_by_name(".rela.dyn")
    reloc, = (r for r in relocs.iter_relocations() if r["r_offset"] == slot)
    symbol = elf.get_section(relocs["sh_link"]).get_symbol(reloc["r_info_sym"])
    assert reloc["r_info_type"] == 6 and symbol["st_info"]["bind"] == "STB_WEAK"
    assert symbol.name == "ZSTD_trace_decompress_end"


def check_checksum_trace():
    # Summaries of C a2f40..a2fe0 and Rust bf987..bfa27. Model each
    # 8-byte record slot in increasing address order (little endian).
    token, hook, dsize, attrs, decoded, consumed, ctx = z.BitVecs(
        "trace_token trace_hook dict_size dict_attrs trace_decoded trace_consumed trace_ctx", 64)
    validate, word = z.BitVecs("trace_validate trace_word", 32)
    digest = z.BitVec("trace_digest", 64)
    good = word == z.Extract(31, 0, digest)
    c_calls = z.And(z.Or(validate == 0, good), hook != 0, token != 0)
    rust_skips = z.Or(z.And(validate != 0, z.Not(good)), token == 0, hook == 0)
    impossible(c_calls == rust_skips)
    zero = z.BitVecVal(0, 64)
    # C zeroes two consecutive slots and conditionally overwrites both.
    # Rust always stores dictionary size and conditionally loads attributes.
    c = [z.BitVecVal(0x100002968,64), z.If(dsize != 0, attrs, zero),
         z.If(dsize != 0, dsize, zero), decoded, consumed, zero, zero, ctx]
    rust = [z.Concat(z.BitVecVal(1,32), z.BitVecVal(10600,32)),
            z.If(dsize == 0, zero, attrs), dsize, decoded, consumed, zero, zero, ctx]
    impossible(z.Or(*(a != b for a,b in zip(c,rust))))


def check_skip_dispatch(elf, f, rust):
    # Signed 32-bit offsets relative to the table, not the next slot.
    table = 0x1a396c if rust else 0xc6d20
    offset, = elf.address_offsets(table + 6 * 4, 8)
    f.seek(offset)
    header, payload = (table + relative for relative in struct.unpack("<ii", f.read(8)))
    assert (header, payload) == ((0xbf958, 0xbfa29) if rust else (0xa3220, 0xa2fe8))
    offset, = elf.address_offsets(payload, 21)
    f.seek(offset)
    assert f.read(21) == bytes.fromhex("48c783e074000000000000 c7832c75000000000000")
    # Stage 6 copies the supplied tail to header+8-length, then loads
    # header[4:8]. C uses memcpy and Rust uses memmove. Equal for valid
    # disjoint source and destination spans. Check every byte of the
    # possible tail placements under an arbitrary common eight-byte header.
    # Instruction summaries: C a3220..a324f, Rust bf958..bf982.
    if rust:
        return
    context, length = z.BitVecs("skip_context skip_length", 64)
    impossible(context - length + 0x176cc != (context + 0x176c4 - length) + 8)
    old = [z.BitVec(f"skip_header_{i}", 8) for i in range(8)]
    src = [z.BitVec(f"skip_source_{i}", 8) for i in range(8)]
    for n in range(9):
        copied = old[:8-n] + src[:n]
        # Independent specification reads each size byte from the old
        # prefix or the newly supplied tail, in little-endian order.
        size_bytes = [old[i] if i < 8-n else src[i-(8-n)] for i in range(4, 8)]
        impossible(z.Concat(*reversed(copied[4:])) != z.Concat(*reversed(size_bytes)))


def check_payload_calls(elf, f, rust):
    # Both jump-table entries for regular/last payload reach the same
    # dispatch. The kind-zero branch leads to the copy below.
    table = 0x1a396c if rust else 0xc6d20
    offset, = elf.address_offsets(table + 12, 8)
    f.seek(offset)
    assert all(table + delta == (0xbf7c6 if rust else 0xa2e80)
               for delta in struct.unpack("<ii", f.read(8)))
    if rust:
        check_libc_call(elf, f, rust, "memmove", 0xbfb16, "4889cf 4c89e6 4c89f2")
        check_libc_call(elf, f, rust, "memset", 0xbfbe2, "410fb63424 4889cf 4989d6")
    else:
        check_libc_call(elf, f, rust, "memmove", 0xa2ebe, "4889ea 4c89f6 4c89ef 4989ec")
        check_libc_call(elf, f, rust, "memset", 0xa32ce, "0fb6f0 4c89e2 4c89ef")


def check_libc_call(elf, f, rust, name, pc, setup):
    setup = bytes.fromhex(setup)
    section = ".rela.dyn" if rust else ".rela.plt"
    offset, = elf.address_offsets(pc-len(setup), len(setup)+6)
    f.seek(offset)
    assert f.read(len(setup)) == setup
    if rust:
        assert f.read(2) == bytes.fromhex("ff15")
        slot = pc + 6 + struct.unpack("<i", f.read(4))[0]
    else:
        assert f.read(1) == bytes.fromhex("e8")
        plt = pc + 5 + struct.unpack("<i", f.read(4))[0]
        offset, = elf.address_offsets(plt, 10)
        f.seek(offset)
        assert f.read(6) == bytes.fromhex("f30f1efa ff25")
        slot = plt + 10 + struct.unpack("<i", f.read(4))[0]
    relocs = elf.get_section_by_name(section)
    reloc, = (r for r in relocs.iter_relocations() if r["r_offset"] == slot)
    assert reloc["r_info_type"] == (6 if rust else 7)
    assert elf.get_section(relocs["sh_link"]).get_symbol(reloc["r_info_sym"]).name == name


def check_raw_copy_guards():
    # C a2ea0..a2edd / Rust bfaeb..bfb41. The accepted prefix is
    # positive, no larger than the 21-bit block size decoded earlier.
    n, expected, capacity, dst = z.BitVecs("raw_n raw_expected raw_capacity raw_dst", 64)
    reachable = z.And(n != 0, z.ULE(n, expected), z.ULE(expected, (1 << 21)-1))
    c_rc = z.If(z.ULT(capacity, n), -70, z.If(dst == 0, -74, 0))
    rust_rc = z.If(z.UGT(n, capacity), -70, z.If(z.And(n != 0, dst == 0), -74, 0))
    impossible(z.And(reachable, c_rc != rust_rc))
    impossible(z.And(reachable, z.Or(z.UGT(n, -120), z.UGT(expected-n, expected))))


def check_rle_guards():
    # C a32a8..a32e8, a3355, a33fd and Rust bfac4, bfbc9..bfbeb,
    # bfc10, bf80c and bfb31. Zero-size memset writes no output bytes.
    size = z.ZeroExt(43, z.BitVec("rle_header_size", 21))
    limit = z.ZeroExt(32, z.BitVec("rle_limit", 32))
    cap, dst = z.BitVecs("rle_capacity rle_dst", 64)
    c_capacity = z.ULT(cap, size)
    c_null = z.And(dst == 0, size != 0)
    c_fill = z.And(z.Not(c_capacity), dst != 0)
    c_rc = z.If(c_capacity, -70, z.If(c_null, -74, z.If(z.ULT(limit, size), -20, 0)))
    fits = z.ULE(size, cap)
    rust_fill = z.And(fits, size != 0, dst != 0)
    rust_rc = z.If(fits, z.If(size == 0, 0, z.If(dst == 0, -74,
                   z.If(z.ULE(size, limit), 0, -20))), -70)
    impossible(c_rc != rust_rc)
    impossible(z.If(c_fill, size, 0) != z.If(rust_fill, size, 0))


def check_raw_finish():
    # Starting after the successful positive copy and block-limit check.
    # With checksum validation disabled, both unconditionally increment
    # decoded and assign previousDstEnd=dst+n. The remaining comparisons
    # below summarize C a2f07..a2f39/a33a4 and Rust bfc55..bfc77/bf600.
    n, expected, decoded, declared = z.BitVecs("finish_n finish_expected decoded_before declared_size", 64)
    stage, checksum = z.BitVecs("finish_stage finish_checksum", 32)
    remaining = expected - n
    valid = z.And(n != 0, z.ULE(n, expected), z.ULE(expected, (1 << 21)-1),
                  z.Or(stage == 3, stage == 4))
    def result(count, wanted, state):
        return z.Concat(count, wanted, state)
    zero, three, four, error = [z.BitVecVal(x, 64) for x in (0, 3, 4, -20)]
    idle, header, trailer = [z.BitVecVal(x, 32) for x in (0, 2, 5)]
    c = z.If(remaining != 0, result(n, remaining, stage),
             z.If(stage != 4, result(n, three, header),
                  z.If(z.And(declared != -1, declared != decoded+n), result(error, zero, stage),
                       z.If(checksum == 0, result(n, zero, idle), result(n, four, trailer)))))
    # Rust finish_block returns either a size_t error or zero. The public
    # caller substitutes the byte count for a non-error result.
    mismatch = z.And(stage == 4, z.Not(z.Or(declared == -1, n+decoded == declared)))
    rc = z.If(mismatch, error, zero)
    next_count = z.If(stage != 4, three, z.If(z.Or(mismatch, checksum == 0), zero, four))
    next_stage = z.If(stage != 4, header, z.If(mismatch, stage, z.If(checksum != 0, trailer, idle)))
    rust = z.If(remaining == 0, result(z.If(z.UGT(rc, -120), rc, n), next_count, next_stage),
                result(n, remaining, stage))
    impossible(z.And(valid, c != rust))


def call_target(elf, f, pc, rust):
    if rust:
        call = f.read(6)
        assert call[:2] == bytes.fromhex("ff15")
        slot = pc + 6 + struct.unpack_from("<i", call, 2)[0]
        reloc, = (r for r in elf.get_section_by_name(".rela.dyn").iter_relocations()
                  if r["r_offset"] == slot)
        assert reloc["r_info_type"] == 8 and reloc["r_info_sym"] == 0
        target = reloc["r_addend"]
    else:
        call = f.read(5)
        assert call[0] == 0xe8
        target = pc + 5 + struct.unpack_from("<i", call, 1)[0]
    return target



def check_entry_guard():
    # C a2db1..a2e38: a raw payload uses CMOVA then replaces zero by one.
    # Rust bf714..bf778: CMOVAE chooses the minimum and ADC adds the carry
    # from CMP minimum,1. Both reject before calling checkContinuity.
    stage, kind = z.BitVecs("entry_stage entry_block_type", 32)
    expected, supplied = z.BitVecs("entry_expected entry_supplied", 64)
    c_raw = z.And(z.ULE(stage - 3, 1), kind == 0)
    c_min = z.If(z.UGT(expected, supplied), supplied, expected)
    c_wanted = z.If(c_raw, z.If(c_min == 0, 1, c_min), expected)
    rust_raw = z.And(stage != 0, z.ULE(stage + 0xfffffffd, 1), kind == 0)
    rust_min = z.If(z.UGE(expected, supplied), supplied, expected)
    adjusted = rust_min + z.If(z.ULT(rust_min, 1), z.BitVecVal(1, 64), z.BitVecVal(0, 64))
    rust_wanted = z.If(rust_raw, adjusted, expected)
    # A zero result below represents reaching the next basic block only.
    c = z.If(z.And(stage == 0, expected == 0), -60, z.If(supplied == c_wanted, 0, -72))
    rust = z.If(z.And(stage == 0, expected == 0), -60, z.If(supplied != rust_wanted, -72, 0))
    impossible(c != rust)
    impossible(c_raw != z.And(z.Or(stage == 3, stage == 4), kind == 0))
    impossible(z.And(c_raw, expected != 0,
                     (c == 0) != z.And(supplied != 0, z.ULE(supplied, expected))))


def check_continuity():
    # Pinned AMD64 helper bodies, C b2350..b2405 and Rust cbce0..cbd71.
    # The four adjacent pointer fields start at DCtx+0x74c0. On a new
    # segment C packs two pairs of pointers into SSE registers for storage.
    prev, prefix, virtual, end, dst, capacity = z.BitVecs(
        "prev prefix virtual_start dictionary_end dst capacity", 64)
    window, processed = z.BitVecs("window processed", 64)
    flag = z.BitVec("continuity_flag", 32)
    moved = z.And(capacity != 0, prev != dst)
    c_virtual = z.If(moved, dst - (prev - prefix), virtual)
    rust_virtual = z.If(moved, (prefix - prev) + dst, virtual)
    impossible(c_virtual != rust_virtual)
    c_prev = z.If(moved, dst, prev)
    rust_prev = z.If(z.Or(capacity == 0, dst == prev), prev, dst)
    impossible(c_prev != rust_prev)
    impossible(z.If(moved, prev, end) != z.If(z.Or(capacity == 0, dst == prev), end, prev))
    c_trim = z.And(capacity != 0, flag != 0, processed != 0, z.UGE(processed, window))
    rust_skip = z.Or(capacity == 0, flag == 0, processed == 0, z.ULT(processed, window))
    impossible(c_trim == rust_skip)
    # At the trim join, prove for arbitrary agreed prefix, virtual start
    # and destination. This also covers the unchanged (contiguous) path.
    distance = dst - prefix
    available = prefix - virtual
    impossible(prefix - available != virtual)
    impossible(prefix + (distance - window) != prefix - (window - distance))
    # Factor the final subtraction and quantify over the two distances.
    distance, available = z.BitVecs("prefix_distance available_history", 64)
    needed = window - distance
    zero = z.BitVecVal(0, 64)
    c_back = z.If(z.UGE(distance, window), zero,
                  z.If(z.ULT(available, needed), available, needed))
    remaining = z.If(z.UGE(window, distance), needed, zero)
    rust_back = z.If(z.UGE(remaining, available), available, remaining)
    impossible(c_back != rust_back)


def verify(original, candidate):
    entries = [check_body(path, rust) for path, rust in ((original, False), (candidate, True))]
    length = z.BitVec("length", 64)
    low = z.ZeroExt(16, z.BitVec("first_two_bytes", 16))
    high = z.ZeroExt(24, z.BitVec("third_byte", 8)) << 16
    c = low + high
    rust = low | high
    # All three input bytes are loaded before either implementation stores any
    # field. The three disjoint u32 writes may be reordered.
    c_fields = (z.LShR(c, 1) & 3, c & 1, z.LShR(c, 3))
    r_fields = (z.LShR(low, 1) & 3, low & 1, z.LShR(rust, 3))
    c_short, r_short = z.ULE(length, 2), z.ULT(length, 3)
    impossible(c_short != r_short)
    impossible(z.Or(*(a != b for a, b in zip(c_fields, r_fields))))
    c_type, _, c_size = c_fields
    r_type, _, r_size = r_fields
    error, short = (z.BitVecVal(k, 64) for k in (-20, -72))
    c_ret = z.If(c_short, short, z.If(c_type == 1, 1, z.If(c_type != 3, z.ZeroExt(32,c_size), error)))
    r_ret = z.If(r_short, short, z.If(r_type == 1, z.ZeroExt(32,r_type),
                                     z.If(r_type == 3, error, z.ZeroExt(32,r_size))))
    impossible(c_ret != r_ret)
    sites = [check_consumer(path, rust, entry) for path, rust, entry in
             ((original, False, entries[0]), (candidate, True, entries[1]))]
    check_entry_guard()
    check_raw_copy_guards()
    check_rle_guards()
    check_raw_finish()
    check_checksum_trace()
    check_continuity()
    limit = z.ZeroExt(32, z.BitVec("context_block_limit", 32))
    # C a30c2..a3103; Rust bf85d..bf86d and bfa71..bfaa6. Both
    # write expected, block type and RLE size before branching on zero.
    c_accept = z.And(z.ULE(c_ret, -120), z.UGE(limit, c_ret), c_ret != 0)
    r_accept = z.And(z.ULE(r_ret, -120), z.ULE(r_ret, limit), r_ret != 0)
    impossible(z.And(length == 3, c_accept != r_accept))
    # C a3340 uses SBB EAX,EAX then adds 4. Rust bfaac sets EAX=4
    # before SBB EAX,0. Both CMP their parser's lastBlock field with 1.
    borrow_c = z.If(z.ULT(c_fields[1], 1), z.BitVecVal(1, 32), z.BitVecVal(0, 32))
    borrow_r = z.If(z.ULT(r_fields[1], 1), z.BitVecVal(1, 32), z.BitVecVal(0, 32))
    impossible((-borrow_c + 4) != (4 - borrow_r))
    declared, decoded = z.BitVecs("frame_content_size decoded_size", 64)
    checksum = z.BitVec("frame_checksum_flag", 32)
    # Compare (return code, expected bytes, stage) from the empty payload
    # join. Both already stored expected=0; the incoming stage is blockHeader.
    def outcome(rc, expected, stage):
        return z.Concat(z.BitVecVal(rc, 64), z.BitVecVal(expected, 64), z.BitVecVal(stage, 32))
    corrupt = outcome(-20, 0, 2)
    another_header = outcome(0, 3, 2)
    read_checksum = outcome(0, 4, 5)
    finished = outcome(0, 0, 0)
    # C a3103..a3158, a3204, a32f0 and the untraced a3420 -> a2fe8 exit.
    c_empty = z.If(c_type != 0, corrupt, z.If(c_fields[1] == 0, another_header,
                   z.If(z.And(declared != -1, decoded != declared), corrupt,
                        z.If(checksum == 0, finished, read_checksum))))
    # Rust bfbf0..bfc0e calls finish_block with lastBlock != 0; bf600
    # dispatches on last, the unknown-size sentinel, equality and checksum.
    r_finish = z.If(r_fields[1] == 0, another_header,
                    z.If(z.Or(declared == -1, declared == decoded),
                         z.If(checksum != 0, read_checksum, finished), corrupt))
    r_empty = z.If(r_type == 0, r_finish, corrupt)
    impossible(z.And(length == 3, c_ret == 0, c_empty != r_empty))
    return dict(entries=entries, decoderCallSites=[pair[0] for pair in sites],
                continuityCallSites=[pair[1] for pair in sites],
                checksumTrace="At checksum stage with corresponding decoder contexts, ordinary stable source "
                "and matching low 32 digest bits when validation is active, both call the resolved weak end hook "
                "exactly when the trailer passes or validation is off, the hook exists, and token is nonzero. "
                "Equal token and corresponding 64-byte trace records for arbitrary sizes and dictionary fields. "
                "Compares arguments at the call boundary; digest computation and callback effects excluded.",
                rlePayload="On stages 3/4 with an accepted readable RLE payload byte, for all 21-bit sizes, "
                "both clear expected, reject insufficient capacity (-70) or a null destination for nonzero output "
                "(-74), otherwise fill the same range with the original source byte before checking the block "
                "limit (-20 on overflow). Assumes valid ordinary storage disjoint from context; source may be "
                "inside destination. Zero-sized fills have no memory effect. Ends at the decoded-size update.",
                rawFinish="After a valid positive raw copy within the block limit, with checksum validation "
                "disabled and tracing inactive, both advance decoded size and output end alike. All prefix "
                "lengths agree on return, expected length and stage through partial, ordinary and final blocks, "
                "including declared-size mismatch and pending checksum. With validation enabled both call their "
                "local XXH64 update on the output range; its effects are a separate obligation.",
                rawCopy="For positive accepted raw prefixes through the 21-bit block length on stages 3/4, "
                "insufficient destination capacity returns -70 and a null destination with sufficient capacity "
                "returns -74, before copying or decrementing expected. Otherwise both call libc memmove(dst, "
                "src, supplied) and subtract supplied from expected before the block-limit check. Assumes valid "
                "possibly overlapping buffers disjoint from the live decoder context, standard libc and ABI. "
                "Ends before checksum updates or frame completion.",
                skippableStages="Under the standard copy contracts, for an accepted 0..8-byte header tail in "
                "valid disjoint storage, stage 6 completes the eight-byte header, zero-extends its little-endian "
                "32-bit payload size into expected, sets stage 7 and returns zero. Stage 7 accepts the wanted "
                "length and clears stage and expected with return zero, without reading payload bytes.",
                beforeStageDispatch="Every accepted call reaches the checked history helper with the original "
                "context, destination and capacity. Both then add the supplied input length to the same 64-bit "
                "consumed counter modulo 2^64 and range-check the unchanged stage against seven.",
                continuity="Pinned ZSTD_checkContinuity helper bodies leave the same four history pointers for every "
                "matching valid ordinary context, destination address and capacity. Includes window trimming. "
                "Compares final context state, excluding concurrent access and faults.",
                entryGuard="For every expected and supplied 64-bit length and matching context stage and block type, "
                "the same calls reach continuity processing. Rejections return -60 for stage zero with zero "
                "expected length, otherwise -72. No caller buffer access or context writes on these exits. "
                "For raw payload stages with positive expected length, any positive prefix up to that length is accepted.",
                emptyTransition="At the zero-payload join, matching declared and decoded sizes and checksum fields, "
                "inactive tracing. Equal return, next size and stage for empty raw and invalid empty "
                "compressed blocks. Includes unknown content size and final-size mismatch.",
                nonemptyTransition="From the public block-header case with matching context limits, "
                "both call this parser with length three. Accepted nonempty payloads set matching "
                "expected size, type, original size and stage (3 for regular, 4 for last). "
                "Earlier context changes and payload consumption excluded.", originalSha256=hashlib.sha256(original.read_bytes()).hexdigest(),
                candidateSha256=hashlib.sha256(candidate.read_bytes()).hexdigest(),
                scope="Manual AMD64 instruction summaries bound to complete local function bodies. All "
                      "24-bit headers and 64-bit input sizes. Below three bytes neither reads nor writes "
                      "caller memory. Otherwise they read three bytes, set blockType, lastBlock and "
                      "origSize at offsets 0, 4 and 8, and return the same size or error. Requires valid "
                      "ordinary storage; the order of disjoint record stores and input loads may differ.")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require assertions")
    cli = argparse.ArgumentParser()
    for name in ("original", "candidate", "report"):
        cli.add_argument(name, type=Path)
    args = cli.parse_args()
    args.report.write_text(json.dumps(verify(args.original, args.candidate), indent=2)+"\n")
