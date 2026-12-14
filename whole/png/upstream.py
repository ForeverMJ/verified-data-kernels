"""Replay upstream's configured format, gamma, streaming, unknown chunk and image tests."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

parser = argparse.ArgumentParser()
for arg in ("ctest", "build", "original", "candidate", "report"):
    parser.add_argument(arg, type=Path)
opts = parser.parse_args()
ctest, build, original, candidate, report = (p.resolve() for p in vars(opts).values())
suite = json.loads(subprocess.check_output([ctest, "--test-dir", build, "--show-only=json-v1"]))
clients = {"pngtest", "pngvalid", "pnggetset", "pngapngseq", "pngunknown", "pngstest", "pngimage"}
selected = {}
for test in suite["tests"]:
    command = test["command"]
    client = Path(next(arg.split("=", 1)[1] for arg in command if arg.startswith("-DTEST_COMMAND=")))
    if client.name in clients:
        selected[test["name"]] = (client, command)
assert {client.name for client, _ in selected.values()} == clients

def digest(path):
    with path.open("rb") as data:
        return hashlib.file_digest(data, "sha256").hexdigest()

with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    passed = {}
    failures = {}
    for side, lib in (("reference", original), ("candidate", candidate)):
        work = root / side
        work.mkdir()
        (work / "libpng18.so.18").symlink_to(lib)
        env = dict(os.environ, LD_LIBRARY_PATH=str(work))
        for name, (exe, command) in selected.items():
            deps = subprocess.check_output(["ldd", exe], env=env, text=True)
            assert any(r[0]=="libpng18.so.18" and Path(r[2]).resolve()==lib
                       for line in deps.splitlines() if len(r := line.split()) >= 3)
            location = work / name
            location.mkdir()
            with (location / "stdout").open("wb") as stdout, (location / "stderr").open("wb") as stderr:
                run = subprocess.run(command, cwd=location, env=env, stdout=stdout, stderr=stderr)
            if run.returncode:
                failures[side + "/" + name] = (location / "stderr").read_bytes()[-1000:].decode(errors="replace")
            else:
                passed.setdefault(side, []).append(name)
    report.write_text(json.dumps(dict(referenceSha256=digest(original), binarySha256=digest(candidate),
                          passed=passed, failures=failures), indent=2) + "\n")
    if failures:
        raise SystemExit(", ".join(failures))
