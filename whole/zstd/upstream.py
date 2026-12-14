"""Run pinned upstream CLI tests against a verified dynamic-library mapping."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

src, cli, datagen, original, candidate, report = (Path(p).resolve() for p in sys.argv[1:])
suite = src / "tests/cli-tests"
tests = ["compression/basic.sh", "compression/compress-literals.sh", "compression/multiple-files.sh",
         "compression/stream-size.sh", "compression/row-match-finder.sh", "compression/patch-from.sh",
         "compression/multi-threaded.sh", "dictionaries/golden.sh", "determinism/basic.sh",
         "determinism/reuse.sh", "determinism/multithread.sh"]

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

results = {}
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    for side, lib in (("reference", original), ("candidate", candidate)):
        work = root / side
        work.mkdir()
        (work / "libzstd.so.1").symlink_to(lib)
        cases = work / "cli-tests"
        shutil.copytree(suite, cases, symlinks=True, ignore=shutil.ignore_patterns("scratch", "__pycache__"))
        env = dict(os.environ, LD_LIBRARY_PATH=str(work))
        deps = subprocess.check_output(["ldd", cli], env=env, text=True)
        assert any(r[0]=="libzstd.so.1" and Path(r[2]).resolve()==lib
                   for line in deps.splitlines() if len(r := line.split()) >= 3)
        run = subprocess.run([sys.executable,suite/"run.py","--test-dir",cases,"--zstd",cli,
                              "--datagen",datagen,*tests], env=env, cwd=work,
                             stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
        results[side] = dict(exit=run.returncode, log=run.stdout.replace(str(work), ".")
                             .replace(str(src), "upstream").strip().splitlines()[-70:])
    report.write_text(json.dumps(dict(cliSha256=digest(cli),referenceSha256=digest(original),
                     candidateSha256=digest(candidate),tests=tests,results=results),indent=2)+"\n")
    if any(side["exit"] for side in results.values()):
        raise SystemExit("Upstream CLI tests failed; see " + str(report))
