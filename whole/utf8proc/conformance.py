"""Check the three official Unicode 18.0 data-driven programs against a supplied provider."""
import argparse
import hashlib
from pathlib import Path
import re
import subprocess
import tempfile

HASHES = {
    "NormalizationTest.txt": "25a50d816764b04abfb4a646d3eb2b2a803284c3873d9a06757b94fe4513dde3",
    "GraphemeBreakTest.txt": "b0cf047ee94485bbdc846de2b902f5f8a815f6b674f9d04223cddadd91c9df31",
    "DerivedCoreProperties.txt": "09c928886a178fcafd93c29e4bd59073a058e5a100b716d425cb563ab50f68c9",
}

def check_loader(executable, provider):
    listing = subprocess.check_output(["ldd", executable], text=True)
    paths = [line.split("=>",1)[1].split()[0] for line in listing.splitlines()
             if line.strip().startswith("libutf8proc.so") and "=>" in line]
    # With a provider lacking SONAME the executable can record an absolute
    # DT_NEEDED path, which ldd prints directly.
    paths.extend(line.strip().split()[0] for line in listing.splitlines()
                 if line.strip().startswith("/") and Path(line.strip().split()[0]).name.startswith("libutf8proc.so"))
    if len(paths) != 1 or Path(paths[0]).resolve() != provider.resolve():
        raise ValueError(f"{executable} resolved utf8proc to {paths}")

def verify(src, data, provider):
    for name,digest in HASHES.items():
        if hashlib.sha256((data/name).read_bytes()).hexdigest()!=digest:
            raise ValueError(name+" differs from pinned official file")
    with tempfile.TemporaryDirectory() as tmp:
        work=Path(tmp)
        props=(data/"DerivedCoreProperties.txt").read_text()
        for name in ["Lowercase","Uppercase"]:
            match=re.search(r"# Derived Property: "+name+r".*?# Total code points:",props,re.S)
            if not match: raise ValueError(name)
            (work/(name+".txt")).write_text(match[0])
        for name,args in [("normtest",[data/"NormalizationTest.txt"]),("graphemetest",[data/"GraphemeBreakTest.txt"]),("iscase",[work/"Lowercase.txt",work/"Uppercase.txt"])]:
            subprocess.run(["gcc","-O2","-I"+str(src),src/"test"/(name+".c"),src/"test/tests.c",provider,"-Wl,-rpath,"+str(provider.parent),"-o",work/name],check=True)
            check_loader(work/name,provider)
            subprocess.run([work/name,*args],check=True,cwd=work)

if __name__=="__main__":
    cli=argparse.ArgumentParser()
    for arg in ["src","data","provider"]: cli.add_argument(arg,type=Path)
    a=cli.parse_args()
    verify(a.src.resolve(),a.data.resolve(),a.provider.resolve())
