#pragma once
#include <deko3d.h>

// deko3d 5cc144dc, source/cmd_bind_common.cpp:170-295. One graphics
// stage writes at most 5 words per uniform, 6 per storage buffer,
// or 3 + n words for n handles. Keep the original single-stage margin.
// Compute has separate control commands. Leave it and mixed masks alone.
static inline uint32_t binding_words(bool compact, uint32_t stages, uint32_t handles) {
    const bool single = stages == DkStageFlag_Vertex || stages == DkStageFlag_Fragment;
    return (compact && single ? 1u : 6u) * (16u + handles);
}
