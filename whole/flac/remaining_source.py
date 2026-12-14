"""Extract code and private declarations using the pinned FLAC compiler configuration."""
import json
from pathlib import Path
import re
import shlex
import subprocess
import sys

src=Path(sys.argv[1]).resolve()
group=json.loads(Path(__file__).with_name("remaining.json").read_text())[sys.argv[2]]
flags=(src.parent/"build/src/libFLAC/CMakeFiles/FLAC.dir/flags.make").read_text()
args=[]
for key in ("C_DEFINES","C_FLAGS"):
    args.extend(shlex.split(re.search("^"+key+r" = (.*)$",flags,re.M)[1]))
seen=set()
for name in group["units"]:
    unit="src/libFLAC/"+name+".c"
    out=subprocess.check_output(["cc","-E",*args,"-Iinclude","-Isrc/libFLAC/include","-I"+str(src.parent/"build"),unit],cwd=src,text=True)
    parts={}
    origin=None
    for line in out.splitlines():
        marker=re.match(r'^# \d+ "([^"]+)"',line)
        if marker:
            origin=marker[1]
        elif line.strip() and (origin==unit or (origin and origin.startswith(("include/","src/libFLAC/include/")))):
            parts.setdefault(origin,[]).append(line.strip())
    for file,lines in parts.items():
        body="\n".join(lines)
        if body not in seen:
            print("/*",file,"*/\n"+body)
            seen.add(body)
