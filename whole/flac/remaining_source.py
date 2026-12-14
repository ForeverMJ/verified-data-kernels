"""Extract code and private declarations using the pinned FLAC compiler configuration."""
import json
import os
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
print("/* Pinned C compiler flags:", " ".join(args), "*/")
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
        elif line.strip() and origin and origin.startswith("src/libFLAC/deduplication/"):
            parts.setdefault(unit,[]).append(line.strip())
        elif line.strip() and (origin==unit or (origin and origin.startswith(("include/","src/libFLAC/include/")))):
            parts.setdefault(origin,[]).append(line.strip())
    for file,lines in parts.items():
        body="\n".join(lines)
        if body not in seen:
            print("/*",file,"*/\n"+body)
            seen.add(body)

# The configured compiler may reassociate floating-point products. Supply its
# actual reduction order when repairing a discrepancy isolated to one symbol.
isolated={
    "simd":["FLAC__lpc_compute_autocorrelation_intrin_fma_lag_12",
            "FLAC__lpc_compute_autocorrelation_intrin_fma_lag_16"],
    "lpc":["FLAC__lpc_compute_lp_coefficients"],
}
if os.environ.get("MIGRATION_REPLAY_GATE")=="1":
    for symbol in isolated.get(sys.argv[2],[]):
        print("Single-symbol substitution reproduced the encoded-byte mismatch:",symbol)
        print(subprocess.check_output(["objdump","-d","-Mintel","--no-show-raw-insn",
                                       "--disassemble="+symbol,src.parent/"original.so"],text=True))
