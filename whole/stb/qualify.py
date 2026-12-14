"""Rebuild the receipt-backed Rust library and qualify that binary against the pinned providers."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

base, rustc, llama, out = (Path(arg).resolve() for arg in sys.argv[1:])
here = Path(__file__).resolve().parent
release = here.parent / "results/libraries/stb"
source = release/"src/lib.rs"
def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()
def symbols(lib):
    text = subprocess.check_output(["nm", "-D", "--defined-only", "--format=posix", lib], text=True)
    return {r[0]:r[1] for r in map(str.split,text.splitlines())}
def write(name, value):
    path=out/name
    temp=path.with_suffix(".tmp")
    temp.write_text(json.dumps(value,indent=2)+"\n")
    temp.replace(path)

out.mkdir(parents=True,exist_ok=True)
receipt=json.loads((release/"evidence/boulder.json").read_text())
baseline=json.loads((base/"baseline.json").read_text())
ref=base/"original.so"
assert digest(ref)==baseline["sha256"] and receipt["sourceSha256"]==digest(source) and receipt["gate"]=="merged"
assert (release/"include/stb_image.h").read_bytes()==(base/"original/stb_image.h").read_bytes()
with tempfile.TemporaryDirectory() as tmp:
    so=Path(tmp)/"libstb.so"
    subprocess.run([rustc,"--edition=2021","-O","--crate-type=cdylib",source,"-o",so],check=True)
    assert symbols(ref)==symbols(so)=={n:"T" for n in baseline["exported_functions"]}
    reports = {}
    for script, file, args in (("upstream.py","upstream.json",[base/"original",ref,so]),
                               ("extra_formats.py","gif-psd.json",[base/"original",ref,so]),
                               ("downstream.py","llava.json",[llama,base,so])):
        reports[file]=json.loads(subprocess.check_output([sys.executable,here/script,*args]))
    proof=Path(tmp)/"hdr-proof.json"
    subprocess.run([sys.executable,here/"prove_hdr.py",ref,so,proof],check=True)
    reports["hdr-proof.json"]=json.loads(proof.read_text())
    assert reports["upstream.json"]["providerSha256"]==reports["llava.json"]["candidateSha256"]==reports["hdr-proof.json"]["candidateSha256"]==digest(so)
    assert reports["upstream.json"]["upstreamFixtures"]==106 and len(reports["hdr-proof.json"]["lengths"])==13
    gate=json.loads(subprocess.check_output(["bash",here/"check.sh","stb",source,ref],
                    env=dict(os.environ,RUST_TOOLCHAIN=str(rustc.parents[1]))))
    assert gate==receipt["counts"]=={"linkedFunctions":47,"decodedBytes":743596}
    record=dict(pin=baseline["pin"],generatedSourceSha256=digest(source),binarySha256=digest(so),
                nativeReplacementAccepted=True,wholeLibraryAccepted=False,linkedFunctions=len(symbols(so)),
                initialGate=gate,referenceSha256=digest(ref),checks=sorted(reports))
    for name, data in reports.items(): write(name,data)
    write("qualification.json",record)
