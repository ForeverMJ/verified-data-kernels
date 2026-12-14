"""Build a Linux replacement from four independent Boulder-generated Rust crates."""
import argparse
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent


def assemble(rustc, sources, output):
    with tempfile.TemporaryDirectory() as folder:
        work = Path(folder)
        archives = []
        symbols = set()
        for name, source in zip(("block", "hc", "frame", "hash"), sources):
            names = (HERE / f"{name}-symbols.txt").read_text().split()
            if symbols.intersection(names):
                raise ValueError("overlapping LZ4 modules")
            symbols.update(names)
            archive = work / f"lib{name}.a"
            subprocess.run([rustc, "--crate-name", f"boulder_lz4_{name}", "--edition=2021",
                            "-O", "--crate-type=staticlib", "-C", "panic=abort",
                            "-C", "relocation-model=pic", "--remap-path-prefix",
                            f"{source.resolve().parent}=/boulder/{name}", source.resolve(), "-o", archive], check=True)
            archives.append(archive)
        exports = work / "exports"
        exports.write_text("{ global: " + "; ".join(sorted(symbols)) + "; local: *; };\n")
        candidate = work / "liblz4.so"
        subprocess.run(["gcc", "-shared", "-Wl,-z,defs", "-Wl,-soname,liblz4.so.1",
                        f"-Wl,--version-script={exports}", *[f"-Wl,-u,{s}" for s in sorted(symbols)],
                        "-Wl,--start-group", *archives, "-Wl,--end-group", "-lm", "-ldl",
                        "-lpthread", "-o", candidate], check=True)
        rows = subprocess.check_output(["nm", "-D", "--defined-only", "--format=posix", candidate], text=True)
        actual = {row.split()[0] for row in rows.splitlines()}
        if actual != symbols or len(symbols) != 149:
            raise ValueError(f"export difference {actual.symmetric_difference(symbols)}")
        output.write_bytes(candidate.read_bytes())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rustc")
    for arg in ("block", "hc", "frame", "hash", "output"):
        parser.add_argument(arg, type=Path)
    opts = parser.parse_args()
    assemble(opts.rustc, [opts.block, opts.hc, opts.frame, opts.hash], opts.output)
