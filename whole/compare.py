"""Compare valid caller-visible results against the independently built pinned DSO."""
import ctypes as c
import json
import os
import random
import sys
import zlib
from pathlib import Path

key, original, candidate = sys.argv[1:]
pair = [c.CDLL(path, mode=os.RTLD_LOCAL | os.RTLD_DEEPBIND) for path in (original,candidate)]
apis=json.loads((Path(__file__).parent/"wave.json").read_text())[key]["api"]
rng=random.Random(20261214)
counts={name:0 for name in apis}
I,U,Q,S,P,B=c.c_int,c.c_uint,c.c_uint64,c.c_size_t,c.c_void_p,c.c_bool

def fn(lib,name,ret,*args):
    f=getattr(lib,name); f.restype=ret; f.argtypes=args
    return f

def compare(name, operation):
    ref, actual = (operation(lib) for lib in pair)
    if ref != actual:
        raise ValueError(f"{name} case {counts[name]} expected {str(ref)[:120]} got {str(actual)[:120]}")
    counts[name]+=1

def scalar(name,ret,types,*args):
    compare(name,lambda lib:fn(lib,name,ret,*types)(*args))

def write(lib,name,data,cap,ret,types,invoke):
    buf=c.create_string_buffer(b'\x5a'*(cap+16))
    result=invoke(fn(lib,name,ret,*types),buf)
    return result,buf.raw

if key in ('xxhash','deflate','lz4','stb'):
    for n in [*range(66),95,128,255,1024,5552,5553,8192,66000]:
        for data in [rng.randbytes(n), (b'abracadabra'*((n+10)//11))[:n]]:
            if key=='xxhash':
                for name,ty in [('XXH32',U),('XXH64',Q)]:
                    for seed in [0,1,rng.getrandbits(ty is Q and 64 or 32)]:
                        scalar(name,ty,[P,S,ty],data,n,seed)
            elif key=='deflate':
                for name,sz in [('adler32',U),('adler32_z',S)]:
                    for seed in [0,1,0xffffffff]:
                        scalar(name,Q,[Q,P,sz],seed,data,n)
                        if n == 0:
                            scalar(name,Q,[Q,P,sz],seed,None,n)
                for name in ('adler32_combine','adler32_combine64'):
                    for length in [n,-1,n+(1<<34)]:
                        scalar(name,Q,[Q,Q,c.c_int64],zlib.adler32(data),zlib.adler32(data[::-1]),length)
            elif key=='lz4':
                scalar('LZ4_compressBound',I,[I],n)
                block=c.create_string_buffer(n+n//255+16)
                size=fn(pair[0],'LZ4_compress_default',I,P,P,I,I)(data,block,n,len(block))
                assert size>0
                name='LZ4_decompress_safe'
                compare(name,lambda lib:write(lib,name,data,n,I,[P,P,I,I],lambda f,b:f(block,b,size,n)))
            else:
                for name,wbits in zip(apis,[15,-15]):
                    for level in [0,1,9]:
                        obj=zlib.compressobj(level,wbits=wbits)
                        stream=obj.compress(data)+obj.flush()
                        compare(name,lambda lib:write(lib,name,data,n,I,[P,I,P,I],lambda f,b:f(b,n,stream,len(stream))))
elif key=='utf8proc':
    for code in [-1,0x110000,0x7fffffff,*range(0,0x110000,239),*range(0xd7f0,0xd811)]:
        scalar('utf8proc_codepoint_valid',B,[I],code)
        name='utf8proc_encode_char'
        compare(name,lambda lib:write(lib,name,None,4,c.c_ssize_t,[I,P],lambda f,b:f(code,b)))
    for data in [bytes([n,128,128,128]) for n in range(256)]+[rng.randbytes(4) for _ in range(1000)]:
        for size in [-1,0,1,2,3,4]:
            name='utf8proc_iterate'
            compare(name,lambda lib:write(lib,name,None,4,c.c_ssize_t,[P,c.c_ssize_t,P],lambda f,b:f(data,size,b)))
elif key=='alaw':
    for name in apis:
        for data in [bytes(range(256)),rng.randbytes(4096),b'']:
            width=2 if name.endswith('s16') else 4
            compare(name,lambda lib:write(lib,name,data,len(data)*width,None,[P,P,S],lambda f,b:f(b,data,len(data))))
elif key=='flac':
    for rate in [*range(0,1100000,19),65535,65536,655359,655360,1048575,1048576,0xffffffff]:
        for name in apis[:2]: scalar(name,I,[U],rate)
    for n in [0,4608,4609,16384,16385,0xffffffff]:
        for rate in [0,48000,48001,0xffffffff]: scalar(apis[2],I,[U,U],n,rate)
elif key=='png':
    for w in [0,0x7fffffff,0x80000000,0xffffffff,*[rng.getrandbits(32) for _ in range(5000)]]:
        data=w.to_bytes(4,'big')
        for name in apis[:3]:
            scalar(name,{'png_get_uint_16':c.c_uint16,'png_get_uint_32':U,'png_get_int_32':I}[name],[P],data)
        for name in apis[3:]:
            compare(name,lambda lib:write(lib,name,data,4,None,[P,I if name=='png_save_int_32' else U],lambda f,b:f(b,w)))
elif key=='zstd':
    for i in range(256):
        for data in [bytes.fromhex('28b52ffd')+bytes([i])+rng.randbytes(20),
                     bytes.fromhex('502a4d18')+rng.randbytes(12),
                     bytes.fromhex('37a430ec')+rng.randbytes(12),rng.randbytes(24)]:
            for n in range(len(data)+1):
                for name in apis: scalar(name,Q if name==apis[2] else U,[P,S],data,n)
assert all(counts.values()), counts
print(json.dumps(counts))
