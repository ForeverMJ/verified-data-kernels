"""Compare the utf8proc scalar validator and UTF-8 encoder on release binaries."""
import hashlib
import json
from pathlib import Path
import sys

import claripy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from prove_scalars import paths, sat

original, candidate, report = map(Path, sys.argv[1:])
codepoint = claripy.BVS("signed_codepoint", 32, explicit_name=True)
initial = claripy.BVS("initial_destination", 32, explicit_name=True)
destination = 0x60002000

def compare(name, args, signature, width, inputs, **options):
    # SysV leaves the upper half of the int argument register unspecified.
    # Vary those bits independently in the two calls.
    runs = []
    for side, binary in (("c", original), ("rust", candidate)):
        padding = claripy.BVS(side + "_abi_padding", 32, explicit_name=True)
        register = claripy.Concat(padding, args[0])
        runs.append(paths(binary, name, [register, *args[1:]], signature=signature,
                          width=width, inputs=[*inputs, padding], **options))
    reference, generated = runs
    def differs(mask):
        return claripy.Or(*(claripy.And(a, b, x != (y ^ mask))
                            for a, x in reference for b, y in generated))
    assert not sat(differs(0)), name
    assert sat(differs(1)), name
    if options.get("include_write_return"):
        assert sat(differs(1 << initial.size())), name
    return dict(cPaths=len(reference), rustPaths=len(generated), uncoveredInputs="unsat",
                differentResult="unsat", invertedBitControls="sat")

functions = {
    "utf8proc_codepoint_valid": compare("utf8proc_codepoint_valid", [codepoint],
                                        "unsigned char f(unsigned long)", 8, [codepoint]),
    "utf8proc_encode_char": compare("utf8proc_encode_char", [codepoint, destination],
                                    "long f(unsigned long, void *)", 64, [codepoint, initial],
                                    buffer=(destination, initial), write=True, include_write_return=True),
}
report.write_text(json.dumps(dict(
    abi="Linux AMD64 System V",
    originalSha256=hashlib.sha256(original.read_bytes()).hexdigest(),
    candidateSha256=hashlib.sha256(candidate.read_bytes()).hexdigest(),
    inputs="Every signed 32-bit argument and every initial four-byte destination at a fixed valid address.",
    observations="Boolean return for validation; signed length and all four final bytes for encoding.",
    functions=functions,
), indent=2) + "\n")
