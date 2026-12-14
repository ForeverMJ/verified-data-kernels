"""Extract the public and private ABI declarations and active metadata_object.c implementation."""
from pathlib import Path
import re
import subprocess
import sys

src=Path(sys.argv[1])
out=subprocess.check_output(["gcc","-E","-O2","-DFLAC__NO_DLL",'-DPACKAGE_VERSION="1.5.0"',
                             "-Iinclude","-Isrc/libFLAC/include","src/libFLAC/metadata_object.c"],cwd=src,text=True)
keep=False
for line in out.splitlines():
    marker=re.match(r'^# \d+ "([^"]+)"',line)
    if marker:
        keep=marker[1] in ("include/FLAC/format.h","include/FLAC/ordinals.h",
                           "src/libFLAC/include/private/format.h","include/FLAC/metadata.h",
                           "include/FLAC/stream_decoder.h","include/share/alloc.h","src/libFLAC/metadata_object.c")
    elif keep and line.strip():
        print(line.strip())
