/* The pin exposes static state layouts. A caller can pass a state between
   translation units linked to distinct providers in the same process. */
#define XXH_STATIC_LINKING_ONLY
#include <xxhash.h>
#include <dlfcn.h>
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
typedef struct {
    __typeof__(XXH3_64bits_reset_withSeed) *reset;
    __typeof__(XXH3_64bits_update) *update;
    __typeof__(XXH3_64bits_digest) *digest;
    __typeof__(XXH3_128bits_digest) *wide;
    __typeof__(XXH3_copyState) *copy;
} api;
static api open_api(char *path){
    void *h=dlopen(path,RTLD_NOW|RTLD_LOCAL);
    if(!h){fprintf(stderr,"%s\n",dlerror());exit(2);}
    api p={dlsym(h,"XXH3_64bits_reset_withSeed"),dlsym(h,"XXH3_64bits_update"),
           dlsym(h,"XXH3_64bits_digest"),dlsym(h,"XXH3_128bits_digest"),dlsym(h,"XXH3_copyState")};
    if(!p.reset||!p.update||!p.digest||!p.copy||!p.wide)exit(2);
    return p;
}
int main(int argc,char **argv){
    if(argc!=3)return 2;
    api a[2]={open_api(argv[1]),open_api(argv[2])};
    unsigned char buf[8192]; for(size_t i=0;i<sizeof(buf);i++)buf[i]=(unsigned char)(i*103+(i>>4));
    size_t runs=0;
    for(size_t n=0;n<sizeof(buf);n+=(n<300?1:107)){
        for(unsigned k=0;k<16;k++){
            XXH3_state_t ref={0},exchange={0},clone={0};
            unsigned long long seed=k%3?UINT64_C(0x82938047fa91023b):0;
            size_t split=n/2;
            if(a[0].reset(&ref,seed)||a[k&1].reset(&exchange,seed)||
               a[0].update(&ref,buf,n)||a[(k>>1)&1].update(&exchange,buf,split))return 1;
            a[(k>>2)&1].copy(&clone,&exchange);
            if(a[(k>>3)&1].update(&clone,buf+split,n-split))return 1;
            XXH128_hash_t x=a[0].wide(&ref), y=a[1].wide(&clone);
            if(a[0].digest(&ref)!=a[1].digest(&clone)||x.low64!=y.low64||x.high64!=y.high64){
                fprintf(stderr,"state exchange differs: len=%zu mode=%u\n",n,k);return 1;
            }
            runs++;
        }
    }
    printf("%zu\n",runs);
}
