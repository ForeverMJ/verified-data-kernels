/* Exercise the in-place loop at each possible gap of 0..4 bytes between
   the write cursor and the next input, with further input still to read. */
#include "utf8proc.h"
#include <assert.h>
#include <dlfcn.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static size_t append(uint8_t *out, int32_t cp, unsigned options) {
    if (cp == -1 && (options & UTF8PROC_CHARBOUND)) {
        out[0] = 0xff;
        return 1;
    }
    if (cp < 0 || cp > 0x10ffff) return 0;
    if (cp < 0x80) {
        out[0] = (uint8_t)cp;
        return 1;
    }
    unsigned n = cp < 0x800 ? 2 : cp < 0x10000 ? 3 : 4;
    uint32_t v = (uint32_t)cp;
    for (unsigned i = n-1; i > 0; --i) {
        out[i] = 0x80 | (v & 63);
        v >>= 6;
    }
    out[0] = (n == 2 ? 0xc0 : n == 3 ? 0xe0 : 0xf0) | v;
    return n;
}

static void check(__typeof__(utf8proc_reencode) *run, int32_t prefix, int32_t cp, unsigned options) {
    int32_t buffer[] = {INT32_MIN, prefix, cp, 0x1f642, -1, 0x41, INT32_MAX, INT32_MAX};
    int32_t expected[8];
    memcpy(expected, buffer, sizeof(buffer));
    uint8_t *out = (uint8_t *)(expected + 1);
    size_t written = 0;
    for (unsigned i = 1; i <= 5; ++i)
        written += append(out + written, buffer[i], options);
    out[written] = 0;
    ptrdiff_t n = run(buffer + 1, 5, options);
    if (n != (ptrdiff_t)written || memcmp(buffer, expected, sizeof(buffer))) {
        fprintf(stderr, "prefix=%d cp=%d options=%u result=%td expected=%zu\n", prefix, cp, options, n, written);
        abort();
    }
}

int main(int argc, char **argv) {
    if (argc != 2) return 2;
    void *lib = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    assert(lib);
    __typeof__(utf8proc_reencode) *run = dlsym(lib, "utf8proc_reencode");
    assert(run);
    const int32_t prefixes[] = {0x10000, 0x800, 0x80, 0, -2};
    const int32_t edges[] = {INT32_MIN, -2, -1, 0x110000, INT32_MAX};
    unsigned long cases = 0;
    for (unsigned mode = 0; mode < 2; ++mode) {
        unsigned options = mode ? UTF8PROC_CHARBOUND : 0;
        for (unsigned i = 0; i < sizeof(prefixes)/sizeof(*prefixes); ++i) {
            for (int32_t cp = 0; cp <= 0x10ffff; ++cp) {
                check(run, prefixes[i], cp, options);
                ++cases;
            }
            for (unsigned j = 0; j < sizeof(edges)/sizeof(*edges); ++j) {
                check(run, prefixes[i], edges[j], options);
                ++cases;
            }
        }
    }
    printf("%lu\n", cases);
    return 0;
}
