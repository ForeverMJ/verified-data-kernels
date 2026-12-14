"""Intermediate full-link gate; independent conformance data and downstream remain separate."""
import json
import subprocess
import sys
from pathlib import Path

manifest=json.loads(Path("/inventory.json").read_text())
nm=subprocess.check_output(["nm","-D","--defined-only","--format=posix","libutf8proc.so"],text=True)
symbols={l.split()[0]:l.split()[1] for l in nm.splitlines()}
missing=[s for s in manifest["declared_host_functions"] if symbols.get(s)!="T"]
assert not missing,missing
assert symbols.get("utf8proc_utf8class")=="R"
for suite in ["charwidth","misc","valid","iterate","case","custom","maxdecomposition"]:
    subprocess.run(["gcc","-std=gnu11","-D_XOPEN_SOURCE=700",'-DUNICODE_VERSION="18.0.0"',"-O2","-I/original",
                    f"/original/test/{suite}.c","/original/test/tests.c","-L/tmp","-lutf8proc","-Wl,-rpath,/tmp","-o",suite],check=True)
    subprocess.run(["./"+suite],check=True,stdout=sys.stderr)
print(json.dumps({"linkedFunctions":len(manifest["declared_host_functions"]),"linkedData":1,"upstreamExecutables":7}))
