"""Test the format module inside the pinned libFLAC build using the upstream CLI."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

base, candidate, rustc, cli, report, *extra = (Path(arg).resolve() for arg in sys.argv[1:])
if len(extra) not in (0, 2):
    raise ValueError("optional arguments: METADATA_RS METAFLAC")
ref = base / "original.so"
objects = sorted((base / "build/src/libFLAC/CMakeFiles/FLAC.dir").glob("*.c.o"))
original = next(obj for obj in objects if obj.name == "format.c.o")
objects.remove(original)
def digest(data):
    return hashlib.sha256(data).hexdigest()

with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    archive = root / "format.a"
    subprocess.run([rustc, "--edition=2021", "--crate-type=staticlib", "-O", candidate, "-o", archive], check=True)
    archives = [archive]
    if extra:
        metadata, metaflac = extra
        objects.remove(next(obj for obj in objects if obj.name == "metadata_object.c.o"))
        second = root / "metadata.a"
        subprocess.run([rustc, "--edition=2021", "--crate-type=staticlib", "--crate-name", "flac_metadata",
                        "-O", metadata, "-o", second], check=True)
        archives.insert(0, second)
    soname = "libFLAC.so.14"
    hybrid = root / soname
    exports = subprocess.check_output(["nm", "-D", "--defined-only", "--format=posix", ref], text=True)
    names = {line.split()[0] for line in exports.splitlines()}
    version = root / "exports.map"
    version.write_text("{global:\n" + ";\n".join(sorted(names)) + ";\nlocal: *;};")
    subprocess.run(["cc", "-shared", "-Wl,-z,defs", "-Wl,-soname," + soname,
                    "-Wl,--version-script=" + str(version), *objects, "-Wl,--start-group", *archives, "-Wl,--end-group", "-lm", "-lpthread", "-ldl", "-o", hybrid], check=True)
    actual = subprocess.check_output(["nm", "-D", "--defined-only", "--format=posix", hybrid], text=True)
    def surface(text):
        return {s[0]: (s[1], None if s[1] == "T" else int(s[3], 16)) for s in map(str.split, text.splitlines())}
    assert surface(actual) == surface(exports)
    pcm = b"".join((((i*i + 17*i) ^ (i >> 2)) & 65535).to_bytes(2, "little") for i in range(65536))
    evidence = {}
    edits = {}
    for label, lib in (("reference", ref), ("candidate", hybrid)):
        run = root / label
        run.mkdir()
        (run / soname).symlink_to(lib)
        env = dict(os.environ, LD_LIBRARY_PATH=str(run))
        for client in ([cli, metaflac] if extra else [cli]):
            deps = subprocess.check_output(["ldd", client], env=env, text=True)
            assert any(row[0] == soname and Path(row[2]).resolve() == lib for row in
                       (line.split() for line in deps.splitlines()) if len(row) > 2)
        (run / "audio.raw").write_bytes(pcm)
        for level in (0, 5, 8):
            encoded = run / f"out-{level}.flac"
            subprocess.run([cli, "-s", "-V", f"-{level}", "--force-raw-format", "--endian=little",
                            "--sign=signed", "--channels=2", "--bps=16", "--sample-rate=44100",
                            "-o", encoded, "audio.raw"], cwd=run, env=env, check=True)
            restored = subprocess.check_output([cli, "-sdc", "--force-raw-format", "--endian=little",
                                               "--sign=signed", encoded], cwd=run, env=env)
            assert restored == pcm
            sha = digest(encoded.read_bytes())
            if label == "reference":
                evidence[level] = sha
            else:
                assert sha == evidence[level]
            if extra:
                for command in (["--set-tag=TITLE=Migration"], ["--set-tag=ARTIST=音楽"],
                                ["--remove-tag=TITLE"], ["--add-padding=256"]):
                    subprocess.run([metaflac, *command, encoded], cwd=run, env=env, check=True)
                tags = subprocess.check_output([metaflac, "--export-tags-to=-", encoded], env=env)
                assert "ARTIST=音楽".encode() in tags and b"TITLE=" not in tags
                values = dict(fileSha256=digest(encoded.read_bytes()), tagsSha256=digest(tags))
                if label == "reference":
                    edits[level] = values
                else:
                    assert edits[level] == values
    details = dict(module="format.c")
    if extra:
        details = dict(modules=["format.c","metadata_object.c"], metadataSourceSha256=digest(metadata.read_bytes()),
                       metaflacAfterEdits=edits)
    report.write_text(json.dumps(dict(**details, retainedCObjects=len(objects),
                      sourceSha256=digest(candidate.read_bytes()), referenceSha256=digest(ref.read_bytes()),
                      publicSymbols=len(names), cli="pinned upstream flac", pcmBytes=len(pcm),
                      encodedSha256ByLevel=evidence), indent=2) + "\n")
