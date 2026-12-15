"""Qualify the same ELF over versioned symbols, streamed outputs, upstream example and libpng."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from downstream import compare, digest
from link import exports

HERE=Path(__file__).resolve().parent


def qualify(base,png,candidate):
    reference=base/"original.so"
    assert digest(reference)==json.loads((base/"baseline.json").read_text())["sha256"]
    if exports(reference)!=exports(candidate):
        raise ValueError("zlib versioned exports differ")
    with tempfile.TemporaryDirectory() as tmp:
        root=Path(tmp)
        fixtures=root/"streams"
        fixtures.mkdir()
        subprocess.run([sys.executable,HERE/"streams.py",fixtures],check=True)
        cases=[("encode",HERE/"encode.c",[]),("stream",HERE/"stream.c",sorted(fixtures.glob("*.def"))),
               ("wrappers",HERE/"wrappers.c",[]),("gzip",HERE/"gzip.c",[]),
               ("allocation",HERE/"allocation.c",[]), ("state-queries",HERE/"state_queries.c",[]),
               ("crc-combine",HERE/"crc_combine_client.c",[]), ("crc-short",HERE/"crc_short_client.c",[]),
               ("callbacks",HERE/"callbacks.c",sorted(fixtures.glob("-15_*.def"))),
               ("upstream-example",base/"original/test/example.c",[])]
        envs={}
        for label,provider in (("reference",reference),("candidate",candidate)):
            work=root/label
            work.mkdir()
            (work/"libz.so.1").symlink_to(provider)
            envs[label]=dict(os.environ,LD_LIBRARY_PATH=str(work))
        results={}
        for name,driver,args in cases:
            exe=root/name
            subprocess.run(["gcc","-O2","-I"+str(base/"original"),driver,reference,"-o",exe],check=True)
            outcomes=[]
            for label,env in envs.items():
                work=root/label
                loaded=subprocess.check_output(["ldd",exe],env=env,text=True)
                assert str(work/"libz.so.1") in loaded
                out=subprocess.check_output([exe,*args],env=env,cwd=work,timeout=90)
                outcomes.append((len(out),hashlib.sha256(out).hexdigest()))
            if outcomes[0]!=outcomes[1]:
                raise ValueError((name,outcomes))
            results[name]=dict(bytes=outcomes[0][0],sha256=outcomes[0][1])
        python_results=[json.loads(subprocess.check_output(
            [sys.executable,HERE/"python_client.py",root/label/"libz.so.1"],env=env))
            for label,env in envs.items()]
        assert python_results[0]==python_results[1]
        crc=json.loads(subprocess.check_output([sys.executable,HERE/"crc.py",reference,candidate],timeout=90))
        return dict(pin=json.loads((base/"baseline.json").read_text())["pin"],originalSha256=digest(reference),
                    candidateSha256=digest(candidate),exports={"functions":95,"data":2},tests=results,crc=crc,cpython=python_results[0],
                    downstream=compare(png,base,candidate))


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    for name in ("base","png","candidate"):
        p.add_argument(name,type=lambda x:Path(x).resolve(strict=True))
    a=p.parse_args()
    print(json.dumps(qualify(a.base,a.png,a.candidate),indent=2))
