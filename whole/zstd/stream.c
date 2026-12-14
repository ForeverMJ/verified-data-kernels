#include "zstd.h"
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define CHECK(expr) do {size_t code=(expr); if(ZSTD_isError(code)) {fprintf(stderr,"%s\n",ZSTD_getErrorName(code)); exit(2);} } while(0)

int main(void) {
    const size_t length=1200000;
    unsigned char *input=malloc(length), *plain=malloc(length);
    size_t capacity=ZSTD_compressBound(length)+1024;
    unsigned char *encoded=malloc(capacity);
    if(!input||!plain||!encoded) return 1;
    uint32_t state=0x183251u;
    for(size_t i=0;i<length;i++) {
        state=1664525u*state+1013904223u;
        input[i]=i%4096<300 ? (unsigned char)(state>>24) : i%65536<4096 ? 0 : (unsigned char)((i%4391u)*23u+(i>>16));
    }
    const int levels[]={-3,1,3,6,12,19};
    for(size_t n=0;n<sizeof(levels)/sizeof(*levels);n++) {
        ZSTD_CCtx *ctx=ZSTD_createCCtx();
        if(!ctx) return 2;
        CHECK(ZSTD_CCtx_setParameter(ctx,ZSTD_c_compressionLevel,levels[n]));
        CHECK(ZSTD_CCtx_setParameter(ctx,ZSTD_c_nbWorkers,(n&1)?2:0));
        CHECK(ZSTD_CCtx_setParameter(ctx,ZSTD_c_checksumFlag,1));
        CHECK(ZSTD_CCtx_setPledgedSrcSize(ctx,length));
        ZSTD_outBuffer out={encoded,capacity,0};
        for(size_t start=0;start<length;) {
            size_t take=length-start<32768?length-start:32768;
            ZSTD_inBuffer in={input+start,take,0};
            while(in.pos<in.size) { CHECK(ZSTD_compressStream2(ctx,&out,&in,ZSTD_e_continue)); }
            start+=take;
        }
        ZSTD_inBuffer empty={0,0,0};
        size_t more;
        do {more=ZSTD_compressStream2(ctx,&out,&empty,ZSTD_e_end); CHECK(more);} while(more);
        size_t got=ZSTD_decompress(plain,length,encoded,out.pos);
        CHECK(got);
        if(got!=length || memcmp(plain,input,length)!=0) return 3;
        if(fwrite(&out.pos,sizeof(out.pos),1,stdout)!=1 || fwrite(encoded,1,out.pos,stdout)!=out.pos) return 4;
        ZSTD_freeCCtx(ctx);
    }
    free(encoded); free(plain); free(input);
    return 0;
}
