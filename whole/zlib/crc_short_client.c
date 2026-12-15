#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <zlib.h>

static uint32_t expected(unsigned long initial, const unsigned char *input, size_t length) {
    uint32_t value = ~(uint32_t)initial;
    for (size_t i = 0; i < length; ++i) {
        value ^= input[i];
        for (unsigned bit = 0; bit < 8; ++bit)
            value = (value >> 1) ^ ((value & 1) ? UINT32_C(0xedb88320) : 0);
    }
    return ~value;
}

static int check(unsigned long seed, const unsigned char *p, unsigned length) {
    uint32_t want = expected(seed, p, length);
    unsigned long a = crc32(seed, p, length);
    unsigned long b = crc32_z(seed, p, length);
    if (a == want && b == want) return 1;
    fprintf(stderr, "length %u seed %lx: expected %" PRIx32 ", got %lx and %lx\n",
            length, seed, want, a, b);
    return 0;
}

int main(void) {
    const unsigned long seeds[] = {0, 1, 0xffffffffUL, 0x0123456789abcdefUL, ~0UL};
    unsigned char input[4] = {0};
    unsigned cases = 0;
    for (size_t s = 0; s < sizeof seeds / sizeof *seeds; ++s) {
        unsigned long seed = seeds[s];
        if (crc32(seed, Z_NULL, 0) || crc32_z(seed, Z_NULL, 0)) return 1;
        ++cases;
        for (unsigned n = 0; n <= 2; ++n) {
            for (unsigned word = 0; word < (1u << (8*n)); ++word) {
                input[0] = (unsigned char)word;
                input[1] = (unsigned char)(word >> 8);
                if (!check(seed, input, n)) return 1;
                ++cases;
            }
        }
        for (unsigned n = 3; n <= 4; ++n) {
            for (unsigned pos = 0; pos < n; ++pos) {
                for (unsigned i = 0; i < n; ++i) input[i] = (unsigned char)(71*i+23);
                for (unsigned byte = 0; byte < 256; ++byte) {
                    input[pos] = (unsigned char)byte;
                    if (!check(seed, input, n)) return 1;
                    ++cases;
                }
            }
        }
    }
    printf("%u cases\n", cases);
    return 0;
}
