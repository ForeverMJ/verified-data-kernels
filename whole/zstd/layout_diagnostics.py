"""Show Rust's actual struct size when a worker supplied a failing layout assertion."""
from pathlib import Path
import re
import subprocess
import sys

source=Path(sys.argv[1]).read_text()
log=Path(sys.argv[2]).read_text()
matches=re.findall(r"assertion failed: size_of::<([a-zA-Z_][\w]*)>\(\) == (\d+)",log)
if matches:
    probe=Path.cwd()/"measure.rs"
    checks=[f"const _: [(); {n}] = [(); std::mem::size_of::<{name}>()];" for name,n in matches]
    probe.write_text(source+"\n"+"\n".join(checks))
    run=subprocess.run(["rustc","--edition=2021","--crate-type=lib","--emit=metadata",probe],
                       stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
    for line in run.stdout.splitlines():
        if "found one with a size of" in line or "due to this" in line or "const _: [();" in line:
            print(line,file=sys.stderr)
