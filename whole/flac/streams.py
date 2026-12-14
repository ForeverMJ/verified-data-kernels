"""Compare pinned flac CLI frames and decoded multi-channel PCM over all nine presets."""
from pathlib import Path
import hashlib
import json
import os
import subprocess
import sys
import tempfile

cli,ref,port,report=[Path(x).resolve(strict=i<3) for i,x in enumerate(sys.argv[1:])]
def encode_pcm(width,channels,n):
    unit=width//8
    out=bytearray()
    rng=0x19495
    for i in range(n):
        for ch in range(channels):
            rng=(1664525*rng+1013904223)&0xffffffff
            phase=(i//1024)%4
            val=(0 if phase==0 else (i%251)*13 if phase==1 else
                 (i*i+ch*37) if phase==2 else (rng>>4))
            out.extend((val & ((1<<width)-1)).to_bytes(unit,"little"))
    return bytes(out)
expected={}
differences={}
with tempfile.TemporaryDirectory() as tmp:
    root=Path(tmp)
    for side,provider in (("reference",ref),("candidate",port)):
        work=root/side
        work.mkdir()
        (work/"libFLAC.so.14").symlink_to(provider)
        env=dict(os.environ,LD_LIBRARY_PATH=str(work))
        deps=subprocess.check_output(["ldd",cli],env=env,text=True)
        assert any(r[0]=="libFLAC.so.14" and Path(r[2]).resolve()==provider for line in deps.splitlines() if len(r:=line.split())>2)
        for level in range(9):
            for width,channels,threads in ((8,1,1),(16,2,2),(24,6,3),(32,2,1)):
                case=f"preset{level}-{width}bit-{channels}ch-{threads}threads"
                pcm=encode_pcm(width,channels,9221)
                flags=["--force-raw-format","--endian=little","--sign=signed"]
                run=subprocess.run([cli,"--silent","--verify",f"-{level}","-j",str(threads),"-b","1024",
                                    *flags,f"--channels={channels}",f"--bps={width}","--sample-rate=48000","-c","-"],
                                   input=pcm,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env,timeout=30)
                if run.returncode: raise ValueError((side,case,run.returncode,run.stderr[-500:]))
                sha=hashlib.sha256(run.stdout).hexdigest()
                restored=subprocess.run([cli,"-sdc",*flags,"-"],input=run.stdout,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env,timeout=30)
                if restored.returncode or restored.stdout!=pcm: raise ValueError((side,case,"decoded PCM",restored.stderr[-500:]))
                if side=="reference":
                    expected[case]=run.stdout
                elif expected[case]!=run.stdout:
                    original=expected[case]
                    offset=next((i for i,(a,b) in enumerate(zip(original,run.stdout)) if a!=b),min(len(original),len(run.stdout)))
                    differences[case]=dict(referenceBytes=len(original),candidateBytes=len(run.stdout),
                                           firstDifference=offset,candidateSha256=sha)
report.write_text(json.dumps(dict(cliSha256=hashlib.sha256(cli.read_bytes()).hexdigest(),referenceSha256=hashlib.sha256(ref.read_bytes()).hexdigest(),
                  candidateSha256=hashlib.sha256(port.read_bytes()).hexdigest(),framesPerChannel=9221,
                  cases={case:hashlib.sha256(data).hexdigest() for case,data in expected.items()},
                  disagreements=differences),indent=2)+"\n")
if differences:
    raise SystemExit("Encoded streams differ: "+json.dumps(differences))
