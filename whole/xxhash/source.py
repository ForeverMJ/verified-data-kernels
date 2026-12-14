"""Keep upstream scalar algorithm and ABI lines from GCC's preprocessed C file."""
import re
import subprocess
import sys
from pathlib import Path
src=Path(sys.argv[1])
text=subprocess.check_output(["gcc","-E","-DXXH_VECTOR=0","xxhash.c"],cwd=src,text=True)
keep=False
for line in text.splitlines():
    marker=re.match(r'^# \d+ "([^"]+)"',line)
    if marker:
        keep=Path(marker[1]).name in ("xxhash.h","xxhash.c")
    elif keep and line.strip():
        print(line.rstrip())
