"""Relink the candidate metadata object and compare the complete upstream module test."""
import json
from pathlib import Path
import subprocess
import sys

base, archive = (Path(arg).resolve() for arg in sys.argv[1:3])
iterators = sys.argv[3:] == ["iterators"]
target = "metadata_iterators" if iterators else "metadata_object"
test = "test_metadata_file_manipulation" if iterators else "test_metadata_object"
src = base / "original"
build = base / "build"
objects = sorted((build / "src/libFLAC/CMakeFiles/FLAC.dir").glob("*.c.o"))
unit = next(o for o in objects if o.name == target + ".c.o")
objects.remove(unit)
symbols = set(Path(__file__).with_name("iterator-symbols.txt" if iterators else "metadata-symbols.txt").read_text().split())
dump = subprocess.check_output(["nm", "-g", "--defined-only", archive], stderr=subprocess.DEVNULL, text=True)
assert symbols <= {row[-1] for line in dump.splitlines() if len(row := line.split()) == 3 and row[1] == "T"}
driver = Path.cwd() / "main.c"
driver.write_text(f"extern int {test}(void); int main(void) {{return !{test}();}}")
units = [src/"src/test_libFLAC/metadata_object.c"]
if iterators:
    driver.write_text('#include <stdio.h>\n#include "FLAC/metadata.h"\n'
                      'extern int test_metadata_file_manipulation(void);\n'
                      'int main(void) {for(int i=0;i<16;i++) puts(FLAC__Metadata_ChainStatusString[i]);'
                      'for(int i=0;i<13;i++) puts(FLAC__Metadata_SimpleIteratorStatusString[i]);'
                      'return !test_metadata_file_manipulation();}')
    units = [src/"src/test_libFLAC/metadata_manip.c", src/"src/test_libs_common/file_utils_flac.c",
             src/"src/share/grabbag/file.c"]
outputs = []
for index, module in enumerate((unit, archive)):
    exe = Path.cwd() / f"metadata-{index}"
    subprocess.run(["gcc", "-O2", "-DHAVE_CONFIG_H", "-I"+str(build), "-I"+str(src/"include"),
                    "-I"+str(src/"src/test_libs_common/include"), src/"src/test_libs_common/metadata_utils.c",
                    *units, driver, *objects, module, "-lm", "-lpthread", "-ldl",
                    "-o", exe], check=True)
    run = Path.cwd() / f"test-{index}"
    run.mkdir()
    attempt = subprocess.run([exe], cwd=run, stdout=subprocess.PIPE)
    if attempt.returncode:
        raise ValueError(attempt.stdout[-2000:])
    outputs.append(attempt.stdout)
marker = b"PASSED" if iterators else b"OK\n"
assert outputs[0] == outputs[1] and outputs[0].count(marker) > 100
print(json.dumps(dict(moduleFunctions=len(symbols), upstreamChecks=outputs[1].count(marker))))
