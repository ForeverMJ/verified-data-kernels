/* Compare both separately loaded providers for every Unicode scalar index,
   including surrogate slots, plus out-of-range boundary values. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <utf8proc.h>

#define SCALAR_APIS(X) X(tolower) X(toupper) X(totitle) X(islower) X(isupper) \
    X(charwidth) X(charwidth_ambiguous) X(category) X(codepoint_valid)
#define FIELD(name) __typeof__(utf8proc_##name) *name;
typedef struct {
    SCALAR_APIS(FIELD)
    FIELD(category_string) FIELD(get_property) FIELD(encode_char) FIELD(decompose_char)
} provider;

static provider load(const char *path) {
    void *handle = dlopen(path, RTLD_LOCAL | RTLD_NOW);
    if (!handle) { fprintf(stderr,"%s\n",dlerror()); exit(2); }
    provider out;
#define LOAD(name) if (!(out.name = dlsym(handle,"utf8proc_" #name))) exit(2);
    SCALAR_APIS(LOAD)
    LOAD(category_string) LOAD(get_property) LOAD(encode_char) LOAD(decompose_char)
    return out;
}

static void mismatch(const char *api, int cp) {
    fprintf(stderr,"%s differs at code point %d\n",api,cp);
    exit(1);
}
int main(int argc,char **argv) {
    if(argc!=3)return 2;
    provider a=load(argv[1]), b=load(argv[2]);
    for (int i=0;i<0x110004;i++) {
        const int extra[]={-1,INT_MIN,0x110000,INT_MAX};
        int cp=i<0x110000?i:extra[i-0x110000];
#define CHECK(name) if(a.name(cp)!=b.name(cp)) mismatch(#name,cp);
        SCALAR_APIS(CHECK)
        if(strcmp(a.category_string(cp),b.category_string(cp))) mismatch("category_string",cp);
        if(memcmp(a.get_property(cp),b.get_property(cp),sizeof(utf8proc_property_t))) mismatch("get_property",cp);
        unsigned char x[8]={0},y[8]={0};
        if(a.encode_char(cp,x)!=b.encode_char(cp,y)||memcmp(x,y,sizeof(x))) mismatch("encode_char",cp);
        if(i>=0x110000) continue;
        const unsigned int flags[]={UTF8PROC_DECOMPOSE, UTF8PROC_DECOMPOSE | UTF8PROC_COMPAT,
            UTF8PROC_DECOMPOSE | UTF8PROC_COMPAT | UTF8PROC_CASEFOLD | UTF8PROC_IGNORE};
        for(size_t j=0;j<sizeof(flags)/sizeof(flags[0]);j++){
            int32_t u[64]={0},v[64]={0};
            if(a.decompose_char(cp,u,64,flags[j],NULL)!=b.decompose_char(cp,v,64,flags[j],NULL)
                ||memcmp(u,v,sizeof(u))) mismatch("decompose_char",cp);
        }
    }
    puts("1114112 code point indices and 4 out-of-range boundary values agree");
}
