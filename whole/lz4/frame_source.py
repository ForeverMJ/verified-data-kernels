"""Extract the pinned LZ4 frame and FILE implementation with host ABI declarations."""
from pathlib import Path
import re
import subprocess
import sys

for unit in ("lz4frame", "lz4file"):
    source = subprocess.check_output(["gcc", "-E", "-O2", f"lib/{unit}.c"], cwd=sys.argv[1], text=True)
    keep = False
    for line in source.splitlines():
        marker = re.match(r'^# \d+ "([^"]+)"', line)
        if marker:
            keep = marker[1].startswith("lib/")
        elif keep and line.strip():
            print(line.strip())
