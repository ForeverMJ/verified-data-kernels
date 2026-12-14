"""Link six independently built Rust static archives with the pinned zlib ELF versions."""
import argparse
from pathlib import Path
import subprocess
import tempfile


def exports(binary):
    rows = subprocess.check_output(["nm","-D","--defined-only","--format=posix",binary],text=True).splitlines()
    return {name:(kind, int(rest[1],16) if kind in ("D","R","B") else None)
            for name,kind,*rest in (row.split() for row in rows)}


def link(baseline, archives, destination):
    original = exports(baseline/"original.so")
    names = sorted(name.split("@")[0] for name,(kind,_) in original.items() if kind != "A")
    assert len(names) == 97
    with tempfile.TemporaryDirectory() as tmp:
        work=Path(tmp)
        public=work/"public"
        public.write_text("\n".join(names)+"\n")
        combined=work/"combined.o"
        subprocess.run(["ld","-r",*[f"--undefined={name}" for name in names],
                        "--start-group",*archives,"--end-group","-o",combined],check=True)
        localized=work/"local.o"
        subprocess.run(["objcopy","--keep-global-symbols="+str(public),combined,localized],check=True)
        library=work/"libz.so.1"
        subprocess.run(["gcc","-shared","-Wl,-z,defs","-Wl,-soname,libz.so.1",
                        "-Wl,--version-script="+str(baseline/"original/zlib.map"),
                        localized,"-ldl","-lm","-lpthread","-o",library],check=True)
        actual=exports(library)
        if actual!=original:
            raise ValueError({s:(original.get(s),actual.get(s)) for s in original.keys()|actual.keys()
                              if original.get(s)!=actual.get(s)})
        destination.write_bytes(library.read_bytes())


if __name__ == "__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("baseline",type=Path)
    p.add_argument("destination",type=Path)
    p.add_argument("archives",nargs="+",type=Path)
    args=p.parse_args()
    link(args.baseline,args.archives,args.destination)
