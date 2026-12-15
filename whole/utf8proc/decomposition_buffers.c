#define _GNU_SOURCE
#include "utf8proc.h"
#include <dlfcn.h>
#include <inttypes.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

typedef utf8proc_ssize_t (*decomposer)(int32_t, int32_t *, utf8proc_ssize_t,
                                      unsigned int, int32_t *);

/* Each provider has its own ELF namespace, including its recursive PLT calls. */
static decomposer load(const char *path) {
    void *lib = dlmopen(LM_ID_NEWLM, path, RTLD_NOW | RTLD_LOCAL);
    if (!lib) return NULL;
    return (decomposer)dlsym(lib, "utf8proc_decompose_char");
}

int main(int argc, char **argv) {
    if (argc != 3) return 2;
    decomposer ref = load(argv[1]), rust = load(argv[2]);
    if (!ref || !rust) return 2;
    const unsigned int modes[] = {
        UTF8PROC_DECOMPOSE, UTF8PROC_DECOMPOSE | UTF8PROC_COMPAT,
        UTF8PROC_CASEFOLD, UTF8PROC_DECOMPOSE | UTF8PROC_COMPAT | UTF8PROC_CASEFOLD,
        UTF8PROC_DECOMPOSE | UTF8PROC_COMPAT | UTF8PROC_CASEFOLD | UTF8PROC_CHARBOUND
    };
    long page_size = sysconf(_SC_PAGESIZE);
    if (page_size <= 0) return 2;
    int32_t *guard = mmap(NULL, (size_t)page_size, PROT_NONE,
                          MAP_ANONYMOUS | MAP_PRIVATE, -1, 0);
    if (guard == MAP_FAILED) return 2;
    uint64_t queries = 0, buffers = 0;
    for (size_t m = 0; m < sizeof(modes)/sizeof(modes[0]); ++m) {
        for (int32_t cp = 0; cp < 0x110000; ++cp) {
            int32_t state = 0, other = 0;
            ptrdiff_t n = ref(cp, NULL, 0, modes[m], &state);
            ptrdiff_t actual = rust(cp, NULL, 0, modes[m], &other);
            if (n != actual || state != other || n < 0 || n > 60) {
                fprintf(stderr, "length/state mismatch U+%04X mode %u\n", cp, modes[m]);
                return 1;
            }
            /* A zero-room subcall may receive a nonnull output pointer in C
               and NULL in Rust. No read or write of the protected page is valid. */
            int32_t ref_guard_state = 0, rust_guard_state = 0;
            ptrdiff_t ref_guard = ref(cp, guard, 0, modes[m], &ref_guard_state);
            ptrdiff_t rust_guard = rust(cp, guard, 0, modes[m], &rust_guard_state);
            if (ref_guard != n || rust_guard != n ||
                ref_guard_state != state || rust_guard_state != state) {
                fprintf(stderr, "zero-room pointer mismatch U+%04X mode %u\n", cp, modes[m]);
                return 1;
            }
            ++queries;
            for (ptrdiff_t cap = 0; cap <= n + 1; ++cap) {
                int32_t left[64], right[64];
                memset(left, 0xa5, sizeof(left));
                memcpy(right, left, sizeof(left));
                state = other = 0;
                ptrdiff_t l = ref(cp, left+1, cap, modes[m], &state);
                ptrdiff_t r = rust(cp, right+1, cap, modes[m], &other);
                if (l != n || r != n || state != other || memcmp(left, right, sizeof(left))) {
                    fprintf(stderr, "output mismatch U+%04X mode %u capacity %td\n", cp, modes[m], cap);
                    return 1;
                }
                for (size_t k = 0; k < sizeof(left)/sizeof(left[0]); ++k) {
                    if ((k == 0 || k > (size_t)cap) && (uint32_t)left[k] != UINT32_C(0xa5a5a5a5))
                        return 1;
                }
                ++buffers;
            }
        }
    }
    if (munmap(guard, (size_t)page_size) != 0) return 2;
    printf("{\"zeroRoomProtectedPointerPairs\":%" PRIu64 ",\"lengthQueries\":%" PRIu64 ",\"bufferComparisons\":%" PRIu64 "}\n", queries, queries, buffers);
    return 0;
}
