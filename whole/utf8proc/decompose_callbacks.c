#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#include "utf8proc.h"

enum { WORDS = 24, CALLS = 12 };
typedef struct {
    int32_t argument;
    int32_t words[WORDS];
} observation;
typedef struct {
    uint8_t input[16];
    int32_t words[WORDS];
    observation events[CALLS];
    unsigned count;
    unsigned behavior;
} session;

static int32_t callback(int32_t cp, void *opaque) {
    session *s = opaque;
    if (s->count == CALLS) abort();
    observation *event = &s->events[s->count++];
    event->argument = cp;
    memcpy(event->words, s->words, sizeof(s->words));
    if (s->behavior == 1 && s->count == 1)
        s->input[1] = 'Z'; /* Next decode must see this write. */
    if (s->behavior == 2 && s->count == 2)
        return 0x378; /* Unassigned, exercises REJECTNA after an earlier store. */
    if (cp == 'X') return 0xfb03; /* Expands to three words under NFKD. */
    return cp;
}

typedef __typeof__(utf8proc_decompose_custom) *decompose;
static decompose load(const char *path) {
    void *handle = dlmopen(LM_ID_NEWLM, path, RTLD_NOW | RTLD_LOCAL);
    if (!handle) { fprintf(stderr, "%s\n", dlerror()); exit(2); }
    decompose func = (decompose)dlsym(handle, "utf8proc_decompose_custom");
    if (!func) exit(2);
    return func;
}

/* Successful completion sorts the two marks. An error must leave the
   already emitted C/Rust prefix in its pre-sort order. */
static unsigned check_error_prefixes(decompose providers[2]) {
    const uint8_t inputs[][16] = {"XA\xcc\x81\xcc\xa7", "XA\xcc\x81\xcc\xa7\xff",
                                  "XA\xcc\x81\xcc\xa7\xcd\xb8"};
    const int lengths[] = {6, 7, 8};
    const int results[] = {6, UTF8PROC_ERROR_INVALIDUTF8, UTF8PROC_ERROR_NOTASSIGNED};
    const int32_t prefix[] = {'f', 'f', 'i', 'A', 0x301, 0x327};
    const unsigned options = UTF8PROC_DECOMPOSE | UTF8PROC_COMPAT | UTF8PROC_REJECTNA;
    unsigned cases = 0;
    for (unsigned input = 0; input < 3; ++input)
    for (int nul = 0; nul <= 1; ++nul)
    for (int cap = 0; cap <= 7; ++cap) {
        for (unsigned k = 0; k < 2; ++k) {
            session s = {0};
            memcpy(s.input, inputs[input], sizeof(s.input));
            for (int i = 0; i < WORDS; ++i) s.words[i] = 0x12347000 + i;
            ptrdiff_t result = providers[k](s.input, lengths[input], s.words+1, cap,
                options | (nul ? UTF8PROC_NULLTERM : 0), callback, &s);
            if (result != results[input] || s.count != (input == 2 ? 5u : 4u)) abort();
            for (int i = 0; i < WORDS; ++i) {
                int32_t expected = 0x12347000 + i;
                if (i >= 1 && i <= cap && i <= 6) {
                    int index = i-1;
                    if (input == 0 && cap >= 6 && index >= 4) index = 9-index;
                    expected = prefix[index];
                }
                if (s.words[i] != expected) abort();
            }
        }
        ++cases;
    }
    return cases;
}

static int32_t unexpected_callback(int32_t cp, void *opaque) {
    (void)cp;
    (void)opaque;
    abort();
}

static unsigned check_early_exits(decompose providers[2]) {
    long page = sysconf(_SC_PAGESIZE);
    if (page <= 0) abort();
    void *guard = mmap(NULL, (size_t)page, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (guard == MAP_FAILED) abort();
    const ptrdiff_t lengths[] = {INTPTR_MIN, -1, 0, 1};
    const uint8_t empty[] = {0};
    unsigned cases = 0;
    for (unsigned mask = 0; mask < 16; ++mask) {
        unsigned options = (mask & 1 ? UTF8PROC_COMPOSE : 0) |
                           (mask & 2 ? UTF8PROC_DECOMPOSE : 0) |
                           (mask & 4 ? UTF8PROC_STRIPMARK : 0) |
                           (mask & 8 ? UTF8PROC_NULLTERM : 0);
        int invalid = (mask & 3) == 3 || ((mask & 4) && !(mask & 3));
        for (size_t i = 0; i < sizeof(lengths)/sizeof(*lengths); ++i) {
            if (!invalid && !(mask & 8) && lengths[i] > 0) continue;
            const uint8_t *input = (!invalid && (mask & 8)) ? empty : guard;
            for (unsigned k = 0; k < 2; ++k) {
                ptrdiff_t result = providers[k](input, lengths[i], guard, 1, options,
                                                unexpected_callback, guard);
                if (result != (invalid ? UTF8PROC_ERROR_INVALIDOPTS : 0)) abort();
            }
            ++cases;
        }
    }
    if (munmap(guard, (size_t)page)) abort();
    return cases;
}

static unsigned check_input_page_end(decompose providers[2]) {
    long page = sysconf(_SC_PAGESIZE);
    if (page <= 0) abort();
    uint8_t *memory = mmap(NULL, 2*(size_t)page, PROT_READ | PROT_WRITE,
                           MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (memory == MAP_FAILED || mprotect(memory+page, (size_t)page, PROT_NONE)) abort();
    const uint8_t samples[][4] = {{0xc2,0xa2}, {0xe2,0x82,0xac}, {0xf0,0x9f,0x98,0x80}};
    const int32_t scalars[] = {0xa2, 0x20ac, 0x1f600};
    unsigned cases = 0;
    for (int width = 2; width <= 4; ++width)
    for (int supplied = 1; supplied <= width; ++supplied)
    for (int nul = 0; nul <= 1; ++nul) {
        uint8_t *start = memory + page - (1 + supplied + nul);
        start[0] = 'A';
        memcpy(start+1, samples[width-2], (size_t)supplied);
        if (nul) start[1+supplied] = 0;
        for (unsigned k = 0; k < 2; ++k) {
            int32_t words[3] = {-1, -1, -1};
            ptrdiff_t result = providers[k](start, nul ? -1 : 1+supplied, words, 3,
                                            nul ? UTF8PROC_NULLTERM : 0, NULL, NULL);
            int complete = supplied == width;
            if (result != (complete ? 2 : UTF8PROC_ERROR_INVALIDUTF8) ||
                words[0] != 'A' || words[1] != (complete ? scalars[width-2] : -1) ||
                words[2] != -1) abort();
        }
        ++cases;
    }
    if (munmap(memory, 2*(size_t)page)) abort();
    return cases;
}

/* UTF-8 input may view the object representation of the aligned word buffer.
   Re-read the next byte after each output store, including in the oracle. */
static unsigned check_shared_buffer(decompose providers[2]) {
    unsigned cases = 0;
    for (int start = 12; start <= 19; ++start)
    for (int dst = 2; dst <= 6; ++dst)
    for (int capacity = 0; capacity <= 6; ++capacity)
    for (int nul = 0; nul <= 1; ++nul) {
        session initial = {0}, oracle;
        memcpy((unsigned char *)initial.words + start, "ABCDE", 6);
        oracle = initial;
        unsigned char *bytes = (unsigned char *)oracle.words + start;
        while (nul || oracle.count < 5) {
            unsigned i = oracle.count;
            if (i >= CALLS) abort();
            int32_t cp = bytes[i];
            if (nul && !cp) break;
            oracle.events[i].argument = cp;
            memcpy(oracle.events[i].words, oracle.words, sizeof(oracle.words));
            if ((int)i < capacity) oracle.words[dst+i] = cp;
            ++oracle.count;
        }
        for (unsigned k = 0; k < 2; ++k) {
            session actual = initial;
            ptrdiff_t result = providers[k]((unsigned char *)actual.words + start, 5,
                actual.words + dst, capacity, nul ? UTF8PROC_NULLTERM : 0, callback, &actual);
            if (result != (ptrdiff_t)oracle.count || actual.count != oracle.count ||
                memcmp(actual.words, oracle.words, sizeof(oracle.words)) ||
                memcmp(actual.events, oracle.events, oracle.count * sizeof(observation))) abort();
        }
        ++cases;
    }
    return cases;
}

static int32_t replace_prefix(int32_t cp, void *opaque) {
    session *s = opaque;
    if (++s->count == 2) {
        if (cp != 0x327 || s->words[1] != 'A') abort();
        s->words[1] = 0x301;
    }
    return cp;
}

/* A callback changes the first output word into a combining mark. The
   normalizer must order the resulting buffer, including that mutation. */
static unsigned check_callback_writes(decompose providers[2]) {
    unsigned cases = 0;
    const uint8_t input[] = {'A', 0xcc, 0xa7, 0xff, 0};
    for (unsigned invalid = 0; invalid <= 1; ++invalid)
    for (int cap = 1; cap <= 3; ++cap) {
        for (unsigned k = 0; k < 2; ++k) {
            session s = {0};
            ptrdiff_t result = providers[k](input, invalid ? 4 : 3, s.words+1, cap,
                UTF8PROC_DECOMPOSE, replace_prefix, &s);
            int sorted = !invalid && cap >= 2;
            int32_t expected[WORDS] = {0};
            expected[1] = sorted ? 0x327 : 0x301;
            if (cap >= 2) expected[2] = sorted ? 0x301 : 0x327;
            if (result != (invalid ? UTF8PROC_ERROR_INVALIDUTF8 : 2) ||
                s.count != 2 || memcmp(s.words, expected, sizeof(expected))) abort();
        }
        ++cases;
    }
    return cases;
}

int main(int argc, char **argv) {
    if (argc != 3) return 2;
    decompose providers[] = {load(argv[1]), load(argv[2])};
    const uint8_t inputs[][16] = {"XXA\xcc\x81\xcc\xa7", "X\0X", "X\xe2\x82", "X\xff", ""};
    const int lengths[] = {7, 3, 3, 2, 0};
    const unsigned options[] = {0, UTF8PROC_DECOMPOSE | UTF8PROC_COMPAT,
        UTF8PROC_DECOMPOSE | UTF8PROC_CHARBOUND, UTF8PROC_REJECTNA,
        UTF8PROC_COMPOSE | UTF8PROC_DECOMPOSE};
    unsigned cases = 0, calls = 0, invalid = 0, rejected = 0;
    for (unsigned i = 0; i < sizeof(lengths)/sizeof(*lengths); i++)
    for (unsigned j = 0; j < sizeof(options)/sizeof(*options); j++)
    for (int nul = 0; nul <= 1; nul++)
    for (int cap = -1; cap <= 14; cap++)
    for (unsigned behavior = 0; behavior < 3; behavior++) {
        session states[2] = {0};
        ptrdiff_t results[2];
        for (unsigned k = 0; k < 2; k++) {
            session *s = &states[k];
            memcpy(s->input, inputs[i], sizeof(s->input));
            s->behavior = behavior;
            for (int w = 0; w < WORDS; w++) s->words[w] = 0x12347000 + w;
            /* cap=-1 selects a NULL, zero-sized length query. */
            results[k] = providers[k](s->input, lengths[i], cap < 0 ? NULL : s->words+1,
                                      cap < 0 ? 0 : cap, options[j] | (nul ? UTF8PROC_NULLTERM : 0),
                                      callback, s);
            for (int w = 0; w < WORDS; w++)
                if ((w == 0 || w > cap) && s->words[w] != 0x12347000 + w) return 1;
        }
        if (results[0] != results[1] || states[0].count != states[1].count ||
            memcmp(states[0].events, states[1].events, states[0].count * sizeof(observation)) ||
            memcmp(states[0].words, states[1].words, sizeof(states[0].words))) {
            fprintf(stderr,"fixture=%u options=%u nul=%d cap=%d behavior=%u\n",i,options[j],nul,cap,behavior);
            return 1;
        }
        if (i == 0 && j == 1 && behavior == 1) {
            if (states[0].count < 2 || states[0].events[1].argument != 'Z') return 1;
            if (cap >= 3 && (states[0].events[1].words[1] != 'f' ||
                states[0].events[1].words[2] != 'f' || states[0].events[1].words[3] != 'i')) return 1;
        }
        calls += states[0].count;
        invalid += results[0] == UTF8PROC_ERROR_INVALIDUTF8;
        rejected += results[0] == UTF8PROC_ERROR_NOTASSIGNED;
        cases++;
    }
    if (!calls || !invalid || !rejected) return 1;
    printf("{\"callbackWriteControls\":%u,\"sharedBufferControls\":%u,\"inputPageEndControls\":%u,\"earlyExitControls\":%u,\"orderedPrefixControls\":%u,\"cases\":%u,\"callbackSnapshots\":%u,\"invalidUtf8\":%u,\"unassigned\":%u}\n",
           check_callback_writes(providers),check_shared_buffer(providers),check_input_page_end(providers),check_early_exits(providers),check_error_prefixes(providers),cases,calls,invalid,rejected);
    return 0;
}
