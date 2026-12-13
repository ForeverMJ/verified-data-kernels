// Integration oracle for real upstream images and compressed data.
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#define STB_IMAGE_IMPLEMENTATION
#include "stb_image.h"
#include "png.h"
#include "lz4.h"
#define XXH_INLINE_ALL
#include "xxhash.h"

int main(int argc, char **argv) {
    if (argc < 3) return 2;
    if (!strcmp(argv[1],"lz4") || !strcmp(argv[1],"xxhash")) {
        FILE *file=fopen(argv[2],"rb");
        if (!file || fseek(file,0,SEEK_END)) return 1;
        long len=ftell(file);
        if (len<=0 || len>10000000 || fseek(file,0,SEEK_SET)) return 1;
        char *data=malloc(len);
        if (!data || fread(data,1,len,file)!=(size_t)len) return 1;
        fclose(file);
        if (!strcmp(argv[1],"xxhash")) {
            printf("%08x\n",(unsigned)XXH32(data,len,0));
        } else {
            if (argc!=4) return 2;
            int bound=atoi(argv[3]);
            if (bound<=0 || bound!=LZ4_compressBound((int)len)) return 1;
            char *compressed=malloc(bound), *decoded=malloc(len);
            if (!compressed || !decoded) return 1;
            int size=LZ4_compress_default(data,compressed,(int)len,bound);
            if (!size || LZ4_decompress_safe(compressed,decoded,size,(int)len)!=len || memcmp(data,decoded,len)) return 1;
            free(compressed); free(decoded);
        }
        free(data);return 0;
    }
    int x,y,n;
    int channels=!strcmp(argv[1],"rgb")?3:!strcmp(argv[1],"gray")?1:4;
    unsigned char *p=stbi_load(argv[2],&x,&y,&n,channels);
    if (!p) return 1;
    if (!strcmp(argv[1],"flat")) {
        for (int i=0; i<x*y; ++i) for (int j=0;j<3;++j) {
            png_byte val;
            png_composite(val,p[i*4+j],p[i*4+3],255);
            if (putchar(val)==EOF) return 1;
        }
    } else if (fwrite(p,channels,(size_t)x*y,stdout)!=(size_t)x*y) return 1;
    stbi_image_free(p);
    return 0;
}
