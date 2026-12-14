"""Relink the candidate metadata object and compare the complete upstream module test."""
import json
from pathlib import Path
import subprocess
import sys

base, archive = (Path(arg).resolve() for arg in sys.argv[1:])
src = base / "original"
build = base / "build"
objects = sorted((build / "src/libFLAC/CMakeFiles/FLAC.dir").glob("*.c.o"))
unit = next(o for o in objects if o.name == "metadata_object.c.o")
objects.remove(unit)
symbols = set(Path(__file__).with_name("metadata-symbols.txt").read_text().split())
dump = subprocess.check_output(["nm", "-g", "--defined-only", archive], stderr=subprocess.DEVNULL, text=True)
assert symbols <= {row[-1] for line in dump.splitlines() if len(row := line.split()) == 3 and row[1] == "T"}
driver = Path.cwd() / "main.c"
driver.write_text("extern int test_metadata_object(void); int main(void) {return !test_metadata_object();}")
outputs = []
for index, module in enumerate((unit, archive)):
    exe = Path.cwd() / f"metadata-{index}"
    subprocess.run(["gcc", "-O2", "-DHAVE_CONFIG_H", "-I"+str(build), "-I"+str(src/"include"),
                    "-I"+str(src/"src/test_libs_common/include"), src/"src/test_libs_common/metadata_utils.c",
                    src/"src/test_libFLAC/metadata_object.c", driver, *objects, module, "-lm", "-lpthread", "-ldl",
                    "-o", exe], check=True)
    outputs.append(subprocess.check_output([exe]))
assert outputs[0] == outputs[1] and outputs[0].count(b"OK\n") > 100
print(json.dumps(dict(moduleFunctions=len(symbols), upstreamChecks=outputs[1].count(b"OK\n"))))
