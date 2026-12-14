#include "zlib.h"
#include <stdio.h>
#include <stdlib.h>

typedef struct { size_t limit; unsigned allocs,frees; } allocator;
static voidpf acquire(voidpf opaque, uInt items, uInt size) {
    allocator *state=opaque;
    unsigned long long bytes=(unsigned long long)items*size;
    printf("alloc %u %u\n",items,size);
    if (bytes>state->limit) return NULL;
    ++state->allocs;
    return calloc(items,size);
}
static void release(voidpf opaque, voidpf memory) {
    allocator *state=opaque;
    ++state->frees;
    free(memory);
}
int main(void) {
    static const size_t limits[]={0,8192,8327,8328,8329,65535,65536,1u<<20};
    for(unsigned i=0;i<sizeof(limits)/sizeof(limits[0]);++i){
        allocator state={limits[i],0,0};
        z_stream stream={0};
        stream.zalloc=acquire; stream.zfree=release; stream.opaque=&state;
        int result=inflateInit(&stream);
        printf("limit %zu init %d\n",state.limit,result);
        if(result==Z_OK && inflateEnd(&stream)!=Z_OK) return 1;
        if(state.allocs!=state.frees) return 2;
        z_stream encoder={0};
        encoder.zalloc=acquire; encoder.zfree=release; encoder.opaque=&state;
        result=deflateInit(&encoder,6);
        printf("limit %zu encode %d\n",state.limit,result);
        if(result==Z_OK && deflateEnd(&encoder)!=Z_OK) return 3;
        if(state.allocs!=state.frees) return 4;
    }
    return 0;
}
