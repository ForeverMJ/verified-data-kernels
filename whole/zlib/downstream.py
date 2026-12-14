"""Run one pinned libpng pngtest executable against both zlib providers."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def compare(png, zlib, candidate):
    pngpin=json.loads((png/"baseline.json").read_text())
    assert pngpin["pin"]=="0fdef309cc33a24081943c2ae4096950426e0216"
    assert digest(png/"original.so")==pngpin["sha256"]
    reference=zlib/"original.so"
    assert digest(reference)==json.loads((zlib/"baseline.json").read_text())["sha256"]
    source=png/"original"
    with tempfile.TemporaryDirectory() as tmp:
        root=Path(tmp)
        inc=root/"include"
        inc.mkdir()
        shutil.copyfile(source/"pnglibconf.h.prebuilt",inc/"pnglibconf.h")
        for h in ("png.h","pngconf.h"):
            shutil.copyfile(source/h,inc/h)
        pngsoname="libpng18.so.18"
        (root/pngsoname).symlink_to(png/"original.so")
        (root/"libz.so.1").symlink_to(reference)
        exe=root/"pngtest"
        subprocess.run(["gcc","-O2","-I"+str(inc),"-I"+str(zlib/"original"),source/"pngtest.c",
                        png/"original.so",reference,"-Wl,-rpath-link,"+str(root),"-lm","-o",exe],check=True)
        expected={}
        for mode,lib in (("reference",reference),("candidate",candidate)):
            run=root/mode
            run.mkdir()
            (run/pngsoname).symlink_to(png/"original.so")
            (run/"libz.so.1").symlink_to(lib)
            env=dict(os.environ,LD_LIBRARY_PATH=str(run))
            loaded=subprocess.check_output(["ldd",exe],env=env,text=True)
            for name,path in ((pngsoname,png/"original.so"),("libz.so.1",lib)):
                assert any(line.split()[0]==name and Path(line.split()[2]).resolve()==path.resolve()
                           for line in loaded.splitlines() if "=>" in line)
            rows={}
            for filename in ("pngtest.png","pngbar.png","pngnow.png"):
                output=run/("out-"+filename)
                check=subprocess.run([exe,source/filename,output],cwd=run,env=env,
                                     stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
                if check.returncode or "libpng passes test" not in check.stdout or not output.is_file():
                    raise ValueError((filename,check.returncode,check.stdout[-1200:]))
                rows[filename]=dict(outputBytes=output.stat().st_size,sha256=digest(output))
            if mode=="reference": expected=rows
            elif rows!=expected: raise ValueError((expected,rows))
        return dict(client="libpng pngtest",pin=pngpin["pin"],linkedLibpngSha256=pngpin["sha256"],
                    referenceSha256=digest(reference),candidateSha256=digest(candidate),images=expected)


if __name__=="__main__":
    print(json.dumps(compare(*(Path(a).resolve(strict=True) for a in sys.argv[1:])),indent=2))
