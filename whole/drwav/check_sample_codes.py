"""Compare every input code for the public 8-, 16- and 24-bit sample converters."""
import argparse
import ctypes
import hashlib
import json
from pathlib import Path
import sys


def samples(width):
    # Two low bytes repeat for every 65536-code block.
    count = min(65536, 1 << (8 * width))
    block = bytearray(count * width)
    block[0::width] = bytes(range(256)) * (count // 256)
    if width >= 2:
        block[1::width] = b"".join(bytes([i]) * 256 for i in range(256))
    for first in range(0, 1 << (8 * width), count):
        if width == 3:
            block[2::3] = bytes([first >> 16]) * count
        yield first, count, bytes(block)


def compare(libraries, name, width, output_size):
    functions = [getattr(lib, name) for lib in libraries]
    for fn in functions:
        fn.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_size_t]
        fn.restype = None
    digest = hashlib.sha256()
    for first, count, block in samples(width):
        outputs = []
        for fn, fill in zip(functions, (0x55, 0xaa)):
            source = ctypes.create_string_buffer(block, len(block))
            guard = 32
            size = count * output_size
            target = ctypes.create_string_buffer(size + 2 * guard)
            ctypes.memset(target, fill, len(target))
            fn(ctypes.byref(target, guard), source, count)
            raw = target.raw
            marker = bytes([fill]) * guard
            if raw[:guard] != marker or raw[-guard:] != marker or source.raw != block:
                raise ValueError(f"{name}: changed input or output guard in block {first}")
            outputs.append(raw[guard:-guard])
        if outputs[0] != outputs[1]:
            byte = next(i for i,(a,b) in enumerate(zip(*outputs)) if a != b)
            raise ValueError(f"{name}: different output at input code {first + byte // output_size:#x}")
        digest.update(outputs[0])
    return dict(inputCodes=1 << (8 * width), outputBytesPerSample=output_size,
                outputSha256=digest.hexdigest())


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    for key in ("original", "candidate", "report"):
        cli.add_argument(key, type=Path)
    args = cli.parse_args()
    if sys.byteorder != "little":
        cli.error("requires the little-endian target")
    images = [args.original.resolve(), args.candidate.resolve()]
    libraries = [ctypes.CDLL(str(path)) for path in images]
    rows = {}
    for src, width in (("u8",1), ("alaw",1), ("mulaw",1), ("s16",2), ("s24",3)):
        for dst, size in (("s16",2), ("s32",4), ("f32",4)):
            if src != dst:
                name = f"drwav_{src}_to_{dst}"
                rows[name] = compare(libraries, name, width, size)
    report = dict(sha256={k: hashlib.sha256(p.read_bytes()).hexdigest()
                          for k,p in zip(("original","candidate"),images)}, functions=rows,
                  scope="All source sample bit patterns in ascending code order in disjoint buffers, "
                        "256 or 65536 samples per call, default host floating-point environment. "
                        "Output bytes, input preservation and 32-byte output guards compared.")
    args.report.write_text(json.dumps(report, indent=2) + "\n")
