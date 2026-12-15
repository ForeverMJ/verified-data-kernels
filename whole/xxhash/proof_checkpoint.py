"""Resume independent binary-proof cases from a trusted local directory."""
from functools import partial
import hashlib
from importlib.metadata import version
import json
import os
from pathlib import Path
import sys
from tempfile import NamedTemporaryFile


def cached_case(check, directory, task):
    # The caller verified both ELF hashes before dispatch. The remaining
    # arguments are the full case identity, including mode and buffer state.
    key = json.dumps(task[1:], separators=(",", ":"))
    path = directory / (hashlib.sha256(key.encode()).hexdigest() + ".json")
    try:
        saved = json.loads(path.read_text())
    except FileNotFoundError:
        pass
    else:
        if saved["case"] != key:
            raise ValueError(f"checkpoint case mismatch in {path}")
        return saved["result"]
    result = check(task)
    with NamedTemporaryFile(mode="w", dir=directory, delete=False) as tmp:
        json.dump({"case": key, "result": result}, tmp)
    os.replace(tmp.name, path)
    return result


def resumable(check, root, elf_hashes):
    if not __debug__:
        raise RuntimeError("proofs require Python assertions")
    if root is None:
        return check
    base = Path(__file__).resolve().parent
    sources = [*sorted(base.glob("*.py")), base.parent / "prove_scalars.py"]
    components = [(p.name, hashlib.sha256(p.read_bytes()).hexdigest()) for p in sources]
    packages = {p: version(p) for p in ("angr", "claripy", "pyvex", "z3-solver", "capstone")}
    identity = [Path(sys.argv[0]).name, check.__name__, sys.version, elf_hashes, packages, components]
    digest = hashlib.sha256(json.dumps(identity, sort_keys=True).encode()).hexdigest()
    directory = root / digest
    directory.mkdir(parents=True, exist_ok=True)
    return partial(cached_case, check, directory)
