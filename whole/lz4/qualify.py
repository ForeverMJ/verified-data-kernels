"""Qualify one composite Rust shared object against a pinned LZ4 reference and zstd client."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

from downstream import compare
from upstream import run

HERE = Path(__file__).resolve().parent
MODULES = HERE.parent/"results/modules"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def qualify(base, candidate, zstd):
    baseline = json.loads((base/"baseline.json").read_text())
    reference = base/"original.so"
    assert baseline["sha256"] == digest(reference)
    exports = subprocess.check_output(["nm", "-D", "--defined-only", "--format=posix", candidate], text=True)
    actual = {row.split()[0] for row in exports.splitlines()}
    assert actual == set(baseline["exported_functions"]) and len(actual) == 149
    assert not any("liblz4" in line or "libxxhash" in line for line in
                   subprocess.check_output(["readelf","-d",candidate],text=True).splitlines() if "(NEEDED)" in line)
    modules = {}
    for name in ("block", "hc", "frame", "hash"):
        folder = MODULES/("lz4-"+name)
        receipt = json.loads((folder/"boulder.json").read_text())
        assert receipt["gate"] == "merged" and receipt["info"]["pure"]
        modules[name] = digest(folder/"lib.rs")
        assert modules[name] == receipt["sourceSha256"]
    corpus = {}
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        # If the executable records the candidate SONAME, load that file explicitly.
        for soname in ("liblz4.so", "liblz4.so.1"):
            (work/soname).symlink_to(candidate)
        import os
        env = dict(os.environ, LD_LIBRARY_PATH=str(work))
        for name, size in (("blocks",15963340), ("hc",91713), ("frames",785994), ("hash",459564)):
            checks = []
            for lib in (reference, candidate):
                client = work/"test"
                subprocess.run(["gcc","-O2","-I"+str(base/"original/lib"),HERE/(name+".c"),lib,"-o",client],check=True)
                raw = subprocess.check_output([client], env=env if lib==candidate else None)
                assert len(raw) == size
                checks.append(hashlib.sha256(raw).hexdigest())
            assert checks[0] == checks[1]
            corpus[name] = dict(bytes=size, digest=checks[0])
        exe = work/"all_sizes"
        subprocess.run(["gcc","-O3",HERE/"all_sizes.c","-ldl","-o",exe],check=True)
        exhaustive = subprocess.check_output([exe,reference,candidate],text=True).splitlines()
        assert exhaustive == [f"{name} 4294967296 inputs agree" for name in
                              ("LZ4_compressBound","LZ4_decoderRingBufferSize")]
    return dict(pin=baseline["pin"], generatedModules=modules, binarySha256=digest(candidate),
                originalSha256=digest(reference), exportedFunctions=len(actual), corpora=corpus,
                exhaustive=exhaustive, upstream=run(base/"original",reference,candidate,[1,1027]),
                downstream=compare(zstd,reference,candidate), nativeReplacementAccepted=True,
                wholeLibraryAccepted=False,
                scope="Linux x86-64 host configuration. All 32-bit inputs for the two bound functions. General byte-string and streaming equivalence remains open.")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for key in ("baseline","candidate","zstd"):
        p.add_argument(key,type=lambda x:Path(x).resolve(strict=True))
    args=p.parse_args()
    print(json.dumps(qualify(args.baseline,args.candidate,args.zstd),indent=2))
