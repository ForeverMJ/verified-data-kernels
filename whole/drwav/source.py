"""Extract the pinned Linux host dr_wav source without platform branches or comments."""
from pathlib import Path
import re
import subprocess
import sys
directory=Path(sys.argv[1])
c=subprocess.check_output(["gcc","-std=gnu11","-E","-DDR_WAV_IMPLEMENTATION","-x","c","dr_wav.h"],cwd=directory,text=True)
inside=False
for line in c.splitlines():
    loc=re.match(r'^# \d+ "([^"]+)"',line)
    if loc:inside=Path(loc[1]).name=="dr_wav.h"
    elif inside and line.strip():print(line.strip())
