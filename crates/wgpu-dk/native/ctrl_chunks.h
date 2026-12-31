// b286: the control memory deko3d v0.5.0 loses with every command buffer longer than one chunk.
//
// A command buffer keeps its control commands (list segments, barriers' kicks, fences) in 1 KiB
// chunks linked through `next`, newest first. `CmdBuf::clear`, which its destructor calls, puts the
// newest one in front of the free list by overwriting that link, so every older chunk is neither
// freed nor used again. The bridge makes a command buffer per command list and destroys it.
//
// `ctrl_release` gives the older ones back just before `dkCmdBufDestroy` and leaves the newest to
// deko3d. It reads two private words of the command buffer, so `ctrl_check` first records into a
// command buffer that is never submitted and compares them with the chunks deko3d asked for; if
// they are not where they are expected, nothing is ever released (as before b286).
#pragma once
#include <deko3d.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct CtrlChunk {
    struct CtrlChunk *next;
    size_t size;
} CtrlChunk;

enum {
    ctrl_newest_at = 0x20, // CmdBuf::m_ctrlChunkCur
    ctrl_free_at = 0x28,   // CmdBuf::m_ctrlChunkFree
    ctrl_probe_max = 4,
    ctrl_probe_commands = 256,
};

// 0: not checked; 1: releasing; 2: `NVSW_TROZOS_DEKO=0`; 3: not the layout expected.
static int ctrl_state;
// {command buffers that had older chunks, chunks given back, their bytes}.
static uint64_t ctrl_stats[3];

// What deko3d asks its allocation callback for on this thread while `ctrl_check` records.
typedef struct {
    void *memory[ctrl_probe_max];
    size_t size[ctrl_probe_max];
    uint32_t count;
} CtrlProbe;
static _Thread_local CtrlProbe *ctrl_probe;

static inline void ctrl_note_alloc(void *memory, size_t size) {
    CtrlProbe *p = ctrl_probe;
    if (p && p->count < ctrl_probe_max) {
        p->memory[p->count] = memory;
        p->size[p->count++] = size;
    }
}

static inline CtrlChunk *ctrl_word(DkCmdBuf buffer, size_t at) {
    CtrlChunk *chunk;
    memcpy(&chunk, (const char *)buffer + at, sizeof(chunk));
    return chunk;
}

static void ctrl_free_older(DkCmdBuf buffer) {
    CtrlChunk *newest = ctrl_word(buffer, ctrl_newest_at);
    if (!newest || !newest->next)
        return;
    CtrlChunk *chunk = newest->next;
    newest->next = NULL;
    uint64_t chunks = 0, bytes = 0;
    while (chunk) {
        CtrlChunk *next = chunk->next;
        ++chunks;
        bytes += sizeof(*chunk) + chunk->size;
        free(chunk); // as `device_free`
        chunk = next;
    }
    __atomic_fetch_add(&ctrl_stats[0], 1, __ATOMIC_RELAXED);
    __atomic_fetch_add(&ctrl_stats[1], chunks, __ATOMIC_RELAXED);
    __atomic_fetch_add(&ctrl_stats[2], bytes, __ATOMIC_RELAXED);
}

// Only when the command buffer is destroyed next: its lists read those chunks.
static inline void ctrl_release(DkCmdBuf buffer) {
    if (buffer && __atomic_load_n(&ctrl_state, __ATOMIC_ACQUIRE) == 1)
        ctrl_free_older(buffer);
}

static bool ctrl_layout_matches(DkCmdBuf buffer, const CtrlProbe *p) {
    if (p->count != 2 || ctrl_word(buffer, ctrl_newest_at) != p->memory[1] || ctrl_word(buffer, ctrl_free_at))
        return false;
    const CtrlChunk *newest = p->memory[1], *oldest = p->memory[0];
    return newest->next == oldest && !oldest->next && newest->size + sizeof(CtrlChunk) == p->size[1] &&
           oldest->size + sizeof(CtrlChunk) == p->size[0];
}

// Once, when the device opens; its allocation callback must call `ctrl_note_alloc`.
static void ctrl_check(DkDevice device) {
    const char *v = getenv("NVSW_TROZOS_DEKO");
    if (v && v[0] == '0' && v[1] == 0) {
        __atomic_store_n(&ctrl_state, 2, __ATOMIC_RELEASE);
        return;
    }
    static DkFence fence; // never waited for: the commands below are not submitted
    DkCmdBufMaker maker;
    dkCmdBufMakerDefaults(&maker, device);
    DkCmdBuf buffer = dkCmdBufCreate(&maker);
    int state = 3;
    if (buffer) {
        CtrlProbe probe = {0};
        ctrl_probe = &probe;
        for (uint32_t i = 0; i < ctrl_probe_commands && probe.count < 2; ++i)
            dkCmdBufWaitFence(buffer, &fence);
        ctrl_probe = NULL;
        if (ctrl_layout_matches(buffer, &probe)) {
            state = 1;
            ctrl_free_older(buffer);
            memset(ctrl_stats, 0, sizeof(ctrl_stats));
        }
        dkCmdBufDestroy(buffer);
    }
    __atomic_store_n(&ctrl_state, state, __ATOMIC_RELEASE);
}
