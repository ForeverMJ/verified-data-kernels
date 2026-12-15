/* glibc Linux driver. Interpose only while the tested call and release run. */
#include "utf8proc.h"
#include <assert.h>
#include <dlfcn.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

extern void *__libc_malloc(size_t);
extern void *__libc_realloc(void *, size_t);
extern void __libc_free(void *);

enum mode { INACTIVE, NORMAL, FAIL_ALLOC, FAIL_RESIZE };
static enum mode active;
static unsigned allocations, resizes, releases;
static size_t initial_size, final_size;
static void *owned;

void *malloc(size_t size) {
    if (active == INACTIVE) return __libc_malloc(size);
    ++allocations;
    initial_size = size;
    owned = active == FAIL_ALLOC ? NULL : __libc_malloc(size);
    return owned;
}

void *realloc(void *ptr, size_t size) {
    if (active == INACTIVE) return __libc_realloc(ptr, size);
    if (ptr != owned || !ptr) abort();
    ++resizes;
    final_size = size;
    if (active == FAIL_RESIZE) return NULL;
    void *result = __libc_realloc(ptr, size);
    if (result) owned = result;
    return result;
}

void free(void *ptr) {
    if (active != INACTIVE && ptr) {
        if (ptr != owned) abort();
        ++releases;
        owned = NULL;
    }
    __libc_free(ptr);
}

static unsigned calls;
static int32_t second_value;
static int32_t map_twice(int32_t cp, void *unused) {
    return ++calls == 1 ? cp : second_value;
}

int main(int argc, char **argv) {
    if (argc != 2) return 2;
    void *lib = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    assert(lib);
    __typeof__(utf8proc_map) *map = dlsym(lib, "utf8proc_map");
    __typeof__(utf8proc_free) *release = dlsym(lib, "utf8proc_free");
    assert(map && release);
    const uint8_t input[] = {0xc3, 0x89};
    const uint8_t expected[] = {'e', 0xcc, 0x81, 0};
    for (enum mode test = NORMAL; test <= FAIL_RESIZE; ++test) {
        uint8_t *output = (uint8_t *)(uintptr_t)1;
        allocations = resizes = releases = 0;
        initial_size = final_size = 0;
        active = test;
        ptrdiff_t n = map(input, sizeof(input), &output, UTF8PROC_DECOMPOSE | UTF8PROC_CASEFOLD);
        assert(allocations == 1 && initial_size == 9);
        if (test == FAIL_ALLOC) {
            assert(n == UTF8PROC_ERROR_NOMEM && output == NULL && resizes == 0 && releases == 0);
        } else {
            assert(n == 3 && output && output == owned && !memcmp(output, expected, sizeof(expected)));
            assert(resizes == 1 && final_size == 4 && releases == 0);
            release(output);
            assert(releases == 1 && !owned);
        }
        active = INACTIVE;
        printf("%d %td %u %zu %u %zu %u\n", test, n, allocations, initial_size, resizes, final_size, releases);
    }
    __typeof__(utf8proc_map_custom) *custom = dlsym(lib, "utf8proc_map_custom");
    assert(custom);
    const int32_t replacements[] = {-1, 0x00c9};
    const ptrdiff_t errors[] = {UTF8PROC_ERROR_NOTASSIGNED, UTF8PROC_ERROR_OVERFLOW};
    for (size_t i = 0; i < 2; ++i) {
        uint8_t *output = (uint8_t *)(uintptr_t)1;
        second_value = replacements[i];
        calls = allocations = resizes = releases = 0;
        initial_size = final_size = 0;
        active = NORMAL;
        ptrdiff_t n = custom((const uint8_t *)"x", 1, &output, UTF8PROC_DECOMPOSE, map_twice, NULL);
        active = INACTIVE;
        assert(calls == 2 && n == errors[i] && !output && !owned);
        assert(allocations == 1 && initial_size == 5 && releases == 1 && resizes == 0);
        printf("callback %d %td %u %zu %u %u\n", second_value, n, allocations, initial_size, resizes, releases);
    }
    return 0;
}
