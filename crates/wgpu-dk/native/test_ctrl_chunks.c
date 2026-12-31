// PC: deko3d's own dk_cmdbuf.cpp loses chunks in its destructor, and ctrl_chunks.h gives back exactly those.
// Needs a stub of <switch.h> and the four ObjBase memory functions calling device_alloc/device_free below.
#include <assert.h>
#include <stdio.h>

static long live;
static bool swapped;
DkResult device_alloc(void *user, size_t alignment, size_t size, void **out) {
    (void)user;
    size = (size + alignment - 1) & ~(alignment - 1);
    *out = aligned_alloc(alignment, size);
    ++live;
    // A library that asked for one more block than expected.
    ctrl_note_alloc(*out, swapped ? size + 16 : size);
    return DkResult_Success;
}
void device_free(void *user, void *memory) {
    (void)user;
    live -= memory != NULL;
    free(memory);
}

// How many blocks stay taken after a command buffer of `commands` commands.
static long lost(unsigned commands, bool lists) {
    long before = live;
    uint64_t given = ctrl_stats[1];
    static DkFence fence;
    DkCmdBufMaker maker;
    dkCmdBufMakerDefaults(&maker, (DkDevice)&fence);
    DkCmdBuf buffer = dkCmdBufCreate(&maker);
    for (unsigned i = 0; i < commands; ++i) {
        dkCmdBufWaitFence(buffer, &fence);
        if (lists && i % 50 == 49)
            dkCmdBufFinishList(buffer);
    }
    ctrl_release(buffer);
    dkCmdBufDestroy(buffer);
    live -= (long)(ctrl_stats[1] - given); // these went through free(), not device_free()
    return live - before;
}

int main(void) {
    static uint64_t device[64];
    setenv("NVSW_TROZOS_DEKO", "0", 1);
    ctrl_check((DkDevice)device);
    assert(ctrl_state == 2);
    long off = lost(1000, false);
    printf("off: 1000 commands leave %ld blocks\n", off);
    assert(off > 10 && lost(10, false) == 0);

    unsetenv("NVSW_TROZOS_DEKO");
    swapped = true;
    ctrl_check((DkDevice)device);
    assert(ctrl_state == 3 && lost(1000, false) == off);

    swapped = false;
    ctrl_check((DkDevice)device);
    assert(ctrl_state == 1 && ctrl_stats[1] == 0);
    for (unsigned n = 0; n < 2000; n += 7)
        assert(lost(n, false) == 0 && lost(n, true) == 0);
    printf("on: nothing left; %lu chunks, %lu bytes given back\n", (unsigned long)ctrl_stats[1],
           (unsigned long)ctrl_stats[2]);
    return 0;
}
