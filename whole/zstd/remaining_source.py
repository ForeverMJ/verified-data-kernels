"""Emit pinned implementation code and its configured C declarations by translation unit."""
from pathlib import Path
import json
import re
import shlex
import subprocess
import sys

src=Path(sys.argv[1]).resolve()
base=src/"lib"
slice_root=src.parent/"encoder-slices"
slice_groups=json.loads(Path(__file__).with_name("encoder-slices.json").read_text())
if sys.argv[2] in slice_groups:
    tag=sys.argv[2]
    assert json.loads((slice_root/"groups.json").read_text())==slice_groups
    print("Only implement the named encoder slice. All unowned function bodies are supplied by other archives. Preserve C ABI for private functions exposed across slices.")
    undefined=subprocess.check_output(["nm","-u",slice_root/tag/"control.o"],text=True)
    print("Companion imports:"," ".join(line.split()[-1] for line in undefined.splitlines() if line.split()))
    print((slice_root/tag/"excerpt").read_text())
    if (slice_root/"layout.txt").exists():
        print((slice_root/"layout.txt").read_text())
    if tag=="encode14":
        sibling=Path(__file__).resolve().parents[1]/"results/modules/zstd-encode15"
        if (sibling/"boulder.json").is_file():
            import hashlib
            source=(sibling/"lib.rs").read_bytes()
            assert hashlib.sha256(source).hexdigest()==json.loads((sibling/"boulder.json").read_text())["sourceSha256"]
            declarations=source.decode().split('extern "C" {',1)[0]
            print("Rust types from the accepted adjacent streaming module. Adapt declarations as needed; the pinned C excerpt defines the behavior.")
            print(declarations)
    sys.exit(0)
group=json.loads(Path(__file__).with_name("remaining.json").read_text())[sys.argv[2]]
config=(src.parent/"build/lib/CMakeFiles/libzstd_shared.dir/flags.make").read_text()
seen=set()
for name in group["units"]:
    obj=next((src.parent/"build/lib/CMakeFiles/libzstd_shared.dir").rglob(Path(name).name+".o"))
    undefined=subprocess.check_output(["nm","-u",obj],text=True)
    print("/* Exact external references for this unit; the companion archives and system libraries provide these:", " ".join(line.split()[-1] for line in undefined.splitlines() if line.split()), "*/")
    lang="ASM" if name.endswith(".S") else "C"
    flags=[]
    for key in ("DEFINES","FLAGS"):
        flags.extend(shlex.split(re.search("^"+lang+"_"+key+r" = (.*)$",config,re.M)[1]))
    print("/*",name,"configuration",flags[:5],"*/")
    raw=subprocess.check_output(["cc","-E",*flags,base/name],text=True)
    parts={}
    current=None
    for line in raw.splitlines():
        mark=re.match(r'^# \d+ "([^"]+)"',line)
        if mark:
            current=Path(mark[1]).resolve()
        elif current and current.is_relative_to(base) and line.strip():
            parts.setdefault(current,[]).append(line.strip())
    for path,lines in parts.items():
        body="\n".join(lines)
        if body not in seen:
            print("/*",path.relative_to(base),"*/\n"+body)
            seen.add(body)
