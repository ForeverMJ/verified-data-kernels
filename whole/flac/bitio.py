"""Replace both bit I/O units in the pinned library and run their unchanged upstream tests."""
import json
from pathlib import Path
import subprocess
import sys

base, *archives = (Path(arg).resolve() for arg in sys.argv[1:])
src, build = base/"original", base/"build"
all_objects = sorted((build/"src/libFLAC/CMakeFiles/FLAC.dir").glob("*.c.o"))
names = {"bitreader.c.o", "bitwriter.c.o"}
originals = [o for o in all_objects if o.name in names]
objects = [o for o in all_objects if o.name not in names]
expected = set(Path(__file__).with_name("bitio-symbols.txt").read_text().split())
syms = subprocess.check_output(["nm", "-g", "--defined-only", *archives], stderr=subprocess.DEVNULL, text=True)
assert expected <= {r[-1] for line in syms.splitlines() if len(r := line.split()) == 3 and r[1] == "T"}
Path("main.c").write_text("extern int test_bitreader(void),test_bitwriter(void);"
                          "int main(void){return !(test_bitreader() && test_bitwriter());}")
outputs = []
for index, modules in enumerate((originals, archives)):
    exe = Path.cwd()/f"bitio-{index}"
    subprocess.run(["cc", "-O2", "-DHAVE_CONFIG_H", "-I"+str(src/"include"), "-I"+str(build),
                    "-I"+str(src/"src/libFLAC/include"), "main.c", src/"src/test_libFLAC/bitreader.c",
                    src/"src/test_libFLAC/bitwriter.c", *objects, *modules, "-lm", "-ldl", "-lpthread", "-o", exe], check=True)
    attempt = subprocess.run([exe], stdout=subprocess.PIPE)
    if attempt.returncode:
        raise ValueError(attempt.stdout[-1200:])
    outputs.append(attempt.stdout)
assert outputs[0] == outputs[1] and outputs[1].count(b"PASSED!")==2
print(json.dumps(dict(linkedFunctions=len(expected), upstreamSuites=2, upstreamChecks=outputs[1].count(b"OK\n"))))
