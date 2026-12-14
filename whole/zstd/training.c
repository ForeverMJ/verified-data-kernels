#define ZDICT_STATIC_LINKING_ONLY
#include "zdict.h"
#include <stdint.h>
#include <stdio.h>
#include <string.h>

int main(void) {
    enum { count = 512, width = 256, capacity = 4096 };
    static unsigned char samples[count][width], dictionary[capacity];
    size_t lengths[count];
    for (unsigned i = 0; i < count; ++i) {
        lengths[i] = width;
        for (unsigned j = 0; j < width; ++j)
            samples[i][j] = (unsigned char)((j % 13 ? j*j+i%9 : i*11) ^ ((i+j)%5));
    }
    for (unsigned mode = 0; mode < 6; ++mode) {
        memset(dictionary, 0, capacity);
        ZDICT_cover_params_t cover = {.k=64, .d=8, .steps=2, .nbThreads=1};
        ZDICT_fastCover_params_t fast = {.k=64, .d=8, .f=14, .steps=2, .nbThreads=1};
        ZDICT_legacy_params_t legacy = {0};
        size_t n;
        switch (mode) {
        case 0: n=ZDICT_trainFromBuffer(dictionary,capacity,samples,lengths,count); break;
        case 1: n=ZDICT_trainFromBuffer_cover(dictionary,capacity,samples,lengths,count,cover); break;
        case 2: n=ZDICT_trainFromBuffer_fastCover(dictionary,capacity,samples,lengths,count,fast); break;
        case 3: n=ZDICT_optimizeTrainFromBuffer_cover(dictionary,capacity,samples,lengths,count,&cover); break;
        case 4: n=ZDICT_optimizeTrainFromBuffer_fastCover(dictionary,capacity,samples,lengths,count,&fast); break;
        default: n=ZDICT_trainFromBuffer_legacy(dictionary,capacity,samples,lengths,count,legacy); break;
        }
        if (ZDICT_isError(n) || n>capacity || !ZDICT_getDictID(dictionary,n)) {
            fprintf(stderr,"training method %u returned %s\n",mode,ZDICT_getErrorName(n));
            return 1;
        }
        uint32_t header[] = {mode,(uint32_t)n,cover.k,cover.d,fast.k,fast.d};
        if (fwrite(header,sizeof(header),1,stdout)!=1 || fwrite(dictionary,1,n,stdout)!=n) return 2;
    }
    return fflush(stdout)!=0;
}
