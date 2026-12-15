/* Record the caller-visible deflate state while draining through tiny buffers. */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <zlib.h>

static void observe(z_stream *s) {
    unsigned count = ~0u;
    int bits = -1, used = -1;
    if (deflatePending(s, &count, &bits) != Z_OK || deflateUsed(s, &used) != Z_OK)
        exit(2);
    unsigned count_only = ~0u;
    int bits_only = -1;
    if (deflatePending(s, &count_only, NULL) != Z_OK || count_only != count ||
        deflatePending(s, NULL, &bits_only) != Z_OK || bits_only != bits ||
        deflatePending(s, NULL, NULL) != Z_OK || deflateUsed(s, NULL) != Z_OK)
        exit(3);
    printf("state %lu %lu %u %d %d\n", s->total_in, s->total_out, count, bits, used);
}

static void session(int wrap, int level, int capacity) {
    z_stream s = {0};
    unsigned char input[4096], out[31];
    for (size_t i = 0; i < sizeof(input); i++)
        input[i] = (unsigned char)((i % 509 < 420) ? (i % 13) : (i * 61 + i/19));
    if (deflateInit2(&s, level, Z_DEFLATED, wrap, 8, Z_DEFAULT_STRATEGY) != Z_OK)
        exit(4);
    printf("session %d %d %d\n", wrap, level, capacity);
    observe(&s);
    if (deflateTune(&s, 4, 16, 32, 64) != Z_OK) exit(5);
    const int flushes[] = {Z_NO_FLUSH, Z_BLOCK, Z_FINISH};
    size_t pos = 0;
    for (unsigned step = 0; step < 3; step++) {
        s.next_in = input + pos;
        s.avail_in = step < 2 ? 1024 : sizeof(input) - pos;
        pos += s.avail_in;
        int ret;
        do {
            s.next_out = out;
            s.avail_out = capacity;
            ret = deflate(&s, flushes[step]);
            if (ret != Z_OK && ret != Z_STREAM_END && ret != Z_BUF_ERROR) exit(6);
            unsigned produced = capacity - s.avail_out;
            printf("deflate %d %d %u ", flushes[step], ret, produced);
            for (unsigned i = 0; i < produced; i++) printf("%02x", out[i]);
            putchar('\n');
            observe(&s);
            if (ret == Z_BUF_ERROR && (s.avail_in || step == 2)) exit(7);
        } while (ret != Z_STREAM_END && (s.avail_in || !s.avail_out || step == 2));
    }
    if (deflateEnd(&s) != Z_OK) exit(8);
    unsigned count = 123;
    int bits = 456, used = 789;
    if (deflatePending(&s, &count, &bits) != Z_STREAM_ERROR ||
        deflateUsed(&s, &used) != Z_STREAM_ERROR || deflateTune(&s, 1, 2, 3, 4) != Z_STREAM_ERROR ||
        count != 123 || bits != 456 || used != 789) exit(9);
}

int main(void) {
    const int wraps[] = {-15, 15, 31};
    const int levels[] = {0, 1, 6, 9};
    const int capacities[] = {1, 7, 31};
    for (unsigned i = 0; i < 3; i++)
        for (unsigned j = 0; j < 4; j++)
            for (unsigned k = 0; k < 3; k++) session(wraps[i], levels[j], capacities[k]);
    return ferror(stdout) ? 10 : 0;
}
