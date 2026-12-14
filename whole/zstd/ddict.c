#define ZSTD_STATIC_LINKING_ONLY
#include "zstd.h"
#include "zdict.h"
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static unsigned calls, frees;
static void *allocate(void *opaque, size_t size) {
    assert(opaque == &calls);
    ++calls;
    return malloc(size);
}
static void release(void *opaque, void *ptr) {
    assert(opaque == &calls);
    if (ptr) ++frees;
    free(ptr);
}
static void exercise(const void *dict, size_t size, ZSTD_dictContentType_e type,
                     const unsigned char *message, size_t length) {
    unsigned char compressed[8192], decoded[4096];
    ZSTD_CCtx *cc = ZSTD_createCCtx();
    ZSTD_DCtx *dc = ZSTD_createDCtx();
    assert(cc && dc && length <= sizeof(decoded));
    size_t frame = ZSTD_compress_usingDict(cc,compressed,sizeof(compressed),message,length,dict,size,3);
    assert(!ZSTD_isError(frame));
    for (int mode=0; mode<5; ++mode) {
        ZSTD_dictLoadMethod_e method = (mode==1 || mode==3) ? ZSTD_dlm_byRef : ZSTD_dlm_byCopy;
        size_t expected = ZSTD_estimateDDictSize(size,method);
        unsigned char *storage = calloc(1,expected+8);
        unsigned char *input = malloc(size ? size : 1);
        assert(storage && input);
        if (size) memcpy(input,dict,size);
        const ZSTD_DDict *dd;
        if (mode==0) dd=ZSTD_createDDict(input,size);
        else if (mode==1) dd=ZSTD_createDDict_byReference(input,size);
        else if (mode==2 || mode==3) {
            assert(!ZSTD_initStaticDDict(storage+1,expected,input,size,method,type));
            assert(!ZSTD_initStaticDDict(storage,expected-1,input,size,method,type));
            dd=ZSTD_initStaticDDict(storage,expected,input,size,method,type);
        } else {
            ZSTD_customMem custom = {allocate,release,&calls};
            dd=ZSTD_createDDict_advanced(input,size,method,type,custom);
        }
        assert(dd);
        if (method==ZSTD_dlm_byCopy && size) memset(input,0,size);
        size_t n=ZSTD_decompress_usingDDict(dc,decoded,sizeof(decoded),compressed,frame,dd);
        assert(n==length && memcmp(message,decoded,n)==0);
        printf("%d %zu %zu %zu %u %zu\n",mode,size,frame,ZSTD_sizeof_DDict(dd),ZSTD_getDictID_fromDDict(dd),n);
        if (mode!=2 && mode!=3) assert(ZSTD_freeDDict((ZSTD_DDict*)dd)==0);
        free(storage); free(input);
    }
    ZSTD_freeCCtx(cc); ZSTD_freeDCtx(dc);
}
int main(void) {
    unsigned char samples[256][128], dictionary[4096];
    size_t lengths[256];
    for (unsigned i=0;i<256;i++) {
        lengths[i]=128;
        for (unsigned j=0;j<128;j++)
            samples[i][j]=(unsigned char)((j%13 ? (j*j+i%9) : i*11) ^ ((i+j)%5));
    }
    size_t n=ZDICT_trainFromBuffer(dictionary,sizeof(dictionary),samples,lengths,256);
    assert(!ZDICT_isError(n) && ZSTD_getDictID_fromDict(dictionary,n));
    exercise(NULL,0,ZSTD_dct_auto,samples[0],128);
    exercise(samples,4096,ZSTD_dct_rawContent,samples[17],128);
    exercise(dictionary,n,ZSTD_dct_fullDict,samples[190],128);
    assert(calls && calls==frees);
    assert(ZSTD_sizeof_DDict(NULL)==0 && ZSTD_freeDDict(NULL)==0 && ZSTD_getDictID_fromDDict(NULL)==0);
    assert(ZSTD_isError(ZSTD_estimateDDictSize(SIZE_MAX,ZSTD_dlm_byCopy)));
    ZSTD_customMem mem={0};
    assert(!ZSTD_createDDict_advanced(samples,5,ZSTD_dlm_byCopy,ZSTD_dct_fullDict,mem));
    printf("allocations %u %u\n",calls,frees);
    return 0;
}
