"""Reconstruct the FP16 ledger receipt from the published Boulder Git objects."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess


REVISION = "136c9287de326ff65b32deda3c3b75a92610f175"


def audit(repo):
    def git(*args):
        return subprocess.check_output(["git", "-C", repo, *args])

    def record(name):
        return json.loads(git("show", f"{REVISION}:evidence/boulder-fp16/{name}.json"))

    gate, worker, report, negative, result = map(record, ("gate", "worker", "report", "negative", "result"))
    main = gate["main"]
    assert gate["verdict"] == "merged"
    assert worker["pure"] and worker["model"] == "openai/gpt-6.2-sol"
    assert worker["exit"] == 0 and not worker["timedOut"] and "step_finish" in worker["events"]
    assert result["stoppedBecause"] == "goal"
    assert git("diff", "--name-status", worker["seed"], main).decode().splitlines() == ["A\tsrc/lib.rs"]
    source = git("show", main + ":src/lib.rs")
    assert source == git("show", gate["candidate"] + ":src/lib.rs")
    assert hashlib.sha256(source).hexdigest() == gate["sourceSha256"]
    assert negative["verdict"] == "blocked" and negative["observedTestFailure"]
    assert negative["before"] == negative["after"] == main
    bitcasts = {"fp32_from_bits", "fp32_to_bits", "fp64_from_bits", "fp64_to_bits"}
    conversions = {f"fp16_{mode}_{op}" for mode in ("ieee", "alt")
                   for op in ("from_fp32_value", "to_fp32_bits", "to_fp32_value")}
    assert set(report["functions"]) == bitcasts | conversions
    assert set(report["bitcasts"]) == bitcasts
    for name in bitcasts:
        assert report["bitcasts"][name]["bits"] == int(name[2:4])
    for name in ("portable", "native", "intrinsic"):
        profile = report["profiles"][name]
        assert profile["widen_inputs_per_function"] == 2**16 and profile["widen_functions"] == 4
        assert profile["ieee_narrow_inputs"] == 2**32
    assert report["profiles"]["portable"]["alt_narrow_inputs"] == 2**32
    tests, consumer = report["upstream_tests"], report["nnpack"]
    assert tests["passed"] == 66 and tests["disabled"] == 0
    assert consumer["pin"] == "70a77f485e8b934224f3a79efd8edcd84cd377b8"
    assert (consumer["calls"], consumer["outputs"], consumer["equal_bytes"]) == (64, 828, 3312)
    return dict(pin=report["upstream"], candidate=main, sourceSha256=gate["sourceSha256"],
                evidence=f"https://github.com/ForeverMJ/fp16-port/tree/{REVISION}/evidence/boulder-fp16",
                workerModel=worker["model"], functions=sorted(report["functions"]),
                upstreamTests=tests["passed"], downstream=consumer,
                scope="Pinned Linux AMD64 host conversions, round-to-nearest-even, returned bits. "
                      "Specified signed-zero results for two inputs where the C leading-zero operation "
                      "is undefined. Excludes floating-point exception flags and other target ABIs.")


if __name__ == "__main__":
    if not __debug__: raise RuntimeError("checks require assertions")
    cli = argparse.ArgumentParser()
    cli.add_argument("repo", type=Path)
    cli.add_argument("output", type=Path)
    args = cli.parse_args()
    args.output.write_text(json.dumps(audit(args.repo), indent=2) + "\n")
