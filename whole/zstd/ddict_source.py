"""Extract the pinned dictionary implementation and host layout used by the decoder."""
from pathlib import Path
import subprocess
import sys
import tempfile

src = Path(sys.argv[1]).resolve() / "lib"
fields = {
    "ZSTD_DDict": "dictBuffer dictContent dictSize dictHeaderSize entropy dictID entropyPresent cMem",
    "ZSTD_DCtx": "dictID prefixStart virtualStart dictEnd previousDstEnd litEntropy fseEntropy LLTptr MLTptr OFTptr HUFptr entropy",
    "ZSTD_entropyDTables_t": "LLTable MLTable OFTable hufTable rep",
}
lines = ['#include "decompress/zstd_ddict.c"', '#include <stdio.h>', 'int main(void){']
for name, group in fields.items():
    lines.append(f'printf("sizeof({name}) = %zu\\n", sizeof({name}));')
    for member in group.split():
        lines.append(f'printf("{name}.{member} offset=%zu size=%zu\\n", offsetof({name},{member}),sizeof((({name}*)0)->{member}));')
lines.append('printf("HUF capacity log = %d\\n",ZSTD_HUFFDTABLE_CAPACITY_LOG);}')
with tempfile.TemporaryDirectory() as tmp:
    exe = Path(tmp) / "layout"
    subprocess.run(["cc", "-O2", "-DNDEBUG", "-DZSTD_MULTITHREAD", "-DZSTD_LEGACY_SUPPORT=0",
                    "-ffunction-sections", "-fdata-sections", "-Wl,--gc-sections", "-I"+str(src),
                    "-x", "c", "-", "-o", exe], input="\n".join(lines), text=True, check=True)
    print(subprocess.check_output([exe], text=True))
for file in ("decompress/zstd_ddict.c", "common/allocations.h", "zstd_errors.h"):
    print((src / file).read_text())
