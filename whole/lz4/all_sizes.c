#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

typedef int (*size_fn)(int);

int main(int argc, char **argv) {
    if (argc != 3 || sizeof(int) != sizeof(uint32_t)) return 1;
    void *reference = dlopen(argv[1], RTLD_NOW|RTLD_LOCAL|RTLD_DEEPBIND);
    void *candidate = dlopen(argv[2], RTLD_NOW|RTLD_LOCAL|RTLD_DEEPBIND);
    if (!reference || !candidate) return 2;
    const char *names[] = {"LZ4_compressBound", "LZ4_decoderRingBufferSize"};
    for (size_t index=0; index<2; ++index) {
        size_fn a=(size_fn)dlsym(reference,names[index]), b=(size_fn)dlsym(candidate,names[index]);
        if (!a || !b || a==b) return 3;
        for (uint64_t i=0; i<UINT64_C(1)<<32; ++i) {
            uint32_t bits=(uint32_t)i;
            int input;
            memcpy(&input,&bits,sizeof(input));
            if (a(input)!=b(input)) {
                fprintf(stderr,"%s differs at %d\n",names[index],input);
                return 4;
            }
        }
        printf("%s 4294967296 inputs agree\n",names[index]);
        fflush(stdout);
    }
    return 0;
}
