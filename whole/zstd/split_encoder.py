"""Partition the configured encoder into linkable C controls at function boundaries."""
import argparse
import bisect
import json
from pathlib import Path
import re
import shlex
import subprocess
import tempfile

from tree_sitter import Language, Parser
import tree_sitter_c

def identifier(decl):
    while decl is not None and decl.type!="identifier":
        decl=decl.child_by_field_name("declarator")
    return decl

def external(signature):
    signature=re.sub(rb"\b(static|inline|__inline|__inline__)\b",b"",signature)
    return re.sub(rb"\b(__always_inline__|always_inline)\b",b"unused",signature)

def symbols(obj):
    out=subprocess.check_output(["nm","-g","--defined-only",obj],text=True)
    return {r[2]:r[1] for line in out.splitlines() if len(r:=line.split())==3}

def layout(unit,root,options):
    obj=root/"layouts.o"
    subprocess.run(["cc","-w",*options,"-g","-fno-eliminate-unused-debug-types","-x","cpp-output",
                    "-c",unit,"-o",obj],check=True)
    debug=subprocess.check_output(["readelf","-wi",obj],text=True)
    fields=[]
    record=member=None
    for line in debug.splitlines():
        tag=re.search(r'<(\d+)><[0-9a-f]+>: Abbrev Number: \d+(?: \(DW_TAG_(\w+)\))?',line)
        if tag:
            depth=int(tag[1])
            if depth<=1:record="" if tag[2] in ("structure_type","union_type") else None
            member="" if depth==2 and tag[2]=="member" else None
        elif "DW_AT_name" in line:
            name=line.split(": ")[-1].strip()
            if record=="":record=name if not name.startswith("__") else None
            elif member=="":member=name
        elif record and member and "DW_AT_data_member_location" in line:
            fields.append(f"{record}.{member} offset={line.split(':')[-1].strip()}")
        elif record and member is None and "DW_AT_byte_size" in line:
            fields.append(f"{record} bytes={line.split(':')[-1].strip()}")
    (root/"layout.txt").write_text("\n".join(fields)+"\n")

def prepare(base,root):
    src=base/"original/lib/compress/zstd_compress.c"
    objdir=base/"build/lib/CMakeFiles/libzstd_shared.dir"
    flags=(objdir/"flags.make").read_text()
    defines=shlex.split(re.search(r"^C_DEFINES = (.*)$",flags,re.M)[1])
    options=shlex.split(re.search(r"^C_FLAGS = (.*)$",flags,re.M)[1])
    raw=subprocess.check_output(["cc","-E",*defines,*options,src])
    texts=[]; origins=[]; origin=""
    for line in raw.splitlines(keepends=True):
        marker=re.match(rb'^# \d+ "([^"]+)"',line)
        if marker:
            origin=marker[1].decode()
        else:
            texts.append(line);origins.append(origin)
    data=b"".join(texts)
    tree=Parser(Language(tree_sitter_c.language())).parse(data)
    functions=[]
    for node in tree.root_node.named_children:
        if node.type!="function_definition" or Path(origins[node.end_point.row])!=src:
            continue
        body=node.child_by_field_name("body")
        ident=identifier(node.child_by_field_name("declarator"))
        assert ident and body,(node.start_point,node.end_point)
        name=ident.text.decode()
        functions.append((name,node.start_byte,body.start_byte,node.end_byte))
    owned=set(symbols(next(objdir.rglob("zstd_compress.c.o"))))
    names={row[0] for row in functions}
    assert owned<=names,sorted(owned-names)
    assert len(names)==len(functions)
    # Split by total configured C body size, keeping adjacent routines together.
    parts=[[]]; size=0
    for row in functions:
        if size>=16000:
            parts.append([]);size=0
        parts[-1].append(row)
        size+=row[3]-row[1]
    declarations=[]
    for node in tree.root_node.named_children:
        if node.type!="declaration":continue
        decl=node.child_by_field_name("declarator")
        ident=identifier(decl)
        if ident and ident.text.decode() in names and b"static" in node.text:
            declarations.append((node.start_byte,node.end_byte,external(node.text)))
    # Share private entry points across slices. Header-only helpers and data retain
    # their original internal linkage in each C translation unit.
    manifest={}
    for index,rows in enumerate(parts):
        tag=f"encode{index+1:02d}"
        dest=root/tag
        dest.mkdir()
        mine={r[0] for r in rows}
        edits=list(declarations)
        for name,start,body,end in functions:
            signature=external(data[start:body])
            replace=signature+(data[body:end] if name in mine else b";")
            edits.append((start,end,replace))
        chunks=[];last=0
        for start,end,replace in sorted(edits):
            assert start>=last
            chunks.extend((data[last:start],replace));last=end
        chunks.append(data[last:])
        unit=dest/"control.i"
        unit.write_bytes(b"".join(chunks))
        obj=dest/"control.o"
        proc=subprocess.run(["cc","-w",*options,"-Wno-error","-x","cpp-output","-c",unit,"-o",obj],
                            stdout=subprocess.PIPE,stderr=subprocess.STDOUT)
        if proc.returncode: raise ValueError(proc.stdout.decode()[-6000:])
        exports=symbols(obj)
        assert set(exports)==mine,(tag,sorted(mine-set(exports)),sorted(set(exports)-mine))
        manifest[tag]=dict(units=["compress/zstd_compress.c"],symbols=exports,originalPublicAndInternal=sorted(owned&mine))
        context=[]
        for line,path in zip(texts,origins):
            if path.startswith(str(base/"original/lib")+"/") and Path(path)!=src:
                context.append(line)
        unit_source=[]
        for name,start,body,end in functions:
            unit_source.append((name,data[start:end if name in mine else body]+(b"" if name in mine else b";")))
        own_ranges=[(r[1],r[3]) for r in functions]
        offsets=[r[0] for r in own_ranges]
        offset=0
        for line,path in zip(texts,origins):
            i=bisect.bisect_right(offsets,offset)-1
            if path==str(src) and not (i>=0 and offset<own_ranges[i][1]):context.append(line)
            offset+=len(line)
        (dest/"excerpt").write_bytes(b"Configured companion declarations and inline helpers:\n"+b"".join(context)+
                     b"\nEncoder prototypes and implementations owned by this slice:\n"+b"\n".join(x[1] for x in unit_source))
    layout(root/"encode01/control.i",root,options)
    (root/"groups.json").write_text(json.dumps(manifest,indent=2)+"\n")
    return manifest

if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("baseline",type=Path)
    parser.add_argument("destination",type=Path)
    args=parser.parse_args()
    target=args.destination.resolve()
    with tempfile.TemporaryDirectory(dir=target.parent) as tmp:
        stage=Path(tmp)/"groups";stage.mkdir()
        manifest=prepare(args.baseline.resolve(),stage)
        stage.rename(target)
        print(json.dumps({k:len(v["symbols"]) for k,v in manifest.items()}))
