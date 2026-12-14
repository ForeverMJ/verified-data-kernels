#include "zlib.h"
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>

typedef struct {
    unsigned char *data;
    size_t size, pos;
    unsigned chunk;
} source_t;

static unsigned provide(void *ctx, z_const unsigned char **next) {
    source_t *src=ctx;
    size_t n=src->size-src->pos;
    if (n>src->chunk) n=src->chunk;
    *next=src->data+src->pos;
    src->pos+=n;
    return (unsigned)n;
}

static int consume(void *ctx, unsigned char *data, unsigned n) {
    size_t *written=ctx;
    *written+=n;
    return fwrite(data,1,n,stdout)!=n;
}

int main(int argc,char **argv) {
    for (int file=1;file<argc;++file) {
        FILE *fp=fopen(argv[file],"rb");
        if (!fp || fseek(fp,0,SEEK_END)) return 1;
        long size=ftell(fp);
        if (size<0 || fseek(fp,0,SEEK_SET)) return 2;
        unsigned char *data=malloc((size_t)size+1);
        if (!data || fread(data,1,(size_t)size,fp)!=(size_t)size) return 3;
        fclose(fp);
        unsigned char window[32768];
        for (unsigned chunk=7;chunk<=1792;chunk*=16) {
            z_stream stream={0};
            source_t src={data,(size_t)size,0,chunk};
            size_t written=0;
            if (inflateBackInit(&stream,15,window)!=Z_OK) return 4;
            int result=inflateBack(&stream,provide,&src,consume,&written);
            if (result!=Z_STREAM_END || inflateBackEnd(&stream)!=Z_OK) return 5;
            fwrite(&written,sizeof(written),1,stdout);
        }
        free(data);
    }
    return ferror(stdout)!=0;
}
