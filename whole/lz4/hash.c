#define XXH_STATIC_LINKING_ONLY
#include "xxhash.h"
#include <stdio.h>
#include <string.h>
#define CHECK_WIDTH(W) do { \
    XXH##W##_state_t state = {0}, copy = {0}; \
    XXH##W##_state_t *heap = XXH##W##_createState(); \
    if (!heap || XXH##W##_reset(&state, n+1)) return 2; \
    for (unsigned i=0; i<n;) { \
        unsigned len=n-i < 11 ? n-i : 11; \
        if (XXH##W##_update(&state,bytes+i,len)) return 3; \
        XXH##W##_copyState(&copy,&state); \
        XXH##W##_copyState(heap,&copy); \
        XXH##W##_hash_t hash=XXH##W##_digest(heap); \
        if (hash != XXH##W(bytes,i+len,n+1)) return 4; \
        XXH##W##_canonical_t canonical; \
        XXH##W##_canonicalFromHash(&canonical,hash); \
        if (XXH##W##_hashFromCanonical(&canonical)!=hash) return 5; \
        fwrite(&canonical,sizeof(canonical),1,stdout); \
        i+=len; \
    } \
    if (XXH##W##_freeState(heap)) return 6; \
} while(0)

int main(void) {
    unsigned char bytes[2048];
    if (XXH_versionNumber()!=605) return 1;
    for (unsigned i=0;i<sizeof(bytes);++i) bytes[i]=(unsigned char)(23*i+(i>>4));
    for (unsigned n=0;n<=sizeof(bytes);n+=5) { CHECK_WIDTH(32); CHECK_WIDTH(64); }
    return ferror(stdout)!=0;
}
