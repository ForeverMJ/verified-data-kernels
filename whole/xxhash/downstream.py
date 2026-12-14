"""Build pinned LZ4 clients with bundled vs external xxHash; check frame interoperability."""
import argparse
import hashlib
import json
from pathlib import Path
import random
import subprocess
import tempfile
from loaded_provider import verify_loaded

LZ4_PIN = "da5269951e8ca02cafc0b3ed4eea79a8292d9c03"
REQUIRED = {"XXH32","XXH32_reset","XXH32_update","XXH32_digest","XXH64"}

def run(source, provider, work):
    programs = source / "programs"
    lib = source / "lib"
    common = ["gcc","-O2","-I"+str(programs),"-I"+str(lib),
              *sorted(programs.glob("*.c")),lib/"lz4.c",lib/"lz4hc.c",lib/"lz4frame.c"]
    native, external = work/"bundled", work/"replacement"
    for implementation, output in [(lib/"xxhash.c",native),(provider,external)]:
        subprocess.run([*common,implementation,"-pthread","-o",output],check=True)
    verify_loaded(external, provider)
    undefined = subprocess.check_output(["nm","-u",external],text=True)
    imports = {row.split()[-1].split("@")[0] for row in undefined.splitlines()}
    if not REQUIRED <= imports: raise ValueError("missing external xxHash references")
    defined = subprocess.check_output(["nm","--defined-only",external],text=True)
    if any(row.split()[-1] in REQUIRED for row in defined.splitlines()):
        raise ValueError("a dependency function was linked into the replacement client")
    rng = random.Random(20261214)
    corpora = [b"",b"x",bytes(range(256))*256,rng.randbytes(180000),
               b"streaming frame data\n"*15000+rng.randbytes(8192)]
    results = []
    for body in corpora:
        def invoke(exe, options, data):
            return subprocess.run([exe,*options],input=data,stdout=subprocess.PIPE,
                                  stderr=subprocess.PIPE,check=True).stdout
        left,right=[invoke(exe,["-z","-c","-B4","-BX"],body) for exe in (native,external)]
        if left!=right: raise ValueError("compressed frame differs")
        for exe,frame in [(native,right),(external,left)]:
            if invoke(exe,["-d","-c"],frame)!=body: raise ValueError("cross-decoding differs")
        results.append(dict(bytes=len(body),frameBytes=len(left),frameSha256=hashlib.sha256(left).hexdigest()))
    return dict(downstream="lz4/lz4",pin=LZ4_PIN,externalSymbols=sorted(REQUIRED),
                replacementSha256=hashlib.sha256(provider.read_bytes()).hexdigest(),cases=results)

if __name__=="__main__":
    p=argparse.ArgumentParser()
    p.add_argument("baseline",type=Path);p.add_argument("provider",type=Path);p.add_argument("report",type=Path)
    a=p.parse_args()
    base=a.baseline.resolve()
    if json.loads((base/"baseline.json").read_text())["pin"]!=LZ4_PIN:raise ValueError("wrong source revision")
    with tempfile.TemporaryDirectory() as tmp:
        result=run(base/"original",a.provider.resolve(),Path(tmp))
    a.report.write_text(json.dumps(result,indent=2)+"\n")
