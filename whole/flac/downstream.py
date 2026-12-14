"""Check FLAC read, write, and seek through a pinned build of libsndfile."""
import ctypes as c
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

class SFInfo(c.Structure):
    _fields_=[("frames",c.c_int64),("samplerate",c.c_int),("channels",c.c_int),("format",c.c_int),
              ("sections",c.c_int),("seekable",c.c_int)]

def run_client(sndfile, provider):
    lib=c.CDLL(str(sndfile))
    paths={Path(l.split()[-1]).resolve() for l in Path("/proc/self/maps").read_text().splitlines() if len(l.split())>=6}
    assert provider in paths and sndfile in paths
    assert {p for p in paths if p.name.startswith("libFLAC.so")} <= {provider}
    def bind(name,result,args):
        fn=getattr(lib,name)
        fn.argtypes=args
        fn.restype=result
        return fn
    open_audio=bind("sf_open",c.c_void_p,[c.c_char_p,c.c_int,c.POINTER(SFInfo)])
    close=bind("sf_close",c.c_int,[c.c_void_p])
    read=bind("sf_readf_int",c.c_int64,[c.c_void_p,c.POINTER(c.c_int),c.c_int64])
    write=bind("sf_writef_int",c.c_int64,[c.c_void_p,c.POINTER(c.c_int),c.c_int64])
    seek=bind("sf_seek",c.c_int64,[c.c_void_p,c.c_int64,c.c_int])
    settag=bind("sf_set_string",c.c_int,[c.c_void_p,c.c_int,c.c_char_p])
    gettag=bind("sf_get_string",c.c_char_p,[c.c_void_p,c.c_int])
    rows={}
    frames=5031
    tag="声道 test".encode()
    for width,sub in ((8,1),(16,2),(24,3)):
        for channels in (1,2,6):
            pcm=(c.c_int*(frames*channels))(*[(((i*509+i*i)% (1<<width))-(1<<(width-1)))<<(32-width)
                                              for i in range(frames*channels)])
            path=Path(f"audio-{width}-{channels}.flac")
            info=SFInfo(0,48000,channels,0x170000|sub,0,0)
            file=open_audio(bytes(path),0x20,c.byref(info))
            assert file and settag(file,1,tag)==0
            assert write(file,pcm,frames)==frames and close(file)==0
            info=SFInfo()
            file=open_audio(bytes(path),0x10,c.byref(info))
            assert file and (info.frames,info.channels,info.samplerate,info.format)==(frames,channels,48000,0x170000|sub)
            assert gettag(file,1)==tag
            decoded=(c.c_int*len(pcm))()
            assert read(file,decoded,frames)==frames and bytes(decoded)==bytes(pcm)
            for start in (0,1023,frames-8,23):
                assert seek(file,start,0)==start and read(file,decoded,8)==8
                assert decoded[:8*channels]==pcm[start*channels:(start+8)*channels]
            assert close(file)==0
            rows[path.name]=hashlib.sha256(path.read_bytes()).hexdigest()
    return rows

if sys.argv[1]=="--client":
    print(json.dumps(run_client(*[Path(v).resolve() for v in sys.argv[2:]])))
else:
    repo,sndfile,ref,port,report=[Path(v).resolve() for v in sys.argv[1:]]
    pin="72f6af15e8f85157bd622ed45b979025828b7001"
    assert subprocess.check_output(["git","-C",repo,"rev-parse","HEAD"],text=True).strip()==pin
    assert "libFLAC.so.14" in subprocess.check_output(["readelf","-d",sndfile],text=True)
    with tempfile.TemporaryDirectory() as tmp:
        rows=[]
        for label,library in (("original",ref),("replacement",port)):
            work=Path(tmp)/label
            work.mkdir()
            (work/"libFLAC.so.14").symlink_to(library)
            env=dict(os.environ,LD_LIBRARY_PATH=str(work))
            rows.append(json.loads(subprocess.check_output([sys.executable,Path(__file__).resolve(),"--client",sndfile,library],
                                                         cwd=work,env=env)))
        assert rows[0]==rows[1] and len(rows[1])==9
    report.write_text(json.dumps(dict(downstream="libsndfile",pin=pin,cases=rows[1],
                      seeksPerFile=4,framesPerFile=5031,referenceSha256=hashlib.sha256(ref.read_bytes()).hexdigest(),
                      candidateSha256=hashlib.sha256(port.read_bytes()).hexdigest(),
                      libsndfileSha256=hashlib.sha256(sndfile.read_bytes()).hexdigest()),indent=2)+"\n")
