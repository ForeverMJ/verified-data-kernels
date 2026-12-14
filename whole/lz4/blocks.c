#include <lz4.h>
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
static void emit(const void *p,size_t n){ if(fwrite(p,1,n,stdout)!=n)exit(2); }
int main(void){
    enum { cap=131072 };
    char *src=malloc(cap), *dst=malloc(LZ4_compressBound(cap)), *decoded=malloc(cap);
    if(!src || !dst || !decoded)return 1;
    uint32_t seed=42;
    for(int pattern=0;pattern<3;pattern++){
        for(int i=0;i<cap;i++){
            seed=seed*1664525u+1013904223u;
            src[i]=(char)(pattern==0 ? seed>>24 : pattern==1 ? i%151 : ((i%193)<150?i%13:seed>>24));
        }
        for(int n=0;n<cap;n+=(n<128?1:2089))
            for(int accel=1;accel<=16;accel*=4){
                int c=LZ4_compress_fast(src,dst,n,LZ4_compressBound(n),accel);
                if(c<=0 || LZ4_decompress_safe(dst,decoded,c,n)!=n || memcmp(src,decoded,n)) return 2;
                emit(&c,sizeof(c));emit(dst,(size_t)c);
            }
        LZ4_stream_t enc; LZ4_streamDecode_t dec;
        if(!LZ4_initStream(&enc,sizeof(enc)) || !LZ4_setStreamDecode(&dec,NULL,0))return 3;
        for(int offset=0;offset<cap;offset+=8192){
            int c=LZ4_compress_fast_continue(&enc,src+offset,dst,8192,LZ4_compressBound(8192),1);
            if(c<=0 || LZ4_decompress_safe_continue(&dec,dst,decoded+offset,c,8192)!=8192 ||
                    memcmp(src+offset,decoded+offset,8192))return 4;
            emit(&c,sizeof(c));emit(dst,(size_t)c);
        }
    }
    free(src);free(dst);free(decoded);
    return 0;
}
