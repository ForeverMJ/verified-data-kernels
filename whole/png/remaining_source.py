"""Emit configured PNG implementation code, private declarations and host struct offsets."""
from pathlib import Path
import json
import re
import subprocess
import sys
import tempfile

src=Path(sys.argv[1]).resolve()
group=json.loads(Path(__file__).with_name("remaining.json").read_text())[sys.argv[2]]
cc=["cc","-O3","-DNDEBUG","-Dpng_shared_EXPORTS","-I"+str(src),"-I"+str(src.parent/"build")]
with tempfile.TemporaryDirectory() as temp:
    obj=Path(temp)/"layout.o"
    subprocess.run([*cc,"-g","-fno-eliminate-unused-debug-types","-include","pngpriv.h","-x","c","-c","/dev/null","-o",obj],check=True)
    dwarf=subprocess.check_output(["readelf","-wi",obj],text=True)
    record=member=None
    for line in dwarf.splitlines():
        decl=re.search(r'<(\d+)><[0-9a-f]+>: Abbrev Number: \d+(?: \(DW_TAG_(\w+)\))?',line)
        if decl:
            depth=int(decl[1])
            if depth<=1: record="" if decl[2]=="structure_type" else None
            member="" if depth==2 and decl[2]=="member" else None
        elif "DW_AT_name" in line:
            name=line.split(": ")[-1].strip()
            if record=="": record=name if name.startswith("png") or name in ("z_stream_s","__jmp_buf_tag") else None
            elif member=="": member=name
        elif record and member and "DW_AT_data_member_location" in line:
            print(f"{record}.{member} offset={line.split(':')[-1].strip()}")
        elif record and "DW_AT_byte_size" in line and member is None:
            print(f"{record} bytes={line.split(':')[-1].strip()}")
seen=set()
for name in group["units"]:
    unit=src/(name+".c")
    raw=subprocess.check_output([*cc,"-E",unit],text=True)
    blocks={}
    filename=None
    for line in raw.splitlines():
        mark=re.match(r'^# \d+ "([^"]+)"',line)
        if mark:
            filename=Path(mark[1])
        elif filename and filename.is_relative_to(src) and line.strip():
            blocks.setdefault(filename,[]).append(line.strip())
    for filename,lines in blocks.items():
        body="\n".join(lines)
        if body not in seen:
            print("/*",filename.relative_to(src),"*/\n"+body)
            seen.add(body)
