"""Build the pinned zlib host replacement; --reference-inflate selects the intermediate mixed build."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

from link import link

MODULES=Path(__file__).resolve().parents[1]/"results/modules"


def compile_module(rustc, module, work):
    folder=MODULES/("zlib-"+module)
    src=folder/"lib.rs"
    receipt=folder/("initial-boulder.json" if module=="wrappers" else "boulder.json")
    record=json.loads(receipt.read_text())
    assert hashlib.sha256(src.read_bytes()).hexdigest()==record["sourceSha256"]
    if module=="wrappers":
        assert json.loads((folder/"recheck.json").read_text())["sourceSha256"]==record["sourceSha256"]
    else:
        assert record["gate"]=="merged"
    archive=work/(module+".a")
    subprocess.run([rustc,"--edition=2021","-O","--crate-name","zlib_"+module.replace("-","_"),
                    "--crate-type=staticlib","-Cpanic=abort","-Crelocation-model=pic",
                    "--remap-path-prefix",str(folder)+"=/boulder/"+module,src,"-o",archive],check=True)
    return archive


def build(rustc, baseline, output, reference_inflate):
    with tempfile.TemporaryDirectory() as tmp:
        work=Path(tmp)
        others=["adler-host","crc-host","wrappers","encode","gzip"]
        if reference_inflate:
            objects=[]
            for unit in ("inflate","infback","inftrees","inffast"):
                obj=work/(unit+".o")
                subprocess.run(["gcc","-O2","-fPIC","-DHAVE_UNISTD_H","-c",baseline/"original"/(unit+".c"),"-o",obj],check=True)
                objects.append(obj)
            inflater=work/"c-inflate.a"
            subprocess.run(["ar","rcs",inflater,*objects],check=True)
        else:
            inflater=compile_module(rustc,"inflate",work)
        link(baseline,[inflater,*[compile_module(rustc,name,work) for name in others]],output)


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rustc")
    parser.add_argument("baseline",type=Path)
    parser.add_argument("output",type=Path)
    parser.add_argument("--reference-inflate",action="store_true")
    opts=parser.parse_args()
    build(opts.rustc,opts.baseline.resolve(strict=True),opts.output,opts.reference_inflate)
