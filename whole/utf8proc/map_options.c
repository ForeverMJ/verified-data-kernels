/* Exercise all combinations of the pinned public option bits, including invalid
   combinations. Compare callback order and arguments across both allocation passes. */
#include <dlfcn.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <utf8proc.h>
typedef struct {
    __typeof__(utf8proc_map_custom) *map;
    __typeof__(utf8proc_free) *release;
} provider;
typedef struct { int32_t calls[128]; size_t count; } trace;
static int32_t mapping(int32_t cp,void *context) {
    trace *log=context;
    if(log->count==128) abort();
    log->calls[log->count++]=cp;
    if(cp=='X')return 0xdf;
    if(cp==0xe9)return 0xfb01;
    return cp;
}
static provider load(const char *path) {
    void *so=dlopen(path,RTLD_NOW|RTLD_LOCAL);
    if(!so){fprintf(stderr,"%s\n",dlerror());exit(2);}
    provider p={dlsym(so,"utf8proc_map_custom"),dlsym(so,"utf8proc_free")};
    if(!p.map || !p.release) exit(2);
    return p;
}
int main(int argc,char **argv) {
    if(argc!=3)return 2;
    provider left=load(argv[1]),right=load(argv[2]);
    static const uint8_t strings[][32]={
        "", "X\r\n\tX", "A\0X", "\xc3\xa9\xcc\x81\xcc\xa7",
        "\xe1\x84\x80\xe1\x85\xa1\xe1\x86\xa8", "\xcd\xb8\xc2\xadX",
        "\xf0\x9f\x91\xa9\xe2\x80\x8d\xf0\x9f\x91\xa9", "\xe2\x80\x93\xef\xac\x81"
    };
    static const size_t sizes[]={0,5,3,6,9,5,11,6};
    unsigned long cases=0;
    for(unsigned options=0;options<(1u<<15);options++)
        for(size_t i=0;i<sizeof(sizes)/sizeof(*sizes);i++)
            for(int custom=0;custom<=1;custom++){
                trace a={0},b={0};
                uint8_t *x=NULL,*y=NULL;
                const utf8proc_custom_func cb=custom?mapping:NULL;
                ptrdiff_t n=left.map(strings[i],sizes[i],&x,options,cb,&a);
                ptrdiff_t m=right.map(strings[i],sizes[i],&y,options,cb,&b);
                int mismatch=(n!=m || (x==NULL)!=(y==NULL) || a.count!=b.count ||
                         memcmp(a.calls,b.calls,a.count*sizeof(int32_t))!=0);
                if(!mismatch && n>=0)
                    mismatch=(!x || !y || memcmp(x,y,(size_t)n+1)!=0);
                if(mismatch){
                    fprintf(stderr,"options=%u fixture=%zu callback=%d C=%td Rust=%td\n",options,i,custom,n,m);
                    return 1;
                }
                left.release(x);right.release(y);cases++;
            }
    printf("%lu map_custom comparisons passed\n",cases);
    return 0;
}
