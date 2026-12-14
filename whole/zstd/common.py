"""Check the common version and error module against the pinned zstd library."""
import ctypes as c
import json
import sys

def observe(path):
    lib = c.CDLL(path)
    rows = []
    def run(name, result, arg=None, values=()):
        fn = getattr(lib, name)
        fn.restype = result
        fn.argtypes = [arg] if arg else []
        if arg:
            rows.extend((name, n, fn(n)) for n in values)
        else:
            rows.append((name, None, fn()))
    run("ZSTD_versionNumber", c.c_uint)
    run("ZSTD_versionString", c.c_char_p)
    run("ZSTD_isDeterministicBuild", c.c_int)
    max_size = c.c_size_t(-1).value
    sizes = sorted({0, 1, 255, 256, 1 << 31, 1 << 63, *(max_size - n for n in range(257))})
    run("ZSTD_isError", c.c_uint, c.c_size_t, sizes)
    run("ZSTD_getErrorCode", c.c_uint, c.c_size_t, sizes)
    run("ZSTD_getErrorName", c.c_char_p, c.c_size_t, sizes)
    run("ZSTD_getErrorString", c.c_char_p, c.c_uint, [*range(257), 1 << 31, (1 << 32) - 1])
    return rows

expected, actual = map(observe, sys.argv[1:])
assert actual == expected, next((pair for pair in zip(expected, actual) if pair[0] != pair[1]), None)
internal = c.CDLL(sys.argv[2]).ERR_getErrorString
internal.argtypes = [c.c_uint]
internal.restype = c.c_char_p
for name, code, value in expected:
    if name == "ZSTD_getErrorString":
        assert internal(code) == value, code
print(json.dumps(dict(publicFunctions=len({row[0] for row in actual}), comparedReturns=len(actual))))
