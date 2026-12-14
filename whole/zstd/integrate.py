"""Link accepted Rust zstd modules into one provider and run the dictionary client."""
from pathlib import Path
import hashlib
import json
import os
import subprocess
import sys
import tempfile

base, rustc, report = (Path(arg).resolve() for arg in sys.argv[1:])
here = Path(__file__).resolve().parent
ref = base / "original.so"
def surface(path):
    output = subprocess.check_output(["nm", "-D", "--defined-only", "--format=posix", path], text=True)
    return {r[0]:r[1] for r in map(str.split, output.splitlines())}

with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    modules = {}
    archives = []
    for name in ("common", "ddict"):
        src = here.parent / f"results/modules/zstd-{name}/lib.rs"
        archive = root / (name + ".a")
        subprocess.run([rustc, "--edition=2021", "-O", "--crate-type=staticlib", "--crate-name", "zstd_"+name,
                        src, "-o", archive], check=True)
        modules[name] = hashlib.sha256(src.read_bytes()).hexdigest()
        archives.append(archive)
    objects = sorted((base/"build/lib/CMakeFiles/libzstd_shared.dir").rglob("*.o"))
    omitted = {"error_private.c.o", "zstd_common.c.o", "zstd_ddict.c.o"}
    assert {o.name for o in objects if o.name in omitted} == omitted
    kept = [obj for obj in objects if obj.name not in omitted]
    soname = "libzstd.so.1"
    hybrid = root / soname
    exports = surface(ref)
    script = root / "exports.map"
    script.write_text("{global:\n" + ";\n".join(sorted(exports)) + ";\nlocal: *;};")
    subprocess.run(["cc", "-shared", "-Wl,-z,defs", "-Wl,-soname,"+soname, "-Wl,--version-script="+str(script),
                    *kept, "-Wl,--start-group", *archives, "-Wl,--end-group", "-lm", "-ldl", "-lpthread", "-o", hybrid], check=True)
    assert surface(hybrid) == exports
    exe = root / "ddict-client"
    subprocess.run(["cc", "-O2", "-I"+str(base/"original/lib"), here/"ddict.c", ref, "-o", exe], check=True)
    rows = []
    for label, library in (("original",ref), ("hybrid",hybrid)):
        run = root / label
        run.mkdir()
        (run/soname).symlink_to(library)
        env = dict(os.environ, LD_LIBRARY_PATH=str(run))
        deps = subprocess.check_output(["ldd",exe], env=env,text=True)
        assert any(row[0]==soname and Path(row[2]).resolve()==library for row in map(str.split,deps.splitlines()) if len(row)>2)
        rows.append(subprocess.check_output([exe], env=env))
    assert rows[0]==rows[1] and len(rows[0].splitlines())==16
    report.write_text(json.dumps(dict(replacedCObjects=sorted(omitted), retainedCObjects=len(kept),
                      rustSources=modules, publicFunctions=sum(kind=="T" for kind in exports.values()),
                      originalSha256=hashlib.sha256(ref.read_bytes()).hexdigest(),
                      dictionaryRoundTrips=15, clientOutputSha256=hashlib.sha256(rows[0]).hexdigest()),indent=2)+"\n")
