"""Extract the portable host block implementation from the fixed LZ4 checkout."""
from pathlib import Path
import re
import subprocess
import sys
src=Path(sys.argv[1])
text=subprocess.check_output(["gcc","-E","-O2","lib/lz4hc.c"],cwd=src,text=True)
keep=False
for line in text.splitlines():
    marker=re.match(r'^# \d+ "([^"]+)"',line)
    if marker:
        keep=Path(marker[1]).name in ("lz4.c","lz4.h","lz4hc.c","lz4hc.h")
    elif keep and line.strip():
        print(line.strip())
