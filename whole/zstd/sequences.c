#define ZSTD_STATIC_LINKING_ONLY
#include "zstd.h"
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

int main(void) {
    enum { blocks=3, size=4096, period=16 };
    unsigned char source[blocks*size], literals[blocks*period+8]={0};
    unsigned char frame[sizeof(source)+256], decoded[sizeof(source)];
    ZSTD_Sequence sequence[blocks*2]={0};
    for (unsigned b=0;b<blocks;++b) {
        for (unsigned i=0;i<period;++i) literals[b*period+i]=(unsigned char)(b*43+i*i);
        for (unsigned i=0;i<size;++i) source[b*size+i]=literals[b*period+i%period];
        sequence[b*2]=(ZSTD_Sequence){.offset=period,.litLength=period,.matchLength=size-period};
    }
    const int levels[]={1,6,15};
    for (unsigned level=0;level<3;++level) {
        for (unsigned extracted=0;extracted<=1;++extracted) {
            ZSTD_CCtx *ctx=ZSTD_createCCtx();
            assert(ctx);
            assert(!ZSTD_isError(ZSTD_CCtx_setParameter(ctx,ZSTD_c_compressionLevel,levels[level])));
            assert(!ZSTD_isError(ZSTD_CCtx_setParameter(ctx,ZSTD_c_blockDelimiters,ZSTD_sf_explicitBlockDelimiters)));
            assert(!ZSTD_isError(ZSTD_CCtx_setParameter(ctx,ZSTD_c_validateSequences,!extracted)));
            size_t n=extracted ? ZSTD_compressSequencesAndLiterals(ctx,frame,sizeof(frame),sequence,blocks*2,
                                 literals,blocks*period,sizeof(literals),sizeof(source))
                               : ZSTD_compressSequences(ctx,frame,sizeof(frame),sequence,blocks*2,source,sizeof(source));
            if (ZSTD_isError(n)) { fprintf(stderr,"%s\n",ZSTD_getErrorName(n)); return 1; }
            memset(decoded,0,sizeof(decoded));
            assert(ZSTD_decompress(decoded,sizeof(decoded),frame,n)==sizeof(decoded) && !memcmp(source,decoded,sizeof(source)));
            uint32_t length=(uint32_t)n;
            assert(fwrite(&length,sizeof(length),1,stdout)==1 && fwrite(frame,1,n,stdout)==n);
            assert(!ZSTD_isError(ZSTD_freeCCtx(ctx)));
        }
    }
    return fflush(stdout)!=0;
}
