/* Compare loaded code against an out-of-place control/newline specification. */
#include "utf8proc.h"
#include <assert.h>
#include <dlfcn.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

static const int32_t alphabet[] = {
    INT32_MIN, -2, -1, 0, 8, 9, 10, 11, 12, 13, 14, 31, 32,
    126, 127, 132, 133, 134, 159, 160, 0x2028, 0x2029, INT32_MAX
};
enum { MAX_WORDS = 4, CLASSES = sizeof(alphabet) / sizeof(alphabet[0]) };

static size_t expected(const int32_t *input, size_t n, unsigned options, int32_t *output) {
    if (!(options & (UTF8PROC_NLF2LF | UTF8PROC_STRIPCC))) return n;
    const int32_t newline[] = {32, 0x2028, 0x2029, 10};
    unsigned mode = !!(options & UTF8PROC_NLF2LS) + 2 * !!(options & UTF8PROC_NLF2PS);
    size_t write = 0;
    for (size_t i = 0; i < n; ++i) {
        int32_t cp = input[i];
        if (cp == 13 && i + 1 < n && input[i+1] == 10) ++i;
        if (cp == 13 || cp == 10 || cp == 133 ||
            ((options & UTF8PROC_STRIPCC) && (cp == 11 || cp == 12))) {
            output[write++] = newline[mode];
        } else if ((options & UTF8PROC_STRIPCC) && ((uint32_t)cp < 32 || (cp >= 127 && cp <= 159))) {
            if (cp == 9) output[write++] = 32;
            else if ((options & UTF8PROC_CHARBOUND) && write && output[write-1] == -1) --write;
        } else {
            output[write++] = cp;
        }
    }
    return write;
}

int main(int argc, char **argv) {
    if (argc != 2) return 2;
    void *lib = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    assert(lib);
    __typeof__(utf8proc_normalize_utf32) *run = dlsym(lib, "utf8proc_normalize_utf32");
    assert(run);
    unsigned long cases = 0;
    size_t combinations = 1;
    for (size_t n = 0; n <= MAX_WORDS; ++n, combinations *= CLASSES) {
        for (size_t seq = 0; seq < combinations; ++seq) {
            int32_t source[MAX_WORDS+2] = {0x12345678, 44, 55, 66, 77, 0x23456789};
            size_t digits = seq;
            for (size_t i = 0; i < n; ++i, digits /= CLASSES)
                source[i+1] = alphabet[digits % CLASSES];
            for (unsigned flags = 0; flags < 16; ++flags) {
                unsigned options = ((flags & 1) ? UTF8PROC_NLF2LS : 0) |
                    ((flags & 2) ? UTF8PROC_NLF2PS : 0) | ((flags & 4) ? UTF8PROC_STRIPCC : 0) |
                    ((flags & 8) ? UTF8PROC_CHARBOUND : 0);
                int32_t want[MAX_WORDS+2], actual[MAX_WORDS+2];
                memcpy(want, source, sizeof(want));
                memcpy(actual, source, sizeof(actual));
                size_t len = expected(source+1, n, options, want+1);
                ptrdiff_t result = run(actual+1, n, options);
                if (result != (ptrdiff_t)len || memcmp(want, actual, sizeof(actual))) {
                    fprintf(stderr, "length=%zu sequence=%zu options=%u result=%td expected=%zu\n",
                            n, seq, options, result, len);
                    return 1;
                }
                ++cases;
            }
        }
    }
    printf("%lu\n", cases);
    return 0;
}
