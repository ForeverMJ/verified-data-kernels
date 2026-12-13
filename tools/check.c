#include <stdint.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
extern uint64_t reference(uint32_t x);
extern uint64_t candidate(uint32_t x);
int main(int argc, char **argv) {
    if (argc < 2 || argc > 3) return 2;
    uint64_t limit = strtoull(argv[1], NULL, 10);
    if (!limit || limit > (UINT64_C(1) << 32)) return 2;
    int mutate = argc == 3 && strcmp(argv[2], "mutate") == 0;
    for (uint64_t i = 0; i < limit; ++i) {
        uint64_t a = reference((uint32_t)i);
        uint64_t b = candidate((uint32_t)i) ^ (uint64_t)(mutate && i == 13);
        if (a != b) {
            printf("{\"status\":\"different\",\"input\":%"PRIu64",\"expected\":%"PRIu64",\"actual\":%"PRIu64"}\n", i,a,b);
            return 1;
        }
    }
    printf("{\"status\":\"exhaustive_match\",\"inputs\":%"PRIu64"}\n",limit);
    return 0;
}
