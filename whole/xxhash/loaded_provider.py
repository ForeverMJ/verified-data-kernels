"""Check the loader resolves the intended candidate or reference shared object."""
from pathlib import Path
import subprocess


def verify_loaded(executable, provider):
    listing = subprocess.check_output(["ldd", str(executable)], text=True)
    libraries = []
    for row in listing.splitlines():
        fields = row.strip().split("=>")[-1].strip().split()
        if fields and fields[0].startswith("/"):
            libraries.append(Path(fields[0]))
    if not any(path.samefile(provider) for path in libraries):
        raise ValueError(f"{executable} did not load {provider}: {listing}")
