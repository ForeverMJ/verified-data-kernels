"""Compare the actual whisper.cpp WAV preprocessing output before model inference."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import tempfile
import wave

PIN="0b9af32a8b3fa7e2ae5f15a9a08f5b10394993f5"
HERE=Path(__file__).resolve().parent

def qualify(whisper,base,provider):
    if subprocess.check_output(["git","-C",whisper,"rev-parse","HEAD"],text=True).strip()!=PIN:
        raise ValueError("wrong whisper revision")
    def original(path):
        return subprocess.check_output(["git","-C",whisper,"show",PIN+":"+path])
    with tempfile.TemporaryDirectory() as tmp:
        work=Path(tmp)
        libraries={"bundled":[],"pinned":[base/"original.so"],"replacement":[provider]}
        for mode,libs in libraries.items():
            tree=work/mode;tree.mkdir()
            code=original("examples/common.cpp")
            if mode!="bundled":
                marker=b"#define DR_WAV_IMPLEMENTATION\n"
                assert code.count(marker)==1
                code=code.replace(marker,b"")
            (tree/"common.cpp").write_bytes(code)
            (tree/"common.h").write_bytes(original("examples/common.h"))
            header=original("examples/dr_wav.h") if mode=="bundled" else (base/"original/dr_wav.h").read_bytes()
            (tree/"dr_wav.h").write_bytes(header)
            subprocess.run(["g++","-std=c++17","-O2","-I"+str(tree),tree/"common.cpp",HERE/"whisper_client.cpp",*libs,"-ldl","-o",tree/"client"],check=True)
            if libs:
                symbols=subprocess.check_output(["nm","-u",tree/"client"],text=True)
                assert all(symbol in symbols.split() for symbol in ["drwav_init_file","drwav_init_memory","drwav_read_pcm_frames_s16","drwav_uninit"])
        (work/"jfk.wav").write_bytes(original("samples/jfk.wav"))
        stereo=work/"stereo.wav"
        with wave.open(str(stereo),"wb") as wav:
            wav.setparams((2,2,16000,0,"NONE","not compressed"))
            wav.writeframes(b"".join(struct.pack("<hh",i%32768,-i%32768) for i in range(4097)))
        cases=[]
        for filename,layout in [("jfk.wav","mono"),("stereo.wav","stereo")]:
            for stdin in (False,True):
                arg="-" if stdin else str(work/filename)
                data=(work/filename).read_bytes() if stdin else b""
                outputs=[subprocess.run([work/mode/"client",arg,layout,*libs],input=data,capture_output=True,check=True).stdout for mode,libs in libraries.items()]
                if not outputs[0] or not outputs[0]==outputs[1]==outputs[2]:raise ValueError((filename,stdin))
                cases.append(dict(file=filename,mode="stdin" if stdin else "file",floatValues=len(outputs[0])//4,sha256=hashlib.sha256(outputs[0]).hexdigest()))
        return dict(downstream="whisper.cpp",revision=PIN,entry="examples/common.cpp read_wav",cases=cases,
                    providerSha256={mode:hashlib.sha256(lib.read_bytes()).hexdigest()
                                    for mode,libs in libraries.items() for lib in libs})

if __name__=="__main__":
    p=argparse.ArgumentParser()
    for name in ["whisper","baseline","provider","report"]:p.add_argument(name,type=Path)
    a=p.parse_args()
    a.report.write_text(json.dumps(qualify(a.whisper.resolve(),a.baseline.resolve(),a.provider.resolve()),indent=2)+"\n")
