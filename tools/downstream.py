"""Compare ten downstream operations on pinned real fixtures and a valid DEFLATE stream."""
import argparse
import hashlib
import json
import struct
import subprocess
import tempfile
import wave
import zlib
from pathlib import Path

root=Path(__file__).resolve().parents[1]
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('cache',type=Path)
parser.add_argument('binary',type=Path)
args=parser.parse_args()
cache=args.cache.resolve()
binary=args.binary.resolve()
rows=json.loads((root/'trial/targets.json').read_text())
def source(key, path):
    r=next(r for r in rows if r['key']==key)
    repo=cache/r['repo'].split('/')[-1]
    return subprocess.check_output(['git','-C',repo,'show',r['pin']+':'+path])
def invoke(cmd,*argv,data=None):
    return subprocess.check_output([cmd,*map(str,argv)],input=data)
def output(op,*args,data=None):
    return invoke(binary,op,*args,data=data)
checks={}
def equal(key,actual,expected):
    if actual!=expected: raise ValueError('downstream mismatch: '+key)
    checks[key]=dict(bytes=len(actual),sha256=hashlib.sha256(actual).hexdigest())

def xxh32_state(data):
    # Feed a full standard little-endian XXH32 message; the Rust CLI supplies its final mixing step.
    mask=(1<<32)-1
    p1,p2,p3,p4,p5=2654435761,2246822519,3266489917,668265263,374761393
    def rol(x,n):
        x &= mask
        return ((x<<n)|(x>>(32-n)))&mask
    at=0
    if len(data)>=16:
        v=[(p1+p2)&mask,p2,0,(-p1)&mask]
        while at+16<=len(data):
            for j,val in enumerate(struct.unpack_from('<4I',data,at)):
                v[j]=(rol(v[j]+val*p2,13)*p1)&mask
            at+=16
        acc=sum(rol(x,n) for x,n in zip(v,[1,7,12,18]))
    else: acc=p5
    acc+=len(data)
    while at+4<=len(data):
        acc=rol(acc+int.from_bytes(data[at:at+4],'little')*p3,17)*p4
        at+=4
    for b in data[at:]:acc=rol(acc+b*p5,11)*p1
    return acc&mask

with tempfile.TemporaryDirectory() as tmp:
    work=Path(tmp)
    # Use header files and C objects taken directly from each pinned Git tree.
    for key,files in {'stb':['stb_image.h'],'png':['png.h','pngconf.h','pnglibconf.h.prebuilt'],
                      'lz4':['lib/lz4.h','lib/lz4.c'],'xxhash':['xxhash.h']}.items():
        for f in files:
            local=Path(f).name.removesuffix('.prebuilt')
            (work/local).write_bytes(source(key,f))
    oracle=work/'oracle'
    subprocess.run(['gcc','-O2','-I'+str(work),root/'tools/media_oracle.c',work/'lz4.c','-lm','-o',oracle],check=True)
    png=work/'image.png'
    png.write_bytes(source('stb','tests/pngsuite/primary/basn6a08.png'))
    rgb=invoke(oracle,'rgb',png)
    rgba=invoke(oracle,'rgba',png)
    equal('stb',output('rgb-luma',data=rgb),invoke(oracle,'gray',png))
    equal('png',output('rgba-on-white',data=rgba),invoke(oracle,'flat',png))
    bound=output('lz4-bound',png.stat().st_size).strip().decode()
    invoke(oracle,'lz4',png,bound)
    checks['lz4']=dict(source_bytes=png.stat().st_size,bound=int(bound),upstream_roundtrip=True)
    equal('xxhash',output('xxh32-final',xxh32_state(png.read_bytes())),invoke(oracle,'xxhash',png))
    halves=b''.join(struct.pack('<e',x/255) for x in rgb)
    expected=b''.join(struct.pack('<f',x) for x, in struct.iter_unpack('<e',halves))
    equal('fp16',output('fp16-fp32',data=halves),expected)

    # Encode a fixed-Huffman final DEFLATE block, then decompress it independently.
    msg='Prøve'.encode()
    packed,nbits=3,3
    for sym in [*msg,256]:
        code,bits=(48+sym,8) if sym<=143 else ((400+sym-144,9) if sym<=255 else (0,7))
        packed|=int(output('deflate-code',code,bits))<<nbits
        nbits+=bits
    equal('deflate',zlib.decompress(packed.to_bytes((nbits+7)//8,'little'),-15),msg)
    name='שלום.flac'
    equal('utf8proc',b''.join(output('encode-codepoint',ord(c)) for c in name),name.encode())

    data=source('flac','test/flac-to-flac-metadata-test-files/input-VA.flac')
    if data[:4]!=b'fLaC': raise ValueError('fixture magic')
    at=4
    while True:
        last=data[at]&128
        at+=4+int.from_bytes(data[at+1:at+4],'big')
        if last:break
    # This pinned frame uses a one-byte frame number, no optional length/rate fields.
    if data[at:at+5]!=bytes.fromhex('fff8591800'):raise ValueError('fixture header')
    equal('flac',bytes.fromhex(output('flac-crc8',data=data[at:at+5]).decode()),data[at+5:at+6])
    # Real PCM from the upstream test corpus, transcoded to A-law by Python 3.12's independent codec.
    import audioop
    wav=work/'sample.wav'
    wav.write_bytes(source('flac','test/foreign-metadata-test-files/24bit-WaveFmtPCM.wav'))
    with wave.open(str(wav)) as audio:
        samples=audio.readframes(audio.getnframes())
        law=audioop.lin2alaw(samples,audio.getsampwidth())
    equal('alaw',output('alaw-pcm16',data=law),audioop.alaw2lin(law,2))
    frame=source('zstd','tests/golden-decompression/empty-block.zst')
    equal('zstd',output('zstd-prefix',data=frame)+output('zstd-prefix',data=bytes.fromhex('502a4d1800000000')+frame),b'false\ntrue\n')
print(json.dumps(checks,indent=2))
