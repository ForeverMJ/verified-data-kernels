"""Publish a qualified PNG or Zstandard source package to the local campaign ledger."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import tempfile

HERE=Path(__file__).resolve().parent
PACKAGES={
    "png":("libpng18.so.18","LICENSE.md",("original/png.h","original/pngconf.h","build/pnglibconf.h")),
    "zstd":("libzstd.so.1","LICENSE",("original/lib/zstd.h","original/lib/zdict.h","original/lib/zstd_errors.h")),
}

def publish(key,baseline,replay):
    soname,license_name,headers=PACKAGES[key]
    inventory=json.loads((HERE/"inventory"/(key+".json")).read_text())
    report=(replay/"qualification.json").read_bytes()
    rec=json.loads(report)
    assert rec["pin"]==inventory["pin"] and rec["originalSha256"]==inventory["sha256"]
    assert hashlib.sha256((baseline/"original.so").read_bytes()).hexdigest()==rec["originalSha256"]
    passed=json.loads((replay/"passed.json").read_text())
    assert rec["nativeReplacementAccepted"] and not rec["wholeLibraryAccepted"] and passed["allConfiguredObjectsReplaced"]
    assert rec["binarySha256"]==passed["binarySha256"] and rec["generatedModules"]==passed["rustSources"]
    assert not rec["integration"]["retainedCObjects"] and rec["proofs"]
    for name,digest in rec["generatedModules"].items():
        module=HERE/"results/modules"/(key+"-"+name)
        receipt=json.loads((module/"boulder.json").read_text())
        assert receipt["gate"]=="merged" and receipt["sourceSha256"]==digest
        assert hashlib.sha256((module/"lib.rs").read_bytes()).hexdigest()==digest
    destination=HERE/"results/libraries"/key
    if destination.exists():
        assert report==(destination/"evidence/qualification.json").read_bytes()
        return
    with tempfile.TemporaryDirectory(dir=destination.parent) as tmp:
        stage=Path(tmp)/key
        (stage/"include").mkdir(parents=True)
        (stage/"evidence").mkdir()
        (stage/"evidence/qualification.json").write_bytes(report)
        shutil.copyfile(baseline/"original"/license_name,stage/"LICENSE.upstream")
        for path in headers:
            shutil.copyfile(baseline/path,stage/"include"/Path(path).name)
        description=(
            "Tests exercise upstream image, gamma, color conversion and streaming cases and FreeType color glyph rendering. "
            "Symbolic proofs cover 28 getters, five setters and six integer conversion routines in their recorded input domains."
            if key=="png" else
            "Tests compare streamed frames and dictionaries and run the upstream CLI and libarchive clients. "
            "Symbolic proofs cover error APIs, decoder and dictionary sizing, the encoder bound and namespaced hash operations in their recorded input domains."
        )
        (stage/"README.md").write_text(
            f"# Rust replacement for {inventory['repo']}\n\n"
            f"Build the Linux x86-64 shared library for upstream commit `{rec['pin']}` with Rust 1.90 and the system linker. "
            "Run the following from the repository root.\n\n"
            f"```sh\npython3 whole/{key}/build.py /path/to/rustc {soname}\n```\n\n"
            f"The matching headers are in `include/`. The [qualification report](evidence/qualification.json) binds "
            f"the standalone binary to {len(rec['generatedModules'])} Boulder-generated modules and the original ELF. "
            f"{description} Equivalence over arbitrary client inputs and call sequences remains open.\n")
        stage.rename(destination)

if __name__=="__main__":
    cli=argparse.ArgumentParser()
    cli.add_argument("library",choices=PACKAGES)
    cli.add_argument("baseline",type=Path)
    cli.add_argument("replay",type=Path)
    args=cli.parse_args()
    publish(args.library,args.baseline,args.replay)
