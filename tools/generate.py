"""Generate independent first drafts with pure OpenCode. A fresh output directory is required."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import re
import subprocess

root=Path(__file__).resolve().parents[1]
cli=argparse.ArgumentParser(description=__doc__)
cli.add_argument('cache',type=Path)
cli.add_argument('boulder',type=Path)
cli.add_argument('out',type=Path)
cli.add_argument('--jobs',type=int,default=3)
args=cli.parse_args()
rows=json.loads((root/'trial/targets.json').read_text())
args.out.mkdir(parents=True,exist_ok=False)
drafts=args.out/'drafts'
drafts.mkdir()

def generate(row):
    repo=args.cache/row['repo'].split('/')[-1]
    sources=[]
    for file,first,last in [[row['source'],*r] for r in row['ranges']]+row['extra']:
        lines=subprocess.check_output(['git','-C',repo,'show',row['pin']+':'+file],text=True).splitlines()
        sources.extend(lines[first-1:last])
    request=("Translate the C primitive below to one standalone safe Rust function. Return only that function, "
             "no Markdown. Use the exact signature "+row['signature']+". Use only Rust core/std. "
             "No dependencies, external calls, I/O, macros that include files, or unsafe code. Contract: "+
             row['contract']+"\n\n"+"\n".join(sources))
    key=row['key']
    prompt=args.out/(key+'.txt')
    prompt.write_text(request)
    attempts=[]
    for i in (1,2):
        work=args.out/f'{key}-{i}'
        proc=subprocess.run(['bun',root/'tools/worker.ts',args.boulder.resolve(),work.resolve(),prompt.resolve()],
                            env=dict(os.environ,MIGRATION_MODEL='openai/gpt-6.2-sol'),text=True,stdout=subprocess.PIPE)
        if not proc.stdout.strip():
            attempts.append(dict(exit=proc.returncode,error='worker did not produce metadata'))
            continue
        meta=json.loads(proc.stdout)
        events=[json.loads(s) for s in (work/'events.ndjson').read_text().splitlines()]
        usage=[e['part'].get('tokens') for e in events if e['type']=='step_finish']
        attempts.append(dict(exit=meta['exit'],ms=meta['durationMs'],usage=usage,pure=meta['pure'],model=meta['model']))
        text='\n'.join(e['part']['text'] for e in events if e['type']=='text').strip()
        if text:
            fence=re.fullmatch(r'```(?:rust)?\s*\n(.*?)\n```',text,re.S)
            (drafts/(key+'.rs')).write_text((fence[1] if fence else text)+'\n')
            break
    return {'target':key,'attempts':attempts,'delivered':(drafts/(key+'.rs')).exists()}

with ThreadPoolExecutor(max_workers=args.jobs) as pool:
    report=list(pool.map(generate,rows))
(args.out/'generation.json').write_text(json.dumps(report,indent=2)+'\n')
