"""Run both Miri alias models and record which phase reached a diagnostic."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
START = "xxhash: disjoint control returned; starting overlapping call"
DONE = "xxhash: overlapping result and untouched bytes verified"


def classify(code, log):
    lines = log.splitlines()
    if START not in lines:
        return "control-or-setup-failed"
    overlap = lines[lines.index(START)+1:]
    if code == 0 and DONE in overlap:
        return "passed"
    if code and any(line.startswith("error: Undefined Behavior:") for line in overlap):
        return "undefined-behavior-during-overlap"
    return "overlap-check-incomplete"


def run(out, source):
    # Both models must execute the bytes named by the receipt, even when a
    # migration worker replaces its candidate between the two invocations.
    with TemporaryDirectory() as directory:
        snapshot = Path(directory) / "provider.rs"
        snapshot.write_bytes(source.read_bytes())
        return check_snapshot(out, snapshot)


def check_snapshot(out, source):
    def digest(path):
        return hashlib.sha256(path.read_bytes()).hexdigest()
    report = dict(sourceSha256=digest(source), harnessSha256=digest(HERE/"generator_alias_miri.rs"),
                  modes={})
    for mode, flags in (("stacked", ""), ("tree", "-Zmiri-tree-borrows")):
        result = subprocess.run(["bash", HERE/"run_generator_miri.sh", source],
                                env=dict(os.environ, MIRIFLAGS=flags),
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        path = out / (mode+".log")
        path.write_bytes(result.stdout)
        log = result.stdout.decode(errors="replace")
        status = classify(result.returncode, log)
        (out/(mode+".status")).write_text(status+"\n")
        report["modes"][mode] = dict(status=status, exitCode=result.returncode, miriFlags=flags,
                                    logSha256=digest(path),
                                    diagnostic=next((s for s in log.splitlines()
                                                     if s.startswith("error:")), None))
    tmp = out / "generator-miri.json.partial"
    tmp.write_text(json.dumps(report, indent=2)+"\n")
    tmp.replace(out/"generator-miri.json")
    return all(row["status"] == "passed" for row in report["modes"].values())


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("output_directory", type=Path)
    parser.add_argument("--candidate", type=Path,
                        default=HERE / "../../results/libraries/xxhash/src/lib.rs")
    args = parser.parse_args()
    args.output_directory.mkdir(parents=True, exist_ok=True)
    raise SystemExit(0 if run(args.output_directory, args.candidate) else 1)
