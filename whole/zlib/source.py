"""Extract the pinned zlib inflate implementation with host ABI declarations."""
from pathlib import Path
import re
import subprocess
import sys

tracks = {
    "deflate": ("deflate", "trees"),
    "gzip": ("gzclose", "gzlib", "gzread", "gzwrite"),
    "inflate": ("inflate", "infback", "inftrees", "inffast"),
}
units = tracks[sys.argv[2] if len(sys.argv) > 2 else "inflate"]
files = {f"{unit}.c" for unit in units} | {f"{unit}.h" for unit in units}
files.update(("zutil.h", "zlib.h", "zconf.h", "inffixed.h", "gzguts.h"))
for unit in units:
    source = subprocess.check_output(["gcc", "-E", "-O2", f"{unit}.c"], cwd=sys.argv[1], text=True)
    keep = False
    for line in source.splitlines():
        marker = re.match(r'^# \d+ "([^"]+)"', line)
        if marker:
            keep = Path(marker[1]).name in files
        elif keep and line.strip():
            print(line.strip())
