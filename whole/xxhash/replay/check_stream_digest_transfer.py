"""Verify that both repaired streaming digest entries retain the prior proof paths."""
import argparse
import json
from pathlib import Path

from check_digest_partition import dispatch, verify
from check_stream_update_transfer import CONSUME, sha, signature

FUNCTIONS = ("XXH3_64bits_digest", "XXH3_128bits_digest", CONSUME,
             "_ZN6xxhash10digest_acc17hcd7464194118058cE", "_ZN6xxhash6merge317hfc01b1c004d33625E",
             "_ZN6xxhash7long12817hb864f0fd0896d54eE", "_ZN6xxhash7short6417h0ad25d1499720375E",
             "_ZN6xxhash8short12817h48570200430a48bbE", "_ZN6xxhash5mix1617h448a06b66f6793b3E",
             "_ZN6xxhash5mix3217hff72bd2a7e5d2257E")


def check(original, prior, repaired, evidence):
    partition = evidence / "release-digest-partition.json"
    record = json.loads(partition.read_text())
    assert verify(evidence, {"c": original, "rust": prior}) == record
    hashes = {"prior": sha(prior.read_bytes()), "repaired": sha(repaired.read_bytes())}
    assert json.loads((evidence / "repaired-leaves.json").read_text())["sha256"] == hashes
    old, new = [signature(path, FUNCTIONS) for path in (prior, repaired)]
    assert old == new
    return dict(originalSha256=record["images"]["c"], priorSha256=hashes["prior"], repairedSha256=hashes["repaired"],
                priorPartition=partition.name, partitionSha256=sha(partition.read_bytes()),
                repairedDispatch=dispatch(repaired, True), functions={n:len(new[n]) for n in FUNCTIONS},
                scope=record["scope"], result="Both public digest returns retain the six prior proofs on their "
                "returning input domains, including the short path after counter wrap. Assumes provider-local bindings, "
                "ordinary stable caller memory separate from private frames and standard memcpy.")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("checks require assertions")
    p = argparse.ArgumentParser()
    for name in ("original", "prior", "repaired", "evidence", "report"):
        p.add_argument(name, type=Path)
    a = p.parse_args()
    a.report.write_text(json.dumps(check(a.original, a.prior, a.repaired, a.evidence), indent=2)+"\n")
