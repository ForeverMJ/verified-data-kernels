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
                        "-I"+str(work/"original"/sub),"-aux-info",decl,"-fsyntax-only","-x","c","-"],input=includes,text=True,check=True)
        funcs={}
        for line in decl.read_text().splitlines():
            match=re.search(r'\*/ (?:extern |static )?(.*?\b(\w+) \(.*\);)$',line)
            if match and match[2] not in exports:
                # GCC parenthesizes a pointer return when the pointee is an
                # array typedef, as in libpng's jmp_buf pointer.
                match=re.search(r'\*/ (?:extern |static )?(.*?\(\*(\w+) \(.*\)\);)$', line)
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
    objects = {}
    for line in nm.splitlines():
        fields = line.split()
        if fields[1] in ("D", "B", "R", "V"):
            objects[fields[0].split("@")[0]] = {"nmType": fields[1], "bytes": int(fields[3], 16)}
    data = sorted(objects)
    if objects:
        report["data_object_layout"] = {name: objects[name] for name in data}
    extended_flags = {
        "xxhash": ["-DXXH_STATIC_LINKING_ONLY"],
        "zstd": ["-DZSTD_STATIC_LINKING_ONLY", "-DZDICT_STATIC_LINKING_ONLY"],
        "lz4": ["-DLZ4_STATIC_LINKING_ONLY=", "-DLZ4_HC_STATIC_LINKING_ONLY=", "-DLZ4F_STATIC_LINKING_ONLY="],
    }
    if key in extended_flags:
        flags = extended_flags[key]
        extended = declarations(work, sub, headers, exports, flags)
        if any(extended.get(name) != decl for name, decl in funcs.items()):
            raise ValueError(f"{key} extended declarations disagree with the default header")
        profile = {"compilerFlag": flags[0]} if key == "xxhash" else {"compilerFlags": flags}
        profile["additionalDeclarations"] = {n: extended[n] for n in sorted(set(extended) - set(funcs))}
        report["extended_header_profile"] = profile
        remaining = exports - set(extended)
        if key == "lz4":
            # The frozen shared object also exposes its bundled hash functions
            # and legacy/private block APIs declared inside the upstream sources.
            records = {}
            for source in ("xxhash.h", "lz4.c", "lz4hc.c"):
                found = declarations(work, sub, [source], remaining)
                records.update({n: {"source": sub + "/" + source, "declaration": decl}
                                for n, decl in found.items()})
                remaining.difference_update(found)
            report["additional_source_declarations"] = dict(sorted(records.items()))
        if remaining:
            raise ValueError(f"{key} missing ABI declarations: {sorted(remaining)}")
    if key == "flac":
        private_header = "share/private.h"
        remaining = exports - set(funcs)
        private = declarations(work, sub, [*headers, private_header], remaining)
        if set(private) != remaining:
            raise ValueError("FLAC private declarations do not cover the remaining exports")
        report["additional_source_declarations"] = {
            n: {"source": sub + "/" + private_header, "declaration": private[n]} for n in sorted(private)}
    return dict(**report,headers=headers,declared_host_functions=dict(sorted(funcs.items())),
                extra_exported_functions=sorted(exports-set(funcs)),data_exports=data)

if __name__=="__main__":
    p=argparse.ArgumentParser();p.add_argument("baseline",type=Path);p.add_argument("output",type=Path);a=p.parse_args()
    a.output.mkdir(parents=True,exist_ok=True)
    for key in HEADERS:
        row=inventory(key,(a.baseline/key).resolve())
        (a.output/(key+".json")).write_text(json.dumps(row,indent=2)+"\n")
        print(key,len(row["declared_host_functions"]),len(row["extra_exported_functions"]),len(row["data_exports"]))
