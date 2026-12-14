"""Check the bundled CRC API using explicit paths to both shared libraries."""
import ctypes as c
import json
import os
import random
import sys

word, size, offset, ptr = c.c_ulong, c.c_size_t, c.c_longlong, c.c_void_p
abi = {"crc32": (word, ptr, c.c_uint), "crc32_z": (word, ptr, size),
       "crc32_combine": (word, word, offset), "crc32_combine64": (word, word, offset),
       "crc32_combine_gen": (offset,), "crc32_combine_gen64": (offset,),
       "crc32_combine_op": (word, word, word)}
libs = [c.CDLL(path, mode=os.RTLD_LOCAL | os.RTLD_DEEPBIND) for path in sys.argv[1:]]
assert len(libs) == 2
for lib in libs:
    for name, args in abi.items():
        f = getattr(lib, name)
        f.argtypes, f.restype = args, word
    lib.get_crc_table.argtypes, lib.get_crc_table.restype = [], c.POINTER(c.c_uint32)
assert libs[0].get_crc_table()[:256] == libs[1].get_crc_table()[:256]
counts = {key: 0 for key in abi}
def compare(name, *args):
    ref, actual = (getattr(lib, name)(*args) for lib in libs)
    assert ref == actual, (name, counts[name], ref, actual)
    counts[name] += 1

rng = random.Random(5443)
buf = c.create_string_buffer(rng.randbytes(66016))
for name in ("crc32", "crc32_z"):
    for seed in (0, 1, 0xffffffff, 0x1234567812345678, 0xffffffffffffffff):
        compare(name, seed, None, 0)
        for start in range(8):
            for length in (0, 1, 2, 3, 8, 15, 16, 31, 32, 63, 64, 255, 256, 4093, 65537):
                compare(name, seed, c.byref(buf, start), length)
for length in [-1, -(2**63), 0, 1, 2, 255, 256, 2**31, 2**62, 2**63-1] + [rng.getrandbits(63) for _ in range(128)]:
    a, b = rng.getrandbits(64), rng.getrandbits(64)
    for name in ("crc32_combine_gen", "crc32_combine_gen64"):
        compare(name, length)
    for name in ("crc32_combine", "crc32_combine64"):
        compare(name, a, b, length)
    compare("crc32_combine_op", a, b, libs[0].crc32_combine_gen64(length))
print(json.dumps({"crcFunctions": 8, "tableEntries": 256, "calls": sum(counts.values())}))
