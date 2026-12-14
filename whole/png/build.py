"""Build the Linux x86-64 libpng18 replacement from its Boulder receipts."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

here = Path(__file__).resolve().parent

def archive(rustc, work, name):
    module = here.parent/"results/modules"/("png-"+name)
    source = module/"lib.rs"
    receipt = json.loads((module/"boulder.json").read_text())
    digest = hashlib.sha256(source.read_bytes()).hexdigest()
    assert receipt["gate"] == "merged" and receipt["sourceSha256"] == digest
    target = work/(name+".a")
    subprocess.run([rustc,"--edition=2021","-O","--crate-type=staticlib","--crate-name",
                    "png_"+name,source,"-o",target],check=True)
    return target, digest

def link(output, version, exports, objects, archives):
    subprocess.run(["cc","-shared","-Wl,-z,defs","-Wl,-soname,libpng18.so.18",
                    "-Wl,--version-script="+str(version), *["-Wl,-u,"+n for n in sorted(exports)],
                    *objects,"-Wl,--start-group",*archives,"-Wl,--end-group",
                    "-lz","-lm","-ldl","-lpthread","-o",output],check=True)

if __name__=="__main__":
    inventory = json.loads((here.parent/"inventory/png.json").read_text())
    names = [*inventory["declared_host_functions"],*inventory["extra_exported_functions"]]
    groups = ["get","set",*json.loads((here/"remaining.json").read_text())]
    with tempfile.TemporaryDirectory() as tmp:
        root=Path(tmp)
        version=root/"exports.map"
        version.write_text("PNG18_0 {global:\n"+";\n".join(sorted(names))+";\nlocal: *; };\n")
        archives=[archive(sys.argv[1],root,name)[0] for name in groups]
        link(sys.argv[2],version,names,[],archives)
