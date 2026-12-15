"""Verify a complete native Zstandard build and bounded-domain binary equivalence."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from build import module_names
from check_bufferless import compare as compare_bufferless
from check_concatenated_frames import compare as compare_concatenated
from check_skippable import compare as compare_skippable
from check_header_sizes import compare as compare_header_sizes
from check_periodic_frames import compare as compare_periodic_frames

here=Path(__file__).resolve().parent
cli=argparse.ArgumentParser()
for name in ("baseline","rustc","replay","report"):
    cli.add_argument(name,type=Path)
args=cli.parse_args()
def read(path):
    return json.loads(path.read_text())
def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

inventory=read(here.parent/"inventory/zstd.json")
ref=args.baseline/"original.so"
assert digest(ref)==inventory["sha256"]
integration=read(args.replay/"integration.json")
passed=read(args.replay/"passed.json")
assert integration["retainedCObjects"]==0 and len(integration["replacedCObjects"])==31
assert passed["allConfiguredObjectsReplaced"] and integration["publicFunctions"]==186
split="encode" not in integration["rustSources"]
assert not integration.get("retainedEncoderSlices")
assert set(integration["rustSources"])==set(module_names(split)) and integration["rustSources"]==passed["rustSources"]
assert integration["originalSha256"]==integration["upstreamCLI"]["referenceSha256"]==digest(ref)
assert integration["dictionaryRoundTrips"]==15 and integration["streamedFrames"]==6
assert integration["libarchive"]["archiveEntries"]==4 and len(integration["libarchive"]["tarZstdDigests"])==3
assert integration["dictionaryTraining"]["methods"]==6 and integration["externalSequences"]["cases"]==6
assert len(integration["upstreamCLI"]["tests"])==11
assert all(integration["upstreamCLI"]["results"][side]["exit"]==0 for side in ("reference","candidate"))
with tempfile.TemporaryDirectory() as tmp:
    root=Path(tmp)
    lib=root/"libzstd.so.1"
    subprocess.run([sys.executable,here/"build.py",args.rustc,lib,*(["--split-encoder"] if split else [])],check=True)
    assert integration["binarySha256"]==passed["binarySha256"]==integration["upstreamCLI"]["candidateSha256"]==digest(lib)
    proofs={}
    for name,script,flags in (("blockHeader",here/"prove_block_header.py",[]),("decoderQueries",here/"prove_decoder_queries.py",[]),("skippableReader",here/"prove_skippable_reader.py",[]),("skippableErrors",here/"prove_skippable_errors.py",[]),("headerSize",here/"prove_header_size.py",[]),("frameMagic",here/"prove_frame_magic.py",[]),("metadata",here/"prove_metadata.py",[]),("common",here/"prove_common.py",[]),("ddict",here/"prove_ddict.py",[]),
                              ("hash",here.parent/"xxhash/prove.py",["--zstd"]),
                              ("sizes",here/"prove_sizes.py",["--encoder"])):
        dest=root/(name+".json")
        subprocess.run([sys.executable,script,ref,lib,dest,*flags],check=True)
        proof=read(dest)
        assert proof["candidateSha256"]==digest(lib)
        proofs[name]=proof
    trace=root/"trace-decoder"
    subprocess.run(["cc","-O2","-std=gnu11","-rdynamic","-I"+str(args.baseline/"original/lib"),
                    here/"trace_decoder.c","-ldl","-o",trace],check=True)
    trace_cases=[int(subprocess.check_output([trace,image.resolve()])) for image in (ref,lib)]
    assert trace_cases==[14,14]
    frame_test=root/"short-frames"
    subprocess.run(["cc","-O2","-I"+str(args.baseline/"original/lib"),here/"short_frames.c",
                    "-ldl","-o",frame_test],check=True)
    cases,frame_bytes=map(int,subprocess.check_output([frame_test,ref,lib],text=True).split())
    assert cases==28*(1+256+65536) and frame_bytes>cases
    short_frames=dict(lengths=[0,1,2],levels=[-5,22],cases=cases,comparedFrameBytes=frame_bytes,
                      observations="complete encoded frames, both cross-decoded payloads")
    exhaustive=root/"bounds.json"
    subprocess.run([sys.executable,here/"check_bounds.py",args.baseline,lib,exhaustive],check=True)
    bounds=read(exhaustive)
    assert bounds["candidateSha256"]==digest(lib) and bounds["parameterIDsPerFunction"]==1<<32
    args.report.write_text(json.dumps(dict(pin=inventory["pin"],generatedModules=integration["rustSources"],
                 binarySha256=digest(lib),originalSha256=digest(ref),nativeReplacementAccepted=True,
                 wholeLibraryAccepted=False,integration=integration,proofs=proofs,parameterBounds=bounds,shortFrames=short_frames,
                 decoderTraceCasesPerProvider=trace_cases[0], bufferless=compare_bufferless(ref,lib), concatenatedFrames=compare_concatenated(ref,lib),
                 skippableFrames=compare_skippable(ref,lib), headerSizes=compare_header_sizes(ref,lib), periodicFrames=compare_periodic_frames(ref,lib)),indent=2)+"\n")
