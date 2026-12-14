"""Replace selected FLAC build units, compare the complete upstream executable and test libsndfile."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

cli=argparse.ArgumentParser()
for key in ("base","rustc","sndrepo","sndfile","output"):
    cli.add_argument(key,type=Path)
cli.add_argument("modules",nargs="+")
cli.add_argument("--artifact",type=Path)
options=cli.parse_args()
base,rustc,sndrepo,sndfile,output=(getattr(options,key).resolve() for key in ("base","rustc","sndrepo","sndfile","output"))
requested=options.modules
here=Path(__file__).resolve().parent
units={
    "format":["format"], "metadata":["metadata_object"], "iterators":["metadata_iterators"],
    "bitio":["bitreader","bitwriter"], "encoder":["stream_encoder"], "decoder":["stream_decoder"],
}
for group,v in json.loads((here/"remaining.json").read_text()).items():
    units[group]=v["units"]
if not requested or len(set(requested))!=len(requested) or set(requested)-units.keys():
    raise ValueError("expected distinct FLAC module names")
src,build=base/"original",base/"build"
objects={obj.name[:-4]:obj for obj in (build/"src/libFLAC/CMakeFiles/FLAC.dir").glob("*.c.o")}
inventory=[name for group in units.values() for name in group]
assert sorted(inventory)==sorted(objects)
ref=base/"original.so"
def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()
def surface(path):
    dump=subprocess.check_output(["nm","-D","--defined-only","--format=posix",path],text=True)
    return {row[0]:(row[1],int(row[3],16) if row[1]!="T" else None) for row in map(str.split,dump.splitlines())}

with tempfile.TemporaryDirectory() as tmp:
    root=Path(tmp)
    archives=[]
    sources={}
    remaining=dict(objects)
    for group in requested:
        module=here.parent/"results/modules"/("flac-"+group)
        code=module/"lib.rs"
        receipt=json.loads((module/"boulder.json").read_text())
        assert receipt["gate"]=="merged" and receipt["sourceSha256"]==digest(code)
        archive=root/(group+".a")
        subprocess.run([rustc,"--edition=2021","-O","--crate-type=staticlib","--crate-name","flac_"+group,code,"-o",archive],check=True)
        archives.append(archive)
        sources[group]=digest(code)
        for name in units[group]:
            del remaining[name]
    exports=surface(ref)
    version=root/"exports.map"
    version.write_text("{global:\n"+";\n".join(sorted(exports))+";\nlocal: *;};")
    hybrid=root/"libFLAC.so.14"
    linked=[*remaining.values(),"-Wl,--start-group",*archives,"-Wl,--end-group"]
    deps=["-lm","-ldl","-lpthread"]
    subprocess.run(["cc","-shared","-Wl,-z,defs","-Wl,-soname,libFLAC.so.14","-Wl,--version-script="+str(version),
                    *["-Wl,-u,"+n for n in exports],*linked,*deps,"-o",hybrid],check=True)
    assert surface(hybrid)==exports
    client_sources=[*sorted((src/"src/test_libFLAC").glob("*.c")),src/"src/test_libs_common/file_utils_flac.c",
                    src/"src/test_libs_common/metadata_utils.c",src/"src/share/grabbag/file.c"]
    logs=[]
    for label,libs in (("original",list(objects.values())),("replacement",linked)):
        work=root/label
        work.mkdir()
        exe=work/"test_libFLAC"
        subprocess.run(["cc","-O2","-DHAVE_CONFIG_H","-I"+str(src/"include"),"-I"+str(build),
                        "-I"+str(src/"src/libFLAC/include"),"-I"+str(src/"src/test_libs_common/include"),
                        *client_sources,*libs,*deps,"-o",exe],check=True)
        result=subprocess.run([exe],cwd=work,stdout=subprocess.PIPE)
        if result.returncode: raise ValueError((label,result.returncode,result.stdout[-2000:]))
        logs.append(result.stdout)
    assert logs[0]==logs[1], "different upstream test output"
    test=root/"sndfile.json"
    subprocess.run([sys.executable,here/"downstream.py",sndrepo,sndfile,ref,hybrid,test],check=True)
    record=dict(rustModuleSources=sources,retainedCObjects=sorted(remaining),replacedCObjects=sorted(objects.keys()-remaining.keys()),
                upstreamTest="src/test_libFLAC/main.c",upstreamOutputBytes=len(logs[1]),
                upstreamOutputSha256=hashlib.sha256(logs[1]).hexdigest(),publicSymbols=len(exports),
                referenceSha256=digest(ref),binarySha256=digest(hybrid),downstream=json.loads(test.read_text()))
    if options.artifact:
        options.artifact.write_bytes(hybrid.read_bytes())
    output.write_text(json.dumps(record,indent=2)+"\n")
