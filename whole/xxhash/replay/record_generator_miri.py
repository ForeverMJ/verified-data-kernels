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


def classify(code, log, done=DONE):
    lines = log.splitlines()
    if START not in lines:
        return "control-or-setup-failed"
    overlap = lines[lines.index(START)+1:]
    if code == 0 and done in overlap:
        return "passed"
    if code and any(line.startswith("error: Undefined Behavior:") for line in overlap):
        return "undefined-behavior-during-overlap"
    return "overlap-check-incomplete"


def run(out, source, state_input=False):
    # Both models must execute the bytes named by the receipt, even when a
    # migration worker replaces its candidate between the two invocations.
    with TemporaryDirectory() as directory:
        snapshot = Path(directory) / "provider.rs"
        snapshot.write_bytes(source.read_bytes())
        return check_snapshot(out, snapshot, state_input)


def check_snapshot(out, source, state_input):
    def digest(path):
        return hashlib.sha256(path.read_bytes()).hexdigest()
    harness = HERE / ("state_input_miri.rs" if state_input else "generator_alias_miri.rs")
    done = "xxhash: classic state-backed updates and digests verified" if state_input else DONE
    report_name = "state-input-miri.json" if state_input else "generator-miri.json"
    report = dict(sourceSha256=digest(source), harnessSha256=digest(harness),
                  modes={})
    for mode, flags in (("stacked", ""), ("tree", "-Zmiri-tree-borrows")):
        result = subprocess.run(["bash", HERE/"run_generator_miri.sh", source, harness],
                                env=dict(os.environ, MIRIFLAGS=flags),
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        path = out / (mode+".log")
        path.write_bytes(result.stdout)
        log = result.stdout.decode(errors="replace")
        status = classify(result.returncode, log, done)
        (out/(mode+".status")).write_text(status+"\n")
        report["modes"][mode] = dict(status=status, exitCode=result.returncode, miriFlags=flags,
                                    logSha256=digest(path),
                                    diagnostic=next((s for s in log.splitlines()
                                                     if s.startswith("error:")), None))
    tmp = out / (report_name + ".partial")
    tmp.write_text(json.dumps(report, indent=2)+"\n")
    tmp.replace(out/report_name)
    return all(row["status"] == "passed" for row in report["modes"].values())


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("output_directory", type=Path)
    parser.add_argument("--candidate", type=Path,
                        default=HERE / "../../results/libraries/xxhash/src/lib.rs")
    parser.add_argument("--state-input", action="store_true")
    args = parser.parse_args()
    args.output_directory.mkdir(parents=True, exist_ok=True)
    raise SystemExit(0 if run(args.output_directory, args.candidate, args.state_input) else 1)
