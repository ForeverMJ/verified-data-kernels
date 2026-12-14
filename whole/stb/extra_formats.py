"""Compare known GIF and PSD images plus all frames and delays from a tiny animated GIF."""
import ctypes as c
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

src, ref, port = (Path(arg).resolve() for arg in sys.argv[1:])
def animation(lib, gif, channels):
    handle = c.CDLL(str(lib))
    values = [c.c_int() for _ in range(4)]
    delays = c.POINTER(c.c_int)()
    decode = handle.stbi_load_gif_from_memory
    decode.argtypes = [c.c_char_p,c.c_int,c.POINTER(c.POINTER(c.c_int)), *([c.POINTER(c.c_int)]*4),c.c_int]
    decode.restype = c.c_void_p
    image = decode(gif,len(gif),c.byref(delays),*[c.byref(v) for v in values],channels)
    width,height,frames,comp = [v.value for v in values]
    assert image and delays and (width,height,frames,comp)==(1,1,2,4)
    try:
        return list(delays[:frames]), c.string_at(image,width*height*frames*(channels or comp)).hex()
    finally:
        handle.stbi_image_free.argtypes = [c.c_void_p]
        handle.stbi_image_free(image)
        handle.stbi_image_free(delays)

def frame(delay, index):
    return bytes.fromhex("21f90400")+struct.pack("<H",delay)+bytes.fromhex("00002c0000000001000100000202")+bytes([0x44+(index<<3),1,0])
with tempfile.TemporaryDirectory() as tmp:
    work=Path(tmp)
    gif=bytes.fromhex("47494638396101000100800000ff00000000ff")+frame(4,0)+frame(7,1)+b";"
    (work/"animated.gif").write_bytes(gif)
    psd=b"8BPS"+struct.pack(">H6xHIIHH",1,3,2,2,8,3)+bytes(12)+bytes(2)+bytes(range(12))
    (work/"planar.psd").write_bytes(psd)
    outputs = []
    for i, provider in enumerate((ref,port)):
        exe=work/f"decode-{i}"
        subprocess.run(["cc","-O2","-I"+str(src),Path(__file__).with_name("decode.c"),provider,"-lm","-o",exe],check=True)
        raw=subprocess.check_output([exe,work/"animated.gif",work/"planar.psd"])
        frames=[animation(provider,gif,channels) for channels in range(5)]
        assert all(row[0]==[40,70] for row in frames)
        outputs.append(dict(imageDigest=hashlib.sha256(raw).hexdigest(), decodedBytes=len(raw), animations=frames))
    assert outputs[0]==outputs[1],outputs
    print(json.dumps(outputs[1],indent=2))
