"""Collect the configured bit reader and writer, including their private inline helpers."""
from pathlib import Path
import re
import subprocess
import sys

src = Path(sys.argv[1]).resolve()
for name in ("bitreader", "bitwriter"):
    unit = "src/libFLAC/" + name + ".c"
    print("\n/* " + unit + " */")
    output = subprocess.check_output(["gcc", "-E", "-O3", "-DNDEBUG", "-DHAVE_CONFIG_H",
                                      "-I"+str(src.parent/"build"), "-Iinclude", "-Isrc/libFLAC/include", unit],
                                     cwd=src, text=True)
    keep = False
    for line in output.splitlines():
        marker = re.match(r'^# \d+ "([^"]+)"', line)
        if marker:
            filename = marker[1]
            keep = (filename == unit or filename.startswith("src/libFLAC/include/private/") or
                    filename in ("include/FLAC/ordinals.h", "include/share/alloc.h"))
        elif keep and line.strip():
            print(line.strip())
