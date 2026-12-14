"""Compile the pinned upstream unit suite once and dynamically substitute its provider."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile


def run(source, original, candidate, seeds):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        for name, provider in (("reference", original), ("candidate", candidate)):
            folder = root / name
            folder.mkdir()
            for soname in ("liblz4.so", "liblz4.so.1"):
                (folder / soname).symlink_to(provider.resolve(strict=True))
        client = root / "unittest"
        subprocess.run(["gcc", "-O2", "-I"+str(source/"lib"), "-I"+str(source/"tests/tools"),
                        "-I"+str(source/"programs"), *sorted((source/"tests/unit").glob("*.c")),
                        source/"tests/tools/datagen.c", source/"programs/timefn.c",
                        "-L"+str(root/"reference"), "-llz4", "-o", client], check=True)
        result = {}
        for label in ("reference", "candidate"):
            folder = root / label
            env = dict(os.environ, LD_LIBRARY_PATH=str(folder))
            loaded = subprocess.check_output(["ldd", client], env=env, text=True)
            if not any(str(folder / s) in loaded for s in ("liblz4.so", "liblz4.so.1")):
                raise ValueError("unexpected upstream test provider")
            for seed in seeds:
                test = subprocess.run([client, "-s"+str(seed)], env=env, stdout=subprocess.PIPE,
                                      stderr=subprocess.STDOUT, text=True)
                row = re.search(r'\[==========\] (\d+) tests, (\d+) failed', test.stdout)
                if test.returncode or not row or int(row[2]) or int(row[1]) != 230:
                    raise ValueError((label, seed, test.returncode, test.stdout[-300:],
                                      re.findall(r'\[  FAILED  \] (\S+)', test.stdout)))
                result[f"{label}/{seed}"] = int(row[1])
        return dict(unitTests=result, candidateSha256=hashlib.sha256(candidate.read_bytes()).hexdigest())


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for key in ("source", "original", "candidate"):
        p.add_argument(key, type=Path)
    p.add_argument("--seeds", type=int, nargs="+", default=[1, 1027])
    a = p.parse_args()
    print(json.dumps(run(a.source, a.original, a.candidate, a.seeds), indent=2))
