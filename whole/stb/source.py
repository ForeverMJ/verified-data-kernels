"""Preprocess the pinned host implementation and retain declarations and codec logic."""
from pathlib import Path
import re
import subprocess
import sys

text = subprocess.check_output(["gcc", "-E", "-O2", "-DSTB_IMAGE_IMPLEMENTATION", "-x", "c",
                                "-include", "stb_image.h", "/dev/null"], cwd=sys.argv[1], text=True)
keep = False
for line in text.splitlines():
    marker = re.match(r'^# \d+ "([^"]+)"', line)
    if marker:
        keep = Path(marker[1]).name == "stb_image.h"
    elif keep and line.strip():
        print(line.strip())
