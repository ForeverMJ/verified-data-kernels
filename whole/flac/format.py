"""Verify format module data, function coverage and upstream test_format outputs."""
import ctypes as c
import json
import os
from pathlib import Path
import subprocess
import sys

here=Path(__file__).resolve().parent
source, ref, port=map(Path,sys.argv[1:])
layout=dict(line.split() for line in (here/"format-symbols.txt").read_text().splitlines())
def symbols(path):
    return {row[0]:(row[1],int(row[3],16)) for row in
            (line.split() for line in subprocess.check_output(["nm","-D","--defined-only","--format=posix",path],text=True).splitlines())
            if len(row)==4}
rs,ps=symbols(ref),symbols(port)
libs=[c.CDLL(str(p),mode=os.RTLD_LOCAL|os.RTLD_DEEPBIND) for p in (ref,port)]
for name,kind in layout.items():
    if kind=="T":
        assert ps[name][0]=="T"
        continue
    assert ps[name]==rs[name],(name,ps.get(name),rs[name])
    size=rs[name][1]
    ty=c.c_char_p*(size//c.sizeof(c.c_void_p)) if kind=="D" else c.c_ubyte*size
    assert list(ty.in_dll(libs[0],name))==list(ty.in_dll(libs[1],name)),name
outputs=[]
for index,provider in enumerate((ref,port)):
    exe=Path.cwd()/f"format-test-{index}"
    subprocess.run(["gcc","-O2","-I"+str(source/"include"),"-I"+str(source/"src/test_libFLAC"),
                    source/"src/test_libFLAC/format.c",here/"format_driver.c",provider,"-o",exe],check=True)
    outputs.append(subprocess.check_output([exe]))
assert outputs[0]==outputs[1] and b"PASSED!" in outputs[1]
print(json.dumps(dict(functions=15,dataExports=80,upstreamChecks=outputs[1].count(b"... OK"))))
