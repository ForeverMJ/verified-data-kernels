"""Compare all nonempty color glyphs from a bitmap font via a FreeType build using libpng18."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

parser=argparse.ArgumentParser()
for name in ("source","freetype","font","original","candidate","report"):
    parser.add_argument(name,type=Path)
parser.add_argument("--zlib",nargs=2,type=Path,metavar=("REFERENCE","CANDIDATE"))
options=parser.parse_args()
source,freetype,font,original,candidate,report=(getattr(options,n).resolve() for n in
                                              ("source","freetype","font","original","candidate","report"))
zlibs=dict(zip(("original","candidate"),(p.resolve(strict=True) for p in options.zlib or [])))
pin = "42608f77f20749dd6ddc9e0536788eaad70ea4b5"
assert subprocess.check_output(["git", "-C", source, "rev-parse", "HEAD"], text=True).strip() == pin

def digest(path):
    with path.open("rb") as data:
        return hashlib.file_digest(data, "sha256").hexdigest()

with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    exe = root / "glyphs"
    subprocess.run(["cc", "-O2", "-I" + str(source / "include"),
                    Path(__file__).with_name("glyphs.c"), freetype, "-o", exe,
                    "-Wl,-rpath-link," + str(original.parent / "build")], check=True)
    results = []
    for side, provider in (("original", original), ("candidate", candidate)):
        work = root / side
        work.mkdir()
        (work / "libfreetype.so.6").symlink_to(freetype)
        (work / "libpng18.so.18").symlink_to(provider)
        if zlibs:
            (work/"libz.so.1").symlink_to(zlibs[side])
        env = dict(os.environ, LD_LIBRARY_PATH=str(work))
        deps = subprocess.check_output(["ldd", exe], env=env, text=True)
        linked = {row[0]: Path(row[2]).resolve() for line in deps.splitlines()
                  if len(row := line.split()) > 2 and row[1] == "=>"}
        assert linked["libpng18.so.18"] == provider and linked["libfreetype.so.6"] == freetype
        if zlibs:
            assert linked["libz.so.1"]==zlibs[side]
        output = work / "pixels"
        with output.open("wb") as out:
            run = subprocess.run([exe, font], env=env, stdout=out, stderr=subprocess.PIPE, check=True)
        results.append((int(run.stderr), output.stat().st_size, digest(output)))
    assert results[0] == results[1] and results[0][0] > 0
    count, size, pixels = results[0]
    record=dict(freetypePin=pin, freetypeSha256=digest(freetype), font=font.name,
                     fontSha256=digest(font), referenceSha256=digest(original), binarySha256=digest(candidate),
                     glyphCount=count, comparedBytes=size, glyphsSha256=pixels)
    if zlibs:
        record["zlibSha256"]={name:digest(path) for name,path in zlibs.items()}
    report.write_text(json.dumps(record,indent=2)+"\n")
