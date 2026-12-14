"""Assemble the Zstandard ELF from receipt-verified Rust modules."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

here=Path(__file__).resolve().parent
groups={k:v["units"] for k,v in json.loads((here/"remaining.json").read_text()).items()}
groups.update(common=["common/error_private.c","common/zstd_common.c"],ddict=["decompress/zstd_ddict.c"])

encoder_slices=json.loads((here/"encoder-slices.json").read_text())

def module_names(split):
    names=["common","ddict",*(k for k in groups if k not in ("common","ddict"))]
    if split:
        names.remove("encode")
        names.extend(sorted(encoder_slices))
    return names

def assemble(rustc,work,selected,objects,exports,output):
    sources={}
    archives=[]
    for name in selected:
        src=here.parent/f"results/modules/zstd-{name}/lib.rs"
        receipt=json.loads(src.with_name("boulder.json").read_text())
        sha=hashlib.sha256(src.read_bytes()).hexdigest()
        assert receipt["gate"]=="merged" and receipt["sourceSha256"]==sha
        archive=work/(name+".a")
        subprocess.run([rustc,"--edition=2021","-O","--crate-type=staticlib","--crate-name",
                        "zstd_"+name,src,"-o",archive],check=True)
        sources[name]=sha
        archives.append(archive)
    script=work/"exports.map"
    script.write_text("{global:\n"+";\n".join(sorted(exports))+";\nlocal: *;};")
    subprocess.run(["cc","-shared","-Wl,-z,defs","-Wl,-soname,libzstd.so.1","-Wl,--version-script="+str(script),
                    *["-Wl,-u,"+n for n in sorted(exports)],*objects,"-Wl,--start-group",*archives,"-Wl,--end-group",
                    "-lm","-ldl","-lpthread","-o",output],check=True)
    return sources

if __name__=="__main__":
    inventory=json.loads((here.parent/"inventory/zstd.json").read_text())
    exports={*inventory["declared_host_functions"],*inventory["extra_exported_functions"],*inventory["data_exports"]}
    selected=module_names("--split-encoder" in sys.argv[3:] or not (here.parent/"results/modules/zstd-encode/lib.rs").exists())
    with tempfile.TemporaryDirectory() as tmp:
        assemble(sys.argv[1],Path(tmp),selected,[],exports,sys.argv[2])
