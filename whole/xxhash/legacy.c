#define XXH_STATIC_LINKING_ONLY
#include "xxhash.h"
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static unsigned char bytes[131129];
static void emit(const void *p, size_t n) { if(fwrite(p,1,n,stdout)!=n) exit(2); }
#define EXERCISE(N) do { \
    XXH##N##_hash_t seed=(XXH##N##_hash_t)(UINT64_C(0xfedcba9876543210)+len); \
    XXH##N##_state_t src={0}; \
    XXH##N##_state_t *copy=XXH##N##_createState(); \
    if(!copy || XXH##N##_reset(&src,seed)!=XXH_OK) return 1; \
    size_t split=len/2; \
    if(XXH##N##_update(&src,bytes,split)!=XXH_OK) return 1; \
    XXH##N##_copyState(copy,&src); \
    if(XXH##N##_update(copy,bytes+split,len-split)!=XXH_OK) return 1; \
    XXH##N##_hash_t prefix=XXH##N##_digest(&src), value=XXH##N##_digest(copy); \
    if(value!=XXH##N(bytes,len,seed) || prefix!=XXH##N(bytes,split,seed))return 1; \
    XXH##N##_canonical_t form; XXH##N##_canonicalFromHash(&form,value); \
    if(XXH##N##_hashFromCanonical(&form)!=value) return 1; \
    emit(&form,sizeof(form)); emit(&prefix,sizeof(prefix)); \
    if(XXH##N##_freeState(copy)!=XXH_OK) return 1; \
} while(0)
int main(void){
    uint32_t s=42;
    for(size_t i=0;i<sizeof(bytes);i++){s=s*1664525U+1013904223U;bytes[i]=(unsigned char)(s>>24);}
    unsigned v=XXH_versionNumber();emit(&v,sizeof(v));
    for(size_t len=0;len<sizeof(bytes);len+=(len<512?1:197)){
        EXERCISE(32); EXERCISE(64);
        XXH128_hash_t x={((uint64_t)s<<32)+len,(uint64_t)len<<44},y={x.low64+1,x.high64};
        XXH128_canonical_t form;XXH128_canonicalFromHash(&form,x);
        if(!XXH128_isEqual(x,XXH128_hashFromCanonical(&form)) || XXH128_isEqual(x,y))return 1;
        int order=XXH128_cmp(&x,&y);
        if(order>=0 || XXH128_cmp(&x,&x)!=0 || XXH128_cmp(&y,&x)<=0)return 1;
        emit(&form,sizeof(form));emit(&order,sizeof(order));
    }
    return 0;
}
