"""Score a directory of reviewed standalone first drafts without changing the release."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
from verify import TARGETS, check, run


def score(row, drafts, cache):
    key = row["key"]
    path = drafts / (key + ".rs")
    if not path.is_file():
        return {"target": key, "status": "no_delivery"}
    data = path.read_bytes()
    digest = hashlib.sha256(data).hexdigest()
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        src = work / "kernel.rs"
        src.write_bytes(("#![forbid(unsafe_code)]\npub mod " + row["module"] + " {\n").encode() + data + b"\n}")
        lib = work / "libkernels.rlib"
        try:
            run("rustc", "--edition=2021", "-O", "-C", "panic=abort", "--crate-type=rlib",
                "--crate-name=kernels", src, "-o", lib)
        except subprocess.CalledProcessError:
            return {"target": key, "sha256": digest, "status": "compile_failed"}
        result = check(row, cache, work, lib, False)
    return {"sha256": digest, **result}


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("drafts", type=Path)
    cli.add_argument("cache", type=Path)
    cli.add_argument("--jobs", type=int, default=2)
    args = cli.parse_args()
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        results = list(pool.map(lambda r: score(r, args.drafts, args.cache.resolve()), TARGETS))
    print(json.dumps(results, indent=2))
    raise SystemExit(int(any(r["status"] != "exhaustive_match" for r in results)))
