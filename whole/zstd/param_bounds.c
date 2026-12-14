#define _GNU_SOURCE
#include "zstd.h"
#include <assert.h>
#include <dlfcn.h>
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

typedef ZSTD_bounds (*CBounds)(ZSTD_cParameter);
typedef ZSTD_bounds (*DBounds)(ZSTD_dParameter);

static int same(ZSTD_bounds a, ZSTD_bounds b) {
    return a.error==b.error && a.lowerBound==b.lowerBound && a.upperBound==b.upperBound;
}

int main(int argc, char **argv) {
    if (argc!=5) return 2;
    _Static_assert(sizeof(ZSTD_cParameter)==4 && sizeof(ZSTD_dParameter)==4,"pinned enum ABI");
    void *original=dlopen(argv[1],RTLD_NOW|RTLD_LOCAL);
    void *candidate=dlopen(argv[2],RTLD_NOW|RTLD_LOCAL);
    assert(original && candidate && original!=candidate);
    CBounds c1=(CBounds)dlsym(original,"ZSTD_cParam_getBounds"), c2=(CBounds)dlsym(candidate,"ZSTD_cParam_getBounds");
    DBounds d1=(DBounds)dlsym(original,"ZSTD_dParam_getBounds"), d2=(DBounds)dlsym(candidate,"ZSTD_dParam_getBounds");
    assert(c1 && c2 && d1 && d2 && c1!=c2 && d1!=d2);
    uint64_t lo=strtoull(argv[3],NULL,10), hi=strtoull(argv[4],NULL,10);
    assert(lo<hi && hi<=(UINT64_C(1)<<32));
    uint64_t valid_c=0, valid_d=0;
    for (uint64_t n=lo;n<hi;++n) {
        ZSTD_bounds ca=c1((ZSTD_cParameter)n), cb=c2((ZSTD_cParameter)n);
        ZSTD_bounds da=d1((ZSTD_dParameter)n), db=d2((ZSTD_dParameter)n);
        if (!same(ca,cb) || !same(da,db)) {
            fprintf(stderr,"parameter %" PRIu64 " differs (encoder %zu %d %d / %zu %d %d; decoder %zu %d %d / %zu %d %d)\n",
                    n,ca.error,ca.lowerBound,ca.upperBound,cb.error,cb.lowerBound,cb.upperBound,
                    da.error,da.lowerBound,da.upperBound,db.error,db.lowerBound,db.upperBound);
            return 1;
        }
        valid_c+=ca.error==0;
        valid_d+=da.error==0;
    }
    printf("%" PRIu64 " %" PRIu64 " %" PRIu64 "\n",hi-lo,valid_c,valid_d);
    return 0;
}
