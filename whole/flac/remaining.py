"""Check the full linked symbol group and compare encoded streams after object substitution."""
import json
from pathlib import Path
import subprocess
import sys

base=Path(sys.argv[1]).resolve()
here=Path(__file__).resolve().parent
group=json.loads((here/"remaining.json").read_text())[sys.argv[2]]
objects=sorted((base/"build/src/libFLAC/CMakeFiles/FLAC.dir").glob("*.c.o"))
replace={n+".c.o" for n in group["units"]}
original=[o for o in objects if o.name in replace]
rest=[o for o in objects if o.name not in replace]
assert len(original)==len(replace)
candidates=[Path(arg).resolve() for arg in sys.argv[3:]] or original
dump=subprocess.check_output(["nm","-g","--defined-only",*candidates],stderr=subprocess.DEVNULL,text=True)
defined={r[-1]:r[1] for line in dump.splitlines() if len(r:=line.split())==3}
other_dump=subprocess.check_output(["nm","-g","--defined-only",*rest],text=True)
owned_elsewhere={r[-1] for line in other_dump.splitlines() if len(r:=line.split())==3}
duplicates=sorted(defined.keys() & owned_elsewhere)
assert not duplicates, f"Export only symbols owned by this group. Remove overlapping C ABI exports: {duplicates}"
for name,kind in group["symbols"].items():
    assert defined.get(name)==kind,(name,kind)
expected={}
for index,units in enumerate((original,candidates)):
    exe=Path.cwd()/f"codec-{index}"
    subprocess.run(["cc","-O2","-I"+str(base/"original/include"),here/"roundtrip.c",*rest,*units,
                    "-ldl","-lpthread","-lm","-o",exe],check=True)
    for level in (0,3,5,8):
        out=Path.cwd()/f"audio-{index}-{level}.flac"
        subprocess.run([exe,out,str(level)],check=True)
        data=out.read_bytes()
        assert data.startswith(b"fLaC")
        if index==0: expected[level]=data
        else: assert data==expected[level],level
if sys.argv[2] in ("simd","lpc") and Path("/pinned-flac").exists():
    artifact=Path.cwd()/"module.so"
    subprocess.run(["cc","-shared","-Wl,-z,defs","-Wl,-soname,libFLAC.so.14",
                    *rest,*candidates,"-ldl","-lpthread","-lm","-o",artifact],check=True)
    subprocess.run([sys.executable,here/"streams.py","/pinned-flac",base/"original.so",
                    artifact,Path.cwd()/"streams.json"],check=True)
print(json.dumps(dict(moduleSymbols=len(group["symbols"]), comparedStreams=len(expected),
                      comparedBytes=sum(map(len,expected.values())))))
