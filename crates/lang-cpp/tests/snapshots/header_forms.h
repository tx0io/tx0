// Forms of C++ headers that look like C at first sight.
#ifndef HEADER_FORMS_H
#define HEADER_FORMS_H

#include <stdint.h>

extern "C" float sqr_distance(const uint16_t* a, const uint16_t* b, int32_t count);

static constexpr float GUARD = 1.0f / 4096.0f;

struct pair_t {
    float low;
    int32_t sum;
};

struct lookup_table {
    uint8_t positions[256][8];

    constexpr lookup_table() : positions() {
        for (int b = 0; b < 256; b++) {
            positions[b][0] = (uint8_t)b;
        }
    }
};

static constexpr lookup_table LOOKUP{};

static inline pair_t read_pair(const void* const data, int8_t wide) {
    const int8_t* base = (const int8_t*)data;
    return pair_t {
        *(const float*)base,
        wide ? *(const int32_t*)(base + 4) : (int32_t)(*(const uint16_t*)(base + 4))
    };
}

static inline void touch(const void* ptr, int lines) {
    const uintptr_t start = align_down<64>(ptr);
    for (int k = 0; k < lines; ++k) {
        __builtin_prefetch((void*)(start + k * 64));
    }
}

#endif
