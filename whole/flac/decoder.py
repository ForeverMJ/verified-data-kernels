"""Link the native decoder module into the pinned host build and compare the upstream decoder test."""
from pathlib import Path
import json
import subprocess
import sys

base, archive=(Path(v).resolve() for v in sys.argv[1:3])
codec = "encoder" if sys.argv[3:] == ["encoder"] else "decoder"
src,build=base/"original",base/"build"
objs=sorted((build/"src/libFLAC/CMakeFiles/FLAC.dir").glob("*.c.o"))
original=next(o for o in objs if o.name==f"stream_{codec}.c.o")
objs.remove(original)
required=dict(line.split() for line in Path(__file__).with_name(codec+"-symbols.txt").read_text().splitlines())
dump=subprocess.check_output(["nm","-g","--defined-only",archive],text=True,stderr=subprocess.DEVNULL)
defined={r[-1]:r[1] for line in dump.splitlines() if len(r:=line.split())==3}
assert all(defined.get(n)==kind for n,kind in required.items()), {n:defined.get(n) for n,k in required.items() if defined.get(n)!=k}
driver=Path.cwd()/"main.c"
driver.write_text(f"extern int test_{codec}s(void); int main(void){{return !test_{codec}s();}}")
outputs=[]
for i, unit in enumerate((original,archive)):
    exe=Path.cwd()/f"{codec}s-{i}"
    subprocess.run(["cc","-O2","-DHAVE_CONFIG_H","-I"+str(build),"-I"+str(src/"include"),
                    "-I"+str(src/"src/test_libs_common/include"),src/f"src/test_libFLAC/{codec}s.c",
                    src/"src/test_libs_common/file_utils_flac.c",src/"src/test_libs_common/metadata_utils.c",
                    src/"src/share/grabbag/file.c",driver,*objs,unit,"-lm","-lpthread","-ldl","-o",exe],check=True)
    work=Path.cwd()/f"run-{i}"
    work.mkdir()
    result=subprocess.run([exe],cwd=work,stdout=subprocess.PIPE)
    if result.returncode: raise ValueError(result.stdout[-2000:])
    outputs.append(result.stdout)
assert outputs[0]==outputs[1]
counts = dict(moduleSymbols=len(required), upstreamChecks=outputs[1].count(b"OK\n"))
if codec == "decoder":
    inventory = json.loads(Path("/inventory.json").read_text())
    exports = sorted(set(inventory["declared_host_functions"]) |
                     set(inventory["extra_exported_functions"]) | set(inventory["data_exports"]))
    script = Path.cwd()/"exports.map"
    script.write_text("{global:\n" + ";\n".join(exports) + ";\nlocal: *;};")
    image = Path.cwd()/"libFLAC.so.14"
    subprocess.run(["cc", "-shared", "-Wl,-z,defs", "-Wl,--version-script=" + str(script),
                    *["-Wl,-u," + name for name in exports], *objs, archive,
                    "-lm", "-ldl", "-lpthread", "-o", image], check=True)
    report = Path.cwd()/"data.json"
    subprocess.run([sys.executable, "/compare_data_exports.py", "/inventory.json",
                    base/"original.so", image, report, "--require-matching-permissions"], check=True)
    counts["dataObjects"] = len(json.loads(report.read_text())["initialValues"])
print(json.dumps(counts))
