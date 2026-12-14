"""Extract the public and private ABI declarations and active stream decoder implementation."""
from pathlib import Path
import re
import subprocess
import sys

src=Path(sys.argv[1])
codec = "encoder" if sys.argv[2:] == ["encoder"] else "decoder"
unit = f"src/libFLAC/stream_{codec}.c"
flags = ["-DHAVE_CONFIG_H", "-I"+str(src.resolve().parent/"build")]
out=subprocess.check_output(["gcc","-E","-O3","-DNDEBUG","-DFLAC__NO_DLL",'-DPACKAGE_VERSION="1.5.0"',
                             *flags,"-Iinclude","-Isrc/libFLAC/include",unit],cwd=src,text=True)
keep=False
for line in out.splitlines():
    marker=re.match(r'^# \d+ "([^"]+)"',line)
    if marker:
        keep=marker[1].startswith(("src/libFLAC/include/private/","src/libFLAC/include/protected/")) or marker[1] in ("include/FLAC/format.h","include/FLAC/ordinals.h",
                           "src/libFLAC/include/private/format.h","include/FLAC/metadata.h",
                           "include/FLAC/stream_decoder.h","include/FLAC/stream_encoder.h","include/share/alloc.h","include/FLAC/callback.h",unit)
    elif keep and line.strip():
        print(line.strip())
