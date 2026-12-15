#define _LARGEFILE64_SOURCE 1
#include "zlib.h"
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

static int compare_lengths(const void *a, const void *b) {
    int64_t left = *(const int64_t *)a, right = *(const int64_t *)b;
    return (left > right) - (left < right);
}

int main(void) {
    int64_t lengths[193] = {INT64_MIN, -1, 0, INT64_MAX};
    size_t count = 4;
    const uLong pairs[][2] = {
        {0, 0}, {0xffffffffUL, 0x01234567UL},
        {0x87654321fedcba98UL, 0xaabbccdd11223344UL}
    };
    for (int bit = 0; bit < 63; ++bit)
        for (int delta = -1; delta <= 1; ++delta)
            lengths[count++] = (INT64_C(1) << bit) + delta;
    qsort(lengths, count, sizeof(lengths[0]), compare_lengths);
    for (size_t i = 0; i < count; ++i) {
        if (i && lengths[i] == lengths[i-1]) continue;
        int64_t length = lengths[i];
        uLong op = crc32_combine_gen(length);
        if (op != crc32_combine_gen64(length)) return 1;
        for (size_t j = 0; j < sizeof(pairs)/sizeof(pairs[0]); ++j) {
            uLong a = pairs[j][0], b = pairs[j][1];
            uLong result = crc32_combine_op(a, b, op);
            if (result != crc32_combine(a, b, length) ||
                result != crc32_combine64(a, b, length)) return 2;
            printf("%lld %lx %lx %lx %lx\n", (long long)length, a, b, op, result);
        }
    }
    return ferror(stdout) != 0;
}
