"""Build the original host shared libraries at the ten frozen revisions."""
import argparse
import concurrent.futures
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
ROSTER = json.loads((ROOT / "trial/targets.json").read_text())
# Build the selected library component, leaving CLI programs and tests for later gates.
CONFIG = {
    "deflate": (".", "zlib", []),
    "flac": (".", "FLAC", ["-DBUILD_CXXLIBS=OFF", "-DWITH_OGG=OFF", "-DBUILD_PROGRAMS=OFF", "-DBUILD_TESTING=OFF", "-DBUILD_EXAMPLES=OFF", "-DBUILD_DOCS=OFF", "-DINSTALL_MANPAGES=OFF"]),
    "png": (".", "png_shared", ["-DPNG_TESTS=OFF", "-DPNG_TOOLS=OFF", "-DPNG_STATIC=OFF"]),
    "zstd": ("build/cmake", "libzstd_shared", ["-DZSTD_BUILD_PROGRAMS=OFF", "-DZSTD_BUILD_TESTS=OFF", "-DZSTD_BUILD_STATIC=OFF"]),
}
SO = {"deflate":"libz.so","flac":"libFLAC.so","png":"libpng.so","zstd":"libzstd.so"}

def build(row, cache, out):
    key = row["key"]
    if key == "fp16":
        return
    work = out / key
    work.mkdir(parents=True, exist_ok=True)
    src = work / "original"
    src.mkdir(exist_ok=True)
    upstream = cache / row["repo"].split("/")[-1]
    with (work / "build.log").open("w") as log:
        def run(*args):
            subprocess.run(args, cwd=src, stdout=log, stderr=subprocess.STDOUT, check=True)
        archive = work / "original.tar"
        run("git","-C",upstream,"archive","--output",archive,row["pin"])
        run("tar","xf",archive)
        archive.unlink()
        output = work / "original.so"
        if key in CONFIG:
            folder,target,args = CONFIG[key]
            builddir=work/"build"
            run("cmake","-S",src/folder,"-B",builddir,"-DCMAKE_BUILD_TYPE=Release","-DBUILD_SHARED_LIBS=ON",*args)
            run("cmake","--build",builddir,"--target",target,"-j2")
            shutil.copyfile(next(builddir.rglob(SO[key])),output)
        else:
            flags=["gcc","-shared","-fPIC","-O2","-o",output]
            inputs={"xxhash":["xxhash.c"],"lz4":["lib/lz4.c","lib/lz4hc.c","lib/lz4frame.c","lib/lz4file.c","lib/xxhash.c"],"utf8proc":["utf8proc.c"]}
            if key in inputs:
                run(*flags,*inputs[key])
            else:
                macro,header = {"stb":("STB_IMAGE_IMPLEMENTATION","stb_image.h"),"alaw":("DR_WAV_IMPLEMENTATION","dr_wav.h")}[key]
                run(*flags,"-x","c","-D"+macro,header,"-lm")
        lines=subprocess.check_output(["nm","-D","--defined-only","--format=posix",output],text=True).splitlines()
        functions=sorted({line.split()[0].split("@")[0] for line in lines if line.split()[1] in ("T","W")})
        if not functions:
            raise RuntimeError("no exported functions for "+key)
        payload=dict(repo=row["repo"],pin=row["pin"],profile="Linux x86-64 host shared library",exported_functions=functions,sha256=hashlib.sha256(output.read_bytes()).hexdigest())
        (work/"baseline.json").write_text(json.dumps(payload,indent=2)+"\n")
        print(key,len(functions),flush=True)

if __name__=="__main__":
    p=argparse.ArgumentParser()
    p.add_argument("cache",type=Path); p.add_argument("out",type=Path)
    p.add_argument("keys",nargs="*")
    a=p.parse_args()
    rows=[r for r in ROSTER if not a.keys or r["key"] in a.keys]
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        pending={pool.submit(build,r,a.cache.resolve(),a.out.resolve()):r for r in rows}
        errors=0
        for f in concurrent.futures.as_completed(pending):
            try: f.result()
            except Exception as exc:
                print(pending[f]["key"],exc,file=sys.stderr);errors+=1
        sys.exit(bool(errors))
