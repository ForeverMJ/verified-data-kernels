"""Compare all nonempty color glyphs from a bitmap font via a FreeType build using libpng18."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

source, freetype, font, original, candidate, report = map(lambda p: Path(p).resolve(), sys.argv[1:])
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
        env = dict(os.environ, LD_LIBRARY_PATH=str(work))
        deps = subprocess.check_output(["ldd", exe], env=env, text=True)
        linked = {row[0]: Path(row[2]).resolve() for line in deps.splitlines()
                  if len(row := line.split()) > 2 and row[1] == "=>"}
        assert linked["libpng18.so.18"] == provider and linked["libfreetype.so.6"] == freetype
        output = work / "pixels"
        with output.open("wb") as out:
            run = subprocess.run([exe, font], env=env, stdout=out, stderr=subprocess.PIPE, check=True)
        results.append((int(run.stderr), output.stat().st_size, digest(output)))
    assert results[0] == results[1] and results[0][0] > 0
    count, size, pixels = results[0]
    report.write_text(json.dumps(dict(freetypePin=pin, freetypeSha256=digest(freetype), font=font.name,
                     fontSha256=digest(font), referenceSha256=digest(original), binarySha256=digest(candidate),
                     glyphCount=count, comparedBytes=size, glyphsSha256=pixels), indent=2) + "\n")
