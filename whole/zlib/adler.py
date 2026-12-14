"""Check the x86-64 Adler checksum module and capability flag."""
import ctypes as c
import os
import json
import random
import sys

ref,port=[c.CDLL(path,mode=os.RTLD_LOCAL|os.RTLD_DEEPBIND) for path in sys.argv[1:]]
assert port.adler32_simd_built()==(ref.zlibCompileFlags()>>14)&1
rng=random.Random(11)
buf=c.create_string_buffer(rng.randbytes(66552))
calls=0
for name in ("adler32","adler32_z","adler32_combine","adler32_combine64"):
    funcs=[getattr(lib,name) for lib in (ref,port)]
    combine="combine" in name
    for f in funcs:
        f.restype=c.c_ulong
        f.argtypes=[c.c_ulong,c.c_ulong,c.c_int64] if combine else [c.c_ulong,c.c_void_p,c.c_size_t if name.endswith("_z") else c.c_uint]
    for i in range(128):
        for n in (-1,0,1,15,32,63,64,127,5552,5553,65537):
            seed=rng.getrandbits(64)
            args=(seed,rng.getrandbits(64),n) if combine else (seed,None if n<0 else c.byref(buf,i),max(n,0))
            assert funcs[0](*args)==funcs[1](*args),(name,i,n)
            calls+=1
print(json.dumps(dict(adlerFunctions=4,calls=calls)))
