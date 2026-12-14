"""Link accepted Zstandard modules and compare dictionary, streaming and archive clients."""
from pathlib import Path
import hashlib
import json
import os
import subprocess
import sys
import tempfile

base,rustc,report=(Path(arg).resolve() for arg in sys.argv[1:4])
here=Path(__file__).resolve().parent
ref=base/"original.so"
groups={k:v["units"] for k,v in json.loads((here/"remaining.json").read_text()).items()}
groups.update(common=["common/error_private.c","common/zstd_common.c"],ddict=["decompress/zstd_ddict.c"])
selected=sys.argv[4:] or ["common","ddict"]
assert selected and len(set(selected))==len(selected)
def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()
def surface(path):
    output=subprocess.check_output(["nm","-D","--defined-only","--format=posix",path],text=True)
    return {r[0]:r[1] for r in map(str.split,output.splitlines())}

with tempfile.TemporaryDirectory() as tmp:
    root=Path(tmp)
    modules={}
    archives=[]
    objects=sorted((base/"build/lib/CMakeFiles/libzstd_shared.dir").rglob("*.o"))
    assert sorted(obj.name for obj in objects)==sorted(Path(u).name+".o" for group in groups.values() for u in group)
    omitted=set()
    for name in selected:
        src=here.parent/f"results/modules/zstd-{name}/lib.rs"
        receipt=json.loads(src.with_name("boulder.json").read_text())
        assert receipt["gate"]=="merged" and receipt["sourceSha256"]==digest(src)
        archive=root/(name+".a")
        subprocess.run([rustc,"--edition=2021","-O","--crate-type=staticlib","--crate-name","zstd_"+name,src,"-o",archive],check=True)
        modules[name]=digest(src)
        archives.append(archive)
        omitted.update(Path(n).name+".o" for n in groups[name])
    kept=[obj for obj in objects if obj.name not in omitted]
    soname="libzstd.so.1"
    hybrid=root/soname
    exports=surface(ref)
    script=root/"exports.map"
    script.write_text("{global:\n"+";\n".join(sorted(exports))+";\nlocal: *;};")
    subprocess.run(["cc","-shared","-Wl,-z,defs","-Wl,-soname,"+soname,"-Wl,--version-script="+str(script),
                    *["-Wl,-u,"+n for n in exports],*kept,"-Wl,--start-group",*archives,"-Wl,--end-group",
                    "-lm","-ldl","-lpthread","-o",hybrid],check=True)
    assert surface(hybrid)==exports
    clients=["ddict","stream"]
    for client in clients:
        subprocess.run(["cc","-O2","-I"+str(base/"original/lib"),here/(client+".c"),ref,"-o",root/client],check=True)
    archive_lib=os.environ.get("ZSTD_LIBARCHIVE")
    if archive_lib:
        archive_lib=Path(archive_lib).resolve(strict=True)
        assert "libzstd.so.1" in subprocess.check_output(["readelf","-d",archive_lib],text=True)
        clients.append("archive")
        subprocess.run(["cc","-O2","-I"+os.environ.get("LIBARCHIVE_INCLUDE","/usr/include"),
                        here/"archive.c",archive_lib,"-o",root/"archive"],check=True)
    expected={}
    for label,library in (("original",ref),("hybrid",hybrid)):
        run=root/label
        run.mkdir()
        (run/soname).symlink_to(library)
        env=dict(os.environ,LD_LIBRARY_PATH=str(run))
        for client in clients:
            exe=root/client
            deps=subprocess.check_output(["ldd",exe],env=env,text=True)
            mapping={r[0]:Path(r[2]).resolve() for line in deps.splitlines() if len(r:=line.split())>=3 and r[1]=="=>"}
            assert mapping[soname]==library
            if client=="archive":
                assert archive_lib in mapping.values()
                for level in ("1","5","16"):
                    target=run/(level+".tar.zst")
                    subprocess.run([exe,target,level],env=env,check=True)
                    assert target.read_bytes()[:4]==bytes.fromhex("28b52ffd")
                    data=digest(target)
                    if label=="original": expected[level]=data
                    else: assert expected[level]==data
            else:
                data=subprocess.check_output([exe],env=env)
                if label=="original": expected[client]=data
                else: assert expected[client]==data
    assert len(expected["ddict"].splitlines())==16 and len(expected["stream"])==546231
    record=dict(replacedCObjects=sorted(omitted),retainedCObjects=len(kept),rustSources=modules,
                publicFunctions=sum(k=="T" for k in exports.values()),originalSha256=digest(ref),binarySha256=digest(hybrid),
                dictionaryRoundTrips=15,streamedFrames=6,frameBytes=len(expected["stream"]),
                clientOutputSha256=hashlib.sha256(expected["ddict"]).hexdigest())
    if archive_lib:
        record["libarchive"]=dict(binarySha256=digest(archive_lib),archiveEntries=4,
                                  tarZstdDigests={k:expected[k] for k in ("1","5","16")})
    if os.environ.get("ZSTD_ARTIFACT"):
        Path(os.environ["ZSTD_ARTIFACT"]).write_bytes(hybrid.read_bytes())
    if os.environ.get("ZSTD_TEST_CLI"):
        upstream=root/"upstream.json"
        subprocess.run([sys.executable, here/"upstream.py", base/"original", os.environ["ZSTD_TEST_CLI"],
                        os.environ["ZSTD_DATAGEN"],ref,hybrid,upstream],check=False)
        record["upstreamCLI"]=json.loads(upstream.read_text())
    report.write_text(json.dumps(record,indent=2)+"\n")
    if any(case["exit"] for case in record.get("upstreamCLI",{}).get("results",{}).values()):
        raise SystemExit("Upstream CLI suite failed")
