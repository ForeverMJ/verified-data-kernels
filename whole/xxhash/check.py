"""Require all exports, official sanity vectors and external xxhsum operation."""
import json
from pathlib import Path
from loaded_provider import verify_loaded
import subprocess
import sys

root=Path("/upstream")
expected=set(json.loads(Path("/contract.json").read_text())["exported_functions"])
nm=subprocess.check_output(["nm","-D","--defined-only","--format=posix","libxxhash.so"],text=True)
actual={line.split()[0] for line in nm.splitlines() if line.split()[1]=="T"}
if expected!=actual: raise ValueError(sorted(expected^actual))
# The program embeds a complete C implementation by default. Change linkage only.
test=(root/"tests/sanity_test.c").read_text()
macro="#define XXH_IMPLEMENTATION   /* access definitions */"
assert test.count(macro)==1
Path("test.c").write_text(test.replace(macro,""))
def run(args):
    subprocess.run(args,check=True,stdout=sys.stderr)
run(["gcc","-O2","-include","stdlib.h","-include","string.h","-I/upstream/tests","test.c","/tmp/libxxhash.so","-o","test"])
verify_loaded("./test",Path("/tmp/libxxhash.so"))
run(["./test"])
Path("sample").write_bytes(bytes(range(256))*257)
for provider,exe in [("/reference.so","refsum"),("/tmp/libxxhash.so","rustsum")]:
    run(["gcc","-O2","-I/upstream",*sorted((root/"cli").glob("*.c")),provider,"-o",exe])
    verify_loaded("./"+exe,Path(provider))
for algo in ["0","1","2","3"]:
    def digest(exe):
        return subprocess.check_output(["./"+exe,"-H"+algo,"sample"])
    assert digest("refsum")==digest("rustsum")
print(json.dumps({"linkedFunctions":len(expected),"officialSanity":1,"cliComparisons":4}))
