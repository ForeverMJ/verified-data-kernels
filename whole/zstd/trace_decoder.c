#define ZSTD_STATIC_LINKING_ONLY
#include <zstd.h>
#include "common/zstd_trace.h"
#include <assert.h>
#include <dlfcn.h>
#include <stdio.h>
#include <stdint.h>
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
    /* Low 32 bits of seed-zero XXH64 for the indicated prefix of "abcdef". */
    const uint32_t checksums[] = {0x51d8e999, 0xa98c6e5b, 0x92d04a61, 0xad770999,
                                  0xd25d92cc, 0x0c8dc7eb, 0xc423144d};
    enum { absent, valid, corrupt };
    for (unsigned trailer = absent; trailer <= corrupt; ++trailer)
    for (unsigned enabled = 0; enabled <= 1; ++enabled)
    for (unsigned size = 0; size <= 6; ++size) {
        unsigned char frame[19] = {0x28,0xb5,0x2f,0xfd,0x20,0,1,0,0};
        unsigned char output[8] = {0};
        frame[5] = size;
        frame[6] |= size << 3;
        memcpy(frame+9, "abcdef", size);
        frame_size = 9 + size;
        if (trailer != absent) {
            frame[4] |= 4;
            uint32_t value = checksums[size] ^ (trailer == corrupt);
            for (unsigned i = 0; i < 4; ++i)
                frame[frame_size++] = (unsigned char)(value >> (8*i));
        }
        payload_size = size;
        token = enabled ? 0xfedcba9876543210ULL : 0;
        starts = ends = 0;
        assert(decompressBegin(decoder) == 0 && starts == 1 && ends == 0);
        size_t pos = 0, written = 0, need;
        while ((need = nextSrcSizeToDecompress(decoder)) != 0) {
            assert(pos < frame_size && need <= frame_size-pos && !ends);
            if (pos >= 9 && pos < 9+size) need = 1;
            size_t n = decompressContinue(decoder, output+written, sizeof(output)-written, frame+pos, need);
            pos += need;
            if (trailer == corrupt && pos == frame_size) {
                assert(need == 4 && n == (size_t)-22);
                assert(nextSrcSizeToDecompress(decoder) == 4);
                break;
            }
            assert(n <= size-written);
            written += n;
        }
        assert(pos == frame_size && written == size && !memcmp(output, "abcdef", size));
        assert(starts == 1 && ends == (enabled && trailer != corrupt));
        ++cases;
    }
    assert(freeDCtx(decoder) == 0);
    printf("%u\n", cases);
    return 0;
}
