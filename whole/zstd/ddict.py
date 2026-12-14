"""Replace zstd_ddict.c in the pinned shared-library build and compare dictionary clients."""
from pathlib import Path
import json
import subprocess
import sys

base, archive = (Path(arg).resolve() for arg in sys.argv[1:])
here = Path(__file__).resolve().parent
objects = sorted((base / "build/lib/CMakeFiles/libzstd_shared.dir").rglob("*.o"))
original = next(o for o in objects if o.name == "zstd_ddict.c.o")
objects.remove(original)
def functions(module):
    text = subprocess.check_output(["nm", "-g", "--defined-only", module], stderr=subprocess.DEVNULL, text=True)
    return {r[-1] for line in text.splitlines() if len(r := line.split()) == 3 and r[1] == "T"}
required = functions(original)
assert len(required) == 12 and required <= functions(archive)
results = []
for index, module in enumerate((original, archive)):
    exe = Path.cwd() / f"ddict-{index}"
    subprocess.run(["cc", "-O2", "-I" + str(base/"original/lib"), here/"ddict.c", *objects, module,
                    "-lm", "-lpthread", "-ldl", "-o", exe], check=True)
    results.append(subprocess.check_output([exe]))
assert results[0] == results[1] and len(results[1].splitlines()) == 16
print(json.dumps(dict(moduleFunctions=len(required), dictionaryRoundTrips=15)))
