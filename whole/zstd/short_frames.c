#include "zstd.h"
#include <assert.h>
#include <dlfcn.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

typedef struct {
    void *handle;
    ZSTD_CCtx *compressor;
    ZSTD_DCtx *decoder;
    size_t (*compress)(ZSTD_CCtx*,void*,size_t,const void*,size_t,int);
    size_t (*decompress)(ZSTD_DCtx*,void*,size_t,const void*,size_t);
    size_t (*free_cc)(ZSTD_CCtx*);
    size_t (*free_dc)(ZSTD_DCtx*);
} Provider;

static Provider load(const char *path) {
    Provider p={0};
    p.handle=dlopen(path,RTLD_NOW|RTLD_LOCAL);
    assert(p.handle);
    ZSTD_CCtx *(*make_c)(void)=dlsym(p.handle,"ZSTD_createCCtx");
    ZSTD_DCtx *(*make_d)(void)=dlsym(p.handle,"ZSTD_createDCtx");
    p.compress=dlsym(p.handle,"ZSTD_compressCCtx");
    p.decompress=dlsym(p.handle,"ZSTD_decompressDCtx");
    p.free_cc=dlsym(p.handle,"ZSTD_freeCCtx");
    p.free_dc=dlsym(p.handle,"ZSTD_freeDCtx");
    assert(make_c && make_d && p.compress && p.decompress && p.free_cc && p.free_dc);
    p.compressor=make_c();
    p.decoder=make_d();
    assert(p.compressor && p.decoder);
    return p;
}

static int restores(Provider *p, const unsigned char *frame, size_t n, const unsigned char *data, unsigned len) {
    unsigned char out[2]={(unsigned char)~data[0],(unsigned char)~data[1]};
    return p->decompress(p->decoder,out,sizeof(out),frame,n)==len && !memcmp(data,out,len);
}

int main(int argc, char **argv) {
    if (argc!=3) return 2;
    Provider ref=load(argv[1]), rust=load(argv[2]);
    assert(ref.handle!=rust.handle && ref.compress!=rust.compress && ref.decompress!=rust.decompress);
    uint64_t cases=0, bytes=0;
    unsigned char a[128], b[128], data[2];
    for (int level=-5;level<=22;++level) {
        for (unsigned len=0;len<=2;++len) {
            for (unsigned value=0;value<(1u<<(8*len));++value) {
                data[0]=(unsigned char)value; data[1]=(unsigned char)(value>>8);
                size_t n=ref.compress(ref.compressor,a,sizeof(a),data,len,level);
                size_t m=rust.compress(rust.compressor,b,sizeof(b),data,len,level);
                if (n>sizeof(a) || m!=n || memcmp(a,b,n) ||
                    !restores(&ref,b,n,data,len) || !restores(&rust,a,n,data,len)) {
                    fprintf(stderr,"short frame mismatch level=%d length=%u value=%u\n",level,len,value);
                    return 1;
                }
                ++cases; bytes+=n;
            }
        }
    }
    assert(ref.free_cc(ref.compressor)==0 && rust.free_cc(rust.compressor)==0);
    assert(ref.free_dc(ref.decoder)==0 && rust.free_dc(rust.decoder)==0);
    printf("%llu %llu\n",(unsigned long long)cases,(unsigned long long)bytes);
    return 0;
}
