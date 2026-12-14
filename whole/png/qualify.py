"""Bind a standalone Rust build, complete queue integration and symbolic proofs to one ELF."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

here=Path(__file__).resolve().parent
cli=argparse.ArgumentParser()
for name in ("baseline","rustc","replay","report"):
    cli.add_argument(name,type=Path)
args=cli.parse_args()
def read(path):
    return json.loads(path.read_text())
def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

inventory=read(here.parent/"inventory/png.json")
ref=args.baseline/"original.so"
assert digest(ref)==inventory["sha256"]
integration=read(args.replay/"integration.json")
downstream=read(args.replay/"freetype.json")
suite=read(args.replay/"upstream.json")
passed=read(args.replay/"passed.json")
assert integration["retainedCObjects"]==[] and passed["allConfiguredObjectsReplaced"]
assert integration["publicFunctions"]==271 and integration["colorChecks"]==2
assert integration["rustSources"]==passed["rustSources"] and len(passed["rustSources"])==10
assert not suite["failures"] and sorted(suite["passed"]["candidate"])==sorted(suite["passed"]["reference"])
assert len(suite["passed"]["candidate"])==38 and downstream["glyphCount"]>0
with tempfile.TemporaryDirectory() as tmp:
    root=Path(tmp)
    lib=root/"libpng18.so.18"
    subprocess.run([sys.executable,here/"build.py",args.rustc,lib],check=True)
    for evidence in (integration,downstream,suite,passed):
        assert evidence["binarySha256"]==digest(lib)
    for evidence in (integration,downstream,suite):
        assert evidence["referenceSha256"]==digest(ref)
    proofs={}
    for group,count,checker in (("get",28,here/"prove_get.py"),("set",5,here/"prove_set.py"),
                                ("bytes",6,here.parent/"prove_png.py")):
        dest=root/(group+".json")
        subprocess.run([sys.executable,checker,ref,lib,dest],check=True)
        proof=read(dest)
        assert proof["candidateSha256"]==digest(lib) and len(proof["functions"])==count
        proofs[group]=proof
    args.report.write_text(json.dumps(dict(pin=inventory["pin"],generatedModules=integration["rustSources"],
                   binarySha256=digest(lib),originalSha256=digest(ref),nativeReplacementAccepted=True,
                   wholeLibraryAccepted=False,integration=integration,upstream=suite,downstream=downstream,
                   proofs=proofs),indent=2)+"\n")
