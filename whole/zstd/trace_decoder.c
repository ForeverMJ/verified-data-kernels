#define ZSTD_STATIC_LINKING_ONLY
#include <zstd.h>
#include "common/zstd_trace.h"
#include <assert.h>
#include <dlfcn.h>
#include <stdio.h>
#include <string.h>

static ZSTD_DCtx *decoder;
static ZSTD_TraceCtx token;
static size_t frame_size, payload_size;
static unsigned starts, ends;

ZSTD_TraceCtx ZSTD_trace_decompress_begin(const ZSTD_DCtx *ctx) {
    assert(ctx == decoder);
    ++starts;
    return token;
}

void ZSTD_trace_decompress_end(ZSTD_TraceCtx ctx, const ZSTD_Trace *trace) {
    assert(ctx && ctx == token && trace->dctx == decoder);
    assert(trace->version == ZSTD_VERSION_NUMBER && trace->streaming == 1);
    assert(!trace->params && !trace->cctx && !trace->dictionaryID &&
           !trace->dictionaryIsCold && !trace->dictionarySize);
    assert(trace->uncompressedSize == payload_size && trace->compressedSize == frame_size);
    ++ends;
}

int main(int argc, char **argv) {
    assert(argc == 2);
    void *image = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    assert(image);
#define LOAD(name) __typeof__(&ZSTD_##name) name = dlsym(image, "ZSTD_" #name); assert(name)
    LOAD(createDCtx); LOAD(freeDCtx); LOAD(decompressBegin);
    LOAD(nextSrcSizeToDecompress); LOAD(decompressContinue);
    decoder = createDCtx();
    assert(decoder);
    unsigned cases = 0;
    for (unsigned enabled = 0; enabled <= 1; ++enabled)
    for (unsigned size = 0; size <= 6; ++size) {
        unsigned char frame[15] = {0x28,0xb5,0x2f,0xfd,0x20,0,1,0,0};
        unsigned char output[8] = {0};
        frame[5] = size;
        frame[6] |= size << 3;
        memcpy(frame+9, "abcdef", size);
        frame_size = 9 + size;
        payload_size = size;
        token = enabled ? 0xfedcba9876543210ULL : 0;
        starts = ends = 0;
        assert(decompressBegin(decoder) == 0 && starts == 1 && ends == 0);
        size_t pos = 0, written = 0, need;
        while ((need = nextSrcSizeToDecompress(decoder)) != 0) {
            assert(pos < frame_size && need <= frame_size-pos && !ends);
            if (pos >= 9) need = 1;
            size_t n = decompressContinue(decoder, output+written, sizeof(output)-written, frame+pos, need);
            assert(n <= size-written);
            pos += need;
            written += n;
        }
        assert(pos == frame_size && written == size && !memcmp(output, "abcdef", size));
        assert(starts == 1 && ends == enabled);
        ++cases;
    }
    assert(freeDCtx(decoder) == 0);
    printf("%u\n", cases);
    return 0;
}
