"""Compose both compiled UTF-8 encoding loops with full UTF-32 normalization."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from prove_composition_tables import run as normalize
from prove_marker_bytes import check as marker
from prove_plain_bytes import verify as scalar


def check(original,candidate,evidence):
    with TemporaryDirectory() as tmp:
        receipts = {}
        def match(name,report):
            path=evidence/(name+".json")
            assert report == json.loads(path.read_bytes()), name
            receipts[name]=hashlib.sha256(path.read_bytes()).hexdigest()

        match("composition-tables",normalize(original,candidate))
        for name,script,binary in (("rust-reencode-step","prove_rust_reencode.py",candidate),
                                  ("reencode-bounds","prove_reencode_bounds.py",original)):
            fresh=Path(tmp)/(name+".json")
            subprocess.run([sys.executable,Path(__file__).with_name(script),binary,fresh],check=True)
            match(name,json.loads(fresh.read_bytes()))
        modes=marker(original,candidate,evidence)
        match("marker-bytes",modes)
        return dict(sha256=modes["sha256"],reportSha256=receipts,scalarEncoderPaths=scalar(original),
                    result="Equal signed return, output bytes, terminator when written and remaining caller "
                           "buffer for utf8proc_reencode in plain and CHARBOUND modes, across all option bits.",
                    domain="Pinned Linux AMD64 releases with local ELF binding, private stack and valid aligned "
                           "nonwrapping in-place storage. For nonnegative n, 4*n+1 bytes fit a representable "
                           "allocation. For negative length a writable terminator byte is needed if normalization "
                           "returns zero. Inherits normalization's pinned instruction-summary assumptions.")


if __name__ == "__main__":
    if not __debug__: raise RuntimeError("checks require assertions")
    p=argparse.ArgumentParser()
    for n in ("original","candidate","evidence","report"): p.add_argument(n,type=Path)
    a=p.parse_args()
    a.report.write_text(json.dumps(check(a.original,a.candidate,a.evidence),indent=2)+"\n")
