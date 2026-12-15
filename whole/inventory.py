"""Match host declarations against actual exports to track remaining ABI work."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import tempfile

HEADERS = {
 "lz4":("lib",["lz4.h","lz4frame.h","lz4hc.h","lz4file.h"]),
 "xxhash":(".",["xxhash.h"]),
 "deflate":(".",["zlib.h"]),
 "utf8proc":(".",["utf8proc.h"]),
 "alaw":(".",["dr_wav.h"]),
 "flac":("include",["FLAC/all.h"]),
 "stb":(".",["stb_image.h"]),
 "png":(".",["png.h"]),
 "zstd":("lib",["zstd.h","zdict.h","zstd_errors.h"]),
}

def declarations(work, sub, headers, exports, defines=()):
    includes="".join(f'#include "{h}"\n' for h in headers)
    with tempfile.TemporaryDirectory() as tmp:
        decl=Path(tmp)/"decl"
        subprocess.run(["gcc","-std=gnu11","-D_LARGEFILE64_SOURCE",*defines,"-I"+str(work/"build"),
                        "-I"+str(work/"original"/sub),"-aux-info",decl,"-o",Path(tmp)/"api.o",
                        "-c","-x","c","-"],input=includes,text=True,check=True)
        funcs={}
        for line in decl.read_text().splitlines():
            match=re.search(r'\*/ (?:extern |static )?(.*?\b(\w+) \(.*\);)$',line)
            if match and match[2] in exports:
                funcs[match[2]]=match[1]
    return funcs

def inventory(key,work):
    report=json.loads((work/"baseline.json").read_text())
    exports=set(report.pop("exported_functions"))
    sub,headers=HEADERS[key]
    funcs=declarations(work,sub,headers,exports)
    if not funcs:
        raise ValueError(key)
    # Keep unmatched symbols visible for later extended/experimental API review.
    # Also retain data export names; ABI users can reference those without calling functions.
    nm=subprocess.check_output(["nm","-D","--defined-only","--format=posix",work/"original.so"],text=True)
    data=sorted({l.split()[0].split("@")[0] for l in nm.splitlines() if l.split()[1] in ("D","B","R","V")})
    if key == "xxhash":
        flag = "-DXXH_STATIC_LINKING_ONLY"
        extended = declarations(work, sub, headers, exports, (flag,))
        if set(extended) != exports or any(extended[name] != decl for name, decl in funcs.items()):
            raise ValueError("xxHash extended declarations disagree with the frozen host ABI")
        report["extended_header_profile"] = {
            "compilerFlag": flag,
            "additionalDeclarations": {name: extended[name] for name in sorted(exports - set(funcs))},
        }
    return dict(**report,headers=headers,declared_host_functions=dict(sorted(funcs.items())),
                extra_exported_functions=sorted(exports-set(funcs)),data_exports=data)

if __name__=="__main__":
    p=argparse.ArgumentParser();p.add_argument("baseline",type=Path);p.add_argument("output",type=Path);a=p.parse_args()
    a.output.mkdir(parents=True,exist_ok=True)
    for key in HEADERS:
        row=inventory(key,(a.baseline/key).resolve())
        (a.output/(key+".json")).write_text(json.dumps(row,indent=2)+"\n")
        print(key,len(row["declared_host_functions"]),len(row["extra_exported_functions"]),len(row["data_exports"]))
