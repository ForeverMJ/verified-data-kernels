"""Replay upstream and netCDF checks on the exact Cargo release used in proofs."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from conformance import verify


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def replay(runtime, report):
    here = Path(__file__).resolve().parent
    base = runtime / "baselines/utf8proc"
    cache = runtime / "upstreams/utf8proc"
    candidate = runtime / "packaged/release/libutf8proc.so"
    downstream = runtime / "netcdf"
    inventory = here.parent / "inventory/utf8proc.json"
    proof = json.loads((here.parent / "results/libraries/utf8proc/evidence/cargo-release-proof.json").read_bytes())
    pin = json.loads(inventory.read_bytes())["pin"]
    def revision(path):
        return subprocess.check_output(["git","-C",path,"rev-parse","HEAD"],text=True).strip()
    if digest(base / "original.so") != proof["sourceSha256"]:
        raise ValueError("baseline differs from the frozen profile")
    if digest(candidate) != proof["candidateSha256"]:
        raise ValueError("candidate differs from the release proof")
    downstream_pin = revision(downstream)
    if downstream_pin != "3a6b1debf1557f07b606ce3653e44f0d711203be":
        raise ValueError("downstream revision differs")

    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        source = work / "source"
        source.mkdir()
        archive = subprocess.check_output(["git","-C",cache,"archive",pin,"test","utf8proc.h"])
        subprocess.run(["tar","-xf","-","-C",source],input=archive,check=True)
        # The dynamic loader searches by SONAME even when gcc receives an
        # absolute library filename. Supply both names in the test directory.
        provider = work / "libutf8proc.so"
        provider.symlink_to(candidate)
        (work / "libutf8proc.so.3").symlink_to(candidate)
        env = dict(os.environ, LD_LIBRARY_PATH=str(work))
        output = subprocess.check_output([sys.executable,here/"gate.py",inventory,source],
                                         cwd=work,env=env,text=True)
        gate = json.loads(output)
        data_report = work / "data-exports.json"
        subprocess.run([sys.executable,here.parent/"compare_data_exports.py",inventory,
                        base/"original.so",candidate,data_report,"--require-matching-permissions"],
                       check=True)
        data = json.loads(data_report.read_text())
        assert data["sha256"] == {"original": proof["sourceSha256"], "candidate": proof["candidateSha256"]}

        callbacks = work / "decompose-callbacks"
        subprocess.run(["cc","-std=gnu11","-O2","-I"+str(source),here/"decompose_callbacks.c",
                        "-ldl","-o",callbacks],check=True)
        callback_cases = json.loads(subprocess.check_output([callbacks,base/"original.so",candidate]))
        verify(source,runtime/"unicode-conformance",provider)
        subprocess.run(["bash",here/"downstream.sh",downstream,runtime/"netcdf-build",provider,
                        work/"client"],env=env,check=True)
        dataset = work / "client/replacement/tst_utf8.nc"
        result = dict(pin=pin, originalSha256=proof["sourceSha256"], candidateSha256=digest(candidate),
                      decompositionCallbacks=callback_cases, nativeGate=gate, dataPermissions=data["referencePermissions"], unicodePrograms=["normtest","graphemetest","iscase"],
                      downstream=dict(revision=downstream_pin,test="ncdump/tst_utf8.c",
                                      bytes=dataset.stat().st_size,sha256=digest(dataset)))
    report.write_text(json.dumps(result,indent=2)+"\n")


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    for key in ("runtime","report"):
        cli.add_argument(key,type=Path)
    a = cli.parse_args()
    replay(a.runtime.resolve(),a.report)
