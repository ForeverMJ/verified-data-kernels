#include "zlib.h"
#include <stdio.h>
#include <string.h>

int main(void) {
    unsigned char src[8193], compressed[18000], restored[8193];
    for (unsigned i=0;i<sizeof(src);++i) src[i]=(unsigned char)(i*61+(i/757));
    printf("%s %lu\n",zlibVersion(),zlibCompileFlags());
    for (int e=Z_VERSION_ERROR;e<=Z_NEED_DICT;++e) puts(zError(e));
    for (int variant=0;variant<4;++variant) {
        for (int level=0;level<=9;++level) {
            uLongf capacity=sizeof(compressed);
            size_t n=capacity;
            int rc;
            switch(variant) {
            case 0: rc=compress(compressed,&capacity,src,sizeof(src)); break;
            case 1: rc=compress2(compressed,&capacity,src,sizeof(src),level); break;
            case 2: rc=compress_z(compressed,&n,src,sizeof(src)); capacity=n; break;
            default: rc=compress2_z(compressed,&n,src,sizeof(src),level); capacity=n; break;
            }
            if(rc!=Z_OK || capacity>compressBound(sizeof(src)) || capacity>compressBound_z(sizeof(src))) return 1;
            fwrite(compressed,1,capacity,stdout);
            uLongf dest=sizeof(restored);
            uLong used=capacity;
            size_t destz=dest, usedz=used;
            switch(variant) {
            case 0: rc=uncompress(restored,&dest,compressed,capacity); break;
            case 1: rc=uncompress2(restored,&dest,compressed,&used); break;
            case 2: rc=uncompress_z(restored,&destz,compressed,capacity); dest=destz; break;
            default: rc=uncompress2_z(restored,&destz,compressed,&usedz); dest=destz; used=usedz; break;
            }
            if(rc!=Z_OK || dest!=sizeof(src) || used!=capacity || memcmp(src,restored,dest)) return 2;
        }
    }
    return ferror(stdout)!=0;
}
