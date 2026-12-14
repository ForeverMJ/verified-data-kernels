"""Emit pinned implementation code and its configured C declarations by translation unit."""
from pathlib import Path
import json
import re
import shlex
import subprocess
import sys

src=Path(sys.argv[1]).resolve()
base=src/"lib"
group=json.loads(Path(__file__).with_name("remaining.json").read_text())[sys.argv[2]]
config=(src.parent/"build/lib/CMakeFiles/libzstd_shared.dir/flags.make").read_text()
seen=set()
for name in group["units"]:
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
