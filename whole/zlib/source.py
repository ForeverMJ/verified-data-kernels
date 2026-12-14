"""Extract the pinned zlib inflate implementation with host ABI declarations."""
from pathlib import Path
import re
import subprocess
import sys

for unit in ("inflate", "infback", "inftrees", "inffast"):
    source = subprocess.check_output(["gcc", "-E", "-O2", f"{unit}.c"], cwd=sys.argv[1], text=True)
    keep = False
    for line in source.splitlines():
        marker = re.match(r'^# \d+ "([^"]+)"', line)
        if marker:
            keep = Path(marker[1]).name in {"inflate.c","inflate.h","infback.c","inftrees.c","inftrees.h","inffast.c","inffast.h","inffixed.h","zutil.h","zlib.h","zconf.h"}
        elif keep and line.strip():
            print(line.strip())
