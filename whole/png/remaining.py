"""Relink one group into pinned libpng and run sequential and progressive upstream clients."""
from pathlib import Path
import hashlib
import json
import os
import subprocess
import sys

base=Path(sys.argv[1]).resolve()
src,build=base/"original",base/"build"
here=Path(__file__).resolve().parent
groups=json.loads((here/"remaining.json").read_text())
for name in ("get","set"):
    symbols=(here/(name+"-symbols.txt")).read_text().split()
    groups[name]=dict(units=["png"+name],symbols={n:"T" for n in symbols})
all_objects=sorted((build/"CMakeFiles/png_shared.dir").glob("*.c.o"))
assert sorted(o.name[:-4] for o in all_objects)==sorted(u for g in groups.values() for u in g["units"])
integrated=sys.argv[2]=="--integrated"
selected=sys.argv[4:] if integrated else [sys.argv[2]]
assert len(set(selected))==len(selected) and selected
archives=[]
replaced=[]
sources={}
for name in selected:
    group=groups[name]
    objects=[o for o in all_objects if o.name[:-4] in group["units"]]
    assert len(objects)==len(group["units"])
    replaced.extend(objects)
    if integrated:
        module=here.parent/"results/modules"/("png-"+name)
        source=module/"lib.rs"
        receipt=json.loads((module/"boulder.json").read_text())
        sources[name]=hashlib.sha256(source.read_bytes()).hexdigest()
        assert receipt["gate"]=="merged" and receipt["sourceSha256"]==sources[name]
        archive=Path.cwd()/(name+".a")
        subprocess.run([sys.argv[3],"--edition=2021","-O","--crate-type=staticlib","--crate-name","png_"+name,source,"-o",archive],check=True)
        candidates=[archive]
    else:
        candidates=[Path(x).resolve() for x in sys.argv[3:]] or objects
    dump=subprocess.check_output(["nm","-g","--defined-only",*candidates],stderr=subprocess.DEVNULL,text=True)
    defined={r[2]:r[1] for row in dump.splitlines() if len(r:=row.split())==3}
    assert all(defined.get(n)==k for n,k in group["symbols"].items()), {n:defined.get(n) for n,k in group["symbols"].items() if defined.get(n)!=k}
    archives.extend(candidates)
def exports(lib):
    dump=subprocess.check_output(["nm","-D","--defined-only","--format=posix",lib],text=True)
    return {r[0]:r[1] for r in map(str.split,dump.splitlines())}
root=Path.cwd()
ref=base/"original.so"
port=root/"libpng18.so.18"
gcc=["cc","-O2","-I"+str(build),"-I"+str(src)]
extern=exports(ref)
subprocess.run([*gcc,"-shared","-Wl,-z,defs","-Wl,-soname,"+port.name,"-Wl,--version-script="+str(build/"libpng.vers"),
                *["-Wl,-u,"+n.split("@")[0] for n,k in extern.items() if k=="T"],
                *[o for o in all_objects if o not in replaced],"-Wl,--start-group",*archives,"-Wl,--end-group","-lz","-lm","-ldl","-lpthread","-o",port],check=True)
assert exports(port)==extern
cases={"pngtest":[[str(src/f),"out-"+f] for f in ("pngtest.png","pngbar.png","pngnow.png")],
       "pnggetset":[[]],"pngapngseq":[[]],"pngvalid":[["--standard"],["--standard","--progressive-read"],["--transform"]]}
if os.environ.get("MIGRATION_PNG_COLORCHECK")=="1":
    fixtures=src/"contrib/testpngs"
    cases["pngstest"]=[["--log",str(fixtures/name)] for name in
                       ("gray-16-1.8.png","rgb-16-1.8-tRNS.png")]
for client in cases:
    file=src/"pngtest.c" if client=="pngtest" else src/"contrib/libtests"/(client+".c")
    subprocess.run([*gcc,file,ref,"-lz","-lm","-o",root/client],check=True)
expected={}
for side,lib in (("original",ref),("candidate",port)):
    work=root/side
    work.mkdir()
    (work/port.name).symlink_to(lib)
    env=dict(os.environ,LD_LIBRARY_PATH=str(work))
    for client,arglists in cases.items():
        loaded=subprocess.check_output(["ldd",root/client],env=env,text=True)
        assert any(row[0]==port.name and Path(row[2]).resolve()==lib for row in map(str.split,loaded.splitlines()) if len(row)>2)
        for args in arglists:
            result=subprocess.run([root/client,*args],cwd=work,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
            if result.returncode: raise ValueError((side,client,args,result.returncode,result.stdout[-500:],result.stderr[-1500:]))
            data=(work/args[1]).read_bytes() if client=="pngtest" else result.stdout
            key=(client,tuple(args))
            if side=="original": expected[key]=data
            else: assert expected[key]==data,key
record=dict(groupSymbols=sum(len(groups[n]["symbols"]) for n in selected),
            publicFunctions=sum(v=="T" for v in extern.values()),upstreamCases=sum(client!="pngstest" for client,_ in expected),
            colorChecks=sum(client=="pngstest" for client,_ in expected))
if integrated:
    record.update(rustSources=sources,retainedCObjects=[o.name for o in all_objects if o not in replaced],
                  binarySha256=hashlib.sha256(port.read_bytes()).hexdigest(),
                  referenceSha256=hashlib.sha256(ref.read_bytes()).hexdigest())
print(json.dumps(record,indent=2))
