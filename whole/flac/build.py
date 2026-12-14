"""Build the pinned x86-64 FLAC shared library from the collected Rust sources."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
MODULES = ("format", "metadata", "iterators", "bitio", "framing", "decoder", "encoder",
           "simd", "support", "lpc")

def build_library(rustc, work, modules, remaining, exports, output):
    archives = []
    digests = {}
    for group in modules:
        path = HERE.parent / "results/modules" / ("flac-" + group)
        code = path / "lib.rs"
        receipt = json.loads((path / "boulder.json").read_text())
        digest = hashlib.sha256(code.read_bytes()).hexdigest()
        assert receipt["gate"] == "merged" and receipt["sourceSha256"] == digest
        archive = work / (group + ".a")
        subprocess.run([rustc, "--edition=2021", "-O", "--crate-type=staticlib", "--crate-name",
                        "flac_" + group, code, "-o", archive], check=True)
        archives.append(archive)
        digests[group] = digest
    script = work / "exports.map"
    script.write_text("{global:\n" + ";\n".join(sorted(exports)) + ";\nlocal: *;};")
    linked = [*remaining, "-Wl,--start-group", *archives, "-Wl,--end-group"]
    deps = ["-lm", "-ldl", "-lpthread"]
    subprocess.run(["cc", "-shared", "-Wl,-z,defs", "-Wl,-soname,libFLAC.so.14",
                    "-Wl,--version-script=" + str(script), *["-Wl,-u," + n for n in sorted(exports)],
                    *linked, *deps, "-o", output], check=True)
    return linked, deps, digests

if __name__ == "__main__":
    inventory = json.loads((HERE.parent / "inventory/flac.json").read_text())
    exports = {*inventory["declared_host_functions"], *inventory["extra_exported_functions"],
               *inventory["data_exports"]}
    with tempfile.TemporaryDirectory() as tmp:
        build_library(sys.argv[1], Path(tmp), MODULES, [], exports, Path(sys.argv[2]))
