#include "lz4hc.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(void) {
    char *src = malloc(131073), *encoded = malloc(LZ4_compressBound(131073));
    if (!src || !encoded) return 1;
    for (int i = 0; i < 131073; ++i) src[i] = (char)((i % 997) ^ (i / 9051));
    for (int level = 1; level <= 12; ++level) {
        LZ4_streamHC_t *stream = LZ4_createStreamHC();
        if (!stream) return 2;
        LZ4_resetStreamHC_fast(stream, level);
        for (int n = 0; n < 4; ++n) {
            int len = (int[]){0,173,32769,131073}[n];
            int size = LZ4_compress_HC(src, encoded, len, LZ4_compressBound(len), level);
            if (size <= 0 || fwrite(encoded, 1, size, stdout) != (size_t)size) return 3;
        }
        for (int i = 0; i < 3; ++i) {
            int size = LZ4_compress_HC_continue(stream, src+i*37001, encoded, 37001, LZ4_compressBound(37001));
            if (size <= 0 || fwrite(encoded, 1, size, stdout) != (size_t)size) return 4;
        }
        LZ4_freeStreamHC(stream);
    }
    free(src);
    free(encoded);
    return 0;
}
