"""Run pinned dr_libs WAV decoding and seeking tests against an external provider."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import wave


def qualify(source, provider, sample, includes):
    with tempfile.TemporaryDirectory() as temp:
        work = Path(temp)
        shutil.copytree(source / "tests", work / "tests")
        for entry in ["external", "dr_wav.h", "dr_flac.h", "dr_mp3.h"]:
            (work / entry).symlink_to(source / entry)
        adapter = work / "tests/dr_libs_test_wav.c"
        marker = "#define DR_WAV_IMPLEMENTATION\n"
        content = adapter.read_text()
        if content.count(marker) != 1:
            raise ValueError("expected the upstream WAV implementation switch")
        adapter.write_text(content.replace(marker, ""))
        binary = work / "upstream"
        subprocess.run(["gcc", "-O2", *["-I" + path for path in includes],
                        work / "tests/dr_libs_test.c", provider,
                        "-l:libsndfile.so.1", "-l:libFLAC.so.12", "-l:libmpg123.so.0",
                        "-lm", "-o", binary], check=True)
        imports = subprocess.check_output(["nm", "-u", binary], text=True).split()
        if "drwav_read_pcm_frames_s16" not in imports:
            raise ValueError("test program must use the external WAV decoder")
        loaded = subprocess.check_output(["ldd", binary], text=True)
        resolved = [Path(word).resolve() for line in loaded.splitlines()
                    for word in line.split() if word.startswith("/")]
        if provider.resolve() not in resolved:
            raise ValueError("upstream executable did not load the tested WAV provider")
        corpus = work / "wav"
        corpus.mkdir()
        shutil.copyfile(sample, corpus / "speech.wav")
        for channels in (1, 2):
            for width in (1, 2, 3, 4):
                with wave.open(str(corpus / f"pcm-{channels}-{width}.wav"), "wb") as wav:
                    wav.setparams((channels, width, 16000, 0, "NONE", "not compressed"))
                    wav.writeframes(bytes((i * 71) % 256 for i in range(8193 * channels * width)))
        generator = work / "formats"
        subprocess.run(["gcc", *["-I" + path for path in includes],
                        Path(__file__).with_name("formats.c").resolve(), "-l:libsndfile.so.1",
                        "-o", generator], check=True)
        subprocess.run([generator], cwd=corpus, check=True)
        run = subprocess.run([binary, corpus], cwd=work, text=True, stdout=subprocess.PIPE,
                             stderr=subprocess.STDOUT)
        output = run.stdout
        if run.returncode:
            raise ValueError(output)
        for path in corpus.iterdir():
            if output.count(str(path)) != 2:
                raise ValueError(f"missing decoding or seeking pass for {path.name}")
        if "Decoding: 0 failed" not in output or "Seeking:  0 failed" not in output:
            raise ValueError(output)
        return {"upstream": "dr_libs_test", "providerSha256": hashlib.sha256(provider.read_bytes()).hexdigest(),
                "wavFiles": len(list(corpus.iterdir())), "decodingFailures": 0, "seekingFailures": 0}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("source", "provider", "speech"):
        parser.add_argument(name, type=lambda p: Path(p).resolve(strict=True))
    parser.add_argument("-I", dest="includes", action="append", default=[])
    args = parser.parse_args()
    print(json.dumps(qualify(args.source, args.provider, args.speech, args.includes)))
