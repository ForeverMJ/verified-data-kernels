"""Replace a complete object group and compare multi-level streams and dictionary use."""
from pathlib import Path
import json
import subprocess
import sys

base=Path(sys.argv[1]).resolve()
here=Path(__file__).resolve().parent
tag=sys.argv[2]
slices=json.loads((here/"encoder-slices.json").read_text())
group=slices[tag] if tag in slices else json.loads((here/"remaining.json").read_text())[tag]
objects=sorted((base/"build/lib/CMakeFiles/libzstd_shared.dir").rglob("*.o"))
replace={Path(n).name+".o" for n in group["units"]}
originals=[o for o in objects if o.name in replace]
assert len(originals)==len(replace)
others=[o for o in objects if o.name not in replace]
archives=[Path(x).resolve() for x in sys.argv[3:]] or originals
controls=[]
if tag in slices:
    root=base/"encoder-slices"
    assert json.loads((root/"groups.json").read_text())==slices
    controls=[root/key/"control.o" for key in slices if key!=tag]
    archives=[Path(x).resolve() for x in sys.argv[3:]] or [root/tag/"control.o"]
dump=subprocess.check_output(["nm","-g","--defined-only",*archives],stderr=subprocess.DEVNULL,text=True)
defined={r[2]:r[1] for line in dump.splitlines() if len(r:=line.split())==3}
mismatches={name:{"expected":kind,"found":defined.get(name)} for name,kind in group["symbols"].items()
            if defined.get(name)!=kind}
assert not mismatches, f"Export the exact C ABI names owned by this group: {mismatches}"
clients=["stream","ddict"]
if tag in ("dicttrain","dictsort"):
    clients.append("training")
if tag in ("encode","encode16","encode17"):
    clients.append("sequences")
expected={}
for side,units in (("original",originals),("candidate",[*controls,*archives])):
    for client in clients:
        exe=Path.cwd()/(side+"-"+client)
        subprocess.run(["cc","-O2","-I"+str(base/"original/lib"),here/(client+".c"),*others,*units,
                        "-ldl","-lm","-lpthread","-o",exe],check=True)
        contents=subprocess.check_output([exe])
        if side=="original": expected[client]=contents
        else: assert contents==expected[client],client
print(json.dumps(dict(groupSymbols=len(group["symbols"]),encodedBytes=len(expected["stream"]),
                      streams=6,dictionaryRoundTrips=len(expected["ddict"].splitlines())-1)))
