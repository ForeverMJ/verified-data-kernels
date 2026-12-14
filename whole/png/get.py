"""Relink pngget into the pinned C remainder and compare upstream pngtest round trips."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

src, reference, module, *setters = (Path(arg).resolve() for arg in sys.argv[1:])
root = Path.cwd()
getter_names = set(Path(__file__).with_name("get-symbols.txt").read_text().split())
setter_names = set(Path(__file__).with_name("set-symbols.txt").read_text().split()) if setters else set()
for archive, names in [(module, getter_names), *[(s, setter_names) for s in setters]]:
    syms = subprocess.check_output(["nm", "-g", "--defined-only", archive], stderr=subprocess.DEVNULL, text=True)
    actual = {parts[-1] for line in syms.splitlines() if len(parts := line.split()) == 3 and parts[1] == "T"}
    assert names <= actual, sorted(names - actual)
shutil.copyfile(src / "pnglibconf.h.prebuilt", "pnglibconf.h")
gcc = ["gcc", "-O2", "-fPIC", "-I" + str(root), "-I" + str(src)]
objects = []
replaced = {"pngtest", "pngget"}
if setters:
    replaced.add("pngset")
for unit in sorted(src.glob("png*.c")):
    if unit.stem not in replaced:
        obj = root / (unit.stem + ".o")
        subprocess.run([*gcc, "-c", unit, "-o", obj], check=True)
        objects.append(obj)
soname = "libpng18.so.18"
port = root / soname
def versioned_exports(library):
    symbols = subprocess.check_output(["nm", "-D", "--defined-only", "--format=posix", library], text=True)
    return {row[0] for line in symbols.splitlines() if (row := line.split())[1] == "T"}

public = versioned_exports(reference)
assert public and all(name.endswith("@@PNG18_0") for name in public)
script = root / "exports.map"
script.write_text("PNG18_0 {global:\n" + ";\n".join(sorted(n.split("@")[0] for n in public)) + ";\nlocal: *;};")
subprocess.run([*gcc, "-shared", "-Wl,-z,defs", "-Wl,-soname," + soname, "-Wl,--version-script=" + str(script), *objects,
                *setters, module, "-lz", "-lm", "-ldl", "-lpthread", "-o", port], check=True)
assert versioned_exports(port) == public
exe = root / "pngtest"
subprocess.run([*gcc, src / "pngtest.c", reference, "-lm", "-lz", "-o", exe], check=True)
getset = root / "pnggetset"
if setters:
    subprocess.run([*gcc, src/"contrib/libtests/pnggetset.c", reference, "-lm", "-lz", "-o", getset], check=True)
expected = {}
for label, lib in (("reference", reference), ("candidate", port)):
    work = root / label
    work.mkdir()
    (work / soname).symlink_to(lib)
    env = dict(os.environ, LD_LIBRARY_PATH=str(work))
    deps = subprocess.check_output(["ldd", exe], env=env, text=True)
    assert any(row[0] == soname and Path(row[2]).resolve() == lib for row in
               (line.split() for line in deps.splitlines()) if len(row) > 2)
    if setters:
        output = subprocess.check_output([getset], cwd=work, env=env)
        assert output.count(b"PASS\n") == 7
        if label == "reference":
            expected_getset = output
        else:
            assert output == expected_getset
    for name in ("pngtest.png", "pngbar.png", "pngnow.png"):
        out = work / ("out-" + name)
        output = subprocess.check_output([exe, src / name, out], cwd=work, env=env)
        assert b"libpng passes test" in output
        if label == "reference":
            expected[name] = out.read_bytes()
        else:
            assert expected[name] == out.read_bytes(), name
print(json.dumps(dict(getterSymbols=len(getter_names), upstreamImages=len(expected), versionedFunctions=len(public), **({"setterSymbols": len(setter_names), "getSetTests": 7} if setters else {}))))
