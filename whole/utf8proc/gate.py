"""Intermediate full-link gate; independent conformance data and downstream remain separate."""
import json
import subprocess
import sys
from pathlib import Path
from conformance import check_loader

inventory, source = map(Path, sys.argv[1:] or ["/inventory.json", "/original"])
work = Path.cwd()
manifest=json.loads(inventory.read_text())
nm=subprocess.check_output(["nm","-D","--defined-only","--format=posix","libutf8proc.so"],text=True)
symbols={l.split()[0]:l.split()[1] for l in nm.splitlines()}
missing=[s for s in manifest["declared_host_functions"] if symbols.get(s)!="T"]
assert not missing,missing
assert symbols.get("utf8proc_utf8class")=="R"
for suite in ["charwidth","misc","valid","iterate","case","custom","maxdecomposition"]:
    subprocess.run(["gcc","-std=gnu11","-D_XOPEN_SOURCE=700",'-DUNICODE_VERSION="18.0.0"',"-O2","-I"+str(source),
                    source/"test"/(suite+".c"),source/"test/tests.c","-L"+str(work),"-lutf8proc","-Wl,-rpath,"+str(work),"-o",suite],check=True)
    check_loader(work/suite,work/"libutf8proc.so")
    subprocess.run(["./"+suite],check=True,stdout=sys.stderr)
print(json.dumps({"linkedFunctions":len(manifest["declared_host_functions"]),"linkedData":1,"upstreamExecutables":7}))
