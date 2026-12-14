"""Emit active getter source and the host offsets of every accessed struct field."""
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

src = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory() as work:
    root = Path(work)
    shutil.copyfile(src / "pnglibconf.h.prebuilt", root / "pnglibconf.h")
    gcc = ["gcc", "-O2", "-I" + work, "-I" + str(src)]
    lines = subprocess.check_output([*gcc, "-E", src / "pngget.c"], text=True)
    body = []
    active = False
    for line in lines.splitlines():
        marker = re.match(r'^# \d+ "([^"]+)"', line)
        if marker:
            active = Path(marker[1]).name == "pngget.c"
        elif active and line.strip():
            body.append(line)
    source = "\n".join(body)
    probe = ['#include "pngpriv.h"', '#include <stddef.h>', '#include <stdio.h>', 'int main(void) {']
    for var, tag in (("png_ptr", "png_struct"), ("info_ptr", "png_info")):
        for field in sorted(set(re.findall(r'\b' + var + r'->(\w+)', source))):
            probe.append(f'printf("{tag}.{field} offset=%zu bytes=%zu\\n", offsetof({tag},{field}), sizeof((({tag}*)0)->{field}));')
    subprocess.run([*gcc, "-x", "c", "-", "-o", root / "layout"], input="\n".join(probe + ["}"]), text=True, check=True)
    print(subprocess.check_output([root / "layout"], text=True))
    print(source)
