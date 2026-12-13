"""Build pinned upstream oracles and enumerate every input for each Rust kernel."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor

ROOT = Path(__file__).resolve().parents[1]
TARGETS = json.loads((ROOT/'trial/targets.json').read_text())
FLAGS = ['-std=gnu11','-O2','-ffunction-sections','-fdata-sections']


def run(*args, **kwargs):
    return subprocess.run(args, check=True, **kwargs)


def reference(row, cache, work):
    repo = cache / row['repo'].split('/')[-1]
    if not (repo/'.git').exists():
        repo.mkdir(parents=True,exist_ok=True)
        run('git','init','-q',repo)
    if subprocess.run(['git','-C',repo,'cat-file','-e',row['pin']+'^{commit}'],stderr=subprocess.DEVNULL).returncode:
        run('git','-C',repo,'fetch','--quiet','--depth=1','https://github.com/'+row['repo']+'.git',row['pin'])
    src=work/'upstream'
    src.mkdir()
    archive=work/'source.tar'
    run('git','-C',repo,'archive','--output',archive,row['pin'])
    run('tar','xf',archive,'-C',src)
    if row['key']=='png':
        shutil.copyfile(src/'pnglibconf.h.prebuilt',src/'pnglibconf.h')
    c = work/'ref.c'
    c.write_text('#include <stdint.h>\n'+row['preamble']+'\nuint64_t reference(uint32_t x) { '+row['reference']+' }\n')
    run('gcc',*FLAGS,'-I'+str(src),*['-I'+str(src/d) for d in row['includes']],'-c',c,'-o',work/'ref.o')


def check(row, cache, build, lib, oracle_only):
    work=build/row['key']
    work.mkdir()
    start=time.monotonic()
    reference(row,cache,work)
    if oracle_only:
        return {'target':row['key'],'oracle':'compiled'}
    path=work/'adapt.rs'
    path.write_text('use kernels::'+row['module']+'::*;\n#[no_mangle]\npub extern "C" fn candidate(x:u32)->u64 { '+row['adapter']+' }\n')
    run('rustc','--edition=2021','-O','-C','panic=abort','--crate-type=staticlib','--extern','kernels='+str(lib),path,'-o',work/'libtest.a')
    exe=work/'check'
    run('gcc',*FLAGS,ROOT/'tools/check.c',work/'ref.o',work/'libtest.a','-Wl,--gc-sections','-lm','-ldl','-lpthread','-o',exe)
    limit=str(1<<row['bits'])
    control=subprocess.run([exe,limit,'mutate'],stdout=subprocess.PIPE,text=True)
    if control.returncode!=1 or json.loads(control.stdout)['input']>13:
        raise ValueError('negative control did not reject: '+row['key'])
    proc=subprocess.run([exe,limit],stdout=subprocess.PIPE,text=True)
    if proc.returncode not in (0,1):
        proc.check_returncode()
    return dict(target=row['key'],seconds=round(time.monotonic()-start,3),control='detected',**json.loads(proc.stdout))


def main():
    cli=argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--cache',type=Path,default=Path.home()/'.cache/verified-data-kernels')
    cli.add_argument('--jobs',type=int,default=2)
    cli.add_argument('--oracle-only',action='store_true')
    cli.add_argument('--target',action='append',choices=[r['key'] for r in TARGETS])
    args=cli.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        work=Path(tmp)
        lib=work/'libkernels.rlib'
        if not args.oracle_only:
            run('rustc','--edition=2021','-O','-C','panic=abort','--crate-type=rlib','--crate-name=kernels',ROOT/'src/lib.rs','-o',lib)
        rows=[r for r in TARGETS if not args.target or r['key'] in args.target]
        with ThreadPoolExecutor(max_workers=args.jobs) as pool:
            result=list(pool.map(lambda row:check(row,args.cache.resolve(),work,lib,args.oracle_only),rows))
    print(json.dumps(result,indent=2))
    return int(any(row.get('status')=='different' for row in result))


if __name__=='__main__':
    raise SystemExit(main())
